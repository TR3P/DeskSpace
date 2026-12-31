//! The saved layout. The file format is shared with the .NET releases of Desk Space, so an
//! existing layout opens here, and an older release can still open what this one saves.
use crate::color::to_hex;
use crate::profiles::Profile;
use crate::rules::Rules;
use crate::shows::Shows;
use crate::symbol::Symbol;
use crate::theme::{Choice, TextSize};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};
use std::collections::HashSet;
use std::hash::{BuildHasher, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::{fs, io};

/// A rectangle in device-independent pixels, relative to a display's work area.
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Area {
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }
    pub fn right(&self) -> f64 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }
    pub fn intersects(&self, o: &Area) -> bool {
        self.x < o.right() && self.right() > o.x && self.y < o.bottom() && self.bottom() > o.y
    }
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
    /// Fits the rectangle into a display of this size, shrinking it only when it has to.
    pub fn clamp(&self, width: f64, height: f64) -> Area {
        let (width, height) = (width.max(1.0), height.max(1.0));
        let (w, h) = (self.w.clamp(1.0, width), self.h.clamp(1.0, height));
        Area::new(self.x.clamp(0.0, width - w), self.y.clamp(0.0, height - h), w, h)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize)]
pub enum Style {
    /// Frosted glass over a blurred copy of the wallpaper.
    #[default]
    Glass,
    /// Almost solid color, without shine or an edge.
    Matte,
}

impl Style {
    pub const ALL: [Style; 2] = [Style::Glass, Style::Matte];

    pub fn name(self) -> &'static str {
        match self {
            Style::Glass => "Glass",
            Style::Matte => "Matte",
        }
    }
}

impl<'de> Deserialize<'de> for Style {
    /// A style of another release, such as the former Outline, falls back to Glass instead of losing the layout.
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = Value::deserialize(d)?;
        Ok(Style::ALL.into_iter().find(|s| v.as_str() == Some(s.name())).unwrap_or_default())
    }
}

/// How all Spaces look. Only the color differs between them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Look {
    pub style: Style,
    /// How much the wallpaper is blurred, from 0 to 1.
    pub blur_strength: f64,
    /// How much the color of a Space shows, from 0 to 1.
    pub tint_strength: f64,
    /// Brightness of the lit edge of the glass, from 0 to 1.
    pub border_brightness: f64,
}

impl Default for Look {
    fn default() -> Self {
        Self { style: Style::Glass, blur_strength: 0.50, tint_strength: 0.45, border_brightness: 0.10 }
    }
}

/// The color that older releases gave to new Spaces. It means "no color" here.
pub const DEFAULT_COLOR: &str = "#202730";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Appearance {
    /// `#RRGGBB`.
    #[serde(deserialize_with = "or_default")]
    pub color: String,
    /// None is the size of the icons on the desktop.
    #[serde(deserialize_with = "named", skip_serializing_if = "Option::is_none")]
    pub icon_size: Option<IconSize>,
    /// The icon before the name.
    #[serde(deserialize_with = "symbol", skip_serializing_if = "Symbol::is_default")]
    pub symbol: Symbol,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for Appearance {
    fn default() -> Self {
        Self { color: DEFAULT_COLOR.into(), icon_size: None, symbol: Symbol::default(), extra: Map::new() }
    }
}

/// The size of the icons in a Space, if it isn't that of the desktop.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum IconSize {
    Small,
    Medium,
    Large,
}

impl IconSize {
    /// In device-independent pixels, like Explorer's sizes with these names.
    pub fn pixels(self) -> f64 {
        match self {
            IconSize::Small => 32.0,
            IconSize::Medium => 48.0,
            IconSize::Large => 96.0,
        }
    }
}

/// The order of the items in a Space.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sort {
    Name,
    Type,
    /// The last change comes first.
    Modified,
}

impl Appearance {
    pub fn normalize(&mut self) {
        let c = self.color.as_bytes();
        if c.len() == 7 && c[0] == b'#' && c[1..].iter().all(u8::is_ascii_hexdigit) {
            self.color.make_ascii_uppercase();
        } else {
            self.color = DEFAULT_COLOR.into();
        }
        // Only test builds had it.
        self.extra.remove("Opacity");
    }
    /// Red, green and blue, or None for a Space without a color.
    pub fn rgb(&self) -> Option<[u8; 3]> {
        let v = u32::from_str_radix(self.color.trim_start_matches('#'), 16).ok()?;
        (self.color != DEFAULT_COLOR).then_some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
    }
    pub fn set_rgb(&mut self, rgb: Option<[u8; 3]>) {
        self.color = rgb.map_or(DEFAULT_COLOR.into(), to_hex);
        // The code that stands for no color. The next blue looks the same.
        if rgb.is_some() && self.color == DEFAULT_COLOR {
            self.color = "#202731".into();
        }
    }
}

/// Where a Space goes back to when its own display is connected again.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct MonitorReturn {
    #[serde(deserialize_with = "or_default")]
    pub monitor_id: String,
    pub bounds: Area,
}

/// Where a Space is while the other mode is on. Overlay and Containers each remember their own places.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Place {
    pub bounds: Area,
    #[serde(deserialize_with = "or_default")]
    pub monitor_id: String,
    pub return_to: Option<MonitorReturn>,
}

/// A desktop item in a cell, as earlier builds saved it.
#[derive(Clone, Debug, PartialEq, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct GridItem {
    pub name: String,
    pub col: i32,
    pub row: i32,
}

/// A desktop item outside of Spaces, while DeskSpace draws the items. The corner of its picture with
/// its name is saved like a Space, in device-independent pixels from the corner of the work area.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct LooseItem {
    pub name: String,
    #[serde(deserialize_with = "or_default")]
    pub monitor_id: String,
    pub x: f64,
    pub y: f64,
}

/// How a file in a Space is recognized after it was renamed or moved while the app didn't run.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Source {
    #[serde(deserialize_with = "or_default")]
    pub name: String,
    /// The number that Windows gave the file on its drive.
    #[serde(deserialize_with = "or_default")]
    pub id: String,
    #[serde(deserialize_with = "or_default")]
    pub folder: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Space {
    #[serde(deserialize_with = "or_default")]
    pub id: String,
    #[serde(deserialize_with = "or_default")]
    pub name: String,
    pub bounds: Area,
    #[serde(deserialize_with = "or_default")]
    pub monitor_id: String,
    #[serde(deserialize_with = "or_default")]
    pub appearance: Appearance,
    pub return_to: Option<MonitorReturn>,
    /// None if it wasn't shown in the other mode yet. It then starts from its place in this one.
    pub other_place: Option<Place>,
    /// The desktop items in it, one after the other. Each is the path of a file, or the ID of something
    /// like the Recycle Bin. One that is missing from the desktop keeps its place, since Explorer can
    /// still be loading.
    #[serde(deserialize_with = "or_default")]
    pub items: Vec<String>,
    /// Shows a list of names instead of icons.
    #[serde(deserialize_with = "or_default")]
    pub list: bool,
    /// This profile doesn't show it. Its desktop items are outside of Spaces meanwhile.
    #[serde(deserialize_with = "or_default", skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// None is the order that the items were put in.
    #[serde(deserialize_with = "named", skip_serializing_if = "Option::is_none")]
    pub sort: Option<Sort>,
    /// What it takes in by itself.
    #[serde(deserialize_with = "named", skip_serializing_if = "Option::is_none")]
    pub rules: Option<Rules>,
    /// What it shows by itself, after its items.
    #[serde(deserialize_with = "named", skip_serializing_if = "Option::is_none")]
    pub shows: Option<Shows>,
    /// Items that other Spaces have, and that show in this one too, after its own.
    #[serde(deserialize_with = "or_default", skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<String>,
    /// It was behind another one as a tab, in a test build, so it needs a place of its own.
    #[serde(skip)]
    pub parted: bool,
    /// Only read. They become `items`.
    #[serde(deserialize_with = "or_default", skip_serializing)]
    pub grid: Vec<GridItem>,
    /// Whether the icons that were already inside it have been added.
    #[serde(deserialize_with = "or_default")]
    pub gathered: bool,
    /// Fields that only older releases use, such as `Items`. They are kept for going back.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for Space {
    fn default() -> Self {
        Self {
            id: new_id(),
            name: "New Space".into(),
            bounds: Area::new(100.0, 100.0, 324.0, 236.0),
            monitor_id: String::new(),
            appearance: Appearance::default(),
            return_to: None,
            other_place: None,
            items: Vec::new(),
            list: false,
            hidden: false,
            also: Vec::new(),
            parted: false,
            sort: None,
            rules: None,
            shows: None,
            grid: Vec::new(),
            gathered: false,
            extra: Map::new(),
        }
    }
}

impl Space {
    pub fn place(&self) -> Place {
        Place { bounds: self.bounds, monitor_id: self.monitor_id.clone(), return_to: self.return_to.clone() }
    }

    pub fn set_place(&mut self, p: Place) {
        (self.bounds, self.monitor_id, self.return_to) = (p.bounds, p.monitor_id, p.return_to);
    }

    /// Resizes the Space. On a stand-in display, its size at home changes only where it was resized.
    pub fn resize_to(&mut self, bounds: Area) {
        let previous = std::mem::replace(&mut self.bounds, bounds);
        if let Some(home) = &mut self.return_to {
            if (bounds.w - previous.w).abs() > 0.1 {
                home.bounds.w = bounds.w;
            }
            if (bounds.h - previous.h).abs() > 0.1 {
                home.bounds.h = bounds.h;
            }
        }
    }
}

/// The way of showing panels behind the icons that worked on a Windows build.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct PanelMode {
    pub mode: usize,
    pub windows_build: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Layout {
    pub version: i64,
    #[serde(deserialize_with = "spaces")]
    pub spaces: Vec<Space>,
    #[serde(deserialize_with = "or_default")]
    pub look: Look,
    /// None follows Windows and the wallpaper.
    #[serde(deserialize_with = "named", skip_serializing_if = "Option::is_none")]
    pub theme: Option<Choice>,
    #[serde(deserialize_with = "named", skip_serializing_if = "Option::is_none")]
    pub text_size: Option<TextSize>,
    /// Whether Spaces hold the desktop items, and DeskSpace draws them. If not, Spaces are only
    /// behind the icons of Windows.
    #[serde(deserialize_with = "or_default")]
    pub containers: bool,
    #[serde(deserialize_with = "or_default")]
    pub loose: Vec<LooseItem>,
    #[serde(deserialize_with = "or_default", skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<Source>,
    /// Items that were taken out of a Space by hand. No rules take them.
    #[serde(deserialize_with = "or_default", skip_serializing_if = "Vec::is_empty")]
    pub stays: Vec<String>,
    /// All profiles, if there is more than one. The one in use can be out of date here.
    #[serde(deserialize_with = "or_default", skip_serializing_if = "Vec::is_empty")]
    pub profiles: Vec<Profile>,
    /// The ID of the one in use.
    #[serde(deserialize_with = "or_default", skip_serializing_if = "String::is_empty")]
    pub profile: String,
    /// The one to start with. Empty for the last one.
    #[serde(deserialize_with = "or_default", skip_serializing_if = "String::is_empty")]
    pub first_profile: String,
    /// This profile doesn't show items outside of Spaces.
    #[serde(deserialize_with = "or_default", skip_serializing_if = "std::ops::Not::not")]
    pub no_loose: bool,
    /// Whether this was saved since loose items keep Spaces off them.
    #[serde(default)]
    pub obstacles: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub panel_mode: Option<PanelMode>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for Layout {
    fn default() -> Self {
        Self { version: 1, spaces: Vec::new(), look: Look::default(), theme: None, text_size: None, containers: false, loose: Vec::new(), sources: Vec::new(), stays: Vec::new(), profiles: Vec::new(), profile: String::new(), first_profile: String::new(), no_loose: false, obstacles: true, panel_mode: None, extra: Map::new() }
    }
}

impl Layout {
    pub fn normalize(&mut self) {
        // Test builds had these settings. An older one would still use them.
        for gone in ["Off", "Suggest"] {
            self.extra.remove(gone);
        }
        let mut ids = HashSet::new();
        let mut items = HashSet::new();
        for s in &mut self.spaces {
            if s.id.trim().is_empty() || !ids.insert(s.id.clone()) {
                s.id = new_id();
                ids.insert(s.id.clone());
            }
            if s.name.trim().is_empty() {
                s.name = "Space".into();
            }
            s.appearance.normalize();
            // Test builds could show only the header, and keep a Space from being moved.
            s.extra.remove("Collapsed");
            s.extra.remove("Locked");
            // An item can be in one Space only.
            let mut grid = std::mem::take(&mut s.grid);
            grid.sort_by_key(|i| (i.row, i.col));
            s.items.extend(grid.into_iter().map(|i| i.name));
            s.items.retain(|i| !i.is_empty() && items.insert(i.clone()));
            if s.return_to.as_ref().is_some_and(|r| r.monitor_id.is_empty()) {
                s.return_to = None;
            }
            // Earlier builds had one place for both modes, so both start from it. A Space that never
            // held items still follows its place in Overlay.
            if s.other_place.is_none() && s.gathered {
                s.other_place = Some(s.place());
            }
            // Spaces could cover loose items before. Those are added to them now.
            s.gathered &= self.obstacles;
        }
        self.obstacles = true;
        self.settle_also();
        items.extend(self.members().cloned());
        self.take_apart();
        for s in self.spaces.iter().filter(|s| s.hidden) {
            s.items.iter().for_each(|i| _ = items.remove(i));
        }
        items.extend(self.shown_spaces().flat_map(|s| s.also.clone()));
        self.loose.retain(|i| !i.name.is_empty() && i.x.is_finite() && i.y.is_finite() && items.insert(i.name.clone()));
        for v in [&mut self.look.blur_strength, &mut self.look.tint_strength, &mut self.look.border_brightness] {
            *v = v.clamp(0.0, 1.0);
        }
    }

    /// Test builds could make files for web links, in a folder of their own. The files stay there.
    pub fn drop_links(&mut self, folder: &str) {
        let folder = format!("{}\\", folder.trim_end_matches('\\').to_lowercase());
        let is_link = |name: &str| name.to_lowercase().starts_with(&folder);
        for s in &mut self.spaces {
            s.items.retain(|i| !is_link(i));
            s.also.retain(|i| !is_link(i));
        }
        self.sources.retain(|s| !is_link(&s.name));
        self.stays.retain(|i| !is_link(i));
    }

    /// Test builds could put Spaces together as tabs, in one place. The one in front stays there.
    fn take_apart(&mut self) {
        let of = |v: Option<Value>| v.and_then(|v| v.as_str().map(String::from)).filter(|t| !t.is_empty());
        let mut groups: Vec<(String, usize, bool)> = Vec::new();
        for (i, s) in self.spaces.iter_mut().enumerate() {
            let front = s.extra.remove("Front").is_some_and(|f| f == true) && !s.hidden;
            groups.extend(of(s.extra.remove("Tabs")).map(|t| (t, i, front)));
        }
        for (tabs, i, _) in &groups {
            let mut same = groups.iter().filter(|g| g.0 == *tabs);
            let stays = same.clone().find(|g| g.2).or_else(|| same.find(|g| !self.spaces[g.1].hidden));
            self.spaces[*i].parted = !self.spaces[*i].hidden && stays.is_some_and(|g| g.1 != *i);
        }
    }

    /// The files in Spaces, and other items there.
    pub fn members(&self) -> impl Iterator<Item = &String> {
        self.spaces.iter().flat_map(|s| &s.items)
    }

    /// Notes how to recognize a file. Forgets files that are in no Space. Returns whether that changed anything.
    pub fn remember(&mut self, new: Source) -> bool {
        if self.sources.contains(&new) {
            return false;
        }
        self.forget(&new.name);
        self.sources.push(new);
        let used: HashSet<_> = self.spaces.iter().flat_map(|s| &s.items).collect();
        self.sources.retain(|s| used.contains(&s.name));
        true
    }

    pub fn source(&self, name: &str) -> Option<&Source> {
        self.sources.iter().find(|s| s.name == name)
    }

    /// Returns whether the file was known.
    pub fn forget(&mut self, name: &str) -> bool {
        let before = self.sources.len();
        self.sources.retain(|s| s.name != name);
        self.sources.len() < before
    }

    /// Puts a file with another name in the place of the one before, in its Space or outside of them.
    /// It is on the desktop only once, so it leaves the other place it has. Returns whether it was there.
    pub fn refer(&mut self, from: &str, to: &str) -> bool {
        if from != to {
            self.stays.iter_mut().filter(|n| *n == from).for_each(|n| *n = to.into());
            self.spaces.iter_mut().filter_map(|s| s.rules.as_mut()).for_each(|r| r.refer(from, to));
        }
        for p in &mut self.profiles {
            if from != to && p.loose.iter().any(|i| i.name == from) {
                p.loose.retain(|i| i.name != to);
                p.loose.iter_mut().filter(|i| i.name == from).for_each(|i| i.name = to.into());
            }
        }
        let known = |n: &String| n == from;
        if from == to || !self.members().any(known) && !self.loose.iter().any(|i| i.name == from) {
            return false;
        }
        if self.members().any(|n| n == to) {
            self.take_out(|n| n == from);
            self.loose.retain(|i| i.name != from);
        } else if self.members().any(known) {
            self.loose.retain(|i| i.name != to);
        } else {
            let place = self.loose.iter().find(|i| i.name == from).cloned();
            self.loose.retain(|i| i.name != to && i.name != from);
            self.loose.extend(place.map(|p| LooseItem { name: to.into(), ..p }));
        }
        let names = self.spaces.iter_mut().flat_map(|s| s.items.iter_mut().chain(&mut s.also));
        names.filter(|n| *n == from).for_each(|n| *n = to.into());
        self.sources.retain(|s| s.name != to);
        self.sources.iter_mut().filter(|s| s.name == from).for_each(|s| s.name = to.into());
        self.settle_also();
        true
    }

    pub fn space(&self, id: &str) -> Option<&Space> {
        self.spaces.iter().find(|s| s.id == id)
    }
    pub fn space_mut(&mut self, id: &str) -> Option<&mut Space> {
        self.spaces.iter_mut().find(|s| s.id == id)
    }

    /// Takes items out of the Spaces they are in.
    pub fn take_out(&mut self, is_taken: impl Fn(&str) -> bool) {
        for s in &mut self.spaces {
            s.items.retain(|i| !is_taken(i));
        }
    }
}

fn or_default<'de, D: Deserializer<'de>, T: Deserialize<'de> + Default>(d: D) -> Result<T, D::Error> {
    Ok(Option::deserialize(d)?.unwrap_or_default())
}

/// One of a few names. One of a later release counts as none, instead of losing the layout.
fn named<'de, D: Deserializer<'de>, T: serde::de::DeserializeOwned>(d: D) -> Result<Option<T>, D::Error> {
    Ok(serde_json::from_value(Value::deserialize(d)?).ok())
}

fn symbol<'de, D: Deserializer<'de>>(d: D) -> Result<Symbol, D::Error> {
    Ok(named(d)?.unwrap_or_default())
}

fn spaces<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Space>, D::Error> {
    let list: Option<Vec<Option<Space>>> = Option::deserialize(d)?;
    Ok(list.unwrap_or_default().into_iter().flatten().collect())
}

/// A random ID in the form that the .NET releases used. The hasher keys come from the system.
pub fn new_id() -> String {
    let part = || std::hash::RandomState::new().build_hasher().finish();
    format!("{:016x}{:016x}", part(), part())
}

/// Reads and writes `layout.json`, with one backup.
pub struct Store {
    pub folder: PathBuf,
}

impl Store {
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self { folder: folder.into() }
    }
    pub fn file(&self) -> PathBuf {
        self.folder.join("layout.json")
    }
    pub fn backup(&self) -> PathBuf {
        self.folder.join("layout.backup.json")
    }

    pub(crate) fn parse(bytes: &[u8]) -> Result<Layout, String> {
        let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
        let layout: Layout = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        match layout.version {
            1 => Ok(layout),
            v => Err(format!("Layout version {v} is not supported.")),
        }
    }

    /// Loads the layout, or else its backup. The second value says what went wrong. A file that
    /// can't be read is copied aside, so nothing is lost when a new layout is saved.
    pub fn load(&self) -> (Layout, Option<String>) {
        let mut warning = None;
        for path in [self.file(), self.backup()] {
            let result = match fs::read(&path) {
                Ok(bytes) => Self::parse(&bytes),
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) => Err(e.to_string()),
            };
            match result {
                Ok(mut layout) => {
                    let first = self.folder.join("layout.v0.4.json");
                    if !first.exists() {
                        // Kept for going back to a build that doesn't know what is saved since.
                        _ = fs::copy(&path, first);
                    }
                    if layout.spaces.iter().any(|s| !s.grid.is_empty()) {
                        // Kept for going back to a build with cells, which can't read the new places.
                        _ = fs::copy(&path, self.folder.join("layout.cells.json"));
                    }
                    layout.normalize();
                    return (layout, warning);
                }
                Err(e) => {
                    let stamp = std::time::UNIX_EPOCH.elapsed().map_or(0, |t| t.as_millis());
                    let mut kept = path.clone().into_os_string();
                    kept.push(format!(".unreadable-{stamp}"));
                    _ = fs::copy(&path, kept);
                    warning.get_or_insert(e);
                }
            }
        }
        (Layout::default(), warning)
    }

    pub fn save(&self, layout: &Layout) -> io::Result<()> {
        fs::create_dir_all(&self.folder)?;
        let file = self.file();
        let bytes = serde_json::to_vec_pretty(layout)?;
        let existing = match fs::read(&file) {
            Ok(b) => Some(b),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        if existing.as_ref() == Some(&bytes) {
            return Ok(());
        }
        // Only a layout that can be read may replace the backup.
        if let Some(old) = existing.filter(|b| Self::parse(b).is_ok()) {
            replace(&self.backup(), &old)?;
        }
        replace(&file, &bytes)
    }
}

/// Writes to a temporary file first, so a crash can't leave half a file.
fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let temporary = path.with_extension("tmp");
    let mut f = fs::File::create(&temporary)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    fs::rename(&temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_renamed_file_keeps_its_place() {
        let space = |items: &[&str]| Space { items: items.iter().map(|i| i.to_string()).collect(), ..Default::default() };
        let loose = |n: &str, x: f64| LooseItem { name: n.into(), x, ..Default::default() };
        let source = |n: &str| Source { name: n.into(), id: n.into(), folder: false };
        let mut l = Layout { spaces: vec![space(&["a", "b", "c"]), space(&["d"])], loose: vec![loose("e", 1.0), loose("f", 2.0)], ..Default::default() };
        assert!(l.remember(source("b")) && !l.remember(source("b")));
        assert!(l.refer("b", "x") && !l.refer("b", "y") && !l.refer("x", "x"));
        assert_eq!(l.spaces[0].items, ["a", "x", "c"]);
        assert_eq!(l.source("x").map(|s| s.id.as_str()), Some("b"));
        // It was already seen as a new one on the desktop.
        assert!(l.refer("x", "e"));
        assert_eq!((l.spaces[0].items[1].as_str(), l.loose.len()), ("e", 1));
        // Another Space has it.
        assert!(l.refer("a", "d"));
        assert_eq!(l.members().collect::<Vec<_>>(), ["e", "c", "d"]);
        assert!(l.refer("f", "g") && l.loose[0].x == 2.0 && l.loose[0].name == "g");
        assert!(l.refer("f2", "g") == false && l.refer("g", "c") && l.loose.is_empty());
        l.take_out(|n| n == "e");
        assert!(l.remember(source("c")));
        assert_eq!(l.sources.len(), 1);
        let text = serde_json::to_string(&l).unwrap();
        assert_eq!(serde_json::from_str::<Layout>(&text).unwrap().sources, l.sources);
    }

    /// Written by the .NET release 0.3.11, with values in every field.
    const FROM_NET: &str = r##"{
  "Version": 1,
  "NativePositionsImported": true,
  "Spaces": [
    {
      "Id": "saved",
      "Name": "Caf\u00E9",
      "Bounds": { "X": 13, "Y": 27.5, "W": 215, "H": 149, "Right": 228, "Bottom": 176.5 },
      "Items": ["a.lnk"],
      "MonitorId": "second",
      "Appearance": { "Color": "#2563eb", "BorderOnly": true },
      "ReturnTo": null
    }
  ],
  "LoosePositions": { "old.lnk": { "X": 1, "Y": 2, "W": 3, "H": 4 } },
  "LooseMonitors": { "old.lnk": "monitor" },
  "LooseReturns": {},
  "OverlayGrid": { "CellWidth": 16 }
}"##;

    fn temp(name: &str) -> Store {
        let dir = std::env::temp_dir().join(format!("deskspace-{name}-{}", new_id()));
        Store::new(dir)
    }

    #[test]
    fn opens_a_net_layout_and_keeps_its_old_fields() {
        let store = temp("net");
        fs::create_dir_all(&store.folder).unwrap();
        fs::write(store.file(), FROM_NET).unwrap();
        let (l, warning) = store.load();
        assert_eq!(warning, None);
        let s = &l.spaces[0];
        assert_eq!((s.id.as_str(), s.name.as_str(), s.monitor_id.as_str()), ("saved", "Café", "second"));
        assert_eq!(s.bounds, Area::new(13.0, 27.5, 215.0, 149.0));
        assert_eq!((s.appearance.color.as_str(), l.look.style), ("#2563EB", Style::Glass));

        store.save(&l).unwrap();
        assert_eq!(fs::read_to_string(store.backup()).unwrap(), FROM_NET);
        let raw: Value = serde_json::from_slice(&fs::read(store.file()).unwrap()).unwrap();
        assert_eq!(raw["Spaces"][0]["Items"][0], "a.lnk");
        assert_eq!(raw["Spaces"][0]["Appearance"]["BorderOnly"], true);
        assert_eq!(raw["NativePositionsImported"], true);
        assert_eq!(raw["LoosePositions"]["old.lnk"]["W"], 3);
        assert_eq!(store.load().0, l);
        fs::remove_dir_all(store.folder).unwrap();
    }

    #[test]
    fn repairs_bad_values() {
        let json = r#"{"Spaces":[null,{"Id":"a","Name":"","Appearance":null},{"Id":"a","Name":"B",
            "Appearance":{"Color":"red"},"ReturnTo":{"MonitorId":null}}],
            "Look":{"Style":"Outline","TintStrength":7}}"#;
        let mut l = Store::parse(json.as_bytes()).unwrap();
        l.normalize();
        assert_eq!(l.spaces.len(), 2);
        assert_eq!(l.spaces[0].name, "Space");
        assert_eq!(l.spaces[0].appearance, Appearance::default());
        assert_ne!(l.spaces[0].id, l.spaces[1].id);
        assert_eq!(l.spaces[1].appearance, Appearance::default());
        assert_eq!(l.look, Look { tint_strength: 1.0, ..Default::default() });
        assert_eq!(l.spaces[1].return_to, None);
        assert_eq!(Store::parse(br#"{"Spaces":null}"#).unwrap().spaces, []);
    }

    #[test]
    fn an_item_is_in_one_space_only() {
        let json = r#"{"Spaces":[
            {"Id":"a","Gathered":true,"Grid":[{"Name":"c","Col":1,"Row":1},{"Name":"b","Col":2,"Row":0},{"Name":"a","Col":0,"Row":0}]},
            {"Id":"b","Items":["a","d",""]}]}"#;
        let mut l = Store::parse(json.as_bytes()).unwrap();
        l.normalize();
        // The cells of earlier builds, in reading order.
        assert_eq!((&l.spaces[0].items[..], &l.spaces[1].items[..]), (&["a", "b", "c"].map(String::from)[..], &["d".to_string()][..]));
        assert!(!l.spaces[0].gathered && l.obstacles);
        l.spaces[0].gathered = true;
        let mut again: Layout = serde_json::from_value(serde_json::to_value(&l).unwrap()).unwrap();
        again.normalize();
        assert_eq!(again, l);
    }

    #[test]
    fn both_modes_start_from_the_place_of_an_earlier_build() {
        let json = r#"{"Containers":true,"Spaces":[
            {"Id":"a","MonitorId":"m","Bounds":{"X":5,"Y":6,"W":300,"H":200},"Gathered":true},{"Id":"b"}]}"#;
        let mut l = Store::parse(json.as_bytes()).unwrap();
        l.normalize();
        assert_eq!(l.spaces[0].other_place, Some(l.spaces[0].place()));
        assert_eq!(l.spaces[1].other_place, None);
        // From then on, they are apart.
        l.spaces[0].bounds.x = 50.0;
        let mut again: Layout = serde_json::from_value(serde_json::to_value(&l).unwrap()).unwrap();
        again.normalize();
        assert_eq!((again.spaces[0].bounds.x, again.spaces[0].other_place.as_ref().unwrap().bounds.x), (50.0, 5.0));
    }

    #[test]
    fn keeps_a_backup_and_recovers_from_it() {
        let store = temp("backup");
        let mut l = Layout { spaces: vec![Space { name: "Games".into(), ..Default::default() }], ..Default::default() };
        store.save(&l).unwrap();
        l.spaces[0].name = "Renamed".into();
        store.save(&l).unwrap();
        assert_eq!(store.load().0.spaces[0].name, "Renamed");
        // Saving the same layout again leaves the backup alone.
        store.save(&l).unwrap();
        fs::write(store.file(), "broken!").unwrap();
        let (recovered, warning) = store.load();
        assert_eq!(recovered.spaces[0].name, "Games");
        assert!(warning.is_some());
        // The broken file must not replace the good backup.
        store.save(&recovered).unwrap();
        assert!(Store::parse(&fs::read(store.backup()).unwrap()).is_ok());
        let kept = |e: &fs::DirEntry| e.file_name().to_string_lossy().contains("unreadable");
        assert_eq!(fs::read_dir(&store.folder).unwrap().filter(|e| kept(e.as_ref().unwrap())).count(), 1);
        fs::write(store.file(), r#"{"Version":2}"#).unwrap();
        assert!(store.load().1.is_some());
        fs::remove_dir_all(store.folder).unwrap();
    }

    #[test]
    fn resizing_away_from_home_keeps_the_other_dimension() {
        let mut s = Space {
            bounds: Area::new(10.0, 10.0, 100.0, 100.0),
            return_to: Some(MonitorReturn { monitor_id: "home".into(), bounds: Area::new(20.0, 20.0, 300.0, 200.0) }),
            ..Default::default()
        };
        s.resize_to(Area::new(10.0, 10.0, 100.0, 120.0));
        assert_eq!(s.return_to.unwrap().bounds, Area::new(20.0, 20.0, 300.0, 120.0));
    }

    #[test]
    fn settings_of_test_builds_are_dropped() {
        let text = r##"{"Off": true, "Suggest": true, "Later": 1, "Spaces": [{"Id": "a", "Collapsed": true, "Appearance": {"Color": "#202730", "Opacity": 0.3, "Later": 2, "Symbol": "Later"}}]}"##;
        let mut l: Layout = serde_json::from_str(text).unwrap();
        l.normalize();
        let v = serde_json::to_value(&l).unwrap();
        assert!(v["Spaces"][0].get("Collapsed").is_none() && v["Spaces"][0]["Appearance"].get("Symbol").is_none());
        assert!(v.get("Off").is_none() && v.get("Suggest").is_none() && v["Later"] == 1);
        assert!(v["Spaces"][0]["Appearance"].get("Opacity").is_none() && v["Spaces"][0]["Appearance"]["Later"] == 2);
    }

    #[test]
    fn clamps_to_a_display() {
        assert_eq!(Area::new(-30.0, 999.0, 1200.0, 400.0).clamp(800.0, 600.0), Area::new(0.0, 200.0, 800.0, 400.0));
        assert!(!Area::new(0.0, 0.0, 100.0, 100.0).intersects(&Area::new(100.0, 0.0, 10.0, 10.0)));
    }
}
