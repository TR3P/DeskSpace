//! The desktop items. DeskSpace draws all of them: those in a Space are part
//! of the picture of its glass, so they move as one, and every other item has a window of its own.
//! Explorer's icons are hidden meanwhile, and keep their places for when they are shown again.
use super::app::{child, cursor, destroy, mouse_is_down, with, App, View, FLOOR, ITEM, PREVIEW, TIMER_CARRY, TIMER_HOT, TIMER_KEYS, TIMER_LEFT, TIMER_LOOK, TIMER_MENU, TIMER_NAME, TIMER_READ, TIMER_RENAME, WM_DROP, WM_FILE_MENU, WM_ITEMS_CHANGED, WM_NEAR_CHANGED, WM_STRAY, WM_WORK};
use super::desktop::{Desktop, Monitor};
use super::drops::{self, Load};
use super::icons::{Arrangement, Icons, Item, Pidl};
use super::pictures::{self, Job, Loaded, Shape};
use super::outside::{self, Answer, Ask, Found, Subject, Work};
use super::shows::Place;
use super::keep::{self, Kept};
use super::{from_wide, log, paint, waiting};
use deskspace_core::shortcut::{Action, Shortcut};
use deskspace_core::access::{self, Kind, Node};
use deskspace_core::geometry;
use deskspace_core::theme;
use deskspace_core::flow::{self, Flow, Target};
use deskspace_core::history::State;
use deskspace_core::layout::{Area, IconSize, LooseItem, Sort, Space};
use deskspace_core::loose::{self, free_spot};
use deskspace_core::origin;
use deskspace_core::raster::{self, with_alpha, Canvas, ACCENT};
use deskspace_core::rect::Rect;
use deskspace_core::{shows, sort};
use deskspace_core::tile::Tile;
use std::cell::RefCell;
use std::collections::HashSet;
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::{GdiFlush, RedrawWindow, SetWindowRgn, RDW_ERASE, RDW_FRAME, RDW_INVALIDATE};
use windows::Win32::System::Ole::{IDropTarget, DROPEFFECT, DROPEFFECT_MOVE};
use windows::Win32::System::Com::{IDataObject, CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::SystemServices::{MK_CONTROL, MK_LBUTTON, MK_SHIFT, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// The highlight on a light Space, where the usual one can't be seen.
const DEEP: u32 = 0xFF1D6FD8;
/// The box that selects items.
const BOX: (u32, u32) = (0x40478EDC, 0xFF478EDC);
/// How often to look for files that are missing, or on another computer.
const LOOK_EVERY: Duration = Duration::from_secs(60);
/// How long Explorer can take to load the desktop. After that, it is taken to be empty.
const LOADED: Duration = Duration::from_secs(20);
/// How long one picture can hold up all items at the start.
const PATIENCE: Duration = Duration::from_millis(1500);
/// How often the pictures are saved while they change.
const KEEP_EVERY: Duration = Duration::from_secs(60);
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
    /// The picture for its Space, if that shows it in another way. It comes later than the shape.
    own: Option<(Shape, Option<Tile>)>,
    /// That picture isn't right anymore. It shows until the new one is there.
    stale: bool,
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
    flow: Flow,
    /// Where dragged items would go, and how many.
    gap: Option<(usize, usize)>,
    /// Each with how it is lit up.
    items: Vec<(String, Lit)>,
}

/// The items of a Space, and where they go.
struct Shown {
    items: Vec<usize>,
    flow: Flow,
    gap: Option<(usize, usize)>,
}

impl Shown {
    /// Where the item is that comes at this place among the others.
    fn place(&self, n: usize) -> usize {
        self.gap.map_or(n, |(at, count)| Flow::with_gap(n, at, count))
    }

    /// The item at a point of the Space.
    fn at(&self, x: i32, y: i32) -> Option<usize> {
        let place = self.flow.at(x, y)?;
        (0..self.items.len()).find(|&n| self.place(n) == place).map(|n| self.items[n])
    }
}

/// An item on the screen.
struct Seen {
    item: usize,
    space: Option<isize>,
    rect: Rect,
    /// The part of it that isn't scrolled away.
    shown: Option<Rect>,
    in_list: bool,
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
    /// Their files, for an item under the pointer that takes them.
    load: Option<Load>,
    /// That item, such as a folder.
    into: Option<String>,
    /// The pointer is on another app, so Windows handles the drag.
    out: bool,
}

/// Files that were dropped here and will be on the desktop soon.
struct Expected {
    /// In lower case, without the extension. Empty for something else, such as text.
    names: Vec<String>,
    /// The ID of a Space, for its end.
    space: Option<String>,
    at: (i32, i32),
    until: Instant,
}

/// A scrollbar that is dragged: its Space, where the drag started, and how far it was scrolled then.
struct Sliding {
    key: isize,
    from: i32,
    scroll: i32,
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
    /// The start of a name that was typed, and when.
    typed: Option<(String, Instant)>,
    icons: Option<Icons>,
    /// Why the desktop could not be asked, as it was logged last.
    failed: Option<String>,
    arrangement: Option<Arrangement>,
    entries: Vec<Entry>,
    /// All pictures were there once, so Explorer's icons can go.
    ready: bool,
    carry: Option<Carry>,
    band: Option<Band>,
    sliding: Option<Sliding>,
    /// The mouse button was already up when a drag was last checked.
    released: bool,
    selected: Vec<String>,
    /// Where a click or an arrow key with Shift starts from.
    anchor: Option<String>,
    /// The last one that was clicked or reached with an arrow key.
    focus: Option<String>,
    /// Its name was clicked. It can be renamed unless a second click follows and opens it.
    clicked: Option<String>,
    /// Takes the mouse on the empty desktop, and the place it covers. It draws nothing.
    floor: Option<(HWND, Rect)>,
    hot: Option<String>,
    asked: Option<Asked>,
    /// Explorer's box for a new name is open.
    naming: bool,
    /// The keyboard is with Explorer for a moment, so that it handles a key.
    lent: bool,
    /// The item that the box belongs to, if DeskSpace opened the menu for it.
    named: Option<String>,
    /// Where that box was last seen.
    name_box: Option<Rect>,
    /// "Show desktop icons" is off, so ours are hidden too.
    away: bool,
    changes: Changes,
    hook: Option<Hook>,
    /// The folders whose files are desktop items.
    desktops: Vec<String>,
    /// The items that show in more than one Space, under their names there.
    pub twins: Vec<Found>,
    /// The files elsewhere that Spaces refer to, as they were last seen.
    outside: Vec<Found>,
    /// Those that are looked up now, or were without a result.
    looking: Vec<String>,
    /// When missing ones were last looked for.
    looked: Option<Instant>,
    /// The desktop items in Spaces that are known by their number too.
    checked: HashSet<String>,
    near: Near,
    /// Those to look up soon.
    look_soon: Vec<String>,
    /// Those that were dropped on the empty desktop, and where.
    strays: Option<(Vec<String>, (i32, i32), MODIFIERKEYS_FLAGS)>,
    /// What to do with files next.
    work: Vec<Work>,
    /// Files that are dropped on something, and whether that is undone by Windows alone.
    handed: bool,
    /// What was dropped on an item, and where.
    dropped: Option<(Load, (i32, i32))>,
    /// Items that were moved into something. Not shown until it is clear whether they are gone.
    left: Vec<String>,
    /// Where files from another window would go: into an item, or to the end of a Space, and how many.
    visit: (Option<String>, Option<(isize, usize)>),
    expected: Option<Expected>,
    /// Those that are shown as they were before, until Explorer lists them.
    unsure: HashSet<String>,
    /// When this desktop was found, and when its pictures began to load.
    since: Option<Instant>,
    loading: Option<Instant>,
    /// How many pictures are on their way.
    awaited: usize,
    /// The saved pictures are not right anymore, and when they were saved last.
    changed: bool,
    kept: Option<Instant>,
}

/// What happened on the desktop, with the old and the new name of an item.
type Change = (SHCNE_ID, Option<String>, Option<String>);

thread_local! {
    /// Changes that the app has not looked at yet.
    static NOTED: RefCell<Vec<Change>> = const { RefCell::new(Vec::new()) };
    /// The files elsewhere. Most changes around them are about something else.
    static NEAR: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Asks Explorer to tell about changes to files elsewhere, and to the folders they are in.
#[derive(Default)]
struct Near {
    ids: Vec<u32>,
    names: Vec<String>,
}

impl Drop for Near {
    fn drop(&mut self) {
        self.ids.iter().for_each(|id| unsafe { _ = SHChangeNotifyDeregister(*id) });
    }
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

impl Items {
    /// The window behind everything, which has the keyboard.
    pub fn floor_window(&self) -> Option<HWND> {
        self.floor.map(|f| f.0)
    }

    fn listen(&mut self, controller: HWND, desktop: &Desktop) {
        let Some(list) = desktop.icon_list() else { return };
        self.desktops = outside::desktops();
        self.changes = Changes::default();
        self.changes.id = register(controller);
        unsafe extern "system" fn focused(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
            with(|a| {
                a.look_for_name_box();
                a.take_keys();
            });
        }
        unsafe {
            let mut process = 0;
            let thread = GetWindowThreadProcessId(list, Some(&mut process));
            let hook = SetWinEventHook(EVENT_OBJECT_FOCUS, EVENT_OBJECT_FOCUS, None, Some(focused), process, thread, WINEVENT_OUTOFCONTEXT);
            self.hook = (!hook.is_invalid()).then_some(Hook(hook));
        }
    }

    fn find(&self, name: &str) -> Option<usize> {
        self.entries.iter().position(|e| e.item.name == name)
    }

    /// These pictures are not right anymore.
    pub fn draw_again(&mut self, names: Vec<String>) {
        self.changes.redraw.extend(names);
    }

    /// Whether this is a file elsewhere that a Space only refers to.
    pub fn is_outside(&self, name: &str) -> bool {
        match self.find(name) {
            Some(i) => self.entries[i].item.outside,
            None => origin::is_outside(name, &self.desktops),
        }
    }

    fn size(&self) -> (i32, i32) {
        self.arrangement.map_or((76, 100), |a| a.spacing)
    }

    fn is_lifted(&self, name: &str) -> bool {
        self.left.iter().any(|l| l == name) || self.carry.as_ref().is_some_and(|c| c.lifted.iter().any(|l| l.0 == name))
    }

    /// Whether an item or a scrollbar is pressed or dragged, or a box is drawn to select items.
    pub fn is_carrying(&self) -> bool {
        self.carry.is_some() || self.band.is_some() || self.sliding.is_some()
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
    // The desktop itself, for items that are not files.
    let root = [0u16];
    let folders: Vec<_> = [FOLDERID_Desktop, FOLDERID_PublicDesktop].iter().filter_map(known).collect();
    let all: Vec<_> = [root.as_ptr() as *const ITEMIDLIST].into_iter().chain(folders.iter().map(|f| f.0 as _)).collect();
    listen_to(controller, WM_ITEMS_CHANGED, SHCNRF_ShellLevel | SHCNRF_InterruptLevel, events, &all)
}

fn known(id: &windows::core::GUID) -> Option<Pidl> {
    unsafe { SHGetKnownFolderIDList(id, KF_FLAG_DEFAULT.0 as u32, None) }.ok().map(Pidl)
}

fn listen_to(controller: HWND, msg: u32, sources: SHCNRF_SOURCE, events: SHCNE_ID, folders: &[*const ITEMIDLIST]) -> u32 {
    let entries: Vec<_> = folders.iter().map(|p| SHChangeNotifyEntry { pidl: *p as _, fRecursive: false.into() }).collect();
    unsafe { SHChangeNotifyRegister(controller, sources | SHCNRF_NewDelivery, events.0 as i32, msg, entries.len() as i32, entries.as_ptr()) }
}

/// Listens to the folders of files elsewhere, and to the folders above, which can get another name. Only
/// for what Explorer and other apps do through Windows' own file operations. For the rest, Windows would
/// keep these folders open, and no app could rename one that they are in.
fn listen_near(controller: HWND, files: &[&Found]) -> Vec<u32> {
    let (mut close, mut above) = (Vec::new(), Vec::new());
    let mut seen = HashSet::new();
    for f in files {
        let pidl = f.pidl.clone();
        for (n, folder) in origin::folders(&f.name).enumerate() {
            unsafe { _ = ILRemoveLastID(Some(pidl.0)) };
            if seen.insert((n == 0, folder.to_lowercase())) {
                if n == 0 { close.push(pidl.clone()) } else { above.push(pidl.clone()) }
            }
        }
    }
    let drives: Vec<_> = known(&FOLDERID_ComputerFolder).into_iter().collect();
    let folders = SHCNE_MKDIR | SHCNE_RMDIR | SHCNE_RENAMEFOLDER | SHCNE_UPDATEDIR;
    let all = folders | SHCNE_CREATE | SHCNE_DELETE | SHCNE_RENAMEITEM | SHCNE_UPDATEITEM | SHCNE_ATTRIBUTES;
    let sets = [(close, all), (above, folders), (drives, SHCNE_DRIVEADD | SHCNE_DRIVEREMOVED | SHCNE_MEDIAINSERTED | SHCNE_MEDIAREMOVED)];
    let listen = |(folders, events): (Vec<Pidl>, SHCNE_ID)| {
        let folders: Vec<_> = folders.iter().map(|p| p.0 as *const ITEMIDLIST).collect();
        (!folders.is_empty()).then(|| listen_to(controller, WM_NEAR_CHANGED, SHCNRF_ShellLevel, events, &folders))
    };
    sets.into_iter().filter_map(listen).filter(|id| *id != 0).collect()
}

/// Whether a change is about a file: the file itself, or something that it is in.
fn concerns((event, from, to): &Change, name: &str) -> bool {
    let is = |p: &String| p.to_lowercase() == name.to_lowercase();
    match *event {
        // Also comes for a folder whenever something in it changes.
        SHCNE_UPDATEITEM | SHCNE_ATTRIBUTES => from.as_ref().is_some_and(is),
        SHCNE_UPDATEDIR => origin::folder(name).zip(from.as_ref()).is_some_and(|(f, p)| f.to_lowercase() == p.trim_end_matches('\\').to_lowercase()),
        SHCNE_UPDATEIMAGE | SHCNE_ASSOCCHANGED => false,
        _ => [from, to].into_iter().flatten().any(|p| origin::is_within(name, p)),
    }
}

/// Notes a change on the desktop, to read the items soon. Several can arrive together. Explorer can also
/// send one while the app is in use. If it got lost, a renamed item would look like a new one, and leave
/// its Space. So this works without the app, and the timer runs until the app has read the items.
pub unsafe fn note_change(controller: HWND, msg: u32, wp: WPARAM, lp: LPARAM) {
    let (mut ids, mut event) = (std::ptr::null_mut(), 0);
    let lock = SHChangeNotification_Lock(HANDLE(wp.0 as _), lp.0 as u32, Some(&mut ids), Some(&mut event));
    if lock.is_invalid() {
        return;
    }
    let (from, to) = if ids.is_null() { (None, None) } else { (path(*ids), path(*ids.add(1))) };
    _ = SHChangeNotification_Unlock(HANDLE(lock.0));
    let change = (SHCNE_ID(event as u32), from, to);
    if msg == WM_NEAR_CHANGED && !NEAR.with_borrow(|n| n.iter().any(|n| concerns(&change, n))) {
        return;
    }
    NOTED.with_borrow_mut(|n| n.push(change));
    SetTimer(Some(controller), TIMER_READ, 60, None);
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
        self.items.ready && self.desktop.is_some_and(|d| d.shows_icons())
    }

    /// Brings the Spaces up to date whose items changed.
    fn show_all_members(&mut self) {
        let changed = self.views.iter().filter(|v| *v.drawn.borrow() != self.to_draw(v)).map(|v| v.key);
        changed.collect::<Vec<_>>().into_iter().for_each(|k| self.show_members(k));
    }

    /// Starts over for a new desktop window, with the items as they were before Explorer ended or as they
    /// were saved.
    pub fn restore_items(&mut self) {
        self.drop_floor();
        let old = std::mem::take(&mut self.items);
        let saved = self.saved.take();
        self.items = Items { failed: old.failed, since: Some(Instant::now()), desktops: outside::desktops(), ..Default::default() };
        let (arrangement, all) = match old.arrangement.filter(|_| !old.entries.is_empty()) {
            Some(a) => {
                let modified = |n: &str| old.outside.iter().find(|f| f.name == n).map_or(0, |f| f.modified);
                let kept = |e: Entry| {
                    e.window.into_iter().for_each(destroy);
                    let own = e.own.and_then(|o| Some((o.0, o.1?)));
                    Kept { modified: modified(&e.item.name), item: e.item, picture: e.picture, own }
                };
                (a, old.entries.into_iter().map(kept).collect())
            }
            None => match saved {
                Some(s) => (s.arrangement, s.items),
                None => return,
            },
        };
        let used: HashSet<String> = self.layout.members().cloned().collect();
        let (mut files, mut shown) = (Vec::new(), Vec::new());
        for k in all {
            let i = &k.item;
            if i.outside {
                let f = Found { name: i.name.clone(), pidl: i.pidl.clone(), label: i.label.clone(), missing: i.missing, known: !i.missing, modified: k.modified };
                match shows::space(&i.name) {
                    Some(_) => shown.push(f),
                    // The layout can be another one now.
                    None if !used.contains(&i.name) => continue,
                    None => files.push(f),
                }
            } else if origin::is_outside(&i.name, &self.items.desktops) {
                // The desktop is another folder now.
                continue;
            }
            self.items.unsure.insert(i.name.clone());
            let own = k.own.map(|(shape, t)| (shape, Some(t)));
            self.items.entries.push(Entry { item: k.item, picture: k.picture, own, stale: false, window: None, corner: (0, 0), shown: None });
        }
        self.items.outside = files;
        self.show_before(shown);
        let twins = self.items.entries.iter().map(|e| e.item.clone()).collect::<Vec<_>>();
        self.find_twins(&twins);
        self.items.arrangement = Some(arrangement);
        self.items.ready = self.items.entries.iter().any(|e| !e.item.outside);
    }

    /// Takes over the current desktop window.
    pub fn start_items(&mut self) {
        let Some(d) = self.desktop else { return };
        self.items.listen(self.controller, &d);
        if self.items.ready {
            self.place_items();
            self.replace_icons();
            self.timing.note("saved items");
            let files = self.items.outside.iter().map(|f| f.name.clone()).collect::<Vec<_>>();
            self.look_again(&files);
        }
        self.read_items();
    }

    /// Hides Explorer's icons once ours are on the screen, so the desktop is never empty.
    fn replace_icons(&mut self) {
        wait_for_screen();
        if let Some(d) = self.desktop {
            d.hide_icons(true);
        }
        self.items_are_there();
    }

    /// Whether nothing is shown as it was before anymore, and no picture is missing.
    pub fn is_up_to_date(&self) -> bool {
        let i = &self.items;
        i.ready && i.unsure.is_empty() && i.awaited == 0 && !i.entries.iter().any(|e| e.picture.is_none())
    }

    /// Saves the names and pictures for the next start, if they changed.
    pub fn keep_pictures(&mut self, now: bool) {
        let wait = self.items.kept.is_some_and(|t| t.elapsed() < KEEP_EVERY);
        if !self.items.changed || !now && (wait || self.items.is_carrying()) || !self.is_up_to_date() {
            return;
        }
        let Some(a) = self.items.arrangement else { return };
        let modified = |i: &Item| self.file(&i.name).map_or(0, |f| f.modified);
        let all = self.items.entries.iter().map(|e| {
            let own = e.own.as_ref().and_then(|o| Some((o.0, o.1.as_ref()?)));
            (&e.item, modified(&e.item), e.picture.as_ref(), own)
        });
        let bytes = keep::bytes(a, all);
        (self.items.changed, self.items.kept) = (false, Some(Instant::now()));
        if now {
            keep::save(&bytes);
        } else {
            std::thread::spawn(move || keep::save(&bytes));
        }
    }

    /// Tries again while Explorer has nothing to show yet, such as right after sign-in.
    pub fn wait_for_items(&mut self) {
        // One picture can take long.
        self.take_over();
        if self.items.entries.is_empty() || !self.items.unsure.is_empty() {
            self.read_items();
        }
    }

    /// Hides or shows the items together with "Show desktop icons".
    pub fn follow_icons(&mut self, shown: bool) {
        if self.items.away == shown {
            self.items.away = !shown;
            self.place_items();
        }
    }

    /// Hands the desktop back to Explorer.
    pub fn stop_items(&mut self) {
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
        run(self).inspect(|_| self.items.failed = None).unwrap_or_else(|e: windows::core::Error| {
            // Without an error, there is no desktop to connect to yet. It is asked for again and again.
            let text = if e.code().is_ok() { "Explorer has no desktop yet".into() } else { format!("Desktop items: {e}") };
            if self.items.failed.as_ref() != Some(&text) {
                log::add(&text);
                self.items.failed = Some(text);
            }
            self.items.icons = None;
            None
        })
    }

    /// Takes over the changes that were noted.
    fn take_changes(&mut self) {
        let noted = NOTED.take();
        if noted.is_empty() {
            return;
        }
        let (mut look, mut by_user) = (Vec::new(), false);
        for change in noted {
            let about: Vec<_> = self.layout.members().filter(|n| origin::is_file(n) && concerns(&change, n)).cloned().collect();
            let c = &mut self.items.changes;
            c.last = Some(Instant::now());
            let (event, from, to) = change;
            let here = [&from, &to].into_iter().flatten().any(|p| origin::is_file(p) && !origin::is_outside(p, &self.items.desktops));
            by_user |= here && matches!(event, SHCNE_CREATE | SHCNE_DELETE | SHCNE_MKDIR | SHCNE_RMDIR | SHCNE_RENAMEITEM | SHCNE_RENAMEFOLDER);
            match (event, from, to) {
                (SHCNE_RENAMEITEM | SHCNE_RENAMEFOLDER, Some(from), Some(to)) => {
                    // Also what is in a folder with a new name.
                    c.renamed.extend(about.iter().filter(|n| **n != from).filter_map(|n| Some((n.clone(), origin::follow(n, &from, &to)?))));
                    c.renamed.push((from, to));
                }
                (SHCNE_UPDATEITEM | SHCNE_CREATE | SHCNE_ATTRIBUTES, Some(name), _) => {
                    c.redraw.extend(about.iter().filter(|n| **n != name).cloned());
                    c.redraw.push(name);
                }
                (SHCNE_UPDATEIMAGE | SHCNE_ASSOCCHANGED, ..) => c.redraw_all = true,
                _ => {}
            }
            look.extend(about);
        }
        if by_user {
            self.note_files();
        }
        if !look.is_empty() {
            self.look_again(&look);
        }
    }

    /// Files on the desktop changed. If that is likely the user's work here, undo starts with it.
    fn note_files(&mut self) {
        let recent = |t: Option<Instant>, s| t.is_some_and(|t| t.elapsed() < Duration::from_secs(s));
        // One action can tell about it several times. An undo by Explorer changes files too.
        let known = recent(self.files_noted, 1) || recent(self.files_turned, 3);
        let here = self.desktop.is_some_and(|d| d.is_active()) || recent(self.files_handed, 10);
        if here && !known {
            self.history.note_files();
        }
        if here {
            self.files_noted = Some(Instant::now());
        }
    }

    /// Reads the items a few times after a change, because Explorer lists new ones up to a second later.
    pub fn read_changes(&mut self) {
        self.read_items();
        let recent = self.items.changes.last.is_some_and(|t| t.elapsed() < SETTLED);
        if recent { self.start_timer(TIMER_READ, 250) } else { self.stop_timer(TIMER_READ) }
    }

    /// Brings the items up to date with Explorer.
    pub fn read_items(&mut self) {
        self.take_changes();
        if self.items.carry.is_some() {
            return;
        }
        let Some((arrangement, mut all)) = self.icons(|i, _| Ok((i.arrangement()?, i.items()?))) else { return };
        // Explorer can have sent more meanwhile, about what is in the list by now.
        self.take_changes();
        // Explorer is still loading them, unless the last one is gone for a while.
        let recent = self.items.changes.last.is_some_and(|t| t.elapsed() < SETTLED);
        let loads = self.items.since.is_some_and(|t| t.elapsed() < LOADED);
        let early = loads && (self.items.entries.is_empty() || !self.items.unsure.is_empty());
        if all.is_empty() && (early || recent) {
            return;
        }
        self.timing.note("Windows' list");
        // Explorer lists them bit by bit at first. Those that it will list stay meanwhile.
        let there = |i: &Item| !i.outside && (i.name.starts_with("::") || std::path::Path::new(&i.name).exists());
        let mut unsure = std::mem::take(&mut self.items.unsure);
        let listed: HashSet<_> = all.iter().map(|i| i.name.clone()).collect();
        let later = |e: &&Entry| loads && unsure.contains(&e.item.name) && !listed.contains(&e.item.name) && there(&e.item);
        let later: Vec<_> = self.items.entries.iter().filter(later).map(|e| e.item.clone()).collect();
        self.items.unsure = later.iter().map(|i| i.name.clone()).collect();
        unsure.retain(|n| !self.items.unsure.contains(n));
        all.extend(later);
        let new_shape = self.items.arrangement.map(|a| (a.spacing, a.icon, a.shadow, a.plate)) != Some((arrangement.spacing, arrangement.icon, arrangement.shadow, arrangement.plate));
        self.items.arrangement = Some(arrangement);
        let c = &mut self.items.changes;
        let (renamed, redraw) = (std::mem::take(&mut c.renamed), std::mem::take(&mut c.redraw));
        let redraw_all = std::mem::take(&mut c.redraw_all) || new_shape;
        // Most changes, such as saving a file, move nothing.
        let mut moved = self.rename_items(&renamed) || new_shape;
        all.extend(self.referred());
        self.find_twins(&all);
        all.extend(self.shown_items());
        let mut old = std::mem::take(&mut self.items.entries);
        let (mut jobs, mut old_rows) = (Vec::new(), Vec::new());
        for item in all {
            let known = old.iter().position(|e| e.item.name == item.name).map(|i| old.swap_remove(i));
            if redraw_all || unsure.contains(&item.name) || known.as_ref().is_none_or(|e| (&e.item.label, e.item.missing) != (&item.label, item.missing)) || redraw.contains(&item.name) {
                jobs.push(Job { name: item.name.clone(), label: item.label.clone(), pidl: item.pidl.clone(), shape: None, dim: item.missing });
                old_rows.push(item.name.clone());
            }
            self.items.entries.push(match known {
                Some(e) => Entry { item, ..e },
                None => {
                    moved = true;
                    Entry { item, picture: None, own: None, stale: false, window: None, corner: (0, 0), shown: None }
                }
            });
        }
        if !old.is_empty() {
            moved = true;
            let Items { selected, entries, .. } = &mut self.items;
            selected.retain(|n| entries.iter().any(|e| e.item.name == *n));
        }
        let gone: Vec<_> = old.iter().map(|e| e.item.name.clone()).filter(|n| !self.items.left.contains(n)).collect();
        if !gone.is_empty() {
            self.look_again(&gone);
        }
        old.into_iter().filter_map(|e| e.window).for_each(destroy);
        self.recognize();
        self.listen_near();
        self.items.changed |= moved || !jobs.is_empty();
        if !jobs.is_empty() {
            self.items.loading.get_or_insert_with(Instant::now);
            self.load_pictures(jobs, arrangement);
            self.items.entries.iter_mut().filter(|e| old_rows.contains(&e.item.name)).for_each(|e| e.stale = true);
        }
        if moved {
            self.rules_soon();
        }
        if moved {
            // That sorts them too.
            self.place_items();
        } else if self.sort_items() {
            self.place_items();
            self.save();
        } else {
            self.load_own();
        }
        // With an empty desktop, there are no pictures to wait for.
        self.take_over();
    }

    /// Hides Explorer's icons once all pictures are there, or take too long. Returns whether it did that now.
    fn take_over(&mut self) -> bool {
        let waits = self.items.entries.iter().any(|e| e.picture.is_none() && !e.item.outside);
        // Before that, nothing was listed yet.
        let late = self.items.loading.is_some_and(|t| t.elapsed() > PATIENCE);
        if self.items.ready || self.items.arrangement.is_none() || waits && !late {
            return false;
        }
        self.items.ready = true;
        self.place_items();
        self.replace_icons();
        self.timing.note("items");
        // An item that is still selected would get the menu of the empty desktop.
        self.icons(|i, _| i.select_none());
        true
    }

    /// Keeps the places of items that got a new name. Returns whether any did.
    fn rename_items(&mut self, renamed: &[(String, String)]) -> bool {
        let mut any = false;
        for (from, to) in renamed {
            // Many apps save a file by renaming the old one and writing a new one in its place.
            if !from.eq_ignore_ascii_case(to) && std::path::Path::new(from).exists() {
                continue;
            }
            // A file that was moved off the desktop elsewhere stays in its Space. One that was dropped on
            // a folder here, or deleted, leaves it, but comes back to it with undo.
            let gone = origin::is_outside(to, &self.items.desktops) && (self.items.left.contains(from) || origin::is_recycled(to));
            if gone && !self.is_loose(from) {
                continue;
            }
            any |= self.follow_file(from, to);
        }
        if any {
            self.save();
        }
        any
    }

    /// Gives an item another name everywhere here. It keeps its place, and its picture until the new one
    /// is there. Returns whether it was known.
    fn follow_file(&mut self, from: &str, to: &str) -> bool {
        self.history.refer(from, to);
        if !self.layout.refer(from, to) {
            return false;
        }
        let i = &mut self.items;
        let marked = i.selected.iter_mut().chain(&mut i.anchor).chain(&mut i.focus).chain(&mut i.hot);
        marked.filter(|n| *n == from).for_each(|n| *n = to.into());
        i.checked.remove(from);
        i.checked.remove(to);
        i.outside.retain(|f| f.name != from);
        let outside = origin::is_outside(to, &i.desktops);
        let known = i.entries.iter().any(|e| e.item.name == to);
        if let Some(e) = i.entries.iter_mut().find(|e| e.item.name == from).filter(|_| !known) {
            (e.item.name, e.item.outside) = (to.into(), outside);
            if outside && !i.outside.iter().any(|f| f.name == to) {
                // As it was, until it is looked up.
                i.outside.push(Found { name: to.into(), pidl: e.item.pidl.clone(), label: e.item.label.clone(), missing: e.item.missing, known: !e.item.missing, modified: 0 });
            }
        }
        if outside && self.layout.members().any(|n| n == to) {
            self.look_for(vec![to.into()]);
        }
        true
    }

    /// The user found a missing file, or Windows gave one another name.
    pub fn replace_file(&mut self, from: &str, to: &str) {
        if shows::space(from).is_some() {
            self.check_shown(true);
        }
        let from = &self.real_names(&[from.into()])[0];
        if self.follow_file(from, to) {
            self.save();
            self.read_items();
            self.place_items();
        }
    }

    /// Windows is done with a new name from the box here.
    pub fn file_renamed(&mut self, from: &str, to: Option<&str>) {
        match to {
            Some(to) => {
                self.history.note_files();
                self.files_noted = Some(Instant::now());
                self.replace_file(from, to);
            }
            None => self.look_again(&[from.into()]),
        }
    }

    pub fn pictures_loaded(&mut self, loaded: Loaded) {
        let mut spaces = Vec::new();
        let mut found = false;
        self.items.awaited = self.items.awaited.saturating_sub(loaded.len());
        for (name, shape, tile) in loaded {
            if let Some(Shape::Small(size)) = shape {
                self.found_picture(name, size, tile);
                found = true;
                continue;
            }
            let Some(i) = self.items.find(&name) else { continue };
            self.items.changed = true;
            let e = &mut self.items.entries[i];
            match (shape, &mut e.own) {
                (None, _) => (e.picture, e.shown) = (Some(tile), None),
                (Some(shape), Some(own)) if own.0 == shape => own.1 = Some(tile),
                // For another shape than the one that is needed now.
                _ => continue,
            }
            if shape.is_none() && e.window.is_some() || self.is_loose(&name) {
                self.show_loose(i);
            } else {
                spaces.extend(self.space_of(&name));
            }
        }
        if found {
            self.redraw_finder();
        }
        if self.take_over() {
            return;
        }
        spaces.sort();
        spaces.dedup();
        spaces.into_iter().for_each(|key| self.show_members(key));
    }

    /// The files on the desktop outside of Spaces, with the names that show.
    pub fn loose_files(&self) -> Vec<(String, String)> {
        let items = self.items.entries.iter().map(|e| &e.item).filter(|i| !i.outside && origin::is_file(&i.name) && self.is_loose(&i.name));
        items.map(|i| (i.name.clone(), i.label.clone())).collect()
    }

    pub fn desktop_folders(&self) -> &[String] {
        &self.items.desktops
    }

    /// Whether a name is typed for an item.
    pub fn is_naming(&self) -> bool {
        self.items.naming || self.is_renaming()
    }

    /// Whether a file from elsewhere is gone.
    pub fn is_missing(&self, name: &str) -> bool {
        self.items.outside.iter().any(|f| f.name == name && f.missing)
    }

    pub fn each_item(&self) -> impl Iterator<Item = &Item> {
        self.items.entries.iter().map(|e| &e.item)
    }

    /// Loads pictures of items for the search.
    pub fn load_for(&mut self, names: &[String], shape: Shape) {
        let Some(a) = self.items.arrangement.filter(|_| !names.is_empty()) else { return };
        let items = names.iter().filter_map(|n| self.items.find(n)).map(|i| &self.items.entries[i].item);
        let job = |i: &Item| Job { name: i.name.clone(), label: String::new(), pidl: i.pidl.clone(), shape: Some(shape), dim: i.missing };
        self.load_pictures(items.map(job).collect(), a);
    }

    /// Selects an item, and scrolls to it. Returns its middle on the screen.
    pub fn point_out(&mut self, name: &str) -> Option<(i32, i32)> {
        self.select(vec![name.into()]);
        (self.items.anchor, self.items.focus) = (Some(name.into()), Some(name.into()));
        self.reveal(name);
        let seen = self.on_screen().into_iter().find(|s| self.name_of(s) == name)?;
        let r = seen.shown?;
        Some((r.x + r.w / 2, r.y + r.h / 2))
    }

    /// Looks for what Explorer doesn't tell about.
    pub fn check_items(&mut self) {
        if self.items.carry.is_some() || self.items.naming {
            return;
        }
        let Some(d) = self.desktop else { return };
        if self.shows_items() {
            d.hide_icons(true);
        }
        let now = self.icons(|i, _| Ok((Some(i.arrangement()?), i.count()?)));
        if now.is_some_and(|n| n != (self.items.arrangement, self.items.entries.iter().filter(|e| !e.item.outside).count())) {
            self.read_items();
        }
        if self.items.looked.is_none_or(|t| t.elapsed() > LOOK_EVERY) {
            // Its drive can be connected again.
            let unsure = self.items.outside.iter().filter(|f| f.missing || outside::is_remote(&f.name));
            let unsure = unsure.map(|f| f.name.clone()).collect();
            self.items.looked = Some(Instant::now());
            self.look_for(unsure);
        }
        // Not every app tells Windows what it does with files.
        let near = self.items.outside.iter().filter(|f| !outside::is_remote(&f.name)).map(|f| f.name.clone());
        self.ask_about(near.collect(), true);
        self.place_floor();
        self.take_keys();
        d.stack_items(self.items.entries.iter().filter_map(|e| e.window));
    }

    /// The Space on screen that has an item.
    fn space_of(&self, name: &str) -> Option<isize> {
        let s = self.home(name)?;
        self.views.iter().find(|v| v.id == s.id).map(|v| v.key)
    }

    /// The Space that an item is in, or that shows it by itself.
    pub fn home(&self, name: &str) -> Option<&Space> {
        match shows::space(name) {
            Some(id) => self.layout.space(id),
            None => self.layout.spaces.iter().find(|s| s.items.iter().any(|i| i == name)),
        }
    }

    /// All items of a Space, in order.
    fn names_in(&self, id: &str) -> impl Iterator<Item = &String> {
        let own = self.layout.space(id).into_iter().flat_map(|s| &s.items);
        own.chain(self.shown_in(id).map(|f| &f.name))
    }

    /// The items themselves, for those that Spaces show by themselves. Each only once.
    fn real_names(&self, names: &[String]) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for n in names {
            let real = match shows::space(n) {
                // The desktop can write it in another way.
                Some(_) => self.known(shows::real(n)).unwrap_or_else(|| shows::real(n).into()),
                None => n.clone(),
            };
            if !out.contains(&real) {
                out.push(real);
            }
        }
        out
    }

    /// What is known about a file that Explorer's desktop doesn't have.
    fn file(&self, name: &str) -> Option<&Found> {
        match shows::space(name) {
            Some(id) => self.shown_in(id).find(|f| f.name == name),
            None => self.items.outside.iter().find(|f| f.name == name),
        }
    }

    fn is_list(&self, v: &View) -> bool {
        self.layout.space(&v.id).is_some_and(|s| s.list)
    }

    /// The size of the icons in a Space, if it has one of its own.
    fn icon_size(&self, v: &View) -> Option<IconSize> {
        self.layout.space(&v.id).and_then(|s| s.appearance.icon_size)
    }

    /// How icons are arranged in a Space, which can have a size of its own for them.
    fn arrangement_in(&self, v: &View) -> Option<Arrangement> {
        let a = self.items.arrangement?;
        let Some(size) = self.icon_size(v) else { return Some(a) };
        let (icon, least) = ((size.pixels() * v.scale).round() as i32, (72.0 * v.scale).round() as i32);
        let (w, h) = a.spacing;
        Some(Arrangement { icon, spacing: ((w - a.icon + icon).max(least), h - a.icon + icon), ..a })
    }

    /// How a Space shows its items, if not like the desktop.
    fn shape(&self, v: &View) -> Option<Shape> {
        if self.is_list(v) {
            return Some(Shape::Row(self.icon_size(v), v.scale));
        }
        self.arrangement_in(v).filter(|a| Some(*a) != self.items.arrangement).map(Shape::Icon)
    }

    /// The size of the icons in a Space was changed.
    pub fn icon_size_changed(&mut self, id: &str) {
        let Some(key) = self.views.iter().find(|v| v.id == id).map(|v| v.key) else { return };
        self.load_own();
        self.show_members(key);
    }

    /// The items that a Space shows, in order. Without those that are dragged.
    fn members(&self, v: &View) -> Vec<usize> {
        let items = self.names_in(&v.id).filter(|i| !self.items.is_lifted(i)).filter_map(|i| self.items.find(i));
        items.collect()
    }

    fn lay_out(&self, v: &View) -> Option<Shown> {
        let list = self.is_list(v);
        let cell = if list { (0, flow::list_row(self.icon_size(v), v.scale)) } else { self.arrangement_in(v)?.spacing };
        let items = self.members(v);
        let carry = self.items.carry.as_ref();
        let over = carry.and_then(|c| Some((c.target.filter(|t| t.0 == v.key)?.1, c.lifted.len())));
        let visit = self.items.visit.1.filter(|n| n.0 == v.key).map(|n| (Target::End, n.1));
        let gap = over.or(visit).map(|(t, count)| (t.before(items.len()), count));
        let count = items.len() + gap.map_or(0, |g| g.1);
        let flow = Flow::below(&self.header(v), (v.rect.w, v.rect.h), v.scale, cell, list, count, v.scroll);
        Some(Shown { items, flow, gap })
    }

    /// Loads the pictures for lists and for other sizes that are not there yet.
    pub fn load_own(&mut self) {
        let Some(a) = self.items.arrangement else { return };
        let mut jobs = Vec::new();
        for v in &self.views {
            let Some(shape) = self.shape(v) else { continue };
            for i in self.names_in(&v.id).filter_map(|n| self.items.find(n)).filter(|&i| self.items.entries[i].stale || self.items.entries[i].own.as_ref().is_none_or(|o| o.0 != shape)) {
                jobs.push((i, shape));
            }
        }
        if jobs.is_empty() {
            return;
        }
        let entries = &mut self.items.entries;
        let jobs = jobs.into_iter().map(|(i, shape)| {
            // The old picture shows until the new one is there.
            entries[i].own = Some((shape, entries[i].own.take().and_then(|o| o.1)));
            entries[i].stale = false;
            let item = &entries[i].item;
            Job { name: item.name.clone(), label: item.label.clone(), pidl: item.pidl.clone(), shape: Some(shape), dim: item.missing }
        });
        let jobs = jobs.collect();
        self.load_pictures(jobs, a);
    }

    /// Changes a Space between icons and a list.
    pub fn change_view(&mut self, id: &str) {
        let Some(s) = self.layout.space_mut(id) else { return };
        s.list = !s.list;
        let Some(v) = self.views.iter_mut().find(|v| v.id == id) else { return };
        v.scroll = 0;
        let key = v.key;
        self.load_own();
        self.show_members(key);
        self.save();
    }

    /// Notes how far a Space is really scrolled, before what it shows changes. After something was added, it
    /// is at the end, wherever that is.
    pub fn keep_scroll(&mut self, id: &str) {
        let Some((key, flow)) = self.views.iter().find(|v| v.id == id).and_then(|v| Some((v.key, self.lay_out(v)?.flow))) else { return };
        self.views.iter_mut().filter(|v| v.key == key).for_each(|v| v.scroll = flow.scroll);
    }

    /// Scrolls a Space. Returns whether it moved.
    fn scroll_to(&mut self, key: isize, to: impl Fn(&Flow) -> i32) -> bool {
        let Some(flow) = self.view(key).and_then(|v| self.lay_out(v)).map(|s| s.flow) else { return false };
        let to = to(&flow).clamp(0, flow.max_scroll());
        let Some(v) = self.views.iter_mut().find(|v| v.key == key) else { return false };
        v.scroll = to;
        if to == flow.scroll {
            return false;
        }
        self.show_members(key);
        true
    }

    /// The wheel was turned over the desktop. Returns whether a Space is there.
    pub fn turn_wheel(&mut self, delta: i32) -> bool {
        let now = cursor();
        let Some(key) = self.space_at(now).filter(|_| self.shows_items()).map(|v| v.key) else { return false };
        self.scroll_to(key, |f| f.scroll - f.notch() * delta / 120);
        if self.items.carry.is_some() {
            self.aim(now);
        } else if !self.items.is_carrying() {
            self.hover_item(self.item_at(key, now));
        }
        true
    }

    /// Scrolls a Space so that an item shows.
    fn reveal(&mut self, name: &str) {
        let Some(key) = self.space_of(name) else { return };
        let place = |a: &App| {
            let s = a.lay_out(a.view(key)?)?;
            let n = s.items.iter().position(|&i| a.items.entries[i].item.name == name)?;
            Some(s.place(n))
        };
        if let Some(place) = place(self) {
            self.scroll_to(key, |f| f.reveal(place));
        }
    }

    /// Gives every item its place, and shows it there.
    pub fn place_items(&mut self) {
        self.place_floor();
        if self.items.carry.is_some() || self.drag.is_some() {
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
        changed |= self.receive();
        changed |= self.sort_items();
        let loose: Vec<_> = (0..self.items.entries.len()).filter(|&i| self.is_loose(&self.items.entries[i].item.name)).collect();
        let mut taken: Vec<_> = self.views.iter().map(|v| v.rect).collect();
        let mut homeless = Vec::new();
        for &i in &loose {
            match self.saved_corner(&self.items.entries[i].item.name) {
                Some(at) if !self.is_covered(at) => {
                    self.items.entries[i].corner = at;
                    taken.push(Rect::new(at.0, at.1, a.spacing.0, a.spacing.1));
                }
                // It goes back when the Space that covers it is gone.
                _ => homeless.push(i),
            }
        }
        for i in homeless {
            let e = &self.items.entries[i];
            let native = (e.item.at.0 - (a.spacing.0 - a.icon) / 2, e.item.at.1 - 2);
            let want = self.saved_corner(&e.item.name).unwrap_or(native);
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
        self.load_own();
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

    /// Puts the items of sorted Spaces in order. Returns whether that changed anything.
    fn sort_items(&mut self) -> bool {
        let mut changed = false;
        for n in 0..self.layout.spaces.len() {
            let s = &self.layout.spaces[n];
            let Some(by) = s.sort else { continue };
            let mut keys: Vec<_> = s.items.iter().map(|i| (self.sort_key(i, by), i.clone())).collect();
            keys.sort_by(|a, b| sort::compare(by, &a.0, &b.0));
            let items: Vec<_> = keys.into_iter().map(|k| k.1).collect();
            changed |= items != s.items;
            self.layout.spaces[n].items = items;
        }
        changed
    }

    fn sort_key(&self, name: &str, by: Sort) -> sort::Key {
        let path = std::path::Path::new(name);
        let part = |p: Option<&std::ffi::OsStr>| p.map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        let folder = name.starts_with("::") || self.layout.source(name).is_some_and(|s| s.folder);
        let modified = || match self.items.outside.iter().find(|f| f.name == name) {
            // Its drive can be slow, so it was asked before.
            Some(f) => f.modified,
            None if self.items.is_outside(name) => 0,
            None => outside::modified(name),
        };
        sort::Key {
            label: self.items.find(name).map_or_else(|| part(path.file_stem()), |i| self.items.entries[i].item.label.clone()),
            kind: part(path.extension()),
            folder,
            modified: if by == Sort::Modified { modified() } else { 0 },
        }
    }

    /// Adds the items to a Space that it was drawn around, or that it covered before items kept it off.
    /// Returns whether it did that for any Space.
    fn gather(&mut self) -> bool {
        let Some(a) = self.items.arrangement else { return false };
        let is_new = |v: &&View| self.layout.space(&v.id).is_some_and(|s| !s.gathered);
        let new: Vec<_> = self.views.iter().filter(is_new).map(|v| (v.id.clone(), v.rect)).collect();
        for (id, rect) in &new {
            let mut inside: Vec<(i32, i32, String)> = Vec::new();
            for e in self.items.entries.iter().filter(|e| self.is_loose(&e.item.name)) {
                let native = (e.item.at.0 - (a.spacing.0 - a.icon) / 2, e.item.at.1 - 2);
                let at = self.saved_corner(&e.item.name).unwrap_or(native);
                if rect.overlap_area(&core(at, a.spacing)) > 0 {
                    inside.push((at.1, at.0, e.item.name.clone()));
                }
            }
            inside.sort();
            // Also out of Spaces that don't show.
            self.layout.take_out(|n| inside.iter().any(|i| i.2 == n));
            self.layout.loose.retain(|l| !inside.iter().any(|i| i.2 == l.name));
            if let Some(s) = self.layout.space_mut(id) {
                s.items.extend(inside.into_iter().map(|i| i.2));
                s.gathered = true;
            }
        }
        !new.is_empty()
    }

    /// Whether an item with its corner here would be under a Space.
    fn is_covered(&self, at: (i32, i32)) -> bool {
        let r = core(at, self.items.size());
        self.views.iter().any(|v| v.rect.overlap_area(&r) > 0)
    }

    /// The places on a display that Spaces keep off, because loose items are there.
    pub fn obstacles(&self, m: &Monitor) -> Vec<Area> {
        if !self.shows_items() {
            return Vec::new();
        }
        let loose = self.items.entries.iter().filter(|e| e.window.is_some() && !self.items.is_lifted(&e.item.name));
        let places = loose.map(|e| solid(e.corner, self.items.size())).filter(|r| m.rect.overlap_area(r) > 0);
        places.map(|r| m.to_local(r.area())).collect()
    }

    /// After a Space was moved or resized, loose items stay where they are on the screen. That includes
    /// one whose own place was under a Space until now.
    pub fn keep_loose(&mut self) {
        if !self.shows_items() {
            return;
        }
        let loose = self.items.entries.iter().filter(|e| e.window.is_some() && self.is_loose(&e.item.name));
        let moved = loose.filter(|e| self.saved_corner(&e.item.name).is_some_and(|at| at != e.corner && !self.is_covered(at)));
        for (name, at) in moved.map(|e| (e.item.name.clone(), e.corner)).collect::<Vec<_>>() {
            self.save_corner(&name, at);
        }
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

    /// Before Spaces go away, their items get places outside, as close as there is room.
    pub fn let_go(&mut self, ids: &[String]) {
        let Some(a) = self.items.arrangement else { return };
        let (mut places, size) = (Vec::new(), a.spacing);
        let mut taken: Vec<_> = self.views.iter().filter(|v| !ids.contains(&v.id)).map(|v| v.rect).collect();
        let loose = self.items.entries.iter().filter(|e| e.window.is_some());
        taken.extend(loose.map(|e| Rect::new(e.corner.0, e.corner.1, size.0, size.1)));
        // Not from the views, because the Spaces can be hidden.
        for s in self.layout.spaces.iter().filter(|s| ids.contains(&s.id)) {
            let Some(m) = self.monitor(&s.monitor_id) else { continue };
            let space = Rect::rounded(m.to_pixels(s.bounds.clamp(m.width(), m.height())));
            let items: Vec<_> = s.items.iter().filter(|i| self.items.find(i).is_some() && !self.items.is_outside(i)).collect();
            let flow = Flow::new((space.w, space.h), m.scale, size, false, items.len(), 0);
            for (n, name) in items.into_iter().enumerate() {
                let r = flow.rect(n);
                let at = free_spot(m.work, size, &taken, (space.x + r.x, space.y + r.y));
                taken.push(Rect::new(at.0, at.1, size.0, size.1));
                places.push((name.clone(), at));
            }
        }
        for (name, at) in places {
            self.save_corner(&name, at);
        }
    }

    /// Whether an item is on the desktop outside of Spaces.
    fn is_loose(&self, name: &str) -> bool {
        !self.items.is_outside(name) && !self.layout.spaces.iter().any(|s| s.has(name))
    }

    /// Shows an item on its own window.
    fn show_loose(&mut self, i: usize) {
        if !self.shows_items() {
            return;
        }
        let Some(d) = self.desktop else { return };
        let lit = self.lit(&self.items.entries[i].item.name);
        let has_left = self.items.left.contains(&self.items.entries[i].item.name);
        let e = &mut self.items.entries[i];
        if has_left {
            return e.window.take().into_iter().for_each(destroy);
        }
        if e.window.is_some() && e.shown == Some((e.corner, lit)) {
            return;
        }
        let Some(picture) = &e.picture else { return };
        let new = e.window.is_none();
        let make = || child(ITEM, d.item_parent(), true).inspect(|h| drops::take_files(*h)).ok();
        let Some(hwnd) = e.window.or_else(make) else { return };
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

    /// What the picture of a Space should show of its items.
    fn to_draw(&self, v: &View) -> Option<Drawn> {
        let s = self.lay_out(v).filter(|_| self.shows_items())?;
        let name = |i: usize| &self.items.entries[i].item.name;
        let items = s.items.iter().map(|&i| (name(i).clone(), self.lit(name(i)))).collect();
        Some(Drawn { flow: s.flow, gap: s.gap, items })
    }

    /// Redraws a Space after a change of its items, and lets its grip cover them.
    fn show_members(&mut self, key: isize) {
        self.cut_grip(key);
        self.redraw(key);
    }

    fn lit(&self, name: &str) -> Lit {
        let i = &self.items;
        if i.carry.as_ref().and_then(|c| c.into.as_deref()).or(i.visit.0.as_deref()) == Some(name) {
            return Lit { hot: true, selected: true };
        }
        let asked = i.asked.as_ref().is_some_and(|a| (a.pressed || a.open) && a.name == name);
        Lit { hot: asked || i.hot.as_deref() == Some(name), selected: i.selected.iter().any(|n| n == name) }
    }

    /// The parts of a Space where its items take clicks, in pixels from its corner.
    pub fn item_areas(&self, v: &View) -> Vec<Rect> {
        let Some(s) = self.lay_out(v).filter(|_| self.shows_items()) else { return Vec::new() };
        let mut out = Vec::new();
        for (n, &i) in s.items.iter().enumerate() {
            let Some(mut r) = s.flow.shown(s.place(n)) else { continue };
            let is_named = self.items.naming && self.items.named.as_ref() == Some(&self.items.entries[i].item.name);
            if is_named {
                // Leaves out the name, because the box for the new one is there.
                let (all, name) = (s.flow.rect(s.place(n)), self.name_place(Some(v)));
                if s.flow.list { r.w = name.0 } else { r.h = (all.y + name.1 - 1 - r.y).max(0) }
            } else if !s.flow.list {
                r = Rect::new(r.x + 2, r.y, r.w - 4, r.h);
            }
            out.push(r);
        }
        out
    }

    /// Where the name of an item starts, from its corner.
    fn name_place(&self, space: Option<&View>) -> (i32, i32) {
        if let Some(v) = space.filter(|v| self.is_list(v)) {
            return (pictures::row_text(self.icon_size(v), v.scale), 0);
        }
        let a = space.map_or(self.items.arrangement, |v| self.arrangement_in(v));
        let area = a.map(|a| pictures::label_area(&a)).unwrap_or_default();
        (area.x, area.y)
    }

    /// Draws the items of a Space on its glass.
    pub fn draw_items(&self, c: &mut Canvas, v: &View, light_glass: bool) {
        v.drawn.replace(self.to_draw(v));
        let Some(s) = self.lay_out(v).filter(|_| self.shows_items()) else { return };
        let (flow, scale) = (&s.flow, c.scale);
        let dip = |v: i32| v as f64 / scale;
        let color = accent(light_glass);
        let into = self.items.carry.as_ref().is_some_and(|c| c.into.is_some());
        if s.gap.is_some() && !into {
            let all = Area::new(1.0, 1.0, dip(c.w) - 2.0, dip(c.h) - 2.0);
            c.border(color, all, raster::RADIUS, 2.0, None);
        }
        // Only the rows between the header and the bottom edge, so items are cut off there.
        let (top, bottom) = (flow.area.y.min(c.h), flow.area.bottom().min(c.h));
        let (w, h) = (c.w, bottom - top);
        if h <= 0 {
            return;
        }
        let mut part = Canvas { px: &mut c.px[(top * w * 4) as usize..(bottom * w * 4) as usize], w, h, scale: c.scale };
        let lift = |r: Rect| Rect { y: r.y - top, ..r };
        for place in s.gap.into_iter().flat_map(|(at, count)| at..at + count).filter(|&p| flow.shown(p).is_some()) {
            let r = lift(flow.rect(place));
            let area = Area::new(dip(r.x) + 1.0, dip(r.y) + 1.0, dip(r.w) - 2.0, dip(r.h) - 2.0);
            part.fill_round(with_alpha(color, 0x50), area, 8.0);
            part.border(color, area, 8.0, 2.0, None);
        }
        let shape = self.shape(v);
        for (n, &i) in s.items.iter().enumerate() {
            let place = s.place(n);
            if flow.shown(place).is_none() {
                continue;
            }
            let (e, r) = (&self.items.entries[i], lift(flow.rect(place)));
            light(&mut part, r, self.lit(&e.item.name), light_glass);
            let own = shape.and(e.own.as_ref()).filter(|o| matches!(o.0, Shape::Row(..)) == flow.list).and_then(|o| o.1.as_ref());
            match own {
                Some(row) if flow.list => row.draw_faded(part.px, w, h, r.x, r.y, r.right() - 2),
                Some(picture) => picture.draw(part.px, w, h, r.x, r.y),
                None => {
                    if let Some(picture) = e.picture.as_ref().filter(|_| shape.is_none()) {
                        picture.draw(part.px, w, h, r.x, r.y);
                    }
                }
            }
        }
        if let Some(text) = self.empty_text(&v.id).filter(|_| s.items.is_empty() && s.gap.is_none()) {
            let ink = if light_glass { 0xA0181818 } else { 0xA0FFFFFF };
            paint::note(&mut part, text, Area::new(8.0, dip(h) / 2.0 - 12.0, (dip(w) - 16.0).max(1.0), 24.0), ink);
        }
        if let Some((_, thumb)) = flow.bar() {
            let r = lift(thumb);
            let ink = if light_glass { 0x80181818 } else { 0x80FFFFFF };
            part.fill_round(ink, Area::new(dip(r.x), dip(r.y), dip(r.w), dip(r.h)), dip(r.w) / 2.0);
        }
    }

    /// The item that a window shows.
    pub fn item_in(&self, hwnd: HWND) -> Option<String> {
        self.items.entries.iter().find(|e| e.window == Some(hwnd)).map(|e| e.item.name.clone())
    }

    /// The item at a point of a Space.
    pub fn item_at(&self, key: isize, (x, y): (i32, i32)) -> Option<String> {
        let v = self.view(key).filter(|_| self.shows_items())?;
        let i = self.lay_out(v)?.at(x - v.rect.x, y - v.rect.y)?;
        Some(self.items.entries[i].item.name.clone())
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
                self.start_timer(TIMER_HOT, 100);
            }
            self.show_each(&old.into_iter().chain(name).collect::<Vec<_>>());
        }
    }

    /// The items on the screen. Also those that are scrolled away in their Space.
    fn on_screen(&self) -> Vec<Seen> {
        let size = self.items.size();
        let mut out = Vec::new();
        for (item, e) in self.items.entries.iter().enumerate().filter(|(_, e)| e.window.is_some()) {
            let rect = Rect::new(e.corner.0, e.corner.1, size.0, size.1);
            out.push(Seen { item, space: None, rect, shown: Some(rect), in_list: false });
        }
        for v in &self.views {
            let Some(s) = self.lay_out(v) else { continue };
            let on_screen = |r: Rect| Rect { x: v.rect.x + r.x, y: v.rect.y + r.y, ..r };
            for (n, &item) in s.items.iter().enumerate() {
                let (rect, shown) = (on_screen(s.flow.rect(s.place(n))), s.flow.shown(s.place(n)).map(on_screen));
                out.push(Seen { item, space: Some(v.key), rect, shown, in_list: s.flow.list });
            }
        }
        out
    }

    fn name_of(&self, s: &Seen) -> &String {
        &self.items.entries[s.item].item.name
    }

    /// Selects these items instead of the ones before.
    fn select(&mut self, names: Vec<String>) {
        let old = std::mem::replace(&mut self.items.selected, names);
        let new = &self.items.selected;
        let changed = old.iter().filter(|n| !new.contains(n)).chain(new.iter().filter(|n| !old.contains(n)));
        let changed: Vec<_> = changed.cloned().collect();
        self.show_each(&changed);
    }

    /// Makes a new Space of the selected items, as close to them as there is room.
    pub fn collect(&mut self) {
        let mut chosen = self.on_screen();
        chosen.retain(|s| self.items.selected.contains(self.name_of(s)));
        chosen.sort_by_key(|s| (s.space, s.rect.y, s.rect.x));
        let Some(cell) = self.items.arrangement.map(|a| a.spacing).filter(|_| !chosen.is_empty()) else { return };
        chosen.retain(|s| !origin::is_recycled(self.name_of(s)));
        if chosen.is_empty() {
            return;
        }
        let names = self.real_names(&chosen.iter().map(|s| self.name_of(s).clone()).collect::<Vec<_>>());
        let want = chosen.iter().map(|s| (s.rect.x, s.rect.y)).reduce(|a, b| (a.0.min(b.0), a.1.min(b.1))).unwrap_or_default();
        let near = (chosen[0].rect.x + cell.0 / 2, chosen[0].rect.y + cell.1 / 2);
        let Some(m) = self.monitor_at(near).or(self.monitors.first()).cloned() else { return };
        let (w, h) = Flow::size_for(names.len(), m.scale, cell);
        // Many of them can be scrolled.
        let size = (w.min(m.work.w), h.min(m.work.h * 2 / 3));
        let others = self.items.entries.iter().filter(|e| e.window.is_some() && !names.contains(&e.item.name));
        let taken = others.map(|e| Rect::new(e.corner.0, e.corner.1, cell.0, cell.1));
        let taken: Vec<_> = taken.chain(self.views.iter().map(|v| v.rect)).collect();
        let Some(at) = loose::free_place(m.work, size, &taken, want) else {
            return self.tell("There is no free place that is large enough for a new Space. Make room first.");
        };
        let bounds = m.to_local(Rect::new(at.0, at.1, size.0, size.1).area());
        self.add_space(Space { monitor_id: m.id, bounds, items: names, gathered: true, ..Default::default() });
    }

    /// The name of a selected item was clicked, and no second click came.
    pub fn rename_clicked(&mut self) {
        self.stop_timer(TIMER_RENAME);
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
        let first = names.iter().position(|n| Some(n) == self.items.focus.as_ref()).unwrap_or(0);
        if names.is_empty() {
            return;
        }
        let name = names.remove(first);
        if self.items.is_outside(&name) {
            return self.rename_file(&name);
        }
        // Explorer doesn't know the others.
        names.retain(|n| !self.items.is_outside(n));
        self.reveal(&name);
        if self.ask_for(name, names, false) {
            self.icons(|i, _| i.rename());
            // Takes the selection in Explorer back if no box opens, such as for the Recycle Bin.
            self.start_timer(TIMER_MENU, 50);
        }
    }

    /// Opens a box for a new name on a file that isn't on the desktop.
    pub fn rename_file(&mut self, name: &str) {
        let Some(found) = self.file(name).filter(|f| !f.missing && origin::is_file(name) && !origin::is_recycled(name)).cloned() else { return };
        let (Some(text), Some(_)) = (outside::editable(&found.pidl), origin::folder(name)) else { return };
        self.reveal(name);
        let Some((v, corner)) = self.space_of(name).and_then(|key| self.view(key)).zip(self.corner_of(name)) else { return };
        let Some(a) = self.arrangement_in(v) else { return };
        let (scale, h) = (v.scale, (20.0 * v.scale).round() as i32);
        let list = self.is_list(v);
        let r = if list {
            let x = pictures::row_text(self.icon_size(v), scale) - 4;
            Rect::new(corner.0 + x, corner.1 + (flow::list_row(self.icon_size(v), scale) - h) / 2, (v.rect.right() - corner.0 - x - 6).max(h * 5), h)
        } else {
            let (area, w) = (pictures::label_area(&a), a.spacing.0.max(h * 7));
            Rect::new(corner.0 + (a.spacing.0 - w) / 2, corner.1 + area.y - 2, w, h)
        };
        self.open_file_box(found, &text, r, scale, !list);
    }

    fn selected_on_screen(&self) -> Vec<String> {
        // Not those in Spaces that are hidden.
        let all = self.on_screen();
        all.iter().map(|s| self.name_of(s)).filter(|n| self.items.selected.contains(n)).cloned().collect()
    }

    /// Selects all items from the last one that was clicked to this one.
    fn select_up_to(&mut self, name: &str, add: bool) {
        let all = self.on_screen();
        let place = |n: &str| all.iter().position(|s| self.name_of(s) == n);
        let Some(to) = place(name) else { return };
        let from = self.items.anchor.as_deref().and_then(place);
        if from.is_none() {
            self.items.anchor = Some(name.to_string());
        }
        let places: Vec<_> = all.iter().map(|s| (s.space, s.rect)).collect();
        let range = loose::between(&places, from.unwrap_or(to), to);
        let mut names: Vec<_> = range.into_iter().map(|n| self.name_of(&all[n]).clone()).collect();
        if add {
            names.extend(self.items.selected.iter().filter(|n| !names.contains(n)).cloned().collect::<Vec<_>>());
        }
        self.select(names);
    }

    /// Lets files be dropped on Spaces while they show items.
    pub fn follow_files(&mut self) {
        let on = self.shows_items();
        for v in self.views.iter_mut().filter(|v| v.takes_files != on) {
            v.takes_files = on;
            if on { drops::take_files(v.grip) } else { drops::refuse_files(v.grip) }
        }
    }

    /// Covers the empty desktop with a window that takes the mouse there, or takes it away. Items and
    /// Spaces are in front of it.
    pub fn place_floor(&mut self) {
        self.follow_files();
        let Some(d) = self.desktop.filter(|_| self.shows_items()) else { return self.drop_floor() };
        let all = self.monitors.iter().map(|m| m.rect).reduce(|a, b| {
            let (x, y) = (a.x.min(b.x), a.y.min(b.y));
            Rect::new(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)
        });
        let Some(all) = all.filter(|r| self.items.floor.is_none_or(|f| f.1 != *r)) else { return };
        let new = || child(FLOOR, d.item_parent(), false).inspect(|h| drops::take_files(*h)).ok();
        let Some(hwnd) = self.items.floor.map(|f| f.0).or_else(new) else { return };
        let (x, y) = Desktop::to_child(d.item_parent(), all.x, all.y);
        unsafe { _ = SetWindowPos(hwnd, Some(HWND_BOTTOM), x, y, all.w, all.h, SWP_NOACTIVATE | SWP_NOREDRAW | SWP_SHOWWINDOW) };
        self.items.floor = Some((hwnd, all));
        self.take_keys();
    }

    fn drop_floor(&mut self) {
        self.items.floor.take().into_iter().for_each(|f| destroy(f.0));
    }

    /// The mouse was pressed somewhere on the desktop.
    pub fn come_to_front(&mut self) {
        self.items.clicked = None;
        self.end_rename(true);
        self.close_customize();
        if let Some(d) = self.desktop {
            d.activate();
        }
        // Explorer's box for a new name saves it when the keyboard goes elsewhere.
        if let Some((floor, _)) = self.items.floor {
            unsafe { _ = SetFocus(Some(floor)) };
        }
    }

    /// Takes the keyboard from Explorer's hidden icons, whenever the desktop comes to the front.
    fn take_keys(&self) {
        let free = !self.items.lent && self.desktop.is_some_and(|d| d.is_active()) && self.name_box().is_none();
        if let Some((floor, _)) = self.items.floor.filter(|_| free) {
            // The windows of Explorer and ours share their keyboard state, because ours are inside.
            unsafe {
                if GetFocus() != floor {
                    _ = SetFocus(Some(floor));
                }
            }
        }
    }

    /// Gives the keyboard to Explorer until it has handled a key or opened its box for a name.
    fn lend_keys(&mut self) -> Option<HWND> {
        let list = self.desktop?.icon_list()?;
        self.items.lent = true;
        unsafe {
            _ = SetFocus(Some(list));
            self.start_timer(TIMER_KEYS, 300);
        }
        Some(list)
    }

    pub fn take_keys_back(&mut self) {
        if self.items.asked.as_ref().is_some_and(|a| a.pressed || a.open) {
            return;
        }
        self.stop_timer(TIMER_KEYS);
        self.items.lent = false;
        self.take_keys();
    }

    /// A key was pressed while the desktop is in front. Returns whether it was handled.
    pub fn press_key(&mut self, msg: u32, wp: WPARAM, lp: LPARAM) -> bool {
        let [ctrl, shift, alt] = waiting::held();
        let key = VIRTUAL_KEY(wp.0 as u16);
        if self.items.is_carrying() {
            return true;
        }
        self.items.clicked = None;
        if self.layout.shortcuts.get(Action::Group) == Some(Shortcut { ctrl, alt, shift, key: key.0 }) {
            self.collect();
            return true;
        }
        match key {
            VK_LEFT if !alt => self.move_focus(-1, 0, shift),
            VK_RIGHT if !alt => self.move_focus(1, 0, shift),
            VK_UP if !alt => self.move_focus(0, -1, shift),
            VK_DOWN if !alt => self.move_focus(0, 1, shift),
            VK_F2 => self.rename_selected(),
            VK_HOME if !ctrl && !alt => self.go_to_end(false, shift),
            VK_END if !ctrl && !alt => self.go_to_end(true, shift),
            VK_ESCAPE if !self.items.selected.is_empty() => {
                self.items.anchor = None;
                self.select(Vec::new());
            }
            VK_A if ctrl && !alt => {
                let all = self.on_screen().iter().map(|s| self.name_of(s).clone()).collect();
                self.select(all);
            }
            VK_DELETE | VK_RETURN if self.items.selected.is_empty() => {}
            // Explorer does the rest, such as copying, pasting and undoing. Not keys that would move
            // around among its hidden icons.
            VK_DELETE | VK_RETURN | VK_F5 | VK_INSERT => return self.pass_key(msg, wp, lp),
            // Files are up to Explorer, which keeps its own list.
            VK_Z | VK_Y if ctrl && !alt && !shift => {
                if !self.turn_back(key == VK_Z) {
                    self.files_turned = Some(Instant::now());
                    return self.pass_key(msg, wp, lp);
                }
            }
            _ if ctrl && !alt && (VK_A.0..=VK_Z.0).contains(&key.0) => return self.pass_key(msg, wp, lp),
            _ => return false,
        }
        true
    }

    /// Selects the next item in a direction.
    fn move_focus(&mut self, x: i32, y: i32, extend: bool) {
        let mut all = self.on_screen();
        // Items that are scrolled away only count for those in the same Space.
        let here = self.items.focus.as_ref().and_then(|f| self.space_of(f));
        all.retain(|s| s.shown.is_some() || s.space == here);
        let name = |i: usize| self.name_of(&all[i]).clone();
        let from = self.items.focus.as_ref().and_then(|f| (0..all.len()).find(|&i| name(i) == *f));
        let places: Vec<_> = all.iter().map(|s| s.rect).collect();
        let to = match from {
            Some(from) => loose::beside(&places, from, x, y).unwrap_or(from),
            None => match (0..all.len()).min_by_key(|&i| (places[i].x, places[i].y)) {
                Some(first) => first,
                None => return,
            },
        };
        let name = name(to);
        self.go_to(name, extend);
    }

    /// Selects an item with the keyboard, or all up to it.
    fn go_to(&mut self, name: String, extend: bool) {
        self.items.focus = Some(name.clone());
        self.reveal(&name);
        if extend {
            return self.select_up_to(&name, false);
        }
        self.items.anchor = Some(name.clone());
        self.select(vec![name]);
    }

    /// The items that the keyboard is among, in reading order: those of a Space, or the loose ones.
    fn around_focus(&self) -> Vec<String> {
        let here = self.items.focus.as_ref().and_then(|f| self.space_of(f));
        let mut all = self.on_screen();
        all.retain(|s| s.space == here);
        if here.is_none() {
            all.sort_by_key(|s| (s.rect.x, s.rect.y));
        }
        all.iter().map(|s| self.name_of(s).clone()).collect()
    }

    /// Goes to the first or last item.
    fn go_to_end(&mut self, last: bool, extend: bool) {
        let all = self.around_focus();
        if let Some(name) = if last { all.last() } else { all.first() } {
            self.go_to(name.clone(), extend);
        }
    }

    /// Goes to the first item of a Space.
    pub fn enter_space(&mut self, key: isize) {
        let first = self.on_screen().into_iter().find(|s| s.space == Some(key)).map(|s| self.name_of(&s).clone());
        if let Some(name) = first {
            self.go_to(name, false);
        }
    }

    /// A letter was typed on the desktop. Goes to the next item with this name, as in Explorer: near the
    /// others first, then anywhere.
    pub fn type_name(&mut self, c: u32) {
        let Some(c) = char::from_u32(c).filter(|c| !c.is_control() && !self.items.is_carrying()) else { return };
        let now = Instant::now();
        let (old, at) = self.items.typed.take().unwrap_or_else(|| (String::new(), now));
        let mut typed = if at.elapsed().as_millis() < 1000 { old } else { String::new() };
        if typed.is_empty() && c == ' ' {
            return;
        }
        typed.extend(c.to_lowercase());
        // The same letter again goes on to the next one.
        let first = typed.chars().next();
        let (start, next) = if typed.chars().all(|c| Some(c) == first) { (first.into_iter().collect(), true) } else { (typed.clone(), false) };
        self.items.typed = Some((typed, now));
        let near = self.around_focus();
        let rest = self.on_screen().iter().map(|s| self.name_of(s).clone()).filter(|n| !near.contains(n)).collect::<Vec<_>>();
        let from = self.items.focus.as_ref().and_then(|f| near.iter().position(|n| n == f)).map_or(0, |i| i + next as usize);
        let order = near[from..].iter().chain(&near[..from]).chain(&rest);
        let fits = |n: &&String| self.items.find(n).is_some_and(|i| self.items.entries[i].item.label.to_lowercase().starts_with(&start));
        if let Some(name) = order.into_iter().find(fits).cloned() {
            self.go_to(name, false);
        }
    }

    /// Opens the menu of the selected items at the last one, or that of the desktop.
    pub fn open_menu_by_key(&mut self) {
        let name = self.items.focus.clone().filter(|f| self.items.selected.contains(f)).or(self.items.selected.first().cloned());
        let at = name.as_ref().and_then(|name| {
            self.reveal(name);
            let r = self.on_screen().iter().find(|s| self.name_of(s) == name)?.shown?;
            Some((r.x + r.w / 2, r.y + r.h / 2))
        });
        match name.filter(|_| at.is_some()) {
            Some(name) => {
                self.press_for_menu(name.clone());
                self.release_for_menu(Some(name), at);
            }
            None => {
                self.press_floor_for_menu();
                self.open_floor_menu();
            }
        }
    }

    /// What a screen reader learns about the desktop: the Spaces with their items, then the loose items.
    pub fn desktop_nodes(&self) -> Vec<Node> {
        let area = |r: Rect| Area::new(r.x as f64, r.y as f64, r.w as f64, r.h as f64);
        let mut out = Vec::new();
        let node = |id: String, parent: i32, kind: Kind, name: String, area: Area| {
            Node { id: access::id(&id), parent, kind, name, note: String::new(), value: None, on: false, focused: false, area }
        };
        let seen = self.on_screen();
        for v in self.views.iter().filter(|_| self.spaces_shown) {
            let label = |id: &str| self.layout.space(id).map(|s| s.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| "Space without a name".into());
            let mut space = node(format!("space {}", v.id), 0, Kind::Group, label(&v.id), area(v.rect));
            space.note = match seen.iter().filter(|s| s.space == Some(v.key)).count() {
                1 => "Space with 1 item".into(),
                n => format!("Space with {n} items"),
            };
            let parent = space.id;
            out.push(space);
            let (header, w, h) = (self.header(v), v.rect.w as f64 / v.scale, v.rect.h as f64 / v.scale);
            let place = |a: Area| Area::new(v.rect.x as f64 + a.x * v.scale, v.rect.y as f64 + a.y * v.scale, a.w * v.scale, a.h * v.scale);
            if let Some(a) = geometry::menu_area(&header, w, h) {
                out.push(node(format!("menu {}", v.id), parent, Kind::Button, format!("Menu of {}", label(&v.id)), place(a)));
            }
            out.extend(self.item_nodes(&seen, Some(v.key), parent));
        }
        out.extend(self.item_nodes(&seen, None, 0));
        out
    }

    fn item_nodes(&self, seen: &[Seen], space: Option<isize>, parent: i32) -> Vec<Node> {
        let here = seen.iter().filter(|s| s.space == space);
        here.map(|s| {
            let item = &self.items.entries[s.item].item;
            let r = s.shown.unwrap_or(Rect::new(s.rect.x, s.rect.y, 0, 0));
            Node {
                id: access::id(&item.name),
                parent,
                kind: Kind::Item,
                name: item.label.clone(),
                note: if item.missing { "The file isn't there now".into() } else { String::new() },
                value: None,
                on: self.items.selected.contains(&item.name),
                focused: self.items.focus.as_ref() == Some(&item.name),
                area: Area::new(r.x as f64, r.y as f64, r.w as f64, r.h as f64),
            }
        }).collect()
    }

    /// Does what a screen reader asked for with something on the desktop.
    pub fn serve_desktop(&mut self, what: usize, id: i32) {
        let is = |name: &str| access::id(name) == id;
        if let Some(name) = self.items.entries.iter().map(|e| &e.item.name).find(|n| is(n)).cloned() {
            match what {
                super::access::OPEN => self.open_item(&name),
                super::access::ADD | super::access::REMOVE => {
                    let mut all = self.items.selected.clone();
                    all.retain(|n| *n != name);
                    if what == super::access::ADD {
                        all.push(name);
                    }
                    self.select(all);
                }
                _ => {
                    self.come_to_front();
                    self.go_to(name, false);
                }
            }
            return;
        }
        if let Some(key) = self.views.iter().find(|v| is(&format!("menu {}", v.id))).map(|v| v.key) {
            super::app::post_menu(self.controller, key, true);
        }
    }

    /// Lets Explorer handle a key, for the items that are selected here.
    fn pass_key(&mut self, msg: u32, wp: WPARAM, lp: LPARAM) -> bool {
        let mut names = self.selected_on_screen();
        if names.iter().any(|n| self.items.is_outside(n)) {
            if self.use_key(VIRTUAL_KEY(wp.0 as u16), &names) {
                return true;
            }
            // Pasting and undoing are not about the items that are selected.
            names.clear();
        }
        if waiting::is_outdated() {
            return true;
        }
        let done = if names.is_empty() {
            self.items.asked = None;
            self.icons(|i, _| i.select_none()).is_some()
        } else {
            let first = names.iter().position(|n| Some(n) == self.items.focus.as_ref()).unwrap_or(0);
            let name = names.remove(first);
            // Takes the selection in Explorer back after a while.
            let done = self.ask_for(name, names, false);
            self.start_timer(TIMER_MENU, 50);
            done
        };
        // Never with another selection than the one that shows.
        if let Some(list) = done.then(|| self.lend_keys()).flatten() {
            unsafe { _ = PostMessageW(Some(list), msg, wp, lp) };
        }
        true
    }

    /// The button went down on the empty desktop.
    pub fn press_floor(&mut self, ctrl: bool, shift: bool) {
        self.come_to_front();
        if self.press_bar() {
            return self.watch_mouse();
        }
        if !ctrl && !shift {
            self.items.anchor = None;
            self.select(Vec::new());
        }
        self.items.band = Some(Band { from: cursor(), window: None, before: self.items.selected.clone(), toggle: ctrl });
        self.watch_mouse();
    }

    /// Starts to drag a scrollbar if the pointer is on one. Beside its thumb, the thumb comes to the pointer.
    fn press_bar(&mut self) -> bool {
        let (x, y) = cursor();
        let Some(v) = self.space_at((x, y)) else { return false };
        let (key, x, y) = (v.key, x - v.rect.x, y - v.rect.y);
        let Some((flow, all, thumb)) = self.lay_out(v).and_then(|s| s.flow.bar().map(|b| (s.flow, b.0, b.1))) else { return false };
        if !all.contains(x, y) {
            return false;
        }
        if !(thumb.y..thumb.bottom()).contains(&y) {
            self.scroll_to(key, |f| f.drag_bar(flow.scroll, y - thumb.y - thumb.h / 2));
        }
        let scroll = self.view(key).map_or(0, |v| v.scroll);
        self.items.sliding = Some(Sliding { key, from: cursor().1, scroll });
        true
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
        let inside = |s: &Seen| {
            let side = if s.in_list { 0 } else { side };
            s.shown.is_some_and(|t| r.overlap_area(&Rect::new(t.x + side, t.y + 2, t.w - 2 * side, t.h - 4)) > 0)
        };
        let boxed: Vec<_> = self.on_screen().iter().filter(|s| inside(s)).map(|s| self.name_of(s).clone()).collect();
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
    /// for as long as an item is lit, or a button.
    pub fn check_hover(&mut self) {
        let inside = self.check_button();
        if self.items.is_carrying() {
            return;
        }
        let now = cursor();
        let hwnd = unsafe { WindowFromPoint(windows::Win32::Foundation::POINT { x: now.0, y: now.1 }) };
        let over = self.item_in(hwnd).or_else(|| self.item_at(self.space_at(now)?.key, now));
        if over.is_none() || over != self.items.hot {
            self.hover_item(None);
            if !inside {
                self.stop_timer(TIMER_HOT);
            }
        }
    }

    /// The button went down on an item.
    pub fn press_item(&mut self, name: String, ctrl: bool, shift: bool) {
        let again = self.items.selected == [name.clone()] && !self.items.naming && self.desktop.is_some_and(|d| d.is_active());
        self.come_to_front();
        // On the picture, a click only selects.
        let on_name = self.corner_of(&name).is_some_and(|c| {
            let v = self.space_of(&name).and_then(|key| self.view(key));
            let (x, y) = self.name_place(v);
            cursor().0 >= c.0 + x && cursor().1 >= c.1 + y
        });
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
        self.items.focus = Some(name.clone());
        if !shift {
            self.items.anchor = Some(name.clone());
        }
        self.items.carry = Some(Carry { name, from: cursor(), lifted: Vec::new(), target: None, click, load: None, into: None, out: false });
        self.watch_mouse();
    }

    /// Looks for Escape and for a release that Windows doesn't tell about, for as long as a drag goes on.
    fn watch_mouse(&mut self) {
        self.items.released = false;
        _ = escape_pressed();
        self.start_timer(TIMER_CARRY, 30);
    }

    /// The corner of an item's cell on the screen.
    fn corner_of(&self, name: &str) -> Option<(i32, i32)> {
        let e = &self.items.entries[self.items.find(name)?];
        if e.window.is_some() {
            return Some(e.corner);
        }
        let v = self.view(self.space_of(name)?)?;
        let s = self.lay_out(v)?;
        let n = s.items.iter().position(|&i| self.items.entries[i].item.name == name)?;
        let r = s.flow.rect(s.place(n));
        Some((v.rect.x + r.x, v.rect.y + r.y))
    }

    /// Moves the pressed item to the pointer, with the others that are selected, and shows where they
    /// would go.
    pub fn carry_to(&mut self, now: (i32, i32)) {
        if self.items.band.is_some() {
            return self.stretch_band(now);
        }
        if let Some(Sliding { key, from, scroll }) = self.items.sliding {
            self.scroll_to(key, |f| f.drag_bar(scroll, now.1 - from));
            return;
        }
        let Some(d) = self.desktop else { return };
        let Some(c) = &self.items.carry else { return };
        if c.out {
            return;
        }
        let first = c.lifted.is_empty();
        if first {
            if !is_drag(c.from, now) {
                return;
            }
            let mut all = self.on_screen();
            all.retain(|s| self.items.selected.contains(self.name_of(s)));
            all.sort_by_key(|s| (s.rect.y, s.rect.x));
            let (from, size) = (c.from, self.items.size());
            for s in &mut all {
                if s.in_list {
                    // The icon is not as wide as the row, so its middle goes to the pointer.
                    s.rect.x = from.0 - size.0 / 2;
                } else if (s.rect.w, s.rect.h) != size {
                    // It has the size of the desktop while it is dragged.
                    s.rect.x += (s.rect.w - size.0) / 2;
                    s.rect.y += (s.rect.h - size.1) / 2;
                }
                if let Some(v) = s.space.and_then(|key| self.view(key)) {
                    // From the edge of the Space, if it is scrolled away.
                    s.rect.y = s.rect.y.clamp(v.rect.y, (v.rect.bottom() - size.1).max(v.rect.y));
                }
            }
            let lifted: Vec<_> = all.iter().map(|s| (self.name_of(s).clone(), (from.0 - s.rect.x, from.1 - s.rect.y))).collect();
            if lifted.is_empty() {
                // It was deleted meanwhile.
                self.items.carry = None;
                return;
            }
            let Some(c) = &mut self.items.carry else { return };
            c.lifted = lifted;
            self.items.hot = Some(c.name.clone());
            self.start_timer(TIMER_HOT, 100);
            for s in &all {
                self.items.entries[s.item].corner = (s.rect.x, s.rect.y);
                self.show_loose(s.item);
            }
            // After their own windows are there, so they never disappear. The grips let go of their room.
            let mut spaces: Vec<_> = all.iter().filter_map(|s| s.space).collect();
            spaces.sort();
            spaces.dedup();
            spaces.into_iter().for_each(|key| self.show_members(key));
        }
        let is_out = !d.is_exposed(now.0, now.1);
        self.items.carry.iter_mut().for_each(|c| c.out = is_out);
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
        self.aim(now);
    }

    /// Finds out where the dragged items would go, and shows it.
    fn aim(&mut self, now: (i32, i32)) {
        let Some(c) = &self.items.carry else { return };
        let (last, count, old) = (c.target, c.lifted.len(), c.into.clone());
        let takes = self.point_into(now);
        let Some(c) = &self.items.carry else { return };
        let into = c.into.clone();
        let is_bin = origin::is_recycled(&c.name);
        let target = self.space_at(now).filter(|v| {
            // A Space that stands for a folder takes them like one, or not at all.
            let own = self.layout.space(&v.id).is_some_and(|s| s.items.contains(&c.name));
            own || into.as_deref().and_then(|i| i.strip_prefix(drops::SPACE)) == Some(&v.id) || !is_bin && self.folder_of(&v.id).is_none()
        }).filter(|v| into.as_ref().is_none_or(|i| i.starts_with(drops::SPACE)) || last.is_some_and(|t| t.0 == v.key && t.1 != Target::End)).filter(|v| shows::space(&c.name) != Some(v.id.as_str())).map(|v| {
            let own = self.layout.space(&v.id).is_some_and(|s| s.items.contains(&c.name));
            // Items from elsewhere go to the end. In their own Space, they change the order.
            if !own {
                return (v.key, Target::End);
            }
            let others = self.members(v).len();
            let last = last.filter(|t| t.0 == v.key).map(|t| t.1);
            let start = last.unwrap_or(Target::At(others));
            let list = self.is_list(v);
            let cell = self.arrangement_in(v).map_or(self.items.size(), |a| a.spacing);
            let flow = Flow::below(&self.header(v), (v.rect.w, v.rect.h), v.scale, cell, list, others + count, v.scroll);
            let to = flow.reorder(now.0 - v.rect.x, now.1 - v.rect.y, count, start, |_| takes);
            (v.key, to.unwrap_or(start))
        });
        if target != last {
            if let Some(c) = &mut self.items.carry {
                c.target = target;
            }
            let mut keys: Vec<_> = last.into_iter().chain(target).map(|t| t.0).collect();
            keys.dedup();
            keys.into_iter().for_each(|k| self.redraw(k));
        }
        if old != into {
            self.show_each(&old.into_iter().chain(into).collect::<Vec<_>>());
        }
    }

    /// Looks for an item under the pointer that takes the dragged ones. In their own Space, only its
    /// middle does, because they can also go beside it. Returns whether the item there takes them.
    fn point_into(&mut self, now: (i32, i32)) -> bool {
        let (name, _) = self.under(now);
        let place = name.as_ref().and_then(|n| self.on_screen().into_iter().find(|s| self.name_of(s) == n));
        let Some(c) = &self.items.carry else { return false };
        let space = self.space_at(now).map(|v| v.key);
        let own = self.space_at(now).and_then(|v| self.layout.space(&v.id)).is_some_and(|s| s.items.contains(&c.name));
        let middle = place.is_some_and(|s| {
            let (at, size) = if s.in_list { (now.1 - s.rect.y, s.rect.h) } else { (now.0 - s.rect.x, s.rect.w) };
            !own || (size / 5..size - size / 5).contains(&at)
        });
        let Some(Carry { load, lifted, .. }) = &mut self.items.carry else { return false };
        let mut load = load.take();
        let names: Vec<_> = lifted.iter().map(|l| l.0.clone()).collect();
        if load.is_none() && name.is_some() {
            load = self.load_of(&names);
        }
        let folder = space.filter(|_| !own).and_then(|key| self.folder_space(key, &names, drops::held()).flatten());
        if load.is_none() && folder.is_some() {
            load = self.load_of(&names);
        }
        let takes = match (&name, &mut load) {
            (Some(n), Some(load)) => load.accepts(Some(n), || self.drop_target(Some(n)), drops::held(), now),
            (None, Some(load)) => {
                load.leave();
                false
            }
            _ => false,
        };
        let mut into = name.filter(|_| takes && middle);
        if let (None, Some(f), Some(load)) = (&into, folder, &mut load) {
            into = load.accepts(Some(&f), || self.drop_target(Some(&f)), drops::held(), now).then_some(f);
        }
        if let Some(c) = &mut self.items.carry {
            (c.load, c.into) = (load, into);
        }
        takes
    }

    fn files_of(&mut self, names: &[String]) -> Option<IDataObject> {
        self.icons(|i, entries| {
            let items = names.iter().filter_map(|n| entries.iter().find(|e| e.item.name == *n)).map(|e| &e.item);
            let items: Vec<_> = items.filter(|i| !i.missing).collect();
            if items.is_empty() {
                return Err(windows::Win32::Foundation::ERROR_FILE_NOT_FOUND.into());
            }
            i.data(&items)
        })
    }

    /// The item at a point that isn't dragged itself, and the Space there.
    pub fn under(&self, now: (i32, i32)) -> (Option<String>, Option<isize>) {
        let size = self.items.size();
        let Some(v) = self.space_at(now) else {
            let is_here = |e: &&Entry| e.window.is_some() && solid(e.corner, size).contains(now.0, now.1) && !self.items.is_lifted(&e.item.name);
            let exposed = self.is_desktop_at(now);
            return (self.items.entries.iter().filter(|_| exposed).find(is_here).map(|e| e.item.name.clone()), None);
        };
        (self.item_at(v.key, now), Some(v.key))
    }

    pub fn is_desktop_at(&self, at: (i32, i32)) -> bool {
        self.desktop.is_some_and(|d| d.is_exposed(at.0, at.1))
    }

    /// What an item takes files with, or the desktop itself.
    pub fn drop_target(&mut self, name: Option<&str>) -> Option<IDropTarget> {
        if let Some(id) = name.and_then(|n| n.strip_prefix(drops::SPACE)) {
            let pidl = match self.folder_of(id)? {
                Place::Folder(f) => outside::parse(&f)?,
                Place::Bin => outside::bin()?,
            };
            return outside::target(&pidl).ok();
        }
        self.icons(|i, entries| Ok(i.target(name.and_then(|n| entries.iter().find(|e| e.item.name == n)).map(|e| &e.item)))).flatten()
    }

    /// What takes files that are dropped on a Space that stands for a folder. None for another Space.
    /// Inside, None if they stay as they are.
    pub fn folder_space(&self, key: isize, names: &[String], keys: MODIFIERKEYS_FLAGS) -> Option<Option<String>> {
        let id = &self.view(key)?.id;
        let place = self.folder_of(id)?;
        let here = |n: &String| match &place {
            Place::Folder(f) => origin::folder(shows::real(n)).is_some_and(|o| o.eq_ignore_ascii_case(f)),
            Place::Bin => origin::is_recycled(n),
        };
        let copies = place != Place::Bin && keys.0 & MK_CONTROL.0 != 0;
        let stays = !names.is_empty() && names.iter().all(here) && !copies || names.iter().any(|n| shows::space(n) == Some(id));
        Some((!stays).then(|| format!("{}{id}", drops::SPACE)))
    }

    /// Files are about to be dropped. `elsewhere` if Explorer's desktop won't tell about them.
    pub fn hand_over(&mut self, elsewhere: bool) {
        self.items.handed = elsewhere;
    }

    /// Windows took files that were dropped somewhere.
    pub fn files_handled(&mut self) {
        if std::mem::take(&mut self.items.handed) {
            self.history.note_files();
            self.files_noted = Some(Instant::now());
        }
        self.dropped();
        self.check_shown(true);
    }

    fn add_work(&mut self, work: Work) {
        self.items.work.push(work);
        unsafe { _ = PostMessageW(Some(self.controller), WM_WORK, WPARAM(0), LPARAM(0)) };
    }

    pub fn next_work(&mut self) -> Option<Work> {
        (!self.items.work.is_empty()).then(|| self.items.work.remove(0))
    }

    /// Deletes files as in Explorer.
    pub fn delete_files(&mut self, names: &[String], forever: bool) {
        let files = names.iter().filter(|n| origin::is_file(n)).filter_map(|n| self.items.find(n)).map(|i| &self.items.entries[i].item);
        let files: Vec<_> = files.filter(|i| !i.missing).map(|i| (i.name.clone(), i.pidl.clone())).collect();
        if !files.is_empty() {
            self.add_work(Work::Delete(files, forever));
        }
    }

    /// Windows is done deleting. `kept` are in the Recycle Bin now.
    pub fn files_deleted(&mut self, names: &[String], kept: bool) {
        // Explorer tells about those on the desktop, which notes them.
        let here = |n: &String| !origin::is_outside(shows::real(n), &self.items.desktops);
        if kept && !names.iter().any(here) {
            self.history.note_files();
            self.files_noted = Some(Instant::now());
        }
        self.files_handed = Some(Instant::now());
        self.come_to_front();
        self.look_again(names);
        self.check_shown(true);
    }

    /// Whether a Space shows an item by itself. It is the item itself then, like in Explorer.
    pub fn is_shown(&self, name: &str) -> bool {
        shows::space(name).is_some() && self.twin(name).is_none()
    }

    /// The files that were dropped on an item.
    pub fn take_drop(&mut self) -> Option<(Load, (i32, i32))> {
        self.items.dropped.take()
    }

    /// Something took them. Explorer needs a moment to tell which ones are gone.
    pub fn dropped(&mut self) {
        self.files_handed = Some(Instant::now());
        self.start_timer(TIMER_LEFT, 1500);
    }

    /// Shows items again that are still there.
    pub fn show_left(&mut self) {
        self.stop_timer(TIMER_LEFT);
        // Moved out of their Space here, so they shouldn't come back from where they are now.
        let left = std::mem::take(&mut self.items.left);
        let gone = left.iter().filter(|n| origin::is_file(n) && !std::path::Path::new(n).exists());
        if gone.filter(|n| self.layout.forget(n)).count() > 0 {
            self.save();
        }
        self.place_items();
    }

    /// Whether the pointer left the desktop with the dragged items.
    pub fn is_out(&self) -> bool {
        self.items.carry.as_ref().is_some_and(|c| c.out)
    }

    /// Hides the dragged items, because Windows shows a picture of them now.
    pub fn start_out(&mut self) -> Option<(IDataObject, DROPEFFECT)> {
        let c = self.items.carry.as_mut().filter(|c| c.out)?;
        if let Some(l) = &mut c.load {
            l.leave();
        }
        let names: Vec<_> = c.lifted.iter().map(|l| l.0.clone()).collect();
        let Some(data) = self.files_of(&names) else {
            self.items.carry.iter_mut().for_each(|c| c.out = false);
            self.end_carry(false);
            return None;
        };
        self.show_lifted(false);
        Some((data, self.effects(&names)))
    }

    fn show_lifted(&self, show: bool) {
        for e in self.items.entries.iter().filter(|e| self.items.is_lifted(&e.item.name)) {
            e.window.into_iter().for_each(|h| unsafe { _ = ShowWindow(h, if show { SW_SHOWNA } else { SW_HIDE }) });
        }
    }

    /// The pointer came back with the items, or they were dropped elsewhere.
    pub fn end_out(&mut self, back: bool, moved: bool) {
        let Some(c) = &mut self.items.carry else { return };
        c.out = false;
        if back {
            self.carry_to(cursor());
            return self.show_lifted(true);
        }
        let names: Vec<_> = c.lifted.iter().map(|l| l.0.clone()).collect();
        for e in self.items.entries.iter_mut().filter(|e| names.contains(&e.item.name)) {
            e.window.take().into_iter().for_each(destroy);
        }
        if moved {
            self.items.left = names;
            self.dropped();
        }
        self.end_carry(false);
    }

    /// Shows where files from another window would go.
    pub fn show_visit(&mut self, item: Option<String>, space: Option<(isize, usize)>) {
        let old = std::mem::replace(&mut self.items.visit, (item.clone(), space));
        if old.1 != space {
            old.1.into_iter().chain(space).for_each(|s| self.redraw(s.0));
        }
        if old.0 != item {
            self.show_each(&old.0.into_iter().chain(item).collect::<Vec<_>>());
        }
    }

    fn known(&self, path: &str) -> Option<String> {
        self.items.entries.iter().filter(|e| !e.item.outside).map(|e| &e.item.name).find(|n| n.eq_ignore_ascii_case(path)).cloned()
    }

    /// Whether all of these files are on the desktop.
    pub fn has_items(&self, paths: &[String]) -> bool {
        paths.iter().all(|p| self.known(p).is_some())
    }

    /// Moves items here that were dragged from another window that shows the desktop.
    pub fn put_known(&mut self, paths: &[String], at: (i32, i32)) {
        self.step(|a| a.put_known_at(paths, at));
    }

    fn put_known_at(&mut self, paths: &[String], at: (i32, i32)) {
        let names: Vec<_> = paths.iter().filter_map(|p| self.known(p)).collect();
        match self.space_at(at).map(|v| v.key) {
            Some(key) => self.put_in_space(&names, key, Target::End),
            None => names.iter().for_each(|n| self.put_near(n, at)),
        }
        self.place_items();
        self.save();
    }

    /// Gives an item outside of Spaces the free place that is closest to a point.
    fn put_near(&mut self, name: &str, at: (i32, i32)) {
        let (Some(a), Some(work)) = (self.items.arrangement, self.work_at(at)) else { return };
        let (w, h) = a.spacing;
        let others = self.layout.loose.iter().filter(|l| l.name != name && self.items.find(&l.name).is_some());
        let taken = others.filter_map(|l| self.saved_corner(&l.name)).map(|c| Rect::new(c.0, c.1, w, h));
        let taken: Vec<_> = taken.chain(self.views.iter().map(|v| v.rect)).collect();
        let corner = (at.0 - w / 2, at.1 - a.icon / 2);
        let corner = if a.snap { loose::snap(work, (w, h), corner) } else { corner };
        let to = free_spot(work, (w, h), &taken, corner);
        self.layout.leave(|i| i == name);
        self.save_corner(name, to);
    }

    /// Files were dropped here, and go where that was once they are on the desktop.
    pub fn expect(&mut self, paths: &[String], at: (i32, i32)) {
        self.files_handed = Some(Instant::now());
        let stem = |p: &String| std::path::Path::new(p).file_stem().map(|s| s.to_string_lossy().to_lowercase());
        let space = self.space_at(at).map(|v| v.id.clone());
        let names: Vec<_> = paths.iter().filter_map(stem).collect();
        // Copying many can take a while.
        let until = Instant::now() + Duration::from_secs(if names.is_empty() { 5 } else { 60 });
        self.items.expected = Some(Expected { names, space, at, until });
    }

    /// Puts new items where they were dropped. Returns whether there were any.
    fn receive(&mut self) -> bool {
        let Some(x) = self.items.expected.take().filter(|x| x.until > Instant::now()) else { return false };
        let is_expected = |name: &str| {
            let file = name.rsplit('\\').next().unwrap_or(name).to_lowercase();
            x.names.is_empty() || x.names.iter().any(|n| file.starts_with(n))
        };
        let names = self.items.entries.iter().map(|e| &e.item.name);
        let new: Vec<_> = names.filter(|n| self.is_loose(n) && !self.layout.loose.iter().any(|l| l.name == **n) && is_expected(n)).cloned().collect();
        let key = x.space.as_ref().and_then(|id| self.views.iter().find(|v| v.id == *id)).map(|v| v.key);
        match key {
            Some(key) if !new.is_empty() => self.put_in_space(&new, key, Target::End),
            Some(_) => {}
            None => new.iter().for_each(|n| self.put_near(n, x.at)),
        }
        self.items.expected = Some(x);
        !new.is_empty()
    }

    /// Scrolls the Space under dragged items while the pointer is close to its top or bottom.
    fn scroll_along(&mut self) {
        let now = cursor();
        let Some((key, Target::At(_))) = self.items.carry.as_ref().and_then(|c| c.target) else { return };
        let Some(v) = self.view(key) else { return };
        let Some(flow) = self.lay_out(v).map(|s| s.flow) else { return };
        let (y, near) = (now.1 - v.rect.y, (24.0 * v.scale) as i32);
        let step = (10.0 * v.scale) as i32;
        let by = if y < flow.area.y + near { -step } else if y > flow.area.bottom() - near { step } else { return };
        if self.scroll_to(key, |f| f.scroll + by) {
            self.aim(now);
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
        if self.is_out() {
            return;
        }
        let up = !mouse_is_down();
        // Looks twice, because the message for the release can still be on its way.
        let lost = std::mem::replace(&mut self.items.released, up) && up || !self.items.is_carrying();
        if lost || escape_pressed() {
            self.end_carry(false);
            self.stop_timer(TIMER_CARRY);
        } else {
            self.scroll_along();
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
        if self.items.sliding.take().is_some() {
            return;
        }
        if self.is_out() {
            return;
        }
        let now = cursor();
        let Some(mut c) = self.items.carry.take() else { return };
        if c.lifted.is_empty() {
            match c.click {
                Click::SelectOnly if keep => self.select(vec![c.name]),
                Click::Deselect if keep => {
                    let rest = self.items.selected.iter().filter(|n| **n != c.name).cloned().collect();
                    self.select(rest);
                }
                Click::Rename if keep => {
                    self.items.clicked = Some(c.name);
                    self.start_timer(TIMER_RENAME, unsafe { GetDoubleClickTime() } + 50);
                }
                _ => {}
            }
            return;
        }
        if let Some(mut load) = c.load.take() {
            // Ctrl or Shift can have changed since the last move.
            let keys = drops::held() | MK_LBUTTON;
            if keep && c.into.as_ref().is_some_and(|n| load.accepts(Some(n), || None, keys, now)) {
                // Explorer tells about those that come from the desktop, or go to it.
                let here = |n: &String| !origin::is_outside(shows::real(n), &self.items.desktops);
                let into = c.into.as_deref().unwrap_or_default();
                let keeps = into.starts_with(drops::SPACE) || !origin::is_file(into) || std::path::Path::new(shows::real(into)).is_dir();
                self.items.handed = keeps && !c.lifted.iter().any(|l| here(&l.0));
                if load.effect() == DROPEFFECT_MOVE {
                    self.items.left = c.lifted.iter().map(|l| l.0.clone()).collect();
                }
                self.items.dropped = Some((load, now));
                unsafe { _ = PostMessageW(Some(self.controller), WM_DROP, WPARAM(0), LPARAM(0)) };
                return self.place_items();
            }
            load.leave();
        }
        let (before, spaces) = (State::of(&self.layout), self.layout.spaces.clone());
        let mut added = None;
        let outside = self.space_at(now).is_none() && self.desktop.is_some_and(|d| d.is_exposed(now.0, now.1));
        match c.target.filter(|_| keep) {
            Some((key, target)) => {
                let names: Vec<_> = c.lifted.into_iter().map(|l| l.0).collect();
                let id = self.view(key).map(|v| v.id.clone()).unwrap_or_default();
                let own = self.layout.space(&id).is_some_and(|s| s.items.contains(&c.name));
                if !own && self.folder_of(&id).is_some() {
                    // It didn't take them.
                    return self.place_items();
                }
                if target == Target::End && drops::held().0 & MK_CONTROL.0 != 0 {
                    self.show_also(&names, &id);
                } else {
                    self.put_in_space(&names, key, target);
                }
                if names.iter().any(|n| shows::space(n).is_some()) {
                    // The items themselves can be new here.
                    self.read_soon();
                }
                added = names.into_iter().next();
            }
            // On the desktop. A Space that doesn't take them, or another app, sends them back.
            None if keep && outside => {
                let (mut strays, own): (Vec<_>, Vec<_>) = std::mem::take(&mut c.lifted).into_iter().partition(|l| self.items.is_outside(&l.0));
                // One that a Space shows by itself can be on the desktop as well.
                let keys = MODIFIERKEYS_FLAGS(drops::held().0 & (MK_CONTROL.0 | MK_SHIFT.0));
                let there = |n: &str| shows::space(n).filter(|_| keys.0 & MK_CONTROL.0 == 0 || self.twin(n).is_some()).and_then(|_| self.known(shows::real(n)));
                let known: Vec<_> = strays.iter().filter_map(|l| there(&l.0)).collect();
                strays.retain(|l| there(&l.0).is_none());
                known.iter().for_each(|n| self.put_near(n, now));
                c.lifted = own;
                self.put_on_desktop(&c, now);
                if !strays.is_empty() {
                    // They go back to their Space until it is clear what to do with them.
                    self.items.strays = Some((strays.into_iter().map(|l| l.0).collect(), now, keys));
                    unsafe { _ = PostMessageW(Some(self.controller), WM_STRAY, WPARAM(0), LPARAM(0)) };
                }
            }
            None => {}
        }
        self.place_items();
        if let Some(name) = added {
            self.reveal(&name);
        }
        self.layout.by_hand(&spaces);
        self.history.note(before, &self.layout);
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
            // Those around it can end up beside the display.
            let here = if name == c.name { Some(work) } else { self.monitor_at((at.0 + w / 2, at.1 + h / 2)).map(|m| m.work) };
            let lost = here.is_none();
            let work = here.unwrap_or(work);
            let to = if a.snap {
                free_spot(work, (w, h), &taken, loose::snap(work, (w, h), at))
            } else if lost || self.is_covered(at) {
                free_spot(work, (w, h), &taken, at)
            } else {
                at
            };
            taken.push(Rect::new(to.0, to.1, w, h));
            self.layout.leave(|i| i == name);
            self.save_corner(&name, to);
        }
    }

    /// The Space where an item only shows too, and the item itself.
    pub fn twin(&self, name: &str) -> Option<(String, String)> {
        let s = self.layout.space(shows::space(name)?)?;
        s.also.iter().find(|i| *i == shows::real(name)).map(|i| (s.id.clone(), i.clone()))
    }

    /// Notes how to show the items that are in more than one Space.
    fn find_twins(&mut self, all: &[Item]) {
        let each = self.layout.spaces.iter().flat_map(|s| s.also.iter().map(|n| (s.id.as_str(), n)));
        let twin = |(id, name): (&str, &String)| {
            let i = all.iter().find(|i| i.name == *name)?;
            Some(Found { name: shows::name_in(id, name), pidl: i.pidl.clone(), label: i.label.clone(), missing: i.missing, known: !i.missing, modified: 0 })
        };
        self.items.twins = each.filter_map(twin).collect();
    }

    /// Shows items in one more Space, after its own.
    fn show_also(&mut self, names: &[String], id: &str) {
        for name in self.real_names(names) {
            self.layout.show_also(id, &name);
        }
        if let Some(v) = self.views.iter_mut().find(|v| v.id == id) {
            v.scroll = i32::MAX;
        }
        self.read_soon();
    }

    fn put_in_space(&mut self, names: &[String], key: isize, target: Target) {
        // Those that only show in a Space too go from there, not from the Space that has them.
        let twins: Vec<_> = names.iter().filter_map(|n| self.twin(n)).collect();
        let Some(id) = self.view(key).map(|v| v.id.clone()) else { return };
        for (from, name) in twins.iter().filter(|t| t.0 != id) {
            if let Some(s) = self.layout.space_mut(from) {
                s.also.retain(|i| i != name);
            }
            self.layout.show_also(&id, name);
        }
        let Some(v) = self.view(key) else { return };
        // Those that it shows by itself stay as they are.
        let is_twin = |n: &String| twins.iter().any(|t| shows::name_in(&t.0, &t.1) == *n);
        let names: Vec<_> = names.iter().filter(|n| shows::space(n) != Some(v.id.as_str()) && !is_twin(n)).cloned().collect();
        let names = &self.real_names(&names);
        // They are not lifted anymore, but they don't count as the others.
        let others: Vec<_> = self.members(v).into_iter().map(|i| &self.items.entries[i].item.name).filter(|n| !names.contains(n)).collect();
        let next = others.get(target.before(others.len())).map(|n| n.to_string());
        let id = v.id.clone();
        let before = self.layout.space(&id).map(|s| s.items.clone());
        self.layout.take_out(|i| names.iter().any(|n| n == i));
        self.layout.loose.retain(|l| !names.contains(&l.name));
        if let Some(s) = self.layout.space_mut(&id) {
            let at = next.and_then(|n| s.items.iter().position(|i| *i == n)).unwrap_or(s.items.len());
            s.items.splice(at..at, names.iter().cloned());
            // A sorted Space that is put in another order by hand keeps that.
            if target != Target::End && before.is_some_and(|b| b != s.items) {
                s.sort = None;
            }
        }
        if target == Target::End {
            if let Some(v) = self.views.iter_mut().find(|v| v.key == key) {
                v.scroll = i32::MAX;
            }
        }
    }

    pub fn open_item(&mut self, name: &str) {
        (self.items.carry, self.items.clicked) = (None, None);
        if let Some(i) = self.items.find(name) {
            if origin::is_recycled(name) {
                // Windows only shows what is known about it.
                return self.add_work(Work::Open(self.items.entries[i].item.pidl.clone()));
            }
            launch(self.items.entries[i].item.pidl.clone());
            if self.items.entries[i].item.outside {
                // Shows it if it is gone.
                self.look_again(&[name.to_string()]);
            }
        }
    }

    /// The files elsewhere that Spaces refer to, as far as they were looked up. Looks for the others.
    fn referred(&mut self) -> Vec<Item> {
        let i = &self.items;
        let names = self.layout.spaces.iter().flat_map(|s| &s.items).filter(|n| origin::is_outside(n, &i.desktops));
        let (known, new): (Vec<_>, Vec<_>) = names.cloned().partition(|n| i.outside.iter().any(|f| f.name == *n));
        self.items.outside.retain(|f| known.contains(&f.name));
        self.look_for(new);
        let item = |f: &Found| Item { pidl: f.pidl.clone(), name: f.name.clone(), label: f.label.clone(), outside: true, missing: f.missing, at: (0, 0) };
        self.items.outside.iter().map(item).collect()
    }

    fn look_for(&mut self, names: Vec<String>) {
        self.ask_about(names, false);
    }

    fn ask_about(&mut self, mut names: Vec<String>, brief: bool) {
        let used: HashSet<_> = self.layout.members().collect();
        names.retain(|n| used.contains(n) && !self.items.looking.contains(n));
        if names.is_empty() {
            return;
        }
        self.items.looking.extend(names.iter().cloned());
        let ask = |name: String| {
            let id = self.layout.source(&name).map(|s| s.id.clone()).unwrap_or_default();
            Ask { brief: brief || !origin::is_outside(&name, &self.items.desktops), id, name }
        };
        outside::find(self.controller, names.into_iter().map(ask).collect());
    }

    /// Notes how to recognize the desktop items in Spaces, and looks for those that got another name while
    /// the app didn't run.
    fn recognize(&mut self) {
        let i = &self.items;
        let new = |n: &&String| origin::is_file(n) && !i.checked.contains(*n) && !origin::is_outside(n, &i.desktops);
        let names: Vec<_> = self.layout.members().filter(new).cloned().collect();
        self.items.checked.extend(names.iter().cloned());
        self.look_for(names);
    }

    /// Has Windows tell about changes to the files elsewhere.
    fn listen_near(&mut self) {
        let files: Vec<_> = self.items.outside.iter().filter(|f| !outside::is_remote(&f.name)).collect();
        let mut names: Vec<_> = files.iter().map(|f| f.name.clone()).collect();
        names.sort();
        if names == self.items.near.names {
            return;
        }
        let ids = if files.is_empty() { Vec::new() } else { listen_near(self.controller, &files) };
        NEAR.replace(names.clone());
        // The former one ends only now, so nothing is missed in between.
        self.items.near = Near { ids, names };
    }

    /// Takes over what was looked up.
    pub fn found(&mut self, answers: Vec<Answer>) {
        let (mut changed, mut noted, mut look) = (false, false, Vec::new());
        for a in answers {
            if a.brief || a.found.is_some() {
                self.items.looking.retain(|n| *n != a.name);
            }
            if !self.layout.members().any(|n| *n == a.name) {
                continue;
            }
            let there = a.source.is_some();
            if let Some(s) = a.source {
                noted |= self.layout.remember(s);
            }
            if let Some(to) = a.moved.filter(|_| !self.items.left.contains(&a.name)) {
                self.items.changes.renamed.push((a.name.clone(), to));
                changed = true;
            }
            if a.brief {
                if self.items.outside.iter().any(|f| f.name == a.name && f.known != there) {
                    look.push(a.name);
                }
                continue;
            }
            let Some(mut new) = a.found else {
                // Not a file that Windows could show. It stays in `looking`, so it is not tried again.
                log::add("A Space refers to something that Windows can't show");
                continue;
            };
            let old = self.items.outside.iter_mut().find(|f| f.name == a.name);
            if let Some(old) = old.as_ref().filter(|_| new.missing) {
                // Windows can't tell the name it shows anymore.
                new.label = old.label.clone();
            }
            match old {
                Some(old) if (&old.label, old.missing, old.known, old.modified) == (&new.label, new.missing, new.known, new.modified) && old.pidl.is(&new.pidl) => {}
                Some(old) => (*old, changed) = (new, true),
                None => {
                    self.items.outside.push(new);
                    changed = true;
                }
            }
        }
        self.look_for(look);
        if noted {
            self.save();
        }
        if changed {
            self.read_soon();
        }
    }

    /// Reads the items, but not while some are dragged.
    pub fn read_soon(&mut self) {
        self.start_timer(TIMER_READ, 1);
    }

    /// Looks files up again after something was done with them, which can take a moment.
    pub fn look_again(&mut self, names: &[String]) {
        // More changes don't put it off, or a file that is written all the time would never be looked up.
        if self.items.look_soon.is_empty() {
            self.start_timer(TIMER_LOOK, 1500);
        }
        let new: HashSet<_> = names.iter().filter(|n| !self.items.look_soon.contains(n)).cloned().collect();
        self.items.look_soon.extend(new);
    }

    pub fn look_now(&mut self) {
        self.stop_timer(TIMER_LOOK);
        let names = std::mem::take(&mut self.items.look_soon);
        if names.iter().any(|n| shows::space(n).is_some()) {
            self.check_shown(true);
        }
        self.look_for(names);
    }

    /// Files on another drive can take long, so they don't hold up the desktop.
    fn load_pictures(&mut self, jobs: Vec<Job>, a: Arrangement) {
        self.items.awaited += jobs.len();
        let (outside, own): (Vec<_>, Vec<_>) = jobs.into_iter().partition(|j| self.items.is_outside(&j.name));
        for jobs in [own, outside].into_iter().filter(|j| !j.is_empty()) {
            pictures::load(self.controller, jobs, a);
        }
    }

    /// What dragging these items may do. A file that a Space only refers to is never moved by it. One in a
    /// folder that it shows is, like in Explorer.
    fn effects(&self, names: &[String]) -> DROPEFFECT {
        let only_here = |n: &String| self.items.is_outside(n) && (!self.is_shown(n) || origin::is_app(n));
        if names.iter().any(only_here) { drops::KEEP } else { drops::ANY }
    }

    fn load_of(&mut self, names: &[String]) -> Option<Load> {
        let effects = self.effects(names);
        self.files_of(names).map(|d| Load::only(d, effects))
    }

    /// Whether a Space can refer to all of these files.
    pub fn takes_links(&self, paths: &[String]) -> bool {
        let takes = |p: &String| self.known(p).is_some() || origin::is_outside(p, &self.items.desktops) && !outside::is_temporary(p);
        !paths.is_empty() && paths.iter().all(takes)
    }

    /// Adds files to the Space at a point. They stay where they are.
    pub fn put_links(&mut self, paths: &[String], at: (i32, i32)) {
        let Some(id) = self.space_at(at).map(|v| v.id.clone()) else { return };
        self.add_to_space(&id, paths.to_vec());
    }

    /// Takes files out of their Spaces. They stay where they are.
    pub fn remove_from_space(&mut self, names: &[String]) {
        self.step(|a| {
            a.layout.take_out(|i| names.iter().any(|n| n == i));
            for n in names {
                if let Some((id, name)) = a.twin(n) {
                    a.layout.space_mut(&id).into_iter().for_each(|s| s.also.retain(|i| *i != name));
                }
            }
        });
        self.save();
        self.read_items();
        self.place_items();
    }

    /// Uses a key on a selection with files that Explorer's desktop doesn't have. Returns false for keys
    /// that are not about the selection.
    fn use_key(&mut self, key: VIRTUAL_KEY, names: &[String]) -> bool {
        let [ctrl, ..] = waiting::held();
        match key {
            VK_RETURN => names.iter().for_each(|n| self.open_item(n)),
            VK_DELETE => self.delete_or_remove(names),
            // Windows has no copying in the Recycle Bin.
            VK_C | VK_INSERT | VK_X if names.iter().any(|n| origin::is_recycled(n)) => {}
            VK_X if self.effects(names) == drops::ANY => outside::cut(&self.pidls(names)),
            VK_C => outside::copy(&self.pidls(names)),
            VK_INSERT if ctrl => outside::copy(&self.pidls(names)),
            VK_X => {}
            _ => return false,
        }
        true
    }

    /// Files that a Space only refers to leave it, and are never deleted. All others are. With both, it
    /// isn't clear what is meant.
    fn delete_or_remove(&mut self, names: &[String]) {
        let referred = |n: &&String| self.items.is_outside(n) && !self.is_shown(n);
        let count = names.iter().filter(referred).count();
        if count == names.len() {
            self.remove_from_space(names);
        } else if count == 0 {
            let [_, forever, _] = waiting::held();
            self.delete_files(names, forever);
        }
    }

    fn pidls(&self, names: &[String]) -> Vec<Pidl> {
        names.iter().filter_map(|n| self.items.find(n)).map(|i| self.items.entries[i].item.pidl.clone()).collect()
    }

    /// What the menu is about that the right button asked for.
    pub fn menu_subject(&mut self) -> Option<Subject> {
        let a = self.items.asked.as_ref()?;
        let mut names = vec![a.name.clone()];
        names.extend(a.others.iter().cloned());
        let outside = names.iter().filter_map(|n| self.file(n)).cloned().collect();
        Some(Subject { items: self.pidls(&names), names, outside })
    }

    pub fn end_menu(&mut self) {
        if let Some(a) = self.items.asked.take() {
            self.show_each(&[a.name]);
        }
    }

    /// Adds items to the end of a Space, from anywhere.
    pub fn add_to_space(&mut self, id: &str, names: Vec<String>) {
        let Some(key) = self.views.iter().find(|v| v.id == id).map(|v| v.key) else { return };
        let names: Vec<_> = names.iter().map(|p| {
            let old = self.layout.members().find(|i| i.eq_ignore_ascii_case(p));
            self.known(p).or(old.cloned()).unwrap_or_else(|| p.clone())
        }).collect();
        self.step(|a| a.put_in_space(&names, key, Target::End));
        // As in Explorer, the keys, such as Ctrl+Z, go to where something was dropped.
        self.come_to_front();
        self.save();
        self.read_items();
        self.place_items();
    }

    pub fn take_strays(&mut self) -> Option<(Vec<Found>, (i32, i32), MODIFIERKEYS_FLAGS)> {
        let (names, at, keys) = self.items.strays.take()?;
        let found: Vec<_> = names.iter().filter_map(|n| self.file(n)).cloned().collect();
        (!found.is_empty()).then_some((found, at, keys))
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
        self.items.focus = Some(name.clone());
        let others: Vec<_> = self.selected_on_screen().into_iter().filter(|n| *n != name).collect();
        if !self.items.is_outside(&name) && !others.iter().any(|n| self.items.is_outside(n)) {
            self.ask_for(name, others, true);
            return;
        }
        // Explorer doesn't know them, so it can't open their menu.
        self.stop_timer(TIMER_MENU);
        self.icons(|i, _| i.select_none());
        let now = Instant::now();
        self.items.asked = Some(Asked { name: name.clone(), others, pressed: true, at: now, seen: now, open: false });
        if let Some(d) = self.desktop {
            d.activate();
        }
        self.show_each(&[name]);
    }

    /// Selects items in Explorer, for something that it does with them. Returns whether that worked.
    fn ask_for(&mut self, name: String, others: Vec<String>, pressed: bool) -> bool {
        let now = Instant::now();
        let asked = Asked { name: name.clone(), others: others.clone(), pressed, at: now, seen: now, open: false };
        let old = self.items.asked.replace(asked);
        // The timer would take back this selection.
        self.stop_timer(TIMER_MENU);
        // While the menu was open, the items stayed selected.
        let selected = old.as_ref().is_some_and(|a| a.open && a.name == name && a.others == others);
        self.show_each(&old.map(|a| a.name).into_iter().chain([name.clone()]).collect::<Vec<_>>());
        if let Some(d) = self.desktop {
            d.activate();
        }
        // Without the keyboard, Explorer opens the menu of the empty desktop.
        self.lend_keys();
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
    /// one as always. It opens at the pointer, or at a point of the item.
    pub fn release_for_menu(&mut self, over: Option<String>, at: Option<(i32, i32)>) {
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
        let names: Vec<_> = a.others.iter().chain([&a.name]).cloned().collect();
        if names.iter().any(|n| self.items.is_outside(n)) {
            unsafe { _ = PostMessageW(Some(self.controller), WM_FILE_MENU, WPARAM(at.is_some() as usize), at.map_or(LPARAM(0), |(x, y)| LPARAM((y as u16 as isize) << 16 | x as u16 as isize))) };
            return;
        }
        if let Some(d) = self.desktop {
            d.open_menu(at.unwrap_or_else(cursor));
        }
        self.start_timer(TIMER_MENU, 50);
    }

    /// Takes the selection back once the menu is closed. Otherwise a click on the empty desktop would
    /// open the menu of this item again. Not earlier, because "Rename" needs it.
    pub fn watch_menu(&mut self) {
        let mut class = [0u16; 64];
        unsafe { GetClassNameW(GetForegroundWindow(), &mut class) };
        // The older menu, behind "Show more options", is a window of its own class that isn't in front.
        let is_open = from_wide(&class).starts_with("XamlExplorerHostIsland") || unsafe { FindWindowW(w!("#32768"), None) }.is_ok_and(|m| unsafe { IsWindowVisible(m) }.as_bool());
        let Some(a) = &mut self.items.asked else { return self.stop_timer(TIMER_MENU) };
        if is_open {
            a.seen = Instant::now();
        }
        let (age, closed) = (a.at.elapsed().as_millis(), a.seen.elapsed().as_millis());
        // It can take a while to open for the first time.
        let done = if a.seen > a.at { closed > 200 } else { age > 5000 };
        if done && !self.items.naming {
            a.open = false;
            let name = a.name.clone();
            self.stop_timer(TIMER_MENU);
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
            self.start_timer(TIMER_NAME, 30);
        }
    }

    /// Shows only that box, at the item, for as long as it is open.
    pub fn follow_name_box(&mut self) {
        let (Some(d), Some(a), true) = (self.desktop, self.items.arrangement, self.items.naming) else {
            // The app is about to end.
            return self.stop_timer(TIMER_NAME);
        };
        let name = self.items.named.clone();
        let Some((list, edit)) = self.name_box() else {
            (self.items.naming, self.items.name_box) = (false, None);
            self.stop_timer(TIMER_NAME);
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
            let place = name.and_then(|n| {
                let c = self.corner_of(&n)?;
                let space = self.space_of(&n).and_then(|key| self.view(key));
                let area = pictures::label_area(&space.and_then(|v| self.arrangement_in(v)).unwrap_or(a));
                Some(match space.filter(|v| self.is_list(v)) {
                    Some(v) => (c.0 + pictures::row_text(self.icon_size(v), v.scale) - 3, c.1 + (flow::list_row(self.icon_size(v), v.scale) - h) / 2),
                    None => (c.0 + area.x + (area.w - w) / 2, c.1 + area.y - 2),
                })
            });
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

/// The part of an item's place that stops a Space. A little smaller, so that a Space can be right next
/// to it.
fn solid((x, y): (i32, i32), (w, h): (i32, i32)) -> Rect {
    Rect::new(x + 2, y + 2, w - 4, h - 4)
}

/// The part that has to stay clear of Spaces, or the item goes elsewhere. Smaller again: a Space that
/// stopped at an item can reach a pixel further once its place is rounded, and must not move it.
fn core(at: (i32, i32), size: (i32, i32)) -> Rect {
    let r = solid(at, size);
    Rect::new(r.x + 2, r.y + 2, r.w - 4, r.h - 4)
}

/// The color of what is selected, and of where something goes.
fn accent(light_glass: bool) -> u32 {
    theme::now().contrast.map_or(if light_glass { DEEP } else { ACCENT }, |c| c.accent)
}

fn light(c: &mut Canvas, r: Rect, lit: Lit, light_glass: bool) {
    let dip = |v: i32| v as f64 / c.scale;
    let area = Area::new(dip(r.x) + 1.0, dip(r.y), dip(r.w) - 2.0, dip(r.h) - 1.0);
    let color = accent(light_glass);
    let (fill, border) = match (lit.selected, lit.hot) {
        (false, false) => return,
        // Easy to tell apart, also for the eyes that contrast themes are for.
        (selected, _) if theme::now().contrast.is_some() => (if selected { color } else { 0 }, color),
        (false, true) => (0x2EFFFFFF, 0x40FFFFFF),
        (true, false) => (with_alpha(color, 0x50), with_alpha(color, 0x99)),
        (true, true) => (with_alpha(color, 0x70), with_alpha(color, 0xD0)),
    };
    c.fill_round(fill, area, 4.0);
    c.border(border, area, 4.0, if theme::now().contrast.is_some() { 2.0 } else { 1.0 }, None);
}
