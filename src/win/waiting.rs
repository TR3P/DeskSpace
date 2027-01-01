//! Keeps keys that are pressed while Desk Space waits for an answer from Explorer. COM throws them away
//! otherwise, so that Ctrl+Z, for example, now and then did nothing.
use super::{access, app};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use windows::core::implement;
use windows::Win32::Media::Audio::{CoRegisterMessageFilter, IMessageFilter, IMessageFilter_Impl};
use windows::Win32::Media::HTASK;
use windows::Win32::System::Com::{INTERFACEINFO, PENDINGMSG_WAITDEFPROCESS, SERVERCALL_ISHANDLED};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetCapture, GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Ctrl, Shift and Alt.
type Held = [bool; 3];

thread_local! {
    /// Keys, with what was held when they were pressed.
    static KEPT: RefCell<VecDeque<(MSG, Held)>> = const { RefCell::new(VecDeque::new()) };
    /// What was held with the kept key that is being handled.
    static THEN: Cell<Option<Held>> = const { Cell::new(None) };
}

#[implement(IMessageFilter)]
struct Waiting;

impl IMessageFilter_Impl for Waiting_Impl {
    fn HandleInComingCall(&self, _: u32, _: HTASK, _: u32, _: *const INTERFACEINFO) -> u32 {
        SERVERCALL_ISHANDLED.0 as u32
    }

    /// Doesn't try again, as without this filter.
    fn RetryRejectedCall(&self, _: HTASK, _: u32, _: u32) -> u32 {
        u32::MAX
    }

    /// Something happened before the answer came. Asking COM to leave keys alone doesn't help.
    fn MessagePending(&self, _: HTASK, _: u32, _: u32) -> u32 {
        unsafe { keep() };
        PENDINGMSG_WAITDEFPROCESS.0 as u32
    }
}

/// Takes the keys that wait for the desktop out of the queue. Menus and drags have a loop of their own
/// that needs them.
unsafe fn keep() {
    let mut now = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    let in_menu = GetGUIThreadInfo(windows::Win32::System::Threading::GetCurrentThreadId(), &mut now).is_err() || now.flags.contains(GUI_INMENUMODE);
    if in_menu || !GetCapture().is_invalid() {
        return;
    }
    let mut msg = MSG::default();
    // From a key down to a key up. Characters come only after this thread handled the key.
    while PeekMessageW(&mut msg, None, WM_KEYDOWN, WM_KEYUP, PM_NOREMOVE).as_bool() && access::is_class(msg.hwnd, app::FLOOR) {
        if !PeekMessageW(&mut msg, Some(msg.hwnd), WM_KEYDOWN, WM_KEYUP, PM_REMOVE).as_bool() {
            break;
        }
        // The desktop does nothing with a key that goes up.
        if msg.message == WM_KEYDOWN {
            KEPT.with(|k| k.borrow_mut().push_back((msg, held_now())));
        }
    }
}

fn held_now() -> Held {
    [VK_CONTROL, VK_SHIFT, VK_MENU].map(|k| unsafe { GetKeyState(k.0 as i32) } < 0)
}

/// Whether Ctrl, Shift and Alt are held, or were when a kept key was pressed. Windows isn't told about the
/// latter, or it could go on to believe that Shift is held, and delete files for good.
pub fn held() -> Held {
    THEN.get().unwrap_or_else(held_now)
}

/// Whether Explorer would take the key for another one, because it only knows what is held now.
pub fn is_outdated() -> bool {
    THEN.get().is_some_and(|t| t != held_now())
}

/// Handles the keys that were kept, as if they came now.
pub fn hand_back(mut handle: impl FnMut(&MSG)) {
    while let Some((msg, held)) = KEPT.with(|k| k.borrow_mut().pop_front()) {
        THEN.set(Some(held));
        handle(&msg);
        THEN.set(None);
    }
}

/// For the thread that calls it, after it started using COM.
pub fn keep_keys(on: bool) {
    let filter = on.then(|| IMessageFilter::from(Waiting));
    unsafe { _ = CoRegisterMessageFilter(filter.as_ref(), None) };
}
