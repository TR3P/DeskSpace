//! Files in Spaces that are not on the desktop. A Space only refers to them, so nothing here moves
//! them. Explorer doesn't list them, so they are looked up here, and have a menu of their own: the one
//! that Windows hands to other apps, since only Explorer can open its newer one.
use super::app::{cursor, with, App, WM_FOUND};
use super::drops::{Load, ANY};
use super::icons::Pidl;
use super::{dialog, from_wide, identity, log, wide};
use deskspace_core::layout::Source;
use deskspace_core::shortcut::Action;
use deskspace_core::{origin, shows};
use std::cell::RefCell;
use std::collections::HashMap;
use std::mem::ManuallyDrop;
use std::time::{Duration, SystemTime};
use windows::core::{w, Interface, Result, PCSTR, PCWSTR, PSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::GetDriveTypeW;
use windows::Win32::System::Com::*;
use windows::Win32::System::WindowsProgramming::DRIVE_REMOTE;
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::{DROPEFFECT, DROPEFFECT_LINK, DROPEFFECT_MOVE};
use windows::Win32::System::SystemServices::{MK_CONTROL, MK_LBUTTON, MK_SHIFT, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_SHIFT};
use windows::Win32::UI::Shell::Common::{ITEMIDLIST, STRRET};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// A file that a Space refers to.
#[derive(Clone)]
pub struct Found {
    pub name: String,
    pub pidl: Pidl,
    pub label: String,
    /// It isn't there now. Its drive can also be disconnected.
    pub missing: bool,
    /// It could be opened to ask for its number. Changes when the file comes or goes.
    pub known: bool,
    /// When it was last changed, in seconds. 0 if that isn't known.
    pub modified: u64,
}

/// A file to look up.
pub struct Ask {
    pub name: String,
    /// How it was recognized before. Empty if it is new here.
    pub id: String,
    /// Only its number is needed, to see whether it is still there.
    pub brief: bool,
}

/// What was looked up.
pub struct Answer {
    pub name: String,
    pub brief: bool,
    /// None if it isn't there.
    pub source: Option<Source>,
    /// Where it is now, if it was renamed or moved.
    pub moved: Option<String>,
    /// None if Windows can't tell anything about the name.
    pub found: Option<Found>,
}

/// Looks files up on threads of their own, one for each drive, since one that is gone can take long.
pub fn find(controller: HWND, asked: Vec<Ask>) {
    let mut roots: HashMap<String, Vec<Ask>> = HashMap::new();
    for a in asked {
        roots.entry(origin::root(&a.name)).or_default().push(a);
    }
    let controller = controller.0 as isize;
    for asked in roots.into_values() {
        std::thread::spawn(move || unsafe {
            _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let found: Vec<_> = asked.into_iter().map(|a| answer(a)).collect();
            let found = Box::into_raw(Box::new(found));
            if PostMessageW(Some(HWND(controller as _)), WM_FOUND, WPARAM(0), LPARAM(found as isize)).is_err() {
                drop(Box::from_raw(found));
            }
            CoUninitialize();
        });
    }
}

unsafe fn answer(a: Ask) -> Answer {
    let source = identity::of(&a.name);
    // Its own path comes first. Many apps save a file by putting a new one in its place.
    let moved = if source.is_none() { identity::whereabouts(&a.name, &a.id) } else { None };
    let found = if a.brief { None } else { look(&a.name, source.is_some()) };
    Answer { source, moved, found, name: a.name, brief: a.brief }
}

pub unsafe fn look(name: &str, known: bool) -> Option<Found> {
    let path = wide(name);
    let mut pidl = std::ptr::null_mut();
    let there = SHParseDisplayName(PCWSTR(path.as_ptr()), None, &mut pidl, 0, None).is_ok() && !pidl.is_null();
    if !there {
        // Doesn't look at the disk.
        pidl = SHSimpleIDListFromPath(PCWSTR(path.as_ptr()));
        if pidl.is_null() {
            return None;
        }
    }
    let pidl = Pidl(pidl);
    let shown = SHGetNameFromIDList(pidl.0, SIGDN_NORMALDISPLAY).ok().map(|n| {
        let label = n.to_string().unwrap_or_default();
        CoTaskMemFree(Some(n.0 as _));
        label
    });
    let file = || name.trim_end_matches('\\').rsplit('\\').next().unwrap_or(name).to_string();
    let label = shown.filter(|l| there && !l.is_empty()).unwrap_or_else(file);
    Some(Found { name: name.into(), pidl, label, missing: !there, known, modified: if there { modified(name) } else { 0 } })
}

/// How Windows names something, if it is there.
pub fn parse(name: &str) -> Option<Pidl> {
    let (path, mut pidl) = (wide(name), std::ptr::null_mut());
    let there = unsafe { SHParseDisplayName(PCWSTR(path.as_ptr()), None, &mut pidl, 0, None) }.is_ok() && !pidl.is_null();
    there.then(|| Pidl(pidl))
}

/// A time in seconds, like the clock. 0 if that isn't known.
pub fn seconds(t: std::io::Result<SystemTime>) -> u64 {
    t.ok().and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok()).map_or(0, |t| t.as_secs())
}

/// When a file was last changed, in seconds. 0 if that isn't known.
pub fn modified(name: &str) -> u64 {
    seconds(std::fs::metadata(name).and_then(|m| m.modified()))
}

/// The folders whose files Windows shows on the desktop.
pub fn desktops() -> Vec<String> {
    [FOLDERID_Desktop, FOLDERID_PublicDesktop].iter().filter_map(known_folder).collect()
}

pub fn known_folder(id: &windows::core::GUID) -> Option<String> {
    unsafe {
        let path = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let out = path.to_string().ok();
        CoTaskMemFree(Some(path.0 as _));
        out
    }
}

/// Whether an app only put a file there to drag it, and can delete it any time.
pub fn is_temporary(path: &str) -> bool {
    let temp = std::env::temp_dir();
    let long = std::fs::canonicalize(&temp).unwrap_or_else(|_| temp.clone());
    let long = long.to_string_lossy();
    [&*temp.to_string_lossy(), long.trim_start_matches(r"\\?\")].iter().any(|t| origin::is_below(path, t))
}

/// Whether a file is on another computer.
pub fn is_remote(name: &str) -> bool {
    let drive = wide(&(origin::root(name) + "\\"));
    name.starts_with('\\') || unsafe { GetDriveTypeW(PCWSTR(drive.as_ptr())) } == DRIVE_REMOTE
}

unsafe fn array(items: &[Pidl]) -> Result<IShellItemArray> {
    let items: Vec<_> = items.iter().map(|p| p.0 as *const ITEMIDLIST).collect();
    SHCreateShellItemArrayFromIDLists(&items)
}

/// The files, for dragging or copying them. They can be in different folders.
pub fn data(items: &[Pidl]) -> Result<IDataObject> {
    unsafe { array(items)?.BindToHandler(None, &BHID_DataObject) }
}

/// The Recycle Bin.
pub fn bin() -> Option<Pidl> {
    unsafe { SHGetKnownFolderIDList(&FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT.0 as u32, None) }.ok().map(Pidl)
}

/// What a file takes dragged files with.
pub fn target<T: Interface>(item: &Pidl) -> Result<T> {
    unsafe { SHCreateItemFromIDList::<IShellItem>(item.0)?.BindToHandler(None, &BHID_SFUIObject) }
}

/// Opens a window of Explorer with the file selected.
pub fn reveal(pidl: Pidl) {
    std::thread::spawn(move || unsafe {
        let pidl = pidl;
        _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        if let Err(e) = SHOpenFolderAndSelectItems(pidl.0, None, 0) {
            log::add(&format!("A file could not be shown in Explorer: {e}"));
        }
        // Explorer can forget to select it in a folder that it loads for the first time. Asked again, it
        // uses the same window.
        std::thread::sleep(Duration::from_millis(700));
        let mut class = [0; 32];
        let len = GetClassNameW(GetForegroundWindow(), &mut class);
        if from_wide(&class[..len as usize]) == "CabinetWClass" {
            _ = SHOpenFolderAndSelectItems(pidl.0, None, 0);
        }
        CoUninitialize();
    });
}

/// What a menu is about.
pub struct Subject {
    /// All selected items. Not only those from outside.
    pub items: Vec<Pidl>,
    pub names: Vec<String>,
    /// Those from outside.
    pub outside: Vec<Found>,
}

const REMOVE: usize = 1;
const SHOW: usize = 2;
const RETRY: usize = 3;
const SHORTCUT: usize = 4;
const START: usize = 5;
const LOCATE: usize = 6;
const COLLECT: usize = 7;
const DELETE: usize = 8;
/// The entries of Windows come after ours.
const FIRST: u32 = 100;
const LAST: u32 = 0x7FFF;

thread_local! {
    /// The menu that is open. It draws some of its entries itself.
    static OPEN: RefCell<Option<IContextMenu3>> = const { RefCell::new(None) };
}

/// Hands messages to the open menu of files. Returns None if it is not for that.
pub fn menu_message(msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    if !matches!(msg, WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM | WM_MENUCHAR) {
        return None;
    }
    let menu = OPEN.with_borrow(|m| m.clone())?;
    let mut out = LRESULT(0);
    unsafe { menu.HandleMenuMsg2(msg, wp, lp, Some(&mut out)) }.ok()?;
    Some(out)
}

/// Shows a menu at the pointer, and returns what was chosen.
/// `corner` is the top right one of the menu. Without it, the menu opens at the pointer.
pub unsafe fn track(owner: HWND, menu: HMENU, corner: Option<(i32, i32)>) -> usize {
    track_at(owner, menu, corner.unwrap_or_else(cursor), corner.is_some())
}

unsafe fn track_at(owner: HWND, menu: HMENU, (x, y): (i32, i32), to_left: bool) -> usize {
    let side = if to_left { TPM_RIGHTALIGN } else { TPM_LEFTALIGN };
    // Without this, the menu would stay open after a click elsewhere.
    _ = SetForegroundWindow(owner);
    let cmd = TrackPopupMenuEx(menu, (TPM_RETURNCMD | TPM_RIGHTBUTTON | side).0, x, y, owner, None);
    _ = PostMessageW(Some(owner), WM_NULL, WPARAM(0), LPARAM(0));
    cmd.0 as usize
}

/// Opens the menu of files that are not on the desktop. The app must not be borrowed, because messages
/// keep arriving while it is open.
pub fn show_menu(owner: HWND, at: Option<(i32, i32)>) {
    let Some(s) = with(App::menu_subject).flatten() else { return };
    let names: Vec<_> = s.outside.iter().map(|f| f.name.clone()).collect();
    let missing = s.outside.iter().any(|f| f.missing);
    // These are like in File Explorer, so their menu is only that of Windows.
    let plain = with(|a| names.iter().all(|n| a.is_shown(n))) == Some(true);
    let (mut rename, mut delete) = (false, false);
    let keys = with(|a| a.layout.shortcuts.get(Action::Group)).flatten().map(|k| format!("\t{}", k.keys().join("+")));
    let collect = wide(&format!("New Space from selection{}", keys.unwrap_or_default()));
    let chosen = unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        if !plain {
            _ = AppendMenuW(menu, MF_STRING, REMOVE, w!("Remove from Space"));
            _ = AppendMenuW(menu, MF_STRING, COLLECT, PCWSTR(collect.as_ptr()));
        }
        if missing {
            _ = AppendMenuW(menu, MF_STRING, RETRY, w!("Look for it again"));
            if s.outside.len() == 1 {
                _ = AppendMenuW(menu, MF_STRING, LOCATE, w!("Find it..."));
            }
        } else if !plain && s.outside.len() == 1 && !origin::is_app(&names[0]) {
            _ = AppendMenuW(menu, MF_STRING, SHOW, w!("Show in File Explorer"));
        }
        let shell = (!missing).then(|| shell_menu(&s.items, menu, plain)).and_then(|m| m.inspect_err(|e| log::add(&format!("Menu of a file: {e}"))).ok());
        if shell.is_none() && !missing {
            // Windows has none for files of different folders together.
            _ = InsertMenuW(menu, 0, MF_BYPOSITION | MF_STRING, START, w!("Open"));
            if plain {
                _ = AppendMenuW(menu, MF_STRING, DELETE, w!("Delete"));
            }
        }
        OPEN.replace(shell.as_ref().and_then(|m| m.cast().ok()));
        let chosen = track_at(owner, menu, at.unwrap_or_else(cursor), false);
        OPEN.take();
        if let Some(shell) = shell.filter(|_| chosen >= FIRST as usize) {
            // Windows leaves this to the app that shows the menu.
            let verb = verb(&shell, chosen as u32 - FIRST);
            // What is in the Recycle Bin is deleted for good, with the question of Windows.
            (rename, delete) = (verb.as_deref() == Some("rename"), verb.as_deref() == Some("delete") && !names.iter().any(|n| origin::is_recycled(n)));
            if rename || delete {
                // Below, with a box at the item, or with a note for undoing it.
            } else if let Err(e) = invoke(&shell, owner, chosen - FIRST as usize) {
                log::add(&format!("Menu of a file: {e}"));
            }
        }
        _ = DestroyMenu(menu);
        chosen
    };
    let picked = if chosen == LOCATE { names.first().and_then(|n| locate(owner, n)) } else { None };
    if chosen == SHOW {
        s.outside.iter().take(1).for_each(|f| reveal(f.pidl.clone()));
    }
    with(|a| {
        a.end_menu();
        // The menu had the keyboard. Its keys go to the items again, unless another window has them now.
        if [0, REMOVE, RETRY].contains(&chosen) && unsafe { GetForegroundWindow() } == owner {
            a.come_to_front();
        }
        match chosen {
            REMOVE => a.remove_from_space(&names),
            COLLECT => a.collect(),
            DELETE => a.delete_files(&names, false),
            START => s.names.iter().for_each(|n| a.open_item(n)),
            0 | SHOW => {}
            LOCATE => {
                if let (Some(n), Some(to)) = (names.first(), &picked) {
                    a.replace_file(n, to);
                }
            }
            _ if delete => a.delete_files(&names, unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0),
            _ if rename => names.iter().take(1).for_each(|n| a.rename_file(n)),
            // It can be gone or have another name now.
            _ => a.look_again(&names),
        }
    });
}

unsafe fn shell_menu(items: &[Pidl], menu: HMENU, plain: bool) -> Result<IContextMenu> {
    let shell: IContextMenu = array(items)?.BindToHandler(None, &BHID_SFUIObject)?;
    let ours = GetMenuItemCount(Some(menu));
    if ours > 0 {
        AppendMenuW(menu, MF_SEPARATOR, 0, None)?;
    }
    let flags = if items.len() == 1 { CMF_CANRENAME } else { CMF_NORMAL };
    shell.QueryContextMenu(menu, GetMenuItemCount(Some(menu)) as u32, FIRST, LAST, flags).ok()?;
    if plain {
        return Ok(shell);
    }
    // Told apart from taking it out of the Space.
    for i in ours + 1..GetMenuItemCount(Some(menu)) {
        let id = GetMenuItemID(menu, i);
        if (FIRST..=LAST).contains(&id) && verb(&shell, id - FIRST).as_deref() == Some("delete") {
            _ = ModifyMenuW(menu, i as u32, MF_BYPOSITION | MF_STRING, id as usize, w!("Delete original file"));
        }
    }
    Ok(shell)
}

unsafe fn verb(menu: &IContextMenu, id: u32) -> Option<String> {
    let mut text = [0u16; 64];
    menu.GetCommandString(id as usize, GCS_VERBW, None, PSTR(text.as_mut_ptr() as _), text.len() as u32 - 1).ok()?;
    Some(from_wide(&text))
}

unsafe fn invoke(menu: &IContextMenu, owner: HWND, id: usize) -> Result<()> {
    let info = CMINVOKECOMMANDINFOEX {
        cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32,
        fMask: SEE_MASK_UNICODE | CMIC_MASK_PTINVOKE,
        hwnd: owner,
        lpVerb: PCSTR(id as _),
        lpVerbW: PCWSTR(id as _),
        nShow: SW_SHOWNORMAL.0,
        ptInvoke: { let (x, y) = cursor(); POINT { x, y } },
        ..Default::default()
    };
    menu.InvokeCommand(&info as *const _ as _)
}

/// Asks where a missing file is now. The app must not be borrowed.
fn locate(owner: HWND, name: &str) -> Option<String> {
    let folder = with(|a| a.layout.source(name).map(|s| s.folder)).flatten().unwrap_or_else(|| std::path::Path::new(name).extension().is_none());
    let start = origin::folders(name).find_map(|f| unsafe {
        let path = wide(&format!("{f}\\"));
        SHCreateItemFromParsingName::<_, _, IShellItem>(PCWSTR(path.as_ptr()), None).ok()
    });
    let title = format!("Find \u{201c}{}\u{201d}", name.rsplit('\\').next().unwrap_or(name));
    // A shortcut is meant itself, not what it opens.
    let options = FOS_NODEREFERENCELINKS | if folder { FOS_PICKFOLDERS } else { FOS_FILEMUSTEXIST };
    unsafe {
        dialog::pick(owner, &title, false, options, |dialog| {
            dialog.SetOkButtonLabel(w!("Use this"))?;
            _ = SetForegroundWindow(owner);
            start.map_or(Ok(()), |start| dialog.SetFolder(&start))
        })
    }
}

/// The folder that a file is in, and its ID there.
unsafe fn parent(pidl: &Pidl) -> Result<(IShellFolder, *mut ITEMIDLIST)> {
    let mut last = std::ptr::null_mut();
    let folder = SHBindToParent(pidl.0, Some(&mut last))?;
    Ok((folder, last))
}

/// The name that can be changed. Windows can leave the extension out of it.
pub fn editable(pidl: &Pidl) -> Option<String> {
    unsafe {
        let name = SHCreateItemFromIDList::<IShellItem>(pidl.0).ok()?.GetDisplayName(SIGDN_PARENTRELATIVEEDITING).ok()?;
        let out = name.to_string().ok();
        CoTaskMemFree(Some(name.0 as _));
        out
    }
}

/// Only lets a box take what can be in the name of a file.
pub fn limit(edit: HWND, pidl: &Pidl) {
    unsafe { _ = parent(pidl).and_then(|p| SHLimitInputEdit(edit, &p.0)) };
}

/// Gives a file the name that was typed. Windows does that, with its own questions and messages, and
/// can undo it. The app must not be borrowed.
pub fn rename(owner: HWND) {
    let Some((found, name)) = with(App::take_new_name).flatten() else { return };
    let name = wide(&name);
    let mut new = std::ptr::null_mut();
    let done = unsafe {
        parent(&found.pidl).and_then(|(folder, id)| folder.SetNameOf(Some(owner), id, PCWSTR(name.as_ptr()), SHGDNF(SHGDN_FOREDITING.0 | SHGDN_INFOLDER.0), Some(&mut new)))
    };
    let new = (!new.is_null()).then(|| Pidl(new));
    if let Err(e) = &done {
        // Windows has told why, or it was cancelled.
        log::add(&format!("A file was not renamed: {e}"));
    }
    let to = new.filter(|_| done.is_ok()).and_then(|new| unsafe {
        let (folder, _) = parent(&found.pidl).ok()?;
        let mut text = STRRET::default();
        folder.GetDisplayNameOf(new.0, SHGDN_FORPARSING, &mut text).ok()?;
        let mut path = windows::core::PWSTR::null();
        StrRetToStrW(&mut text, Some(new.0), &mut path).ok()?;
        let out = path.to_string().ok();
        CoTaskMemFree(Some(path.0 as _));
        out
    });
    with(|a| a.file_renamed(&found.name, to.as_deref()));
}

/// Something to do with files while the app is not borrowed, because Windows can ask questions.
pub enum Work {
    /// To the Recycle Bin, or for good.
    Delete(Vec<(String, Pidl)>, bool),
    /// The default of its menu, for something that isn't a file now.
    Open(Pidl),
}

/// Does what was noted.
pub fn work(owner: HWND) {
    match with(|a| a.next_work()).flatten() {
        Some(Work::Delete(files, forever)) => {
            let before = super::shows::bin_stamp();
            if let Err(e) = unsafe { delete(owner, &files, forever) } {
                log::add(&format!("Deleting: {e}"));
            }
            // Only what went to the Recycle Bin can be undone. Windows can have asked about the rest.
            let kept = super::shows::bin_stamp() != before;
            let gone = files.iter().any(|f| !std::path::Path::new(shows::real(&f.0)).exists());
            let names: Vec<_> = files.into_iter().map(|f| f.0).collect();
            with(|a| a.files_deleted(&names, gone && kept));
        }
        Some(Work::Open(pidl)) => unsafe {
            let open = || -> Result<()> {
                let menu = CreatePopupMenu()?;
                let shell: IContextMenu = array(&[pidl])?.BindToHandler(None, &BHID_SFUIObject)?;
                let done = shell.QueryContextMenu(menu, 0, FIRST, LAST, CMF_DEFAULTONLY).ok().and_then(|_| match GetMenuDefaultItem(menu, 0, GMDI_USEDISABLED) {
                    id if (FIRST..=LAST).contains(&id) => invoke(&shell, owner, (id - FIRST) as usize),
                    _ => Ok(()),
                });
                _ = DestroyMenu(menu);
                done
            };
            if let Err(e) = open() {
                log::add(&format!("An item could not be opened: {e}"));
            }
        },
        None => {}
    }
}

/// Deletes files the way Explorer does, with its questions.
unsafe fn delete(owner: HWND, files: &[(String, Pidl)], forever: bool) -> Result<()> {
    if files.iter().any(|f| origin::is_recycled(&f.0)) {
        let items: Vec<_> = files.iter().map(|f| f.1.clone()).collect();
        let shell: IContextMenu = array(&items)?.BindToHandler(None, &BHID_SFUIObject)?;
        let menu = CreatePopupMenu()?;
        let done = shell.QueryContextMenu(menu, 0, FIRST, LAST, CMF_NORMAL).ok().and_then(|_| {
            let all = (0..GetMenuItemCount(Some(menu))).map(|i| GetMenuItemID(menu, i));
            let id = all.filter(|id| (FIRST..=LAST).contains(id)).find(|id| verb(&shell, id - FIRST).as_deref() == Some("delete"));
            id.map_or(Ok(()), |id| invoke(&shell, owner, (id - FIRST) as usize))
        });
        _ = DestroyMenu(menu);
        return done;
    }
    let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
    op.SetOwnerWindow(owner)?;
    if !forever {
        // Windows asks before it deletes something for good, such as from a drive without a Recycle Bin.
        op.SetOperationFlags(FOF_ALLOWUNDO | FOF_WANTNUKEWARNING | FOFX_ADDUNDORECORD | FOFX_RECYCLEONDELETE)?;
    } else {
        op.SetOperationFlags(FILEOPERATION_FLAGS(0))?;
    }
    op.DeleteItems(&array(&files.iter().map(|f| f.1.clone()).collect::<Vec<_>>())?)?;
    op.PerformOperations()
}

/// Files were dragged from a Space to the empty desktop, where they are not. Those of a folder that a Space
/// shows go there like from Explorer. For those that a Space only refers to, it asks.
pub fn drop_on_desktop(owner: HWND) {
    let Some((found, at, keys)) = with(App::take_strays).flatten() else { return };
    let (shown, referred): (Vec<_>, Vec<_>) = found.into_iter().partition(|f| with(|a| a.is_shown(&f.name)) == Some(true));
    let (apps, files): (Vec<_>, Vec<_>) = shown.into_iter().partition(|f| origin::is_app(shows::real(&f.name)));
    hand_over(files, keys, ANY, at);
    // They have no file, so there can only be a shortcut.
    hand_over(apps, MK_CONTROL | MK_SHIFT, DROPEFFECT_LINK, at);
    if !referred.is_empty() {
        ask_about_desktop(owner, referred, at);
    }
}

/// Drops files on the desktop, like from another window.
fn hand_over(found: Vec<Found>, keys: MODIFIERKEYS_FLAGS, allowed: DROPEFFECT, at: (i32, i32)) {
    if found.is_empty() {
        return;
    }
    // A deleted file has another name as long as it is in the Recycle Bin.
    let names: Vec<_> = found.iter().map(|f| if origin::is_recycled(&f.name) { f.label.clone() } else { shows::real(&f.name).to_string() }).collect();
    let Ok(data) = data(&found.into_iter().map(|f| f.pidl).collect::<Vec<_>>()) else { return };
    let mut load = Load::only(data, allowed);
    if load.accepts(None, || with(|a| a.drop_target(None)).flatten(), keys | MK_LBUTTON, at) {
        with(|a| a.expect(&names, at));
        load.finish(keys, at);
        with(App::files_handled);
    }
}

fn ask_about_desktop(owner: HWND, found: Vec<Found>, at: (i32, i32)) {
    let chosen = unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let shortcut = if found.len() == 1 { w!("Create a shortcut on the desktop") } else { w!("Create shortcuts on the desktop") };
        _ = AppendMenuW(menu, MF_STRING, SHORTCUT, shortcut);
        _ = AppendMenuW(menu, MF_STRING, REMOVE, w!("Remove from Space"));
        _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        _ = AppendMenuW(menu, MF_STRING, 0, w!("Cancel"));
        let chosen = track(owner, menu, None);
        _ = DestroyMenu(menu);
        chosen
    };
    match chosen {
        REMOVE => _ = with(|a| a.remove_from_space(&found.iter().map(|f| f.name.clone()).collect::<Vec<_>>())),
        // Only a shortcut is allowed, so the file can't be moved.
        SHORTCUT => hand_over(found, MK_CONTROL | MK_SHIFT, DROPEFFECT_LINK, at),
        _ => {}
    }
}

/// Puts files on the clipboard, to move them where they are pasted.
pub fn cut(items: &[Pidl]) {
    let done = data(items).and_then(|d| unsafe {
        let format = FORMATETC { cfFormat: RegisterClipboardFormatW(CFSTR_PREFERREDDROPEFFECT) as u16, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
        let memory = GlobalAlloc(GMEM_MOVEABLE, 4)?;
        *(GlobalLock(memory) as *mut u32) = DROPEFFECT_MOVE.0;
        _ = GlobalUnlock(memory);
        // The files own the memory from here on.
        d.SetData(&format, &STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: memory }, pUnkForRelease: ManuallyDrop::new(None) }, true)?;
        windows::Win32::System::Ole::OleSetClipboard(&d)
    });
    if let Err(e) = done {
        log::add(&format!("Cutting: {e}"));
    }
}

/// Puts files on the clipboard.
pub fn copy(items: &[Pidl]) {
    let done = data(items).and_then(|d| unsafe { windows::Win32::System::Ole::OleSetClipboard(&d) });
    if let Err(e) = done {
        log::add(&format!("Copying: {e}"));
    }
}
