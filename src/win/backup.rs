//! Saves the layout to a file that the user picks, and loads one after showing what is in it.
use super::app::{self, post, with, App, RESTORE, WM_CLOSE_RESTORE, WM_MISSING};
use super::customize::tab_step;
use super::theme::dark_mode;
use super::{dialog, log, outside, paint, wide};
use deskspace_core::access::Node;
use deskspace_core::backup::{self, Problem};
use deskspace_core::history::History;
use deskspace_core::layout::Area;
use deskspace_core::preview::{fit, Control, Display, Preview, HEIGHT, TITLE, WIDTH};
use std::path::{Path, PathBuf};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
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
    fn hit(&self, (x, y): (i32, i32)) -> Option<Control> {
        self.preview.hit(x as f64 / self.scale, y as f64 / self.scale)
    }

    fn redraw(&self) {
        dialog::draw(self.hwnd, dialog::pixels((WIDTH, HEIGHT), self.scale), self.scale, |c| self.preview.draw(c, &mut paint::Ink));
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
    let (title, own) = if save.is_some() { ("Save the layout", FOS_OVERWRITEPROMPT) } else { ("Load a layout", FOS_FILEMUSTEXIST) };
    let path = dialog::pick(owner, title, save.is_some(), own, |dialog| {
        dialog.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("Desk Space layout"), pszSpec: w!("*.json") }])?;
        dialog.SetDefaultExtension(w!("json"))?;
        save.map_or(Ok(()), |name| dialog.SetFileName(PCWSTR(wide(name).as_ptr())))
    });
    path.map(PathBuf::from)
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

    fn preview_layout(&mut self, b: backup::Backup) {
        self.close_restore();
        self.end_rename(true);
        self.close_customize();
        let displays: Vec<_> = self.monitors.iter().map(|m| Display { screen: m.screen(), area: Area::new(m.work.x as f64, m.work.y as f64, m.work.w as f64, m.work.h as f64) }).collect();
        let preview = Preview::new(b, displays, dark_mode());
        let Some(m) = self.monitor_at(app::cursor()).or(self.monitors.first()) else { return };
        let (r, scale) = dialog::place(m, (WIDTH, HEIGHT), 2);
        let Some(hwnd) = dialog::open(RESTORE, "Load a Desk Space layout", r, true) else { return };
        let window = Window { hwnd, preview, scale, pressed: None };
        window.redraw();
        // A drive that doesn't answer must not hold up anything.
        let (files, to, about) = (window.preview.files(), self.controller.0 as isize, hwnd.0 as usize);
        std::thread::spawn(move || {
            let missing: Vec<String> = files.into_iter().filter(|f| !Path::new(f).exists()).collect();
            let lp = Box::into_raw(Box::new(missing));
            if unsafe { PostMessageW(Some(HWND(to as _)), WM_MISSING, WPARAM(about), LPARAM(lp as isize)) }.is_err() {
                drop(unsafe { Box::from_raw(lp) });
            }
        });
        self.restore = Some(window);
        dialog::show(hwnd);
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
            w.preview.focus = dialog::control(w.preview.controls(), id);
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
        // A display can be gone or new since the window opened.
        let screens = self.screens();
        fit(&mut self.layout, &screens);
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
    let point = dialog::point(lp);
    match msg {
        WM_NCHITTEST => return dialog::hit_title(hwnd, lp, |a, p| {
            let w = a.restore.as_ref()?;
            Some((p.1 as f64) < TITLE * w.scale && w.hit(p).is_none())
        }),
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
        WM_DPICHANGED => _ = with(|a| {
            let (scale, r) = dialog::moved_display(a, wp, lp, (WIDTH, HEIGHT));
            if let Some(w) = &mut a.restore {
                w.scale = scale;
                w.redraw();
                dialog::put(hwnd, r);
            }
        }),
        // Posted, because this one can arrive while the app is in use.
        WM_CLOSE => post(WM_CLOSE_RESTORE, hwnd),
        _ => return dialog::handle(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}
