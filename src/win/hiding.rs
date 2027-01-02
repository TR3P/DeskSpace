//! Keeps the icons of Windows from showing at sign-in, before ours are there. Explorer reads whether
//! "Show desktop icons" is on only when it starts. So while Desk Space runs, that is saved as off, although
//! it is on in the Explorer that runs now, which needs it for the menus of items. The next Explorer starts
//! without icons, also after a power cut, and Desk Space turns them on once it has cut their window down.
use super::desktop::Desktop;
use super::{log, wide};
use std::time::Duration;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SHUTTINGDOWN};

const EXPLORER: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced");
const HIDE: PCWSTR = w!("HideIcons");
/// Tells that the icons are saved as hidden because of us, and not because the user wants that.
const OURS: PCWSTR = w!(r"Software\DeskSpace");
const KEPT_OFF: PCWSTR = w!("IconsKeptOff");

/// How long the icons stay hidden while ours are not there.
const PATIENCE: Duration = Duration::from_secs(5);

fn is_set(key: PCWSTR, name: PCWSTR) -> bool {
    let (mut value, mut size) = (0u32, 4u32);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_DWORD, None, Some(&mut value as *mut _ as _), Some(&mut size)) }.is_ok() && value != 0
}

fn set(key: PCWSTR, name: PCWSTR, value: u32) -> bool {
    let done = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key, name, REG_DWORD.0, Some(&value as *const _ as _), 4) };
    if done.is_err() {
        log::add(&format!("The setting for desktop icons could not be saved: {done:?}"));
    }
    done.is_ok()
}

/// Whether the next Explorer starts without icons because of us.
pub fn is_kept_off() -> bool {
    is_set(OURS, KEPT_OFF) && is_set(EXPLORER, HIDE)
}

/// Lets the next Explorer start without icons. The running one doesn't notice.
pub fn keep_off() {
    // The note comes first. Without it, the icons and the Spaces would stay hidden at the next start.
    if set(OURS, KEPT_OFF, 1) && set(EXPLORER, HIDE, 1) {
        // Windows can take a while to write it to the disk, and the power can go before.
        std::thread::spawn(|| unsafe {
            let mut key = HKEY::default();
            if RegOpenKeyExW(HKEY_CURRENT_USER, EXPLORER, None, KEY_READ, &mut key).is_ok() {
                _ = RegFlushKey(key);
                _ = RegCloseKey(key);
            }
        });
    }
}

/// Lets the next Explorer start with icons again, if it was us who kept them off.
pub fn give_back() {
    if is_set(OURS, KEPT_OFF) && set(EXPLORER, HIDE, 0) {
        forget();
    }
}

/// From now on, the setting is what the user chose.
pub fn forget() {
    unsafe { _ = RegDeleteTreeW(HKEY_CURRENT_USER, OURS) };
}

/// Whether the user signs out, or Windows shuts down.
pub fn is_ending() -> bool {
    unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) != 0 }
}

/// Shows the icons of Windows, as they are without Desk Space.
fn show() {
    if let Some(d) = Desktop::look() {
        if is_kept_off() && !d.shows_icons() {
            d.turn_on();
        }
        d.hide_icons(false);
    }
}

/// Starts the process that shows the icons again after a crash, or if ours take too long. Followed by the
/// ID of the process to watch.
pub const GUARD: &str = "--guard";

fn event(name: &str, process: u32) -> Option<HANDLE> {
    let name = wide(&format!(r"Local\DeskSpace{name}_{process}"));
    unsafe { CreateEventW(None, false, false, PCWSTR(name.as_ptr())) }.ok()
}

/// A second process that watches this one. It ends with this value.
pub struct Guard {
    child: std::process::Child,
    loading: Option<HANDLE>,
    ready: Option<HANDLE>,
}

impl Guard {
    pub fn start() -> Option<Self> {
        let id = std::process::id();
        // They are there before it looks for them.
        let (loading, ready) = (event("Loading", id), event("Ready", id));
        let child = std::env::current_exe().and_then(|e| std::process::Command::new(e).arg(GUARD).arg(id.to_string()).spawn());
        child.map(|child| Self { child, loading, ready }).inspect_err(|e| log::add(&format!("Guard: {e}"))).ok()
    }

    /// The icons of Windows are hidden from now on, and ours are not there yet.
    pub fn loading(&self) {
        // Nobody may have waited for the last one.
        self.ready.into_iter().for_each(|e| unsafe { _ = ResetEvent(e) });
        self.loading.into_iter().for_each(|e| unsafe { _ = SetEvent(e) });
    }

    pub fn ready(&self) {
        self.ready.into_iter().for_each(|e| unsafe { _ = SetEvent(e) });
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        _ = self.child.kill();
        _ = self.child.wait();
        [self.loading, self.ready].into_iter().flatten().for_each(|e| unsafe { _ = CloseHandle(e) });
    }
}

/// What the second process does.
pub fn guard(process: u32) {
    unsafe {
        if let Ok(app) = OpenProcess(PROCESS_SYNCHRONIZE, false, process) {
            if let (Some(loading), Some(ready)) = (event("Loading", process), event("Ready", process)) {
                while WaitForMultipleObjects(&[app, loading], false, INFINITE).0 == WAIT_OBJECT_0.0 + 1 {
                    let now = WaitForMultipleObjects(&[app, ready], false, PATIENCE.as_millis() as u32);
                    if now == WAIT_OBJECT_0 {
                        break;
                    }
                    if now == WAIT_TIMEOUT {
                        log::add("The items take long, so Windows shows its icons until they are there");
                        show();
                    }
                }
            }
            WaitForSingleObject(app, INFINITE);
        }
    }
    // Windows ends the apps one by one, and the next start has to be without icons.
    if !is_ending() {
        show();
        give_back();
    }
}

/// For the normal end of the app.
pub fn end() {
    if !is_ending() {
        show();
        give_back();
    }
}
