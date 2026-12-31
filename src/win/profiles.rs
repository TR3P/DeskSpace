//! Changes the profile: by hand, or while an app is open. Also shows the window for profiles.
use super::access;
use super::app::{self, post, with, App, PROFILES, WM_CLOSE_PROFILES};
use super::customize::tab_step;
use super::theme::{color_boxes, dark_mode};
use super::textbox::TextBox;
use super::{from_wide, log, outside, paint, wide};
use deskspace_core::access::Node;
use deskspace_core::history::History;
use deskspace_core::layout::Layout;
use deskspace_core::theme::{self, Theme};
use deskspace_core::profilebook::{Book, Control, HEIGHT, TITLE, WIDTH};
use deskspace_core::profiles::{Profile, Trigger, EVERYTHING};
use deskspace_core::raster::Canvas;
use deskspace_core::rect::Rect;
use std::collections::{HashMap, HashSet};
use windows::core::{w, Result, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// How many ticks of the app are between two looks for open apps.
const LOOK: u32 = 4;

#[derive(Default)]
pub struct Profiles {
    started: bool,
    trigger: Trigger,
    /// What can be undone in the other profiles.
    histories: HashMap<String, History>,
    window: Option<Window>,
}

struct Window {
    hwnd: HWND,
    book: Book,
    name: Option<TextBox>,
    scale: f64,
    pressed: Option<Control>,
}

impl Window {
    fn px(&self, v: f64) -> i32 {
        (v * self.scale).round() as i32
    }

    fn hit(&self, (x, y): (i32, i32)) -> Option<Control> {
        self.book.hit(x as f64 / self.scale, y as f64 / self.scale)
    }

    fn redraw(&self) {
        let (w, h) = (self.px(WIDTH), self.px(HEIGHT));
        let mut px = vec![0; (w * h * 4) as usize];
        self.book.draw(&mut Canvas { px: &mut px, w, h, scale: self.scale }, &mut paint::Ink);
        _ = paint::show(self.hwnd, w, h, &px);
    }

    /// Shows the box with the name of the profile that is open here.
    fn place_box(&mut self) {
        if let Some(old) = self.name.take() {
            app::destroy(old.hwnd);
        }
        let Some(a) = self.book.text_area() else { return };
        let r = Rect::new(self.px(a.x), self.px(a.y), self.px(a.w), self.px(a.h));
        self.name = TextBox::new(self.hwnd, "Name of the profile", &self.book.now().name.clone(), r, 14.0, self.scale, 0);
    }

    fn follow_focus(&self) {
        let to = match (&self.name, self.book.focus) {
            (Some(b), Some(Control::Name)) => b.hwnd,
            _ => self.hwnd,
        };
        unsafe { _ = SetFocus(Some(to)) };
    }
}

/// The file names of all apps that are open, in lower case.
fn running() -> HashSet<String> {
    let mut out = HashSet::new();
    unsafe {
        let Ok(all) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut p = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(all, &mut p).is_ok();
        while more {
            out.insert(from_wide(&p.szExeFile).to_lowercase());
            more = Process32NextW(all, &mut p).is_ok();
        }
        _ = CloseHandle(all);
    }
    out
}

/// The apps with a window that the user can see.
fn open_apps() -> Vec<String> {
    unsafe extern "system" fn add(h: HWND, out: LPARAM) -> windows::core::BOOL {
        let out = &mut *(out.0 as *mut Vec<String>);
        let tool = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0;
        if !IsWindowVisible(h).as_bool() || GetWindowTextLengthW(h) == 0 || tool {
            return TRUE;
        }
        let mut id = 0;
        GetWindowThreadProcessId(h, Some(&mut id));
        if id == std::process::id() {
            return TRUE;
        }
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id) else { return TRUE };
        let (mut path, mut len) = ([0u16; 1024], 1024);
        let known = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut len).is_ok();
        _ = CloseHandle(process);
        let path = from_wide(&path[..if known { len as usize } else { 0 }]);
        // Those are always there, or stand for many apps.
        let name = path.rsplit('\\').next().unwrap_or_default().to_lowercase();
        let odd = ["explorer.exe", "applicationframehost.exe", "textinputhost.exe", "systemsettings.exe", ""].contains(&name.as_str());
        if !odd && !out.iter().any(|p| p.eq_ignore_ascii_case(&path)) {
            out.push(path);
        }
        TRUE
    }
    let mut out: Vec<String> = Vec::new();
    unsafe { _ = EnumWindows(Some(add), LPARAM(&mut out as *mut _ as isize)) };
    out.sort_by_key(|p| p.rsplit('\\').next().unwrap_or_default().to_lowercase());
    out.truncate(20);
    out
}

impl App {
    /// What a screen reader learns about the window, and its scale.
    pub fn profile_parts(&self, hwnd: HWND) -> Option<(f64, Vec<Node>)> {
        self.profiles.window.as_ref().filter(|w| w.hwnd == hwnd).map(|w| (w.scale, w.book.nodes()))
    }

    pub fn focus_profile(&mut self, hwnd: HWND, id: i32) {
        if let Some(w) = self.profiles.window.as_mut().filter(|w| w.hwnd == hwnd) {
            let all = w.book.controls();
            w.book.focus = all.into_iter().find(|c| deskspace_core::access::id(&format!("{c:?}")) == id);
            w.redraw();
        }
    }

    /// Changes to a profile. Files and what is in Spaces stay as they are.
    pub fn switch_profile(&mut self, id: &str) {
        let all = self.layout.all_profiles();
        self.use_profiles(all, id);
        self.profiles.trigger.picked();
    }

    /// Changes to the profile to start with, once the displays are known.
    pub fn start_profile(&mut self) {
        let first = self.layout.first_profile.clone();
        if !std::mem::replace(&mut self.profiles.started, true) && !first.is_empty() && first != self.layout.profile_id() {
            let all = self.layout.all_profiles();
            self.set_profile(all, &first);
            self.save();
        }
    }

    /// The size of an item on each display.
    pub fn cells(&self) -> impl Fn(&str) -> (f64, f64) {
        // At the start, it isn't known yet.
        let size = self.item_size();
        let scales: Vec<_> = self.monitors.iter().map(|m| (m.id.clone(), m.scale)).collect();
        move |id: &str| match (size, scales.iter().find(|m| m.0 == id)) {
            (Some((w, h)), Some((_, scale))) => (w as f64 / scale, h as f64 / scale),
            _ => (76.0, 100.0),
        }
    }

    fn set_profile(&mut self, all: Vec<Profile>, id: &str) {
        let (screens, cells) = (self.screens(), self.cells());
        self.layout.use_profile(all, id, &screens, &cells);
    }

    /// Gives Spaces that were tabs in a test build places of their own. Returns whether there were any.
    pub fn part_tabs(&mut self) -> bool {
        let (screens, cells) = (self.screens(), self.cells());
        self.layout.part_tabs(&screens, &cells)
    }

    fn use_profiles(&mut self, all: Vec<Profile>, id: &str) {
        self.end_carry(false);
        self.end_rename(true);
        self.close_customize();
        let before = self.layout.profile_id().to_string();
        self.set_profile(all, id);
        let now = self.layout.profile_id().to_string();
        if before != now {
            // Undo is about places, and those are different in each.
            let other = self.profiles.histories.remove(&now).unwrap_or_default();
            let old = std::mem::replace(&mut self.history, other);
            self.profiles.histories.insert(before, old);
        }
        let known: Vec<_> = self.layout.all_profiles().into_iter().map(|p| p.id).collect();
        self.profiles.histories.retain(|k, _| known.contains(k));
        self.spaces_shown = true;
        self.views.iter_mut().for_each(|v| v.scroll = 0);
        self.save();
        self.sync(true);
        self.place_items();
        self.check_shown(true);
        self.update_settings();
    }

    pub fn forget_histories(&mut self) {
        self.profiles.histories.clear();
    }

    pub fn refer_in_profiles(&mut self, from: &str, to: &str) {
        self.profiles.histories.values_mut().for_each(|h| h.refer(from, to));
    }

    /// Follows apps that open and close, if a profile belongs to one.
    pub fn check_profile(&mut self) {
        if self.ticks % LOOK != 0 || self.layout.profiles.iter().all(|p| p.apps.is_empty()) {
            return;
        }
        // The box for a new name would close.
        if self.is_renaming() || self.is_naming() || self.customize.is_some() || self.profiles.window.is_some() {
            return;
        }
        if let Some(to) = self.profiles.trigger.look(&self.layout, &running()) {
            let all = self.layout.all_profiles();
            self.use_profiles(all, &to);
        }
    }

    /// Takes a Space out of this profile. Its desktop items show where it was.
    pub fn hide_in_profile(&mut self, id: &str) {
        self.let_go(&[id.to_string()]);
        if let Some(s) = self.layout.space_mut(id) {
            s.hidden = true;
        }
        self.save();
        self.sync(false);
        self.read_items();
        self.place_items();
    }

    pub fn open_profiles(&mut self) {
        self.close_profiles();
        self.end_rename(true);
        self.close_customize();
        let dark = dark_mode();
        let Some(m) = self.monitor_at(app::cursor()).or(self.monitors.first()) else { return };
        let work = m.work;
        let scale = (m.scale * theme::now().larger()).min(work.h as f64 / HEIGHT).min(work.w as f64 / WIDTH);
        let (w, h) = ((WIDTH * scale).round() as i32, (HEIGHT * scale).round() as i32);
        unsafe {
            let created = CreateWindowExW(
                WS_EX_APPWINDOW, PROFILES, w!("Desk Space Profiles"), WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN,
                work.x + (work.w - w) / 2, work.y + (work.h - h) / 2, w, h, None, None, Some(app::instance()), None,
            );
            let Ok(hwnd) = created else { return };
            _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND as *const _ as _, 4);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, dark as isize);
            for size in [ICON_BIG, ICON_SMALL] {
                SendMessageW(hwnd, WM_SETICON, Some(WPARAM(size as usize)), Some(LPARAM(paint::app_icon().0 as isize)));
            }
            let mut window = Window { hwnd, book: Book::new(&self.layout, dark), name: None, scale, pressed: None };
            window.place_box();
            window.redraw();
            self.profiles.window = Some(window);
            _ = ShowWindow(hwnd, SW_SHOW);
            _ = SetForegroundWindow(hwnd);
        }
    }

    /// Takes over another theme.
    pub fn color_profiles(&mut self) {
        if let Some(w) = &mut self.profiles.window {
            w.book.dark = dark_mode();
            w.redraw();
            color_boxes(w.hwnd, w.book.dark);
        }
    }

    pub fn close_profiles(&mut self) {
        if let Some(w) = self.profiles.window.take() {
            app::destroy(w.hwnd);
            self.trim_later();
        }
    }

    fn save_profiles(&mut self) {
        let Some(w) = self.profiles.window.take() else { return };
        app::destroy(w.hwnd);
        let book = w.book;
        let to = book.chosen(&self.layout).to_string();
        // What was moved while the window was open counts.
        let fresh = self.layout.all_profiles();
        let mut all = book.all;
        for p in &mut all {
            let Some(f) = fresh.iter().find(|f| f.id == p.id) else { continue };
            p.loose.clone_from(&f.loose);
            for k in &f.spaces {
                match p.spaces.iter_mut().find(|o| o.id == k.id) {
                    Some(o) => *o = deskspace_core::profiles::Kept { hidden: o.hidden, ..k.clone() },
                    None => p.spaces.push(k.clone()),
                }
            }
        }
        self.layout.first_profile = book.first;
        self.use_profiles(all, &to);
        self.read_items();
        self.place_items();
        self.trim_later();
    }

    fn use_profile_control(&mut self, control: Control) {
        let Some(w) = &mut self.profiles.window else { return };
        match control {
            Control::Close | Control::Cancel => return self.close_profiles(),
            Control::Save => return self.save_profiles(),
            Control::Pick(n) => {
                w.book.pick(n);
                w.place_box();
            }
            Control::Delete => {
                w.book.delete();
                w.place_box();
            }
            Control::Show(n) => w.book.turn(n),
            Control::RemoveApp(n) if n < w.book.now().apps.len() => _ = { let at = w.book.at; w.book.all[at].apps.remove(n) },
            _ => return,
        }
        w.redraw();
    }

    fn add_profile(&mut self, clean: bool) {
        let Some(w) = &mut self.profiles.window else { return };
        w.book.add(clean);
        w.place_box();
        w.book.focus = Some(Control::Name);
        w.follow_focus();
        w.redraw();
    }

    fn step_profiles(&mut self, by: isize) {
        if let Some(w) = &mut self.profiles.window {
            w.book.step_focus(by);
            w.follow_focus();
            w.redraw();
        }
    }
}

const EDIT: usize = 100;
const USE: usize = 200;

/// The menu of all profiles, each with a digit.
pub unsafe fn menu(l: &Layout) -> Result<HMENU> {
    let menu = CreatePopupMenu()?;
    for (n, p) in l.all_profiles().iter().enumerate() {
        let text = wide(&format!("&{}  {}", n + 1, p.name.replace('&', "&&")));
        _ = AppendMenuW(menu, MF_STRING, USE + n, PCWSTR(text.as_ptr()));
        if p.id == l.profile_id() {
            _ = CheckMenuRadioItem(menu, 0, n as u32, n as u32, MF_BYPOSITION.0);
        }
    }
    _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
    _ = AppendMenuW(menu, MF_STRING, EDIT, w!("Edit profiles..."));
    Ok(menu)
}

pub fn chosen(command: usize) {
    with(|a| match command {
        EDIT => a.open_profiles(),
        c => {
            let id = c.checked_sub(USE).and_then(|n| a.layout.all_profiles().get(n).map(|p| p.id.clone()));
            if let Some(id) = id.filter(|id| id != a.layout.profile_id()) {
                a.switch_profile(&id);
            }
        }
    });
}

/// Shows that menu at the pointer. The app must not be borrowed.
pub fn show_menu(owner: HWND) {
    let menu = with(|a| (a.drag.is_none() && !a.is_drawing()).then(|| unsafe { menu(&a.layout) }.ok())).flatten().flatten();
    let Some(menu) = menu else { return };
    let command = unsafe {
        let before = GetForegroundWindow();
        let command = outside::track(owner, menu, None);
        _ = DestroyMenu(menu);
        _ = SetForegroundWindow(before);
        command
    };
    chosen(command);
}

unsafe fn browse(owner: HWND) -> Option<String> {
    let pick = || -> Result<String> {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        // A shortcut stands for the app that it opens.
        dialog.SetOptions(FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST | FOS_NOCHANGEDIR | FOS_DONTADDTORECENT)?;
        dialog.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("Apps"), pszSpec: w!("*.exe") }])?;
        dialog.SetTitle(w!("Use the profile while this app is open"))?;
        dialog.Show(Some(owner))?;
        let path = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let out = String::from_utf16_lossy(path.as_wide());
        CoTaskMemFree(Some(path.0 as _));
        Ok(out)
    };
    match pick() {
        Ok(path) => Some(path).filter(|p| p.to_lowercase().ends_with(".exe")),
        Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => None,
        Err(e) => {
            log::add(&format!("Picking an app: {e}"));
            None
        }
    }
}

/// Uses a control. The app must not be borrowed, because messages keep arriving while a menu is open.
unsafe fn act(hwnd: HWND, control: Control) {
    let asked = with(|a| {
        let w = a.profiles.window.as_ref()?;
        let area = w.book.area(control);
        let firsts = w.book.firsts();
        let first = firsts.iter().position(|f| f.0 == w.book.first).unwrap_or(0);
        Some((POINT { x: w.px(area.x), y: w.px(area.bottom() + 2.0) }, firsts, first))
    });
    let Some(Some((mut at, firsts, first))) = asked else { return };
    let apps = if control == Control::AddApp { open_apps() } else { Vec::new() };
    let (names, checked): (Vec<String>, _) = match control {
        Control::Add => (vec!["Like this one".into(), "Clean, without any icons".into()], None),
        Control::AddApp => (apps.iter().map(|a| a.rsplit('\\').next().unwrap_or(a).to_string()).chain(["Another app...".into()]).collect(), None),
        Control::First => (firsts.iter().map(|f| f.1.clone()).collect(), Some(first)),
        _ => {
            with(|a| a.use_profile_control(control));
            return;
        }
    };
    let Ok(menu) = CreatePopupMenu() else { return };
    for (i, name) in names.iter().enumerate() {
        if control == Control::AddApp && i > 0 && i == apps.len() {
            _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        }
        let name = wide(&name.replace('&', "&&"));
        _ = AppendMenuW(menu, MF_STRING, i + 1, PCWSTR(name.as_ptr()));
        if checked == Some(i) {
            _ = CheckMenuRadioItem(menu, i as u32, i as u32, i as u32, MF_BYPOSITION.0);
        }
    }
    _ = ClientToScreen(hwnd, &mut at);
    let cmd = TrackPopupMenu(menu, TPM_RETURNCMD, at.x, at.y, None, hwnd, None);
    _ = DestroyMenu(menu);
    let Some(n) = (cmd.0 as usize).checked_sub(1) else { return };
    match control {
        Control::Add => _ = with(|a| a.add_profile(n == 1)),
        Control::First => _ = with(|a| {
            if let Some(w) = &mut a.profiles.window {
                w.book.first = firsts[n].0.clone();
                w.redraw();
            }
        }),
        _ => {
            let Some(path) = apps.get(n).cloned().or_else(|| browse(hwnd)) else { return };
            with(|a| {
                if let Some(w) = &mut a.profiles.window {
                    w.book.add_app(path);
                    w.redraw();
                }
            });
        }
    }
}

/// Handles the keys in the text box that aren't for the text.
pub fn profile_key(msg: &MSG) -> bool {
    let key = VIRTUAL_KEY(msg.wParam.0 as u16);
    if !matches!(key, VK_RETURN | VK_ESCAPE | VK_TAB) {
        return false;
    }
    with(|a| {
        let Some(w) = &mut a.profiles.window else { return false };
        if w.name.as_ref().is_none_or(|n| n.hwnd != msg.hwnd) {
            return false;
        }
        w.book.focus = Some(Control::Name);
        match key {
            VK_ESCAPE => a.close_profiles(),
            VK_RETURN => a.save_profiles(),
            _ => a.step_profiles(tab_step()),
        }
        true
    })
    .unwrap_or(false)
}

fn set_hot(find: impl Fn(&Window) -> Option<Control>) {
    with(|a| {
        if let Some(w) = &mut a.profiles.window {
            let hot = find(w);
            if std::mem::replace(&mut w.book.hot, hot) != hot {
                w.redraw();
            }
        }
    });
}

pub unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let point = (lp.0 as i16 as i32, (lp.0 >> 16) as i16 as i32);
    match msg {
        WM_PAINT => paint::paint_window(hwnd),
        WM_ERASEBKGND => return LRESULT(1),
        WM_GETOBJECT => return access::answer(hwnd, wp, lp).unwrap_or_else(|| DefWindowProcW(hwnd, msg, wp, lp)),
        WM_NCHITTEST => {
            // The top moves the window.
            let mut p = POINT { x: point.0, y: point.1 };
            _ = ScreenToClient(hwnd, &mut p);
            let title = with(|a| {
                let w = a.profiles.window.as_ref()?;
                Some((p.y as f64) < TITLE * w.scale && w.hit((p.x, p.y)).is_none())
            });
            return LRESULT(if title.flatten() == Some(true) { HTCAPTION } else { HTCLIENT } as isize);
        }
        WM_MOUSEMOVE => {
            app::track_leave(hwnd);
            set_hot(|w| w.hit(point));
        }
        WM_MOUSELEAVE => set_hot(|_| None),
        WM_LBUTTONDOWN => {
            SetCapture(hwnd);
            with(|a| {
                if let Some(w) = &mut a.profiles.window {
                    w.pressed = w.hit(point);
                    w.book.focus = None;
                    w.follow_focus();
                    w.redraw();
                }
            });
        }
        WM_LBUTTONUP => {
            _ = ReleaseCapture();
            let used = with(|a| {
                let w = a.profiles.window.as_mut()?;
                let over = w.hit(point);
                w.pressed.take().filter(|p| Some(*p) == over)
            });
            if let Some(control) = used.flatten() {
                act(hwnd, control);
            }
        }
        WM_MOUSEWHEEL => {
            let by = (wp.0 >> 16) as i16 as isize;
            with(|a| {
                if let Some(w) = &mut a.profiles.window {
                    w.book.scroll(-by.signum() * 2);
                    w.redraw();
                }
            });
        }
        WM_KEYDOWN => match VIRTUAL_KEY(wp.0 as u16) {
            VK_ESCAPE => _ = with(App::close_profiles),
            VK_TAB => _ = with(|a| a.step_profiles(tab_step())),
            VK_LEFT | VK_UP => _ = with(|a| a.step_profiles(-1)),
            VK_RIGHT | VK_DOWN => _ = with(|a| a.step_profiles(1)),
            VK_SPACE | VK_RETURN => {
                if let Some(control) = with(|a| a.profiles.window.as_ref().and_then(|w| w.book.focus)).flatten() {
                    act(hwnd, control);
                }
            }
            _ => {}
        },
        WM_COMMAND if (wp.0 >> 16) as u32 == EN_CHANGE => _ = with(|a| {
            if let Some(w) = &mut a.profiles.window {
                if let Some(text) = w.name.as_ref().filter(|n| n.hwnd.0 as isize == lp.0).map(TextBox::text) {
                    w.book.rename(&text);
                    w.redraw();
                }
            }
        }),
        WM_CTLCOLOREDIT => {
            // Asked while the text box paints, which can be while the app is in use.
            let t = Theme::of(GetWindowLongPtrW(hwnd, GWLP_USERDATA) != 0);
            let dc = HDC(wp.0 as _);
            SetTextColor(dc, app::colorref(t.text));
            SetBkColor(dc, app::colorref(t.control));
            SetDCBrushColor(dc, app::colorref(t.control));
            return LRESULT(GetStockObject(DC_BRUSH).0 as isize);
        }
        WM_DPICHANGED => {
            let r = *(lp.0 as *const RECT);
            with(|a| {
                let work = a.monitor_at(((r.left + r.right) / 2, (r.top + r.bottom) / 2)).map(|m| m.work);
                let Some(w) = &mut a.profiles.window else { return };
                let scale = (wp.0 & 0xffff) as f64 / 96.0 * theme::now().larger();
                w.scale = work.map_or(scale, |work| scale.min(work.h as f64 / HEIGHT).min(work.w as f64 / WIDTH));
                w.place_box();
                w.redraw();
                _ = SetWindowPos(hwnd, None, r.left, r.top, w.px(WIDTH), w.px(HEIGHT), SWP_NOZORDER | SWP_NOACTIVATE);
            });
        }
        // Posted, because this one can arrive while the app is in use.
        WM_CLOSE => post(WM_CLOSE_PROFILES, hwnd),
        WM_NCDESTROY => {
            paint::forget(hwnd);
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

/// Whether there is more than the profile with everything, and this isn't it.
pub fn can_hide(l: &Layout) -> bool {
    l.profile_id() != EVERYTHING
}
