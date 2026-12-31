//! The window that searches all items. It closes when another window comes to the front.
use super::access;
use super::app::{self, post, with, App, FINDER, WM_CLOSE_FINDER};
use super::theme::dark_mode;
use super::icons::Item;
use super::pictures::Shape;
use super::textbox::TextBox;
use super::{log, outside, paint};
use deskspace_core::access::Node;
use deskspace_core::finder::{self, Hit, HEIGHT, PICTURE, TYPED, WIDTH};
use deskspace_core::theme::{self, Theme};
use deskspace_core::raster::Canvas;
use deskspace_core::rect::Rect;
use deskspace_core::tile::Tile;
use deskspace_core::{origin, shows};
use std::collections::{HashMap, HashSet};
use windows::core::{w, Result};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Controls::EM_SETCUEBANNER;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{IShellDispatch4, Shell};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Comes before the ID of a Space that was found. No file has such a name.
const SPACE: &str = "|";

pub struct Finder {
    pub hwnd: HWND,
    edit: TextBox,
    list: finder::Finder,
    scale: f64,
    /// The pictures of items, by name. None while one is loaded.
    pictures: HashMap<String, Option<Tile>>,
    /// The window that was in front before.
    before: HWND,
    /// Where the pointer was last, because a new window under it also gets a message.
    pointer: (i32, i32),
}

/// What to do with an item that was found.
#[derive(Clone, Copy, PartialEq)]
pub enum Act {
    Open,
    /// Shows it on the desktop.
    Show,
    /// Shows it in File Explorer.
    Reveal,
}

impl Finder {
    fn px(&self, v: f64) -> i32 {
        (v * self.scale).round() as i32
    }

    fn redraw(&self) {
        let (w, h) = (self.px(WIDTH), self.px(HEIGHT));
        let mut px = vec![0; (w * h * 4) as usize];
        self.list.draw(&mut Canvas { px: &mut px, w, h, scale: self.scale }, &mut paint::Ink);
        let side = self.px(PICTURE);
        for (n, hit) in self.list.rows() {
            if let Some(Some(t)) = self.pictures.get(&hit.name) {
                let (x, y) = self.list.picture(n);
                t.draw(&mut px, w, h, self.px(x) + (side - t.w) / 2, self.px(y) + (side - t.h) / 2);
            }
        }
        _ = paint::show(self.hwnd, w, h, &px);
    }

    fn row_at(&self, (x, y): (i32, i32)) -> Option<usize> {
        self.list.hit(x as f64 / self.scale, y as f64 / self.scale)
    }
}

impl App {
    /// What a screen reader learns about the window, and its scale.
    pub fn finder_parts(&self, hwnd: HWND) -> Option<(f64, Vec<Node>)> {
        self.finder.as_ref().filter(|w| w.hwnd == hwnd).map(|w| (w.scale, w.list.nodes()))
    }

    /// Opens the search, or closes it again.
    pub fn open_finder(&mut self) {
        if self.finder.is_some() {
            return self.close_finder(true);
        }
        if self.drag.is_some() || self.is_drawing() || self.items.is_carrying() {
            return;
        }
        let before = unsafe { GetForegroundWindow() };
        self.end_rename(true);
        self.close_customize();
        let Some(m) = self.monitor_at(app::cursor()).or(self.monitors.first()) else { return };
        let (work, dark) = (m.work, dark_mode());
        let scale = (m.scale * theme::now().larger()).min(work.h as f64 / HEIGHT).min(work.w as f64 / WIDTH);
        let px = |v: f64| (v * scale).round() as i32;
        let (w, h) = (px(WIDTH), px(HEIGHT));
        let list = finder::Finder::new(self.all_items(), dark);
        unsafe {
            let created = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW, FINDER, w!("Desk Space Search"), WS_POPUP | WS_CLIPCHILDREN,
                work.x + (work.w - w) / 2, work.y + (work.h - h) / 3, w, h, None, None, Some(app::instance()), None,
            );
            let Ok(hwnd) = created else { return };
            _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND as *const _ as _, 4);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, dark as isize);
            let area = Rect::new(px(TYPED.x), px(TYPED.y), px(TYPED.w), px(TYPED.h));
            let Some(edit) = TextBox::new(hwnd, "Search all items", "", area, 15.0, scale, 0) else { return app::destroy(hwnd) };
            let hint = w!("Search all items");
            SendMessageW(edit.hwnd, EM_SETCUEBANNER, Some(WPARAM(1)), Some(LPARAM(hint.0 as isize)));
            let field = edit.hwnd;
            self.finder = Some(Finder { hwnd, edit, list, scale, pictures: HashMap::new(), before, pointer: app::cursor() });
            self.show_found();
            _ = ShowWindow(hwnd, SW_SHOW);
            _ = SetForegroundWindow(hwnd);
            _ = SetFocus(Some(field));
        }
    }

    /// `back` brings the window to the front that was there before.
    pub fn close_finder(&mut self, back: bool) {
        let Some(f) = self.finder.take() else { return };
        if back {
            unsafe { _ = SetForegroundWindow(f.before) };
        }
        app::destroy(f.hwnd);
        self.trim_later();
    }

    /// Another window came to the front.
    pub fn finder_left(&mut self, hwnd: isize) {
        if self.finder.as_ref().is_some_and(|f| f.hwnd.0 as isize == hwnd && f.hwnd != unsafe { GetForegroundWindow() }) {
            self.close_finder(false);
        }
    }

    /// What to say about the row that the keyboard is at, while it is in the box.
    pub fn finder_says(&self, focus: HWND) -> Option<(HWND, String)> {
        self.finder.as_ref().filter(|f| f.edit.hwnd == focus).map(|f| (f.hwnd, f.list.spoken()))
    }

    /// Does what a screen reader asked for with a row.
    pub fn serve_finder(&mut self, what: usize, hwnd: HWND, id: i32) {
        let Some(f) = self.finder.as_mut().filter(|f| f.hwnd == hwnd) else { return };
        let row = f.list.rows().map(|r| r.0).find(|n| deskspace_core::access::id(&format!("{n:?}")) == id);
        let Some(row) = row else { return };
        f.list.selected = row;
        f.redraw();
        if what == access::OPEN {
            self.use_found(Act::Open);
        }
    }

    /// All items, and where they are.
    fn all_items(&self) -> Vec<Hit> {
        let place = |name: &str, outside: bool, missing: bool| {
            let Some(s) = self.home(name).filter(|s| !s.hidden || outside) else { return "On the desktop".into() };
            let mut place = if s.name.is_empty() { "In a Space without a name".into() } else { format!("In {}", s.name) };
            if missing {
                place += ", but the file isn't there now";
            } else if origin::is_app(name) {
                // It has no folder.
            } else if let Some((folder, _)) = name.rsplit_once('\\').filter(|_| outside) {
                place += &format!(", from {folder}");
            }
            place
        };
        // Not twice, if it is on the desktop or in another Space too.
        let spaces = self.layout.spaces.iter().filter(|s| !s.hidden).map(|s| {
            let label = if s.name.is_empty() { "Space without a name" } else { &s.name };
            Hit { name: format!("{SPACE}{}", s.id), label: label.into(), place: "Space".into() }
        });
        let own: HashSet<_> = self.each_item().filter(|i| shows::space(&i.name).is_none()).map(|i| i.name.to_lowercase()).collect();
        let mut shown = HashSet::new();
        let first = |i: &&Item| shows::space(&i.name).is_none() || !own.contains(&shows::real(&i.name).to_lowercase()) && shown.insert(shows::real(&i.name).to_lowercase());
        self.each_item().filter(first).map(|i| Hit { name: i.name.clone(), label: i.label.clone(), place: place(&i.name, i.outside, i.missing) }).chain(spaces).collect()
    }

    /// Draws what shows, and loads the pictures that it needs.
    fn show_found(&mut self) {
        let Some(f) = &mut self.finder else { return };
        let new: Vec<_> = f.list.rows().map(|(_, h)| h.name.clone()).filter(|n| !f.pictures.contains_key(n)).collect();
        f.pictures.extend(new.iter().map(|n| (n.clone(), None)));
        let shape = Shape::Small(f.px(PICTURE));
        f.redraw();
        self.load_for(&new, shape);
    }

    pub fn found_picture(&mut self, name: String, size: i32, tile: Tile) {
        if let Some(f) = self.finder.as_mut().filter(|f| f.px(PICTURE) == size) {
            f.pictures.insert(name, Some(tile));
        }
    }

    pub fn redraw_finder(&self) {
        if let Some(f) = &self.finder {
            f.redraw();
        }
    }

    fn typed(&mut self) {
        if let Some(f) = &mut self.finder {
            f.list.search(&f.edit.text());
            self.show_found();
        }
    }

    fn turn_list(&mut self, change: impl FnOnce(&mut finder::Finder)) {
        if let Some(f) = &mut self.finder {
            change(&mut f.list);
            self.show_found();
        }
    }

    /// Does something with the selected item. Closes the search.
    fn use_found(&mut self, act: Act) {
        let Some(name) = self.finder.as_ref().and_then(|f| f.list.chosen()).map(|h| h.name.clone()) else { return };
        self.close_finder(false);
        if let Some(id) = name.strip_prefix(SPACE) {
            return self.show_space(id, act == Act::Open);
        }
        let Some((pidl, missing)) = self.each_item().find(|i| i.name == name).map(|i| (i.pidl.clone(), i.missing)) else { return };
        match act {
            // There is nothing to open, but its menu in the Space helps to find it.
            Act::Open if !missing => self.open_item(&name),
            Act::Reveal if !missing => outside::reveal(pidl),
            _ if self.shows_items() => self.show_item(&name),
            _ if !missing => outside::reveal(pidl),
            _ => {}
        }
    }

    /// Shows a Space on the desktop. Its menu is the way to change it without a mouse.
    fn show_space(&mut self, id: &str, menu: bool) {
        if !self.spaces_shown {
            self.toggle_spaces();
        }
        self.come_to_front();
        let Some((key, r)) = self.views.iter().find(|v| v.id == id).map(|v| (v.key, v.rect)) else { return };
        if menu {
            app::post_menu(self.controller, key, true);
        } else {
            self.enter_space(key);
        }
        if !self.is_desktop_at((r.x + r.w / 2, r.y + r.h / 2)) {
            show_desktop();
        }
    }

    /// Shows an item on the desktop and selects it, also if its Space is hidden.
    fn show_item(&mut self, name: &str) {
        if self.home(name).is_some_and(|s| s.hidden) && self.items.is_outside(name) || self.layout.no_loose && self.home(name).is_none_or(|s| s.hidden) {
            // This profile doesn't show it.
            self.switch_profile(deskspace_core::profiles::EVERYTHING);
        }
        if !self.spaces_shown && self.home(name).is_some_and(|s| !s.hidden) {
            self.toggle_spaces();
        }
        self.come_to_front();
        if let Some(at) = self.point_out(name) {
            if !self.is_desktop_at(at) {
                show_desktop();
            }
        }
    }
}

/// Puts all windows out of the way, like Windows+D.
fn show_desktop() {
    std::thread::spawn(|| unsafe {
        _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let show = || -> Result<()> { CoCreateInstance::<_, IShellDispatch4>(&Shell, None, CLSCTX_ALL)?.ToggleDesktop() };
        if let Err(e) = show() {
            log::add(&format!("The desktop could not be shown: {e}"));
        }
        CoUninitialize();
    });
}

fn is_down(key: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(key.0 as i32) < 0 }
}

/// Handles the keys that aren't for the text.
pub fn finder_key(msg: &MSG) -> bool {
    let key = VIRTUAL_KEY(msg.wParam.0 as u16);
    with(|a| {
        if !a.finder.as_ref().is_some_and(|f| f.edit.hwnd == msg.hwnd) {
            return false;
        }
        match key {
            VK_ESCAPE => a.close_finder(true),
            VK_RETURN if is_down(VK_CONTROL) => a.use_found(Act::Show),
            VK_RETURN if is_down(VK_SHIFT) => a.use_found(Act::Reveal),
            VK_RETURN => a.use_found(Act::Open),
            VK_UP => a.turn_list(|l| l.step(-1)),
            VK_DOWN => a.turn_list(|l| l.step(1)),
            VK_PRIOR => a.turn_list(|l| l.step(-l.page())),
            VK_NEXT => a.turn_list(|l| l.step(l.page())),
            VK_TAB => {}
            _ => return false,
        }
        true
    })
    .unwrap_or(false)
}

/// Shows what can be done with the selected item. The app must not be borrowed, because messages keep
/// arriving while the menu is open.
unsafe fn show_menu(hwnd: HWND, (x, y): (i32, i32)) {
    let Ok(menu) = CreatePopupMenu() else { return };
    let acts = [(Act::Open, w!("Open")), (Act::Show, w!("Show on the desktop")), (Act::Reveal, w!("Show in File Explorer"))];
    for (i, (_, text)) in acts.iter().enumerate() {
        _ = AppendMenuW(menu, MF_STRING, i + 1, *text);
    }
    let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, x, y, None, hwnd, None);
    _ = DestroyMenu(menu);
    if let Some((act, _)) = (cmd.0 as usize).checked_sub(1).and_then(|i| acts.get(i)) {
        with(|a| a.use_found(*act));
    }
}

/// Selects the row at a point of the window. Returns whether there is one.
fn select_at(p: (i32, i32)) -> bool {
    let selected = with(|a| {
        let f = a.finder.as_mut()?;
        let row = f.row_at(p)?;
        if std::mem::replace(&mut f.list.selected, row) != row {
            f.redraw();
        }
        Some(())
    });
    selected.flatten().is_some()
}

pub unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let point = (lp.0 as i16 as i32, (lp.0 >> 16) as i16 as i32);
    match msg {
        WM_PAINT => paint::paint_window(hwnd),
        WM_ERASEBKGND => return LRESULT(1),
        WM_GETOBJECT => return access::answer(hwnd, wp, lp).unwrap_or_else(|| DefWindowProcW(hwnd, msg, wp, lp)),
        WM_ACTIVATE if wp.0 & 0xffff == WA_INACTIVE as usize => post(WM_CLOSE_FINDER, hwnd),
        WM_ACTIVATE => {
            // The box gets the keyboard.
            if let Ok(edit) = GetWindow(hwnd, GW_CHILD) {
                _ = SetFocus(Some(edit));
            }
        }
        WM_MOUSEMOVE => {
            let now = app::cursor();
            let moved = with(|a| a.finder.as_mut().is_some_and(|f| std::mem::replace(&mut f.pointer, now) != now));
            if moved == Some(true) {
                select_at(point);
            }
        }
        WM_LBUTTONUP if select_at(point) => _ = with(|a| a.use_found(Act::Open)),
        WM_RBUTTONUP if select_at(point) => show_menu(hwnd, app::cursor()),
        WM_MOUSEWHEEL => {
            let by = (wp.0 >> 16) as i16 as isize;
            with(|a| a.turn_list(|l| l.scroll(-by.signum() * 3)));
        }
        WM_COMMAND if (wp.0 >> 16) as u32 == EN_CHANGE => _ = with(App::typed),
        WM_CTLCOLOREDIT => {
            // Asked while the text box paints, which can be while the app is in use.
            let t = Theme::of(GetWindowLongPtrW(hwnd, GWLP_USERDATA) != 0);
            let dc = HDC(wp.0 as _);
            SetTextColor(dc, app::colorref(t.text));
            SetBkColor(dc, app::colorref(t.control));
            SetDCBrushColor(dc, app::colorref(t.control));
            return LRESULT(GetStockObject(DC_BRUSH).0 as isize);
        }
        WM_CLOSE => post(WM_CLOSE_FINDER, hwnd),
        WM_NCDESTROY => {
            paint::forget(hwnd);
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}
