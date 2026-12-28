//! A short diagnostics log, next to the layout. It lists desktop windows by class and size, and
//! holds no file names, Space names or window titles.
use super::from_wide;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use windows::core::w;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
use windows::Win32::System::SystemInformation::GetLocalTime;

/// The folder that every release since the first Win32 one has used.
pub fn folder() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("DeskSpace").join("Native")
}

pub fn file() -> PathBuf {
    folder().join("diagnostics.log")
}

pub fn windows_build() -> String {
    let mut build = [0u16; 32];
    let mut size = size_of_val(&build) as u32;
    unsafe {
        _ = RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"),
            w!("CurrentBuildNumber"),
            RRF_RT_REG_SZ,
            None,
            Some(build.as_mut_ptr() as _),
            Some(&mut size),
        )
    };
    from_wide(&build)
}

pub fn add(text: &str) {
    let path = file();
    _ = std::fs::create_dir_all(folder());
    if path.metadata().is_ok_and(|m| m.len() > 128 * 1024) {
        _ = std::fs::remove_file(&path);
    }
    let t = unsafe { GetLocalTime() };
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let (day, time) = ((t.wYear, t.wMonth, t.wDay), (t.wHour, t.wMinute, t.wSecond));
        _ = writeln!(f, "{}-{:02}-{:02} {:02}:{:02}:{:02} {text}", day.0, day.1, day.2, time.0, time.1, time.2);
    }
}
