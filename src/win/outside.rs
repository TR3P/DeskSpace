//! Files in Spaces that are not on the desktop. A Space only refers to them, so nothing here moves
//! them. Explorer doesn't list them, so they are looked up here, and have a menu of their own: the one
//! that Windows hands to other apps, since only Explorer can open its newer one.
use super::app::{cursor, with, App, WM_FOUND};
use super::drops::Load;
use super::icons::Pidl;
use super::{log, wide};
use deskspace_core::origin;
use std::cell::RefCell;
use std::collections::HashMap;
use windows::core::{w, Interface, Result, PCSTR, PCWSTR, PSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::DROPEFFECT_LINK;
use windows::Win32::System::SystemServices::{MK_CONTROL, MK_LBUTTON, MK_SHIFT};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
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
}

/// Looks files up on threads of their own, one for each drive, since one that is gone can take long.
pub fn find(controller: HWND, names: Vec<String>) {
    let mut roots: HashMap<String, Vec<String>> = HashMap::new();
    for n in names {
        roots.entry(origin::root(&n)).or_default().push(n);
    }
    let controller = controller.0 as isize;
    for names in roots.into_values() {
        std::thread::spawn(move || unsafe {
            _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let found: Vec<_> = names.into_iter().map(|n| (look(&n), n)).collect();
            let found = Box::into_raw(Box::new(found));
            if PostMessageW(Some(HWND(controller as _)), WM_FOUND, WPARAM(0), LPARAM(found as isize)).is_err() {
                drop(Box::from_raw(found));
            }
            CoUninitialize();
        });
    }
}

/// What was looked up. None if Windows can't tell anything about the name.
pub type Looked = Vec<(Option<Found>, String)>;

unsafe fn look(name: &str) -> Option<Found> {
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
    Some(Found { name: name.into(), pidl, label, missing: !there })
}

/// The folders whose files Windows shows on the desktop.
pub fn desktops() -> Vec<String> {
    [FOLDERID_Desktop, FOLDERID_PublicDesktop].iter().filter_map(known_folder).collect()
}

fn known_folder(id: &windows::core::GUID) -> Option<String> {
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

unsafe fn array(items: &[Pidl]) -> Result<IShellItemArray> {
    let items: Vec<_> = items.iter().map(|p| p.0 as *const ITEMIDLIST).collect();
    SHCreateShellItemArrayFromIDLists(&items)
}

/// The files, for dragging or copying them. They can be in different folders.
pub fn data(items: &[Pidl]) -> Result<IDataObject> {
    unsafe { array(items)?.BindToHandler(None, &BHID_DataObject) }
}

/// What a file takes dragged files with.
pub fn target<T: Interface>(item: &Pidl) -> Result<T> {
    unsafe { SHCreateItemFromIDList::<IShellItem>(item.0)?.BindToHandler(None, &BHID_SFUIObject) }
}

/// Opens a window of Explorer with the file selected.
fn reveal(pidl: Pidl) {
    std::thread::spawn(move || unsafe {
        let pidl = pidl;
        _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        if let Err(e) = SHOpenFolderAndSelectItems(pidl.0, None, 0) {
            log::add(&format!("A file could not be shown in Explorer: {e}"));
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
unsafe fn track(owner: HWND, menu: HMENU) -> usize {
    let (x, y) = cursor();
    // Without this, the menu would stay open after a click elsewhere.
    _ = SetForegroundWindow(owner);
    let cmd = TrackPopupMenuEx(menu, (TPM_RETURNCMD | TPM_RIGHTBUTTON).0, x, y, owner, None);
    _ = PostMessageW(Some(owner), WM_NULL, WPARAM(0), LPARAM(0));
    cmd.0 as usize
}

/// Opens the menu of files that are not on the desktop. The app must not be borrowed, because messages
/// keep arriving while it is open.
pub fn show_menu(owner: HWND) {
    let Some(s) = with(App::menu_subject).flatten() else { return };
    let names: Vec<_> = s.outside.iter().map(|f| f.name.clone()).collect();
    let missing = s.outside.iter().any(|f| f.missing);
    let chosen = unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        _ = AppendMenuW(menu, MF_STRING, REMOVE, w!("Remove from Space"));
        if missing {
            _ = AppendMenuW(menu, MF_STRING, RETRY, w!("Look for it again"));
        } else if s.outside.len() == 1 {
            _ = AppendMenuW(menu, MF_STRING, SHOW, w!("Show in File Explorer"));
        }
        let shell = (!missing).then(|| shell_menu(&s.items, menu)).and_then(|m| m.inspect_err(|e| log::add(&format!("Menu of a file: {e}"))).ok());
        if shell.is_none() && !missing {
            // Windows has none for files of different folders together.
            _ = InsertMenuW(menu, 0, MF_BYPOSITION | MF_STRING, START, w!("Open"));
        }
        OPEN.replace(shell.as_ref().and_then(|m| m.cast().ok()));
        let chosen = track(owner, menu);
        OPEN.take();
        if let Some(shell) = shell.filter(|_| chosen >= FIRST as usize) {
            if let Err(e) = invoke(&shell, owner, chosen - FIRST as usize) {
                log::add(&format!("Menu of a file: {e}"));
            }
        }
        _ = DestroyMenu(menu);
        chosen
    };
    if chosen == SHOW {
        s.outside.iter().take(1).for_each(|f| reveal(f.pidl.clone()));
    }
    with(|a| {
        a.end_menu();
        match chosen {
            REMOVE => a.remove_from_space(&names),
            START => s.names.iter().for_each(|n| a.open_item(n)),
            0 | SHOW => {}
            // It can be gone or have another name now.
            _ => a.look_again(&names),
        }
    });
}

unsafe fn shell_menu(items: &[Pidl], menu: HMENU) -> Result<IContextMenu> {
    let shell: IContextMenu = array(items)?.BindToHandler(None, &BHID_SFUIObject)?;
    let ours = GetMenuItemCount(Some(menu));
    AppendMenuW(menu, MF_SEPARATOR, 0, None)?;
    shell.QueryContextMenu(menu, ours as u32 + 1, FIRST, LAST, CMF_NORMAL).ok()?;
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
    Some(super::from_wide(&text))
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

/// Asks what to do with files that were dragged from a Space to the empty desktop, where they are not.
pub fn ask_about_desktop(owner: HWND) {
    let Some((found, at)) = with(App::take_strays).flatten() else { return };
    let chosen = unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let shortcut = if found.len() == 1 { w!("Create a shortcut on the desktop") } else { w!("Create shortcuts on the desktop") };
        _ = AppendMenuW(menu, MF_STRING, SHORTCUT, shortcut);
        _ = AppendMenuW(menu, MF_STRING, REMOVE, w!("Remove from Space"));
        _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        _ = AppendMenuW(menu, MF_STRING, 0, w!("Cancel"));
        let chosen = track(owner, menu);
        _ = DestroyMenu(menu);
        chosen
    };
    let names: Vec<_> = found.iter().map(|f| f.name.clone()).collect();
    match chosen {
        REMOVE => _ = with(|a| a.remove_from_space(&names)),
        SHORTCUT => {
            let Ok(data) = data(&found.into_iter().map(|f| f.pidl).collect::<Vec<_>>()) else { return };
            // Only a shortcut is allowed, so the file can't be moved.
            let mut load = Load::only(data, DROPEFFECT_LINK);
            let keys = MK_CONTROL | MK_SHIFT | MK_LBUTTON;
            if load.accepts(None, || with(|a| a.drop_target(None)).flatten(), keys, at) {
                with(|a| a.expect(&names, at));
                load.finish(MK_CONTROL | MK_SHIFT, at);
            }
        }
        _ => {}
    }
}

/// Puts files on the clipboard.
pub fn copy(items: &[Pidl]) {
    let done = data(items).and_then(|d| unsafe { windows::Win32::System::Ole::OleSetClipboard(&d) });
    if let Err(e) = done {
        log::add(&format!("Copying: {e}"));
    }
}
