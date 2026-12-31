//! A box to type in, for the name of a Space, a search and the code of a color.
use super::{access, app, from_wide, paint, wide};
use deskspace_core::rect::Rect;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{DeleteObject, HFONT};
use windows::Win32::UI::Controls::{EM_SETMARGINS, EM_SETSEL};
use windows::Win32::UI::WindowsAndMessaging::*;

/// The window closes with its parent, or with `destroy`. The font goes with this, so after the window.
pub struct TextBox {
    pub hwnd: HWND,
    font: HFONT,
}

impl TextBox {
    /// Opens a box with all of its text selected. `name` is what a screen reader calls it. `style` adds to
    /// what every box has.
    #[allow(clippy::too_many_arguments)]
    pub fn new(parent: HWND, name: &str, text: &str, r: Rect, size: f64, scale: f64, style: i32) -> Option<Self> {
        let text = wide(text);
        unsafe {
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0), w!("EDIT"), PCWSTR(text.as_ptr()), WS_CHILD | WS_VISIBLE | WINDOW_STYLE((ES_AUTOHSCROLL | style) as u32),
                r.x, r.y, r.w, r.h, Some(parent), None, Some(app::instance()), None,
            ).ok()?;
            let font = paint::font(paint::NORMAL, size, scale);
            SendMessageW(hwnd, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
            // The font brings margins of its own, which would shift the text.
            SendMessageW(hwnd, EM_SETMARGINS, Some(WPARAM((EC_LEFTMARGIN | EC_RIGHTMARGIN) as usize)), Some(LPARAM(0)));
            SendMessageW(hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
            access::name_box(hwnd, name);
            Some(Self { hwnd, font })
        }
    }

    pub fn text(&self) -> String {
        unsafe {
            let mut buf = vec![0u16; GetWindowTextLengthW(self.hwnd) as usize + 1];
            GetWindowTextW(self.hwnd, &mut buf);
            from_wide(&buf)
        }
    }
}

impl Drop for TextBox {
    fn drop(&mut self) {
        unsafe { _ = DeleteObject(self.font.into()) };
    }
}
