//! Reads the theme, the contrast colors and the text size of Windows, and shows a change of them everywhere.
use super::app::App;
use super::customize::system_is_dark;
use deskspace_core::layout::Layout;
use deskspace_core::theme::{self, Choice, Contrast, Now, TextSize};
use windows::core::{w, PCSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{GetSysColor, InvalidateRect, COLOR_HIGHLIGHT, COLOR_WINDOW, COLOR_WINDOWTEXT, SYS_COLOR_INDEX};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Whether our own windows are dark.
pub fn dark_mode() -> bool {
    match theme::now().choice {
        Some(c) => c == Choice::Dark,
        None => system_is_dark(),
    }
}

fn contrast() -> Option<Contrast> {
    let size = size_of::<HIGHCONTRASTW>() as u32;
    let mut c = HIGHCONTRASTW { cbSize: size, ..Default::default() };
    unsafe {
        SystemParametersInfoW(SPI_GETHIGHCONTRAST, size, Some(&mut c as *mut _ as _), Default::default()).ok()?;
        let color = |i: SYS_COLOR_INDEX| {
            let c = GetSysColor(i);
            0xFF000000 | (c & 255) << 16 | c & 0xFF00 | (c >> 16) & 255
        };
        let on = c.dwFlags.0 & HCF_HIGHCONTRASTON.0 != 0;
        on.then(|| Contrast { back: color(COLOR_WINDOW), text: color(COLOR_WINDOWTEXT), accent: color(COLOR_HIGHLIGHT) })
    }
}

/// How much larger Windows makes text, from 1 to 2.25.
fn windows_text() -> f64 {
    let (mut percent, mut size) = (100u32, 4u32);
    let key = w!(r"Software\Microsoft\Accessibility");
    unsafe { _ = RegGetValueW(HKEY_CURRENT_USER, key, w!("TextScaleFactor"), RRF_RT_REG_DWORD, None, Some(&mut percent as *mut _ as _), Some(&mut size)) };
    percent.clamp(100, 225) as f64 / 100.0
}

/// Notes how things look now. Returns whether that changed.
pub fn read(l: &Layout) -> bool {
    let changed = theme::set(Now { choice: l.theme, contrast: contrast(), text: TextSize::factor(l.text_size), windows_text: windows_text() });
    if changed {
        unsafe { menus(l.theme) };
    }
    changed
}

/// Gives the menus the same theme. There is no documented way to ask for this, so nothing depends on it.
unsafe fn menus(choice: Option<Choice>) {
    let Ok(library) = LoadLibraryW(w!("uxtheme.dll")) else { return };
    if let Some(set_preferred_app_mode) = GetProcAddress(library, PCSTR(135 as _)) {
        let set: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(set_preferred_app_mode);
        set(match choice {
            None => 1, // Like Windows
            Some(Choice::Dark) => 2,
            Some(Choice::Light) => 3,
        });
    }
    if let Some(flush_menu_themes) = GetProcAddress(library, PCSTR(136 as _)) {
        let flush: unsafe extern "system" fn() = std::mem::transmute(flush_menu_themes);
        flush();
    }
}

/// Tells a window with text boxes about the theme, which it needs while the app is in use.
pub fn color_boxes(hwnd: HWND, dark: bool) {
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, dark as isize);
        let mut child = GetWindow(hwnd, GW_CHILD).ok();
        while let Some(c) = child {
            _ = InvalidateRect(Some(c), None, true);
            child = GetWindow(c, GW_HWNDNEXT).ok();
        }
    }
}

impl App {
    /// Follows a change of the theme or the text size, here or in Windows.
    pub fn follow_theme(&mut self) {
        if !read(&self.layout) {
            return;
        }
        // These are only open for a moment.
        self.close_customize();
        self.end_rename(true);
        self.close_finder(false);
        self.color_rules();
        self.color_profiles();
        self.color_restore();
        self.fit_settings();
        self.sync(true);
        self.read_items();
        self.place_items();
    }
}
