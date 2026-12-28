//! The notification-area icon. Explorer can be busy at sign-in, so adding the icon happens on
//! a thread of its own, and is tried again until it works.
use super::app::WM_TRAY_ADDED;
use super::{fill, paint};
use std::thread::JoinHandle;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SetTimer};

pub struct Tray {
    owner: HWND,
    message: u32,
    timer: usize,
    added: bool,
    failures: usize,
    worker: Option<JoinHandle<()>>,
    /// Explorer restarted while the worker was busy.
    again: bool,
    /// A notice that waits for the icon.
    notice: Option<String>,
}

fn data(owner: HWND, message: u32) -> NOTIFYICONDATAW {
    let mut n = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: owner,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP,
        uCallbackMessage: message,
        hIcon: paint::app_icon(),
        ..Default::default()
    };
    n.Anonymous.uVersion = NOTIFYICON_VERSION_4;
    fill(&mut n.szTip, concat!("Desk Space ", env!("CARGO_PKG_VERSION")));
    n
}

impl Tray {
    pub fn new(owner: HWND, message: u32, timer: usize) -> Self {
        Self { owner, message, timer, added: false, failures: 0, worker: None, again: false, notice: None }
    }

    /// Adds the icon, also after Explorer restarted.
    pub fn add(&mut self) {
        self.added = false;
        if self.worker.is_some() {
            self.again = true;
            return;
        }
        let (owner, message) = (self.owner.0 as isize, self.message);
        self.worker = Some(std::thread::spawn(move || unsafe {
            let owner = HWND(owner as _);
            let n = data(owner, message);
            // Changing it covers an icon that an earlier try did add.
            let there = Shell_NotifyIconW(NIM_ADD, &n).as_bool() || Shell_NotifyIconW(NIM_MODIFY, &n).as_bool();
            let ok = there && Shell_NotifyIconW(NIM_SETVERSION, &n).as_bool();
            _ = PostMessageW(Some(owner), WM_TRAY_ADDED, WPARAM(ok as usize), LPARAM(0));
        }));
    }

    pub fn finished(&mut self, ok: bool) {
        if let Some(w) = self.worker.take() {
            _ = w.join();
        }
        if std::mem::take(&mut self.again) {
            return self.add();
        }
        self.added = ok;
        if ok {
            self.failures = 0;
            if let Some(text) = self.notice.take() {
                self.notify(&text);
            }
            return;
        }
        let delay = [250, 500, 1000, 2000, 5000][self.failures.min(4)];
        self.failures += 1;
        unsafe { SetTimer(Some(self.owner), self.timer, delay, None) };
    }

    pub fn notify(&mut self, text: &str) {
        if !self.added {
            self.notice = Some(text.into());
            return;
        }
        let mut n = data(self.owner, self.message);
        n.uFlags |= NIF_INFO;
        fill(&mut n.szInfoTitle, "Desk Space");
        fill(&mut n.szInfo, text);
        unsafe { _ = Shell_NotifyIconW(NIM_MODIFY, &n) };
    }

    pub fn remove(&mut self) {
        if let Some(w) = self.worker.take() {
            _ = w.join();
        }
        unsafe { _ = Shell_NotifyIconW(NIM_DELETE, &data(self.owner, self.message)) };
    }
}
