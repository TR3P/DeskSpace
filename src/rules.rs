//! Rules that put items into a Space by themselves, if the user turns them on. What was placed or taken
//! out by hand always comes first.
use crate::layout::{Layout, Space};
use crate::origin;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

/// How many items a rule can bring into a Space.
pub const MOST: usize = 200;
pub const MOST_CONDITIONS: usize = 5;
pub const MOST_FOLDERS: usize = 3;

/// What a condition looks at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Field {
    Kind,
    Name,
    Extension,
    /// What a shortcut or web link opens.
    Target,
    /// The company and the product of an app.
    Maker,
    /// Days since the last change. A negative number means longer ago than that.
    Changed,
    Created,
}

impl Field {
    pub const ALL: [Field; 7] = [Field::Kind, Field::Name, Field::Extension, Field::Target, Field::Maker, Field::Changed, Field::Created];

    pub fn title(self) -> &'static str {
        match self {
            Field::Kind => "Type",
            Field::Name => "Name",
            Field::Extension => "Extension",
            Field::Target => "Shortcut opens",
            Field::Maker => "App made by",
            Field::Changed => "Last changed",
            Field::Created => "Created",
        }
    }

    /// Whether its value is typed, and not chosen.
    pub fn is_text(self) -> bool {
        self.choices().is_empty()
    }

    /// The values to choose from, each with how it reads.
    pub fn choices(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Field::Kind => &[("App", "App"), ("Game", "Game"), ("Shortcut", "Shortcut"), ("Folder", "Folder"), ("File", "Other file"), ("Link", "Web link"), ("Any", "Anything")],
            Field::Changed | Field::Created => &[
                ("1", "In the last day"), ("7", "In the last 7 days"), ("30", "In the last 30 days"), ("365", "In the last year"),
                ("-30", "More than 30 days ago"), ("-90", "More than 90 days ago"), ("-365", "More than a year ago"),
            ],
            _ => &[],
        }
    }

    /// How a condition about it reads, and the opposite.
    pub fn words(self) -> [&'static str; 2] {
        // These only look for the value somewhere in the text.
        if matches!(self, Field::Name | Field::Target | Field::Maker) { ["has", "hasn't"] } else { ["is", "is not"] }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Field::Name => "report, or IMG_*",
            Field::Extension => "pdf, docx",
            Field::Target => "steamapps",
            Field::Maker => "Adobe",
            _ => "",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Condition {
    pub field: Field,
    #[serde(default)]
    pub not: bool,
    #[serde(default)]
    pub value: String,
}

impl Condition {
    pub fn new(field: Field) -> Self {
        Self { field, not: false, value: field.choices().first().map_or("", |c| c.0).into() }
    }
}

/// The rules of one Space.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Rules {
    pub on: bool,
    /// One condition is enough. If not, all of them have to fit.
    pub any: bool,
    #[serde(deserialize_with = "conditions")]
    pub conditions: Vec<Condition>,
    /// It leaves the items of the desktop alone.
    pub skip_desktop: bool,
    /// Other folders to take files from.
    pub folders: Vec<String>,
    /// Which Space goes first if several want an item. Higher ones do.
    pub rank: i32,
    /// Items that the user doesn't want in this Space.
    pub left_out: Vec<String>,
    /// What the rules brought in from other folders. It goes when the file does.
    pub brought: Vec<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A condition of a later release is lost, but not the layout. The rules are off then, because they would
/// take in more than they should.
fn conditions<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Condition>, D::Error> {
    let all: Vec<Value> = Vec::deserialize(d)?;
    let known: Vec<_> = all.iter().filter_map(|v| serde_json::from_value(v.clone()).ok()).collect();
    Ok(if known.len() == all.len() { known } else { Vec::new() })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    File,
    Folder,
    Shortcut,
    App,
    /// A shortcut to an app counts as both.
    AppShortcut,
    Link,
}

/// What is known about an item.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub name: String,
    pub label: String,
    pub kind: Kind,
    pub target: String,
    pub maker: String,
    /// It is a game, or a launcher for them.
    pub game: bool,
    /// In seconds, like the clock. 0 if that isn't known.
    pub changed: u64,
    pub created: u64,
}

/// What rules have to know that takes longer to find out.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Needs {
    pub target: bool,
    pub game: bool,
    pub maker: bool,
}

impl Needs {
    pub const ALL: Self = Self { target: true, game: true, maker: true };

    pub fn of<'a>(rules: impl Iterator<Item = &'a Rules>) -> Self {
        let mut out = Self::default();
        for c in rules.flat_map(|r| &r.conditions) {
            let is = |values: &[&str]| c.field == Field::Kind && values.iter().any(|v| c.value.trim().eq_ignore_ascii_case(v));
            out.game |= is(&["game"]);
            out.maker |= c.field == Field::Maker;
            // The target tells what kind of shortcut one is, whether it is a game and which app has a maker.
            out.target |= out.game || out.maker || c.field == Field::Target || is(&["app", "shortcut", "link"]);
        }
        out
    }
}

/// The kind of a file. `target` is what a shortcut opens, or the address of a link.
pub fn kind(name: &str, is_folder: bool, target: &str) -> Kind {
    let target = target.trim().to_lowercase();
    match extension(name).as_str() {
        _ if is_folder => Kind::Folder,
        "exe" | "appref-ms" => Kind::App,
        "url" if target.starts_with("http:") || target.starts_with("https:") => Kind::Link,
        // The address of an app or a game, such as steam://.
        "url" => Kind::AppShortcut,
        // Those of apps from the Store have no path.
        "lnk" if target.is_empty() || target.split(".exe").nth(1).is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '"'])) => Kind::AppShortcut,
        "lnk" => Kind::Shortcut,
        _ => Kind::File,
    }
}

/// What this computer knows about its games.
#[derive(Clone, Debug, Default)]
pub struct Games {
    /// Where launchers installed games.
    pub folders: Vec<String>,
    /// The apps that Windows itself takes for games.
    pub apps: Vec<String>,
}

/// Programs that start games.
const LAUNCHERS: [&str; 18] = [
    "steam.exe", "epicgameslauncher.exe", "galaxyclient.exe", "ubisoftconnect.exe", "upc.exe", "eadesktop.exe", "ealauncher.exe", "origin.exe",
    "battle.net.exe", "battle.net launcher.exe", "riotclientservices.exe", "minecraftlauncher.exe", "minecraft.exe", "playnite.desktopapp.exe",
    "robloxplayerbeta.exe", "robloxplayerlauncher.exe", "itch.exe", "rockstar games launcher.exe",
];
/// The addresses that start one game.
const ADDRESSES: [&str; 10] = [
    "steam://rungameid/", "steam://run/", "com.epicgames.launcher://apps/", "goggalaxy://", "uplay://launch/", "origin://launchgame/", "origin2://game/launch", "battlenet://", "roblox:", "minecraft:",
];
/// The folders that launchers install into, wherever the user put those.
const LIBRARIES: [&str; 8] =
    [r"\steamapps\common\", r"\epic games\", r"\gog games\", r"\gog galaxy\games\", r"\ubisoft game launcher\games\", r"\ea games\", r"\riot games\", r"\xboxgames\"];

impl Games {
    /// Whether an app, or what a shortcut opens, is a game or a launcher. Unknown ones are not.
    pub fn has(&self, name: &str, target: &str) -> bool {
        let of = |path: &str| {
            let path = path.trim().trim_matches('"').to_lowercase();
            // Without what comes after the app.
            let app = path.split_inclusive(".exe").next().unwrap_or_default();
            let within = |f: &String| origin::is_below(app, f);
            ADDRESSES.iter().any(|a| path.starts_with(a))
                || app.ends_with(".exe") && (LAUNCHERS.contains(&file_name(app)) || LIBRARIES.iter().any(|l| app.contains(l)) || self.folders.iter().any(within) || self.apps.iter().any(|a| a.to_lowercase() == app))
        };
        match extension(name).as_str() {
            "exe" => of(name),
            "lnk" | "url" => of(target),
            _ => false,
        }
    }
}

fn file_name(path: &str) -> &str {
    path.trim_end_matches('\\').rsplit('\\').next().unwrap_or(path)
}

pub fn extension(path: &str) -> String {
    file_name(path).rsplit_once('.').map_or(String::new(), |(_, e)| e.to_lowercase())
}

/// Whether a file only exists for a moment, or isn't for people.
pub fn is_passing(name: &str) -> bool {
    let file = file_name(name).to_lowercase();
    matches!(extension(name).as_str(), "crdownload" | "part" | "partial" | "download" | "opdownload" | "tmp" | "temp") || file.starts_with("~$") || file == "desktop.ini"
}

/// Whether a text fits a pattern with `*` and `?`. Without them, it only has to contain it. Both in lower case.
fn fits(text: &str, pattern: &str) -> bool {
    if !pattern.contains(['*', '?']) {
        return text.contains(pattern);
    }
    let (text, pattern): (Vec<_>, Vec<_>) = (text.chars().collect(), pattern.chars().collect());
    let (mut t, mut p, mut star) = (0, 0, None);
    while t < text.len() {
        if pattern.get(p) == Some(&'*') {
            star = Some((p, t));
            p += 1;
        } else if pattern.get(p).is_some_and(|&c| c == '?' || c == text[t]) {
            (t, p) = (t + 1, p + 1);
        } else if let Some((sp, st)) = star {
            // The star takes one more.
            star = Some((sp, st + 1));
            (t, p) = (st + 1, sp + 1);
        } else {
            return false;
        }
    }
    pattern[p..].iter().all(|c| *c == '*')
}

impl Condition {
    /// None as long as there is no value.
    fn check(&self, f: &Facts, now: u64) -> Option<bool> {
        let value = self.value.trim().to_lowercase();
        if value.is_empty() {
            return None;
        }
        let words = || value.split([',', ';']).map(str::trim).filter(|w| !w.is_empty());
        let any = |text: &str| words().any(|w| fits(text, w));
        let recent = |time: u64| {
            let days: i64 = value.parse().ok()?;
            let limit = days.unsigned_abs() * 24 * 60 * 60;
            (time > 0).then(|| if days < 0 { now.saturating_sub(time) > limit } else { now.saturating_sub(time) <= limit })
        };
        let yes = match self.field {
            Field::Kind => match value.as_str() {
                "app" => matches!(f.kind, Kind::App | Kind::AppShortcut),
                "game" => f.game,
                "shortcut" => matches!(f.kind, Kind::Shortcut | Kind::AppShortcut),
                "folder" => f.kind == Kind::Folder,
                "file" => f.kind == Kind::File,
                "link" => f.kind == Kind::Link,
                "any" => true,
                _ => return None,
            },
            Field::Name => any(&f.label.to_lowercase()) || any(&file_name(&f.name).to_lowercase()),
            Field::Extension => {
                let own = extension(&f.name);
                let mut wanted = value.split([',', ';', ' ']).map(|w| w.trim_start_matches(['*', '.'])).filter(|w| !w.is_empty());
                f.kind != Kind::Folder && wanted.any(|w| w == own)
            }
            Field::Target => any(&f.target.to_lowercase()),
            Field::Maker => any(&f.maker.to_lowercase()),
            Field::Changed => return recent(f.changed).map(|r| r != self.not),
            Field::Created => return recent(f.created).map(|r| r != self.not),
        };
        Some(yes != self.not)
    }
}

impl Rules {
    /// Rules to start with, in the window for them.
    pub fn first() -> Self {
        Self { on: true, conditions: vec![Condition::new(Field::Kind)], ..Default::default() }
    }

    /// Whether an item fits. Conditions without a value fit nothing.
    pub fn fit(&self, f: &Facts, now: u64) -> bool {
        let mut each = self.conditions.iter().map(|c| c.check(f, now) == Some(true));
        !self.conditions.is_empty() && if self.any { each.any(|y| y) } else { each.all(|y| y) }
    }

    /// Whether they take items from where this one is.
    fn covers(&self, name: &str, desktops: &[String]) -> bool {
        if !origin::is_outside(name, desktops) {
            return !self.skip_desktop && origin::is_file(name);
        }
        let folder = origin::folder(name).unwrap_or_default();
        self.folders.iter().any(|f| f.trim_end_matches('\\').to_lowercase() == folder.to_lowercase())
    }

    /// Whether something can fit later without any change on the desktop.
    pub fn need_time(&self) -> bool {
        !self.folders.is_empty() || self.need_date()
    }

    /// Whether an item can fit later just because it gets older.
    pub fn need_date(&self) -> bool {
        self.conditions.iter().any(|c| matches!(c.field, Field::Changed | Field::Created))
    }

    pub fn refer(&mut self, from: &str, to: &str) {
        self.left_out.iter_mut().chain(&mut self.brought).filter(|n| *n == from).for_each(|n| *n = to.into());
    }
}

/// Leaves out files that were read twice, because a folder of the rules is the desktop itself.
pub fn once(facts: &mut Vec<Facts>) {
    let mut seen = std::collections::HashSet::new();
    facts.retain(|f| seen.insert(f.name.to_lowercase()));
}

/// The Spaces with rules that are on, in the order in which they get to choose.
fn active<'a>(spaces: impl Iterator<Item = (&'a str, &'a Rules)>) -> Vec<(&'a str, &'a Rules)> {
    let mut all: Vec<_> = spaces.filter(|(_, r)| r.on).collect();
    all.sort_by_key(|(_, r)| -r.rank);
    all
}

/// Which items go to which Space, by its ID.
pub fn assign(l: &Layout, facts: &[Facts], desktops: &[String], now: u64) -> Vec<(String, String)> {
    let spaces = active(l.spaces.iter().filter_map(|s| Some((s.id.as_str(), s.rules.as_ref()?))));
    let mut out: Vec<(String, String)> = Vec::new();
    for f in facts.iter().filter(|f| !l.stays.contains(&f.name) && !l.members().any(|m| m.eq_ignore_ascii_case(&f.name))) {
        let wanted = |r: &Rules| r.covers(&f.name, desktops) && !r.left_out.contains(&f.name) && r.fit(f, now);
        if let Some((id, _)) = spaces.iter().find(|(_, r)| wanted(r)) {
            let there = l.space(id).map_or(0, |s| s.items.len()) + out.iter().filter(|o| o.0 == *id).count();
            if there < MOST {
                out.push((id.to_string(), f.name.clone()));
            }
        }
    }
    out
}

/// What the rules would do with an item that fits.
#[derive(Clone, Debug, PartialEq)]
pub enum Fate {
    GoesIn,
    /// The user doesn't want it in this Space.
    LeftOut,
    /// The user took it out of a Space, so no rules take it.
    Stays,
    /// The rules of another Space get it first.
    Other(String),
    /// The Space has too many.
    Full,
}

/// What rules that aren't saved yet would do.
pub fn preview(l: &Layout, id: &str, draft: &Rules, facts: &[Facts], desktops: &[String], now: u64) -> Vec<(Facts, Fate)> {
    let on = Rules { on: true, ..draft.clone() };
    let own = l.spaces.iter().map(|s| (s, if s.id == id { Some(&on) } else { s.rules.as_ref() }));
    let spaces = active(own.filter_map(|(s, r)| Some((s.id.as_str(), r?))));
    let mut room = MOST.saturating_sub(l.space(id).map_or(0, |s| s.items.len()));
    let fits = facts.iter().filter(|f| draft.covers(&f.name, desktops) && draft.fit(f, now) && !l.members().any(|m| m.eq_ignore_ascii_case(&f.name)));
    fits.map(|f| {
        let wants = |r: &Rules| r.covers(&f.name, desktops) && !r.left_out.contains(&f.name) && r.fit(f, now);
        let fate = if draft.left_out.contains(&f.name) {
            Fate::LeftOut
        } else if l.stays.contains(&f.name) {
            Fate::Stays
        } else {
            match spaces.iter().find(|(_, r)| wants(r)) {
                Some((other, _)) if *other != id => Fate::Other(l.space(other).map(|s| s.name.clone()).unwrap_or_default()),
                _ if room == 0 => Fate::Full,
                _ => {
                    room -= 1;
                    Fate::GoesIn
                }
            }
        };
        (f.clone(), fate)
    })
    .collect()
}

impl Layout {
    /// Puts items into Spaces for their rules.
    pub fn follow_rules(&mut self, assigned: &[(String, String)], desktops: &[String]) {
        for (id, name) in assigned {
            self.loose.retain(|l| l.name != *name);
            if let Some(s) = self.space_mut(id) {
                s.items.push(name.clone());
                if let Some(r) = s.rules.as_mut().filter(|_| origin::is_outside(name, desktops)) {
                    r.brought.push(name.clone());
                }
            }
        }
    }

    /// Notes what the user placed or took out, compared to before. Rules don't change that again.
    /// Returns whether there was anything to note.
    pub fn by_hand(&mut self, before: &[Space]) -> bool {
        self.settle_also();
        let noted = |l: &Self| (l.stays.clone(), l.spaces.iter().map(|s| s.rules.clone()).collect::<Vec<_>>());
        let was = noted(self);
        for old in before {
            // Deleting a Space says nothing about its items.
            let Some(s) = self.spaces.iter_mut().find(|s| s.id == old.id) else { continue };
            let out: Vec<_> = old.items.iter().filter(|i| !s.items.contains(i)).cloned().collect();
            if let Some(r) = &mut s.rules {
                r.left_out.retain(|n| !s.items.contains(n));
                // One that went by itself can be back later.
                r.brought.retain(|n| s.items.contains(n));
            }
            let gone: Vec<_> = out.into_iter().filter(|n| !self.members().any(|m| m == n) && !self.stays.contains(n)).collect();
            self.stays.extend(gone);
        }
        let used: std::collections::HashSet<_> = self.spaces.iter().flat_map(|s| &s.items).collect();
        self.stays.retain(|n| !used.contains(n));
        noted(self) != was
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_800_000_000;
    const DAY: u64 = 24 * 60 * 60;

    fn desktops() -> Vec<String> {
        vec![r"C:\Desk".into()]
    }

    fn file(name: &str) -> Facts {
        let path = if name.contains('\\') { name.to_string() } else { format!(r"C:\Desk\{name}") };
        Facts { label: file_name(&path).into(), kind: kind(&path, false, ""), name: path, changed: NOW - 10 * DAY, ..Default::default() }
    }

    fn rules(conditions: &[(Field, &str)]) -> Rules {
        let conditions = conditions.iter().map(|(field, value)| Condition { field: *field, not: false, value: value.to_string() }).collect();
        Rules { on: true, conditions, ..Default::default() }
    }

    fn space(id: &str, rules: Rules) -> Space {
        Space { id: id.into(), name: id.to_uppercase(), rules: Some(rules), ..Default::default() }
    }

    fn go(l: &Layout, files: &[Facts]) -> Vec<(String, String)> {
        assign(l, files, &desktops(), NOW).into_iter().map(|(s, n)| (s, file_name(&n).into())).collect()
    }

    fn to(space: &str, name: &str) -> (String, String) {
        (space.into(), name.into())
    }

    #[test]
    fn conditions_fit() {
        let fits = |c: (Field, &str), f: &Facts| rules(&[c]).fit(f, NOW);
        let report = file("Q3 Report.PDF");
        for (c, yes) in [
            ((Field::Name, "report"), true), ((Field::Name, "q? r*"), true), ((Field::Name, "r*"), false), ((Field::Name, "x, port"), true),
            ((Field::Extension, "docx .pdf"), true), ((Field::Extension, "*.pdf"), true), ((Field::Extension, "pd"), false),
            ((Field::Kind, "File"), true), ((Field::Kind, "App"), false), ((Field::Kind, "Any"), true), ((Field::Kind, "Later"), false),
            ((Field::Changed, "30"), true), ((Field::Changed, "7"), false), ((Field::Changed, "-7"), true), ((Field::Changed, "x"), false),
            // Nobody knows when it was created.
            ((Field::Created, "30"), false), ((Field::Created, "-30"), false), ((Field::Name, " "), false), ((Field::Name, ","), false),
        ] {
            assert_eq!(fits(c, &report), yes, "{c:?}");
        }
        let app = Facts { target: r"C:\Program Files\Adobe\Reader.exe -x".into(), maker: "Adobe Inc.".into(), ..file("Reader.lnk") };
        assert!(fits((Field::Target, "adobe"), &app) && fits((Field::Maker, "ADOBE"), &app) && !fits((Field::Target, "steam"), &app));
    }

    #[test]
    fn all_or_any_and_not() {
        let mut r = rules(&[(Field::Extension, "pdf"), (Field::Name, "report")]);
        assert!(r.fit(&file("report.pdf"), NOW) && !r.fit(&file("bill.pdf"), NOW));
        r.any = true;
        assert!(r.fit(&file("bill.pdf"), NOW) && !r.fit(&file("bill.txt"), NOW));
        r.conditions[1].not = true;
        assert!(r.fit(&file("bill.txt"), NOW));
        // Without a value, it takes nothing, and not everything.
        r = rules(&[(Field::Name, "")]);
        r.conditions[0].not = true;
        assert!(!r.fit(&file("a.txt"), NOW) && !rules(&[]).fit(&file("a.txt"), NOW));
    }

    #[test]
    fn kinds_are_told_apart() {
        for (name, target, want) in [
            ("a.lnk", r"C:\Games\Mine.exe", Kind::AppShortcut), ("a.lnk", r"C:\Games\Mine.exe --x", Kind::AppShortcut), ("a.lnk", "", Kind::AppShortcut),
            ("a.lnk", r"C:\my.exercises\a.txt", Kind::Shortcut), ("a.url", "https://x.org", Kind::Link), ("a.url", "steam://rungameid/1", Kind::AppShortcut),
            ("a.exe", "", Kind::App), ("a.txt", "", Kind::File), ("a", "", Kind::File),
        ] {
            assert_eq!(kind(name, false, target), want, "{name} {target}");
        }
        assert_eq!(kind("x.lnk", true, ""), Kind::Folder);
        assert!(is_passing(r"C:\a.crdownload") && is_passing("~$a.docx") && !is_passing("a.zip"));
    }

    #[test]
    fn games_are_told_from_apps() {
        let games = Games { folders: vec![r"D:\Mine\Puzzle".into()], apps: vec![r"E:\Shooter\Run.exe".into()] };
        for (name, target) in [
            ("a.url", "steam://rungameid/220"), ("a.lnk", r"C:\Program Files (x86)\Steam\steam.exe -applaunch 220"), ("a.lnk", r"F:\SteamLibrary\steamapps\common\Half\hl.exe"),
            ("a.lnk", r"d:\mine\puzzle\bin\p.exe -x"), ("a.lnk", r"e:\shooter\run.EXE"), (r"E:\Shooter\Run.exe", ""), ("a.lnk", r"C:\XboxGames\Minecraft Launcher\Content\Minecraft.exe"),
        ] {
            assert!(games.has(name, target), "{name} {target}");
        }
        for (name, target) in [
            ("a.url", "https://store.steampowered.com/"), ("a.lnk", r"C:\Program Files\Office\winword.exe"), ("a.lnk", ""), ("a.txt", ""),
            ("a.lnk", r"D:\Mine\Puzzle\readme.txt"), ("a.lnk", r"C:\Program Files\Steamed\hams.exe"), ("a.lnk", r"D:\Mine\Puzzles\x.exe"), ("steam.exe.lnk", ""),
        ] {
            assert!(!games.has(name, target), "{name} {target}");
        }
        assert!(rules(&[(Field::Kind, "Game")]).fit(&Facts { game: true, ..file("a.lnk") }, NOW));
    }

    #[test]
    fn hand_placed_items_come_first() {
        let mut l = Layout { spaces: vec![space("a", rules(&[(Field::Kind, "Any")])), space("b", rules(&[(Field::Extension, "pdf")]))], ..Default::default() };
        let files = [file("x.pdf"), file("y.txt"), file("z.txt"), Facts { name: "::{645FF040}".into(), ..Default::default() }, file(r"D:\other\q.pdf")];
        assert_eq!(go(&l, &files), [to("a", "x.pdf"), to("a", "y.txt"), to("a", "z.txt")]);
        // The higher rank picks first, one that is left out goes on to the next, and one that was taken out stays.
        l.spaces[1].rules.as_mut().unwrap().rank = 1;
        l.spaces[0].rules.as_mut().unwrap().left_out = vec![files[1].name.clone()];
        l.stays = vec![files[2].name.clone()];
        assert_eq!(go(&l, &files), [to("b", "x.pdf")]);
        // One in a Space already is not touched.
        l.spaces.push(Space { items: vec![r"C:\Desk\X.pdf".into()], ..Default::default() });
        assert_eq!(go(&l, &files), []);
        l.spaces.pop();
        l.spaces.iter_mut().for_each(|s| s.rules.as_mut().unwrap().on = false);
        assert_eq!(go(&l, &files), []);
    }

    #[test]
    fn other_folders_only_when_asked() {
        let mut r = Rules { folders: vec![r"d:\Other\".into()], skip_desktop: true, ..rules(&[(Field::Kind, "Any")]) };
        let mut l = Layout { spaces: vec![space("a", r.clone())], ..Default::default() };
        let files = [file("x.pdf"), file(r"D:\other\q.pdf"), file(r"D:\other\below\r.pdf")];
        let assigned = assign(&l, &files, &desktops(), NOW);
        assert_eq!(assigned, [("a".to_string(), r"D:\other\q.pdf".to_string())]);
        l.follow_rules(&assigned, &desktops());
        assert_eq!(l.spaces[0].rules.as_ref().unwrap().brought, l.spaces[0].items);
        assert!(r.need_time());
        r.folders.clear();
        assert!(!r.need_time());
        let many: Vec<_> = (0..300).map(|i| file(&format!(r"D:\other\{i}.txt"))).collect();
        assert_eq!(assign(&l, &many, &desktops(), NOW).len(), MOST - 1);
    }

    #[test]
    fn a_file_that_is_read_twice_goes_in_once() {
        let mut twice = vec![file("a.pdf"), file("b.pdf"), Facts { name: file("a.pdf").name.to_uppercase(), ..file("a.pdf") }];
        once(&mut twice);
        assert_eq!(twice, [file("a.pdf"), file("b.pdf")]);
    }

    #[test]
    fn only_what_conditions_ask_for_is_read() {
        let needs = |c: &[(Field, &str)]| {
            let n = Needs::of([rules(c)].iter());
            (n.target, n.game, n.maker)
        };
        assert_eq!(needs(&[(Field::Extension, "pdf"), (Field::Name, "game"), (Field::Kind, "Folder"), (Field::Changed, "7")]), (false, false, false));
        assert_eq!(needs(&[(Field::Kind, "App")]), (true, false, false));
        assert_eq!(needs(&[(Field::Target, "x"), (Field::Kind, "Any")]), (true, false, false));
        assert_eq!(needs(&[(Field::Kind, "Game")]), (true, true, false));
        assert_eq!(needs(&[(Field::Maker, "Adobe")]), (true, false, true));
        // Without a target, these are told apart anyway.
        for (name, is_folder, value) in [("a.lnk", false, "File"), ("a.url", false, "File"), ("a.txt", false, "File"), ("a", true, "Folder")] {
            let fit = |target| rules(&[(Field::Kind, value)]).fit(&Facts { kind: kind(name, is_folder, target), ..file(name) }, NOW);
            assert_eq!(fit(""), fit(r"C:\b.txt"));
        }
        assert!(rules(&[(Field::Created, "7")]).need_date() && !rules(&[(Field::Name, "7")]).need_date());
    }

    #[test]
    fn taking_out_by_hand_is_remembered() {
        let x = file("x.pdf").name;
        let mut l = Layout { spaces: vec![space("a", rules(&[(Field::Kind, "Any")])), Space { id: "b".into(), ..Default::default() }], ..Default::default() };
        l.spaces[0].items = vec![x.clone()];
        let before = l.spaces.clone();
        // To another Space, and then out.
        l.take_out(|i| i == x);
        l.spaces[1].items.push(x.clone());
        l.by_hand(&before);
        assert!(l.stays.is_empty());
        let before = l.spaces.clone();
        l.take_out(|i| i == x);
        assert!(l.by_hand(&before));
        assert_eq!(l.stays, std::slice::from_ref(&x));
        assert!(!l.by_hand(&l.spaces.clone()));
        // A new name doesn't change that. Putting it into a Space does.
        l.loose.push(crate::layout::LooseItem { name: x.clone(), ..Default::default() });
        let y = file("y.pdf").name;
        assert!(l.refer(&x, &y));
        assert_eq!(l.stays, std::slice::from_ref(&y));
        l.spaces[0].rules.as_mut().unwrap().left_out = vec![y.clone()];
        let before = l.spaces.clone();
        l.spaces[0].items.push(y);
        l.by_hand(&before);
        assert!(l.stays.is_empty() && l.spaces[0].rules.as_ref().unwrap().left_out.is_empty());
        // Without its Space, an item is free again.
        let before = l.spaces.clone();
        l.spaces.clear();
        l.by_hand(&before);
        assert!(l.stays.is_empty());
    }

    #[test]
    fn the_preview_tells_what_happens() {
        let r = rules(&[(Field::Extension, "pdf")]);
        let mut l = Layout { spaces: vec![Space { id: "a".into(), ..Default::default() }, space("b", Rules { rank: 1, ..rules(&[(Field::Name, "b")]) })], ..Default::default() };
        let files = [file("1.pdf"), file("2.pdf"), file("3.pdf"), file("b.pdf"), file("c.txt")];
        l.stays = vec![files[1].name.clone()];
        let draft = Rules { left_out: vec![files[2].name.clone()], ..r };
        let fates: Vec<_> = preview(&l, "a", &draft, &files, &desktops(), NOW).into_iter().map(|p| p.1).collect();
        assert_eq!(fates, [Fate::GoesIn, Fate::Stays, Fate::LeftOut, Fate::Other("B".into())]);
    }

    #[test]
    fn a_layout_with_unknown_rules_opens() {
        let json = r#"{"On":true,"Conditions":[{"Field":"Name","Value":"a"},{"Field":"Mood","Value":"b"}],"New":1}"#;
        let r: Rules = serde_json::from_str(json).unwrap();
        assert!(r.conditions.is_empty() && r.extra.contains_key("New") && !r.fit(&file("a.txt"), NOW));
        let s: Space = serde_json::from_str(r#"{"Rules":7}"#).unwrap();
        assert_eq!(s.rules, None);
        let s = space("a", rules(&[(Field::Changed, "-30")]));
        assert_eq!(serde_json::from_str::<Space>(&serde_json::to_string(&s).unwrap()).unwrap().rules, s.rules);
    }
}
