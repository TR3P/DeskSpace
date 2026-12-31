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
}

impl What {
    /// How many a Space shows at most. Each has a picture in memory.
    pub fn most(self) -> usize {
        match self {
            What::Folder => 500,
            What::Downloads => 50,
            What::Recent => 30,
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
        }
    }

    /// What it says while there is nothing.
    pub fn empty(self) -> &'static str {
        match self {
            What::Folder => "Nothing here",
            What::Downloads => "No downloads yet",
            What::Recent => "No recent files yet",
            What::Apps => "No list of used apps yet",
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
    /// Those that the user left out.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hidden: Vec<String>,
}

impl Shows {
    /// Whether both show the same files. How the folder is recognized doesn't matter.
    pub fn is_same(&self, other: &Shows) -> bool {
        (self.what, &self.folder, self.only, &self.hidden) == (other.what, &other.folder, other.only, &other.hidden)
    }

    pub fn hides(&self, name: &str) -> bool {
        self.hidden.iter().any(|h| h.eq_ignore_ascii_case(name))
    }

    /// Those to show, in order.
    pub fn choose(&self, mut all: Vec<Seen>, by: Option<Sort>) -> Vec<Seen> {
        let mut known = HashSet::new();
        all.retain(|s| {
            let name = s.name.rsplit('\\').next().unwrap_or(&s.name);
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
            fits && !partial && !name.is_empty() && !self.hides(&s.name) && known.insert(s.name.to_lowercase())
        });
        let key = |s: &Seen| {
            let file = s.name.rsplit('\\').next().unwrap_or(&s.name).to_string();
            sort::Key { label: file, kind: extension(&s.name), folder: s.folder, modified: s.time }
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
    pub folder: bool,
    /// When it was last changed, in seconds.
    pub time: u64,
    /// The highest comes first in a list of Windows.
    pub rank: u64,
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

/// A web address as the user typed it, made complete. None if it isn't one.
pub fn address(text: &str) -> Option<String> {
    let text = text.trim();
    let lower = text.to_lowercase();
    let full = match lower.split_once("://") {
        Some(("http" | "https", _)) => text.to_string(),
        Some(_) => return None,
        None => format!("https://{text}"),
    };
    let host = host(&full);
    let valid = !host.is_empty() && !host.starts_with('.') && !host.ends_with('.') && !full.chars().any(|c| c.is_whitespace() || c.is_control());
    // Without a dot, it is a word, except for this computer.
    let known = host.contains('.') || host == "localhost" || lower.contains("://");
    // Something like `mailto:` is not for a browser.
    let odd = text.split(['/', '?', '#']).next().is_some_and(|h| !lower.contains("://") && (h.contains('@') || h.split_once(':').is_some_and(|p| p.1.parse::<u16>().is_err())));
    if !valid || !known || odd {
        return None;
    }
    // The file for it has only plain letters.
    Some(full.bytes().map(|b| if b.is_ascii() { (b as char).to_string() } else { format!("%{b:02X}") }).collect())
}

fn host(address: &str) -> &str {
    let rest = address.split_once("://").map_or(address, |p| p.1);
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    host.rsplit('@').next().unwrap_or_default().split(':').next().unwrap_or_default()
}

/// A name for the file of a web link: the site, and the end of the address.
pub fn link_name(address: &str) -> String {
    let host = host(address);
    let site = host.strip_prefix("www.").unwrap_or(host);
    let path = address.split_once("://").map_or(address, |p| p.1).split(['?', '#']).next().unwrap_or_default();
    let last = path.split('/').skip(1).filter(|p| !p.is_empty()).last().unwrap_or_default();
    let clean = |t: &str| t.chars().map(|c| if c.is_alphanumeric() || "-_. ".contains(c) { c } else { ' ' }).take(60).collect::<String>().trim_matches([' ', '.']).to_string();
    match (clean(site), clean(last)) {
        // A number or a code tells nothing.
        (site, last) if last.is_empty() || last.contains(' ') || last.len() > 40 => site,
        (site, last) => format!("{site} - {last}"),
    }
}

pub fn link_file(address: &str) -> String {
    format!("[InternetShortcut]\r\nURL={address}\r\n")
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
        Seen { name: name.into(), folder, time, rank: time }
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
        s.hidden = vec![r"c:\d\Z".into()];
        assert_eq!(s.choose(some(), None).len(), 3);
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
    fn addresses_are_completed() {
        assert_eq!(address(" github.com/TR3P ").as_deref(), Some("https://github.com/TR3P"));
        assert_eq!(address("http://localhost:8080/a?b=c d"), None);
        assert_eq!(address("localhost:8080").as_deref(), Some("https://localhost:8080"));
        assert_eq!(address("https://ex.org/ä").as_deref(), Some("https://ex.org/%C3%A4"));
        for no in ["", "hello", "file:///C:/a", "javascript:alert(1)", "a b.com", "me@ex.org", "https://", ".com", "mailto:a@b.c"] {
            assert_eq!(address(no), None, "{no}");
        }
        assert_eq!(link_name("https://www.github.com/TR3P/DeskSpace?x=1"), "github.com - DeskSpace");
        assert_eq!(link_name("https://ex.org/"), "ex.org");
        assert_eq!(link_name("https://ex.org/a%20b"), "ex.org");
        assert_eq!((folder_title(r"C:\a\Bilder\"), folder_title(r"D:\")), ("Bilder".into(), "D:".into()));
    }

    #[test]
    fn an_older_layout_is_not_changed() {
        let s: Shows = serde_json::from_str(r#"{"What":"Apps"}"#).unwrap();
        assert_eq!(serde_json::to_string(&s).unwrap(), r#"{"What":"Apps"}"#);
    }
}
