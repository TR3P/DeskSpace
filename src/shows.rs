//! What a Space shows by itself: the files in a folder, or a list that Windows keeps, such as the apps
//! that are used most. Nothing is moved for that, and a desktop item that shows there stays on the desktop
//! too. So each one has a name of its own here: its path, and the Space that shows it.
use crate::layout::Sort;
use crate::origin;
use crate::rules::extension;
use crate::sort;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

const DOCUMENTS: &[&str] = &["pdf", "doc", "docx", "odt", "rtf", "txt", "md", "xls", "xlsx", "ods", "csv", "ppt", "pptx", "odp"];
const PICTURES: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "bmp", "heic", "svg", "tif", "tiff", "psd"];
const MEDIA: &[&str] = &["mp3", "flac", "wav", "ogg", "m4a", "aac", "mp4", "mkv", "mov", "avi", "webm", "wmv"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum What {
    #[default]
    Folder,
    /// The newest files in the folder for downloads.
    Downloads,
    /// The files that were opened last.
    Recent,
    /// The apps that are used most.
    Apps,
    /// What was deleted last, in the Recycle Bin.
    Deleted,
}

impl What {
    /// How many a Space shows at most. Each has a picture in memory.
    pub fn most(self) -> usize {
        match self {
            What::Folder => 500,
            What::Downloads => 50,
            What::Recent => 30,
            What::Deleted => 50,
            What::Apps => 20,
        }
    }

    /// The name for a Space that has none yet. None for a folder, which has its own.
    pub fn title(self) -> Option<&'static str> {
        match self {
            What::Folder => None,
            What::Downloads => Some("Recent downloads"),
            What::Recent => Some("Recent files"),
            What::Apps => Some("Most used apps"),
            What::Deleted => Some("Recently deleted"),
        }
    }

    /// What it says while there is nothing.
    pub fn empty(self) -> &'static str {
        match self {
            What::Folder => "Nothing here",
            What::Downloads => "No downloads yet",
            What::Recent => "No recent files yet",
            What::Apps => "No list of used apps yet",
            What::Deleted => "Nothing deleted",
        }
    }
}

/// Leaves out all other files.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Only {
    Documents,
    Pictures,
    /// Music and videos.
    Media,
    Folders,
}

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Shows {
    pub what: What,
    /// Empty for anything but a folder.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub folder: String,
    /// The number that Windows gave the folder, to find it with another name.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub only: Option<Only>,
}

impl Shows {
    /// Whether both show the same files. How the folder is recognized doesn't matter.
    pub fn is_same(&self, other: &Shows) -> bool {
        (self.what, &self.folder, self.only) == (other.what, &other.folder, other.only)
    }

    /// Those to show, in order.
    pub fn choose(&self, mut all: Vec<Seen>, by: Option<Sort>) -> Vec<Seen> {
        let mut known = HashSet::new();
        all.retain(|s| {
            let name = s.label();
            let kind = extension(&s.name);
            let fits = match self.only.filter(|_| self.what != What::Apps) {
                None => true,
                Some(Only::Folders) => s.folder,
                Some(_) if s.folder => false,
                Some(Only::Documents) => DOCUMENTS.contains(&kind.as_str()),
                Some(Only::Pictures) => PICTURES.contains(&kind.as_str()),
                Some(Only::Media) => MEDIA.contains(&kind.as_str()),
            };
            // Browsers give a file its name when it is complete.
            let partial = self.what == What::Downloads && ["crdownload", "part", "partial", "download", "opdownload", "tmp"].contains(&kind.as_str());
            fits && !partial && !name.is_empty() && known.insert(s.name.to_lowercase())
        });
        let key = |s: &Seen| {
            sort::Key { label: s.label().into(), kind: extension(&s.name), folder: s.folder, modified: s.time }
        };
        let recent = self.what != What::Folder;
        if recent {
            all.sort_by_key(|s| std::cmp::Reverse(s.rank));
            all.truncate(self.what.most());
        }
        if let Some(by) = by.or((!recent).then_some(Sort::Name)) {
            all.sort_by_cached_key(|s| Ordered(by, key(s)));
        }
        all.truncate(self.what.most());
        all
    }
}

struct Ordered(Sort, sort::Key);

impl Ord for Ordered {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        sort::compare(self.0, &self.1, &other.1)
    }
}
impl PartialOrd for Ordered {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl PartialEq for Ordered {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}
impl Eq for Ordered {}

/// Something that a Space could show.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Seen {
    pub name: String,
    /// What it is called, if that isn't the end of its path. Windows gives deleted files another one.
    pub label: String,
    pub folder: bool,
    /// When it was last changed, in seconds.
    pub time: u64,
    /// The highest comes first in a list of Windows.
    pub rank: u64,
}

impl Seen {
    fn label(&self) -> &str {
        if self.label.is_empty() { self.name.rsplit('\\').next().unwrap_or(&self.name) } else { &self.label }
    }
}

/// The name of an item where a Space shows it by itself. No file has a `|` in its name.
pub fn name_in(space: &str, name: &str) -> String {
    format!("{name}|{space}")
}

/// The item itself.
pub fn real(name: &str) -> &str {
    name.split_once('|').map_or(name, |n| n.0)
}

/// The Space that shows it by itself. None for an item that is really there.
pub fn space(name: &str) -> Option<&str> {
    name.split_once('|').map(|n| n.1)
}

/// How often an app was used, from what Windows notes about it. The name there is written with each letter
/// moved by 13 places. Returns the name and a rank, or None for one that was not used.
pub fn usage(name: &str, data: &[u8]) -> Option<(String, u64)> {
    let turn = |c: char| match c {
        'a'..='z' => ((c as u8 - b'a' + 13) % 26 + b'a') as char,
        'A'..='Z' => ((c as u8 - b'A' + 13) % 26 + b'A') as char,
        c => c,
    };
    let number = |at: usize| data.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    // How often it was started, and for how long it was in front, in milliseconds.
    let (count, time) = (number(4)?, number(12)?);
    let name: String = name.chars().map(turn).collect();
    let used = count > 0 || time > 60_000;
    (used && !name.starts_with("UEME_")).then_some((name, (count as u64) << 32 | time as u64))
}

/// The last part of a folder's path, or the drive.
pub fn folder_title(path: &str) -> String {
    let path = path.trim_end_matches('\\');
    origin::folder(path).map_or(path, |f| path[f.len()..].trim_start_matches('\\')).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(name: &str, folder: bool, time: u64) -> Seen {
        Seen { name: name.into(), folder, time, rank: time, ..Default::default() }
    }

    fn names(all: Vec<Seen>) -> Vec<String> {
        all.into_iter().map(|s| s.name.trim_start_matches(r"C:\d\").to_string()).collect()
    }

    fn some() -> Vec<Seen> {
        vec![seen(r"C:\d\b10.txt", false, 5), seen(r"C:\d\b9.png", false, 9), seen(r"C:\d\z", true, 1), seen(r"C:\d\a.crdownload", false, 20), seen(r"C:\D\B9.png", false, 9)]
    }

    #[test]
    fn a_folder_shows_like_in_explorer() {
        let mut s = Shows { folder: r"C:\d".into(), ..Default::default() };
        assert_eq!(names(s.choose(some(), None)), ["z", "a.crdownload", "b9.png", "b10.txt"]);
        assert_eq!(names(s.choose(some(), Some(Sort::Modified))), ["z", "a.crdownload", "b9.png", "b10.txt"]);
        s.only = Some(Only::Documents);
        assert_eq!(names(s.choose(some(), None)), ["b10.txt"]);
        s.only = Some(Only::Folders);
        assert_eq!(names(s.choose(some(), None)), ["z"]);
        s.only = None;
        assert_eq!(s.choose((0..900).map(|i| seen(&format!("{i}"), false, 0)).collect(), None).len(), 500);
    }

    #[test]
    fn downloads_are_complete_and_newest_first() {
        let s = Shows { what: What::Downloads, ..Default::default() };
        assert_eq!(names(s.choose(some(), None)), ["b9.png", "b10.txt", "z"]);
        assert_eq!(names(s.choose(some(), Some(Sort::Name))), ["z", "b9.png", "b10.txt"]);
        let many = s.choose((0..90).map(|i| seen(&format!("f{i}"), false, i)).collect(), Some(Sort::Name));
        assert_eq!((many.len(), many[0].name.as_str()), (50, "f40"));
    }

    #[test]
    fn deleted_files_sort_by_their_old_names() {
        let s = Shows { what: What::Deleted, only: Some(Only::Documents), ..Default::default() };
        let gone = |name: &str, label: &str, time| Seen { label: label.into(), ..seen(name, false, time) };
        let all = || vec![gone(r"C:\d\$R1.txt", "b.txt", 1), gone(r"C:\d\$R2.txt", "c.txt", 3), gone(r"C:\d\$R3.txt", "a.txt", 2), gone(r"C:\d\$R4.png", "d.png", 9)];
        assert_eq!(names(s.choose(all(), None)), ["$R2.txt", "$R3.txt", "$R1.txt"]);
        assert_eq!(names(s.choose(all(), Some(Sort::Name))), ["$R3.txt", "$R1.txt", "$R2.txt"]);
    }

    #[test]
    fn a_shown_item_has_a_name_of_its_own() {
        let n = name_in("id-1", r"C:\d\a.txt");
        assert_eq!((real(&n), space(&n)), (r"C:\d\a.txt", Some("id-1")));
        assert_eq!((real(r"C:\a"), space(r"C:\a")), (r"C:\a", None));
        assert!(origin::is_outside(&name_in("x", r"C:\Desktop\a.txt"), &[r"C:\Desktop".into()]));
    }

    #[test]
    fn use_is_read() {
        let mut data = [0u8; 72];
        data[4] = 3;
        assert_eq!(usage("Zvpebfbsg.Cnvag", &data), Some(("Microsoft.Paint".into(), 3 << 32)));
        assert_eq!(usage("HRZR_PGYFRFFVBA", &data), None);
        assert_eq!(usage("N", &[0; 72]), None);
        assert_eq!(usage("N", &[1; 8]), None);
    }

    #[test]
    fn a_folder_has_a_short_title() {
        assert_eq!((folder_title(r"C:\a\Bilder\"), folder_title(r"D:\")), ("Bilder".into(), "D:".into()));
    }

    #[test]
    fn an_older_layout_is_not_changed() {
        // Items could be hidden before.
        let s: Shows = serde_json::from_str(r#"{"What":"Apps","Hidden":["a"]}"#).unwrap();
        assert_eq!(serde_json::to_string(&s).unwrap(), r#"{"What":"Apps"}"#);
    }
}
