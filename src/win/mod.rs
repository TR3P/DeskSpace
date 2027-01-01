mod access;
mod app;
mod backup;
mod customize;
mod deskmenu;
mod desktop;
mod dialog;
mod drops;
mod finder;
mod games;
mod icons;
mod identity;
mod items;
mod log;
mod outside;
mod paint;
mod pictures;
mod rules;
mod settings;
mod shows;
mod startup;
mod textbox;
mod theme;
mod tray;
mod waiting;
mod wallpaper;

use std::process::ExitCode;
use windows::core::{w, Result, HSTRING, PCWSTR};
use windows::Win32::Foundation::{WAIT_ABANDONED, WAIT_OBJECT_0};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, MessageBoxW, ASFW_ANY, MB_ICONWARNING, MB_SETFOREGROUND};

/// Shared with the .NET releases, so only one copy of any version runs at a time.
const INSTANCE: PCWSTR = w!(r"Local\DeskSpace_v01");
/// Set by a second copy, to open the settings of the one that is running.
const SHOW_EVENT: PCWSTR = w!(r"Local\DeskSpaceShow_v1");
/// The same, to draw a new Space.
const NEW_EVENT: PCWSTR = w!(r"Local\DeskSpaceNew_v1");

/// Starts the process that shows the icons again after a crash. Followed by the ID of the process to
/// watch and the window with the icons.
const GUARD: &str = "--guard";

fn guard() -> ExitCode {
    let numbers: Vec<isize> = std::env::args().skip(2).filter_map(|a| a.parse().ok()).collect();
    if let [process, list] = numbers[..] {
        unsafe {
            if let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, process as u32) {
                WaitForSingleObject(p, INFINITE);
            }
        }
        desktop::show_icons_in(windows::Win32::Foundation::HWND(list as _));
    }
    ExitCode::SUCCESS
}

pub fn run() -> ExitCode {
    if std::env::args().nth(1).is_some_and(|a| a == GUARD) {
        return guard();
    }
    let has = |flag: &str| std::env::args().skip(1).any(|a| a == flag);
    if has("--smoke-test") {
        return paint::smoke_test();
    }
    let (at_startup, draw) = (has("--startup"), has(deskmenu::NEW));
    std::panic::set_hook(Box::new(|p| log::add(&format!("Stopped by an error: {p}"))));
    let result = unsafe {
        let Ok(mutex) = CreateMutexW(None, false, INSTANCE) else { return ExitCode::FAILURE };
        let got = WaitForSingleObject(mutex, 0);
        if got != WAIT_OBJECT_0 && got != WAIT_ABANDONED {
            if !at_startup && signal_running_copy(if draw { NEW_EVENT } else { SHOW_EVENT }).is_err() {
                warn("Exit the running Desk Space version before opening this one.");
            }
            return ExitCode::SUCCESS;
        }
        // Windows releases the mutex when the process ends.
        app::run(at_startup, draw)
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            log::add(&format!("Could not start: {e}"));
            warn(&format!("Desk Space could not start.\n\n{e}"));
            ExitCode::FAILURE
        }
    }
}

unsafe fn signal_running_copy(event: PCWSTR) -> Result<()> {
    // Otherwise the window would open behind others.
    _ = AllowSetForegroundWindow(ASFW_ANY);
    SetEvent(OpenEventW(EVENT_MODIFY_STATE, false, event)?)
}

/// A UTF-16 string that ends with a zero.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Copies text into a fixed-size field, always leaving room for the final zero.
pub fn fill(dst: &mut [u16], s: &str) {
    let mut n = 0;
    for c in s.chars() {
        let mut buf = [0; 2];
        let units = c.encode_utf16(&mut buf);
        if n + units.len() >= dst.len() {
            break;
        }
        dst[n..n + units.len()].copy_from_slice(units);
        n += units.len();
    }
    dst[n] = 0;
}

/// The text before the first zero.
pub fn from_wide(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|&c| c == 0).unwrap_or(s.len())])
}

pub fn warn(text: &str) {
    unsafe { MessageBoxW(None, &HSTRING::from(text), w!("Desk Space"), MB_ICONWARNING | MB_SETFOREGROUND) };
}
