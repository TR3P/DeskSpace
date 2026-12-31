//! The saved layout. The file format is shared with the .NET releases of Desk Space, so an
//! existing layout opens here, and an older release can still open what this one saves.
use crate::color::to_hex;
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
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for Appearance {
    fn default() -> Self {
        Self { color: DEFAULT_COLOR.into(), extra: Map::new() }
    }
}

impl Appearance {
    pub fn normalize(&mut self) {
        let c = self.color.as_bytes();
        if c.len() == 7 && c[0] == b'#' && c[1..].iter().all(u8::is_ascii_hexdigit) {
            self.color.make_ascii_uppercase();
        } else {
            self.color = DEFAULT_COLOR.into();
        }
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
    /// Whether Spaces hold the desktop items, and DeskSpace draws them. If not, Spaces are only
    /// behind the icons of Windows.
    #[serde(deserialize_with = "or_default")]
    pub containers: bool,
    #[serde(deserialize_with = "or_default")]
    pub loose: Vec<LooseItem>,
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
        Self { version: 1, spaces: Vec::new(), look: Look::default(), containers: false, loose: Vec::new(), obstacles: true, panel_mode: None, extra: Map::new() }
    }
}

impl Layout {
    pub fn normalize(&mut self) {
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
        self.loose.retain(|i| !i.name.is_empty() && i.x.is_finite() && i.y.is_finite() && items.insert(i.name.clone()));
        for v in [&mut self.look.blur_strength, &mut self.look.tint_strength, &mut self.look.border_brightness] {
            *v = v.clamp(0.0, 1.0);
        }
    }
    pub fn space(&self, id: &str) -> Option<&Space> {
        self.spaces.iter().find(|s| s.id == id)
    }
    pub fn space_mut(&mut self, id: &str) -> Option<&mut Space> {
        self.spaces.iter_mut().find(|s| s.id == id)
    }
}

fn or_default<'de, D: Deserializer<'de>, T: Deserialize<'de> + Default>(d: D) -> Result<T, D::Error> {
    Ok(Option::deserialize(d)?.unwrap_or_default())
}

fn spaces<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Space>, D::Error> {
    let list: Option<Vec<Option<Space>>> = Option::deserialize(d)?;
    Ok(list.unwrap_or_default().into_iter().flatten().collect())
}

/// The first builds of 0.4.0 saved the look with each Space. The settings of one of them, a glass
/// one if there is any, become the shared look.
fn share_look(layout: &mut Value) {
    let Some(layout) = layout.as_object_mut().filter(|l| !l.contains_key("Look")) else { return };
    let new_spaces = layout.remove("NewSpaceAppearance");
    let spaces = layout.get_mut("Spaces").and_then(Value::as_array_mut).into_iter().flatten();
    let looks = spaces.filter_map(|s| s.get_mut("Appearance")?.as_object_mut()).filter_map(|a| {
        let mut look = Map::new();
        for key in ["Style", "TintStrength", "BorderBrightness"] {
            look.extend(a.remove(key).map(|v| (key.to_string(), v)));
        }
        (!look.is_empty()).then_some(Value::Object(look))
    });
    // All of them are visited, so none keeps its old fields.
    let looks: Vec<Value> = new_spaces.into_iter().chain(looks.collect::<Vec<_>>()).collect();
    if let Some(look) = looks.iter().find(|l| l["Style"] == "Glass").or(looks.first()) {
        layout.insert("Look".into(), look.clone());
    }
}

/// A random ID in the form that the .NET releases used. The hasher keys come from the system.
fn new_id() -> String {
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

    fn parse(bytes: &[u8]) -> Result<Layout, String> {
        let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
        let mut value: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        share_look(&mut value);
        let layout: Layout = serde_json::from_value(value).map_err(|e| e.to_string())?;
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
    fn a_look_saved_with_each_space_becomes_shared() {
        let json = r##"{"NewSpaceAppearance":{"Style":"Classic"},"Spaces":[
            {"Id":"a","Appearance":{"Color":"#112233","Style":"Classic","TintStrength":0.2,"BorderOnly":false}},
            {"Id":"b","Appearance":{"Color":"#445566","Style":"Glass","TintStrength":0.7,"BorderBrightness":0.3}}]}"##;
        let l = Store::parse(json.as_bytes()).unwrap();
        assert_eq!(l.look, Look { tint_strength: 0.7, border_brightness: 0.3, ..Default::default() });
        assert_eq!((l.spaces[0].appearance.color.as_str(), l.spaces[0].appearance.extra.len()), ("#112233", 1));
        assert!(l.extra.is_empty() && l.spaces[1].appearance.extra.is_empty());
        // Once saved, it stays as it is.
        let again = Store::parse(&serde_json::to_vec(&Layout { look: Look { style: Style::Matte, ..l.look.clone() }, ..l }).unwrap());
        assert_eq!(again.unwrap().look.style, Style::Matte);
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
    fn clamps_to_a_display() {
        assert_eq!(Area::new(-30.0, 999.0, 1200.0, 400.0).clamp(800.0, 600.0), Area::new(0.0, 200.0, 800.0, 400.0));
        assert!(!Area::new(0.0, 0.0, 100.0, 100.0).intersects(&Area::new(100.0, 0.0, 10.0, 10.0)));
    }
}
