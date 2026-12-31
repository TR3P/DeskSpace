//! The Settings window and the Controls window. Only one of them is open. Unlike the Customize panel, they stay open until they are closed.
use super::app::{self, post, with, App, SETTINGS, WM_CLOSE_SETTINGS, WM_PROFILE_MENU};
use super::customize::{dark_mode, tab_step};
use super::{deskmenu, paint, wide};
use deskspace_core::raster::Canvas;
use deskspace_core::rect::Rect;
use deskspace_core::settings::{self, Control, Page, State};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Settings {
    pub hwnd: HWND,
    panel: settings::Settings,
    scale: f64,
    /// The control that the mouse button went down on.
    pressed: Option<Control>,
}

impl Settings {
    fn size(&self) -> (i32, i32) {
        size(&self.panel, self.scale)
    }

    fn redraw(&self) {
        let (w, h) = self.size();
        let mut px = vec![0; (w * h * 4) as usize];
        self.panel.draw(&mut Canvas { px: &mut px, w, h, scale: self.scale }, &mut paint::Ink);
        _ = paint::show(self.hwnd, w, h, &px);
    }

    fn hit(&self, (x, y): (i32, i32)) -> Option<Control> {
        self.panel.hit(x as f64 / self.scale, y as f64 / self.scale)
    }
}

fn size(panel: &settings::Settings, scale: f64) -> (i32, i32) {
    ((settings::WIDTH * scale).round() as i32, (panel.height() * scale).round() as i32)
}

/// The scale to draw it at, so that all of it fits on the display.
fn fit(panel: &settings::Settings, work: Rect, scale: f64) -> f64 {
    scale.min(work.h as f64 / panel.height()).min(work.w as f64 / settings::WIDTH)
}

fn point(lp: LPARAM) -> (i32, i32) {
    (lp.0 as i16 as i32, (lp.0 >> 16) as i16 as i32)
}

impl App {
    fn settings_state(&self, page: Page) -> State {
        let all = self.layout.all_profiles();
        State {
            page,
            profile: all.into_iter().find(|p| p.id == self.layout.profile_id()).map_or(String::new(), |p| p.name),
            any_spaces: !self.layout.spaces.is_empty(),
            spaces_shown: self.spaces_shown,
            hotkeys: self.hotkeys,
            startup: self.startup.map(|s| s.enabled),
            checking_startup: self.startup.is_none() && self.startup_worker.is_some(),
            old_startup: self.startup.is_some_and(|s| s.legacy),
            desk_menu: self.desk_menu,
            dark: dark_mode(),
        }
    }

    pub fn open_settings(&mut self, page: Page) {
        if self.drag.is_some() || self.is_drawing() {
            return;
        }
        // It can have been changed elsewhere.
        self.update_startup(None);
        if let Some(s) = self.settings.as_ref().filter(|s| s.panel.state.page == page) {
            unsafe {
                _ = ShowWindow(s.hwnd, SW_RESTORE);
                _ = SetForegroundWindow(s.hwnd);
            }
            return;
        }
        self.close_settings();
        self.close_customize();
        self.end_rename(true);
        let Some(m) = self.monitor_at(app::cursor()).or(self.monitors.first()) else { return };
        let (work, panel) = (m.work, settings::Settings::new(self.settings_state(page)));
        let scale = fit(&panel, work, m.scale);
        let (w, h) = size(&panel, scale);
        unsafe {
            let title = wide(&format!("Desk Space {}", page.title()));
            let created = CreateWindowExW(
                WS_EX_APPWINDOW, SETTINGS, PCWSTR(title.as_ptr()), WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX,
                work.x + (work.w - w) / 2, work.y + (work.h - h) / 2, w, h, None, None, Some(app::instance()), None,
            );
            let Ok(hwnd) = created else { return };
            _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND as *const _ as _, 4);
            for size in [ICON_BIG, ICON_SMALL] {
                SendMessageW(hwnd, WM_SETICON, Some(WPARAM(size as usize)), Some(LPARAM(paint::app_icon().0 as isize)));
            }
            let s = Settings { hwnd, panel, scale, pressed: None };
            s.redraw();
            self.settings = Some(s);
            _ = ShowWindow(hwnd, SW_SHOW);
            _ = SetForegroundWindow(hwnd);
        }
    }

    pub fn close_settings(&mut self) {
        if let Some(s) = self.settings.take() {
            app::destroy(s.hwnd);
            self.trim_later();
        }
    }

    /// Shows what changed in the app, if the window is open.
    pub fn update_settings(&mut self) {
        let Some(page) = self.settings.as_ref().map(|s| s.panel.state.page) else { return };
        let state = self.settings_state(page);
        let Some(s) = &mut self.settings else { return };
        let before = s.size();
        if s.panel.update(state) {
            s.redraw();
            let (w, h) = s.size();
            if (w, h) != before {
                unsafe { _ = SetWindowPos(s.hwnd, None, 0, 0, w, h, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE) };
            }
        }
    }

    fn settings_moved_display(&mut self, scale: f64, r: RECT) {
        let work = self.monitor_at(((r.left + r.right) / 2, (r.top + r.bottom) / 2)).map(|m| m.work);
        let Some(s) = &mut self.settings else { return };
        s.scale = work.map_or(scale, |w| fit(&s.panel, w, scale));
        s.redraw();
        let (w, h) = s.size();
        unsafe { _ = SetWindowPos(s.hwnd, None, r.left, r.top, w, h, SWP_NOZORDER | SWP_NOACTIVATE) };
    }

    fn settings_hot(&mut self, hot: Option<Control>) {
        if let Some(s) = self.settings.as_mut().filter(|s| s.panel.hot != hot) {
            s.panel.hot = hot;
            s.redraw();
        }
    }

    /// Returns the control that a key uses.
    fn settings_key(&mut self, key: VIRTUAL_KEY) -> Option<Control> {
        let s = self.settings.as_mut()?;
        match key {
            VK_ESCAPE => return Some(Control::Close),
            VK_SPACE | VK_RETURN => return s.panel.focus,
            VK_TAB => s.panel.step_focus(tab_step()),
            VK_LEFT | VK_UP => s.panel.step_focus(-1),
            VK_RIGHT | VK_DOWN => s.panel.step_focus(1),
            _ => return None,
        }
        s.redraw();
        None
    }

    fn use_setting(&mut self, control: Control) {
        match control {
            Control::Close => self.close_settings(),
            Control::Create => {
                // It would be in the way of drawing.
                self.close_settings();
                self.start_drawing();
            }
            Control::Find => {
                self.close_settings();
                self.open_finder();
            }
            Control::Hide => self.toggle_spaces(),
            // A menu can't open while the app is in use.
            Control::Profiles => post(WM_PROFILE_MENU, self.controller),
            Control::DeleteAll => self.delete_all(),
            Control::Startup => self.update_startup(Some(!self.startup.is_some_and(|s| s.enabled))),
            Control::DeskMenu => {
                deskmenu::turn(!self.desk_menu);
                self.desk_menu = deskmenu::is_on();
            }
            Control::Migrate => self.update_startup(Some(true)),
            Control::Folder => self.open_folder(),
        }
        self.update_settings();
    }
}

/// Uses a control, after a question where something would be lost. The app must not be borrowed,
/// because messages keep arriving while the question is open.
fn choose(hwnd: HWND, control: Control) {
    let question = match control {
        Control::DeleteAll => w!("Delete all Spaces? Your icons and files stay where they are."),
        _ => PCWSTR::null(),
    };
    if !question.is_null() {
        let style = MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2;
        if unsafe { MessageBoxW(Some(hwnd), question, w!("Desk Space"), style) } != IDYES {
            return;
        }
    }
    with(|a| a.use_setting(control));
}

pub unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => paint::paint_window(hwnd),
        WM_ERASEBKGND => return LRESULT(1),
        WM_NCHITTEST => {
            // The top moves the window.
            let (x, y) = point(lp);
            let mut p = POINT { x, y };
            _ = ScreenToClient(hwnd, &mut p);
            let title = with(|a| {
                let s = a.settings.as_ref()?;
                Some((p.y as f64) < settings::TITLE * s.scale && s.hit((p.x, p.y)).is_none())
            });
            return LRESULT(if title.flatten() == Some(true) { HTCAPTION } else { HTCLIENT } as isize);
        }
        WM_MOUSEMOVE => {
            app::track_leave(hwnd);
            with(|a| {
                let hot = a.settings.as_ref().and_then(|s| s.hit(point(lp)));
                a.settings_hot(hot);
            });
        }
        WM_MOUSELEAVE => _ = with(|a| a.settings_hot(None)),
        WM_LBUTTONDOWN => {
            SetCapture(hwnd);
            with(|a| {
                if let Some(s) = &mut a.settings {
                    s.pressed = s.hit(point(lp));
                    if s.panel.focus.take().is_some() {
                        s.redraw();
                    }
                }
            });
        }
        WM_LBUTTONUP => {
            _ = ReleaseCapture();
            let used = with(|a| {
                let s = a.settings.as_mut()?;
                let over = s.hit(point(lp));
                s.pressed.take().filter(|p| Some(*p) == over)
            });
            if let Some(control) = used.flatten() {
                choose(hwnd, control);
            }
        }
        WM_KEYDOWN => {
            if let Some(control) = with(|a| a.settings_key(VIRTUAL_KEY(wp.0 as u16))).flatten() {
                choose(hwnd, control);
            }
        }
        WM_DPICHANGED => {
            let r = *(lp.0 as *const RECT);
            with(|a| a.settings_moved_display((wp.0 & 0xffff) as f64 / 96.0, r));
        }
        // Posted, because this one can arrive while the app is in use.
        WM_CLOSE => post(WM_CLOSE_SETTINGS, hwnd),
        WM_NCDESTROY => {
            paint::forget(hwnd);
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

/// Draws the window in memory, to check a build.
pub fn sample(scale: f64) -> bool {
    [Page::Settings, Page::Controls].into_iter().all(|page| draws(State { page, startup: Some(true), hotkeys: [true; 4], ..Default::default() }, scale))
}

fn draws(state: State, scale: f64) -> bool {
    let panel = settings::Settings::new(state);
    let (w, h) = size(&panel, scale);
    let mut px = vec![0; (w * h * 4) as usize];
    panel.draw(&mut Canvas { px: &mut px, w, h, scale }, &mut paint::Ink);
    // Some text is where the title goes.
    (20..80).any(|x| (15..35).any(|y| px[(((y as f64 * scale) as i32 * w + (x as f64 * scale) as i32) * 4) as usize] < 100))
}
