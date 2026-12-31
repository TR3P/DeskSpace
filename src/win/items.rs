//! The desktop items in the Containers mode. DeskSpace draws all of them: those in a Space are part
//! of the picture of its glass, so they move as one, and every other item has a window of its own.
//! Explorer's icons are hidden meanwhile, and keep their places for when they are shown again.
use super::app::{child, cursor, destroy, mouse_is_down, with, App, View, FLOOR, ITEM, PREVIEW, HOTKEY_RENAME, TIMER_CARRY, TIMER_HOT, TIMER_MENU, TIMER_NAME, TIMER_READ, TIMER_RENAME, WM_ITEMS_CHANGED};
use super::desktop::Desktop;
use super::icons::{Arrangement, Icons, Item, Pidl};
use super::pictures::{self, Job, Loaded};
use super::{from_wide, log, paint};
use deskspace_core::geometry::{self, MIN};
use deskspace_core::grid::{self, free_spot, Cell, Grid, Target};
use deskspace_core::layout::{Area, GridItem, LooseItem};
use deskspace_core::raster::{self, with_alpha, Canvas, ACCENT};
use deskspace_core::rect::Rect;
use deskspace_core::tile::Tile;
use std::process::{Child, Command};
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::{GdiFlush, RedrawWindow, SetWindowRgn, RDW_ERASE, RDW_FRAME, RDW_INVALIDATE};
use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, GetAsyncKeyState, GetDoubleClickTime, RegisterHotKey, UnregisterHotKey, MOD_NOREPEAT, VK_ESCAPE, VK_F2, VK_RETURN};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// The highlight on a light Space, where the usual one can't be seen.
const DEEP: u32 = 0xFF1D6FD8;
/// The box that selects items.
const BOX: (u32, u32) = (0x40478EDC, 0xFF478EDC);
/// How long Explorer can take to list a change.
const SETTLED: Duration = Duration::from_millis(1500);

/// How an item is lit up.
#[derive(Clone, Copy, PartialEq, Default)]
struct Lit {
    /// The pointer is on it, or its menu is open.
    hot: bool,
    selected: bool,
}

struct Entry {
    item: Item,
    picture: Option<Tile>,
    /// Shows it outside of Spaces, and while it is dragged.
    window: Option<HWND>,
    /// The corner of its cell outside of Spaces, in screen pixels.
    corner: (i32, i32),
    /// Where its window shows it, and how it is lit up there.
    shown: Option<((i32, i32), Lit)>,
}

/// What the picture of a Space shows of its items.
#[derive(PartialEq)]
pub struct Drawn {
    grid: Grid,
    /// What a drop would do.
    target: Option<Target>,
    /// Each with its cell, and how it is lit up.
    items: Vec<(String, Cell, Lit)>,
}

/// The item under the pressed mouse button, and the others that are selected.
struct Carry {
    name: String,
    from: (i32, i32),
    /// What is dragged, in reading order. Each with the way from the corner of its cell to the pointer.
    /// Empty until the pointer moves, because then it is only a click.
    lifted: Vec<(String, (i32, i32))>,
    /// The Space under the pointer, and what a drop would do there.
    target: Option<(isize, Target)>,
    click: Click,
}

/// What a click does to the selection when the button comes up. A drag takes all selected items along,
/// so it doesn't happen on the press.
enum Click {
    Nothing,
    SelectOnly,
    Deselect,
    /// On the name of the only item that was selected already.
    Rename,
}

/// The box that is drawn over the empty desktop to select items.
struct Band {
    from: (i32, i32),
    window: Option<HWND>,
    /// What was selected before, for a box with Ctrl or Shift.
    before: Vec<String>,
    /// With Ctrl, items that were selected are taken out.
    toggle: bool,
}

/// The items that are selected in Explorer for their menu.
struct Asked {
    /// The one under the pointer.
    name: String,
    others: Vec<String>,
    /// The right button is still down.
    pressed: bool,
    at: Instant,
    /// When the menu was last seen open.
    seen: Instant,
    open: bool,
}

#[derive(Default)]
pub struct Items {
    icons: Option<Icons>,
    arrangement: Option<Arrangement>,
    entries: Vec<Entry>,
    /// Containers was turned on, but Overlay is still on the screen.
    arriving: bool,
    /// All pictures were there once, so Explorer's icons can go.
    ready: bool,
    carry: Option<Carry>,
    band: Option<Band>,
    /// The mouse button was already up when a drag was last checked.
    released: bool,
    selected: Vec<String>,
    /// Where a click with Shift starts from.
    anchor: Option<String>,
    /// Its name was clicked. It can be renamed unless a second click follows and opens it.
    clicked: Option<String>,
    /// F2 is ours, because the desktop is in front and an item is selected.
    has_f2: bool,
    /// Tells when another window comes to the front.
    front_hook: Option<Hook>,
    /// Takes the mouse on the empty desktop, and the place it covers. It draws nothing.
    floor: Option<(HWND, Rect)>,
    hot: Option<String>,
    asked: Option<Asked>,
    /// Explorer's box for a new name is open.
    naming: bool,
    /// The item that the box belongs to, if DeskSpace opened the menu for it.
    named: Option<String>,
    /// Where that box was last seen.
    name_box: Option<Rect>,
    /// "Show desktop icons" is off, so ours are hidden too.
    away: bool,
    changes: Changes,
    hook: Option<Hook>,
    /// Tells when another app starts to drag something.
    drag_hook: Option<Hook>,
    /// The mouse is down in another app. The floor makes way, so files can be dropped on the desktop.
    pub dragged_over: bool,
    guard: Option<Guard>,
}

/// Asks Explorer to tell about changes on the desktop.
#[derive(Default)]
struct Changes {
    id: u32,
    /// Old and new names, and items with a new picture.
    renamed: Vec<(String, String)>,
    redraw: Vec<String>,
    redraw_all: bool,
    last: Option<Instant>,
}

impl Drop for Changes {
    fn drop(&mut self) {
        if self.id != 0 {
            unsafe { _ = SHChangeNotifyDeregister(self.id) };
        }
    }
}

struct Hook(HWINEVENTHOOK);

impl Drop for Hook {
    fn drop(&mut self) {
        unsafe { _ = UnhookWinEvent(self.0) };
    }
}

/// A second process that shows Explorer's icons again if this one crashes.
struct Guard(Child);

impl Drop for Guard {
    fn drop(&mut self) {
        _ = self.0.kill();
        _ = self.0.wait();
    }
}

impl Items {
    fn listen(&mut self, controller: HWND, desktop: &Desktop) {
        let Some(list) = desktop.icon_list() else { return };
        self.changes = Changes::default();
        self.changes.id = register(controller);
        unsafe extern "system" fn focused(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
            with(App::look_for_name_box);
        }
        unsafe extern "system" fn captured(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
            with(App::make_way);
        }
        unsafe extern "system" fn came_to_front(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
            with(App::take_f2);
        }
        unsafe {
            let mut process = 0;
            let thread = GetWindowThreadProcessId(list, Some(&mut process));
            let hook = SetWinEventHook(EVENT_OBJECT_FOCUS, EVENT_OBJECT_FOCUS, None, Some(focused), process, thread, WINEVENT_OUTOFCONTEXT);
            self.hook = (!hook.is_invalid()).then_some(Hook(hook));
            let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
            let hook = SetWinEventHook(EVENT_SYSTEM_CAPTURESTART, EVENT_SYSTEM_CAPTURESTART, None, Some(captured), 0, 0, flags);
            self.drag_hook = (!hook.is_invalid()).then_some(Hook(hook));
            let hook = SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(came_to_front), 0, 0, WINEVENT_OUTOFCONTEXT);
            self.front_hook = (!hook.is_invalid()).then_some(Hook(hook));
        }
        let start = || {
            let args = [std::process::id().to_string(), (list.0 as isize).to_string()];
            Command::new(std::env::current_exe()?).arg(super::GUARD).args(args).spawn()
        };
        match start() {
            Ok(c) => self.guard = Some(Guard(c)),
            Err(e) => log::add(&format!("Guard: {e}")),
        }
    }

    fn find(&self, name: &str) -> Option<usize> {
        self.entries.iter().position(|e| e.item.name == name)
    }

    fn size(&self) -> (i32, i32) {
        self.arrangement.map_or((76, 100), |a| a.spacing)
    }

    fn is_lifted(&self, name: &str) -> bool {
        self.carry.as_ref().is_some_and(|c| c.lifted.iter().any(|l| l.0 == name))
    }

    /// Whether an item is pressed or dragged, or a box is drawn to select some.
    pub fn is_carrying(&self) -> bool {
        self.carry.is_some() || self.band.is_some()
    }

    pub fn is_pressed_for_menu(&self) -> bool {
        self.asked.as_ref().is_some_and(|a| a.pressed)
    }
}

/// Waits until what was drawn so far is on the screen.
fn wait_for_screen() {
    unsafe {
        _ = GdiFlush();
        _ = DwmFlush();
        _ = DwmFlush();
    }
}

fn register(controller: HWND) -> u32 {
    let events = SHCNE_CREATE | SHCNE_DELETE | SHCNE_MKDIR | SHCNE_RMDIR | SHCNE_RENAMEITEM | SHCNE_RENAMEFOLDER
        | SHCNE_UPDATEITEM | SHCNE_UPDATEDIR | SHCNE_UPDATEIMAGE | SHCNE_ASSOCCHANGED | SHCNE_ATTRIBUTES;
    let folders = [FOLDERID_Desktop, FOLDERID_PublicDesktop].map(|f| unsafe {
        SHGetKnownFolderIDList(&f, KF_FLAG_DEFAULT.0 as u32, None).unwrap_or(std::ptr::null_mut())
    });
    // The desktop itself, for items that are not files.
    let root = ITEMIDLIST::default();
    let entry = |p: *const ITEMIDLIST| SHChangeNotifyEntry { pidl: p as _, fRecursive: false.into() };
    let entries: Vec<_> = [&root as *const ITEMIDLIST].into_iter().chain(folders.map(|f| f as *const ITEMIDLIST)).filter(|p| !p.is_null()).map(entry).collect();
    let sources = SHCNRF_ShellLevel | SHCNRF_InterruptLevel | SHCNRF_NewDelivery;
    unsafe {
        let id = SHChangeNotifyRegister(controller, sources, events.0 as i32, WM_ITEMS_CHANGED, entries.len() as i32, entries.as_ptr());
        folders.iter().for_each(|f| CoTaskMemFree(Some(*f as _)));
        id
    }
}

unsafe fn path(pidl: *const ITEMIDLIST) -> Option<String> {
    if pidl.is_null() {
        return None;
    }
    let name = SHGetNameFromIDList(pidl, SIGDN_DESKTOPABSOLUTEPARSING).ok()?;
    let out = name.to_string().ok();
    CoTaskMemFree(Some(name.0 as _));
    out
}

/// Opens an item like a double-click does. On a thread of its own, since some apps take a while.
fn launch(pidl: Pidl) {
    std::thread::spawn(move || unsafe {
        // The whole value moves here, and not only the pointer in it.
        let pidl = pidl;
        _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let mut info = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_IDLIST | SEE_MASK_NOASYNC,
            lpIDList: pidl.0 as _,
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        if let Err(e) = ShellExecuteExW(&mut info) {
            log::add(&format!("An item could not be opened: {e}"));
        }
        CoUninitialize();
    });
}

impl App {
    /// Whether DeskSpace draws the items right now.
    pub fn shows_items(&self) -> bool {
        self.layout.containers && self.items.ready && !self.items.arriving && self.desktop.is_some_and(|d| d.shows_icons())
    }

    /// Whether DeskSpace draws the items, or gets ready to.
    pub fn wants_items(&self) -> bool {
        self.layout.containers || self.items.arriving
    }

    /// Changes who draws the desktop items. Each mode has its own places for Spaces and items.
    pub fn use_containers(&mut self, on: bool) {
        if self.wants_items() == on {
            return;
        }
        self.end_carry(false);
        self.end_rename(true);
        self.close_popups();
        if on {
            // Nothing changes on the screen until the pictures are there. Then all of it does at once.
            self.items.arriving = true;
            self.start_items();
            if self.icons(|i, _| i.count()) == Some(0) {
                self.arrive();
            }
            return;
        }
        let there = self.layout.containers;
        if let Some(d) = self.desktop {
            d.hide_icons(false);
            wait_for_screen();
        }
        self.stop_items();
        if there {
            self.switch_places();
        }
        self.show_all_members();
    }

    /// Everything goes to its place in the other mode.
    fn switch_places(&mut self) {
        let screens = self.screens();
        geometry::switch_mode(&mut self.layout, &screens);
        self.save();
        self.sync(false);
    }

    /// Takes over from Explorer.
    fn arrive(&mut self) {
        self.items.arriving = false;
        self.switch_places();
        self.place_items();
        self.update_settings();
    }

    /// Arranges Containers like Overlay. The icons of Windows are only read.
    pub fn match_desktop(&mut self) {
        if !self.layout.containers {
            return;
        }
        self.end_carry(false);
        self.end_rename(true);
        self.close_popups();
        let screens = self.screens();
        geometry::match_overlay(&mut self.layout, &screens);
        self.sync(false);
        self.place_items();
        self.save();
    }

    /// Brings the Spaces up to date whose items changed.
    fn show_all_members(&mut self) {
        let changed = self.views.iter().filter(|v| *v.drawn.borrow() != self.to_draw(v)).map(|v| v.key);
        changed.collect::<Vec<_>>().into_iter().for_each(|k| self.show_members(k));
    }

    /// Starts over with the current desktop window.
    pub fn start_items(&mut self) {
        self.items.selected.clear();
        self.take_f2();
        self.drop_floor();
        self.items = Items { arriving: self.items.arriving, ..Default::default() };
        let Some(d) = self.desktop else { return };
        if self.wants_items() {
            self.items.listen(self.controller, &d);
            self.read_items();
        } else {
            // In case a crash left them hidden.
            d.hide_icons(false);
        }
    }

    /// Tries again while Explorer has nothing to show yet, such as right after sign-in.
    pub fn wait_for_items(&mut self) {
        if !self.wants_items() || !self.items.entries.is_empty() {
            return;
        }
        // There was no icon window to listen to before.
        if self.items.changes.id == 0 { self.start_items() } else { self.read_items() }
    }

    /// Hides or shows the items together with "Show desktop icons".
    pub fn follow_icons(&mut self, shown: bool) {
        if self.layout.containers && self.items.away == shown {
            self.items.away = !shown;
            self.place_items();
        }
    }

    /// Hands the desktop back to Explorer.
    pub fn stop_items(&mut self) {
        self.items.selected.clear();
        self.take_f2();
        if let Some(d) = self.desktop {
            d.hide_icons(false);
        }
        for e in self.items.entries.drain(..) {
            e.window.into_iter().for_each(destroy);
        }
        self.drop_floor();
        self.items = Items::default();
    }

    /// Runs `f` on the desktop of Explorer, and connects to it first if needed. After an error, the
    /// next call connects again.
    fn icons<R>(&mut self, f: impl FnOnce(&Icons, &[Entry]) -> windows::core::Result<R>) -> Option<R> {
        let run = |a: &mut App| {
            if a.items.icons.is_none() {
                let list = a.desktop.and_then(|d| d.icon_list()).ok_or(windows::Win32::Foundation::E_HANDLE)?;
                a.items.icons = Some(Icons::open(list)?);
            }
            a.items.icons.as_ref().map(|i| f(i, &a.items.entries)).transpose()
        };
        run(self).unwrap_or_else(|e: windows::core::Error| {
            log::add(&format!("Desktop items: {e}"));
            self.items.icons = None;
            None
        })
    }

    /// Notes a change on the desktop. Several can arrive together.
    pub fn items_changed(&mut self, wp: WPARAM, lp: LPARAM) {
        unsafe {
            let (mut ids, mut event) = (std::ptr::null_mut(), 0);
            let lock = SHChangeNotification_Lock(HANDLE(wp.0 as _), lp.0 as u32, Some(&mut ids), Some(&mut event));
            if lock.is_invalid() {
                return;
            }
            let (from, to) = if ids.is_null() { (None, None) } else { (path(*ids), path(*ids.add(1))) };
            _ = SHChangeNotification_Unlock(HANDLE(lock.0));
            let c = &mut self.items.changes;
            match (SHCNE_ID(event as u32), from, to) {
                (SHCNE_RENAMEITEM | SHCNE_RENAMEFOLDER, Some(from), Some(to)) => c.renamed.push((from, to)),
                (SHCNE_UPDATEITEM | SHCNE_CREATE | SHCNE_ATTRIBUTES, Some(name), _) => c.redraw.push(name),
                (SHCNE_UPDATEIMAGE | SHCNE_ASSOCCHANGED, ..) => c.redraw_all = true,
                _ => {}
            }
            c.last = Some(Instant::now());
            SetTimer(Some(self.controller), TIMER_READ, 60, None);
        }
    }

    /// Reads the items a few times after a change, because Explorer lists new ones up to a second later.
    pub fn read_changes(&mut self) {
        self.read_items();
        let recent = self.items.changes.last.is_some_and(|t| t.elapsed() < SETTLED);
        unsafe {
            if recent {
                SetTimer(Some(self.controller), TIMER_READ, 250, None);
            } else {
                _ = KillTimer(Some(self.controller), TIMER_READ);
            }
        }
    }

    /// Brings the items up to date with Explorer.
    pub fn read_items(&mut self) {
        if !self.wants_items() || self.items.carry.is_some() {
            return;
        }
        let Some((arrangement, all)) = self.icons(|i, _| Ok((i.arrangement()?, i.items()?))) else { return };
        // Explorer is still loading them, unless the last one is gone for a while.
        let recent = self.items.changes.last.is_some_and(|t| t.elapsed() < SETTLED);
        if all.is_empty() && (self.items.entries.is_empty() || recent) {
            return;
        }
        let new_shape = self.items.arrangement.map(|a| (a.spacing, a.icon, a.shadow)) != Some((arrangement.spacing, arrangement.icon, arrangement.shadow));
        self.items.arrangement = Some(arrangement);
        let c = &mut self.items.changes;
        let (renamed, redraw) = (std::mem::take(&mut c.renamed), std::mem::take(&mut c.redraw));
        let redraw_all = std::mem::take(&mut c.redraw_all) || new_shape;
        // Most changes, such as saving a file, move nothing.
        let mut moved = self.rename_items(&renamed) || new_shape;
        let mut old = std::mem::take(&mut self.items.entries);
        let mut jobs = Vec::new();
        for item in all {
            let known = old.iter().position(|e| e.item.name == item.name).map(|i| old.swap_remove(i));
            if redraw_all || known.as_ref().is_none_or(|e| e.item.label != item.label) || redraw.contains(&item.name) {
                jobs.push(Job { name: item.name.clone(), label: item.label.clone(), pidl: item.pidl.clone() });
            }
            self.items.entries.push(match known {
                Some(e) => Entry { item, ..e },
                None => {
                    moved = true;
                    Entry { item, picture: None, window: None, corner: (0, 0), shown: None }
                }
            });
        }
        if !old.is_empty() {
            moved = true;
            let Items { selected, entries, .. } = &mut self.items;
            selected.retain(|n| entries.iter().any(|e| e.item.name == *n));
        }
        old.into_iter().filter_map(|e| e.window).for_each(destroy);
        if !jobs.is_empty() {
            pictures::load(self.controller, jobs, arrangement);
        }
        if moved {
            self.place_items();
        }
    }

    /// Keeps the places of items that got a new name. Returns whether any did.
    fn rename_items(&mut self, renamed: &[(String, String)]) -> bool {
        let mut any = false;
        for (from, to) in renamed {
            // Many apps save a file by renaming the old one and writing a new one in its place.
            if !from.eq_ignore_ascii_case(to) && std::path::Path::new(from).exists() {
                continue;
            }
            let l = &mut self.layout;
            let names = l.spaces.iter_mut().flat_map(|s| s.grid.iter_mut().map(|i| &mut i.name));
            let mut names: Vec<_> = names.chain(l.loose.iter_mut().map(|i| &mut i.name)).collect();
            if names.iter().any(|n| *n == to) {
                continue;
            }
            if let Some(name) = names.iter_mut().find(|n| **n == from) {
                **name = to.clone();
                any = true;
                let marked = self.items.selected.iter_mut().chain(&mut self.items.anchor);
                marked.filter(|n| *n == from).for_each(|n| *n = to.clone());
            }
        }
        if any {
            self.save();
        }
        any
    }

    pub fn pictures_loaded(&mut self, loaded: Loaded) {
        // Containers can have been turned off while they were on their way.
        if !self.wants_items() {
            return;
        }
        let mut spaces = Vec::new();
        for (name, tile) in loaded {
            let Some(i) = self.items.find(&name) else { continue };
            let e = &mut self.items.entries[i];
            (e.picture, e.shown) = (Some(tile), None);
            if e.window.is_some() || self.is_loose(&name) {
                self.show_loose(i);
            } else {
                spaces.extend(self.space_of(&name));
            }
        }
        if !self.items.ready && self.items.entries.iter().all(|e| e.picture.is_some()) {
            self.items.ready = true;
            if self.items.arriving {
                self.arrive();
            } else {
                self.place_items();
            }
            // Only once ours are on the screen, so the desktop is never empty.
            wait_for_screen();
            if let Some(d) = self.desktop {
                d.hide_icons(true);
            }
            // An item that is still selected would get the menu of the empty desktop.
            self.icons(|i, _| i.select_none());
            return;
        }
        spaces.sort();
        spaces.dedup();
        spaces.into_iter().for_each(|key| self.show_members(key));
    }

    /// Looks for what Explorer doesn't tell about.
    pub fn check_items(&mut self) {
        if !self.wants_items() || self.items.carry.is_some() || self.items.naming {
            return;
        }
        let Some(d) = self.desktop else { return };
        if self.shows_items() {
            d.hide_icons(true);
        }
        let now = self.icons(|i, _| Ok((Some(i.arrangement()?), i.count()?)));
        if now.is_some_and(|n| n != (self.items.arrangement, self.items.entries.len())) {
            self.read_items();
        }
        self.place_floor();
        // In case the message about another window came at a bad moment.
        self.take_f2();
        d.stack_items(self.items.entries.iter().filter_map(|e| e.window));
    }

    fn grid(&self, v: &View) -> Option<Grid> {
        Some(Grid::new(v.rect.w, v.rect.h, v.scale, self.items.arrangement?.spacing))
    }

    /// The Space on screen that has an item.
    fn space_of(&self, name: &str) -> Option<isize> {
        let s = self.layout.spaces.iter().find(|s| s.grid.iter().any(|i| i.name == name))?;
        self.views.iter().find(|v| v.id == s.id).map(|v| v.key)
    }

    /// The items that a Space shows, and their cells. Without the one that is dragged.
    fn members(&self, v: &View, grid: &Grid) -> Vec<(usize, Cell)> {
        let items = self.layout.space(&v.id).into_iter().flat_map(|s| &s.grid);
        let items = items.filter(|i| grid.has(i.cell()) && !self.items.is_lifted(&i.name));
        items.filter_map(|i| Some((self.items.find(&i.name)?, i.cell()))).collect()
    }

    /// Gives every item its place, and shows it there.
    pub fn place_items(&mut self) {
        self.place_floor();
        if !self.layout.containers || self.items.carry.is_some() {
            return;
        }
        if self.items.away {
            for e in &mut self.items.entries {
                e.window.take().into_iter().for_each(destroy);
            }
            return;
        }
        let Some(a) = self.items.arrangement else { return };
        let mut changed = self.gather();
        let loose: Vec<_> = (0..self.items.entries.len()).filter(|&i| self.is_loose(&self.items.entries[i].item.name)).collect();
        let mut taken: Vec<_> = self.views.iter().map(|v| v.rect).collect();
        let mut homeless = Vec::new();
        for &i in &loose {
            match self.saved_corner(&self.items.entries[i].item.name) {
                Some(at) => {
                    self.items.entries[i].corner = at;
                    taken.push(Rect::new(at.0, at.1, a.spacing.0, a.spacing.1));
                }
                None => homeless.push(i),
            }
        }
        for i in homeless {
            let e = &self.items.entries[i];
            let want = (e.item.at.0 - (a.spacing.0 - a.icon) / 2, e.item.at.1 - 2);
            let Some(work) = self.work_at((want.0 + a.spacing.0 / 2, want.1 + a.spacing.1 / 2)) else { continue };
            let at = free_spot(work, a.spacing, &taken, want);
            let name = e.item.name.clone();
            // One that has a place on a display that is gone or smaller now goes back there later.
            if !self.layout.loose.iter().any(|l| l.name == name) && self.space_of(&name).is_none() {
                self.save_corner(&name, at);
                changed = true;
            }
            self.items.entries[i].corner = at;
            taken.push(Rect::new(at.0, at.1, a.spacing.0, a.spacing.1));
        }
        loose.iter().for_each(|&i| self.show_loose(i));
        self.show_all_members();
        // After the Spaces show them, so they never disappear.
        for (_, e) in self.items.entries.iter_mut().enumerate().filter(|(i, _)| !loose.contains(i)) {
            e.window.take().into_iter().for_each(destroy);
        }
        // Files that were deleted don't come back to their place.
        let gone = |n: &str| self.items.find(n).is_none() && !n.starts_with("::") && !std::path::Path::new(n).exists();
        let keep: Vec<_> = self.layout.loose.iter().filter(|l| !gone(&l.name)).cloned().collect();
        if changed || keep.len() != self.layout.loose.len() {
            self.layout.loose = keep;
            self.save();
        }
    }

    /// Gives cells to the items that were inside a Space before it held items. Returns whether it did
    /// that for any Space.
    fn gather(&mut self) -> bool {
        let Some(a) = self.items.arrangement else { return false };
        let mut found = Vec::new();
        for v in &self.views {
            let Some(space) = self.layout.space(&v.id).filter(|s| !s.gathered) else { continue };
            let Some(grid) = self.grid(v) else { continue };
            let taken: Vec<_> = space.grid.iter().map(GridItem::cell).collect();
            let mut inside = Vec::new();
            for e in &self.items.entries {
                let name = &e.item.name;
                if self.layout.spaces.iter().any(|s| s.grid.iter().any(|i| i.name == *name)) {
                    continue;
                }
                let at = match self.saved_corner(name) {
                    Some(c) => (c.0 + (a.spacing.0 - a.icon) / 2, c.1 + 2),
                    None => e.item.at,
                };
                if v.rect.contains(at.0 + a.icon / 2, at.1 + a.icon / 2) {
                    inside.push((name.clone(), (at.0 - v.rect.x, at.1 - v.rect.y)));
                }
            }
            let points: Vec<_> = inside.iter().map(|i| i.1).collect();
            let cells = grid.gather(&taken, &points, a.icon);
            let items = inside.into_iter().zip(cells).filter_map(|((name, _), c)| Some(GridItem { name, col: c?.col, row: c?.row }));
            found.push((v.id.clone(), items.collect::<Vec<_>>()));
        }
        let any = !found.is_empty();
        for (id, items) in found {
            self.layout.loose.retain(|l| !items.iter().any(|i| i.name == l.name));
            if let Some(s) = self.layout.space_mut(&id) {
                s.grid.extend(items);
                s.gathered = true;
            }
        }
        any
    }

    /// Where an item was put outside of Spaces. None if that isn't on its display anymore, such as
    /// after a change of resolution.
    fn saved_corner(&self, name: &str) -> Option<(i32, i32)> {
        let l = self.layout.loose.iter().find(|l| l.name == name)?;
        let m = self.monitor(&l.monitor_id)?;
        let a = m.to_pixels(Area::new(l.x, l.y, 0.0, 0.0));
        let ((x, y), (w, h)) = ((a.x.round() as i32, a.y.round() as i32), self.items.size());
        m.rect.contains(x + w / 2, y + h / 2).then_some((x, y))
    }

    fn save_corner(&mut self, name: &str, (x, y): (i32, i32)) {
        let (w, h) = self.items.size();
        let Some(m) = self.monitor_at((x + w / 2, y + h / 2)).or(self.monitors.first()) else { return };
        let a = m.to_local(Area::new(x as f64, y as f64, 0.0, 0.0));
        let item = LooseItem { name: name.into(), monitor_id: m.id.clone(), x: a.x, y: a.y };
        self.layout.loose.retain(|l| l.name != name);
        self.layout.loose.push(item);
    }

    fn work_at(&self, at: (i32, i32)) -> Option<Rect> {
        self.monitor_at(at).or(self.monitors.first()).map(|m| m.work)
    }

    /// Before Spaces go away, their items get places outside, right where they are.
    pub fn let_go(&mut self, ids: &[String]) {
        let Some(a) = self.items.arrangement else { return };
        let mut places = Vec::new();
        // Not from the views, because the Spaces can be hidden.
        for s in self.layout.spaces.iter().filter(|s| ids.contains(&s.id)) {
            let Some(m) = self.monitor(&s.monitor_id) else { continue };
            let space = Rect::rounded(m.to_pixels(s.bounds.clamp(m.width(), m.height())));
            let grid = Grid::new(space.w, space.h, m.scale, a.spacing);
            for i in s.grid.iter().filter(|i| grid.has(i.cell()) && self.items.find(&i.name).is_some()) {
                let r = grid.rect(i.cell());
                places.push((i.name.clone(), (space.x + r.x, space.y + r.y)));
            }
        }
        for (name, at) in places {
            self.save_corner(&name, at);
        }
    }

    /// Whether an item is not in a Space, or in one that is too small for it.
    fn is_loose(&self, name: &str) -> bool {
        let mut cells = self.layout.spaces.iter().flat_map(|s| s.grid.iter().map(move |i| (s, i)));
        let Some((s, i)) = cells.find(|(_, i)| i.name == name) else { return true };
        let v = self.views.iter().find(|v| v.id == s.id);
        v.and_then(|v| self.grid(v)).is_some_and(|g| !g.has(i.cell()))
    }

    /// Shows an item on its own window.
    fn show_loose(&mut self, i: usize) {
        if !self.shows_items() {
            return;
        }
        let Some(d) = self.desktop else { return };
        let lit = self.lit(&self.items.entries[i].item.name);
        let e = &mut self.items.entries[i];
        if e.window.is_some() && e.shown == Some((e.corner, lit)) {
            return;
        }
        let Some(picture) = &e.picture else { return };
        let new = e.window.is_none();
        let Some(hwnd) = e.window.or_else(|| child(ITEM, d.item_parent(), true).ok()) else { return };
        (e.window, e.shown) = (Some(hwnd), Some((e.corner, lit)));
        let r = Rect::new(e.corner.0, e.corner.1, picture.w, picture.h);
        let mut tile = Tile::new(r.w, r.h);
        light(&mut Canvas { px: &mut tile.px, w: r.w, h: r.h, scale: 1.0 }, Rect::new(0, 0, r.w, r.h), lit, false);
        tile.add(picture, 0, 0);
        let (x, y) = Desktop::to_child(d.item_parent(), r.x, r.y);
        unsafe {
            _ = SetWindowPos(hwnd, None, x, y, r.w, r.h, SWP_NOZORDER | SWP_NOACTIVATE);
            _ = paint::show_popup(hwnd, r, &tile.px);
            if new {
                _ = SetWindowPos(hwnd, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
            }
        }
    }

    /// What a drop of the dragged item would do in a Space.
    fn target_in(&self, key: isize) -> Option<Target> {
        self.items.carry.as_ref().and_then(|c| c.target).filter(|t| t.0 == key).map(|t| t.1)
    }

    /// What the picture of a Space should show of its items.
    fn to_draw(&self, v: &View) -> Option<Drawn> {
        let grid = self.grid(v).filter(|_| self.shows_items())?;
        let name = |i: usize| &self.items.entries[i].item.name;
        let items = self.members(v, &grid).into_iter().map(|(i, cell)| (name(i).clone(), cell, self.lit(name(i))));
        Some(Drawn { grid, target: self.target_in(v.key), items: items.collect() })
    }

    /// Redraws a Space after a change of its items, and lets its grip cover them.
    fn show_members(&mut self, key: isize) {
        self.cut_grip(key);
        self.redraw(key);
    }

    fn lit(&self, name: &str) -> Lit {
        let i = &self.items;
        let asked = i.asked.as_ref().is_some_and(|a| (a.pressed || a.open) && a.name == name);
        Lit { hot: asked || i.hot.as_deref() == Some(name), selected: i.selected.iter().any(|n| n == name) }
    }

    /// The parts of a Space where its items take clicks, in pixels from its corner.
    pub fn item_areas(&self, v: &View) -> Vec<Rect> {
        let Some(grid) = self.grid(v).filter(|_| self.shows_items()) else { return Vec::new() };
        let a = self.items.arrangement;
        let area = |(i, cell): (usize, Cell)| {
            let r = grid.rect(cell);
            let being_named = self.items.naming && self.items.named.as_ref() == Some(&self.items.entries[i].item.name);
            Rect::new(r.x + 2, r.y, r.w - 4, if being_named { a.map_or(r.h, |a| pictures::label_area(&a).y - 1) } else { r.h - 2 })
        };
        self.members(v, &grid).into_iter().map(area).collect()
    }

    /// Draws the items of a Space on its glass.
    pub fn draw_items(&self, c: &mut Canvas, v: &View, light_glass: bool) {
        v.drawn.replace(self.to_draw(v));
        if !self.shows_items() {
            return;
        }
        let Some(grid) = self.grid(v) else { return };
        let members = self.members(v, &grid);
        let taken: Vec<_> = members.iter().map(|m| m.1).collect();
        let target = self.target_in(v.key);
        // Items make room for those that are dragged.
        let plan = grid.plan(&taken, target, self.items.carry.as_ref().map_or(0, |c| c.lifted.len()));
        for cell in plan.dropped {
            let r = grid.rect(cell);
            let dip = |v: i32| v as f64 / c.scale;
            let area = Area::new(dip(r.x) + 1.0, dip(r.y) + 1.0, dip(r.w) - 2.0, dip(r.h) - 2.0);
            let color = if light_glass { DEEP } else { ACCENT };
            c.fill_round(with_alpha(color, 0x50), area, 8.0);
            c.border(color, area, 8.0, 2.0, None);
        }
        for ((i, _), cell) in members.into_iter().zip(plan.others) {
            let (e, r) = (&self.items.entries[i], grid.rect(cell));
            let Some(picture) = &e.picture else { continue };
            light(c, r, self.lit(&e.item.name), light_glass);
            picture.draw(c.px, c.w, c.h, r.x, r.y);
        }
    }

    /// The smallest size of a Space that keeps its items, in device-independent pixels.
    pub fn min_size(&self, id: &str, scale: f64) -> (f64, f64) {
        if !self.layout.containers {
            return MIN;
        }
        let items = self.layout.space(id).into_iter().flat_map(|s| &s.grid).filter(|i| self.items.find(&i.name).is_some());
        grid::min_size(items.map(GridItem::cell), self.items.size(), scale)
    }

    /// The item that a window shows.
    pub fn item_in(&self, hwnd: HWND) -> Option<String> {
        self.items.entries.iter().find(|e| e.window == Some(hwnd)).map(|e| e.item.name.clone())
    }

    /// The item at a point of a Space.
    pub fn item_at(&self, key: isize, (x, y): (i32, i32)) -> Option<String> {
        let v = self.view(key).filter(|_| self.shows_items())?;
        let grid = self.grid(v)?;
        let members = self.members(v, &grid);
        let (x, y) = (x - v.rect.x, y - v.rect.y);
        members.into_iter().find(|m| grid.rect(m.1).contains(x, y)).map(|m| self.items.entries[m.0].item.name.clone())
    }

    /// Redraws items where they are. Those in the same Space are drawn together.
    fn show_each(&mut self, names: &[String]) {
        let mut spaces = Vec::new();
        for name in names {
            match self.items.find(name) {
                Some(i) if self.items.entries[i].window.is_some() => self.show_loose(i),
                Some(_) => spaces.extend(self.space_of(name)),
                None => {}
            }
        }
        spaces.sort();
        spaces.dedup();
        spaces.into_iter().for_each(|key| self.redraw(key));
    }

    pub fn hover_item(&mut self, name: Option<String>) {
        if self.items.hot != name {
            let old = std::mem::replace(&mut self.items.hot, name.clone());
            if name.is_some() {
                unsafe { SetTimer(Some(self.controller), TIMER_HOT, 100, None) };
            }
            self.show_each(&old.into_iter().chain(name).collect::<Vec<_>>());
        }
    }

    /// The items on the screen, with their Space and place.
    fn on_screen(&self) -> Vec<(usize, Option<isize>, Rect)> {
        let size = self.items.size();
        let entries = self.items.entries.iter().enumerate().filter(|(_, e)| e.window.is_some());
        let mut out: Vec<_> = entries.map(|(i, e)| (i, None, Rect::new(e.corner.0, e.corner.1, size.0, size.1))).collect();
        for v in &self.views {
            let Some(grid) = self.grid(v) else { continue };
            for (i, cell) in self.members(v, &grid) {
                let r = grid.rect(cell);
                out.push((i, Some(v.key), Rect::new(v.rect.x + r.x, v.rect.y + r.y, r.w, r.h)));
            }
        }
        out
    }

    /// Selects these items instead of the ones before.
    fn select(&mut self, names: Vec<String>) {
        let old = std::mem::replace(&mut self.items.selected, names);
        let new = &self.items.selected;
        let changed = old.iter().filter(|n| !new.contains(n)).chain(new.iter().filter(|n| !old.contains(n)));
        let changed: Vec<_> = changed.cloned().collect();
        self.show_each(&changed);
        self.take_f2();
    }

    /// Asks Windows for F2 while the desktop is in front with a selected item, and gives it back after.
    /// Explorer gets the keys there, but doesn't know what is selected here.
    pub fn take_f2(&mut self) {
        let wanted = self.shows_items() && !self.items.selected.is_empty() && self.desktop.is_some_and(|d| d.is_active());
        if wanted == self.items.has_f2 {
            return;
        }
        unsafe {
            if wanted {
                self.items.has_f2 = RegisterHotKey(Some(self.controller), HOTKEY_RENAME, MOD_NOREPEAT, VK_F2.0 as u32).is_ok();
            } else {
                _ = UnregisterHotKey(Some(self.controller), HOTKEY_RENAME);
                self.items.has_f2 = false;
            }
        }
    }

    /// The name of a selected item was clicked, and no second click came.
    pub fn rename_clicked(&mut self) {
        unsafe { _ = KillTimer(Some(self.controller), TIMER_RENAME) };
        let Some(name) = self.items.clicked.take() else { return };
        if self.items.selected == [name] && !self.items.is_carrying() {
            self.rename_selected();
        }
    }

    /// Opens Explorer's box for a new name on the selected items, like its menu does.
    pub fn rename_selected(&mut self) {
        if self.items.naming || self.items.is_carrying() || !self.desktop.is_some_and(|d| d.is_active()) {
            return;
        }
        let mut names = self.selected_on_screen();
        // Several get the same name with a number. The box opens on the one that was clicked last.
        let first = names.iter().position(|n| Some(n) == self.items.anchor.as_ref()).unwrap_or(0);
        if names.is_empty() {
            return;
        }
        let name = names.remove(first);
        if self.ask_for(name, names, false) {
            self.icons(|i, _| i.rename());
            // Takes the selection in Explorer back if no box opens, such as for the Recycle Bin.
            unsafe { SetTimer(Some(self.controller), TIMER_MENU, 50, None) };
        }
    }

    fn selected_on_screen(&self) -> Vec<String> {
        // Not those in Spaces that are hidden.
        let names = self.on_screen().into_iter().map(|(i, ..)| &self.items.entries[i].item.name);
        names.filter(|n| self.items.selected.contains(n)).cloned().collect()
    }

    /// Selects all items from the last one that was clicked to this one.
    fn select_up_to(&mut self, name: &str, add: bool) {
        let all = self.on_screen();
        let place = |n: &str| all.iter().position(|(i, ..)| self.items.entries[*i].item.name == n);
        let Some(to) = place(name) else { return };
        let from = self.items.anchor.as_deref().and_then(place);
        if from.is_none() {
            self.items.anchor = Some(name.to_string());
        }
        let places: Vec<_> = all.iter().map(|(_, space, r)| (*space, *r)).collect();
        let range = grid::between(&places, from.unwrap_or(to), to);
        let mut names: Vec<_> = range.into_iter().map(|n| self.items.entries[all[n].0].item.name.clone()).collect();
        if add {
            names.extend(self.items.selected.iter().filter(|n| !names.contains(n)).cloned().collect::<Vec<_>>());
        }
        self.select(names);
    }

    /// Covers the empty desktop with a window that takes the mouse there, or takes it away. Items and
    /// Spaces are in front of it.
    pub fn place_floor(&mut self) {
        let Some(d) = self.desktop.filter(|_| self.shows_items()) else { return self.drop_floor() };
        let all = self.monitors.iter().map(|m| m.rect).reduce(|a, b| {
            let (x, y) = (a.x.min(b.x), a.y.min(b.y));
            Rect::new(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)
        });
        let Some(all) = all.filter(|r| self.items.floor.is_none_or(|f| f.1 != *r)) else { return };
        let Some(hwnd) = self.items.floor.map(|f| f.0).or_else(|| child(FLOOR, d.item_parent(), false).ok()) else { return };
        let (x, y) = Desktop::to_child(d.item_parent(), all.x, all.y);
        unsafe { _ = SetWindowPos(hwnd, Some(HWND_BOTTOM), x, y, all.w, all.h, SWP_NOACTIVATE | SWP_NOREDRAW | SWP_SHOWWINDOW) };
        self.items.floor = Some((hwnd, all));
    }

    fn drop_floor(&mut self) {
        self.items.floor.take().into_iter().for_each(|f| destroy(f.0));
    }

    /// Lets the mouse through to Explorer, such as for files that are dragged here.
    pub fn open_floor(&self, open: bool) {
        if let Some((hwnd, _)) = self.items.floor {
            unsafe { _ = EnableWindow(hwnd, !open) };
        }
    }

    /// The mouse was pressed somewhere on the desktop.
    fn come_to_front(&mut self) {
        self.items.clicked = None;
        self.end_rename(true);
        self.close_popups();
        if let Some(d) = self.desktop {
            d.activate();
        }
        // Explorer's box for a new name doesn't notice clicks on our windows.
        if let Some((_, edit)) = self.name_box().filter(|_| self.items.naming) {
            unsafe { _ = PostMessageW(Some(edit), WM_KEYDOWN, WPARAM(VK_RETURN.0 as usize), LPARAM(1)) };
        }
    }

    /// The button went down on the empty desktop.
    pub fn press_floor(&mut self, ctrl: bool, shift: bool) {
        self.come_to_front();
        if !ctrl && !shift {
            self.items.anchor = None;
            self.select(Vec::new());
        }
        self.items.band = Some(Band { from: cursor(), window: None, before: self.items.selected.clone(), toggle: ctrl });
        self.watch_mouse();
    }

    /// Draws the box up to the pointer, and selects what is in it.
    fn stretch_band(&mut self, now: (i32, i32)) {
        let (Some(d), Some(a), Some(b)) = (self.desktop, self.items.arrangement, &mut self.items.band) else { return };
        if b.window.is_none() && !is_drag(b.from, now) {
            return;
        }
        let new = b.window.is_none();
        let Some(hwnd) = b.window.or_else(|| child(PREVIEW, d.item_parent(), true).ok()) else { return };
        b.window = Some(hwnd);
        let r = Rect::new(b.from.0.min(now.0), b.from.1.min(now.1), (b.from.0 - now.0).abs() + 1, (b.from.1 - now.1).abs() + 1);
        let (before, toggle) = (b.before.clone(), b.toggle);
        let (x, y) = Desktop::to_child(d.item_parent(), r.x, r.y);
        unsafe {
            _ = SetWindowPos(hwnd, None, x, y, r.w, r.h, SWP_NOZORDER | SWP_NOACTIVATE);
            _ = paint::show_popup(hwnd, r, &raster::framed(r.w, r.h, BOX.0, BOX.1));
            if new {
                _ = SetWindowPos(hwnd, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
            }
        }
        // The picture and the name, without the empty parts beside them.
        let side = (a.spacing.0 - a.icon) / 2;
        let inside = |t: &Rect| r.overlap_area(&Rect::new(t.x + side, t.y + 2, t.w - 2 * side, t.h - 4)) > 0;
        let boxed: Vec<_> = self.on_screen().into_iter().filter(|t| inside(&t.2)).map(|t| self.items.entries[t.0].item.name.clone()).collect();
        let mut names: Vec<_> = before.iter().filter(|n| !boxed.contains(n)).cloned().collect();
        names.extend(boxed.into_iter().filter(|n| !toggle || !before.contains(n)));
        self.select(names);
    }

    /// The right button went down on the empty desktop, so the menu is not about an item.
    pub fn press_floor_for_menu(&mut self) {
        self.come_to_front();
        self.items.asked = None;
        self.items.anchor = None;
        self.select(Vec::new());
        self.icons(|i, _| i.select_none());
    }

    pub fn open_floor_menu(&mut self) {
        // The press can go to a menu that is still open, and only close it.
        if self.items.asked.is_some() {
            self.press_floor_for_menu();
        }
        if let Some(d) = self.desktop {
            d.open_menu(cursor());
        }
    }

    /// Windows doesn't always tell that the pointer left, such as after a drag or a menu. So this looks
    /// for as long as an item is lit, or a Space shows its buttons.
    pub fn check_hover(&mut self) {
        let inside = self.check_inside();
        if self.items.is_carrying() {
            return;
        }
        let now = cursor();
        let hwnd = unsafe { WindowFromPoint(windows::Win32::Foundation::POINT { x: now.0, y: now.1 }) };
        let over = self.item_in(hwnd).or_else(|| self.item_at(self.space_at(now)?.key, now));
        if over.is_none() || over != self.items.hot {
            self.hover_item(None);
            if !inside {
                unsafe { _ = KillTimer(Some(self.controller), TIMER_HOT) };
            }
        }
    }

    /// The button went down on an item.
    pub fn press_item(&mut self, name: String, ctrl: bool, shift: bool) {
        let again = self.items.selected == [name.clone()] && !self.items.naming && self.desktop.is_some_and(|d| d.is_active());
        self.come_to_front();
        // On the picture, a click only selects.
        let on_name = self.items.arrangement.zip(self.corner_of(&name)).is_some_and(|(a, c)| cursor().1 >= c.1 + pictures::label_area(&a).y);
        let selected = self.items.selected.contains(&name);
        let click = match (ctrl, shift, selected) {
            (_, true, _) => {
                self.select_up_to(&name, ctrl);
                Click::Nothing
            }
            (true, _, true) => Click::Deselect,
            (_, _, true) if again && on_name => Click::Rename,
            (_, _, true) => Click::SelectOnly,
            (add, ..) => {
                let mut names = if add { self.items.selected.clone() } else { Vec::new() };
                names.push(name.clone());
                self.select(names);
                Click::Nothing
            }
        };
        if !shift {
            self.items.anchor = Some(name.clone());
        }
        self.items.carry = Some(Carry { name, from: cursor(), lifted: Vec::new(), target: None, click });
        self.watch_mouse();
    }

    /// Looks for Escape and for a release that Windows doesn't tell about, for as long as a drag goes on.
    fn watch_mouse(&mut self) {
        self.items.released = false;
        _ = escape_pressed();
        unsafe { SetTimer(Some(self.controller), TIMER_CARRY, 30, None) };
    }

    /// The corner of an item's cell on the screen.
    fn corner_of(&self, name: &str) -> Option<(i32, i32)> {
        let e = &self.items.entries[self.items.find(name)?];
        if e.window.is_some() {
            return Some(e.corner);
        }
        let v = self.view(self.space_of(name)?)?;
        let cell = self.layout.space(&v.id)?.grid.iter().find(|i| i.name == name)?.cell();
        let r = self.grid(v)?.rect(cell);
        Some((v.rect.x + r.x, v.rect.y + r.y))
    }

    /// Moves the pressed item to the pointer, with the others that are selected, and shows where they
    /// would go.
    pub fn carry_to(&mut self, now: (i32, i32)) {
        if self.items.band.is_some() {
            return self.stretch_band(now);
        }
        let Some(d) = self.desktop else { return };
        let Some(c) = &self.items.carry else { return };
        let first = c.lifted.is_empty();
        if first {
            if !is_drag(c.from, now) {
                return;
            }
            let mut all = self.on_screen();
            all.retain(|(i, ..)| self.items.selected.contains(&self.items.entries[*i].item.name));
            all.sort_by_key(|(_, _, r)| (r.y, r.x));
            let from = c.from;
            let lifted = all.iter().map(|(i, _, r)| (self.items.entries[*i].item.name.clone(), (from.0 - r.x, from.1 - r.y)));
            let lifted: Vec<_> = lifted.collect();
            if lifted.is_empty() {
                // It was deleted meanwhile.
                self.items.carry = None;
                return;
            }
            let Some(c) = &mut self.items.carry else { return };
            c.lifted = lifted;
            self.items.hot = Some(c.name.clone());
            unsafe { SetTimer(Some(self.controller), TIMER_HOT, 100, None) };
            for &(i, _, r) in &all {
                self.items.entries[i].corner = (r.x, r.y);
                self.show_loose(i);
            }
            // After their own windows are there, so they never disappear. The grips let go of their cells.
            let mut spaces: Vec<_> = all.iter().filter_map(|a| a.1).collect();
            spaces.sort();
            spaces.dedup();
            spaces.into_iter().for_each(|key| self.show_members(key));
        }
        let Some(c) = &self.items.carry else { return };
        let count = c.lifted.len();
        let mut places = Vec::with_capacity(count);
        for (name, grab) in &c.lifted {
            let Some(i) = self.items.find(name) else { continue };
            places.push((i, (now.0 - grab.0, now.1 - grab.1), *name == c.name));
        }
        // The pressed one comes last, so it is in front.
        places.sort_by_key(|p| p.2);
        unsafe {
            // All at once, so they stay together.
            let mut moves = BeginDeferWindowPos(count as i32);
            for (i, corner, _) in places {
                let e = &mut self.items.entries[i];
                (e.corner, e.shown) = (corner, None);
                let (Some(hwnd), Ok(m)) = (e.window, &moves) else { continue };
                let (x, y) = Desktop::to_child(d.item_parent(), corner.0, corner.1);
                let flags = SWP_NOSIZE | SWP_NOACTIVATE | if first { SET_WINDOW_POS_FLAGS(0) } else { SWP_NOZORDER };
                moves = DeferWindowPos(*m, hwnd, Some(HWND_TOP), x, y, 0, 0, flags);
            }
            _ = moves.and_then(|m| EndDeferWindowPos(m));
        }
        let last = self.items.carry.as_ref().and_then(|c| c.target);
        let target = self.space_at(now).and_then(|v| {
            let grid = self.grid(v)?;
            let taken: Vec<_> = self.members(v, &grid).iter().map(|m| m.1).collect();
            let last = last.filter(|t| t.0 == v.key).map(|t| t.1);
            Some((v.key, grid.target(&taken, now.0 - v.rect.x, now.1 - v.rect.y, count, last)?))
        });
        if target != last {
            if let Some(c) = &mut self.items.carry {
                c.target = target;
            }
            let mut keys: Vec<_> = last.into_iter().chain(target).map(|t| t.0).collect();
            keys.dedup();
            keys.into_iter().for_each(|k| self.redraw(k));
        }
    }

    /// The Space that shows at a point.
    fn space_at(&self, (x, y): (i32, i32)) -> Option<&View> {
        self.desktop.filter(|d| d.is_exposed(x, y))?;
        self.views.iter().find(|v| v.rect.contains(x, y))
    }

    /// Ends a drag with Escape, wherever the keyboard goes. Also if the button came up
    /// where Windows didn't tell, such as on the lock screen, so an item can't stay stuck to the pointer.
    pub fn watch_carry(&mut self) {
        let up = !mouse_is_down();
        // Looks twice, because the message for the release can still be on its way.
        let lost = std::mem::replace(&mut self.items.released, up) && up || !self.items.is_carrying();
        if lost || escape_pressed() {
            self.end_carry(false);
            unsafe { _ = KillTimer(Some(self.controller), TIMER_CARRY) };
        }
    }

    /// Puts the dragged items where they were dropped, or back where they came from. Also ends a box
    /// that selects items.
    pub fn end_carry(&mut self, keep: bool) {
        if let Some(b) = self.items.band.take() {
            b.window.into_iter().for_each(destroy);
            if !keep {
                self.select(b.before);
            }
            return;
        }
        let now = cursor();
        let Some(c) = self.items.carry.take() else { return };
        if c.lifted.is_empty() {
            match c.click {
                Click::SelectOnly if keep => self.select(vec![c.name]),
                Click::Deselect if keep => {
                    let rest = self.items.selected.iter().filter(|n| **n != c.name).cloned().collect();
                    self.select(rest);
                }
                Click::Rename if keep => {
                    self.items.clicked = Some(c.name);
                    unsafe { SetTimer(Some(self.controller), TIMER_RENAME, GetDoubleClickTime() + 50, None) };
                }
                _ => {}
            }
            return;
        }
        let outside = self.space_at(now).is_none() && self.desktop.is_some_and(|d| d.is_exposed(now.0, now.1));
        match c.target.filter(|_| keep) {
            Some((key, target)) => {
                let names: Vec<_> = c.lifted.into_iter().map(|l| l.0).collect();
                self.put_in_space(&names, key, target);
            }
            // On the desktop. A Space that doesn't take them, or another app, sends them back.
            None if keep && outside => self.put_on_desktop(&c, now),
            None => {}
        }
        self.place_items();
        if keep {
            // Last, because writing to the disk can take a while.
            self.save();
        }
    }

    fn put_on_desktop(&mut self, c: &Carry, now: (i32, i32)) {
        let (Some(a), Some(work)) = (self.items.arrangement, self.work_at(now)) else { return };
        let (w, h) = a.spacing;
        let mut items: Vec<_> = c.lifted.iter().filter_map(|l| self.items.find(&l.0)).collect();
        // The one under the pointer picks first.
        items.sort_by_key(|&i| self.items.entries[i].item.name != c.name);
        let mut taken: Vec<_> = self.views.iter().map(|v| v.rect).collect();
        let others = self.items.entries.iter().enumerate().filter(|(i, e)| !items.contains(i) && e.window.is_some());
        taken.extend(others.map(|(_, e)| Rect::new(e.corner.0, e.corner.1, w, h)));
        for i in items {
            let (name, at) = (self.items.entries[i].item.name.clone(), self.items.entries[i].corner);
            let middle = (at.0 + w / 2, at.1 + h / 2);
            let here = if name == c.name { Some(work) } else { self.monitor_at(middle).map(|m| m.work) };
            // Those around it can end up beside the display, or over a Space.
            let blocked = name != c.name && (here.is_none() || self.views.iter().any(|v| v.rect.contains(middle.0, middle.1)));
            let work = here.unwrap_or(work);
            let to = if a.snap {
                free_spot(work, (w, h), &taken, grid::snap(work, (w, h), at))
            } else if blocked {
                free_spot(work, (w, h), &taken, at)
            } else {
                at
            };
            taken.push(Rect::new(to.0, to.1, w, h));
            for s in &mut self.layout.spaces {
                s.grid.retain(|i| i.name != name);
            }
            self.save_corner(&name, to);
        }
    }

    fn put_in_space(&mut self, names: &[String], key: isize, target: Target) {
        let Some(v) = self.view(key) else { return };
        let Some(grid) = self.grid(v) else { return };
        let id = v.id.clone();
        // They are not lifted anymore, but they don't count as the others.
        let others: Vec<_> = self.members(v, &grid).into_iter().filter(|m| !names.contains(&self.items.entries[m.0].item.name)).collect();
        let taken: Vec<_> = others.iter().map(|o| o.1).collect();
        let plan = grid.plan(&taken, Some(target), names.len());
        let all = others.iter().map(|o| self.items.entries[o.0].item.name.clone()).chain(names.iter().cloned());
        let cells: Vec<_> = all.zip(plan.others.into_iter().chain(plan.dropped)).collect();
        for s in &mut self.layout.spaces {
            s.grid.retain(|i| !names.contains(&i.name));
        }
        self.layout.loose.retain(|l| !names.contains(&l.name));
        if let Some(s) = self.layout.space_mut(&id) {
            // Missing items lose their cell to the ones that are here.
            s.grid.retain(|i| !cells.iter().any(|(n, cell)| *n == i.name || *cell == i.cell()));
            s.grid.extend(cells.into_iter().map(|(name, c)| GridItem { name, col: c.col, row: c.row }));
        }
    }

    pub fn open_item(&mut self, name: &str) {
        (self.items.carry, self.items.clicked) = (None, None);
        if let Some(i) = self.items.find(name) {
            launch(self.items.entries[i].item.pidl.clone());
        }
    }

    /// The right button went down on an item. Explorer selects it now, with the others that are selected,
    /// so that only the menu is left to open on release.
    pub fn press_for_menu(&mut self, name: String) {
        if self.items.find(&name).is_none() {
            return;
        }
        if !self.items.selected.contains(&name) {
            self.items.anchor = Some(name.clone());
            self.select(vec![name.clone()]);
        }
        let others = self.selected_on_screen().into_iter().filter(|n| *n != name).collect();
        self.ask_for(name, others, true);
    }

    /// Selects items in Explorer, for something that it does with them. Returns whether that worked.
    fn ask_for(&mut self, name: String, others: Vec<String>, pressed: bool) -> bool {
        let now = Instant::now();
        let asked = Asked { name: name.clone(), others: others.clone(), pressed, at: now, seen: now, open: false };
        let old = self.items.asked.replace(asked);
        // The timer would take back this selection.
        unsafe { _ = KillTimer(Some(self.controller), TIMER_MENU) };
        // While the menu was open, the items stayed selected.
        let selected = old.as_ref().is_some_and(|a| a.open && a.name == name && a.others == others);
        self.show_each(&old.map(|a| a.name).into_iter().chain([name.clone()]).collect::<Vec<_>>());
        if let Some(d) = self.desktop {
            d.activate();
        }
        let find = |entries: &[Entry], n: &String| entries.iter().position(|e| e.item.name == *n);
        let select = |icons: &Icons, entries: &[Entry]| {
            let others: Vec<_> = others.iter().filter_map(|n| find(entries, n)).map(|i| &entries[i].item).collect();
            find(entries, &name).map_or(Ok(()), |i| icons.select(&entries[i].item, &others))
        };
        let done = selected || self.icons(select).is_some();
        if !done {
            self.items.asked = None;
            self.show_each(&[name]);
        }
        done
    }

    /// The right button came up over this item, or elsewhere. Explorer opens the menu, so it is the same
    /// one as always.
    pub fn release_for_menu(&mut self, over: Option<String>) {
        let Some(a) = self.items.asked.as_mut().filter(|a| a.pressed) else { return };
        a.pressed = false;
        let name = a.name.clone();
        if over.as_ref() != Some(&name) {
            self.items.asked = None;
            self.icons(|i, _| i.select_none());
            return self.show_each(&[name]);
        }
        let now = Instant::now();
        (a.at, a.seen, a.open) = (now, now, true);
        if let Some(d) = self.desktop {
            d.open_menu(cursor());
        }
        unsafe { SetTimer(Some(self.controller), TIMER_MENU, 50, None) };
    }

    /// Takes the selection back once the menu is closed. Otherwise a click on the empty desktop would
    /// open the menu of this item again. Not earlier, because "Rename" needs it.
    pub fn watch_menu(&mut self) {
        let mut class = [0u16; 64];
        unsafe { GetClassNameW(GetForegroundWindow(), &mut class) };
        // The older menu, behind "Show more options", is a window of its own class that isn't in front.
        let is_open = from_wide(&class).starts_with("XamlExplorerHostIsland") || unsafe { FindWindowW(w!("#32768"), None) }.is_ok_and(|m| unsafe { IsWindowVisible(m) }.as_bool());
        let Some(a) = &mut self.items.asked else { return unsafe { _ = KillTimer(Some(self.controller), TIMER_MENU) } };
        if is_open {
            a.seen = Instant::now();
        }
        let (age, closed) = (a.at.elapsed().as_millis(), a.seen.elapsed().as_millis());
        // It can take a while to open for the first time.
        let done = if a.seen > a.at { closed > 200 } else { age > 5000 };
        if done && !self.items.naming {
            a.open = false;
            let name = a.name.clone();
            unsafe { _ = KillTimer(Some(self.controller), TIMER_MENU) };
            self.icons(|i, _| i.select_none());
            self.show_each(&[name]);
        }
    }

    fn name_box(&self) -> Option<(HWND, HWND)> {
        let list = self.desktop?.icon_list()?;
        let edit = unsafe { FindWindowExW(Some(list), None, w!("Edit"), None) }.ok()?;
        unsafe { IsWindowVisible(edit) }.as_bool().then_some((list, edit))
    }

    /// "Rename" in the menu opens a box among Explorer's hidden icons.
    fn look_for_name_box(&mut self) {
        if self.shows_items() && !self.items.naming && self.name_box().is_some() {
            self.items.naming = true;
            self.items.named = self.items.asked.as_ref().filter(|a| !a.pressed).map(|a| a.name.clone());
            self.follow_name_box();
            unsafe { SetTimer(Some(self.controller), TIMER_NAME, 30, None) };
        }
    }

    /// Shows only that box, at the item, for as long as it is open.
    pub fn follow_name_box(&mut self) {
        let (Some(d), Some(a), true) = (self.desktop, self.items.arrangement, self.items.naming) else {
            // Containers was turned off meanwhile.
            return unsafe { _ = KillTimer(Some(self.controller), TIMER_NAME) };
        };
        let name = self.items.named.clone();
        let Some((list, edit)) = self.name_box() else {
            (self.items.naming, self.items.name_box) = (false, None);
            unsafe { _ = KillTimer(Some(self.controller), TIMER_NAME) };
            d.hide_icons(true);
            self.items.named = None;
            // Unless another item is being asked for already.
            if self.items.asked.as_ref().is_none_or(|a| !a.pressed && Some(&a.name) == name.as_ref()) {
                self.items.asked = None;
                self.icons(|i, _| i.select_none());
            }
            // Its name can show again.
            if let Some(w) = name.and_then(|n| self.items.entries[self.items.find(&n)?].window) {
                _ = unsafe { SetWindowRgn(w, None, false) };
            }
            return self.place_items();
        };
        unsafe {
            let mut r = RECT::default();
            _ = GetWindowRect(edit, &mut r);
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            let area = pictures::label_area(&a);
            let place = name.and_then(|n| self.corner_of(&n)).map(|c| (c.0 + area.x + (area.w - w) / 2, c.1 + area.y - 2));
            let at = place.unwrap_or((r.left, r.top));
            let (x, y) = Desktop::to_child(list, at.0, at.1);
            if at != (r.left, r.top) {
                _ = SetWindowPos(edit, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
            let area = Some(Rect::new(x, y, w, h));
            if self.items.name_box != area {
                self.items.name_box = area;
                paint::set_region(list, &[RECT { left: x, top: y, right: x + w, bottom: y + h }]);
                // Where the box was before, the desktop has to be drawn again.
                _ = RedrawWindow(GetParent(list).ok(), None, None, RDW_INVALIDATE | RDW_ERASE);
                // Explorer didn't draw it while it was hidden.
                _ = RedrawWindow(Some(edit), None, None, RDW_INVALIDATE | RDW_ERASE | RDW_FRAME);
            }
        }
        self.uncover_name_box();
    }

    /// The box is behind our windows, so they leave out the name of this item.
    fn uncover_name_box(&mut self) {
        let (Some(a), Some(name)) = (self.items.arrangement, &self.items.named) else { return };
        let Some(i) = self.items.find(name) else { return };
        match self.items.entries[i].window {
            Some(w) => paint::set_region(w, &[RECT { left: 0, top: 0, right: a.spacing.0, bottom: pictures::label_area(&a).y - 1 }]),
            None => _ = self.space_of(&self.items.entries[i].item.name.clone()).map(|k| self.cut_grip(k)),
        }
    }
}

/// Whether Escape is down, or was pressed since the last time this was asked.
fn escape_pressed() -> bool {
    unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) != 0 }
}

/// Whether the pointer moved far enough from where the button went down.
fn is_drag(from: (i32, i32), now: (i32, i32)) -> bool {
    let limit = unsafe { (GetSystemMetrics(SM_CXDRAG), GetSystemMetrics(SM_CYDRAG)) };
    (now.0 - from.0).abs() >= limit.0 || (now.1 - from.1).abs() >= limit.1
}

fn light(c: &mut Canvas, r: Rect, lit: Lit, light_glass: bool) {
    let dip = |v: i32| v as f64 / c.scale;
    let area = Area::new(dip(r.x) + 1.0, dip(r.y), dip(r.w) - 2.0, dip(r.h) - 1.0);
    let color = if light_glass { DEEP } else { ACCENT };
    let (fill, border) = match (lit.selected, lit.hot) {
        (false, false) => return,
        (false, true) => (0x2EFFFFFF, 0x40FFFFFF),
        (true, false) => (with_alpha(color, 0x50), with_alpha(color, 0x99)),
        (true, true) => (with_alpha(color, 0x70), with_alpha(color, 0xD0)),
    };
    c.fill_round(fill, area, 4.0);
    c.border(border, area, 4.0, 1.0, None);
}
