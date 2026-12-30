//! Temporary, for the test builds: measures how long the menu of a desktop item takes to open, both
//! for DeskSpace and for Explorer itself. Only times go to the log.
use super::{from_wide, log};
use std::cell::RefCell;
use std::time::Instant;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Default)]
struct Click {
    /// When Windows noted the press and the release, in its milliseconds.
    press: u32,
    release: u32,
    /// When DeskSpace got to them.
    handled: (u32, u32),
    select_ms: Option<f64>,
    ask_ms: f64,
}

thread_local! {
    static CLICK: RefCell<Click> = RefCell::default();
    static HOOK: RefCell<Option<Listening>> = const { RefCell::new(None) };
}

struct Listening {
    hook: HWINEVENTHOOK,
    list: isize,
    containers: bool,
}

impl Drop for Listening {
    fn drop(&mut self) {
        unsafe { _ = UnhookWinEvent(self.hook) };
    }
}

fn now() -> u32 {
    unsafe { windows::Win32::System::SystemInformation::GetTickCount() }
}

/// Listens for the mouse and for menus in Explorer. `list` shows its icons.
pub fn listen(list: Option<HWND>, containers: bool) {
    HOOK.with(|h| h.borrow_mut().take());
    let Some(list) = list else { return };
    unsafe {
        let mut process = 0;
        GetWindowThreadProcessId(list, Some(&mut process));
        let hook = SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_CAPTUREEND, None, Some(event), process, 0, WINEVENT_OUTOFCONTEXT);
        HOOK.with(|h| *h.borrow_mut() = Some(Listening { hook, list: list.0 as isize, containers }));
    }
}

pub fn pressed() {
    let press = unsafe { GetMessageTime() } as u32;
    CLICK.with(|c| *c.borrow_mut() = Click { press, handled: (now(), 0), ..Default::default() });
}

pub fn selected(from: Instant) {
    CLICK.with(|c| c.borrow_mut().select_ms = Some(from.elapsed().as_secs_f64() * 1000.0));
}

pub fn released() {
    let release = unsafe { GetMessageTime() } as u32;
    CLICK.with(|c| {
        let mut c = c.borrow_mut();
        (c.release, c.handled.1) = (release, now());
    });
}

pub fn asked(from: Instant) {
    CLICK.with(|c| c.borrow_mut().ask_ms = from.elapsed().as_secs_f64() * 1000.0);
}

unsafe extern "system" fn event(_: HWINEVENTHOOK, event: u32, hwnd: HWND, _: i32, _: i32, _: u32, time: u32) {
    let Some((list, containers)) = HOOK.with(|h| h.try_borrow().ok()?.as_ref().map(|l| (l.list, l.containers))) else { return };
    let mut class = [0u16; 64];
    GetClassNameW(hwnd, &mut class);
    let class = from_wide(&class);
    let menu = match event {
        EVENT_SYSTEM_FOREGROUND => class.starts_with("XamlExplorerHostIsland"),
        EVENT_SYSTEM_MENUPOPUPSTART => true,
        // Explorer holds on to the mouse from the press to the release.
        EVENT_SYSTEM_CAPTURESTART if !containers && hwnd.0 as isize == list => {
            CLICK.with(|c| *c.borrow_mut() = Click { press: time, ..Default::default() });
            false
        }
        EVENT_SYSTEM_CAPTUREEND if !containers && hwnd.0 as isize == list => {
            CLICK.with(|c| c.borrow_mut().release = time);
            false
        }
        _ => false,
    };
    if !menu {
        return;
    }
    let c = CLICK.with(|c| c.take());
    if c.release == 0 || time.wrapping_sub(c.release) > 10_000 {
        return;
    }
    let what = if containers {
        "Containers"
    } else if SendMessageW(hwnd_of(list), 0x1032, Some(WPARAM(0)), Some(LPARAM(0))).0 > 0 {
        "Overlay (Windows itself)"
    } else {
        return;
    };
    let kind = if event == EVENT_SYSTEM_FOREGROUND { "" } else { ", older menu" };
    let mut line = format!(
        "Menu timing, {what}{kind}: release to menu {} ms, press to menu {} ms, held {} ms",
        time.wrapping_sub(c.release) as i32, time.wrapping_sub(c.press) as i32, c.release.wrapping_sub(c.press) as i32
    );
    if containers {
        let late = |handled: u32, at: u32| handled.wrapping_sub(at) as i32;
        let select = c.select_ms.map_or("skipped".into(), |s| format!("{s:.1} ms"));
        line += &format!("; press noticed after {} ms, select {select}, release noticed after {} ms, ask {:.1} ms", late(c.handled.0, c.press), late(c.handled.1, c.release), c.ask_ms);
    }
    log::add(&line);
}

fn hwnd_of(h: isize) -> HWND {
    HWND(h as _)
}
