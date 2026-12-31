//! Reads what Spaces show by themselves: a folder, or a list that Windows keeps. On threads of their own,
//! since a folder can be on a slow drive. A folder is looked at every few seconds, because Windows would
//! keep it open to tell about changes, and no app could rename one that it is in.
use super::app::{App, WM_SHOWN};
use super::drops::Load;
use super::icons::{Item, Pidl};
use super::outside::{self, Found};
use super::{app, from_wide, identity, log, rules, wide};
use deskspace_core::layout::Sort;
use deskspace_core::origin;
use deskspace_core::shows::{self, Only, Seen, Shows, What};
use std::collections::HashMap;
use std::os::windows::fs::MetadataExt;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::core::{w, Result, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM};
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::{IDropTarget, DROPEFFECT_COPY, DROPEFFECT_MOVE};
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemServices::{MK_CONTROL, MK_LBUTTON, MK_SHIFT};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// How many ticks of the app are between two looks, and until everything is read again. A folder doesn't
/// tell when only the inside of a file changed.
const LOOK: u32 = 6;
const READ: u32 = 120;
/// The list of used apps takes longer to read, and changes rarely.
const READ_APPS: u32 = 600;

/// What a Space shows now.
pub struct Shown {
    space: String,
    shows: Shows,
    sort: Option<Sort>,
    /// When the folder was last changed, to see whether it has to be read again.
    stamp: Option<SystemTime>,
    files: Vec<Found>,
    /// It is read right now.
    busy: bool,
    /// Something changed meanwhile.
    again: bool,
    /// The folder isn't there.
    gone: bool,
    /// It was read before.
    ready: bool,
}

struct Ask {
    space: String,
    shows: Shows,
    sort: Option<Sort>,
    stamp: Option<SystemTime>,
}

pub struct Answer {
    ask: Ask,
    stamp: Option<SystemTime>,
    /// The number of the folder.
    id: String,
    /// Where the folder is now, if it isn't there anymore.
    moved: Option<String>,
    /// None if nothing changed.
    files: Option<Vec<Found>>,
    gone: bool,
}

fn seconds(t: std::io::Result<SystemTime>) -> u64 {
    t.ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |t| t.as_secs())
}

fn read_folder(path: &str) -> std::io::Result<Vec<Seen>> {
    let mut out = Vec::new();
    for f in std::fs::read_dir(format!("{}\\", path.trim_end_matches('\\')))?.flatten() {
        let Ok(m) = f.metadata() else { continue };
        if m.file_attributes() & (FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0) != 0 {
            continue;
        }
        let time = seconds(m.modified());
        // A download can have the time from its server.
        out.push(Seen { name: f.path().to_string_lossy().into_owned(), folder: m.is_dir(), time, rank: time.max(seconds(m.created())) });
    }
    Ok(out)
}

/// The files that Windows noted as opened last. It keeps a shortcut for each.
fn read_recent(path: &str) -> std::io::Result<Vec<Seen>> {
    let mut links = read_folder(path)?;
    links.sort_by_key(|s| std::cmp::Reverse(s.time));
    let open = |s: Seen| {
        let (name, _) = unsafe { rules::opened_by(&s.name) }.ok()?;
        // One on another computer could take long to answer.
        if !origin::is_file(&name) || outside::is_remote(&name) {
            return None;
        }
        let m = std::fs::metadata(&name).ok().filter(|m| m.is_file())?;
        Some(Seen { name, folder: false, time: seconds(m.modified()), rank: s.time })
    };
    Ok(links.into_iter().take(150).filter_map(open).collect())
}

/// How often apps were used, by their name in the list of the Start menu.
fn read_usage() -> HashMap<String, u64> {
    let path = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\UserAssist\{CEBFF5CD-ACE2-4F4F-9178-9926F41749EA}\Count");
    let (mut out, mut key) = (HashMap::new(), HKEY::default());
    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, path, None, KEY_READ, &mut key).is_err() {
            return out;
        }
        for i in 0..5000 {
            let (mut name, mut len, mut data, mut size) = ([0u16; 1024], 1024, [0u8; 256], 256);
            let read = RegEnumValueW(key, i, Some(PWSTR(name.as_mut_ptr())), &mut len, None, None, Some(data.as_mut_ptr()), Some(&mut size));
            if read == ERROR_MORE_DATA {
                continue;
            }
            if read.is_err() {
                break;
            }
            if let Some((name, rank)) = shows::usage(&from_wide(&name), &data[..(size as usize).min(data.len())]) {
                out.insert(name.to_lowercase(), rank);
            }
        }
        _ = RegCloseKey(key);
    }
    out
}

/// The apps in the Start menu that were used, and how Windows shows them.
unsafe fn read_apps() -> Result<(Vec<Seen>, HashMap<String, Found>)> {
    let usage = read_usage();
    let (mut seen, mut found) = (Vec::new(), HashMap::new());
    if usage.is_empty() {
        return Ok((seen, found));
    }
    let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
    let all: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
    let text = |i: &IShellItem, kind| -> Option<String> {
        let text = i.GetDisplayName(kind).ok()?;
        let out = String::from_utf16_lossy(text.as_wide());
        CoTaskMemFree(Some(text.0 as _));
        Some(out)
    };
    loop {
        let mut next = [None];
        if all.Next(&mut next, None).is_err() {
            break;
        }
        let [Some(item)] = next else { break };
        let (Some(id), Some(label)) = (text(&item, SIGDN_PARENTRELATIVEPARSING), text(&item, SIGDN_NORMALDISPLAY)) else { continue };
        let Some(rank) = usage.get(&id.to_lowercase()).copied() else { continue };
        // Those are always there, or are this app.
        if id.eq_ignore_ascii_case("Microsoft.Windows.Explorer") || id.to_lowercase().ends_with("deskspace.exe") {
            continue;
        }
        let Ok(pidl) = SHGetIDListFromObject(&item).map(Pidl) else { continue };
        let name = format!("{}{id}", origin::APPS);
        seen.push(Seen { name: name.clone(), folder: false, time: 0, rank });
        found.insert(name.clone(), Found { name, pidl, label, missing: false, known: true, modified: 0 });
    }
    Ok((seen, found))
}

unsafe fn answer(ask: Ask) -> Answer {
    let folder = match ask.shows.what {
        What::Folder => ask.shows.folder.clone(),
        What::Downloads => outside::known_folder(&FOLDERID_Downloads).unwrap_or_default(),
        What::Recent => outside::known_folder(&FOLDERID_Recent).unwrap_or_default(),
        What::Apps => String::new(),
    };
    let mut out = Answer { stamp: None, id: String::new(), moved: None, files: None, gone: false, ask };
    let shows = &out.ask.shows;
    if shows.what != What::Apps {
        let Ok(m) = std::fs::metadata(format!("{}\\", folder.trim_end_matches('\\'))) else {
            out.gone = true;
            out.moved = identity::whereabouts(&folder, &shows.id);
            out.files = Some(Vec::new());
            return out;
        };
        out.stamp = m.modified().ok();
        if out.stamp.is_some() && out.stamp == out.ask.stamp {
            return out;
        }
        if shows.what == What::Folder {
            out.id = identity::of(&folder).map(|s| s.id).unwrap_or_default();
        }
    }
    let (seen, mut apps) = match shows.what {
        What::Apps => read_apps().unwrap_or_else(|e| {
            log::add(&format!("The used apps could not be read: {e}"));
            Default::default()
        }),
        What::Recent => (read_recent(&folder).unwrap_or_default(), HashMap::new()),
        _ => (read_folder(&folder).unwrap_or_default(), HashMap::new()),
    };
    let files = shows.choose(seen, out.ask.sort).into_iter().filter_map(|s| {
        let mut f = apps.remove(&s.name).or_else(|| outside::look(&s.name, true)).filter(|f| !f.missing)?;
        f.name = shows::name_in(&out.ask.space, &f.name);
        Some(f)
    });
    out.files = Some(files.collect());
    out
}

fn read(controller: HWND, ask: Ask) {
    let controller = controller.0 as isize;
    std::thread::spawn(move || unsafe {
        _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let done = Box::into_raw(Box::new(answer(ask)));
        if PostMessageW(Some(HWND(controller as _)), WM_SHOWN, WPARAM(0), LPARAM(done as isize)).is_err() {
            drop(Box::from_raw(done));
        }
        CoUninitialize();
    });
}

impl App {
    /// Looks for changes in what Spaces show by themselves. `now` reads all of it.
    pub fn check_shown(&mut self, now: bool) {
        if self.layout.off || !now && self.ticks % LOOK != 0 {
            return;
        }
        let ticks = self.ticks;
        self.shown.retain(|v| self.layout.space(&v.space).is_some_and(|s| s.shows.is_some() && !s.hidden));
        for s in self.layout.shown_spaces() {
            let Some(shows) = &s.shows else { continue };
            let at = self.shown.iter().position(|v| v.space == s.id).unwrap_or_else(|| {
                self.shown.push(Shown { space: s.id.clone(), shows: shows.clone(), sort: s.sort, stamp: None, files: Vec::new(), busy: false, again: true, gone: false, ready: false });
                self.shown.len() - 1
            });
            let v = &mut self.shown[at];
            let changed = !v.shows.is_same(shows) || v.sort != s.sort;
            let all = now || changed || v.again || ticks % if shows.what == What::Apps { READ_APPS } else { READ } == 0;
            if v.busy {
                v.again |= now || changed;
                continue;
            }
            if shows.what == What::Apps && !all {
                continue;
            }
            (v.busy, v.again) = (true, false);
            (v.shows, v.sort) = (shows.clone(), s.sort);
            let stamp = v.stamp.filter(|_| !all);
            read(self.controller, Ask { space: s.id.clone(), shows: shows.clone(), sort: s.sort, stamp });
        }
    }

    /// Takes over what was read.
    pub fn shown_read(&mut self, a: Answer) {
        self.keep_scroll(&a.ask.space);
        let Some(v) = self.shown.iter_mut().find(|v| v.space == a.ask.space) else { return };
        v.busy = false;
        let same = |s: &deskspace_core::layout::Space| s.shows.as_ref().is_some_and(|w| w.is_same(&a.ask.shows)) && s.sort == a.ask.sort;
        let Some(s) = self.layout.space_mut(&a.ask.space) else { return };
        if !same(s) {
            // It shows something else by now.
            return self.check_shown(true);
        }
        let (mut save, mut moved) = (false, false);
        if let Some(shows) = &mut s.shows {
            if !a.id.is_empty() && shows.id != a.id {
                (shows.id, save) = (a.id, true);
            }
            if let Some(to) = a.moved {
                (shows.folder, save, moved) = (to, true, true);
            }
        }
        if let Some(files) = a.files.filter(|_| !moved) {
            v.stamp = a.stamp;
            let old = |f: &Found| v.files.iter().find(|o| o.name == f.name);
            let written: Vec<_> = files.iter().filter(|f| old(f).is_some_and(|o| o.modified != f.modified)).map(|f| f.name.clone()).collect();
            let same = v.ready && v.gone == a.gone && v.files.len() == files.len()
                && v.files.iter().zip(&files).all(|(a, b)| (&a.name, &a.label, a.modified) == (&b.name, &b.label, b.modified));
            (v.files, v.gone, v.ready) = (files, a.gone, true);
            if !same {
                self.items.draw_again(written);
                self.read_soon();
                self.redraw_spaces(Some(&a.ask.space));
            }
        }
        if save {
            self.save();
        }
        if moved || self.shown.iter().any(|v| v.again && !v.busy) {
            self.check_shown(true);
        }
    }

    /// The items that a Space shows without having them, in order: those of other Spaces, and what it shows by itself.
    pub fn shown_in(&self, id: &str) -> impl Iterator<Item = &Found> {
        self.layout.space(id).into_iter().flat_map(|s| {
            let files = s.shows.as_ref().and_then(|_| self.shown.iter().find(|v| v.space == s.id)).into_iter().flat_map(|v| &v.files);
            let is_own = |f: &Found| s.items.iter().chain(&s.also).any(|i| i.eq_ignore_ascii_case(shows::real(&f.name)));
            let twin = |n: &String| self.items.twins.iter().find(|f| shows::real(&f.name) == n && shows::space(&f.name) == Some(&s.id));
            s.also.iter().filter_map(twin).chain(files.filter(move |f| !is_own(f)))
        })
    }

    pub fn shown_items(&self) -> Vec<Item> {
        let item = |f: &Found| Item { pidl: f.pidl.clone(), name: f.name.clone(), label: f.label.clone(), outside: true, missing: f.missing, at: (0, 0) };
        self.layout.shown_spaces().flat_map(|s| self.shown_in(&s.id)).map(item).collect()
    }

    /// What an empty Space says that shows something by itself.
    pub fn empty_text(&self, id: &str) -> Option<&'static str> {
        let what = self.layout.space(id)?.shows.as_ref()?.what;
        let v = self.shown.iter().find(|v| v.space == id).filter(|v| v.ready)?;
        Some(if v.gone { "This folder isn't there now" } else { what.empty() })
    }

    /// Changes what a Space shows by itself, as one step to undo.
    pub fn show_in(&mut self, id: &str, change: impl FnOnce(&mut Option<Shows>)) {
        self.step(|a| {
            let Some(s) = a.layout.space_mut(id) else { return };
            let before = s.shows.clone();
            change(&mut s.shows);
            let title = |w: &Option<Shows>| w.as_ref().map(|w| w.what.title().map_or_else(|| shows::folder_title(&w.folder), String::from));
            // A name that nobody typed follows.
            if s.name == "New Space" || Some(&s.name) == title(&before).as_ref() {
                s.name = title(&s.shows).unwrap_or_else(|| "New Space".into());
            }
        });
        self.views.iter_mut().filter(|v| v.id == id).for_each(|v| v.scroll = 0);
        self.save();
        self.shown_changed();
        self.redraw_spaces(Some(id));
    }

    pub fn shown_changed(&mut self) {
        self.check_shown(true);
        self.read_items();
        self.place_items();
    }

    /// Whether files that are dropped on a Space could be meant for the folder that it shows.
    pub fn is_folder_space(&self, id: &str) -> bool {
        self.layout.space(id).and_then(|s| s.shows.as_ref()).is_some_and(|s| s.what == What::Folder)
    }

    /// Asks what to do with files that were dropped on such a Space.
    pub fn ask_about_folder(&mut self, names: Vec<String>, id: &str, at: (i32, i32)) {
        self.into_folder = Some((names, id.into(), at));
        app::post(app::WM_INTO_FOLDER, self.controller);
    }

    /// Makes a file for a web link, and puts it in a Space.
    pub fn add_link(&mut self, id: &str, text: &str) {
        let Some(address) = shows::address(text) else {
            return self.tell("That isn't the address of a web page. It looks like example.com or https://example.com/page.");
        };
        let folder = self.links_folder();
        let (name, content) = (shows::link_name(&address), shows::link_file(&address));
        let paths = (1..1000).map(|n| folder.join(if n == 1 { format!("{name}.url") } else { format!("{name} ({n}).url") }));
        let is_free = |p: &std::path::PathBuf| std::fs::read(p).map_or(!p.exists(), |c| c == content.as_bytes());
        let Some(path) = paths.into_iter().find(is_free) else { return };
        let made = std::fs::create_dir_all(&folder).and_then(|_| if path.exists() { Ok(()) } else { std::fs::write(&path, content) });
        if let Err(e) = made {
            log::add(&format!("A web link could not be saved: {e}"));
            return self.tell("The web link could not be saved.");
        }
        self.add_to_space(id, vec![path.to_string_lossy().into_owned()]);
    }
}

const SHOW_ITEMS: usize = 40;
const SHOW_FOLDER: usize = 41;
const SHOW_DOWNLOADS: usize = 42;
const SHOW_RECENT: usize = 43;
const SHOW_APPS: usize = 44;
const SHOW_HIDDEN: usize = 45;
const OPEN_FOLDER: usize = 46;
const ONLY: usize = 50;
const KINDS: [(Option<Only>, PCWSTR); 5] = [
    (None, w!("All files")), (Some(Only::Documents), w!("Only documents")), (Some(Only::Pictures), w!("Only pictures")),
    (Some(Only::Media), w!("Only music and videos")), (Some(Only::Folders), w!("Only folders")),
];

/// The menu for what a Space shows by itself. The menu that it goes into destroys it.
pub unsafe fn menu(shows: Option<&Shows>) -> Result<HMENU> {
    let menu = CreatePopupMenu()?;
    let what = shows.map(|s| s.what);
    let folder = shows.filter(|s| s.what == What::Folder).map(|s| shows::folder_title(&s.folder).replace('&', "&&"));
    let folder = wide(&folder.map_or("A folder...".into(), |f| format!("A folder ({f})...")));
    let all = [
        (SHOW_ITEMS, None, w!("Only what I put in")), (SHOW_FOLDER, Some(What::Folder), PCWSTR(folder.as_ptr())), (SHOW_DOWNLOADS, Some(What::Downloads), w!("Recent downloads")),
        (SHOW_RECENT, Some(What::Recent), w!("Recent files")), (SHOW_APPS, Some(What::Apps), w!("Most used apps")),
    ];
    for (i, (id, of, text)) in all.into_iter().enumerate() {
        _ = AppendMenuW(menu, MF_STRING, id, text);
        if of == what {
            _ = CheckMenuRadioItem(menu, 0, i as u32, i as u32, MF_BYPOSITION.0);
        }
    }
    let Some(shows) = shows else { return Ok(menu) };
    if shows.what != What::Apps {
        _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let first = GetMenuItemCount(Some(menu)) as u32;
        for (i, (only, text)) in KINDS.into_iter().enumerate() {
            _ = AppendMenuW(menu, MF_STRING, ONLY + i, text);
            if only == shows.only {
                _ = CheckMenuRadioItem(menu, first, first + i as u32, first + i as u32, MF_BYPOSITION.0);
            }
        }
    }
    if matches!(shows.what, What::Folder | What::Downloads) || !shows.hidden.is_empty() {
        _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
    }
    if matches!(shows.what, What::Folder | What::Downloads) {
        _ = AppendMenuW(menu, MF_STRING, OPEN_FOLDER, w!("Open in File Explorer"));
    }
    if !shows.hidden.is_empty() {
        let text = wide(&format!("Show hidden items again ({})", shows.hidden.len()));
        _ = AppendMenuW(menu, MF_STRING, SHOW_HIDDEN, PCWSTR(text.as_ptr()));
    }
    Ok(menu)
}

/// Does what was chosen in that menu. The app must not be borrowed. Returns false if it was not from there.
pub fn chosen(owner: HWND, id: &str, command: usize) -> bool {
    let set = |what: What, folder: String| {
        app::with(|a| a.show_in(id, |s| {
            if s.as_ref().is_none_or(|s| s.what != what || s.folder != folder) {
                *s = Some(Shows { what, folder, ..Default::default() });
            }
        }))
    };
    match command {
        SHOW_ITEMS => _ = app::with(|a| a.show_in(id, |s| *s = None)),
        SHOW_FOLDER => {
            if let Some(folder) = unsafe { rules::pick_folder(owner, w!("Show the files of this folder")) } {
                set(What::Folder, folder);
            }
        }
        SHOW_DOWNLOADS => _ = set(What::Downloads, String::new()),
        SHOW_RECENT => _ = set(What::Recent, String::new()),
        SHOW_APPS => _ = set(What::Apps, String::new()),
        SHOW_HIDDEN => _ = app::with(|a| a.show_in(id, |s| s.iter_mut().for_each(|s| s.hidden.clear()))),
        OPEN_FOLDER => {
            let shows = app::with(|a| a.layout.space(id).and_then(|s| s.shows.clone())).flatten();
            let folder = shows.and_then(|s| if s.what == What::Downloads { outside::known_folder(&FOLDERID_Downloads) } else { Some(s.folder) });
            if let Some(folder) = folder.map(|f| wide(&f)) {
                unsafe { _ = ShellExecuteW(None, w!("explore"), PCWSTR(folder.as_ptr()), None, None, SW_SHOWNORMAL) };
            }
        }
        c => {
            let Some((only, _)) = c.checked_sub(ONLY).and_then(|i| KINDS.get(i)) else { return false };
            app::with(|a| a.show_in(id, |s| s.iter_mut().for_each(|s| s.only = *only)));
        }
    }
    true
}

const MOVE: usize = 1;
const COPY: usize = 2;
const REFER: usize = 3;

/// Asks what to do with files that were dropped on a Space that shows a folder. It never moves any by
/// itself. The app must not be borrowed.
pub fn ask_where(owner: HWND) {
    let asked = app::with(|a| {
        let (names, id, at) = a.into_folder.take()?;
        let folder = a.layout.space(&id)?.shows.as_ref()?.folder.clone();
        Some((names, id, at, folder))
    });
    let Some((names, id, at, folder)) = asked.flatten() else { return };
    let title = shows::folder_title(&folder).replace('&', "&&");
    // Those that are there already can only be put in the Space too.
    let there = names.iter().all(|n| origin::folder(n).is_some_and(|f| f.eq_ignore_ascii_case(folder.trim_end_matches('\\'))));
    let files = names.iter().all(|n| origin::is_file(n));
    let chosen = unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        if files && !there {
            for (id, verb) in [(MOVE, "Move"), (COPY, "Copy")] {
                let text = wide(&format!("{verb} to the folder \u{201C}{title}\u{201D}"));
                _ = AppendMenuW(menu, MF_STRING, id, PCWSTR(text.as_ptr()));
            }
        }
        _ = AppendMenuW(menu, MF_STRING, REFER, w!("Only show in this Space"));
        _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        _ = AppendMenuW(menu, MF_STRING, 0, w!("Cancel"));
        let chosen = outside::track(owner, menu);
        _ = DestroyMenu(menu);
        chosen
    };
    let (effect, keys) = match chosen {
        MOVE => (DROPEFFECT_MOVE, MK_SHIFT),
        COPY => (DROPEFFECT_COPY, MK_CONTROL),
        REFER => {
            app::with(|a| a.add_to_space(&id, names));
            return;
        }
        _ => return,
    };
    let items: Vec<_> = names.iter().filter_map(|n| outside::parse(n)).collect();
    let (Ok(data), Some(to)) = (outside::data(&items), outside::parse(&folder)) else { return };
    let mut load = Load::only(data, effect);
    if load.accepts(None, || outside::target::<IDropTarget>(&to).ok(), keys | MK_LBUTTON, at) {
        // Windows moves or copies them, with its own questions and undo.
        load.finish(keys, at);
    }
    app::with(|a| {
        a.dropped();
        a.look_again(&names);
        a.check_shown(true);
    });
}
