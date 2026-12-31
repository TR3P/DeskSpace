//! A layout in a file of its own, to go back to or to use on another computer. It has the names of the
//! items, and none of the files.
use crate::layout::{Layout, Store};
use crate::origin;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

const FORMAT: i64 = 1;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Saved {
    desk_space_layout: i64,
    #[serde(default)]
    app: String,
    /// The local time, to show it.
    #[serde(default)]
    date: String,
    layout: Value,
}

#[derive(Debug)]
pub struct Backup {
    pub app: String,
    pub date: String,
    pub layout: Layout,
}

#[derive(Debug, PartialEq)]
pub enum Problem {
    /// A later release made it.
    Newer,
    /// It isn't a layout, or is damaged.
    Unreadable,
}

/// Known folders, with their names in the file. They are elsewhere for another user.
pub type Folders = [(&'static str, String)];

fn each_text(v: &mut Value, change: &impl Fn(&str) -> Option<String>) {
    match v {
        Value::String(s) => {
            if let Some(new) = change(s) {
                *s = new;
            }
        }
        Value::Array(all) => all.iter_mut().for_each(|v| each_text(v, change)),
        Value::Object(all) => all.values_mut().for_each(|v| each_text(v, change)),
        _ => {}
    }
}

/// The text of a file with this layout.
pub fn write(layout: &Layout, folders: &Folders, app: &str, date: &str) -> serde_json::Result<Vec<u8>> {
    // What is only about this computer.
    let layout = Layout { panel_mode: None, shortcuts: Default::default(), ..layout.clone() };
    let mut value = serde_json::to_value(layout)?;
    let mut by_length: Vec<_> = folders.iter().filter(|f| !f.1.trim_end_matches('\\').is_empty()).collect();
    by_length.sort_by_key(|f| std::cmp::Reverse(f.1.len()));
    each_text(&mut value, &|s| by_length.iter().find_map(|(name, path)| origin::follow(s, path, &format!("%{name}%"))));
    serde_json::to_vec_pretty(&Saved { desk_space_layout: FORMAT, app: app.into(), date: date.into(), layout: value })
}

/// Reads such a file, or one of the layouts that the app keeps in its own folder.
pub fn read(bytes: &[u8], folders: &Folders) -> Result<Backup, Problem> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let all: Map<String, Value> = serde_json::from_slice(bytes).map_err(|_| Problem::Unreadable)?;
    let mut saved = match all.get("DeskSpaceLayout").map(Value::as_i64) {
        Some(Some(FORMAT)) => serde_json::from_value(Value::Object(all)).map_err(|_| Problem::Unreadable)?,
        Some(Some(v)) if v > FORMAT => return Err(Problem::Newer),
        None if all.get("Spaces").is_some_and(Value::is_array) => Saved { desk_space_layout: FORMAT, app: String::new(), date: String::new(), layout: Value::Object(all) },
        _ => return Err(Problem::Unreadable),
    };
    if saved.layout.get("Version").and_then(Value::as_i64).is_some_and(|v| v > 1) {
        return Err(Problem::Newer);
    }
    each_text(&mut saved.layout, &|s| folders.iter().find_map(|(name, path)| origin::follow(s, &format!("%{name}%"), path)));
    let text = serde_json::to_vec(&saved.layout).map_err(|_| Problem::Unreadable)?;
    let mut layout = Store::parse(&text).map_err(|_| Problem::Unreadable)?;
    layout.normalize();
    (layout.panel_mode, layout.shortcuts) = (None, Default::default());
    Ok(Backup { app: saved.app, date: saved.date, layout })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{Area, LooseItem, Space};

    fn folders(user: &str) -> Vec<(&'static str, String)> {
        vec![("Profile", format!(r"C:\Users\{user}")), ("Desktop", format!(r"C:\Users\{user}\OneDrive\Desktop")), ("Gone", String::new())]
    }

    fn layout() -> Layout {
        let items = [r"c:\users\ann\onedrive\desktop\Game.lnk", r"C:\Users\Ann\Music\Ö 1.mp3", r"C:\Users\Anna\x", r"D:\a", "::{645FF040}"].map(String::from).to_vec();
        let space = Space { id: "a".into(), name: "Work".into(), items, bounds: Area::new(10.0, 20.0, 300.0, 200.0), monitor_id: "m".into(), gathered: true, ..Default::default() };
        let loose = vec![LooseItem { name: r"C:\Users\Ann\OneDrive\Desktop\b.txt".into(), monitor_id: "m".into(), x: 5.0, y: 6.0 }];
        Layout { spaces: vec![space], loose, containers: true, ..Default::default() }
    }

    #[test]
    fn a_layout_goes_to_a_file_and_back() {
        let mut l = layout();
        l.normalize();
        let bytes = write(&l, &folders("Ann"), "1.0", "today").unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains(r"C:\\Users\\Ann\\"));
        let same = read(&bytes, &folders("Ann")).unwrap();
        assert_eq!((same.app.as_str(), same.date.as_str()), ("1.0", "today"));
        assert_eq!(same.layout.spaces[0].items[1..], l.spaces[0].items[1..]);
        assert_eq!(same.layout.loose, l.loose);
        let other = read(&bytes, &folders("Bob")).unwrap().layout;
        assert_eq!(other.spaces[0].items, [r"C:\Users\Bob\OneDrive\Desktop\Game.lnk", r"C:\Users\Bob\Music\Ö 1.mp3", r"C:\Users\Anna\x", r"D:\a", "::{645FF040}"]);
        assert_eq!(other.spaces[0].bounds, l.spaces[0].bounds);
    }

    #[test]
    fn other_files_are_told_apart() {
        let read = |t: &str| read(t.as_bytes(), &[]);
        assert_eq!(read(r#"{"DeskSpaceLayout":2,"Layout":{}}"#).unwrap_err(), Problem::Newer);
        assert_eq!(read(r#"{"DeskSpaceLayout":1,"Layout":{"Version":2}}"#).unwrap_err(), Problem::Newer);
        for bad in ["", "[]", "{}", r#"{"Spaces":1}"#, r#"{"DeskSpaceLayout":"x"}"#, r#"{"DeskSpaceLayout":1}"#, r#"{"DeskSpaceLayout":1,"Layout":[]}"#, "{\"Spaces\":["] {
            assert_eq!(read(bad).unwrap_err(), Problem::Unreadable, "{bad}");
        }
        // One that the app keeps, also of an older release.
        let old = read("\u{feff}{\"Version\":1,\"Spaces\":[{\"Id\":\"x\",\"Name\":\"Old\"}]}").unwrap();
        assert!(old.layout.spaces[0].name == "Old" && !old.layout.containers && old.date.is_empty());
    }
}
