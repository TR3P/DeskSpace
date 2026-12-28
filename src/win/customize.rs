//! The window of the Customize panel. Every change shows on the real Space at once.
use super::app::{post, with, App, CUSTOMIZE, WM_CLOSE_PANEL};
use super::{app, paint};
use deskspace_core::layout::Appearance;
use deskspace_core::panel::{self, Control, Panel};
use deskspace_core::raster::Canvas;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::UI::Controls::Dialogs::{ChooseColorW, CC_ANYCOLOR, CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Customize {
    pub hwnd: HWND,
    id: String,
    panel: Panel,
    size: (i32, i32),
    scale: f64,
    /// The slider that is being dragged.
    dragging: Option<Control>,
    /// Whether the Windows color picker is open, which takes the focus from the panel.
    choosing: bool,
    /// The looks from before "Use for all Spaces", to go back when it is turned off again.
    before: Vec<(String, Appearance)>,
    before_new: Option<Appearance>,
}

fn dark_mode() -> bool {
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
    pub fn open_customize(&mut self, id: &str) {
        self.close_customize();
        self.end_rename(true);
        let Some((rect, work, scale)) = self.view_place(id) else { return };
        let Some(space) = self.layout.space(id) else { return };
        let panel = Panel {
            name: space.name.clone(),
            look: space.appearance.clone(),
            all_spaces: false,
            dark: dark_mode(),
            hot: None,
            focus: None,
        };
        let r = panel::place(rect, work, scale);
        let title = super::wide(&format!("Customize {}", space.name));
        let hwnd = unsafe {
            let created = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW, CUSTOMIZE, PCWSTR(title.as_ptr()), WS_POPUP,
                r.x, r.y, r.w, r.h, None, None, Some(app::instance()), None,
            );
            let Ok(hwnd) = created else { return };
            _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND as *const _ as _, 4);
            hwnd
        };
        let c = Customize {
            hwnd,
            id: id.into(),
            panel,
            size: (r.w, r.h),
            scale,
            dragging: None,
            choosing: false,
            before: Vec::new(),
            before_new: None,
        };
        c.redraw();
        self.customize = Some(c);
        unsafe {
            _ = ShowWindow(hwnd, SW_SHOW);
            _ = SetForegroundWindow(hwnd);
        }
    }

    pub fn close_customize(&mut self) {
        if let Some(c) = self.customize.take() {
            app::destroy(c.hwnd);
            self.save();
        }
    }

    /// Shows the panel's look on the Space, or on all of them.
    fn apply_look(&mut self) {
        let Some(c) = &self.customize else { return };
        let (id, look, all) = (c.id.clone(), c.panel.look.clone(), c.panel.all_spaces);
        for s in self.layout.spaces.iter_mut().filter(|s| all || s.id == id) {
            s.appearance.copy_look(&look);
        }
        if all {
            self.layout.new_space_appearance = Some(Appearance { extra: Default::default(), ..look });
        }
        self.redraw_spaces(if all { None } else { Some(&id) });
    }

    fn toggle_all_spaces(&mut self) {
        let Some(c) = &mut self.customize else { return };
        c.panel.all_spaces = !c.panel.all_spaces;
        if c.panel.all_spaces {
            c.before = self.layout.spaces.iter().map(|s| (s.id.clone(), s.appearance.clone())).collect();
            c.before_new = self.layout.new_space_appearance.clone();
            return self.apply_look();
        }
        let (before, before_new, id) = (std::mem::take(&mut c.before), c.before_new.take(), c.id.clone());
        for (other, look) in before.into_iter().filter(|(other, _)| *other != id) {
            if let Some(s) = self.layout.space_mut(&other) {
                s.appearance = look;
            }
        }
        self.layout.new_space_appearance = before_new;
        self.redraw_spaces(None);
    }

    /// Uses a control. Returns whether the color picker should open.
    fn use_control(&mut self, control: Control) -> bool {
        let Some(c) = &mut self.customize else { return false };
        match control {
            Control::Close => {
                self.close_customize();
                return false;
            }
            Control::CustomColor => {
                c.choosing = true;
                return true;
            }
            Control::AllSpaces => self.toggle_all_spaces(),
            Control::Style(s) => {
                c.panel.look.style = s;
                self.apply_look();
            }
            Control::Color(i) => {
                c.panel.pick_color(i);
                self.apply_look();
            }
            Control::Reset => {
                c.panel.reset();
                self.apply_look();
            }
            Control::Tint | Control::Border => return false,
        }
        self.save();
        self.redraw_customize();
        false
    }

    fn redraw_customize(&self) {
        if let Some(c) = &self.customize {
            c.redraw();
        }
    }

    fn slide(&mut self, control: Control, value: f64) {
        let Some(c) = &mut self.customize else { return };
        if c.panel.set_value(control, value) {
            c.redraw();
            self.apply_look();
        }
    }

    fn panel_mouse_move(&mut self, lp: LPARAM) {
        let Some(c) = &mut self.customize else { return };
        let (x, y) = c.point(lp);
        if let Some(control) = c.dragging {
            return self.slide(control, Panel::value_at(x));
        }
        let hot = c.panel.hit(x, y);
        if c.panel.hot != hot {
            c.panel.hot = hot;
            c.redraw();
        }
    }

    fn panel_mouse_down(&mut self, lp: LPARAM) {
        let Some(c) = &mut self.customize else { return };
        let (x, y) = c.point(lp);
        let hit = c.panel.hit(x, y);
        c.panel.focus = None;
        if let Some(control @ (Control::Tint | Control::Border)) = hit {
            c.dragging = Some(control);
            self.slide(control, Panel::value_at(x));
        }
    }

    fn panel_mouse_up(&mut self, lp: LPARAM) -> bool {
        let Some(c) = &mut self.customize else { return false };
        if c.dragging.take().is_some() {
            self.save();
            return false;
        }
        let (x, y) = c.point(lp);
        c.panel.hit(x, y).is_some_and(|control| self.use_control(control))
    }

    fn panel_key(&mut self, key: VIRTUAL_KEY) -> bool {
        let Some(c) = &mut self.customize else { return false };
        let focus = c.panel.focus;
        let slider = focus.filter(|f| matches!(f, Control::Tint | Control::Border));
        match key {
            VK_ESCAPE => self.close_customize(),
            VK_TAB => {
                c.panel.step_focus(if unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0 { -1 } else { 1 });
                c.redraw();
            }
            VK_LEFT | VK_DOWN | VK_RIGHT | VK_UP => {
                let by = if matches!(key, VK_LEFT | VK_DOWN) { -1 } else { 1 };
                if let Some(control) = slider {
                    let value = c.panel.value(control) + by as f64 * 0.05;
                    self.slide(control, value);
                } else {
                    c.panel.step_focus(if matches!(key, VK_LEFT | VK_UP) { -1 } else { 1 });
                    c.redraw();
                }
            }
            VK_SPACE | VK_RETURN => return focus.is_some_and(|f| self.use_control(f)),
            _ => {}
        }
        false
    }
}

/// Shows the Windows color picker. The app is not borrowed meanwhile, because the picker runs its
/// own message loop.
fn choose_color(owner: HWND) {
    let Some(look) = with(|a| a.customize.as_ref().map(|c| c.panel.look.clone())).flatten() else { return };
    let pack = |c: [u8; 3]| COLORREF(u32::from_le_bytes([c[0], c[1], c[2], 0]));
    let mut custom = [COLORREF(0xffffff); 16];
    let presets = deskspace_core::glass::GLASS_COLORS.iter().chain(&deskspace_core::glass::CLASSIC_COLORS);
    for (slot, color) in custom.iter_mut().zip(presets) {
        *slot = pack(*color);
    }
    let mut dialog = CHOOSECOLORW {
        lStructSize: size_of::<CHOOSECOLORW>() as u32,
        hwndOwner: owner,
        rgbResult: pack(look.rgb()),
        lpCustColors: custom.as_mut_ptr(),
        Flags: CC_RGBINIT | CC_FULLOPEN | CC_ANYCOLOR,
        ..Default::default()
    };
    let chosen = unsafe { ChooseColorW(&mut dialog) }.as_bool();
    with(|a| {
        let Some(c) = &mut a.customize else { return };
        c.choosing = false;
        if chosen {
            let [r, g, b, _] = dialog.rgbResult.0.to_le_bytes();
            c.panel.look.set_rgb([r, g, b]);
            c.redraw();
            a.apply_look();
            a.save();
        }
    });
}

pub unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => paint::paint_window(hwnd),
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            _ = TrackMouseEvent(&mut t);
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
            if with(|a| a.panel_mouse_up(lp)) == Some(true) {
                choose_color(hwnd);
            }
        }
        WM_KEYDOWN => {
            if with(|a| a.panel_key(VIRTUAL_KEY(wp.0 as u16))) == Some(true) {
                choose_color(hwnd);
            }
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
    /// Closes the panel after a click elsewhere, but not while its own color picker has the focus.
    pub fn panel_lost_focus(&mut self, hwnd: isize) {
        if self.customize.as_ref().is_some_and(|c| c.hwnd.0 as isize == hwnd && !c.choosing) {
            self.close_customize();
        }
    }
}
