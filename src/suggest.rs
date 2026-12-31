//! Which Space a loose item could go to, and the card that asks. Nothing moves until the user says so.
use crate::layout::{Area, Layout};
use crate::panel::{draw_close, Align, DrawText, Text, Theme};
use crate::raster::{with_alpha, Canvas};
use crate::rules::{extension, Condition, Facts, Field, Kind};

/// What sort of thing an item is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Game,
    App,
    Document,
    Picture,
    Video,
    Music,
    Archive,
    Link,
}

/// The kinds of files, and names that a Space for them often has.
const GROUPS: [(Group, &[&str], &[&str]); 8] = [
    (Group::Game, &[], &["game", "games", "gaming", "launchers"]),
    (Group::App, &[], &["app", "apps", "applications", "programs", "software", "tools"]),
    (Group::Document, &["pdf", "doc", "docx", "odt", "rtf", "txt", "md", "xls", "xlsx", "ods", "csv", "ppt", "pptx", "odp"], &["document", "documents", "docs", "papers", "files"]),
    (Group::Picture, &["png", "jpg", "jpeg", "gif", "webp", "bmp", "heic", "svg", "tif", "tiff", "psd"], &["picture", "pictures", "photos", "images", "screenshots"]),
    (Group::Video, &["mp4", "mkv", "mov", "avi", "webm", "wmv"], &["video", "videos", "movies", "clips"]),
    (Group::Music, &["mp3", "flac", "wav", "ogg", "m4a", "aac"], &["music", "audio", "songs", "sounds"]),
    (Group::Archive, &["zip", "7z", "rar", "tar", "gz", "iso"], &["archives", "zips", "downloads"]),
    (Group::Link, &[], &["links", "web", "websites", "bookmarks"]),
];

/// Whether files with this extension are of a sort.
pub fn is_group(group: Group, extension: &str) -> bool {
    GROUPS.iter().any(|g| g.0 == group && g.1.contains(&extension))
}

/// None if nobody can tell.
pub fn group(f: &Facts) -> Option<Group> {
    if f.game {
        return Some(Group::Game);
    }
    match f.kind {
        Kind::App | Kind::AppShortcut => Some(Group::App),
        Kind::Link => Some(Group::Link),
        Kind::File => {
            let own = extension(&f.name);
            GROUPS.iter().find(|g| g.1.contains(&own.as_str())).map(|g| g.0)
        }
        // A folder can be anything, and so can what a shortcut opens.
        Kind::Folder | Kind::Shortcut => None,
    }
}

/// Loose items that belong together, and the Space they could go to.
#[derive(Clone, Debug, PartialEq)]
pub struct Idea {
    pub space: String,
    pub space_name: String,
    pub items: Vec<Facts>,
}

/// The Space for a sort of thing: the one where the user put most of them so far, or one with a name for it.
fn home(l: &Layout, facts: &[Facts], wanted: Group) -> Option<usize> {
    let known = |name: &String| facts.iter().find(|f| f.name == *name).and_then(group);
    let counts: Vec<_> = l.spaces.iter().map(|s| if s.hidden { 0 } else { s.items.iter().filter(|i| known(i) == Some(wanted)).count() }).collect();
    let (total, most) = (counts.iter().sum::<usize>(), counts.iter().max().copied().unwrap_or(0));
    // Two of them, and more than elsewhere, are a habit.
    if most >= 2 && most * 10 >= total * 6 {
        return counts.iter().position(|c| *c == most);
    }
    let names = GROUPS.iter().find(|g| g.0 == wanted)?.2;
    let is_named = |name: &str| name.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| names.contains(&w));
    l.spaces.iter().position(|s| !s.hidden && is_named(&s.name))
}

/// Where these loose items could go. `facts` also tell about the items in Spaces.
pub fn ideas(l: &Layout, facts: &[Facts], names: &[String]) -> Vec<Idea> {
    let mut out: Vec<Idea> = Vec::new();
    for f in facts.iter().filter(|f| names.contains(&f.name) && !l.stays.contains(&f.name) && !l.members().any(|m| *m == f.name)) {
        let Some(s) = group(f).and_then(|g| home(l, facts, g)).map(|i| &l.spaces[i]) else { continue };
        if s.rules.as_ref().is_some_and(|r| r.left_out.contains(&f.name)) {
            continue;
        }
        match out.iter_mut().find(|i| i.space == s.id) {
            Some(i) => i.items.push(f.clone()),
            None => out.push(Idea { space: s.id.clone(), space_name: s.name.clone(), items: vec![f.clone()] }),
        }
    }
    out
}

impl Idea {
    /// What a rule for such items would look for.
    pub fn conditions(&self) -> Vec<Condition> {
        let of = |field, value: &str| Condition { field, not: false, value: value.into() };
        match self.items.first().and_then(group) {
            Some(Group::Game) => vec![of(Field::Kind, "Game")],
            Some(Group::App) => vec![of(Field::Kind, "App")],
            Some(Group::Link) => vec![of(Field::Kind, "Link")],
            _ => {
                let mut all: Vec<_> = self.items.iter().map(|f| extension(&f.name)).filter(|e| !e.is_empty()).collect();
                all.sort();
                all.dedup();
                vec![of(Field::Extension, &all.join(", "))]
            }
        }
    }
}

pub const WIDTH: f64 = 400.0;
pub const HEIGHT: f64 = 132.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Close,
    Put,
    Leave,
    Rule,
}

impl Control {
    pub const ALL: [Control; 4] = [Control::Put, Control::Leave, Control::Rule, Control::Close];

    pub fn area(self) -> Area {
        match self {
            Control::Close => Area::new(WIDTH - 38.0, 8.0, 30.0, 30.0),
            Control::Put => Area::new(16.0, 86.0, 118.0, 32.0),
            Control::Leave => Area::new(142.0, 86.0, 132.0, 32.0),
            Control::Rule => Area::new(282.0, 86.0, 102.0, 32.0),
        }
    }

    pub fn hit(x: f64, y: f64) -> Option<Control> {
        Control::ALL.into_iter().find(|c| c.area().contains(x, y))
    }
}

pub fn draw(idea: &Idea, hot: Option<Control>, dark: bool, c: &mut Canvas, ink: &mut dyn DrawText) {
    let t = Theme::of(dark);
    let text = Text { size: 14.0, bold: false, color: t.text, align: Align::Left };
    c.fill_round(t.back, Area::new(-2.0, -2.0, WIDTH + 4.0, HEIGHT + 4.0), 0.0);
    c.border(t.track, Area::new(0.0, 0.0, WIDTH, HEIGHT), 8.0, 1.0, None);
    let (title, note) = match &idea.items[..] {
        [one] => (format!("Put \u{201c}{}\u{201d} in {}?", one.label, idea.space_name), "It fits with what is there.".to_string()),
        all => (format!("Put {} items in {}?", all.len(), idea.space_name), all.iter().map(|f| f.label.as_str()).collect::<Vec<_>>().join(", ")),
    };
    ink.text(c, &title, Area::new(16.0, 14.0, WIDTH - 60.0, 24.0), Text { size: 15.0, bold: true, ..text });
    ink.text(c, &note, Area::new(16.0, 42.0, WIDTH - 32.0, 22.0), Text { size: 13.0, color: t.muted, ..text });
    draw_close(c, t, Control::Close.area(), hot == Some(Control::Close));
    for (control, title) in [(Control::Put, "Put it there"), (Control::Leave, "Leave on desktop"), (Control::Rule, "Make a rule")] {
        let (a, main) = (control.area(), control == Control::Put);
        c.fill_round(if main { t.accent } else { t.control }, a, 6.0);
        if hot == Some(control) {
            c.fill_round(if main { with_alpha(t.back, 0x28) } else { t.line }, a, 6.0);
        }
        c.border(t.line, a, 6.0, 1.0, None);
        ink.text(c, title, a, Text { color: if main { t.back } else { t.text }, align: Align::Center, size: 13.0, ..text });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::Space;

    fn file(name: &str) -> Facts {
        Facts { name: name.into(), label: name.into(), ..Default::default() }
    }

    fn game(name: &str) -> Facts {
        Facts { game: true, kind: Kind::AppShortcut, ..file(name) }
    }

    fn space(name: &str, items: &[&str]) -> Space {
        Space { id: name.to_lowercase(), name: name.into(), items: items.iter().map(|i| i.to_string()).collect(), ..Default::default() }
    }

    fn found(l: &Layout, facts: &[Facts]) -> Vec<(String, usize)> {
        let names: Vec<_> = facts.iter().map(|f| f.name.clone()).collect();
        ideas(l, facts, &names).into_iter().map(|i| (i.space, i.items.len())).collect()
    }

    #[test]
    fn habits_come_before_names() {
        let mut l = Layout { spaces: vec![space("My Games", &[]), space("Fun", &["a.lnk"])], ..Default::default() };
        let facts = [game("a.lnk"), game("b.lnk"), game("c.lnk"), game("d.lnk"), file("e.pdf"), file("f.xyz")];
        // One is not a habit yet.
        assert_eq!(found(&l, &facts), [("my games".to_string(), 3)]);
        l.spaces[1].items.push("b.lnk".into());
        assert_eq!(found(&l, &facts), [("fun".to_string(), 2)]);
        // Half here and half there is none either.
        l.spaces.push(space("Other", &["c.lnk", "x"]));
        l.spaces[1].items.truncate(1);
        l.spaces.remove(0);
        assert_eq!(found(&l, &facts), []);
    }

    #[test]
    fn what_was_decided_is_not_asked_again() {
        let mut l = Layout { spaces: vec![space("Documents", &[])], ..Default::default() };
        let facts = [file("a.pdf"), file("b.docx"), file("c.txt")];
        l.stays = vec!["a.pdf".into()];
        l.spaces[0].rules = Some(crate::rules::Rules { left_out: vec!["b.docx".into()], ..Default::default() });
        assert_eq!(found(&l, &facts), [("documents".to_string(), 1)]);
        let idea = Idea { space: String::new(), space_name: String::new(), items: vec![file("a.pdf"), file("b.docx"), file("c.PDF")] };
        assert_eq!(idea.conditions()[0].value, "docx, pdf");
    }

    #[test]
    fn unclear_items_get_no_idea() {
        assert_eq!(group(&Facts { kind: Kind::Folder, ..file("x.pdf") }), None);
        assert_eq!(group(&file("x")), None);
        assert_eq!(group(&Facts { kind: Kind::Link, ..file("x.url") }), Some(Group::Link));
    }

    #[test]
    fn the_buttons_are_apart() {
        for (i, a) in Control::ALL.iter().enumerate() {
            let r = a.area();
            assert!(r.right() <= WIDTH && r.bottom() <= HEIGHT && Control::ALL[i + 1..].iter().all(|b| !b.area().intersects(&r)));
            assert_eq!(Control::hit(r.x + 5.0, r.y + 5.0), Some(*a));
        }
    }
}
