//! The window of a Space's menu, in the look of the Customize panel.
use super::app::{self, post, with, App, MENU, WM_CLOSE_MENU};
use super::customize::dark_mode;
use super::paint;
use deskspace_core::geometry;
use deskspace_core::menu::{self, Item};
use deskspace_core::raster::Canvas;
use deskspace_core::rect::Rect;
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Menu {
    hwnd: HWND,
    pub id: String,
    size: (i32, i32),
    scale: f64,
    dark: bool,
    hot: Option<Item>,
}

impl Menu {
    fn redraw(&self) {
        let (w, h) = self.size;
        let mut px = vec![0; (w * h * 4) as usize];
        menu::draw(&mut Canvas { px: &mut px, w, h, scale: self.scale }, &mut paint::Ink, self.dark, self.hot);
        _ = paint::show(self.hwnd, w, h, &px);
    }

    fn set_hot(&mut self, hot: Option<Item>) {
        if self.hot != hot {
            self.hot = hot;
            self.redraw();
        }
    }
}

impl App {
    /// Opens the menu of a Space at a point, or below the button on its header.
    pub fn open_menu(&mut self, id: &str, at: Option<(i32, i32)>) {
        self.close_popups();
        self.end_rename(true);
        let Some((space, work, scale)) = self.view_place(id) else { return };
        let button = geometry::button_area(space.w as f64 / scale, space.h as f64 / scale).filter(|_| at.is_none()).map(|b| {
            let px = |v: f64| (v * scale).round() as i32;
            Rect::new(space.x + px(b.x), space.y + px(b.y), px(b.w), px(b.h))
        });
        let r = menu::place(at.unwrap_or((space.x, space.y)), button, work, scale);
        let hwnd = unsafe {
            let created = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW, MENU, w!("Desk Space menu"), WS_POPUP,
                r.x, r.y, r.w, r.h, None, None, Some(app::instance()), None,
            );
            let Ok(hwnd) = created else { return };
            _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND as *const _ as _, 4);
            hwnd
        };
        let m = Menu { hwnd, id: id.into(), size: (r.w, r.h), scale, dark: dark_mode(), hot: None };
        m.redraw();
        self.menu = Some(m);
        unsafe {
            _ = ShowWindow(hwnd, SW_SHOW);
            _ = SetForegroundWindow(hwnd);
        }
    }

    pub fn close_menu(&mut self) {
        if let Some(m) = self.menu.take() {
            app::destroy(m.hwnd);
            self.menu_closed = Some((m.id, Instant::now()));
            self.update_buttons();
        }
    }

    /// Whether the menu of a Space is open, or was closed by the click that is now being handled.
    pub fn menu_was_open(&self, id: &str) -> bool {
        let just_now = |(closed, at): &(String, Instant)| closed == id && at.elapsed() < Duration::from_millis(250);
        self.menu.as_ref().is_some_and(|m| m.id == id) || self.menu_closed.as_ref().is_some_and(just_now)
    }

    pub fn menu_lost_focus(&mut self, hwnd: isize) {
        if self.menu.as_ref().is_some_and(|m| m.hwnd.0 as isize == hwnd) {
            self.close_menu();
        }
    }

    fn choose(&mut self, item: Item) {
        let Some(id) = self.menu.as_ref().map(|m| m.id.clone()) else { return };
        self.close_menu();
        match item {
            Item::Customize => self.open_customize(&id),
            Item::Delete => self.delete(&id),
        }
    }

    fn menu_key(&mut self, key: VIRTUAL_KEY) {
        let Some(m) = &mut self.menu else { return };
        match (key, m.hot) {
            (VK_ESCAPE, _) => self.close_menu(),
            (VK_DOWN | VK_TAB, hot) => m.set_hot(Some(Item::step(hot, 1))),
            (VK_UP, hot) => m.set_hot(Some(Item::step(hot, -1))),
            (VK_RETURN | VK_SPACE, Some(item)) => self.choose(item),
            _ => {}
        }
    }
}

fn item_at(m: &Menu, lp: LPARAM) -> Option<Item> {
    let (x, y) = (lp.0 as i16, (lp.0 >> 16) as i16);
    Item::at(x as f64 / m.scale, y as f64 / m.scale)
}

pub unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => paint::paint_window(hwnd),
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEMOVE => {
            app::track_leave(hwnd);
            with(|a| {
                if let Some(m) = &mut a.menu {
                    m.set_hot(item_at(m, lp));
                }
            });
        }
        WM_MOUSELEAVE => _ = with(|a| {
            if let Some(m) = &mut a.menu {
                m.set_hot(None);
            }
        }),
        WM_LBUTTONUP | WM_RBUTTONUP => _ = with(|a| {
            if let Some(item) = a.menu.as_ref().and_then(|m| item_at(m, lp)) {
                a.choose(item);
            }
        }),
        WM_KEYDOWN => _ = with(|a| a.menu_key(VIRTUAL_KEY(wp.0 as u16))),
        // Posted, because this one can arrive while the app is in use.
        WM_ACTIVATE if wp.0 & 0xffff == 0 => post(WM_CLOSE_MENU, hwnd),
        WM_CLOSE => post(WM_CLOSE_MENU, hwnd),
        WM_NCDESTROY => {
            paint::forget(hwnd);
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}
