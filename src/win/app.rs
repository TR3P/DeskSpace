//! The running app: its windows, input handling, menus and saved layout.
//!
//! Each Space has two windows. The panel sits behind the desktop icons, where it can be seen
//! but not clicked. The grip sits in front of them, almost fully transparent, and covers only
//! the header and edges, so everything inside a Space still belongs to the desktop.
use super::customize::{self, Customize};
use super::drops;
use super::desktop::{monitors, Desktop, Monitor, MODES};
use super::finder::{self, Finder};
use super::items::{self, Drawn, Items};
use super::outside::Found;
use super::pictures::Loaded;
use super::profiles::{self, Profiles};
use super::rules::{self, RuleWindow, Watch};
use super::settings::{self, Settings};
use super::shows::{self, Shown};
use super::tabs;
use super::suggest::{self, Ideas};
use super::textbox::TextBox;
use super::tray::Tray;
use super::wallpaper::{self, Wallpaper};
use super::{deskmenu, log, outside, paint, startup};
use deskspace_core::buttons::{self, Buttons};
use deskspace_core::geometry::{self, Button, Guide, Header, Placement, Zone};
use deskspace_core::glass::{self, Backdrop, Bare, Kept};
use deskspace_core::history::{History, State, Turn};
use deskspace_core::layout::{Area, Layout, PanelMode, Sort, Space, Store};
use deskspace_core::raster::{self, Canvas};
use deskspace_core::rect::Rect;
use std::cell::RefCell;
use std::thread::JoinHandle;
use std::time::Instant;
use windows::core::{w, Result, HSTRING, PCSTR, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows::Win32::System::ProcessStatus::K32EmptyWorkingSet;
use windows::Win32::System::SystemServices::{MK_CONTROL, MK_SHIFT};
use windows::Win32::System::Threading::{CreateEventW, GetCurrentProcess, WaitForSingleObject, INFINITE};
use windows::Win32::UI::Controls::{EM_SETCUEBANNER, EM_SETSEL, WM_MOUSELEAVE};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{ShellExecuteW, NIN_SELECT};
use windows::Win32::UI::WindowsAndMessaging::*;

const CONTROLLER: PCWSTR = w!("DeskSpaceController");
const PANEL: PCWSTR = w!("DeskSpacePanel");
const GRIP: PCWSTR = w!("DeskSpaceGrip");
pub const FLOOR: PCWSTR = w!("DeskSpaceFloor");
const OVERLAY: PCWSTR = w!("DeskSpaceDraw");
/// Shows a desktop item outside of Spaces.
pub const ITEM: PCWSTR = w!("DeskSpaceItem");
pub const PREVIEW: PCWSTR = w!("DeskSpacePreview");
/// The size of the text in the box for the name of a file.
const FILE_TEXT: f64 = 12.0;
const RENAME: PCWSTR = w!("DeskSpaceRename");
pub const CUSTOMIZE: PCWSTR = w!("DeskSpaceCustomize");
pub const FINDER: PCWSTR = w!("DeskSpaceSearch");
pub const RULES: PCWSTR = w!("DeskSpaceRules");
pub const PROFILES: PCWSTR = w!("DeskSpaceProfiles");
pub const CARD: PCWSTR = w!("DeskSpaceSuggestion");
pub const SETTINGS: PCWSTR = w!("DeskSpaceSettings");

const WM_TRAY: u32 = WM_APP + 1;
pub const WM_TRAY_ADDED: u32 = WM_APP + 2;
const WM_END_RENAME: u32 = WM_APP + 3;
const WM_END_DRAWING: u32 = WM_APP + 4;
pub const WM_CLOSE_PANEL: u32 = WM_APP + 5;
const WM_STARTUP_READ: u32 = WM_APP + 6;
/// A second copy was opened.
const WM_SHOW_SETTINGS: u32 = WM_APP + 7;
pub const WM_END_HEX: u32 = WM_APP + 8;
pub const WM_CLOSE_SETTINGS: u32 = WM_APP + 11;
pub const WM_PICTURES: u32 = WM_APP + 9;
/// Sent by Windows when something changes on the desktop.
pub const WM_ITEMS_CHANGED: u32 = WM_APP + 10;

/// Items were dropped on something that takes them.
pub const WM_DROP: u32 = WM_APP + 12;
/// Files that Spaces refer to were looked up.
pub const WM_FOUND: u32 = WM_APP + 13;
/// Opens the menu of such files.
pub const WM_FILE_MENU: u32 = WM_APP + 14;
/// Such files were dropped on the empty desktop.
pub const WM_STRAY: u32 = WM_APP + 15;
/// A new name was typed for a file that isn't on the desktop.
const WM_NEW_NAME: u32 = WM_APP + 16;
/// Like `WM_ITEMS_CHANGED`, for files that are not on the desktop.
pub const WM_NEAR_CHANGED: u32 = WM_APP + 17;
/// Opens the menu of a Space.
const WM_SPACE_MENU: u32 = WM_APP + 18;
/// Another copy was asked to draw a Space.
const WM_DRAW: u32 = WM_APP + 19;
pub const WM_CLOSE_FINDER: u32 = WM_APP + 20;
/// What the rules need to know about items was read.
pub const WM_FACTS: u32 = WM_APP + 21;
pub const WM_CLOSE_RULES: u32 = WM_APP + 22;
/// `lparam` is what a Space shows by itself, in a box.
pub const WM_SHOWN: u32 = WM_APP + 23;
/// Files were dropped on a Space that shows a folder.
pub const WM_INTO_FOLDER: u32 = WM_APP + 24;
pub const WM_CLOSE_PROFILES: u32 = WM_APP + 25;
/// Ctrl + Alt + P.
const WM_PROFILE_MENU: u32 = WM_APP + 26;

const HOTKEY_NEW: i32 = 1;
const HOTKEY_HIDE: i32 = 2;
const HOTKEY_FIND: i32 = 3;
const HOTKEY_PROFILE: i32 = 4;

/// Looks for changes that Windows doesn't announce.
const TIMER_TICK: usize = 1;
const TIMER_REFRESH: usize = 2;
const TIMER_TRAY: usize = 3;
const TIMER_TRIM: usize = 4;
const TIMER_CLOSE: usize = 5;
pub const TIMER_CARRY: usize = 6;
pub const TIMER_MENU: usize = 7;
pub const TIMER_NAME: usize = 8;
pub const TIMER_READ: usize = 9;
pub const TIMER_HOT: usize = 10;
pub const TIMER_RENAME: usize = 11;
pub const TIMER_KEYS: usize = 12;
pub const TIMER_LEFT: usize = 13;
const TIMER_GLASS: usize = 14;
pub const TIMER_LOOK: usize = 15;
pub const TIMER_CARD: usize = 16;
const TICK: u32 = 500;

const CMD_SETTINGS: usize = 1;
const CMD_EXIT: usize = 2;
const CMD_NEW: usize = 3;
const CMD_COLLECT: usize = 4;
const CMD_HIDE: usize = 5;
const CMD_POWER: usize = 6;
const CMD_FIND: usize = 7;
const CMD_SUGGEST: usize = 8;

const CMD_COLLAPSE: usize = 1;
const CMD_LOCK: usize = 2;
const CMD_RENAME: usize = 3;
const CMD_EDIT: usize = 4;
const CMD_DELETE: usize = 5;
const CMD_RULES: usize = 6;
const CMD_LINK: usize = 7;
const CMD_LEAVE: usize = 8;
const CMD_ALSO: usize = 9;
/// The first way of sorting. The others follow.
const CMD_SORT: usize = 10;
const SORTS: [(Option<Sort>, PCWSTR); 4] =
    [(None, w!("My own order")), (Some(Sort::Name), w!("Name")), (Some(Sort::Type), w!("Type")), (Some(Sort::Modified), w!("Date modified"))];

pub struct View {
    /// Identifies the grip's Space in window messages.
    pub key: isize,
    pub id: String,
    glass: HWND,
    /// Takes turns with `glass` during a drag, and is transparent meanwhile.
    spare: Option<HWND>,
    pub grip: HWND,
    /// The display it is on, and its place there.
    monitor: String,
    bounds: Area,
    /// What shows of it.
    pub rect: Rect,
    /// The place that is kept free for it. Larger than `rect` while it is collapsed.
    pub full: Rect,
    pub scale: f64,
    /// The edge or corner that is lit up.
    lit: (i32, i32),
    /// The buttons on the header, while they show: which one the pointer is on.
    buttons: Option<Option<Button>>,
    /// Files can be dropped on its grip.
    pub takes_files: bool,
    /// How far its items are scrolled, in pixels.
    pub scroll: i32,
    /// Shows only items with this in their name.
    pub filter: Option<String>,
    /// The items on its picture.
    pub drawn: RefCell<Option<Drawn>>,
    /// Its glass, while only its items change.
    kept: RefCell<Kept>,
}

impl View {
    fn close(self) {
        destroy(self.grip);
        destroy(self.glass);
        self.spare.into_iter().for_each(destroy);
    }
}

pub struct Drag {
    key: isize,
    zone: Zone,
    from: (i32, i32),
    /// The display and bounds that the drag started with.
    monitor: Monitor,
    start: Area,
    /// Where the Space goes when the button is released. None if it was not moved.
    to: Option<(Monitor, Placement)>,
}

struct Drawing {
    overlay: HWND,
    preview: HWND,
    monitor: Monitor,
    from: Option<(i32, i32)>,
    placement: Option<Placement>,
    /// Whether the placement covers another Space.
    blocked: bool,
}

struct Rename {
    /// Of a Space.
    id: String,
    /// It is for this file, and not for a Space. With the name before.
    file: Option<(Found, String)>,
    /// It is for a search in the Space, not for its name.
    search: bool,
    /// It is for the address of a web link.
    link: bool,
    frame: HWND,
    edit: TextBox,
}

/// What the box on a header is for.
#[derive(Clone, Copy, PartialEq)]
enum Typed {
    Name,
    Search,
    Link,
}

pub struct App {
    pub controller: HWND,
    store: Store,
    pub layout: Layout,
    pub desktop: Option<Desktop>,
    pub monitors: Vec<Monitor>,
    wallpaper: Option<Wallpaper>,
    backdrops: Vec<Backdrop>,
    /// The wallpaper as it is. Only while a Space lets it through.
    bare: Vec<Bare>,
    /// Only while the Customize panel is open.
    pub small: Vec<wallpaper::Small>,
    pub views: Vec<View>,
    next_key: isize,
    /// Off after Ctrl + Alt + H.
    pub spaces_shown: bool,
    /// Whether the glass was seen on the screen, or every way of showing it was tried.
    checked: bool,
    /// Whether the headers of the current desktop windows were seen to receive clicks.
    grips_checked: bool,
    pub drag: Option<Drag>,
    pub items: Items,
    drawing: Option<Drawing>,
    rename: Option<Rename>,
    /// What can be undone.
    pub history: History,
    /// When Explorer was last asked to undo something with files, when files were last changed here, and when
    /// Windows was last handed some.
    pub files_turned: Option<Instant>,
    pub files_noted: Option<Instant>,
    pub files_handed: Option<Instant>,
    /// A Space that was just drawn. Its first name belongs to the same step.
    drawn: Option<String>,
    /// A file that gets a new name.
    new_name: Option<(Found, String)>,
    pub customize: Option<Customize>,
    pub settings: Option<Settings>,
    pub finder: Option<Finder>,
    /// The window for the rules of a Space, and what they do.
    pub rules: Option<RuleWindow>,
    pub watch: Watch,
    pub ideas: Ideas,
    pub profiles: Profiles,
    /// What Spaces show by themselves.
    pub shown: Vec<Shown>,
    /// Files that were dropped on a Space that shows a folder, its ID, and where.
    pub into_folder: Option<(Vec<String>, String, (i32, i32))>,
    /// The button that is being pressed, and its Space.
    pressed: Option<(isize, Zone)>,
    /// The tab that something is dragged over, and since when.
    pub dwell: Option<(String, Instant)>,
    /// Whether the question before deleting a Space is open.
    asking: bool,
    guides: Vec<HWND>,
    tray: Tray,
    pub hotkeys: [bool; 4],
    /// It is in the menu of the empty desktop.
    pub desk_menu: bool,
    pub ticks: u32,
    pub started: Instant,
    pub startup: Option<startup::State>,
    /// A change that waits for the worker.
    startup_next: Option<bool>,
    pub startup_worker: Option<JoinHandle<()>>,
    edit_brush: HBRUSH,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static TASKBAR_CREATED: u32 = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
}

/// Runs `f` on the app. Windows can call back into us while the app is already in use, and those
/// nested calls get `None`. Messages that must not be lost are posted, so they are never nested.
pub fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}

/// Posts a message about one of our windows to the controller.
pub fn post(msg: u32, about: HWND) {
    unsafe {
        if let Ok(c) = FindWindowW(CONTROLLER, None) {
            _ = PostMessageW(Some(c), msg, WPARAM(0), LPARAM(about.0 as isize));
        }
    }
}

pub fn instance() -> HINSTANCE {
    unsafe { GetModuleHandleW(None).unwrap_or_default().into() }
}

pub fn cursor() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe { _ = GetCursorPos(&mut p) };
    (p.x, p.y)
}

fn point(p: (i32, i32)) -> (f64, f64) {
    (p.0 as f64, p.1 as f64)
}

pub fn destroy(hwnd: HWND) {
    unsafe { _ = DestroyWindow(hwnd) };
}

pub fn colorref(argb: u32) -> COLORREF {
    COLORREF((argb & 0xff) << 16 | (argb & 0xff00) | (argb >> 16 & 0xff))
}

pub fn run(at_startup: bool, draw: bool) -> Result<()> {
    unsafe {
        OleInitialize(None)?;
        register_classes();
        dark_menus();
        // A hidden top-level window, because Explorer announces its restarts only to those.
        let controller = CreateWindowExW(
            WS_EX_TOOLWINDOW, CONTROLLER, w!("Desk Space"), WS_POPUP, 0, 0, 0, 0, None, None, Some(instance()), None,
        )?;
        listen_for_second_copy(controller);

        let store = Store::new(log::folder());
        let first_run = !store.file().exists();
        let (layout, warning) = store.load();
        let build = log::windows_build();
        log::add(&format!("Desk Space {} on Windows build {build}", env!("CARGO_PKG_VERSION")));
        // The check moves windows around for a moment, so it is not repeated on the same build.
        let checked = layout.panel_mode.as_ref().is_some_and(|m| m.windows_build == build);
        let hotkey = |id, key: u8| {
            RegisterHotKey(Some(controller), id, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, key as u32).is_ok()
        };
        let mut app = App {
            controller,
            store,
            layout,
            desktop: None,
            monitors: Vec::new(),
            wallpaper: None,
            backdrops: Vec::new(),
            bare: Vec::new(),
            small: Vec::new(),
            views: Vec::new(),
            next_key: 1,
            spaces_shown: true,
            checked,
            grips_checked: false,
            drag: None,
            items: Items::default(),
            drawing: None,
            rename: None,
            history: History::default(),
            files_turned: None,
            files_noted: None,
            files_handed: None,
            drawn: None,
            new_name: None,
            customize: None,
            settings: None,
            finder: None,
            rules: None,
            watch: Watch::default(),
            ideas: Ideas::default(),
            profiles: Profiles::default(),
            shown: Vec::new(),
            into_folder: None,
            pressed: None,
            dwell: None,
            asking: false,
            guides: Vec::new(),
            tray: Tray::new(controller, WM_TRAY, TIMER_TRAY),
            hotkeys: [hotkey(HOTKEY_NEW, b'N'), hotkey(HOTKEY_HIDE, b'H'), hotkey(HOTKEY_FIND, b'F'), hotkey(HOTKEY_PROFILE, b'P')],
            desk_menu: deskmenu::is_on(),
            ticks: 0,
            started: Instant::now(),
            startup: None,
            startup_next: None,
            startup_worker: None,
            edit_brush: CreateSolidBrush(colorref(raster::BASE)),
        };
        // Spaces come first. The icon in the notification area can take a while at sign-in.
        app.refresh();
        app.tray.add();
        if let Some(e) = warning {
            log::add(&format!("Layout: {e}"));
            app.tray.notify("Your saved layout could not be read. A copy was kept, and the last backup is used if there is one.");
        } else if !app.hotkeys[0] {
            app.tray.notify("Ctrl + Alt + N is used by another app. You can create a Space from the settings of this icon instead.");
        } else if first_run {
            app.tray.notify("Press Ctrl + Alt + N, then drag on the desktop to draw your first Space.");
        }
        if !at_startup {
            app.update_startup(None);
        }
        deskmenu::update();
        app.set_tick();
        APP.with(|a| *a.borrow_mut() = Some(app));

        if draw {
            _ = PostMessageW(Some(controller), WM_DRAW, WPARAM(0), LPARAM(0));
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message == WM_KEYDOWN && (rename_key(&msg) || finder::finder_key(&msg) || rules::rule_key(&msg) || profiles::profile_key(&msg) || customize::hex_key(&msg)) {
                continue;
            }
            _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        // Lets go of Explorer's objects while the process still works normally. Releasing them as
        // the process ends can get stuck.
        with(|a| {
            a.stop_items();
            a.drop_views();
        });
        let app = APP.with(|a| a.borrow_mut().take());
        drop(app);
        OleUninitialize();
        Ok(())
    }
}

/// Lets the menus follow the dark theme of Windows. There is no documented way to ask for this,
/// so nothing depends on it.
unsafe fn dark_menus() {
    let Ok(theme) = LoadLibraryW(w!("uxtheme.dll")) else { return };
    if let Some(set_preferred_app_mode) = GetProcAddress(theme, PCSTR(135 as _)) {
        let set: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(set_preferred_app_mode);
        set(1); // Allow dark
    }
}

unsafe fn listen_for_second_copy(controller: HWND) {
    for (event, msg) in [(super::SHOW_EVENT, WM_SHOW_SETTINGS), (super::NEW_EVENT, WM_DRAW)] {
        let Ok(event) = CreateEventW(None, false, false, event) else { continue };
        let (event, controller) = (event.0 as isize, controller.0 as isize);
        std::thread::spawn(move || {
            while WaitForSingleObject(HANDLE(event as _), INFINITE) == WAIT_OBJECT_0 {
                _ = PostMessageW(Some(HWND(controller as _)), msg, WPARAM(0), LPARAM(0));
            }
        });
    }
}

fn register_classes() {
    let add = |name: PCWSTR, proc: WNDPROC, cursor, style| unsafe {
        RegisterClassW(&WNDCLASSW {
            style,
            lpfnWndProc: proc,
            hInstance: instance(),
            hCursor: LoadCursorW(None, cursor).unwrap_or_default(),
            hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
            lpszClassName: name,
            ..Default::default()
        });
    };
    add(CONTROLLER, Some(controller_proc), IDC_ARROW, Default::default());
    add(PANEL, Some(panel_proc), IDC_ARROW, Default::default());
    add(GRIP, Some(grip_proc), IDC_SIZEALL, CS_DBLCLKS);
    add(FLOOR, Some(floor_proc), IDC_ARROW, Default::default());
    add(OVERLAY, Some(overlay_proc), IDC_CROSS, Default::default());
    add(ITEM, Some(item_proc), IDC_ARROW, CS_DBLCLKS);
    add(PREVIEW, Some(preview_proc), IDC_CROSS, Default::default());
    add(RENAME, Some(rename_proc), IDC_IBEAM, Default::default());
    add(CUSTOMIZE, Some(customize::proc), IDC_ARROW, CS_DROPSHADOW);
    add(FINDER, Some(finder::proc), IDC_ARROW, CS_DROPSHADOW);
    add(PROFILES, Some(profiles::proc), IDC_ARROW, CS_DROPSHADOW);
    add(RULES, Some(rules::proc), IDC_ARROW, CS_DROPSHADOW);
    add(CARD, Some(suggest::proc), IDC_ARROW, CS_DROPSHADOW);
    add(SETTINGS, Some(settings::proc), IDC_ARROW, CS_DROPSHADOW);
}

impl App {
    pub fn save(&mut self) {
        self.layout.settle_also();
        self.layout.follow_tabs();
        if let Err(e) = self.store.save(&self.layout) {
            log::add(&format!("Layout save failed: {e}"));
            self.tray.notify(&format!("Your Spaces could not be saved. {e}"));
        }
    }

    /// Does something that the user asked for, as one step to undo.
    pub fn step<R>(&mut self, act: impl FnOnce(&mut App) -> R) -> R {
        self.close_customize();
        let (before, spaces) = (State::of(&self.layout), self.layout.spaces.clone());
        let out = act(self);
        self.layout.by_hand(&spaces);
        self.history.note(before, &self.layout);
        out
    }

    /// Undoes the last step, or does it again. Returns false if that is up to Windows.
    pub fn turn_back(&mut self, back: bool) -> bool {
        self.end_rename(true);
        self.close_customize();
        let spaces = self.layout.spaces.clone();
        let turn = if back { self.history.undo(&mut self.layout) } else { self.history.redo(&mut self.layout) };
        if turn == Turn::Files {
            return false;
        }
        self.layout.by_hand(&spaces);
        self.load_bare();
        self.check_shown(true);
        self.sync(false);
        self.read_items();
        self.place_items();
        self.redraw_spaces(None);
        self.save();
        self.update_settings();
        true
    }

    pub fn view(&self, key: isize) -> Option<&View> {
        self.views.iter().find(|v| v.key == key)
    }

    pub fn monitor(&self, id: &str) -> Option<&Monitor> {
        self.monitors.iter().find(|m| m.id == id)
    }

    pub fn monitor_at(&self, (x, y): (i32, i32)) -> Option<&Monitor> {
        self.monitors.iter().find(|m| m.rect.contains(x, y))
    }

    /// Where a Space is shown, the work area of its display, and the scale.
    pub fn view_place(&self, id: &str) -> Option<(Rect, Rect, f64)> {
        let v = self.views.iter().find(|v| v.id == id)?;
        Some((v.rect, self.monitor(&v.monitor)?.work, v.scale))
    }

    fn busy(&self) -> bool {
        self.drag.is_some() || self.items.is_carrying() || self.drawing.is_some() || self.rename.is_some() || self.customize.is_some()
    }

    pub fn header(&self, v: &View) -> Header {
        let s = self.layout.space(&v.id);
        if s.is_some_and(|s| s.collapsed) {
            Header::COLLAPSED
        } else {
            Header { fixed: s.is_some_and(|s| s.locked), tabs: self.layout.tabs(&v.id).len(), ..Header::SPACE }
        }
    }

    fn is_locked(&self, key: isize) -> bool {
        self.view(key).and_then(|v| self.layout.space(&v.id)).is_some_and(|s| s.locked)
    }

    pub fn is_collapsed(&self, v: &View) -> bool {
        self.layout.space(&v.id).is_some_and(|s| s.collapsed)
    }

    fn mode(&self) -> usize {
        self.layout.panel_mode.as_ref().map_or(0, |m| m.mode % MODES.len())
    }

    pub fn start_timer(&self, id: usize, ms: u32) {
        unsafe { SetTimer(Some(self.controller), id, ms, None) };
    }

    pub fn stop_timer(&self, id: usize) {
        unsafe { _ = KillTimer(Some(self.controller), id) };
    }

    /// Looks for the desktop often right after sign-in, and rarely once it is there.
    fn set_tick(&self) {
        let every = match self.started.elapsed().as_secs() {
            _ if self.desktop.is_some() => TICK,
            0..5 => 50,
            5..15 => 100,
            15..30 => 250,
            _ => TICK,
        };
        self.start_timer(TIMER_TICK, every);
    }

    fn tick(&mut self) {
        // Cheap, and covers changes from shortcuts and from Windows.
        self.update_settings();
        if self.drag.is_some() || self.drawing.is_some() || self.items.is_carrying() {
            return;
        }
        let Some(d) = self.desktop.filter(Desktop::is_alive) else {
            self.refresh();
            return self.set_tick();
        };
        if self.desktop.as_mut().is_some_and(Desktop::follow_wallpaper) {
            // The new wallpaper covers the Spaces until they are put back above it.
            self.sync(false);
        }
        self.ticks = self.ticks.wrapping_add(1);
        self.check_rules();
        self.check_shown(false);
        self.check_profile();
        if self.ticks % 10 == 0 {
            // Finds a new wallpaper from a slideshow, among others.
            return self.refresh();
        }
        self.wait_for_items();
        if self.ticks % 4 == 0 || d.shows_icons() == self.views.is_empty() {
            self.sync(false);
        }
        self.follow_icons(d.shows_icons());
    }

    /// Brings windows, wallpaper and displays up to date. Cheap when nothing has changed.
    fn refresh(&mut self) {
        let mut new_desktop = false;
        if !self.desktop.is_some_and(|d| d.is_alive()) {
            // Explorer restarted, and took the old windows with it.
            self.drop_views();
            self.desktop = Desktop::find();
            self.grips_checked = false;
            let mode = self.mode();
            // Displays can still be missing before the desktop is there, so nothing is moved yet.
            let Some(d) = &mut self.desktop else { return };
            d.use_mode(MODES[mode]);
            new_desktop = true;
        }
        let monitors = monitors();
        if monitors.is_empty() {
            return;
        }
        let mut redraw = false;
        if self.monitors != monitors {
            self.monitors = monitors;
            redraw = true;
            self.start_profile();
            let screens = self.screens();
            if !self.layout.containers {
                geometry::leave_overlay(&mut self.layout, &screens);
                self.save();
            } else if geometry::reconcile(&mut self.layout, &screens) {
                self.save();
            }
        }
        let wallpaper = wallpaper::current(&self.monitors);
        if self.wallpaper.as_ref() != Some(&wallpaper) {
            self.wallpaper = Some(wallpaper);
            self.small.clear();
            self.blur_wallpaper();
            redraw = true;
        }
        // Unlike the glass, this is checked each time, since it moves nothing unless clicks are
        // lost. It comes before `sync`, so new windows have had a moment to settle.
        if self.checked && !self.grips_checked && !self.busy() {
            let ids: Vec<_> = self.views.iter().map(|v| v.id.clone()).collect();
            for id in ids {
                if !self.grips_checked {
                    self.check_grip(&id);
                }
            }
        }
        self.sync(redraw);
        if new_desktop {
            self.start_items();
        } else if redraw {
            self.place_items();
        }
        self.check_items();
        if !self.checked && !self.busy() {
            self.check_glass();
        }
    }

    /// Prepares the wallpaper again, after it or the blur strength changed.
    pub fn blur_wallpaper(&mut self) {
        if let Some(w) = &self.wallpaper {
            self.backdrops = w.backdrops(self.layout.look.blur_strength, &mut self.small);
            self.drop_glass();
            self.bare.clear();
            self.load_bare();
        }
        if self.customize.is_none() {
            self.small = Vec::new();
        }
    }

    /// Reads the wallpaper as it is if a Space lets it through, and lets go of it if none does.
    pub fn load_bare(&mut self) {
        let needed = self.layout.spaces.iter().any(|s| s.appearance.opacity.is_some());
        match &self.wallpaper {
            Some(w) if needed && self.bare.is_empty() => self.bare = w.bare(),
            _ if !needed => self.bare = Vec::new(),
            _ => {}
        }
    }

    /// Makes the windows match the layout.
    pub fn sync(&mut self, redraw: bool) {
        let Some(desktop) = self.desktop else { return };
        let mut wanted: Vec<(String, String, Area)> = Vec::new();
        if self.spaces_shown && !self.layout.off && desktop.shows_icons() {
            for m in &self.monitors {
                let here = geometry::visible(&self.layout, &m.screen());
                wanted.extend(here.into_iter().map(|(id, bounds)| (id, m.id.clone(), bounds)));
            }
        }
        let is_window = |h: HWND| unsafe { IsWindow(Some(h)) }.as_bool();
        let (keep, drop): (Vec<View>, Vec<View>) = std::mem::take(&mut self.views)
            .into_iter()
            .partition(|v| wanted.iter().any(|w| w.0 == v.id) && is_window(v.glass) && is_window(v.grip));
        self.views = keep;
        drop.into_iter().for_each(View::close);
        let mut changed = redraw;
        let first_new = self.next_key;
        for (id, monitor, bounds) in wanted {
            match self.views.iter_mut().find(|v| v.id == id) {
                Some(v) if !redraw && v.monitor == monitor && v.bounds == bounds => desktop.stack(v.glass, v.grip),
                Some(v) => {
                    let key = v.key;
                    self.settle(key, &monitor, bounds);
                    changed = true;
                }
                None => {
                    self.add_view(id, &monitor, bounds);
                    changed = true;
                }
            }
        }
        let new: Vec<_> = self.views.iter().filter(|v| v.key >= first_new).collect();
        reveal(&new.iter().map(|v| v.glass).collect::<Vec<_>>());
        for v in new {
            unsafe { _ = ShowWindow(v.grip, SW_SHOWNA) };
        }
        self.follow_files();
        if changed {
            self.trim_later();
        }
    }

    pub fn trim_later(&self) {
        self.start_timer(TIMER_TRIM, 20_000);
    }

    /// Hands back the memory of the glass that was kept.
    fn drop_glass(&self) {
        self.stop_timer(TIMER_GLASS);
        self.views.iter().for_each(|v| v.kept.borrow_mut().clear());
    }

    pub fn is_drawing(&self) -> bool {
        self.drawing.is_some()
    }

    pub fn screens(&self) -> Vec<geometry::Screen> {
        self.monitors.iter().map(Monitor::screen).collect()
    }

    fn drop_views(&mut self) {
        self.drag = None;
        self.hide_guides();
        self.views.drain(..).for_each(View::close);
    }

    /// Looks at the screen to see whether the glass really appears, since Windows reports success
    /// either way. If it doesn't, tries the other ways of showing it.
    fn check_glass(&mut self) {
        let Some(desktop) = self.desktop else { return };
        let exposed = |v: &View| -> Vec<(i32, i32)> {
            let top = (Header::SPACE.height * v.scale) as i32;
            // One that lets the wallpaper through looks too much like it.
            let faint = self.layout.space(&v.id).is_some_and(|s| s.appearance.opacity.is_some_and(|o| o < 0.6));
            if v.rect.h <= top || faint {
                return Vec::new();
            }
            let grid = (0..96).map(|i| {
                let (col, row) = (i % 12, i / 12);
                (v.rect.w * (2 * col + 1) / 24, top + (v.rect.h - top) * (2 * row + 1) / 16)
            });
            grid.filter(|p| desktop.is_exposed(v.rect.x + p.0, v.rect.y + p.1)).collect()
        };
        let best = self.views.iter().map(|v| (v.id.clone(), v.rect, exposed(v))).max_by_key(|b| b.2.len());
        // Another app covers the Spaces, so there is nothing to see yet.
        let Some((id, rect, points)) = best.filter(|b| b.2.len() >= 24) else { return };

        self.checked = true;
        let first = self.mode();
        for i in 0..MODES.len() {
            let mode = (first + i) % MODES.len();
            if i > 0 {
                self.use_mode(mode);
            }
            let Some(v) = self.views.iter().find(|v| v.id == id) else { continue };
            let seen = is_visible(v.glass, rect, &points);
            log::add(&format!("{:?}: {seen:?}", MODES[mode]));
            if seen == Ok(true) {
                self.layout.panel_mode = Some(PanelMode { mode, windows_build: log::windows_build() });
                self.save();
                self.check_grip(&id);
                return;
            }
        }
        self.use_mode(first);
        self.check_grip(&id);
        self.tray.notify(&format!("Spaces don't seem to show on this PC. Details are in {}", log::file().display()));
    }

    fn use_mode(&mut self, mode: usize) {
        self.drop_views();
        self.layout.panel_mode = Some(PanelMode { mode, windows_build: String::new() });
        if let Some(d) = &mut self.desktop {
            d.use_mode(MODES[mode]);
        }
        self.sync(false);
    }

    /// Makes sure that the header receives clicks. Does nothing while other apps cover it.
    fn check_grip(&mut self, id: &str) {
        let hit = |a: &App| {
            let (d, v) = (a.desktop?, a.views.iter().find(|v| v.id == id)?);
            let y = v.rect.y + (Header::SPACE.height * v.scale / 2.0) as i32;
            let mut at = (1..8).map(|i| (v.rect.x + v.rect.w * i / 8, y)).filter(|p| d.is_exposed(p.0, p.1)).peekable();
            at.peek()?;
            Some(at.any(|(x, y)| unsafe { WindowFromPoint(POINT { x, y }) } == v.grip))
        };
        let Some(works) = hit(self) else { return };
        self.grips_checked = true;
        if !works {
            self.drop_views();
            if let Some(d) = &mut self.desktop {
                d.grips_in_icons();
            }
            self.sync(false);
            log::add(&format!("Grips moved into the icon window. They get clicks: {:?}", hit(self)));
        }
        if let Some(d) = self.desktop {
            log::add(&d.describe());
        }
    }

    /// Prepares the windows of a Space. `sync` shows them once all new Spaces are ready.
    fn add_view(&mut self, id: String, monitor: &str, bounds: Area) {
        let Some(d) = self.desktop else { return };
        let failed = |e| log::add(&format!("A Space window could not be created: {e}"));
        let Ok(glass) = child(PANEL, d.glass_parent, MODES[self.mode()].layered).map_err(failed) else { return };
        let Ok(grip) = child(GRIP, d.grip_parent, true).map_err(failed) else {
            destroy(glass);
            return;
        };
        let key = self.next_key;
        self.next_key += 1;
        unsafe {
            SetWindowLongPtrW(grip, GWLP_USERDATA, key);
            // Invisible to the eye, but still clickable. Fully transparent windows are not.
            _ = SetLayeredWindowAttributes(grip, COLORREF(0), 1, LWA_ALPHA);
        }
        self.views.push(View {
            key,
            id,
            glass,
            spare: None,
            grip,
            monitor: String::new(),
            bounds,
            rect: Rect::default(),
            full: Rect::default(),
            scale: 1.0,
            lit: (0, 0),
            buttons: None,
            takes_files: false,
            scroll: 0,
            filter: None,
            drawn: RefCell::default(),
            kept: RefCell::default(),
        });
        self.settle(key, monitor, bounds);
    }

    /// Shows a Space at a place on a display.
    fn settle(&mut self, key: isize, monitor: &str, bounds: Area) {
        let Some(m) = self.monitor(monitor).cloned() else { return };
        if let Some(v) = self.views.iter_mut().find(|v| v.key == key) {
            v.monitor = m.id.clone();
            v.bounds = bounds;
        }
        self.place(key, Rect::rounded(m.to_pixels(bounds)), m.scale);
    }

    /// Moves, resizes and redraws a Space on screen.
    fn place(&mut self, key: isize, full: Rect, scale: f64) {
        let Some(d) = self.desktop else { return };
        let collapsed = self.view(key).is_some_and(|v| self.is_collapsed(v));
        let r = if collapsed { Rect { h: full.h.min((Header::COLLAPSED.height * scale).round() as i32), ..full } } else { full };
        let layered = MODES[self.mode()].layered;
        let dragging = self.drag.is_some();
        let Some(v) = self.views.iter_mut().find(|v| v.key == key) else { return };
        let resized = (v.rect.w, v.rect.h, v.scale) != (r.w, r.h, scale);
        // A window that moves takes its old picture along until it is painted again, which looks like
        // the wallpaper shifting. So the new picture goes into a second window, and they trade places.
        let trade = layered && v.rect != r && unsafe { IsWindowVisible(v.glass) }.as_bool();
        if trade {
            if let Some(next) = v.spare.take().or_else(|| child(PANEL, d.glass_parent, true).ok()) {
                set_alpha(next, 0);
                v.spare = Some(std::mem::replace(&mut v.glass, next));
            }
        }
        (v.rect, v.full, v.scale) = (r, full, scale);
        let (glass, grip, old) = (v.glass, v.grip, v.spare);
        for (hwnd, parent) in [(glass, d.glass_parent), (grip, d.grip_parent)] {
            let (x, y) = Desktop::to_child(parent, r.x, r.y);
            unsafe { _ = SetWindowPos(hwnd, None, x, y, r.w, r.h, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOCOPYBITS) };
        }
        if resized {
            self.cut_grip(key);
        }
        self.redraw(key);
        for v in &self.views {
            d.stack(v.glass, v.grip);
        }
        if let (true, Some(old)) = (trade, old) {
            reveal(&[glass]);
            set_alpha(old, 0);
        }
        if !dragging {
            if let Some(v) = self.views.iter_mut().find(|v| v.key == key) {
                v.spare.take().into_iter().for_each(destroy);
            }
        }
    }

    /// Lets a grip cover only the header, the edges and the items of its Space.
    pub fn cut_grip(&self, key: isize) {
        let Some(v) = self.view(key) else { return };
        let px = |a: f64| (a * v.scale).ceil() as i32;
        let zones = geometry::zones(&self.header(v), v.rect.w as f64 / v.scale, v.rect.h as f64 / v.scale);
        let zones = zones.iter().map(|(a, _)| RECT { left: px(a.x), top: px(a.y), right: px(a.right()), bottom: px(a.bottom()) });
        let items = self.item_areas(v).into_iter().map(|r| RECT { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() });
        paint::set_region(v.grip, &zones.chain(items).collect::<Vec<_>>());
    }

    pub fn redraw(&self, key: isize) {
        self.paint(key, false);
    }

    /// Redraws only the header, after a change that shows nowhere else.
    fn redraw_header(&self, key: isize) {
        self.paint(key, true);
    }

    fn paint(&self, key: isize, header: bool) {
        let Some(v) = self.view(key) else { return };
        let Some(space) = self.layout.space(&v.id) else { return };
        let (r, scale) = (v.rect, v.scale);
        let look = &self.layout.look;
        let (head, color) = (&self.header(v), space.appearance.rgb());
        let mut p = if header {
            glass::draw_header(head, r, &self.backdrops, look, color, scale)
        } else if self.shows_items() && self.drag.is_none() && self.customize.is_none() {
            self.start_timer(TIMER_GLASS, 20_000);
            v.kept.borrow_mut().draw(head, r, &self.backdrops, look, color, scale)
        } else {
            // It is different each time, or its items don't show.
            v.kept.borrow_mut().clear();
            glass::draw(head, r, &self.backdrops, look, color, scale)
        };
        if let Some(opacity) = space.appearance.opacity {
            p.fade(head, r, &self.bare, opacity, scale);
        }
        let mut c = Canvas { px: &mut p.px, w: r.w, h: p.rows.len() as i32, scale };
        let found = v.filter.as_ref().map(|f| format!("\u{201C}{f}\u{201D} in {}", space.name));
        // The box to search in takes the place of the name.
        let is_open = self.rename.as_ref().is_some_and(|r| r.search && r.id == v.id);
        let title = if is_open { "" } else { found.as_ref().unwrap_or(&space.name) };
        paint::draw_title(&mut c, head, title, p.dark_title, v.buttons.is_some());
        if head.tabs > 0 {
            let tabs = self.layout.tabs(&v.id);
            let names: Vec<_> = tabs.iter().map(|s| (s.name.as_str(), s.id == v.id)).collect();
            paint::draw_tabs(&mut c, head, &names, p.dark_title);
        }
        if let Some(hot) = v.buttons {
            buttons::draw(&mut c, head, Buttons { hot, list: space.list, collapsed: space.collapsed, searching: found.is_some() }, p.dark_title);
        }
        if header {
            return paint::show_top(v.glass, &p.px);
        }
        self.draw_items(&mut c, v, p.dark_title);
        c.resize_highlight(v.lit.0, v.lit.1);
        paint::set_outline(v.glass, &p.rows);
        _ = paint::show(v.glass, r.w, r.h, &p.px);
    }

    /// Redraws one Space, or all of them, after a change of name or look.
    pub fn redraw_spaces(&self, only: Option<&str>) {
        for v in self.views.iter().filter(|v| only.is_none_or(|id| v.id == id)) {
            self.redraw(v.key);
        }
    }

    /// Whether the pointer is in a Space that holds items, with nothing in front of it.
    fn is_inside(&self, key: isize) -> bool {
        let (x, y) = cursor();
        self.shows_items()
            && self.view(key).is_some_and(|v| v.rect.contains(x, y))
            && self.desktop.is_some_and(|d| d.is_exposed(x, y))
    }

    /// Looks whether the pointer left the Spaces that show their buttons. Returns whether there is
    /// something to look for later.
    pub fn check_inside(&mut self) -> bool {
        let shown: Vec<_> = self.views.iter().filter(|v| v.buttons.is_some()).map(|v| v.key).collect();
        for &key in &shown {
            if !self.is_inside(key) && self.drag.is_none() {
                self.leave(key);
            }
        }
        self.shows_items() && self.views.iter().any(|v| v.buttons.is_some())
    }

    /// Lights up what is under the pointer on a header or edge.
    fn hover(&mut self, key: isize) {
        let zone = self.grip_zone(key).map_or(Zone::Inside, |z| z.0);
        let lit = if let Zone::Resize(x, y) = zone { (x, y) } else { (0, 0) };
        let holds = self.shows_items();
        let buttons = match zone {
            Zone::Button(b) => Some(Some(b)),
            Zone::Header => Some(None),
            _ => holds.then_some(None),
        };
        self.point_at(key, lit, buttons);
    }

    fn point_at(&mut self, key: isize, lit: (i32, i32), buttons: Option<Option<Button>>) {
        let Some(v) = self.views.iter_mut().find(|v| v.key == key) else { return };
        if (v.lit, v.buttons) != (lit, buttons) {
            let only_buttons = (v.lit, lit) == ((0, 0), (0, 0));
            let came = v.buttons.is_some() != buttons.is_some();
            (v.lit, v.buttons) = (lit, buttons);
            if only_buttons { self.redraw_header(key) } else { self.redraw(key) }
            if came {
                // Nothing tells when the pointer leaves the part between the items.
                if buttons.is_some() && self.shows_items() {
                    self.start_timer(TIMER_HOT, 100);
                }
            }
        }
    }

    /// The pointer left a header or edge.
    fn leave(&mut self, key: isize) {
        let buttons = self.is_inside(key).then_some(None);
        self.point_at(key, (0, 0), buttons);
    }

    /// The other Spaces on a display, shown or not.
    fn peers(&self, m: &Monitor, except: Option<&str>) -> Vec<Area> {
        let here = self.layout.front_spaces().filter(|s| s.monitor_id == m.id && Some(s.id.as_str()) != except);
        here.map(|s| s.bounds.clamp(m.width(), m.height())).collect()
    }

    fn start_drag(&mut self, key: isize) {
        self.end_rename(true);
        self.close_customize();
        let Some((zone, v)) = self.grip_zone(key) else { return };
        let (start, monitor) = (v.bounds, self.monitor(&v.monitor).cloned());
        if self.layout.space(&v.id).is_some_and(|s| s.locked) {
            return self.come_to_front();
        }
        // The buttons take up most of a narrow header, so dragging them moves the Space too.
        let zone = if let Zone::Button(_) | Zone::Tab(_) = zone { Zone::Header } else { zone };
        if let (true, Some(monitor)) = (zone != Zone::Inside, monitor) {
            self.drag = Some(Drag { key, zone, from: cursor(), monitor, start, to: None });
        }
    }

    fn drag_to(&mut self, now: (i32, i32)) {
        let Some(d) = &self.drag else { return };
        let (key, zone, start, source) = (d.key, d.zone, d.start, d.monitor.clone());
        let (dx, dy) = ((now.0 - d.from.0) as f64 / source.scale, (now.1 - d.from.1) as f64 / source.scale);
        // A click with a slightly shaky hand is not a move.
        if d.to.is_none() && dx.abs().max(dy.abs()) < 4.0 {
            return;
        }
        let from = d.from;
        let last = d.to.as_ref().map_or((source.id.clone(), start), |(m, p)| (m.id.clone(), p.bounds));
        let Some(id) = self.view(key).map(|v| v.id.clone()) else { return };
        let (target, placement) = match zone {
            Zone::Resize(sx, sy) => {
                let peers = self.peers(&source, Some(&id));
                let p = geometry::resize(start, sx, sy, dx, dy, source.width(), source.height(), &peers);
                let p = stop(last.1, p, &self.obstacles(&source));
                // Where it would cover another Space, it stays at the last size that fits.
                if peers.iter().any(|o| p.bounds.intersects(o)) {
                    return;
                }
                (source, p)
            }
            _ => {
                let target = self.monitor_at(now).cloned().unwrap_or_else(|| source.clone());
                let work = source.work.area();
                let raw = geometry::drag(start, work, source.scale, target.scale, point(from), point(now));
                let peers = self.peers(&target, Some(&id));
                let p = geometry::move_to(target.to_local(raw), target.width(), target.height(), &peers);
                let loose = self.obstacles(&target);
                let p = match &last {
                    (m, at) if *m == target.id => stop(*at, p, &loose),
                    // On its way to another display, it waits for a place without loose items.
                    _ if loose.iter().any(|o| p.bounds.intersects(o)) => return,
                    _ => p,
                };
                (target, p)
            }
        };
        let r = Rect::rounded(target.to_pixels(placement.bounds));
        if self.view(key).is_some_and(|v| v.full != r || v.scale != target.scale) {
            self.place(key, r, target.scale);
        }
        self.show_guides(&target, &placement.guides, None);
        if let Some(d) = &mut self.drag {
            d.to = Some((target, placement));
        }
    }

    fn end_drag(&mut self, keep: bool) {
        if self.drag.is_some() {
            self.step(|a| a.finish_drag(keep));
            if keep {
                // The keys, such as Ctrl+Z, go to the desktop now.
                self.come_to_front();
            }
        }
    }

    fn finish_drag(&mut self, keep: bool) {
        let Some(d) = self.drag.take() else { return };
        self.hide_guides();
        // Changes to the desktop during the drag had to wait.
        let Some((m, p)) = d.to else { return self.place_items() };
        let Some(id) = self.view(d.key).map(|v| v.id.clone()) else { return };
        let overlaps = self.peers(&m, Some(&id)).iter().any(|o| p.bounds.intersects(o));
        if !keep || overlaps {
            self.settle(d.key, &d.monitor.id, d.start);
            return self.place_items();
        }
        if let Some(s) = self.layout.space_mut(&id) {
            if d.zone == Zone::Header {
                s.monitor_id = m.id.clone();
                s.return_to = None;
                s.bounds = p.bounds;
            } else {
                s.resize_to(p.bounds);
            }
        }
        self.settle(d.key, &m.id, p.bounds);
        self.keep_loose();
        self.place_items();
        self.save();
    }

    /// Shows lines for what a Space is aligned with. They let clicks through.
    fn show_guides(&mut self, m: &Monitor, guides: &[Guide], owner: Option<HWND>) {
        if self.guides.len() > guides.len() {
            self.guides.drain(guides.len()..).for_each(destroy);
        }
        for (i, g) in guides.iter().enumerate() {
            let hwnd = match self.guides.get(i) {
                Some(h) => *h,
                None => {
                    let extra = if owner.is_some() { WS_EX_TOPMOST } else { WINDOW_EX_STYLE(0) };
                    let Ok(h) = popup(PREVIEW, WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | extra, Rect::new(0, 0, 1, 1), owner) else {
                        return;
                    };
                    self.guides.push(h);
                    h
                }
            };
            let from = m.to_pixels(Area::new(g.x1, g.y1, g.x2 - g.x1, g.y2 - g.y1));
            let half = m.scale.round().max(1.0);
            let line = Rect::rounded(if g.x1 == g.x2 {
                Area::new(from.x.round() - half, from.y, 2.0 * half + 1.0, from.h)
            } else {
                Area::new(from.x, from.y.round() - half, from.w, 2.0 * half + 1.0)
            });
            let (x, y) = (line.x.max(m.work.x), line.y.max(m.work.y));
            let r = Rect::new(x, y, (line.right().min(m.work.right()) - x).max(1), (line.bottom().min(m.work.bottom()) - y).max(1));
            // A dark outline keeps the line visible on a light wallpaper.
            let upright = g.x1 == g.x2;
            let mut px = Vec::with_capacity((r.w * r.h * 4) as usize);
            for i in 0..r.w * r.h {
                let (x, y) = (i % r.w, i / r.w);
                let side = if upright { x == 0 || x == r.w - 1 } else { y == 0 || y == r.h - 1 };
                px.extend_from_slice(&(if side { raster::BASE } else { raster::ACCENT }).to_le_bytes());
            }
            unsafe {
                _ = SetWindowPos(hwnd, None, r.x, r.y, r.w, r.h, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
                _ = paint::show_popup(hwnd, r, &px);
                if let (None, Some(d)) = (owner, self.desktop) {
                    d.put_above(hwnd);
                }
                _ = ShowWindow(hwnd, SW_SHOWNA);
            }
        }
    }

    fn hide_guides(&mut self) {
        self.guides.drain(..).for_each(destroy);
    }

    pub fn start_drawing(&mut self) {
        if self.drawing.is_some() {
            return self.end_drawing(false);
        }
        if self.drag.is_some() || mouse_is_down() {
            return;
        }
        self.end_rename(true);
        self.close_customize();
        if self.layout.off {
            self.turn(true);
        }
        self.refresh();
        if !self.desktop.is_some_and(|d| d.shows_icons()) {
            return self.tray.notify("Show the Windows desktop icons before you create a Space.");
        }
        let Some(monitor) = self.monitor_at(cursor()).or(self.monitors.first()).cloned() else { return };
        let Ok(overlay) = popup(OVERLAY, WS_EX_TOPMOST, monitor.work, None) else { return };
        // Owned by the overlay, so it stays in front of it.
        let extra = WS_EX_TOPMOST | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE;
        let Ok(preview) = popup(PREVIEW, extra, Rect::new(monitor.work.x, monitor.work.y, 1, 1), Some(overlay)) else {
            return destroy(overlay);
        };
        self.drawing = Some(Drawing { overlay, preview, monitor, from: None, placement: None, blocked: false });
        self.draw_overlay();
        unsafe {
            _ = ShowWindow(overlay, SW_SHOW);
            _ = SetForegroundWindow(overlay);
            _ = SetFocus(Some(overlay));
        }
    }

    /// Dims the display a little, and shows a hint at the top.
    fn draw_overlay(&self) {
        let Some(d) = &self.drawing else { return };
        let (r, scale) = (d.monitor.work, d.monitor.scale);
        // Not fully transparent anywhere, because clicks would go through.
        let mut px = [0, 0, 0, 0x22].repeat((r.w * r.h) as usize);
        let mut c = Canvas { px: &mut px, w: r.w, h: r.h, scale };
        let hint = if d.blocked { "Spaces cannot overlap" } else { "Click and drag to create a Space" };
        let width = 360f64.min(d.monitor.width() - 8.0);
        let pill = Area::new((d.monitor.width() - width) / 2.0, 8.0, width, 34.0);
        c.fill_round(raster::with_alpha(raster::BASE, 0xF0), pill, 8.0);
        paint::hint(&mut c, &format!("{hint} · Esc to cancel"), pill);
        _ = paint::show_popup(d.overlay, r, &px);
    }

    fn draw_to(&mut self, now: (i32, i32)) {
        let Some(Drawing { from: Some(from), monitor, overlay, .. }) = &self.drawing else { return };
        let (from, m, overlay) = (*from, monitor.clone(), *overlay);
        let peers = self.peers(&m, None);
        let placement = geometry::selection(m.work.area(), m.scale, point(from), point(now)).map(|raw| {
            let side = |a: i32, b: i32| if b < a { -1 } else { 1 };
            let (sx, sy) = (side(from.0, now.0), side(from.1, now.1));
            geometry::create(m.to_local(raw), sx, sy, m.width(), m.height(), &peers)
        });
        let blocked = placement.as_ref().is_some_and(|p| peers.iter().any(|o| p.bounds.intersects(o)));
        let guides = placement.as_ref().filter(|_| !blocked).map_or(&[][..], |p| &p.guides);
        self.show_guides(&m, guides, Some(overlay));
        let Some(d) = &mut self.drawing else { return };
        if d.placement == placement {
            return;
        }
        let hint_changed = std::mem::replace(&mut d.blocked, blocked) != blocked;
        let show = placement.as_ref().map(|p| Rect::rounded(m.to_pixels(p.bounds)));
        d.placement = placement;
        if let Some(r) = show {
            let (fill, edge) = if blocked { (0x55F87171, 0xFFF87171) } else { (0x55478EDC, raster::ACCENT) };
            let mut px = vec![0; (r.w * r.h * 4) as usize];
            let mut c = Canvas { px: &mut px, w: r.w, h: r.h, scale: m.scale };
            let all = Area::new(0.0, 0.0, r.w as f64 / m.scale, r.h as f64 / m.scale);
            c.fill_round(fill, all, 10.0);
            c.border(edge, all, 10.0, 2.0, None);
            unsafe { _ = SetWindowPos(d.preview, None, r.x, r.y, r.w, r.h, SWP_NOZORDER | SWP_NOACTIVATE) };
            _ = paint::show_popup(d.preview, r, &px);
        }
        unsafe { _ = ShowWindow(d.preview, if show.is_some() { SW_SHOWNA } else { SW_HIDE }) };
        if hint_changed {
            self.draw_overlay();
        }
    }

    fn end_drawing(&mut self, keep: bool) {
        let Some(d) = self.drawing.take() else { return };
        self.hide_guides();
        destroy(d.preview);
        destroy(d.overlay);
        // A stray click does not make a Space.
        let Some(p) = d.placement.filter(|_| keep && !d.blocked) else { return };
        let space = Space {
            monitor_id: d.monitor.id,
            bounds: p.bounds,
            ..Default::default()
        };
        self.add_space(space);
    }

    /// Adds a new Space, and asks for its name. Items in it leave where they were.
    pub fn add_space(&mut self, space: Space) {
        let id = space.id.clone();
        self.step(|a| {
            let is_in = |i: &str| space.items.iter().any(|n| n == i);
            a.layout.take_out(is_in);
            a.layout.loose.retain(|l| !is_in(&l.name));
            a.layout.spaces.push(space);
            a.spaces_shown = true;
            a.save();
            a.sync(false);
            a.place_items();
        });
        if !self.checked {
            self.check_glass();
        }
        self.start_rename(&id);
        self.drawn = Some(id);
    }

    pub fn delete(&mut self, id: &str) {
        self.step(|a| a.remove(id));
        self.come_to_front();
    }

    fn remove(&mut self, id: &str) {
        self.let_go(&[id.to_string()]);
        self.layout.spaces.retain(|s| s.id != id);
        self.save();
        self.sync(false);
        self.place_items();
    }

    pub fn toggle_spaces(&mut self) {
        if self.drag.is_some() {
            return;
        }
        if self.layout.off {
            self.spaces_shown = true;
            return self.turn(true);
        }
        self.end_drawing(false);
        self.end_rename(false);
        self.close_customize();
        self.spaces_shown = !self.spaces_shown;
        self.sync(false);
        self.place_items();
        self.update_settings();
    }

    /// Turns Desk Space on, or off so that Windows shows its own icons. It stays that way after a restart.
    pub fn turn(&mut self, on: bool) {
        if self.layout.off != on || self.drag.is_some() || self.items.is_carrying() {
            return;
        }
        self.end_rename(true);
        self.close_customize();
        self.end_drawing(false);
        self.layout.off = !on;
        if on {
            self.grips_checked = false;
            self.sync(false);
            self.start_items();
        } else {
            self.drop_ideas();
            self.stop_items();
            self.drop_views();
            self.trim_later();
        }
        self.save();
        self.update_settings();
    }

    pub fn tell(&mut self, text: &str) {
        self.tray.notify(text);
    }

    /// Shows only the header of a Space, or all of it again. Its place stays free meanwhile.
    pub fn collapse(&mut self, id: &str) {
        self.end_rename(true);
        self.close_customize();
        self.filter(id, None);
        let Some(s) = self.layout.space_mut(id) else { return };
        s.collapsed = !s.collapsed;
        if let Some((key, monitor, bounds)) = self.views.iter().find(|v| v.id == id).map(|v| (v.key, v.monitor.clone(), v.bounds)) {
            self.settle(key, &monitor, bounds);
            self.cut_grip(key);
        }
        self.come_to_front();
        self.place_items();
        self.save();
    }

    /// Keeps a Space from being moved or resized by hand, or lets go of it.
    fn lock(&mut self, id: &str) {
        let Some(s) = self.layout.space_mut(id) else { return };
        s.locked = !s.locked;
        if let Some(key) = self.views.iter().find(|v| v.id == id).map(|v| v.key) {
            self.cut_grip(key);
        }
        self.save();
    }

    fn sort(&mut self, id: &str, by: Option<Sort>) {
        self.step(|a| {
            if let Some(s) = a.layout.space_mut(id) {
                s.sort = by;
            }
            a.place_items();
        });
        self.save();
        self.check_shown(true);
    }

    /// Opens a box on the header to look for items in a Space, or shows all of them again.
    fn search(&mut self, id: &str) {
        let is_open = self.rename.as_ref().is_some_and(|r| r.search);
        if is_open || self.views.iter().any(|v| v.id == id && v.filter.is_some()) {
            self.end_rename(false);
            return self.filter(id, None);
        }
        self.open_box(id, Typed::Search);
    }

    pub fn is_renaming(&self) -> bool {
        self.rename.as_ref().is_some_and(|r| !r.search && !r.link)
    }

    fn start_rename(&mut self, id: &str) {
        self.open_box(id, Typed::Name);
    }

    /// Opens the box on the header.
    fn open_box(&mut self, id: &str, typed: Typed) {
        let (search, link) = (typed == Typed::Search, typed == Typed::Link);
        self.end_rename(true);
        self.close_customize();
        let Some((r, _, scale)) = self.view_place(id) else { return };
        let (Some(space), Some(v)) = (self.layout.space(id), self.views.iter().find(|v| v.id == id)) else { return };
        let name = if search || link { "" } else { &space.name };
        let px = |v: f64| (v * scale).round() as i32;
        let head = self.header(v);
        let title = glass::name_area(&head, r.w as f64 / scale, r.h as f64 / scale, search);
        let height = head.text + 10.0;
        // The box may be wider than a very narrow Space.
        let (pad, w, h, line) = (px(3.0), px(title.w.max(100.0)), px(height), px(head.text * 1.36));
        let area = Rect::new(r.x + px(title.x) - pad, r.y + px((head.height - height) / 2.0), w + 2 * pad, h);
        // Its text is right where the header shows it.
        let Some((frame, edit)) = text_box(name, area, Rect::new(pad, (h - line) / 2, w, line), head.text, scale, 0) else { return };
        let field = edit.hwnd;
        if search || link {
            let hint = if link { w!("Address, such as example.com") } else { w!("Search") };
            unsafe { SendMessageW(field, EM_SETCUEBANNER, Some(WPARAM(1)), Some(LPARAM(hint.0 as isize))) };
        }
        self.rename = Some(Rename { id: id.into(), file: None, search, link, frame, edit });
        if search {
            self.redraw_spaces(Some(id));
        }
        show_box(frame, field);
    }

    /// Opens the box for a new name of a file.
    pub fn open_file_box(&mut self, file: Found, name: &str, area: Rect, scale: f64, centered: bool) {
        self.end_rename(true);
        self.close_customize();
        let (pad, line) = ((3.0 * scale).round() as i32, (FILE_TEXT * 1.36 * scale).round() as i32);
        let inner = Rect::new(pad, (area.h - line) / 2, area.w - 2 * pad, line);
        let Some((frame, edit)) = text_box(name, area, inner, FILE_TEXT, scale, if centered { ES_CENTER } else { 0 }) else { return };
        let field = edit.hwnd;
        outside::limit(field, &file.pidl);
        if !self.layout.source(&file.name).is_some_and(|s| s.folder) {
            // Without the extension, like Explorer.
            let end = name.rfind('.').filter(|i| *i > 0).unwrap_or(name.len());
            let end = name[..end].encode_utf16().count();
            unsafe { SendMessageW(field, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(end as isize))) };
        }
        self.rename = Some(Rename { id: String::new(), file: Some((file, name.into())), search: false, link: false, frame, edit });
        show_box(frame, field);
    }

    pub fn take_new_name(&mut self) -> Option<(Found, String)> {
        self.new_name.take()
    }

    pub fn end_rename(&mut self, keep: bool) {
        let Some(e) = self.rename.take() else { return };
        let name = e.edit.text().trim().to_string();
        if let Some((file, before)) = e.file {
            destroy(e.frame);
            if keep && !name.is_empty() && name != before {
                self.new_name = Some((file, name));
                // Windows can ask something, which needs the app free.
                post(WM_NEW_NAME, self.controller);
            }
            return;
        }
        if e.link {
            destroy(e.frame);
            if keep && !name.is_empty() {
                self.add_link(&e.id, &name);
            }
            return;
        }
        if e.search {
            if !keep {
                self.filter(&e.id, None);
            }
            self.redraw_spaces(Some(&e.id));
        }
        let before = State::of(&self.layout);
        let drawn = self.drawn.take().is_some_and(|id| id == e.id);
        let renamed = match self.layout.space_mut(&e.id) {
            Some(s) if keep && !e.search && !name.is_empty() && s.name != name => {
                s.name = name;
                true
            }
            _ => false,
        };
        if renamed {
            // The new name is on the screen before the box goes away, or the old one would flash.
            self.redraw_spaces(Some(&e.id));
            unsafe {
                _ = GdiFlush();
                _ = DwmFlush();
            }
        }
        destroy(e.frame);
        if renamed {
            if drawn {
                self.history.extend(&self.layout);
            } else {
                self.history.note(before, &self.layout);
            }
            // Last, because writing to the disk can take a while.
            self.save();
        }
    }

    /// Shows what was found, while it is typed.
    fn search_changed(&mut self, edit: isize) {
        let Some(e) = self.rename.as_ref().filter(|e| e.search && e.edit.hwnd.0 as isize == edit) else { return };
        let (id, text) = (e.id.clone(), e.edit.text().trim().to_string());
        self.filter(&id, Some(text).filter(|t| !t.is_empty()));
    }

    /// Reads the "Start with Windows" setting, after changing it if asked. Otherwise it only follows an
    /// update of the app.
    pub fn update_startup(&mut self, change: Option<bool>) {
        if self.startup_worker.is_some() {
            self.startup_next = change.or(self.startup_next);
            return;
        }
        let controller = self.controller.0 as isize;
        self.startup_worker = Some(std::thread::spawn(move || {
            let changed = match change {
                Some(on) => startup::set(on).map_err(|e| e.message()),
                None => {
                    startup::follow_update().unwrap_or_else(|e| log::add(&format!("Startup update: {e}")));
                    Ok(())
                }
            };
            let state = startup::read().map_err(|e| log::add(&format!("Startup setting: {e}"))).ok();
            let result = Box::into_raw(Box::new((changed, state)));
            unsafe {
                if PostMessageW(Some(HWND(controller as _)), WM_STARTUP_READ, WPARAM(0), LPARAM(result as isize)).is_err() {
                    drop(Box::from_raw(result));
                }
            }
        }));
    }

    fn startup_read(&mut self, (changed, state): StartupResult) {
        self.startup_worker = None;
        self.startup = state;
        if let Some(change) = self.startup_next.take() {
            self.update_startup(Some(change));
        }
        if let Err(e) = changed {
            log::add(&format!("Startup change: {e}"));
            self.tray.notify(&format!("Start with Windows could not be changed. {e}"));
        }
        self.update_settings();
    }

    pub fn delete_all(&mut self) {
        self.step(App::remove_all);
    }

    fn remove_all(&mut self) {
        self.let_go(&self.layout.spaces.iter().map(|s| s.id.clone()).collect::<Vec<_>>());
        self.layout.spaces.clear();
        self.save();
        self.sync(false);
        self.place_items();
    }

    /// The files for web links that were added here.
    pub fn links_folder(&self) -> std::path::PathBuf {
        self.store.folder.join("Links")
    }

    pub fn open_folder(&self) {
        unsafe {
            _ = std::fs::create_dir_all(&self.store.folder);
            let folder = HSTRING::from(self.store.folder.as_path());
            ShellExecuteW(None, w!("open"), &folder, None, None, SW_SHOWNORMAL);
        }
    }

    fn exit(&mut self) {
        self.end_rename(true);
        self.close_customize();
        self.close_settings();
        self.end_drawing(false);
        self.stop_items();
        self.drop_views();
        // A change to the startup setting is finished first.
        if let Some(w) = self.startup_worker.take() {
            _ = w.join();
        }
        self.tray.remove();
        unsafe { PostQuitMessage(0) };
    }

    /// The button or tab under the pointer.
    fn button_at(&self, key: isize) -> Option<Zone> {
        self.grip_zone(key).map(|z| z.0).filter(|z| matches!(z, Zone::Button(_) | Zone::Tab(_)))
    }

    fn grip_zone(&self, key: isize) -> Option<(Zone, &View)> {
        let v = self.view(key)?;
        let (x, y) = cursor();
        let dip = |v: i32, scale: f64| v as f64 / scale;
        let zone = geometry::zone_at(
            &self.header(v),
            dip(v.rect.w, v.scale),
            dip(v.rect.h, v.scale),
            dip(x - v.rect.x, v.scale),
            dip(y - v.rect.y, v.scale),
        );
        Some((zone, v))
    }
}

/// Lets loose items stop a Space on its way to a new place or size.
fn stop(from: Area, p: Placement, loose: &[Area]) -> Placement {
    let bounds = geometry::stop_at(from, p.bounds, loose);
    if bounds == p.bounds { p } else { Placement { bounds, guides: Vec::new() } }
}

type StartupResult = (std::result::Result<(), String>, Option<startup::State>);

fn popup(class: PCWSTR, extra: WINDOW_EX_STYLE, r: Rect, owner: Option<HWND>) -> Result<HWND> {
    let style = WS_EX_LAYERED | WS_EX_TOOLWINDOW | extra;
    unsafe { CreateWindowExW(style, class, None, WS_POPUP, r.x, r.y, r.w, r.h, owner, None, Some(instance()), None) }
}

/// Asks for WM_MOUSELEAVE when the pointer leaves a window.
pub fn track_leave(hwnd: HWND) {
    let mut t = TRACKMOUSEEVENT {
        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE,
        hwndTrack: hwnd,
        dwHoverTime: 0,
    };
    unsafe { _ = TrackMouseEvent(&mut t) };
}

/// Deletes a Space if the answer is yes. The app must not be borrowed, because messages keep
/// arriving while the question is open.
fn ask_to_delete(id: &str) {
    let name = with(|a| {
        let s = a.layout.space(id).filter(|_| !a.asking)?;
        let refers = s.items.iter().any(|i| a.items.is_outside(i));
        let name = s.name.clone();
        a.asking = true;
        Some((name, refers))
    });
    let Some(Some((name, refers))) = name else { return };
    let more = if refers { " Those from other folders are only taken off the desktop." } else { "" };
    let text = HSTRING::from(format!("Delete the Space \u{201C}{name}\u{201D}? Its icons and files stay where they are.{more}"));
    let style = MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2 | MB_SETFOREGROUND;
    let yes = unsafe { MessageBoxW(None, &text, w!("Desk Space"), style) } == IDYES;
    with(|a| {
        a.asking = false;
        if yes {
            a.delete(id);
        }
    });
}

/// Shows the menu of the icon at a point. The app must not be borrowed, because messages keep arriving
/// while the menu is open.
unsafe fn show_tray_menu(owner: HWND, (x, y): (i32, i32)) {
    let about = with(|a| {
        let idle = a.drag.is_none() && !a.is_drawing();
        idle.then(|| (a.layout.off, a.spaces_shown, !a.layout.spaces.is_empty(), a.has_selection(), profiles::menu(&a.layout)))
    });
    let Some((off, shown, any, selection, profiles)) = about.flatten() else { return };
    let Ok(menu) = CreatePopupMenu() else { return };
    _ = AppendMenuW(menu, MF_STRING, CMD_NEW, w!("New Space\tCtrl+Alt+N"));
    if selection {
        _ = AppendMenuW(menu, MF_STRING, CMD_COLLECT, w!("New Space from selection\tCtrl+G"));
    }
    if !off {
        _ = AppendMenuW(menu, MF_STRING, CMD_FIND, w!("Search all items\tCtrl+Alt+F"));
    }
    if any && !off {
        _ = AppendMenuW(menu, MF_STRING, CMD_HIDE, if shown { w!("Hide Spaces\tCtrl+Alt+H") } else { w!("Show Spaces\tCtrl+Alt+H") });
    }
    if let Ok(profiles) = profiles.as_ref().map(|m| m.0) {
        if off {
            _ = DestroyMenu(HMENU(profiles));
        } else {
            _ = AppendMenuW(menu, MF_POPUP, profiles as usize, w!("Profile\tCtrl+Alt+P"));
        }
    }
    if any && !off {
        _ = AppendMenuW(menu, MF_STRING, CMD_SUGGEST, w!("Suggest places for loose items"));
    }
    _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
    _ = AppendMenuW(menu, MF_STRING, CMD_POWER, if off { w!("Turn on Desk Space") } else { w!("Turn off, show Windows' icons") });
    _ = AppendMenuW(menu, MF_STRING, CMD_SETTINGS, w!("Settings"));
    _ = AppendMenuW(menu, MF_STRING, CMD_EXIT, w!("Exit"));
    // Without this, the menu would stay open after a click elsewhere.
    _ = SetForegroundWindow(owner);
    let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, x, y, None, owner, None);
    _ = PostMessageW(Some(owner), WM_NULL, WPARAM(0), LPARAM(0));
    _ = DestroyMenu(menu);
    match cmd.0 as usize {
        CMD_SETTINGS => _ = with(App::open_settings),
        CMD_EXIT => close(owner),
        CMD_NEW => _ = with(App::start_drawing),
        CMD_COLLECT => _ = with(App::collect),
        CMD_SUGGEST => _ = with(App::review_items),
        CMD_FIND => _ = with(App::open_finder),
        CMD_HIDE => _ = with(App::toggle_spaces),
        CMD_POWER => _ = with(|a| a.turn(a.layout.off)),
        c => profiles::chosen(c)
    }
}

/// Shows the menu of a Space at the pointer. The app must not be borrowed, because messages keep arriving
/// while it is open.
unsafe fn show_space_menu(owner: HWND, key: isize) {
    let about = with(|a| {
        if a.drag.is_some() || a.is_drawing() || a.asking {
            return None;
        }
        a.end_rename(true);
        a.close_customize();
        let s = a.layout.space(&a.view(key)?.id)?;
        Some((s.id.clone(), s.collapsed, s.locked, s.sort, s.rules.as_ref().is_some_and(|r| r.on), s.shows.clone(), profiles::can_hide(&a.layout), a.can_show_also(&s.id), tabs::menu(&a.layout, &s.id).map(|m| m.0)))
    });
    let Some((id, collapsed, locked, sort, has_rules, shown, can_hide, also, tabs)) = about.flatten() else { return };
    let (Ok(menu), Ok(sorts), Ok(shows)) = (CreatePopupMenu(), CreatePopupMenu(), shows::menu(shown.as_ref())) else { return };
    let checked = |on: bool| if on { MF_CHECKED } else { MENU_ITEM_FLAGS(0) };
    for (i, (by, name)) in SORTS.into_iter().enumerate() {
        _ = AppendMenuW(sorts, MF_STRING, CMD_SORT + i, name);
        if by == sort {
            _ = CheckMenuRadioItem(sorts, 0, i as u32, i as u32, MF_BYPOSITION.0);
        }
    }
    _ = AppendMenuW(menu, MF_STRING, CMD_COLLAPSE, if collapsed { w!("Expand") } else { w!("Collapse") });
    _ = AppendMenuW(menu, MF_STRING | checked(locked), CMD_LOCK, w!("Lock position and size"));
    _ = AppendMenuW(menu, MF_POPUP, sorts.0 as usize, w!("Sort by"));
    _ = AppendMenuW(menu, MF_POPUP, shows.0 as usize, w!("Show"));
    _ = AppendMenuW(menu, MF_STRING | checked(has_rules), CMD_RULES, w!("Rules..."));
    _ = AppendMenuW(menu, MF_STRING, CMD_LINK, w!("Add web link..."));
    if also {
        _ = AppendMenuW(menu, MF_STRING, CMD_ALSO, w!("Also show the selected items here"));
    }
    if let Some(tabs) = tabs {
        _ = AppendMenuW(menu, MF_POPUP, tabs as usize, w!("Tabs"));
    }
    _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
    _ = AppendMenuW(menu, MF_STRING, CMD_RENAME, w!("Rename"));
    _ = AppendMenuW(menu, MF_STRING, CMD_EDIT, w!("Customize"));
    if can_hide {
        _ = AppendMenuW(menu, MF_STRING, CMD_LEAVE, w!("Hide in this profile"));
    }
    _ = AppendMenuW(menu, MF_STRING, CMD_DELETE, w!("Delete Space"));
    let chosen = outside::track(owner, menu);
    _ = DestroyMenu(menu);
    with(|a| a.come_to_front());
    match chosen {
        CMD_COLLAPSE => _ = with(|a| a.collapse(&id)),
        CMD_LOCK => _ = with(|a| a.lock(&id)),
        CMD_RENAME => _ = with(|a| a.start_rename(&id)),
        CMD_EDIT => _ = with(|a| a.open_customize(&id)),
        CMD_LINK => _ = with(|a| {
            if a.layout.space(&id).is_some_and(|s| s.collapsed) {
                a.collapse(&id);
            }
            a.open_box(&id, Typed::Link);
        }),
        CMD_RULES => _ = with(|a| a.open_rules(&id, Vec::new())),
        CMD_ALSO => _ = with(|a| a.show_selected_also(&id)),
        CMD_LEAVE => _ = with(|a| a.hide_in_profile(&id)),
        CMD_DELETE => ask_to_delete(&id),
        c => {
            if let Some((by, _)) = c.checked_sub(CMD_SORT).and_then(|i| SORTS.get(i)) {
                with(|a| a.sort(&id, *by));
            } else if with(|a| tabs::chosen(a, &id, c)) != Some(true) {
                shows::chosen(owner, &id, c);
            }
        }
    }
}

unsafe extern "system" fn controller_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if let Some(done) = outside::menu_message(msg, wp, lp) {
        return done;
    }
    let about = |h: Option<HWND>| h.is_some_and(|h| h.0 as isize == lp.0);
    match msg {
        WM_HOTKEY => _ = with(|a| match wp.0 as i32 {
            HOTKEY_NEW => a.start_drawing(),
            HOTKEY_FIND => a.open_finder(),
            // A menu can't open while the app is in use.
            HOTKEY_PROFILE => post(WM_PROFILE_MENU, a.controller),
            _ => a.toggle_spaces(),
        }),
        WM_TIMER => match wp.0 {
            TIMER_TICK => _ = with(App::tick),
            TIMER_CARRY => _ = with(App::watch_carry),
            TIMER_MENU => _ = with(App::watch_menu),
            TIMER_CARD => _ = with(App::card_timed_out),
            TIMER_NAME => _ = with(App::follow_name_box),
            TIMER_HOT => _ = with(App::check_hover),
            TIMER_RENAME => _ = with(App::rename_clicked),
            TIMER_LEFT => _ = with(App::show_left),
            TIMER_KEYS => _ = with(App::take_keys_back),
            TIMER_READ => _ = with(App::read_changes),
            TIMER_LOOK => _ = with(App::look_now),
            TIMER_GLASS => _ = with(|a| a.drop_glass()),
            TIMER_REFRESH => {
                _ = KillTimer(Some(hwnd), TIMER_REFRESH);
                with(App::refresh);
            }
            TIMER_CLOSE => {
                _ = KillTimer(Some(hwnd), TIMER_CLOSE);
                close(hwnd);
            }
            TIMER_TRAY => {
                _ = KillTimer(Some(hwnd), TIMER_TRAY);
                with(|a| a.tray.add());
            }
            _ => {
                // Hands memory back that was only needed for drawing.
                _ = KillTimer(Some(hwnd), TIMER_TRIM);
                _ = K32EmptyWorkingSet(GetCurrentProcess());
            }
        },
        // Several of these arrive for one change, so the update waits until they stop.
        WM_DISPLAYCHANGE => {
            with(|a| {
                a.end_drawing(false);
                a.end_drag(false);
                a.end_carry(false);
                a.end_rename(true);
                a.close_customize();
            });
            SetTimer(Some(hwnd), TIMER_REFRESH, 300, None);
        }
        WM_SETTINGCHANGE => _ = SetTimer(Some(hwnd), TIMER_REFRESH, 300, None),
        WM_TRAY => match lp.0 as u32 & 0xffff {
            WM_CONTEXTMENU => show_tray_menu(hwnd, (wp.0 as i16 as i32, (wp.0 >> 16) as i16 as i32)),
            // The last one is sent for Enter or Space on the icon.
            WM_LBUTTONDBLCLK | NIN_KEYSELECT => _ = with(App::open_settings),
            _ => {}
        },
        WM_TRAY_ADDED => _ = with(|a| a.tray.finished(wp.0 != 0)),
        WM_DRAW => _ = with(App::start_drawing),
        WM_SHOW_SETTINGS => _ = with(App::open_settings),
        WM_PICTURES => {
            let loaded = *Box::from_raw(lp.0 as *mut Loaded);
            with(|a| a.pictures_loaded(loaded));
        }
        WM_ITEMS_CHANGED | WM_NEAR_CHANGED => items::note_change(hwnd, msg, wp, lp),
        WM_STARTUP_READ => {
            let result = *Box::from_raw(lp.0 as *mut StartupResult);
            with(|a| a.startup_read(result));
        }
        // Another program asks the app to close. Without this, only this window would go away.
        WM_CLOSE => close(hwnd),
        WM_END_RENAME => _ = with(|a| {
            if about(a.rename.as_ref().map(|r| r.edit.hwnd)) {
                a.end_rename(true);
            }
        }),
        WM_END_DRAWING => _ = with(|a| {
            if about(a.drawing.as_ref().map(|d| d.overlay)) {
                a.end_drawing(false);
            }
        }),
        WM_END_HEX => _ = with(|a| a.hex_lost_focus(lp.0)),
        WM_DROP => drops::drop_noted(),
        WM_FOUND => {
            let looked = *Box::from_raw(lp.0 as *mut Vec<outside::Answer>);
            with(|a| a.found(looked));
        }
        WM_FILE_MENU => outside::show_menu(hwnd),
        WM_SPACE_MENU => show_space_menu(hwnd, lp.0),
        WM_NEW_NAME => outside::rename(hwnd),
        WM_STRAY => outside::ask_about_desktop(hwnd),
        WM_CLOSE_FINDER => _ = with(|a| a.finder_left(lp.0)),
        WM_FACTS => {
            let facts = *Box::from_raw(lp.0 as *mut Vec<deskspace_core::rules::Facts>);
            with(|a| a.facts_read(wp.0, facts));
        }
        WM_SHOWN => {
            let read = *Box::from_raw(lp.0 as *mut shows::Answer);
            with(|a| a.shown_read(read));
        }
        WM_INTO_FOLDER => shows::ask_where(hwnd),
        WM_CLOSE_PROFILES => _ = with(App::close_profiles),
        WM_PROFILE_MENU => profiles::show_menu(hwnd),
        WM_CLOSE_RULES => _ = with(App::close_rules),
        WM_CLOSE_SETTINGS => _ = with(App::close_settings),
        WM_CLOSE_PANEL => _ = with(|a| a.panel_lost_focus(lp.0)),
        m if m == TASKBAR_CREATED.with(|t| *t) => {
            with(|a| a.tray.add());
            SetTimer(Some(hwnd), TIMER_REFRESH, 300, None);
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

/// Exits, but not in the middle of a drag, or while the app is in use.
unsafe fn close(controller: HWND) {
    if with(|a| a.items.is_carrying()) == Some(false) {
        with(App::exit);
    } else {
        SetTimer(Some(controller), TIMER_CLOSE, 100, None);
    }
}

const NIN_KEYSELECT: u32 = NIN_SELECT | 1;

unsafe extern "system" fn panel_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => paint::paint_window(hwnd),
        WM_ERASEBKGND => return LRESULT(1),
        WM_NCDESTROY => {
            paint::forget(hwnd);
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

unsafe extern "system" fn preview_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    DefWindowProcW(hwnd, msg, wp, lp)
}

/// Creates a hidden window on the desktop.
pub fn child(class: PCWSTR, parent: HWND, layered: bool) -> Result<HWND> {
    // Without this, the desktop doesn't draw behind it, and old pictures of the icons stay there.
    let clear = if class == FLOOR { WS_EX_TRANSPARENT } else { WINDOW_EX_STYLE(0) };
    unsafe {
        CreateWindowExW(
            WS_EX_NOPARENTNOTIFY | if layered { WS_EX_LAYERED } else { clear },
            class,
            None,
            WS_CHILD | WS_CLIPSIBLINGS,
            0, 0, 1, 1,
            Some(parent),
            None,
            Some(instance()),
            None,
        )
    }
}

fn set_alpha(hwnd: HWND, alpha: u8) {
    unsafe {
        if GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_LAYERED.0 != 0 {
            _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), alpha, LWA_ALPHA);
        }
    }
}

pub fn mouse_is_down() -> bool {
    [VK_LBUTTON, VK_RBUTTON].iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0)
}

/// Shows panels together, with their picture already in them. A layered window starts out black and
/// Windows shows it like that until it is painted, so it stays transparent up to then.
fn reveal(panels: &[HWND]) {
    if panels.is_empty() {
        return;
    }
    for &hwnd in panels {
        set_alpha(hwnd, 0);
        unsafe {
            _ = ShowWindow(hwnd, SW_SHOWNA);
            _ = RedrawWindow(Some(hwnd), None, None, RDW_INVALIDATE | RDW_UPDATENOW);
        }
    }
    unsafe {
        _ = GdiFlush();
        _ = DwmFlush();
    }
    panels.iter().for_each(|&hwnd| set_alpha(hwnd, 255));
}

/// Compares the screen with the glass hidden and shown.
fn is_visible(glass: HWND, r: Rect, points: &[(i32, i32)]) -> Result<bool> {
    let settle = || unsafe {
        _ = DwmFlush();
        std::thread::sleep(std::time::Duration::from_millis(80));
        _ = DwmFlush();
    };
    unsafe { _ = ShowWindow(glass, SW_HIDE) };
    settle();
    let without = paint::screen_colors(r, points)?;
    reveal(&[glass]);
    settle();
    let with = paint::screen_colors(r, points)?;
    let wanted = paint::window_colors(glass, points);
    let gap = |a: &[[u8; 3]], b: &[[u8; 3]]| -> u32 {
        a.iter().flatten().zip(b.iter().flatten()).map(|(a, b)| a.abs_diff(*b) as u32).sum()
    };
    let (to_glass, to_bare, expected) = (gap(&with, &wanted), gap(&with, &without), gap(&without, &wanted));
    log::add(&format!("points {}: to glass {to_glass}, to bare desktop {to_bare}, expected change {expected}", points.len()));
    // On a wallpaper that looks just like the glass there is nothing to tell apart.
    Ok(to_glass < to_bare || expected < points.len() as u32 * 6)
}

/// Moves what is dragged on the desktop. Windows takes over when it leaves for another app.
fn carry(hwnd: HWND) {
    with(|a| a.carry_to(cursor()));
    if with(|a| a.is_out()) == Some(true) {
        drops::drag_out(hwnd);
    }
}

/// Handles the mouse on a desktop item. `find` tells which one is under the pointer. Returns false
/// for what doesn't concern items.
unsafe fn item_mouse(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, find: impl Fn(&App) -> Option<String>) -> bool {
    let carrying = with(|a| a.items.is_carrying()).unwrap_or(false);
    let item = || with(|a| find(a)).flatten();
    match msg {
        // With Ctrl or Shift, a second click only selects.
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK if msg == WM_LBUTTONDOWN || modifiers(wp) != (false, false) => {
            let Some(name) = item() else { return false };
            let (ctrl, shift) = modifiers(wp);
            with(|a| a.press_item(name, ctrl, shift));
            SetCapture(hwnd);
        }
        WM_MOUSEMOVE if carrying => {
            // The button can come up somewhere we could not see it.
            if wp.0 & 1 != 0 { carry(hwnd) } else { _ = with(|a| a.end_carry(true)) };
        }
        WM_LBUTTONUP if carrying => {
            // It can come up over another app before the pointer was seen there.
            carry(hwnd);
            with(|a| a.end_carry(true));
            _ = ReleaseCapture();
        }
        WM_CAPTURECHANGED if carrying && lp.0 != hwnd.0 as isize => _ = with(|a| a.end_carry(false)),
        WM_LBUTTONDBLCLK => {
            let Some(name) = item() else { return false };
            with(|a| a.open_item(&name));
        }
        // A quick second press counts as a double-click.
        WM_RBUTTONDOWN | WM_RBUTTONDBLCLK if !carrying => {
            let Some(name) = item() else { return false };
            // To learn of a release elsewhere.
            SetCapture(hwnd);
            with(|a| a.press_for_menu(name));
        }
        WM_RBUTTONUP if !carrying => {
            // The press can go to a menu that is still open, and only close it.
            if with(|a| a.items.is_pressed_for_menu()) != Some(true) {
                let Some(name) = item() else { return false };
                with(|a| a.press_for_menu(name));
            }
            let p = cursor();
            let over = item().filter(|_| WindowFromPoint(POINT { x: p.0, y: p.1 }) == hwnd);
            with(|a| a.release_for_menu(over));
            _ = ReleaseCapture();
        }
        WM_CAPTURECHANGED if lp.0 != hwnd.0 as isize => {
            with(|a| a.release_for_menu(None));
            return false;
        }
        _ => return false,
    }
    true
}

unsafe extern "system" fn item_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if item_mouse(hwnd, msg, wp, lp, |a| a.item_in(hwnd)) {
        return LRESULT(0);
    }
    match msg {
        WM_MOUSEMOVE => {
            track_leave(hwnd);
            with(|a| a.hover_item(a.item_in(hwnd)));
        }
        WM_MOUSELEAVE => _ = with(|a| {
            if !a.items.is_carrying() {
                a.hover_item(None);
            }
        }),
        WM_MOUSEWHEEL if turn_wheel(wp) => {}
        // A drag that was called off still has the mouse.
        WM_LBUTTONUP => _ = ReleaseCapture(),
        // Ends here. By default it would go on to the desktop and open the menu of Windows.
        WM_RBUTTONUP => {}
        WM_DESTROY => drops::refuse_files(hwnd),
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

unsafe extern "system" fn grip_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let key = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
    if item_mouse(hwnd, msg, wp, lp, |a| a.item_at(key, cursor())) {
        return LRESULT(0);
    }
    match msg {
        WM_MOUSEWHEEL if turn_wheel(wp) => {}
        WM_SETCURSOR => {
            let shape = match with(|a| a.grip_zone(key).map(|z| z.0)).flatten() {
                Some(Zone::Resize(0, _)) => IDC_SIZENS,
                Some(Zone::Resize(_, 0)) => IDC_SIZEWE,
                Some(Zone::Resize(x, y)) if x == y => IDC_SIZENWSE,
                Some(Zone::Resize(..)) => IDC_SIZENESW,
                Some(Zone::Header) if !with(|a| a.is_locked(key)).unwrap_or(false) => IDC_SIZEALL,
                _ => IDC_ARROW,
            };
            SetCursor(LoadCursorW(None, shape).ok());
            return LRESULT(1);
        }
        WM_LBUTTONDOWN => {
            with(|a| {
                a.pressed = a.button_at(key).map(|b| (key, b));
                a.start_drag(key);
            });
            SetCapture(hwnd);
        }
        WM_MOUSEMOVE => {
            if wp.0 & 1 != 0 {
                with(|a| a.drag_to(cursor()));
                return LRESULT(0);
            }
            track_leave(hwnd);
            with(|a| {
                // The button came up somewhere we could not see it.
                a.end_drag(true);
                a.hover(key);
                a.hover_item(a.item_at(key, cursor()));
            });
        }
        WM_MOUSELEAVE => _ = with(|a| {
            if a.drag.is_none() && !a.items.is_carrying() {
                a.leave(key);
                a.hover_item(None);
            }
        }),
        WM_LBUTTONUP => {
            let clicked = with(|a| {
                a.drag_to(cursor());
                if a.drag.as_ref().is_some_and(|d| d.to.is_some()) {
                    a.pressed = None;
                }
                a.end_drag(true);
                let pressed = a.pressed.take();
                let button = a.button_at(key).filter(|b| pressed == Some((key, *b)))?;
                Some(match button {
                    Zone::Tab(n) => (None, a.tab(key, n)?),
                    Zone::Button(b) => (Some(b), a.view(key)?.id.clone()),
                    _ => return None,
                })
            });
            _ = ReleaseCapture();
            match clicked.flatten() {
                Some((None, id)) => _ = with(|a| {
                    a.bring(&id);
                    a.come_to_front();
                }),
                Some((Some(Button::Collapse), id)) => _ = with(|a| a.collapse(&id)),
                Some((Some(Button::Edit), id)) => _ = with(|a| a.open_customize(&id)),
                Some((Some(Button::Delete), id)) => ask_to_delete(&id),
                Some((Some(Button::Search), id)) => _ = with(|a| a.search(&id)),
                Some((Some(Button::View), id)) => _ = with(|a| a.change_view(&id)),
                None => {}
            }
        }
        // Something else took the mouse, so the drag is called off.
        WM_CAPTURECHANGED if lp.0 != hwnd.0 as isize => _ = with(|a| {
            a.end_drag(false);
            a.leave(key);
        }),
        WM_LBUTTONDBLCLK => {
            let id = with(|a| a.grip_zone(key).filter(|z| matches!(z.0, Zone::Header | Zone::Tab(_))).map(|z| z.1.id.clone())).flatten();
            if let Some(id) = id {
                with(|a| a.start_rename(&id));
            }
        }
        WM_RBUTTONUP => {
            if with(|a| a.drag.is_none() && !a.items.is_carrying()) == Some(true) {
                with(|a| {
                    // The menu is about the tab under the pointer.
                    if let Some(id) = a.button_at(key).and_then(|z| if let Zone::Tab(n) = z { a.tab(key, n) } else { None }) {
                        a.bring(&id);
                    }
                });
                _ = PostMessageW(with(|a| a.controller), WM_SPACE_MENU, WPARAM(0), LPARAM(key));
            }
        }
        WM_DESTROY => drops::refuse_files(hwnd),
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

/// Takes the mouse on the empty desktop while DeskSpace draws the items, also between those in a Space,
/// and the keys while the desktop is in front.
unsafe extern "system" fn floor_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let carrying = with(|a| a.items.is_carrying()).unwrap_or(false);
    match msg {
        WM_LBUTTONDOWN => {
            let (ctrl, shift) = modifiers(wp);
            with(|a| a.press_floor(ctrl, shift));
            SetCapture(hwnd);
        }
        WM_MOUSEMOVE if carrying => {
            // The button can come up somewhere we could not see it.
            if wp.0 & 1 != 0 { carry(hwnd) } else { _ = with(|a| a.end_carry(true)) };
        }
        WM_MOUSEMOVE => _ = with(|a| {
            a.hover_item(None);
            let (x, y) = cursor();
            if let Some(key) = a.views.iter().find(|v| v.rect.contains(x, y)).map(|v| v.key) {
                a.hover(key);
            }
        }),
        WM_LBUTTONUP => {
            if carrying {
                carry(hwnd);
                with(|a| a.end_carry(true));
            }
            _ = ReleaseCapture();
        }
        WM_CAPTURECHANGED if carrying && lp.0 != hwnd.0 as isize => _ = with(|a| a.end_carry(true)),
        WM_RBUTTONDOWN if !carrying => _ = with(App::press_floor_for_menu),
        WM_RBUTTONUP => {
            if !carrying {
                with(App::open_floor_menu);
            }
        }
        WM_MOUSEWHEEL if turn_wheel(wp) => {}
        WM_KEYDOWN | WM_SYSKEYDOWN if with(|a| a.press_key(msg, wp, lp)) == Some(true) => {}
        WM_DESTROY => drops::refuse_files(hwnd),
        // It draws nothing, so what is behind it stays.
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => _ = ValidateRect(Some(hwnd), None),
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

/// Scrolls the Space under the pointer. With Ctrl, Windows changes the size of the icons.
fn turn_wheel(wp: WPARAM) -> bool {
    !modifiers(wp).0 && with(|a| a.turn_wheel((wp.0 >> 16) as i16 as i32)) == Some(true)
}

/// Whether Ctrl and Shift were held for a message of the mouse.
fn modifiers(wp: WPARAM) -> (bool, bool) {
    (wp.0 as u32 & MK_CONTROL.0 != 0, wp.0 as u32 & MK_SHIFT.0 != 0)
}

unsafe extern "system" fn overlay_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_LBUTTONDOWN => {
            with(|a| {
                if let Some(d) = &mut a.drawing {
                    d.from = Some(cursor());
                }
            });
            SetCapture(hwnd);
        }
        WM_MOUSEMOVE => _ = with(|a| a.draw_to(cursor())),
        WM_LBUTTONUP => _ = with(|a| {
            a.draw_to(cursor());
            a.end_drawing(true);
        }),
        WM_RBUTTONUP => _ = with(|a| a.end_drawing(false)),
        // The second one arrives while Alt is still held.
        WM_KEYDOWN | WM_SYSKEYDOWN if wp.0 == VK_ESCAPE.0 as usize => _ = with(|a| a.end_drawing(false)),
        // Posted, because these can arrive while the app is in use.
        WM_ACTIVATE if wp.0 & 0xffff == 0 => post(WM_END_DRAWING, hwnd),
        WM_CAPTURECHANGED if lp.0 != hwnd.0 as isize => post(WM_END_DRAWING, hwnd),
        WM_CLOSE => post(WM_END_DRAWING, hwnd),
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

unsafe extern "system" fn rename_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND if (wp.0 >> 16) as u32 == EN_KILLFOCUS => post(WM_END_RENAME, HWND(lp.0 as _)),
        WM_COMMAND if (wp.0 >> 16) as u32 == EN_CHANGE => _ = with(|a| a.search_changed(lp.0)),
        WM_CTLCOLOREDIT => {
            let dc = HDC(wp.0 as _);
            SetTextColor(dc, colorref(raster::TEXT));
            SetBkColor(dc, colorref(raster::BASE));
            // Asked while the edit box paints. The stock brush only shows if the app is busy.
            let brush = with(|a| a.edit_brush.0 as isize);
            return LRESULT(brush.unwrap_or(GetStockObject(BLACK_BRUSH).0 as isize));
        }
        WM_ERASEBKGND => {
            let dc = HDC(wp.0 as _);
            let mut r = RECT::default();
            _ = GetClientRect(hwnd, &mut r);
            for (color, frame) in [(raster::BASE, false), (raster::ACCENT, true)] {
                let brush = CreateSolidBrush(colorref(color));
                if frame { FrameRect(dc, &r, brush) } else { FillRect(dc, &r, brush) };
                _ = DeleteObject(brush.into());
            }
            return LRESULT(1);
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

/// A window for a box to type in. Not shown yet.
fn text_box(text: &str, area: Rect, inner: Rect, size: f64, scale: f64, style: i32) -> Option<(HWND, TextBox)> {
    unsafe {
        let frame = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW, RENAME, None, WS_POPUP | WS_CLIPCHILDREN,
            area.x, area.y, area.w, area.h, None, None, Some(instance()), None,
        ).ok()?;
        let edit = TextBox::new(frame, text, inner, size, scale, style);
        if edit.is_none() {
            destroy(frame);
        }
        Some((frame, edit?))
    }
}

fn show_box(frame: HWND, field: HWND) {
    unsafe {
        _ = ShowWindow(frame, SW_SHOW);
        _ = SetForegroundWindow(frame);
        _ = SetFocus(Some(field));
    }
}

/// Handles Enter and Escape in the rename box.
fn rename_key(msg: &MSG) -> bool {
    let keep = match VIRTUAL_KEY(msg.wParam.0 as u16) {
        VK_RETURN => true,
        VK_ESCAPE => false,
        _ => return false,
    };
    with(|a| {
        let ours = a.rename.as_ref().is_some_and(|r| r.edit.hwnd == msg.hwnd);
        if ours {
            let is_name = a.rename.as_ref().is_some_and(|r| !r.search);
            a.end_rename(keep);
            if is_name {
                // Its keys go to the items again.
                a.come_to_front();
            }
        }
        ours
    })
    .unwrap_or(false)
}
