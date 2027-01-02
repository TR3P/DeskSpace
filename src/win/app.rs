//! The running app: its windows, input handling, menus and saved layout.
//!
//! Each Space has two windows. The panel sits behind the desktop icons, where it can be seen
//! but not clicked. The grip sits in front of them, almost fully transparent, and covers only
//! the header and edges, so everything inside a Space still belongs to the desktop.
use super::access;
use super::customize::{self, Customize};
use super::drops;
use super::desktop::{monitors, Desktop, Monitor, MODES};
use super::finder::{self, Finder};
use super::items::{self, Drawn, Items};
use super::outside::Found;
use super::pictures;
use super::rules::{self, RuleWindow, Watch};
use super::settings::{self, Settings};
use super::shows::{self, Shown};
use super::textbox::TextBox;
use super::tray::Tray;
use super::wallpaper::{self, Wallpaper};
use super::{backup, deskmenu, hiding, keep, log, outside, paint, startup, waiting};
use deskspace_core::shortcut::{Action, Shortcut};
use deskspace_core::buttons;
use deskspace_core::geometry::{self, Guide, Header, Placement, Zone};
use deskspace_core::glass::{self, Backdrop, Kept};
use deskspace_core::history::{History, State, Turn};
use deskspace_core::layout::{Area, Layout, PanelMode, Sort, Space, Store};
use deskspace_core::raster::{self, Canvas};
use deskspace_core::rect::Rect;
use deskspace_core::settings::Page;
use deskspace_core::symbol::Symbol;
use deskspace_core::theme;
use std::cell::{Cell, RefCell};
use std::thread::JoinHandle;
use std::time::Instant;
use windows::core::{w, Result, BOOL, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW};
use windows::Win32::System::ProcessStatus::K32EmptyWorkingSet;
use windows::Win32::System::SystemServices::{MK_CONTROL, MK_SHIFT};
use windows::Win32::System::Threading::{CreateEventW, GetCurrentProcess, GetCurrentThreadId, GetProcessTimes, OpenProcess, WaitForSingleObject, INFINITE, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::Controls::{EM_SETSEL, WM_MOUSELEAVE};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{ShellExecuteW, NIN_SELECT};
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CONTROLLER: PCWSTR = w!("DeskSpaceController");
const PANEL: PCWSTR = w!("DeskSpacePanel");
pub const GRIP: PCWSTR = w!("DeskSpaceGrip");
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
pub const SETTINGS: PCWSTR = w!("DeskSpaceSettings");
pub const RESTORE: PCWSTR = w!("DeskSpaceRestore");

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
pub const WM_WORK: u32 = WM_APP + 24;
/// New keys for a shortcut are no longer waited for.
pub const WM_END_KEYS: u32 = WM_APP + 25;
/// A screen reader asks to do something.
pub const WM_ACCESS: u32 = WM_APP + 27;
pub const WM_CLOSE_RESTORE: u32 = WM_APP + 28;
/// `lparam` is a box with the items of a saved layout that aren't there.
pub const WM_MISSING: u32 = WM_APP + 29;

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
const TICK: u32 = 500;

const CMD_SETTINGS: usize = 1;
const CMD_EXIT: usize = 2;
const CMD_CONTROLS: usize = 3;

const CMD_LIST: usize = 1;
const CMD_RENAME: usize = 3;
const CMD_EDIT: usize = 4;
const CMD_DELETE: usize = 5;
const CMD_RULES: usize = 6;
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
    pub scale: f64,
    /// The edge or corner that is lit up.
    lit: (i32, i32),
    /// The pointer is on the button for the menu.
    hot: bool,
    /// Files can be dropped on its grip.
    pub takes_files: bool,
    /// How far its items are scrolled, in pixels.
    pub scroll: i32,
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
    frame: HWND,
    edit: TextBox,
}

pub struct App {
    pub controller: HWND,
    pub store: Store,
    pub layout: Layout,
    pub desktop: Option<Desktop>,
    pub monitors: Vec<Monitor>,
    wallpaper: Option<Wallpaper>,
    backdrops: Vec<Backdrop>,
    /// The wallpaper as it is, but small. Only while the Customize panel is open.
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
    /// The Space whose menu was open last, and when it closed.
    menu_closed: Option<(isize, Instant)>,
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
    pub restore: Option<backup::Window>,
    pub finder: Option<Finder>,
    /// The window for the rules of a Space, and what they do.
    pub rules: Option<RuleWindow>,
    pub watch: Watch,
    /// What Spaces show by themselves.
    pub shown: Vec<Shown>,
    /// Files that were dropped on a Space that shows a folder, its ID, and where.
    /// The button that is being pressed, and its Space.
    pressed: Option<(isize, Zone)>,
    /// Whether the question before deleting a Space is open.
    asking: bool,
    guides: Vec<HWND>,
    tray: Tray,
    pub taken: Vec<Action>,
    /// It is in the menu of the empty desktop.
    pub desk_menu: bool,
    pub ticks: u32,
    pub started: Instant,
    pub startup: Option<startup::State>,
    /// A change that waits for the worker.
    startup_next: Option<bool>,
    pub startup_worker: Option<JoinHandle<()>>,
    edit_brush: HBRUSH,
    /// The names and pictures from before, until the desktop is there.
    pub saved: Option<keep::Saved>,
    guard: Option<hiding::Guard>,
    /// "Start with Windows" is on, so the next start can do without the icons of Windows.
    starts: bool,
    icons_on: IconsOn,
    pub timing: Timing,
}

/// What is known about "Show desktop icons" for the current desktop.
#[derive(Default)]
struct IconsOn {
    /// It was seen on.
    seen: bool,
    /// When it was last turned on here.
    turned: Option<Instant>,
    /// How many looks in a row found it off after that.
    off: u32,
}

/// When each part of the start was done, for the log.
#[derive(Default)]
pub struct Timing {
    done: Vec<(&'static str, Instant)>,
    written: bool,
}

impl Timing {
    pub fn note(&mut self, what: &'static str) {
        if !self.written && !self.done.iter().any(|d| d.0 == what) {
            self.done.push((what, Instant::now()));
        }
    }

    /// Writes it once.
    fn write(&mut self, started: Instant, explorer: Option<f64>) {
        if std::mem::replace(&mut self.written, true) {
            return;
        }
        let part = |(what, at): &(&str, Instant)| format!("{what} {:.2}", at.duration_since(started).as_secs_f64());
        let parts: Vec<_> = self.done.iter().map(part).collect();
        let explorer = explorer.map_or(String::new(), |s| format!(", which was {s:.2} after Explorer"));
        log::add(&format!("Seconds from the start{explorer}: {}", parts.join(", ")));
    }
}

/// How long after a process this one was started, in seconds. Negative if it was before.
fn started_after(process: u32) -> Option<f64> {
    let started = |p: HANDLE| unsafe {
        let mut t = [FILETIME::default(); 4];
        let [start, a, b, c] = &mut t;
        GetProcessTimes(p, start, a, b, c).ok()?;
        Some(((t[0].dwHighDateTime as u64) << 32 | t[0].dwLowDateTime as u64) as f64 / 1e7)
    };
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let theirs = started(p);
        _ = CloseHandle(p);
        Some(started(GetCurrentProcess())? - theirs?)
    }
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    /// The app has exited, and nothing may start again.
    static CLOSED: Cell<bool> = const { Cell::new(false) };
    /// The user signs out, or Windows shuts down.
    static ENDING: Cell<bool> = const { Cell::new(false) };
    static TASKBAR_CREATED: u32 = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
}

/// Runs `f` on the app. Windows can call back into us while the app is already in use, and those
/// nested calls get `None`, and so do all calls after it has exited. Messages that must not be lost are
/// posted, so they are never nested.
pub fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    if CLOSED.get() {
        return None;
    }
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

/// Handles a message from the queue.
unsafe fn handle(msg: &MSG) {
    if msg.message == WM_KEYDOWN && (rename_key(msg) || finder::finder_key(msg) || rules::rule_key(msg) || customize::hex_key(msg)) {
        access::tell();
        return;
    }
    _ = TranslateMessage(msg);
    DispatchMessageW(msg);
    if matches!(msg.message, WM_KEYDOWN | WM_SYSKEYDOWN | WM_CHAR | WM_LBUTTONUP | WM_HOTKEY | WM_APP..) {
        access::tell();
    }
}

pub fn run(at_startup: bool, draw: bool) -> Result<()> {
    let started = Instant::now();
    unsafe {
        OleInitialize(None)?;
        waiting::keep_keys(true);
        register_classes();
        // A hidden top-level window, because Explorer announces its restarts only to those.
        let controller = CreateWindowExW(
            WS_EX_TOOLWINDOW, CONTROLLER, w!("Desk Space"), WS_POPUP, 0, 0, 0, 0, None, None, Some(instance()), None,
        )?;
        listen_for_second_copy(controller);

        let store = Store::new(log::folder());
        let first_run = !store.file().exists();
        let (layout, warning) = store.load();
        super::theme::read(&layout);
        let build = log::windows_build();
        log::add(&format!("Desk Space {} on Windows build {build}", env!("CARGO_PKG_VERSION")));
        // The check moves windows around for a moment, so it is not repeated on the same build.
        let checked = layout.panel_mode.as_ref().is_some_and(|m| m.windows_build == build);
        let mut app = App {
            controller,
            store,
            layout,
            desktop: None,
            monitors: Vec::new(),
            wallpaper: None,
            backdrops: Vec::new(),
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
            menu_closed: None,
            files_turned: None,
            files_noted: None,
            files_handed: None,
            drawn: None,
            new_name: None,
            customize: None,
            settings: None,
            restore: None,
            finder: None,
            rules: None,
            watch: Watch::default(),
            shown: Vec::new(),
            pressed: None,
            asking: false,
            guides: Vec::new(),
            tray: Tray::new(controller, WM_TRAY, TIMER_TRAY),
            taken: Vec::new(),
            desk_menu: deskmenu::is_on(),
            ticks: 0,
            started,
            startup: None,
            startup_next: None,
            startup_worker: None,
            edit_brush: CreateSolidBrush(colorref(raster::BASE)),
            saved: keep::load(),
            guard: hiding::Guard::start(),
            starts: at_startup,
            icons_on: IconsOn::default(),
            timing: Timing::default(),
        };
        // Spaces come first. The icon in the notification area can take a while at sign-in.
        app.set_hotkeys(true);
        app.refresh();
        app.tray.add();
        if let Some(e) = warning {
            log::add(&format!("Layout: {e}"));
            app.tray.notify("Your saved layout could not be read. A copy was kept, and the last backup is used if there is one.");
        } else if app.taken.contains(&Action::Create) {
            let keys = app.layout.shortcuts.text(Action::Create).unwrap_or_default();
            app.tray.notify(&format!("{keys} is used by another app. You can choose another shortcut in Controls, in the menu of this icon."));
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
        // Not only until WM_QUIT, which another loop on this thread can take, such as that of a menu or of
        // a shell extension.
        while !CLOSED.get() && GetMessageW(&mut msg, None, 0, 0).as_bool() {
            handle(&msg);
            waiting::hand_back(|m| handle(m));
        }
        // Lets go of Explorer's objects while the process still works normally. Releasing them as
        // the process ends can get stuck.
        let mut app = APP.with(|a| a.borrow_mut().take());
        if let Some(a) = &mut app {
            a.stop_items();
            if !ENDING.get() {
                hiding::end();
            }
            a.drop_views();
        }
        drop(app);
        waiting::keep_keys(false);
        OleUninitialize();
        Ok(())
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
    add(RESTORE, Some(backup::proc), IDC_ARROW, CS_DROPSHADOW);
    add(RULES, Some(rules::proc), IDC_ARROW, CS_DROPSHADOW);
    add(SETTINGS, Some(settings::proc), IDC_ARROW, CS_DROPSHADOW);
}

impl App {
    pub fn save(&mut self) {
        self.layout.settle_also();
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
        if self.layout.by_hand(&spaces) {
            // What was done can have saved the layout already, without this.
            self.save();
        }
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
        let icon = s.is_some_and(|s| s.appearance.symbol != Symbol::Nothing);
        Header { icon, ..Header::SPACE }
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
        if self.ticks % 10 == 0 {
            // Finds a new wallpaper from a slideshow, among others.
            return self.refresh();
        }
        self.wait_for_items();
        self.follow_setting();
        self.finish_start();
        self.keep_pictures(false);
        if self.ticks % 4 == 0 || d.shows_icons() == self.views.is_empty() {
            self.sync(false);
        }
        self.follow_icons(d.shows_icons());
    }

    /// Brings windows, wallpaper and displays up to date. Cheap when nothing has changed.
    fn refresh(&mut self) {
        self.follow_theme();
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
            self.timing.note("desktop");
            self.icons_on = IconsOn::default();
            self.follow_setting();
        }
        let monitors = monitors();
        if monitors.is_empty() {
            return;
        }
        let mut redraw = false;
        if self.monitors != monitors {
            self.monitors = monitors;
            redraw = true;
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
        if new_desktop {
            // Before the Spaces, so that they show with their items.
            self.restore_items();
        }
        self.sync(redraw);
        self.timing.note("Spaces");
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

    /// Turns the icons of Windows on if they were kept off for this start, and keeps them off for the next.
    fn follow_setting(&mut self) {
        let Some(d) = self.desktop.filter(|_| !ENDING.get() && !hiding::is_ending()) else { return };
        let i = &mut self.icons_on;
        if !i.seen && hiding::is_kept_off() && !d.shows_icons() && i.turned.is_none_or(|t| t.elapsed().as_secs() > 0) {
            if let Some(g) = &self.guard {
                g.loading();
            }
            d.hide_icons(true);
            d.turn_on();
            i.turned = Some(Instant::now());
            self.timing.note("icons on, unseen");
        }
        if d.shows_icons() {
            (i.seen, i.off) = (true, 0);
            match (self.starts, hiding::is_kept_off()) {
                (true, false) => hiding::keep_off(),
                (false, true) => hiding::give_back(),
                _ => {}
            }
        } else if i.seen || !hiding::is_kept_off() {
            // Not at the first look, since Explorer can be about to end.
            i.off += 1;
            if i.off == 3 {
                // The user turned it off.
                hiding::forget();
            }
        }
    }

    /// Our items are on the screen, and the icons of Windows are not.
    pub fn items_are_there(&mut self) {
        if let Some(g) = &self.guard {
            g.ready();
        }
    }

    /// Logs how long the start took, once everything is up to date.
    fn finish_start(&mut self) {
        if self.is_up_to_date() || self.started.elapsed().as_secs() > 60 {
            self.timing.note("all up to date");
            let explorer = self.desktop.and_then(|d| started_after(d.process()));
            self.timing.write(self.started, explorer);
        }
    }

    /// Prepares the wallpaper again, after it or the blur strength changed.
    pub fn blur_wallpaper(&mut self) {
        if let Some(w) = &self.wallpaper {
            self.backdrops = w.backdrops(self.layout.look.blur_strength, &mut self.small);
            self.drop_glass();
        }
        if self.customize.is_none() {
            self.small = Vec::new();
        }
    }

    /// Makes the windows match the layout.
    pub fn sync(&mut self, redraw: bool) {
        let Some(desktop) = self.desktop else { return };
        let mut wanted: Vec<(String, String, Area)> = Vec::new();
        if self.spaces_shown && desktop.shows_icons() {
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
            if v.rect.h <= top {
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
            scale: 1.0,
            lit: (0, 0),
            hot: false,
            takes_files: false,
            scroll: 0,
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
    fn place(&mut self, key: isize, r: Rect, scale: f64) {
        let Some(d) = self.desktop else { return };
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
        (v.rect, v.scale) = (r, scale);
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
        // Blue on glass, and like the name on a Space with a color.
        let blue = if p.dark_title { 0xFF0F63C7 } else { 0xFF6CB2FF };
        let plain = if p.dark_title { 0xEB181818 } else { 0xEBFFFFFF };
        let symbol = space.appearance.symbol.character().map(|s| (s, if color.is_none() && theme::now().contrast.is_none() { blue } else { plain }));
        let mut c = Canvas { px: &mut p.px, w: r.w, h: p.rows.len() as i32, scale };
        paint::draw_title(&mut c, head, &space.name, symbol, p.dark_title);
        buttons::draw(&mut c, head, v.hot, p.dark_title);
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

    /// The bottom right corner of the button for the menu of a Space, on the screen.
    fn menu_corner(&self, key: isize) -> Option<(i32, i32)> {
        let v = self.view(key)?;
        let a = geometry::menu_area(&self.header(v), v.rect.w as f64 / v.scale, v.rect.h as f64 / v.scale)?;
        Some((v.rect.x + (a.right() * v.scale) as i32, v.rect.y + (a.bottom() * v.scale) as i32 + 1))
    }

    /// Looks whether the pointer left the button that is lit. Returns whether one still is.
    pub fn check_button(&mut self) -> bool {
        let Some(key) = self.views.iter().find(|v| v.hot).map(|v| v.key) else { return false };
        let (x, y) = cursor();
        if self.button_at(key) == Some(Zone::Menu) && self.desktop.is_some_and(|d| d.is_exposed(x, y)) {
            return true;
        }
        self.leave(key);
        false
    }

    /// Lights up what is under the pointer on a header or edge.
    fn hover(&mut self, key: isize) {
        let zone = self.grip_zone(key).map_or(Zone::Inside, |z| z.0);
        let lit = if let Zone::Resize(x, y) = zone { (x, y) } else { (0, 0) };
        self.point_at(key, lit, zone == Zone::Menu);
    }

    fn point_at(&mut self, key: isize, lit: (i32, i32), hot: bool) {
        let Some(v) = self.views.iter_mut().find(|v| v.key == key) else { return };
        if (v.lit, v.hot) != (lit, hot) {
            let only_button = (v.lit, lit) == ((0, 0), (0, 0));
            (v.lit, v.hot) = (lit, hot);
            if only_button { self.redraw_header(key) } else { self.redraw(key) }
            if hot {
                self.start_timer(TIMER_HOT, 100);
            }
        }
    }

    /// The pointer left a header or edge.
    fn leave(&mut self, key: isize) {
        self.point_at(key, (0, 0), false);
    }

    /// The other Spaces on a display.
    fn peers(&self, m: &Monitor, except: Option<&str>) -> Vec<Area> {
        let here = self.layout.spaces.iter().filter(|s| s.monitor_id == m.id && Some(s.id.as_str()) != except);
        here.map(|s| s.bounds.clamp(m.width(), m.height())).collect()
    }

    fn start_drag(&mut self, key: isize) {
        self.end_rename(true);
        self.close_customize();
        let Some((zone, v)) = self.grip_zone(key) else { return };
        let (start, monitor) = (v.bounds, self.monitor(&v.monitor).cloned());
        // The buttons take up most of a narrow header, so dragging them moves the Space too.
        let zone = if zone == Zone::Menu { Zone::Header } else { zone };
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
        if self.view(key).is_some_and(|v| v.rect != r || v.scale != target.scale) {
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
        self.end_drawing(false);
        self.end_rename(false);
        self.close_customize();
        self.spaces_shown = !self.spaces_shown;
        self.sync(false);
        self.place_items();
        self.update_settings();
    }

    pub fn tell(&mut self, text: &str) {
        self.tray.notify(text);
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

    pub fn is_renaming(&self) -> bool {
        self.rename.is_some()
    }

    /// Opens the box on the header.
    fn start_rename(&mut self, id: &str) {
        self.end_rename(true);
        self.close_customize();
        let Some((r, _, scale)) = self.view_place(id) else { return };
        let (Some(space), Some(v)) = (self.layout.space(id), self.views.iter().find(|v| v.id == id)) else { return };
        let px = |v: f64| (v * scale).round() as i32;
        let head = self.header(v);
        let title = geometry::title_area(&head, r.w as f64 / scale, r.h as f64 / scale);
        let text = theme::now().header_text(head.text);
        let height = (text + 10.0).min(head.height - 2.0);
        // The box may be wider than a very narrow Space.
        let (pad, w, h, line) = (px(3.0), px(title.w.max(100.0)), px(height), px(text * 1.36));
        let area = Rect::new(r.x + px(title.x) - pad, r.y + px((head.height - height) / 2.0), w + 2 * pad, h);
        // Its text is right where the header shows it.
        let Some((frame, edit)) = text_box(&space.name, area, Rect::new(pad, (h - line) / 2, w, line), text, scale, 0) else { return };
        let field = edit.hwnd;
        self.rename = Some(Rename { id: id.into(), file: None, frame, edit });
        show_box(frame, field);
    }

    /// Opens the box for a new name of a file.
    pub fn open_file_box(&mut self, file: Found, name: &str, area: Rect, scale: f64, centered: bool) {
        self.end_rename(true);
        self.close_customize();
        let size = FILE_TEXT;
        let (pad, line) = ((3.0 * scale).round() as i32, (size * 1.36 * scale).round() as i32);
        let inner = Rect::new(pad, (area.h - line) / 2, area.w - 2 * pad, line);
        let Some((frame, edit)) = text_box(name, area, inner, size, scale, if centered { ES_CENTER } else { 0 }) else { return };
        let field = edit.hwnd;
        outside::limit(field, &file.pidl);
        if !self.layout.source(&file.name).is_some_and(|s| s.folder) {
            // Without the extension, like Explorer.
            let end = name.rfind('.').filter(|i| *i > 0).unwrap_or(name.len());
            let end = name[..end].encode_utf16().count();
            unsafe { SendMessageW(field, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(end as isize))) };
        }
        self.rename = Some(Rename { id: String::new(), file: Some((file, name.into())), frame, edit });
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
        let before = State::of(&self.layout);
        let drawn = self.drawn.take().is_some_and(|id| id == e.id);
        let renamed = match self.layout.space_mut(&e.id) {
            Some(s) if keep && !name.is_empty() && s.name != name => {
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
        if let Some(s) = state {
            self.starts = s.enabled;
        }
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
        self.keep_pictures(true);
        self.stop_items();
        hiding::end();
        self.guard = None;
        self.drop_views();
        // A change to the startup setting is finished first.
        if let Some(w) = self.startup_worker.take() {
            _ = w.join();
        }
        self.tray.remove();
        CLOSED.set(true);
        unsafe {
            // What waits for an answer would keep the program open.
            _ = EndMenu();
            _ = EnumThreadWindows(GetCurrentThreadId(), Some(end_question), LPARAM(0));
            PostQuitMessage(0);
        }
    }

    /// The button under the pointer.
    fn button_at(&self, key: isize) -> Option<Zone> {
        self.grip_zone(key).map(|z| z.0).filter(|z| *z == Zone::Menu)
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

/// Opens the menu of a Space once the app is free. `below` is whether it goes below its button.
pub fn post_menu(controller: HWND, key: isize, below: bool) {
    unsafe { _ = PostMessageW(Some(controller), WM_SPACE_MENU, WPARAM(below as usize), LPARAM(key)) };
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
    if with(|a| a.drag.is_none() && !a.is_drawing()) != Some(true) {
        return;
    }
    let Ok(menu) = CreatePopupMenu() else { return };
    for (cmd, text) in [(CMD_CONTROLS, w!("Controls")), (CMD_SETTINGS, w!("Settings")), (CMD_EXIT, w!("Exit"))] {
        _ = AppendMenuW(menu, MF_STRING, cmd, text);
    }
    // Without this, the menu would stay open after a click elsewhere.
    _ = SetForegroundWindow(owner);
    let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, x, y, None, owner, None);
    _ = PostMessageW(Some(owner), WM_NULL, WPARAM(0), LPARAM(0));
    _ = DestroyMenu(menu);
    match cmd.0 as usize {
        CMD_CONTROLS => _ = with(|a| a.open_settings(Page::Controls)),
        CMD_SETTINGS => _ = with(|a| a.open_settings(Page::Settings)),
        CMD_EXIT => close(owner),
        _ => {}
    }
}

/// Shows the menu of a Space at the pointer, or below its button. The app must not be borrowed, because
/// messages keep arriving while it is open.
unsafe fn show_space_menu(owner: HWND, key: isize, below: bool) {
    let about = with(|a| {
        if a.drag.is_some() || a.is_drawing() || a.asking {
            return None;
        }
        a.end_rename(true);
        a.close_customize();
        let s = a.layout.space(&a.view(key)?.id)?;
        Some((s.id.clone(), s.list, s.sort, s.rules.as_ref().is_some_and(|r| r.on), s.shows.clone(), a.menu_corner(key).filter(|_| below)))
    });
    let Some((id, list, sort, has_rules, shown, corner)) = about.flatten() else { return };
    let (Ok(menu), Ok(sorts), Ok(shows)) = (CreatePopupMenu(), CreatePopupMenu(), shows::menu(shown.as_ref())) else { return };
    let checked = |on: bool| if on { MF_CHECKED } else { MENU_ITEM_FLAGS(0) };
    for (i, (by, name)) in SORTS.into_iter().enumerate() {
        _ = AppendMenuW(sorts, MF_STRING, CMD_SORT + i, name);
        if by == sort {
            _ = CheckMenuRadioItem(sorts, 0, i as u32, i as u32, MF_BYPOSITION.0);
        }
    }
    _ = AppendMenuW(menu, MF_STRING | checked(list), CMD_LIST, w!("List view"));
    _ = AppendMenuW(menu, MF_POPUP, sorts.0 as usize, w!("Sort by"));
    _ = AppendMenuW(menu, MF_POPUP, shows.0 as usize, w!("Show"));
    _ = AppendMenuW(menu, MF_STRING | checked(has_rules), CMD_RULES, w!("Rules..."));
    _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
    _ = AppendMenuW(menu, MF_STRING, CMD_RENAME, w!("Rename"));
    _ = AppendMenuW(menu, MF_STRING, CMD_EDIT, w!("Customize"));
    _ = AppendMenuW(menu, MF_STRING, CMD_DELETE, w!("Delete Space"));
    let chosen = outside::track(owner, menu, corner);
    _ = DestroyMenu(menu);
    with(|a| {
        a.menu_closed = Some((key, Instant::now()));
        a.come_to_front();
    });
    match chosen {
        CMD_LIST => _ = with(|a| a.change_view(&id)),
        CMD_RENAME => _ = with(|a| a.start_rename(&id)),
        CMD_EDIT => _ = with(|a| a.open_customize(&id)),
        CMD_RULES => _ = with(|a| a.open_rules(&id)),
        CMD_DELETE => ask_to_delete(&id),
        c => {
            if let Some((by, _)) = c.checked_sub(CMD_SORT).and_then(|i| SORTS.get(i)) {
                with(|a| a.sort(&id, *by));
            } else {
                shows::chosen(owner, &id, c);
            }
        }
    }
}

/// The hotkeys that work everywhere, which other apps can have too.
impl App {
    fn register(&self, action: Action, keys: Shortcut) -> bool {
        let held = [(keys.ctrl, MOD_CONTROL), (keys.alt, MOD_ALT), (keys.shift, MOD_SHIFT)];
        let held = held.into_iter().filter(|h| h.0).fold(MOD_NOREPEAT, |all, h| all | h.1);
        unsafe { RegisterHotKey(Some(self.controller), action as i32, held, keys.key as u32) }.is_ok()
    }

    /// Turns them on, or off while the user presses new ones.
    pub fn set_hotkeys(&mut self, on: bool) {
        let global = || Action::ALL.into_iter().filter(|a| a.is_global());
        for action in global() {
            _ = unsafe { UnregisterHotKey(Some(self.controller), action as i32) };
        }
        if on {
            let fails = |a: &Action| self.layout.shortcuts.get(*a).is_some_and(|keys| !self.register(*a, keys));
            self.taken = global().filter(fails).collect();
        }
    }

    /// Whether no other app has these keys. Ours must be off.
    pub fn is_free(&self, action: Action, keys: Shortcut) -> bool {
        if !action.is_global() {
            return true;
        }
        let free = self.register(action, keys);
        _ = unsafe { UnregisterHotKey(Some(self.controller), action as i32) };
        free
    }
}

unsafe extern "system" fn controller_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if let Some(done) = outside::menu_message(msg, wp, lp) {
        return done;
    }
    let about = |h: Option<HWND>| h.is_some_and(|h| h.0 as isize == lp.0);
    match msg {
        WM_HOTKEY => _ = with(|a| match Action::ALL.get(wp.0) {
            Some(Action::Create) => a.start_drawing(),
            Some(Action::Find) => a.open_finder(),
            Some(Action::Hide) => a.toggle_spaces(),
            _ => {}
        }),
        WM_TIMER => match wp.0 {
            TIMER_TICK => _ = with(App::tick),
            TIMER_CARRY => _ = with(App::watch_carry),
            TIMER_MENU => _ = with(App::watch_menu),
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
        // Windows ends this process after that. Its icons stay hidden for the next start.
        WM_ENDSESSION if wp.0 != 0 && lp.0 as u32 & ENDSESSION_CLOSEAPP == 0 => {
            ENDING.set(true);
            with(|a| {
                a.keep_pictures(true);
                a.guard = None;
            });
        }
        WM_SETTINGCHANGE | WM_SYSCOLORCHANGE => _ = SetTimer(Some(hwnd), TIMER_REFRESH, 300, None),
        WM_TRAY => match lp.0 as u32 & 0xffff {
            WM_CONTEXTMENU => show_tray_menu(hwnd, (wp.0 as i16 as i32, (wp.0 >> 16) as i16 as i32)),
            // The last one is sent for Enter or Space on the icon.
            WM_LBUTTONDBLCLK | NIN_KEYSELECT => _ = with(|a| a.open_settings(Page::Settings)),
            _ => {}
        },
        WM_TRAY_ADDED => _ = with(|a| a.tray.finished(wp.0 != 0)),
        WM_DRAW => _ = with(App::start_drawing),
        WM_SHOW_SETTINGS => _ = with(|a| a.open_settings(Page::Settings)),
        WM_PICTURES => {
            let loaded = pictures::take(hwnd, lp);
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
        WM_FILE_MENU => outside::show_menu(hwnd, (wp.0 != 0).then_some((lp.0 as i16 as i32, (lp.0 >> 16) as i16 as i32))),
        WM_SPACE_MENU => show_space_menu(hwnd, lp.0, wp.0 != 0),
        WM_NEW_NAME => outside::rename(hwnd),
        WM_STRAY => outside::drop_on_desktop(hwnd),
        WM_CLOSE_FINDER => _ = with(|a| a.finder_left(lp.0)),
        WM_FACTS => {
            let facts = *Box::from_raw(lp.0 as *mut Vec<deskspace_core::rules::Facts>);
            with(|a| a.facts_read(wp.0, facts));
        }
        WM_SHOWN => {
            let read = *Box::from_raw(lp.0 as *mut shows::Answer);
            with(|a| a.shown_read(read));
        }
        WM_WORK => outside::work(hwnd),
        WM_ACCESS => _ = with(|a| a.serve(wp.0, HWND(lp.0 as _))),
        WM_CLOSE_RESTORE => _ = with(App::close_restore),
        WM_MISSING => {
            let missing = *Box::from_raw(lp.0 as *mut Vec<String>);
            with(|a| a.missing_known(wp.0, missing));
        }
        WM_CLOSE_RULES => _ = with(App::close_rules),
        WM_END_KEYS => _ = with(App::end_keys),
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

unsafe extern "system" fn end_question(hwnd: HWND, _: LPARAM) -> BOOL {
    let mut class = [0; 16];
    let len = GetClassNameW(hwnd, &mut class);
    if String::from_utf16_lossy(&class[..len as usize]) == "#32770" {
        _ = EndDialog(hwnd, 0);
    }
    TRUE
}

/// Exits, but not in the middle of a drag, or while the app is in use.
unsafe fn close(controller: HWND) {
    if CLOSED.get() {
        return;
    }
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
            with(|a| a.release_for_menu(over, None));
            _ = ReleaseCapture();
        }
        WM_CAPTURECHANGED if lp.0 != hwnd.0 as isize => {
            with(|a| a.release_for_menu(None, None));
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
        WM_GETOBJECT => return access::answer(hwnd, wp, lp).unwrap_or_else(|| DefWindowProcW(hwnd, msg, wp, lp)),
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
        WM_GETOBJECT => return access::answer(hwnd, wp, lp).unwrap_or_else(|| DefWindowProcW(hwnd, msg, wp, lp)),
        WM_SETCURSOR => {
            let shape = match with(|a| a.grip_zone(key).map(|z| z.0)).flatten() {
                Some(Zone::Resize(0, _)) => IDC_SIZENS,
                Some(Zone::Resize(_, 0)) => IDC_SIZEWE,
                Some(Zone::Resize(x, y)) if x == y => IDC_SIZENWSE,
                Some(Zone::Resize(..)) => IDC_SIZENESW,
                Some(Zone::Header) => IDC_SIZEALL,
                _ => IDC_ARROW,
            };
            SetCursor(LoadCursorW(None, shape).ok());
            return LRESULT(1);
        }
        WM_LBUTTONDOWN => {
            with(|a| {
                // A click on the button closes its menu, and doesn't open it again.
                let closed = a.menu_closed.take().is_some_and(|m| m.0 == key && m.1.elapsed() < std::time::Duration::from_millis(150));
                a.pressed = a.button_at(key).filter(|z| !(closed && *z == Zone::Menu)).map(|b| (key, b));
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
            with(|a| {
                a.drag_to(cursor());
                if a.drag.as_ref().is_some_and(|d| d.to.is_some()) {
                    a.pressed = None;
                }
                a.end_drag(true);
                let pressed = a.pressed.take();
                if a.button_at(key).is_some_and(|b| pressed == Some((key, b))) {
                    post_menu(a.controller, key, true);
                }
            });
            _ = ReleaseCapture();
        }
        // Something else took the mouse, so the drag is called off.
        WM_CAPTURECHANGED if lp.0 != hwnd.0 as isize => _ = with(|a| {
            a.end_drag(false);
            a.leave(key);
        }),
        WM_LBUTTONDBLCLK => {
            let id = with(|a| a.grip_zone(key).filter(|z| z.0 == Zone::Header).map(|z| z.1.id.clone())).flatten();
            if let Some(id) = id {
                with(|a| a.start_rename(&id));
            }
        }
        WM_RBUTTONUP => {
            if with(|a| a.drag.is_none() && !a.items.is_carrying()) == Some(true) {
                with(|a| post_menu(a.controller, key, false));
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
        // With Alt, Windows would look for a menu and beep.
        WM_KEYDOWN | WM_SYSKEYDOWN if with(|a| a.press_key(msg, wp, lp)) == Some(true) => settings::drop_characters(hwnd),
        WM_DESTROY => drops::refuse_files(hwnd),
        // Shift+F10 or the key for menus. The mouse has its own way.
        WM_CONTEXTMENU if lp.0 as i32 == -1 => _ = with(App::open_menu_by_key),
        WM_CHAR => _ = with(|a| a.type_name(wp.0 as u32)),
        WM_GETOBJECT => return access::answer(hwnd, wp, lp).unwrap_or_else(|| DefWindowProcW(hwnd, msg, wp, lp)),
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
        let edit = TextBox::new(frame, "New name", text, inner, size, scale, style);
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
            a.end_rename(keep);
            // Its keys go to the items again.
            a.come_to_front();
        }
        ours
    })
    .unwrap_or(false)
}
