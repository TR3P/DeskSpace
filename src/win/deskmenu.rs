//! Our entry in the menu of the empty desktop, which is optional. Explorer reads it from the settings of the
//! user, and shows it with "Show more options".
use super::{log, wide};
use windows::core::{w, Error, Result, HRESULT, PCWSTR};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, WIN32_ERROR};
use windows::Win32::System::Registry::*;

const KEY: &str = r"Software\Classes\DesktopBackground\Shell\DeskSpace";
/// Asks a copy that is running to let the user draw a Space.
pub const NEW: &str = "--new";

fn done(e: WIN32_ERROR) -> Result<()> {
    if e.is_err() { Err(Error::from_hresult(HRESULT::from_win32(e.0))) } else { Ok(()) }
}

fn set(key: &str, name: &str, value: &str) -> Result<()> {
    let (key, name, value) = (wide(key), wide(name), wide(value));
    let bytes = (value.len() * 2) as u32;
    done(unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()), PCWSTR(name.as_ptr()), REG_SZ.0, Some(value.as_ptr() as _), bytes) })
}

fn exe() -> String {
    std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
}

fn icon() -> Option<String> {
    let (key, mut text, mut size) = (wide(KEY), [0u16; 1024], 2048);
    let read = unsafe { RegGetValueW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()), w!("Icon"), RRF_RT_REG_SZ, None, Some(text.as_mut_ptr() as _), Some(&mut size)) };
    read.is_ok().then(|| super::from_wide(&text))
}

pub fn is_on() -> bool {
    icon().is_some()
}

pub fn turn(on: bool) {
    if let Err(e) = if on { add() } else { remove() } {
        log::add(&format!("The menu of the desktop could not be changed: {e}"));
    }
}

/// Follows the app to where it is now, if the entry is on.
pub fn update() {
    if icon().is_some_and(|i| i != exe()) {
        turn(true);
    }
}

fn add() -> Result<()> {
    let exe = exe();
    let entries = [("1new", "New Space", format!("\"{exe}\" {NEW}")), ("2settings", "Settings", format!("\"{exe}\""))];
    for (name, label, command) in entries {
        set(&format!(r"{KEY}\shell\{name}"), "MUIVerb", label)?;
        set(&format!(r"{KEY}\shell\{name}\command"), "", &command)?;
    }
    set(KEY, "MUIVerb", "Desk Space")?;
    // The entries are in the keys below.
    set(KEY, "SubCommands", "")?;
    // Last, because this tells that all of it is there.
    set(KEY, "Icon", &exe)
}

fn remove() -> Result<()> {
    let key = wide(KEY);
    match unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr())) } {
        ERROR_FILE_NOT_FOUND => Ok(()),
        e => done(e),
    }
}
