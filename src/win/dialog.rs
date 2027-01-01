//! What the windows that we draw have in common, and the windows of Windows to pick a file.
use super::app::{self, with, App};
use super::theme::dark_mode;
use super::desktop::Monitor;
use super::{access, log, paint, wide};
use deskspace_core::raster::Canvas;
use deskspace_core::rect::Rect;
use deskspace_core::theme::{self, Theme};
use windows::core::{Interface, Result, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Opens a window, which isn't shown yet. Ones that stay open are in the taskbar. The others are in front
/// of everything, for as long as they are used.
pub fn open(class: PCWSTR, title: &str, r: Rect, stays: bool) -> Option<HWND> {
    let title = wide(title);
    let (ex, style) = if stays { (WS_EX_APPWINDOW, WS_SYSMENU | WS_MINIMIZEBOX) } else { (WS_EX_TOPMOST | WS_EX_TOOLWINDOW, WINDOW_STYLE(0)) };
    unsafe {
        let hwnd = CreateWindowExW(
            ex, class, PCWSTR(title.as_ptr()), style | WS_POPUP | WS_CLIPCHILDREN,
            r.x, r.y, r.w, r.h, None, None, Some(app::instance()), None,
        ).ok()?;
        _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND as *const _ as _, 4);
        // For the colors of text boxes.
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, dark_mode() as isize);
        for size in [ICON_BIG, ICON_SMALL].into_iter().filter(|_| stays) {
            SendMessageW(hwnd, WM_SETICON, Some(WPARAM(size as usize)), Some(LPARAM(paint::app_icon().0 as isize)));
        }
        Some(hwnd)
    }
}

pub fn show(hwnd: HWND) {
    unsafe {
        _ = ShowWindow(hwnd, SW_SHOW);
        _ = SetForegroundWindow(hwnd);
    }
}

/// The scale to draw a window of a size at, so that all of it fits on the display.
pub fn fit(work: Rect, scale: f64, (w, h): (f64, f64)) -> f64 {
    (scale * theme::now().windows_text).min(work.h as f64 / h).min(work.w as f64 / w)
}

pub fn pixels((w, h): (f64, f64), scale: f64) -> (i32, i32) {
    ((w * scale).round() as i32, (h * scale).round() as i32)
}

/// Where a window of a size goes on a display, and its scale. `above` is the part of the free room that is above it.
pub fn place(m: &Monitor, size: (f64, f64), above: i32) -> (Rect, f64) {
    let (work, scale) = (m.work, fit(m.work, m.scale, size));
    let (w, h) = pixels(size, scale);
    (Rect::new(work.x + (work.w - w) / 2, work.y + (work.h - h) / above, w, h), scale)
}

pub fn draw(hwnd: HWND, (w, h): (i32, i32), scale: f64, draw: impl FnOnce(&mut Canvas)) {
    let mut px = vec![0; (w * h * 4) as usize];
    draw(&mut Canvas { px: &mut px, w, h, scale });
    _ = paint::show(hwnd, w, h, &px);
}

/// The point that a message of the mouse is about.
pub fn point(lp: LPARAM) -> (i32, i32) {
    (lp.0 as i16 as i32, (lp.0 >> 16) as i16 as i32)
}

/// The control that a screen reader means.
pub fn control<C: std::fmt::Debug>(all: Vec<C>, id: i32) -> Option<C> {
    all.into_iter().find(|c| deskspace_core::access::id(&format!("{c:?}")) == id)
}

/// Answers WM_NCHITTEST. The top moves the window, where `is_title` says so.
pub unsafe fn hit_title(hwnd: HWND, lp: LPARAM, is_title: impl FnOnce(&App, (i32, i32)) -> Option<bool>) -> LRESULT {
    let (x, y) = point(lp);
    let mut p = POINT { x, y };
    _ = ScreenToClient(hwnd, &mut p);
    let title = with(|a| is_title(a, (p.x, p.y))).flatten() == Some(true);
    LRESULT(if title { HTCAPTION } else { HTCLIENT } as isize)
}

/// The scale after WM_DPICHANGED, and where the window goes.
pub unsafe fn moved_display(a: &App, wp: WPARAM, lp: LPARAM, size: (f64, f64)) -> (f64, Rect) {
    let r = *(lp.0 as *const RECT);
    let scale = (wp.0 & 0xffff) as f64 / 96.0;
    let work = a.monitor_at(((r.left + r.right) / 2, (r.top + r.bottom) / 2)).map(|m| m.work);
    let scale = work.map_or(scale * theme::now().windows_text, |work| fit(work, scale, size));
    let (w, h) = pixels(size, scale);
    (scale, Rect::new(r.left, r.top, w, h))
}

pub fn put(hwnd: HWND, r: Rect) {
    unsafe { _ = SetWindowPos(hwnd, None, r.x, r.y, r.w, r.h, SWP_NOZORDER | SWP_NOACTIVATE) };
}

/// What all of them do with a message.
pub unsafe fn handle(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint::paint_window(hwnd);
            return LRESULT(0);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_GETOBJECT => {
            if let Some(answer) = access::answer(hwnd, wp, lp) {
                return answer;
            }
        }
        WM_CTLCOLOREDIT => {
            // Asked while the text box paints, which can be while the app is in use.
            let t = Theme::of(GetWindowLongPtrW(hwnd, GWLP_USERDATA) != 0);
            let dc = HDC(wp.0 as _);
            SetTextColor(dc, app::colorref(t.text));
            SetBkColor(dc, app::colorref(t.control));
            SetDCBrushColor(dc, app::colorref(t.control));
            return LRESULT(GetStockObject(DC_BRUSH).0 as isize);
        }
        WM_NCDESTROY => paint::forget(hwnd),
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

/// Asks for a file or a folder. None if the user called it off. The app must not be borrowed.
pub unsafe fn pick(owner: HWND, title: &str, save: bool, options: FILEOPENDIALOGOPTIONS, prepare: impl FnOnce(&IFileDialog) -> Result<()>) -> Option<String> {
    let show = || -> Result<String> {
        let dialog: IFileDialog = if save {
            CoCreateInstance::<_, IFileSaveDialog>(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?.cast()?
        } else {
            CoCreateInstance::<_, IFileOpenDialog>(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?.cast()?
        };
        dialog.SetOptions(FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_NOCHANGEDIR | FOS_DONTADDTORECENT | options)?;
        dialog.SetTitle(PCWSTR(wide(title).as_ptr()))?;
        prepare(&dialog)?;
        dialog.Show(Some(owner))?;
        let path = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let out = String::from_utf16_lossy(path.as_wide());
        CoTaskMemFree(Some(path.0 as _));
        Ok(out)
    };
    match show() {
        Ok(path) => Some(path),
        Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => None,
        Err(e) => {
            log::add(&format!("Picking a file: {e}"));
            None
        }
    }
}

pub unsafe fn pick_folder(owner: HWND, title: &str) -> Option<String> {
    pick(owner, title, false, FOS_PICKFOLDERS, |_| Ok(()))
}
