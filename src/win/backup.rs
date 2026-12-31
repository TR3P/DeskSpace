//! Saves the layout to a file that the user picks, and loads one after showing what is in it.
use super::access;
use super::app::{self, post, with, App, RESTORE, WM_CLOSE_RESTORE, WM_MISSING};
use super::customize::tab_step;
use super::theme::dark_mode;
use super::{log, outside, paint, wide};
use deskspace_core::access::Node;
use deskspace_core::backup::{self, Problem};
use deskspace_core::history::History;
use deskspace_core::layout::Area;
use deskspace_core::preview::{Control, Display, Preview, HEIGHT, TITLE, WIDTH};
use deskspace_core::raster::Canvas;
use deskspace_core::theme;
use std::path::{Path, PathBuf};
use windows::core::{w, Interface, Result, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// A file that is larger holds something else.
const MOST_BYTES: u64 = 64 << 20;

pub struct Window {
    hwnd: HWND,
    preview: Preview,
    scale: f64,
    pressed: Option<Control>,
}

impl Window {
    fn px(&self, v: f64) -> i32 {
        (v * self.scale).round() as i32
    }

    fn hit(&self, (x, y): (i32, i32)) -> Option<Control> {
        self.preview.hit(x as f64 / self.scale, y as f64 / self.scale)
    }

    fn redraw(&self) {
        let (w, h) = (self.px(WIDTH), self.px(HEIGHT));
        let mut px = vec![0; (w * h * 4) as usize];
        self.preview.draw(&mut Canvas { px: &mut px, w, h, scale: self.scale }, &mut paint::Ink);
        _ = paint::show(self.hwnd, w, h, &px);
    }
}

/// The folders that are elsewhere for another user or on another computer.
fn folders() -> Vec<(&'static str, String)> {
    let all = [
        ("Desktop", FOLDERID_Desktop), ("PublicDesktop", FOLDERID_PublicDesktop), ("Documents", FOLDERID_Documents),
        ("Downloads", FOLDERID_Downloads), ("Pictures", FOLDERID_Pictures), ("Music", FOLDERID_Music), ("Videos", FOLDERID_Videos),
        ("UserProfile", FOLDERID_Profile), ("Public", FOLDERID_Public),
    ];
    all.iter().filter_map(|(name, id)| Some((*name, outside::known_folder(id)?))).collect()
}

/// The local time, to show and for the name of a file.
fn now() -> (String, String) {
    let t = unsafe { GetLocalTime() };
    let day = format!("{}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay);
    (format!("{day} at {:02}:{:02}", t.wHour, t.wMinute), format!("{day} {:02}.{:02}.{:02}", t.wHour, t.wMinute, t.wSecond))
}

/// Asks for a file. None if the user called it off.
unsafe fn pick(owner: HWND, save: Option<&str>) -> Option<PathBuf> {
    let show = || -> Result<PathBuf> {
        let dialog: IFileDialog = match save {
            Some(_) => CoCreateInstance::<_, IFileSaveDialog>(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?.cast()?,
            None => CoCreateInstance::<_, IFileOpenDialog>(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?.cast()?,
        };
        let own = if save.is_some() { FOS_OVERWRITEPROMPT } else { FOS_FILEMUSTEXIST };
        dialog.SetOptions(FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_NOCHANGEDIR | FOS_DONTADDTORECENT | own)?;
        dialog.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("Desk Space layout"), pszSpec: w!("*.json") }])?;
        dialog.SetDefaultExtension(w!("json"))?;
        dialog.SetTitle(if save.is_some() { w!("Save the layout") } else { w!("Load a layout") })?;
        if let Some(name) = save {
            dialog.SetFileName(PCWSTR(wide(name).as_ptr()))?;
        }
        dialog.Show(Some(owner))?;
        let path = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let out = PathBuf::from(String::from_utf16_lossy(path.as_wide()));
        CoTaskMemFree(Some(path.0 as _));
        Ok(out)
    };
    match show() {
        Ok(path) => Some(path),
        Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => None,
        Err(e) => {
            log::add(&format!("Picking a layout file: {e}"));
            None
        }
    }
}

fn tell(owner: HWND, text: &str) {
    let text = wide(text);
    unsafe { _ = MessageBoxW(Some(owner), PCWSTR(text.as_ptr()), w!("Desk Space"), MB_OK | MB_ICONINFORMATION) };
}

/// Saves the layout where the user wants it. The app must not be borrowed.
pub fn save_as(owner: HWND) {
    let (date, name) = now();
    let day = name.split(' ').next().unwrap_or_default();
    let Some(path) = (unsafe { pick(owner, Some(&format!("Desk Space layout {day}.json"))) }) else { return };
    match with(|a| a.write_layout(&path, &date)) {
        Some(Ok(())) | None => {}
        Some(Err(e)) => {
            log::add(&format!("Saving a layout: {e}"));
            tell(owner, "The layout could not be saved there. Try another folder.");
        }
    }
}

/// Lets the user pick a layout, and shows what is in it. The app must not be borrowed.
pub fn open(owner: HWND) {
    let Some(path) = (unsafe { pick(owner, None) }) else { return };
    let bytes = match std::fs::metadata(&path) {
        Ok(m) if m.len() <= MOST_BYTES => std::fs::read(&path).map_err(|e| e.to_string()),
        Ok(_) => Err("too large".into()),
        Err(e) => Err(e.to_string()),
    };
    let read = bytes.map_err(|e| {
        log::add(&format!("Loading a layout: {e}"));
        Problem::Unreadable
    }).and_then(|b| backup::read(&b, &folders()));
    match read {
        Ok(b) => _ = with(|a| a.preview_layout(b)),
        Err(Problem::Newer) => tell(owner, "A newer version of Desk Space saved this layout. Update this one to load it."),
        Err(Problem::Unreadable) => tell(owner, "This file is not a layout of Desk Space, or it is damaged. Nothing was changed."),
    }
}

impl App {
    fn write_layout(&self, path: &Path, date: &str) -> std::io::Result<()> {
        let bytes = backup::write(&self.layout, &folders(), env!("CARGO_PKG_VERSION"), date)?;
        std::fs::write(path, bytes)
    }

    fn preview_layout(&mut self, mut b: backup::Backup) {
        self.close_restore();
        self.end_rename(true);
        self.close_customize();
        b.layout.drop_links(&self.store.folder.join("Links").to_string_lossy());
        let displays: Vec<_> = self.monitors.iter().map(|m| Display { screen: m.screen(), area: Area::new(m.work.x as f64, m.work.y as f64, m.work.w as f64, m.work.h as f64) }).collect();
        let preview = Preview::new(b, displays, &self.cells(), dark_mode());
        let Some(m) = self.monitor_at(app::cursor()).or(self.monitors.first()) else { return };
        let work = m.work;
        let scale = (m.scale * theme::now().windows_text).min(work.h as f64 / HEIGHT).min(work.w as f64 / WIDTH);
        let (w, h) = ((WIDTH * scale).round() as i32, (HEIGHT * scale).round() as i32);
        unsafe {
            let created = CreateWindowExW(
                WS_EX_APPWINDOW, RESTORE, w!("Load a Desk Space layout"), WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX,
                work.x + (work.w - w) / 2, work.y + (work.h - h) / 2, w, h, None, None, Some(app::instance()), None,
            );
            let Ok(hwnd) = created else { return };
            _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND as *const _ as _, 4);
            for size in [ICON_BIG, ICON_SMALL] {
                SendMessageW(hwnd, WM_SETICON, Some(WPARAM(size as usize)), Some(LPARAM(paint::app_icon().0 as isize)));
            }
            let window = Window { hwnd, preview, scale, pressed: None };
            window.redraw();
            // A drive that doesn't answer must not hold up anything.
            let (files, to, about) = (window.preview.files(), self.controller.0 as isize, hwnd.0 as usize);
            std::thread::spawn(move || {
                let missing: Vec<String> = files.into_iter().filter(|f| !Path::new(f).exists()).collect();
                let lp = Box::into_raw(Box::new(missing));
                if PostMessageW(Some(HWND(to as _)), WM_MISSING, WPARAM(about), LPARAM(lp as isize)).is_err() {
                    drop(Box::from_raw(lp));
                }
            });
            self.restore = Some(window);
            _ = ShowWindow(hwnd, SW_SHOW);
            _ = SetForegroundWindow(hwnd);
        }
    }

    pub fn missing_known(&mut self, about: usize, missing: Vec<String>) {
        if let Some(w) = self.restore.as_mut().filter(|w| w.hwnd.0 as usize == about) {
            w.preview.missing = Some(missing);
            w.redraw();
        }
    }

    /// Takes over another theme.
    pub fn color_restore(&mut self) {
        if let Some(w) = &mut self.restore {
            w.preview.dark = dark_mode();
            w.redraw();
        }
    }

    pub fn close_restore(&mut self) {
        if let Some(w) = self.restore.take() {
            app::destroy(w.hwnd);
            self.trim_later();
        }
    }

    /// What a screen reader learns about the window, and its scale.
    pub fn restore_parts(&self, hwnd: HWND) -> Option<(f64, Vec<Node>)> {
        self.restore.as_ref().filter(|w| w.hwnd == hwnd).map(|w| (w.scale, w.preview.nodes()))
    }

    pub fn focus_restore(&mut self, hwnd: HWND, id: i32) {
        if let Some(w) = self.restore.as_mut().filter(|w| w.hwnd == hwnd) {
            let all = w.preview.controls();
            w.preview.focus = all.into_iter().find(|c| deskspace_core::access::id(&format!("{c:?}")) == id);
            w.redraw();
        }
    }

    /// Uses the layout that is shown, after saving the one from before. Returns whether that worked.
    fn load_layout(&mut self) -> bool {
        let Some(w) = self.restore.take() else { return true };
        let (date, name) = now();
        let kept = self.store.folder.join(format!("Before loading {name}.json"));
        if let Err(e) = self.write_layout(&kept, &date) {
            log::add(&format!("Saving the layout before loading one: {e}"));
            self.restore = Some(w);
            return false;
        }
        app::destroy(w.hwnd);
        self.end_carry(false);
        self.end_rename(true);
        self.close_customize();
        self.close_rules();
        // Those belong to this computer.
        let (panel_mode, shortcuts) = (self.layout.panel_mode.take(), self.layout.shortcuts.clone());
        self.layout = w.preview.layout;
        (self.layout.panel_mode, self.layout.shortcuts) = (panel_mode, shortcuts);
        // What could be undone was about the other one.
        self.history = History::default();
        self.spaces_shown = true;
        self.views.iter_mut().for_each(|v| v.scroll = 0);
        self.save();
        self.follow_theme();
        self.sync(true);
        self.read_items();
        self.place_items();
        self.check_shown(true);
        self.rules_soon();
        self.update_settings();
        self.trim_later();
        log::add("Loaded a layout from a file");
        true
    }
}

fn use_control(hwnd: HWND, control: Control) {
    let done = with(|a| match control {
        Control::Close | Control::Cancel => {
            a.close_restore();
            true
        }
        Control::Load => a.load_layout(),
    });
    if done == Some(false) {
        tell(hwnd, "The layout you have now could not be saved, so nothing was changed.");
    }
}

fn change(what: impl Fn(&mut Window)) {
    with(|a| {
        if let Some(w) = &mut a.restore {
            what(w);
            w.redraw();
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
                let w = a.restore.as_ref()?;
                Some((p.y as f64) < TITLE * w.scale && w.hit((p.x, p.y)).is_none())
            });
            return LRESULT(if title.flatten() == Some(true) { HTCAPTION } else { HTCLIENT } as isize);
        }
        WM_MOUSEMOVE | WM_MOUSELEAVE => {
            if msg == WM_MOUSEMOVE {
                app::track_leave(hwnd);
            }
            with(|a| {
                let Some(w) = &mut a.restore else { return };
                let hot = w.hit(point).filter(|_| msg == WM_MOUSEMOVE);
                if std::mem::replace(&mut w.preview.hot, hot) != hot {
                    w.redraw();
                }
            });
        }
        WM_LBUTTONDOWN => {
            SetCapture(hwnd);
            change(|w| (w.pressed, w.preview.focus) = (w.hit(point), None));
        }
        WM_LBUTTONUP => {
            _ = ReleaseCapture();
            let used = with(|a| {
                let w = a.restore.as_mut()?;
                let over = w.hit(point);
                w.pressed.take().filter(|p| Some(*p) == over)
            });
            if let Some(control) = used.flatten() {
                use_control(hwnd, control);
            }
        }
        WM_KEYDOWN => match VIRTUAL_KEY(wp.0 as u16) {
            VK_ESCAPE => use_control(hwnd, Control::Cancel),
            VK_TAB => change(|w| w.preview.step_focus(tab_step())),
            VK_LEFT | VK_UP => change(|w| w.preview.step_focus(-1)),
            VK_RIGHT | VK_DOWN => change(|w| w.preview.step_focus(1)),
            VK_SPACE | VK_RETURN => {
                if let Some(control) = with(|a| a.restore.as_ref().and_then(|w| w.preview.focus)).flatten() {
                    use_control(hwnd, control);
                }
            }
            _ => {}
        },
        WM_DPICHANGED => {
            let r = *(lp.0 as *const RECT);
            with(|a| {
                let work = a.monitor_at(((r.left + r.right) / 2, (r.top + r.bottom) / 2)).map(|m| m.work);
                let Some(w) = &mut a.restore else { return };
                let scale = (wp.0 & 0xffff) as f64 / 96.0 * theme::now().windows_text;
                w.scale = work.map_or(scale, |work| scale.min(work.h as f64 / HEIGHT).min(work.w as f64 / WIDTH));
                w.redraw();
                _ = SetWindowPos(hwnd, None, r.left, r.top, w.px(WIDTH), w.px(HEIGHT), SWP_NOZORDER | SWP_NOACTIVATE);
            });
        }
        // Posted, because this one can arrive while the app is in use.
        WM_CLOSE => post(WM_CLOSE_RESTORE, hwnd),
        WM_NCDESTROY => {
            paint::forget(hwnd);
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}
