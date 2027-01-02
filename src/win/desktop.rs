//! Finds the window that draws the desktop icons, and places our windows around it.
//!
//! Since Windows 11 24H2 the icons and the wallpaper are both children of `Progman`, and a
//! window between them must be a layered child. Earlier versions use separate `WorkerW` windows.
use super::from_wide;
use deskspace_core::geometry::Screen;
use deskspace_core::layout::Area;
use deskspace_core::rect::Rect;
use windows::core::{w, BOOL, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, TRUE, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::*;

/// A way to show Spaces behind the icons. Which ones reach the screen depends on the Windows build.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Mode {
    /// Inside the wallpaper's own window, instead of between it and the icons.
    pub in_wallpaper: bool,
    pub layered: bool,
}

/// Microsoft recommends the first one for the desktop of 24H2 and later.
pub const MODES: [Mode; 4] = [
    Mode { in_wallpaper: false, layered: true },
    Mode { in_wallpaper: false, layered: false },
    Mode { in_wallpaper: true, layered: false },
    Mode { in_wallpaper: true, layered: true },
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Desktop {
    /// Draws the icons.
    icons: HWND,
    /// Parent of the icons.
    host: HWND,
    /// Draws the wallpaper, when that is a window of its own.
    wallpaper: Option<HWND>,
    /// Parent of the glass.
    pub glass_parent: HWND,
    /// Parent of the invisible grips, which sit in front of the icons.
    pub grip_parent: HWND,
}

impl Desktop {
    pub fn find() -> Option<Self> {
        unsafe {
            let progman = FindWindowW(w!("Progman"), None).ok()?;
            // Explorer is still starting.
            Self::look()?.icon_list()?;
            // Asks Explorer to separate the icons from the wallpaper. Without this, the icon
            // window can be opaque and hide everything behind it.
            for l in [0, 1] {
                SendMessageTimeoutW(progman, 0x052C, WPARAM(0xD), LPARAM(l), SMTO_ABORTIFHUNG, 1000, None);
            }
            Self::locate(progman)
        }
    }

    /// The desktop as it is now. Asks Explorer for nothing, so it doesn't wait.
    pub fn look() -> Option<Self> {
        unsafe { Self::locate(FindWindowW(w!("Progman"), None).ok()?) }
    }

    /// The window that draws the icons, and its parent.
    unsafe fn icon_window(progman: HWND) -> Option<(HWND, HWND)> {
        let inside = |parent| FindWindowExW(Some(parent), None, w!("SHELLDLL_DefView"), None).ok();
        if let Some(icons) = inside(progman) {
            return Some((icons, progman));
        }
        let mut worker = None;
        while let Ok(next) = FindWindowExW(None, worker, w!("WorkerW"), None) {
            if let Some(icons) = inside(next) {
                return Some((icons, next));
            }
            worker = Some(next);
        }
        None
    }

    unsafe fn locate(progman: HWND) -> Option<Self> {
        let (icons, host) = Self::icon_window(progman)?;
        let wallpaper = if host == progman {
            FindWindowExW(Some(progman), None, w!("WorkerW"), None).ok()
        } else {
            // The wallpaper has the next window of the same class.
            Some(FindWindowExW(None, Some(host), w!("WorkerW"), None).ok()?)
        };
        let glass_parent = wallpaper.filter(|_| host != progman).unwrap_or(host);
        Some(Self { icons, host, wallpaper, glass_parent, grip_parent: host })
    }

    pub fn use_mode(&mut self, mode: Mode) {
        // Before 24H2 the space behind the icons is always the wallpaper window.
        let separate = self.wallpaper.is_some_and(|w| unsafe { GetAncestor(w, GA_PARENT) } != self.host);
        self.glass_parent = self.wallpaper.filter(|_| separate || mode.in_wallpaper).unwrap_or(self.host);
    }

    /// Puts grips inside the icon window, for builds that don't pass clicks to them beside it.
    pub fn grips_in_icons(&mut self) {
        self.grip_parent = self.icons;
    }

    pub fn is_alive(&self) -> bool {
        unsafe {
            IsWindow(Some(self.icons)).as_bool()
                && IsWindow(Some(self.glass_parent)).as_bool()
                && GetAncestor(self.icons, GA_PARENT) == self.host
        }
    }

    /// Whether Windows shows the icons. "Show desktop icons" hides only the list inside.
    pub fn shows_icons(&self) -> bool {
        self.icon_list().is_some_and(|l| unsafe { IsWindowVisible(l) }.as_bool())
    }

    /// Finds the wallpaper again, and returns whether it is another window than before. Explorer
    /// replaces it whenever an app asks for what `find` asks, as other apps that draw behind the icons
    /// do, and the new one covers all that was there.
    pub fn follow_wallpaper(&mut self) -> bool {
        // A wallpaper window that holds the glass takes it along, which `is_alive` notices.
        if self.glass_parent != self.host {
            return false;
        }
        let now = unsafe { FindWindowExW(Some(self.host), None, w!("WorkerW"), None) }.ok();
        now != std::mem::replace(&mut self.wallpaper, now)
    }

    pub fn icon_list(&self) -> Option<HWND> {
        unsafe { FindWindowExW(Some(self.icons), None, w!("SysListView32"), None) }.ok()
    }

    /// Hides Explorer's icons, or shows them again, by cutting their window down to nothing. No setting
    /// of Windows changes, and Explorer still treats the icons as shown. So it opens their menus, which
    /// it doesn't while "Show desktop icons" is off.
    pub fn hide_icons(&self, hide: bool) {
        let Some(list) = self.icon_list() else { return };
        match region(list) {
            kind if hide && kind != NULLREGION => unsafe { _ = SetWindowRgn(list, Some(CreateRectRgn(0, 0, 0, 0)), true) },
            // Not only an empty one, since the box for a new name can still be open.
            kind if !hide && kind != RGN_ERROR => bring_back(list),
            _ => {}
        }
    }

    /// Turns "Show desktop icons" on, with the command that its menu has for it. That turns it off if it is
    /// on, so it is only for a desktop that hides them. Explorer keeps the window, and how it is cut.
    pub fn turn_on(&self) {
        unsafe { SendMessageTimeoutW(self.icons, WM_COMMAND, WPARAM(0x7402), LPARAM(0), SMTO_ABORTIFHUNG, 2000, None) };
    }

    /// The process that the desktop belongs to.
    pub fn process(&self) -> u32 {
        let mut process = 0;
        unsafe { GetWindowThreadProcessId(self.icons, Some(&mut process)) };
        process
    }

    /// Whether the desktop is in front, so that keys go to it.
    pub fn is_active(&self) -> bool {
        unsafe { GetForegroundWindow() == GetAncestor(self.icons, GA_ROOT) }
    }

    /// Brings the desktop to the front, like a click on one of Explorer's own icons. Windows doesn't do
    /// it for a click on a window among the icons. Without it, Explorer takes longer to open a menu,
    /// and it opens that of the empty desktop.
    pub fn activate(&self) {
        unsafe {
            if !self.is_active() {
                _ = SetForegroundWindow(GetAncestor(self.icons, GA_ROOT));
            }
        }
    }

    /// Asks Explorer to open the menu of the selected icon at a point.
    pub fn open_menu(&self, (x, y): (i32, i32)) {
        let Some(list) = self.icon_list() else { return };
        let at = (y as u16 as u32) << 16 | x as u16 as u32;
        unsafe {
            let mut process = 0;
            GetWindowThreadProcessId(list, Some(&mut process));
            // Otherwise the menu could stay open after a click elsewhere.
            _ = AllowSetForegroundWindow(process);
            _ = PostMessageW(Some(self.icons), WM_CONTEXTMENU, WPARAM(list.0 as usize), LPARAM(at as i32 as isize));
        }
    }

    /// Puts a top-level window right above the desktop, and below every app.
    pub fn put_above(&self, hwnd: HWND) {
        unsafe {
            let above = GetWindow(GetAncestor(self.icons, GA_ROOT), GW_HWNDPREV).ok();
            let normal = |w: &HWND| GetWindowLongPtrW(*w, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 == 0;
            if above != Some(hwnd) {
                restack(hwnd, above.filter(normal).unwrap_or(HWND_NOTOPMOST));
            }
        }
    }

    /// Whether the desktop, and not another app, is what a point on the screen shows.
    pub fn is_exposed(&self, x: i32, y: i32) -> bool {
        unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) == GetAncestor(self.icons, GA_ROOT) }
    }

    /// Converts a point from screen to child coordinates.
    pub fn to_child(parent: HWND, x: i32, y: i32) -> (i32, i32) {
        let mut p = POINT { x, y };
        unsafe { _ = ScreenToClient(parent, &mut p) };
        (p.x, p.y)
    }

    /// Puts the glass right behind the icons and the grip in front, unless they already are.
    pub fn stack(&self, glass: HWND, grip: HWND) {
        if self.glass_parent == self.host {
            if !self.is_behind_icons(glass) {
                restack(glass, self.icons);
            }
        } else if self.siblings_below(glass).is_empty() && unsafe { GetWindow(glass, GW_HWNDPREV) }.is_ok() {
            restack(glass, HWND_TOP);
        }
        let front = if self.grip_parent == self.host {
            Some(self.icons)
        } else {
            self.icon_list()
        };
        if front.is_some_and(|f| self.siblings_below(f).contains(&grip)) {
            restack(grip, HWND_TOP);
        }
    }

    /// Parent of the windows that show items. Next to the icon window, where the grips are, pictures
    /// with transparent parts succeed without anything appearing on the screen.
    pub fn item_parent(&self) -> HWND {
        self.icons
    }

    /// Puts items in front of the icons, unless they already are.
    pub fn stack_items(&self, items: impl Iterator<Item = HWND>) {
        let below = self.icon_list().map(|f| self.siblings_below(f)).unwrap_or_default();
        items.filter(|i| below.contains(i)).for_each(|i| restack(i, HWND_TOP));
    }

    /// Whether the glass is below the icons but above the wallpaper.
    fn is_behind_icons(&self, glass: HWND) -> bool {
        self.siblings_below(self.icons).into_iter().find(|&w| w == glass || Some(w) == self.wallpaper) == Some(glass)
    }

    /// Lists the desktop's windows for the log.
    pub fn describe(&self) -> String {
        let mut out = format!("{self:?}\n");
        let mut list = |parent: HWND, indent: &str| {
            let mut next = unsafe { GetWindow(parent, GW_CHILD) };
            while let Ok(w) = next {
                let mut name = [0u16; 64];
                unsafe { GetClassNameW(w, &mut name) };
                let (style, ex) = unsafe { (GetWindowLongPtrW(w, GWL_STYLE), GetWindowLongPtrW(w, GWL_EXSTYLE)) };
                let mut r = RECT::default();
                unsafe { _ = GetWindowRect(w, &mut r) };
                out += &format!(
                    "{indent}{w:?} {} style={style:x} ex={ex:x} {:?}\n",
                    from_wide(&name),
                    to_rect(r)
                );
                next = unsafe { GetWindow(w, GW_HWNDNEXT) };
            }
        };
        list(self.host, "  ");
        if self.glass_parent != self.host {
            list(self.glass_parent, "    wallpaper: ");
        }
        list(self.icons, "    icons: ");
        out + &format!("  host ex={:x}", unsafe { GetWindowLongPtrW(self.host, GWL_EXSTYLE) })
    }

    fn siblings_below(&self, first: HWND) -> Vec<HWND> {
        let mut out = Vec::new();
        let mut at = first;
        while let Ok(next) = unsafe { GetWindow(at, GW_HWNDNEXT) } {
            if out.len() > 500 {
                break;
            }
            out.push(next);
            at = next;
        }
        out
    }
}

/// Shows the icons in Explorer's window again. After the region alone, it takes Explorer 0.25 seconds to
/// draw them. After this message, they are there right away.
fn bring_back(list: HWND) {
    unsafe {
        SetWindowRgn(list, None, false);
        // The message also shows a hidden window, so not while "Show desktop icons" is off.
        if IsWindowVisible(list).as_bool() {
            SendMessageTimeoutW(list, WM_SETREDRAW, WPARAM(1), LPARAM(0), SMTO_ABORTIFHUNG, 500, None);
        }
        _ = RedrawWindow(Some(list), None, None, RDW_INVALIDATE | RDW_UPDATENOW);
    }
}

/// The kind of region that a window is cut to. `RGN_ERROR` is for none, as Explorer leaves its icons.
fn region(hwnd: HWND) -> GDI_REGION_TYPE {
    unsafe { GetWindowRgnBox(hwnd, &mut RECT::default()) }
}

fn restack(hwnd: HWND, after: HWND) {
    unsafe { _ = SetWindowPos(hwnd, Some(after), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
}

/// A display. Spaces are saved in device-independent pixels from the corner of its work area.
#[derive(Clone, PartialEq, Debug)]
pub struct Monitor {
    /// Stays the same when the display is unplugged and connected again.
    pub id: String,
    device: String,
    pub rect: Rect,
    pub work: Rect,
    pub scale: f64,
    pub primary: bool,
}

impl Monitor {
    pub fn width(&self) -> f64 {
        self.work.w as f64 / self.scale
    }
    pub fn height(&self) -> f64 {
        self.work.h as f64 / self.scale
    }
    pub fn screen(&self) -> Screen {
        Screen { id: self.id.clone(), width: self.width(), height: self.height(), primary: self.primary }
    }
    pub fn to_pixels(&self, a: Area) -> Area {
        let s = self.scale;
        Area::new(self.work.x as f64 + a.x * s, self.work.y as f64 + a.y * s, a.w * s, a.h * s)
    }
    pub fn to_local(&self, a: Area) -> Area {
        let s = self.scale;
        Area::new((a.x - self.work.x as f64) / s, (a.y - self.work.y as f64) / s, a.w / s, a.h / s)
    }
}

pub fn to_rect(r: RECT) -> Rect {
    Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
}

/// The ID that the .NET releases saved: the device interface name of the display.
fn monitor_id(device: &[u16]) -> String {
    for i in 0..32 {
        let mut info = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
        if !unsafe { EnumDisplayDevicesW(PCWSTR(device.as_ptr()), i, &mut info, EDD_GET_DEVICE_INTERFACE_NAME) }.as_bool() {
            break;
        }
        let id = from_wide(&info.DeviceID);
        if info.StateFlags.0 & DISPLAY_DEVICE_ACTIVE != 0 && !id.trim().is_empty() {
            return id.to_uppercase();
        }
    }
    from_wide(device).to_uppercase()
}

const EDD_GET_DEVICE_INTERFACE_NAME: u32 = 1;
const DISPLAY_DEVICE_ACTIVE: u32 = 1;
const MONITORINFOF_PRIMARY: u32 = 1;

/// The connected displays, with the primary one first.
pub fn monitors() -> Vec<Monitor> {
    unsafe extern "system" fn add(h: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
        let out = &mut *(out.0 as *mut Vec<Monitor>);
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(h, &mut info.monitorInfo).as_bool() {
            let (mut dx, mut dy) = (96, 96);
            _ = GetDpiForMonitor(h, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            let work = to_rect(info.monitorInfo.rcWork);
            if work.w > 0 && work.h > 0 {
                out.push(Monitor {
                    id: monitor_id(&info.szDevice),
                    device: from_wide(&info.szDevice),
                    rect: to_rect(info.monitorInfo.rcMonitor),
                    work,
                    scale: dx.clamp(48, 768) as f64 / 96.0,
                    primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
                });
            }
        }
        TRUE
    }
    let mut out: Vec<Monitor> = Vec::new();
    unsafe { _ = EnumDisplayMonitors(None, None, Some(add), LPARAM(&mut out as *mut _ as isize)) };
    out.sort_by(|a, b| b.primary.cmp(&a.primary).then_with(|| a.device.cmp(&b.device)));
    // Two displays that report the same ID are told apart by their device names.
    for i in 1..out.len() {
        if out[..i].iter().any(|m| m.id == out[i].id) {
            out[i].id = out[i].device.to_uppercase();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::LRESULT;

    #[test]
    fn glass_stays_above_a_replaced_wallpaper() {
        unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
            DefWindowProcW(h, msg, wp, lp)
        }
        // Classes of our own, with the names that the desktop uses.
        let window = |class: PCWSTR, parent: Option<HWND>| unsafe {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: class, ..Default::default() });
            let style = if parent.is_some() { WS_CHILD | WS_CLIPSIBLINGS } else { WS_POPUP };
            CreateWindowExW(Default::default(), class, None, style, 0, 0, 9, 9, parent, None, None, None).unwrap()
        };
        let host = window(w!("TestHost"), None);
        let old = window(w!("WorkerW"), Some(host));
        let icons = window(w!("TestIcons"), Some(host));
        let glass = window(w!("TestGlass"), Some(host));
        let grip = window(w!("TestGrip"), Some(host));
        let mut d = Desktop { icons, host, wallpaper: Some(old), glass_parent: host, grip_parent: host };
        restack(icons, HWND_TOP);
        restack(old, HWND_BOTTOM);
        d.stack(glass, grip);
        assert!(!d.follow_wallpaper());

        // What Explorer does: the new window comes right behind the icons.
        unsafe { DestroyWindow(old) }.unwrap();
        let new = window(w!("WorkerW"), Some(host));
        restack(new, icons);
        assert_eq!(d.siblings_below(icons), [new, glass]);
        assert!(d.follow_wallpaper());
        d.stack(glass, grip);
        assert_eq!(d.siblings_below(icons), [glass, new]);
        assert!(!d.follow_wallpaper());
        unsafe { DestroyWindow(host) }.unwrap();
    }
}
