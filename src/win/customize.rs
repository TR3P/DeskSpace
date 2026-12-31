//! The window of the Customize panel. Every change shows on the real Spaces at once.
use super::access;
use super::theme::dark_mode;
use super::app::{post, with, App, CUSTOMIZE, WM_CLOSE_PANEL, WM_END_HEX};
use super::textbox::TextBox;
use super::{app, paint};
use deskspace_core::access::Node;
use deskspace_core::history::State;
use deskspace_core::color::{from_hex, to_hex};
use deskspace_core::panel::{self, Control, Panel};
use deskspace_core::theme::{self, Theme};
use deskspace_core::raster::Canvas;
use deskspace_core::rect::Rect;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Controls::{EM_LIMITTEXT, WM_MOUSELEAVE};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Customize {
    pub hwnd: HWND,
    id: String,
    panel: Panel,
    size: (i32, i32),
    scale: f64,
    /// The control that is being dragged.
    dragging: Option<Control>,
    typing: Option<Typing>,
    /// How it was when the panel was opened. All that is done in it is one step to undo.
    before: State,
}

/// The text box over the hex code, while it is used.
struct Typing {
    edit: TextBox,
    /// What Esc goes back to.
    before: Option<[u8; 3]>,
}

/// Whether Windows shows apps in its dark theme.
pub fn system_is_dark() -> bool {
    let (mut light, mut size) = (1u32, 4u32);
    unsafe {
        _ = RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut light as *mut _ as _),
            Some(&mut size),
        )
    };
    light == 0
}

impl Customize {
    fn redraw(&self) {
        let (w, h) = self.size;
        let mut px = vec![0; (w * h * 4) as usize];
        self.panel.draw(&mut Canvas { px: &mut px, w, h, scale: self.scale }, &mut paint::Ink);
        _ = paint::show(self.hwnd, w, h, &px);
    }

    fn point(&self, lp: LPARAM) -> (f64, f64) {
        let (x, y) = (lp.0 as i16, (lp.0 >> 16) as i16);
        (x as f64 / self.scale, y as f64 / self.scale)
    }
}

impl App {
    /// What a screen reader learns about the window, and its scale.
    pub fn panel_parts(&self, hwnd: HWND) -> Option<(f64, Vec<Node>)> {
        self.customize.as_ref().filter(|w| w.hwnd == hwnd).map(|w| (w.scale, w.panel.nodes()))
    }

    pub fn focus_panel(&mut self, hwnd: HWND, id: i32) {
        if let Some(w) = self.customize.as_mut().filter(|w| w.hwnd == hwnd) {
            let all = w.panel.controls();
            w.panel.focus = all.into_iter().find(|c| deskspace_core::access::id(&format!("{c:?}")) == id);
            w.redraw();
        }
    }

    pub fn open_customize(&mut self, id: &str) {
        self.close_customize();
        self.end_rename(true);
        let Some((rect, work, scale)) = self.view_place(id) else { return };
        let Some(space) = self.layout.space(id) else { return };
        let mut panel = Panel::new(space.appearance.rgb(), self.layout.look.clone(), dark_mode());
        (panel.icon_size, panel.symbol) = (space.appearance.icon_size, space.appearance.symbol);
        let (dark, scale) = (panel.dark, panel::fit(work, scale * theme::now().windows_text));
        let r = panel::place(rect, work, scale, panel.height());
        let title = super::wide(&format!("Customize {}", space.name));
        let hwnd = unsafe {
            let created = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW, CUSTOMIZE, PCWSTR(title.as_ptr()), WS_POPUP | WS_CLIPCHILDREN,
                r.x, r.y, r.w, r.h, None, None, Some(app::instance()), None,
            );
            let Ok(hwnd) = created else { return };
            _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND as *const _ as _, 4);
            hwnd
        };
        let c = Customize { hwnd, id: id.into(), panel, size: (r.w, r.h), scale, dragging: None, typing: None, before: State::of(&self.layout) };
        c.redraw();
        self.customize = Some(c);
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, dark as isize);
            _ = ShowWindow(hwnd, SW_SHOW);
            _ = SetForegroundWindow(hwnd);
        }
    }

    pub fn close_customize(&mut self) {
        self.end_hex(true);
        if let Some(c) = self.customize.take() {
            app::destroy(c.hwnd);
            self.small = Vec::new();
            self.history.note(c.before, &self.layout);
            self.save();
        }
    }

    /// Shows the panel's color on its Space, and its look on all of them.
    fn apply_look(&mut self) {
        let Some(c) = &self.customize else { return };
        let (id, color, look) = (c.id.clone(), c.panel.color(), c.panel.look.clone());
        let (size, symbol) = (c.panel.icon_size, c.panel.symbol);
        if let Some(s) = self.layout.space_mut(&id) {
            s.appearance.set_rgb(color);
            s.appearance.symbol = symbol;
            if std::mem::replace(&mut s.appearance.icon_size, size) != size {
                self.icon_size_changed(&id);
            }
        }
        let before = std::mem::replace(&mut self.layout.look, look);
        if before.blur_strength != self.layout.look.blur_strength {
            self.blur_wallpaper();
        }
        self.redraw_spaces(if before == self.layout.look { Some(&id) } else { None });
    }

    fn use_control(&mut self, control: Control) {
        let Some(c) = &mut self.customize else { return };
        match control {
            // Closes it, and the keys, such as Ctrl+Z, go to the desktop.
            Control::Close => return self.come_to_front(),
            Control::Hex => return self.start_hex(),
            Control::CustomColor => {
                c.panel.pick_custom();
                self.apply_look();
            }
            Control::Style(s) => {
                c.panel.look.style = s;
                self.apply_look();
            }
            Control::Color(i) => {
                c.panel.pick_color(i);
                self.apply_look();
            }
            Control::Size(size) => {
                c.panel.icon_size = size;
                self.apply_look();
            }
            Control::Symbol(symbol) => {
                c.panel.symbol = symbol;
                self.apply_look();
            }
            Control::Tab(tab) => c.panel.turn_to(tab),
            Control::ResetSpace => {
                c.panel.reset_space();
                self.apply_look();
            }
            Control::ResetAll => {
                c.panel.reset_all();
                self.apply_look();
            }
            Control::Shade | Control::Hue | Control::Blur | Control::Tint | Control::Border => return,
        }
        self.save();
        self.fit_customize();
        self.redraw_customize();
    }

    /// Makes room for the color picker, or takes it away. The panel stays inside its display.
    fn fit_customize(&mut self) {
        let Some((_, work, _)) = self.customize.as_ref().and_then(|c| self.view_place(&c.id)) else { return };
        let Some(c) = &mut self.customize else { return };
        let h = (c.panel.height() * c.scale).round() as i32;
        if h == c.size.1 {
            return;
        }
        c.size.1 = h;
        let mut r = RECT::default();
        unsafe {
            _ = GetWindowRect(c.hwnd, &mut r);
            let y = r.top.min(work.bottom() - h).max(work.y);
            _ = SetWindowPos(c.hwnd, None, r.left, y, c.size.0, h, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }

    fn redraw_customize(&self) {
        if let Some(c) = &self.customize {
            c.redraw();
        }
    }

    /// Changes the panel, and shows it if `change` says that something changed.
    fn adjust(&mut self, change: impl FnOnce(&mut Panel) -> bool) {
        let Some(c) = &mut self.customize else { return };
        if change(&mut c.panel) {
            c.redraw();
            self.apply_look();
        }
    }

    /// Puts a text box over the hex code.
    fn start_hex(&mut self) {
        self.end_hex(true);
        let Some(c) = &mut self.customize else { return };
        let before = c.panel.color();
        let text = before.map_or(String::new(), to_hex);
        let (a, px) = (c.panel.hex_text(), |v: f64| (v * c.scale).round() as i32);
        unsafe {
            let r = Rect::new(px(a.x), px(a.y), px(a.w), px(a.h));
            let Some(edit) = TextBox::new(c.hwnd, "Code of the color", &text, r, 14.0, c.scale, ES_UPPERCASE) else { return };
            let field = edit.hwnd;
            SendMessageW(field, EM_LIMITTEXT, Some(WPARAM(16)), None);
            c.typing = Some(Typing { edit, before });
            c.panel.typing = true;
            c.panel.focus = None;
            c.redraw();
            _ = SetFocus(Some(field));
        }
    }

    /// Closes the text box. Keeps the color that was typed, or goes back to the one before.
    fn end_hex(&mut self, keep: bool) {
        let Some(c) = &mut self.customize else { return };
        let Some(t) = c.typing.take() else { return };
        let color = if keep { from_hex(&t.edit.text()).or(c.panel.color()) } else { t.before };
        app::destroy(t.edit.hwnd);
        c.panel.typing = false;
        if c.panel.color() != color {
            c.panel.set_color(color);
            self.apply_look();
        }
        self.save();
        self.redraw_customize();
    }

    /// Shows a color as soon as all of its code is there.
    fn hex_typed(&mut self) {
        let Some(t) = self.customize.as_ref().and_then(|c| c.typing.as_ref()) else { return };
        let text = t.edit.text();
        // Three digits are a code too, but probably the start of a longer one.
        let color = from_hex(&text).filter(|_| text.trim().trim_start_matches('#').len() == 6);
        self.adjust(|p| {
            let changed = color.is_some() && p.color() != color;
            if changed {
                p.set_color(color);
            }
            changed
        });
    }

    pub fn hex_lost_focus(&mut self, edit: isize) {
        if self.customize.as_ref().and_then(|c| c.typing.as_ref()).is_some_and(|t| t.edit.hwnd.0 as isize == edit) {
            self.end_hex(true);
        }
    }

    /// Moves the keyboard to another control. The hex code is ready to type in once it gets there.
    fn step_focus(&mut self, by: isize) {
        let Some(c) = &mut self.customize else { return };
        c.panel.step_focus(by);
        if c.panel.focus == Some(Control::Hex) {
            return self.start_hex();
        }
        c.redraw();
    }

    fn panel_mouse_move(&mut self, lp: LPARAM) {
        let Some(c) = &mut self.customize else { return };
        let (x, y) = c.point(lp);
        if let Some(control) = c.dragging {
            return self.adjust(|p| p.drag(control, x, y));
        }
        let hot = c.panel.hit(x, y);
        if c.panel.hot != hot {
            c.panel.hot = hot;
            c.redraw();
        }
    }

    fn panel_mouse_down(&mut self, lp: LPARAM) {
        self.end_hex(true);
        let Some(c) = &mut self.customize else { return };
        // A click on the panel doesn't take the keyboard out of the text box by itself.
        unsafe { _ = SetFocus(Some(c.hwnd)) };
        let (x, y) = c.point(lp);
        let hit = c.panel.hit(x, y);
        c.panel.focus = None;
        if let Some(control) = hit.filter(|c| c.is_dragged()) {
            c.dragging = Some(control);
            self.adjust(|p| p.drag(control, x, y));
        }
    }

    fn panel_mouse_up(&mut self, lp: LPARAM) {
        let Some(c) = &mut self.customize else { return };
        let (x, y) = c.point(lp);
        if let Some(control) = c.dragging.take() {
            // The last move may have been skipped while the Spaces were drawn.
            self.adjust(|p| p.drag(control, x, y));
            return self.save();
        }
        if let Some(control) = c.panel.hit(x, y) {
            self.use_control(control);
        }
    }

    fn panel_key(&mut self, key: VIRTUAL_KEY) {
        let Some(c) = &self.customize else { return };
        let focus = c.panel.focus;
        match key {
            VK_ESCAPE => self.come_to_front(),
            VK_TAB => self.step_focus(tab_step()),
            VK_LEFT | VK_DOWN | VK_RIGHT | VK_UP => {
                if let Some(control) = focus.filter(|f| f.is_dragged()) {
                    let (right, up) = match key {
                        VK_LEFT => (-1.0, 0.0),
                        VK_RIGHT => (1.0, 0.0),
                        VK_DOWN => (0.0, -1.0),
                        _ => (0.0, 1.0),
                    };
                    self.adjust(|p| p.nudge(control, right, up));
                } else {
                    self.step_focus(if matches!(key, VK_LEFT | VK_UP) { -1 } else { 1 });
                }
            }
            VK_SPACE | VK_RETURN => {
                if let Some(f) = focus {
                    self.use_control(f);
                }
            }
            _ => {}
        }
    }
}

/// Which way Tab goes.
pub fn tab_step() -> isize {
    if unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0 { -1 } else { 1 }
}

/// Handles the keys that leave the text box of the hex code.
pub fn hex_key(msg: &MSG) -> bool {
    let key = VIRTUAL_KEY(msg.wParam.0 as u16);
    if !matches!(key, VK_RETURN | VK_ESCAPE | VK_TAB) {
        return false;
    }
    with(|a| {
        let Some(c) = a.customize.as_mut().filter(|c| c.typing.as_ref().is_some_and(|t| t.edit.hwnd == msg.hwnd)) else {
            return false;
        };
        // The panel gets the keyboard back, with the focus where it was.
        c.panel.focus = Some(Control::Hex);
        unsafe { _ = SetFocus(Some(c.hwnd)) };
        a.end_hex(key != VK_ESCAPE);
        if key == VK_TAB {
            a.step_focus(tab_step());
        }
        true
    })
    .unwrap_or(false)
}

pub unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => paint::paint_window(hwnd),
        WM_ERASEBKGND => return LRESULT(1),
        WM_GETOBJECT => return access::answer(hwnd, wp, lp).unwrap_or_else(|| DefWindowProcW(hwnd, msg, wp, lp)),
        WM_MOUSEMOVE => {
            app::track_leave(hwnd);
            with(|a| a.panel_mouse_move(lp));
        }
        WM_MOUSELEAVE => _ = with(|a| {
            if let Some(c) = a.customize.as_mut().filter(|c| c.panel.hot.is_some() && c.dragging.is_none()) {
                c.panel.hot = None;
                c.redraw();
            }
        }),
        WM_LBUTTONDOWN => {
            SetCapture(hwnd);
            with(|a| a.panel_mouse_down(lp));
        }
        WM_LBUTTONUP => {
            _ = ReleaseCapture();
            with(|a| a.panel_mouse_up(lp));
        }
        WM_KEYDOWN => _ = with(|a| a.panel_key(VIRTUAL_KEY(wp.0 as u16))),
        WM_COMMAND if lp.0 != 0 => match (wp.0 >> 16) as u32 {
            EN_CHANGE => _ = with(|a| a.hex_typed()),
            EN_KILLFOCUS => post(WM_END_HEX, HWND(lp.0 as _)),
            _ => {}
        },
        WM_CTLCOLOREDIT => {
            // Asked while the text box paints, which can be while the app is in use.
            let t = Theme::of(GetWindowLongPtrW(hwnd, GWLP_USERDATA) != 0);
            let dc = HDC(wp.0 as _);
            SetTextColor(dc, app::colorref(t.text));
            SetBkColor(dc, app::colorref(t.control));
            SetDCBrushColor(dc, app::colorref(t.control));
            return LRESULT(GetStockObject(DC_BRUSH).0 as isize);
        }
        // Posted, because this one can arrive while the app is in use.
        WM_ACTIVATE if wp.0 & 0xffff == 0 => post(WM_CLOSE_PANEL, hwnd),
        WM_CLOSE => post(WM_CLOSE_PANEL, hwnd),
        WM_NCDESTROY => {
            paint::forget(hwnd);
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

impl App {
    /// Closes the panel after a click elsewhere.
    pub fn panel_lost_focus(&mut self, hwnd: isize) {
        if self.customize.as_ref().is_some_and(|c| c.hwnd.0 as isize == hwnd) {
            self.close_customize();
        }
    }
}
