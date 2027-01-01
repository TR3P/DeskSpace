//! Dragging files between the desktop and other windows, and onto desktop items that take them, such
//! as folders and the Recycle Bin. The shell does the work, so it is the same as in Explorer.
use super::app::{cursor, mouse_is_down, with, App};
use super::from_wide;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use windows::core::{implement, Ref, Result, BOOL, HRESULT};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::WindowFromPoint;

pub const ANY: DROPEFFECT = DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_MOVE.0 | DROPEFFECT_LINK.0);

/// For files that a Space only refers to. Dragging them out of it never moves them.
pub const KEEP: DROPEFFECT = DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_LINK.0);

/// Before the ID of a Space that stands for a folder, where the name of an item would be.
pub const SPACE: &str = "space:";

/// Something that takes what is dragged over it.
struct Over {
    /// None for the desktop itself.
    item: Option<String>,
    target: IDropTarget,
    effect: DROPEFFECT,
}

/// Files on their way.
pub struct Load {
    data: IDataObject,
    /// What the source allows.
    allowed: DROPEFFECT,
    over: Option<Over>,
    /// Items that don't take them.
    closed: Vec<String>,
}

impl Load {
    pub fn new(data: IDataObject) -> Self {
        Self::only(data, ANY)
    }

    /// Only for these effects, whatever the keys ask for.
    pub fn only(data: IDataObject, allowed: DROPEFFECT) -> Self {
        Self { data, allowed, over: None, closed: Vec::new() }
    }

    /// Whether an item, or the desktop itself, takes the files. `find` gets what it takes them with.
    pub fn accepts(&mut self, item: Option<&str>, find: impl FnOnce() -> Option<IDropTarget>, keys: MODIFIERKEYS_FLAGS, at: (i32, i32)) -> bool {
        let at = POINTL { x: at.0, y: at.1 };
        let mut effect = self.allowed;
        if let Some(over) = self.over.as_mut().filter(|o| o.item.as_deref() == item) {
            // The keys can change what happens.
            let done = unsafe { over.target.DragOver(keys, at, &mut effect) };
            over.effect = done.map_or(DROPEFFECT_NONE, |_| effect);
            return over.effect != DROPEFFECT_NONE;
        }
        self.leave();
        if item.is_some_and(|i| self.closed.iter().any(|c| c == i)) {
            return false;
        }
        let entered = find().filter(|t| unsafe { t.DragEnter(&self.data, keys, at, &mut effect) }.is_ok());
        let takes = entered.is_some() && effect != DROPEFFECT_NONE;
        self.over = entered.map(|target| Over { item: item.map(String::from), target, effect });
        if !takes {
            self.leave();
            self.closed.extend(item.map(String::from));
        }
        takes
    }

    pub fn leave(&mut self) {
        if let Some(over) = self.over.take() {
            unsafe { _ = over.target.DragLeave() };
        }
    }

    pub fn effect(&self) -> DROPEFFECT {
        self.over.as_ref().map_or(DROPEFFECT_NONE, |o| o.effect)
    }

    /// Drops the files on what they are over. The app must not be borrowed, because questions can come
    /// up, and messages keep arriving meanwhile.
    pub fn finish(mut self, keys: MODIFIERKEYS_FLAGS, at: (i32, i32)) -> DROPEFFECT {
        let Some(over) = self.over.take() else { return DROPEFFECT_NONE };
        let (at, mut effect) = (POINTL { x: at.0, y: at.1 }, self.allowed);
        unsafe {
            _ = over.target.Drop(&self.data, keys, at, &mut effect);
        }
        effect
    }
}

/// The keys and buttons that are down, as drop targets want them.
pub fn held() -> MODIFIERKEYS_FLAGS {
    let all = [(VK_LBUTTON, MK_LBUTTON), (VK_RBUTTON, MK_RBUTTON), (VK_CONTROL, MK_CONTROL), (VK_SHIFT, MK_SHIFT)];
    all.into_iter().filter(|k| unsafe { GetKeyState(k.0 .0 as i32) } < 0).fold(MODIFIERKEYS_FLAGS(0), |a, k| a | k.1)
}

/// Lets go of files over an item, which the app has noted before.
pub fn drop_noted() {
    if let Some((load, at)) = with(App::take_drop).flatten() {
        load.finish(held(), at);
        with(App::files_handled);
    }
}

/// Hands dragged items over to Windows while the pointer is on another app. `hwnd` had the mouse, and
/// gets it back when the pointer returns to the desktop.
pub fn drag_out(hwnd: HWND) {
    let Some((data, allowed)) = with(App::start_out).flatten() else { return };
    let back = Rc::new(Cell::new(false));
    let source: IDropSource = Source { back: back.clone() }.into();
    unsafe {
        _ = ReleaseCapture();
        let effect = SHDoDragDrop(Some(hwnd), &data, &source, allowed).unwrap_or_default();
        let back = back.get() && mouse_is_down();
        if back {
            SetCapture(hwnd);
        }
        with(|a| a.end_out(back, effect == DROPEFFECT_MOVE));
    }
}

#[implement(IDropSource)]
struct Source {
    back: Rc<Cell<bool>>,
}

impl IDropSource_Impl for Source_Impl {
    fn QueryContinueDrag(&self, escape: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        if escape.as_bool() {
            return DRAGDROP_S_CANCEL;
        }
        if keys.0 & MK_LBUTTON.0 == 0 {
            return DRAGDROP_S_DROP;
        }
        if with(|a| a.is_desktop_at(cursor())) == Some(true) {
            self.back.set(true);
            return DRAGDROP_S_CANCEL;
        }
        S_OK
    }

    fn GiveFeedback(&self, _: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

thread_local! {
    static FILES: IDropTarget = Files::default().into();
}

/// Lets files from other windows be dropped on a window of the desktop.
pub fn take_files(hwnd: HWND) {
    unsafe { _ = FILES.with(|f| RegisterDragDrop(hwnd, f)) };
}

/// Windows wants this before the window goes away.
pub fn refuse_files(hwnd: HWND) {
    unsafe { _ = RevokeDragDrop(hwnd) };
}

/// Files that are dragged here from another window.
struct Visit {
    load: Load,
    names: Vec<String>,
    /// The mouse buttons that drag them. A drop comes without them, but the shell shows its menu for the
    /// right one, so it still has to know.
    buttons: MODIFIERKEYS_FLAGS,
    /// All of them are on the desktop already, such as from a window that shows it.
    known: bool,
    /// A Space would only refer to them, so they stay where they are.
    linked: bool,
    /// The Space here doesn't take them.
    refused: bool,
}

/// Takes files from other windows, for the desktop, a Space, or an item in either.
#[implement(IDropTarget)]
#[derive(Default)]
struct Files {
    visit: RefCell<Option<Visit>>,
    /// Shows the picture that comes with the files.
    helper: RefCell<Option<IDropTargetHelper>>,
}

impl Files {
    /// Finds out what a drop would do here, and shows it.
    fn go_on(&self, visit: &mut Visit, keys: MODIFIERKEYS_FLAGS, at: (i32, i32)) -> DROPEFFECT {
        visit.refused = false;
        let Some((item, space)) = with(|a| a.under(at)) else { return DROPEFFECT_NONE };
        let folder = space.and_then(|key| with(|a| a.folder_space(key, &visit.names, keys)).flatten());
        let into = item.is_some() && visit.load.accepts(item.as_deref(), || with(|a| a.drop_target(item.as_deref())).flatten(), keys, at);
        let count = visit.names.len().max(1);
        if into {
            visit.linked = false;
            with(|a| a.show_visit(item, None));
            return visit.load.effect();
        }
        with(|a| a.show_visit(None, space.map(|key| (key, count))));
        if let Some(name) = folder {
            // Like dropping on that folder in Explorer.
            visit.linked = false;
            let takes = name.is_some_and(|n| visit.load.accepts(Some(&n), || with(|a| a.drop_target(Some(&n))).flatten(), keys, at));
            if !takes {
                visit.load.leave();
                with(|a| a.show_visit(None, None));
            }
            visit.refused = !takes;
            return visit.load.effect();
        }
        visit.linked = space.is_some() && visit.is_plain(keys) && !visit.known && with(|a| a.takes_links(&visit.names)) == Some(true);
        if visit.linked {
            visit.load.leave();
            // The pointer shows one of these. A drop does neither.
            let allowed = visit.load.allowed;
            return if allowed.contains(DROPEFFECT_LINK) { DROPEFFECT_LINK } else { DROPEFFECT(allowed.0 & DROPEFFECT_COPY.0) };
        }
        if visit.stays(keys) {
            visit.load.leave();
            return DROPEFFECT(visit.load.allowed.0 & DROPEFFECT_MOVE.0);
        }
        visit.load.accepts(None, || with(|a| a.drop_target(None)).flatten(), keys, at);
        visit.load.effect()
    }
}

impl Visit {
    /// Only their place changes.
    fn stays(&self, keys: MODIFIERKEYS_FLAGS) -> bool {
        self.known && self.is_plain(keys)
    }

    /// Without a key or the right button, which ask for something else.
    fn is_plain(&self, keys: MODIFIERKEYS_FLAGS) -> bool {
        keys.0 & (MK_CONTROL.0 | MK_SHIFT.0 | MK_RBUTTON.0) == 0
    }
}

impl IDropTarget_Impl for Files_Impl {
    fn DragEnter(&self, data: Ref<IDataObject>, keys: MODIFIERKEYS_FLAGS, at: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            let (p, data) = (POINT { x: at.x, y: at.y }, data.ok()?.clone());
            let names = file_names(&data);
            let known = !names.is_empty() && with(|a| a.has_items(&names)) == Some(true);
            let mut visit = Visit { load: Load { allowed: *effect, ..Load::new(data.clone()) }, names, buttons: MODIFIERKEYS_FLAGS(keys.0 & (MK_LBUTTON.0 | MK_RBUTTON.0)), known, linked: false, refused: false };
            *effect = self.go_on(&mut visit, keys, (at.x, at.y));
            self.visit.replace(Some(visit));
            let helper = CoCreateInstance::<_, IDropTargetHelper>(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER).ok();
            if let Some(h) = &helper {
                _ = h.DragEnter(WindowFromPoint(p), &data, &p, *effect);
            }
            self.helper.replace(helper);
        }
        Ok(())
    }

    fn DragOver(&self, keys: MODIFIERKEYS_FLAGS, at: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        // Not kept borrowed, because calls to the shell can let other messages in.
        let Some(mut visit) = self.visit.take() else { return Ok(()) };
        unsafe {
            visit.load.allowed = *effect;
            *effect = self.go_on(&mut visit, keys, (at.x, at.y));
            self.visit.replace(Some(visit));
            if let Some(h) = &*self.helper.borrow() {
                _ = h.DragOver(&POINT { x: at.x, y: at.y }, *effect);
            }
        }
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        if let Some(mut visit) = self.visit.take() {
            visit.load.leave();
        }
        with(|a| a.show_visit(None, None));
        if let Some(h) = self.helper.take() {
            unsafe { _ = h.DragLeave() };
        }
        Ok(())
    }

    fn Drop(&self, data: Ref<IDataObject>, keys: MODIFIERKEYS_FLAGS, at: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        let Some(mut visit) = self.visit.take() else { return Ok(()) };
        let now = (at.x, at.y);
        unsafe {
            visit.load.allowed = *effect;
            let all = keys | visit.buttons;
            let last = self.go_on(&mut visit, all, now);
            if let Some(h) = self.helper.take() {
                _ = h.Drop(data.ok()?, &POINT { x: at.x, y: at.y }, last);
            }
            let into = visit.load.over.as_ref().is_some_and(|o| o.item.is_some());
            with(|a| a.show_visit(None, None));
            *effect = if visit.refused {
                DROPEFFECT_NONE
            } else if visit.linked {
                with(|a| a.put_links(&visit.names, now));
                // Otherwise the source could delete them.
                DROPEFFECT_NONE
            } else if !into && visit.stays(all) {
                with(|a| a.put_known(&visit.names, now));
                // Nothing for the source to clean up.
                DROPEFFECT_NONE
            } else {
                if !into && last != DROPEFFECT_NONE {
                    // Before the drop, because the files can be there before it returns.
                    with(|a| a.expect(&visit.names, now));
                }
                let to_folder = visit.load.over.as_ref().is_some_and(|o| o.item.as_ref().is_some_and(|i| i.starts_with(SPACE)));
                with(|a| a.hand_over(to_folder && !visit.known));
                let done = visit.load.finish(keys, now);
                with(App::files_handled);
                done
            };
        }
        Ok(())
    }
}

/// The paths of dragged files. Empty for anything else, such as text.
fn file_names(data: &IDataObject) -> Vec<String> {
    let format = FORMATETC { cfFormat: CF_HDROP.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
    unsafe {
        let Ok(mut medium) = data.GetData(&format) else { return Vec::new() };
        let files = HDROP(medium.u.hGlobal.0);
        let name = |i: u32| {
            let mut buf = vec![0u16; DragQueryFileW(files, i, None) as usize + 1];
            DragQueryFileW(files, i, Some(&mut buf));
            from_wide(&buf)
        };
        let out = (0..DragQueryFileW(files, u32::MAX, None)).map(name).collect();
        ReleaseStgMedium(&mut medium);
        out
    }
}
