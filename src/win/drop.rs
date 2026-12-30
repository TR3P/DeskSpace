//! Takes the drop of desktop icons over a grid. Explorer would put them where the mouse button is
//! released first, and they would jump from there to their cells.
use super::app::{child, destroy, with, App, PREVIEW};
use super::desktop::Desktop;
use deskspace_core::rect::Rect;
use std::cell::{Cell, RefCell};
use windows::core::{implement, Ref, Result, HRESULT};
use windows::Win32::Foundation::{E_OUTOFMEMORY, GlobalFree, COLORREF, HWND, POINT, POINTL};
use windows::Win32::System::Com::{CoCreateInstance, IDataObject, CLSCTX_INPROC_SERVER, DVASPECT_CONTENT, FORMATETC, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL};
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{
    CLSID_DragDropHelper, IDropTargetHelper, CFSTR_DROPDESCRIPTION, DROPDESCRIPTION, DROPIMAGETYPE, DROPIMAGE_INVALID, DROPIMAGE_NOIMAGE,
};
use windows::Win32::UI::WindowsAndMessaging::*;

thread_local! {
    /// Whether a drop would go into a cell. Explorer can ask while the app is in use.
    static ACCEPT: Cell<bool> = const { Cell::new(false) };
}

/// An invisible window in front of the icons. It is only there while dragged icons are over a grid,
/// and not on top of other items, so that Windows still handles a drop on a folder.
pub struct DropArea {
    hwnd: HWND,
    parent: HWND,
    shown: Option<Rect>,
}

impl DropArea {
    pub fn new(parent: HWND) -> Result<Self> {
        let hwnd = child(PREVIEW, parent, true)?;
        // Destroys the window if something fails.
        let area = Self { hwnd, parent, shown: None };
        unsafe {
            SetLayeredWindowAttributes(hwnd, COLORREF(0), 1, LWA_ALPHA)?;
            let helper = CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER)?;
            let target: IDropTarget = Target { hwnd, helper, data: RefCell::default(), label: Cell::new(DROPIMAGE_INVALID) }.into();
            RegisterDragDrop(hwnd, &target)?;
        }
        Ok(area)
    }

    /// Covers a Space, or nothing.
    pub fn cover(&mut self, space: Option<Rect>, accept: bool) {
        ACCEPT.set(accept);
        if self.shown == space {
            return;
        }
        self.shown = space;
        unsafe {
            _ = match space {
                Some(r) => {
                    let (x, y) = Desktop::to_child(self.parent, r.x, r.y);
                    SetWindowPos(self.hwnd, Some(HWND_TOP), x, y, r.w, r.h, SWP_NOACTIVATE | SWP_SHOWWINDOW)
                }
                None => SetWindowPos(self.hwnd, None, 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_HIDEWINDOW),
            };
        }
    }
}

impl Drop for DropArea {
    fn drop(&mut self) {
        unsafe { _ = RevokeDragDrop(self.hwnd) };
        destroy(self.hwnd);
    }
}

#[implement(IDropTarget)]
struct Target {
    hwnd: HWND,
    /// Draws the picture of the dragged icons.
    helper: IDropTargetHelper,
    data: RefCell<Option<IDataObject>>,
    /// The label at the pointer.
    label: Cell<DROPIMAGETYPE>,
}

impl Target {
    /// Hides the "Move" label, which Explorer doesn't show on the desktop either.
    fn hide_label(&self, hide: bool) {
        let label = if hide { DROPIMAGE_NOIMAGE } else { DROPIMAGE_INVALID };
        if self.label.replace(label) != label {
            // Only the label depends on it.
            _ = self.data.borrow().as_ref().map(|d| unsafe { describe(d, label) });
        }
    }
}

unsafe fn describe(data: &IDataObject, label: DROPIMAGETYPE) -> Result<()> {
    let format = FORMATETC {
        cfFormat: RegisterClipboardFormatW(CFSTR_DROPDESCRIPTION) as u16,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    };
    let memory = GlobalAlloc(GMEM_MOVEABLE, size_of::<DROPDESCRIPTION>())?;
    let at = GlobalLock(memory) as *mut DROPDESCRIPTION;
    if at.is_null() {
        _ = GlobalFree(Some(memory));
        return Err(HRESULT(E_OUTOFMEMORY.0).into());
    }
    at.write(DROPDESCRIPTION { r#type: label, ..Default::default() });
    _ = GlobalUnlock(memory);
    let medium = STGMEDIUM { tymed: format.tymed, u: STGMEDIUM_0 { hGlobal: memory }, ..Default::default() };
    // The receiver frees the memory, unless it refuses it.
    data.SetData(&format, &medium, true).inspect_err(|_| _ = GlobalFree(Some(memory)))
}

/// Shows that a drop is possible, with something that the item allows.
fn effect(allowed: DROPEFFECT) -> DROPEFFECT {
    let options = [DROPEFFECT_MOVE, DROPEFFECT_LINK, DROPEFFECT_COPY];
    options.into_iter().find(|e| ACCEPT.get() && allowed.0 & e.0 != 0).unwrap_or(DROPEFFECT_NONE)
}

fn point(p: &POINTL) -> POINT {
    POINT { x: p.x, y: p.y }
}

impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(&self, data: Ref<'_, IDataObject>, _: MODIFIERKEYS_FLAGS, at: &POINTL, out: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            *out = effect(*out);
            *self.data.borrow_mut() = data.cloned();
            self.hide_label(*out != DROPEFFECT_NONE);
            self.helper.DragEnter(self.hwnd, data.as_ref(), &point(at), *out)
        }
    }

    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, at: &POINTL, out: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            *out = effect(*out);
            self.hide_label(*out != DROPEFFECT_NONE);
            self.helper.DragOver(&point(at), *out)
        }
    }

    fn DragLeave(&self) -> Result<()> {
        self.hide_label(false);
        self.data.take();
        unsafe { self.helper.DragLeave() }
    }

    fn Drop(&self, data: Ref<'_, IDataObject>, _: MODIFIERKEYS_FLAGS, at: &POINTL, out: *mut DROPEFFECT) -> Result<()> {
        // The icons are in their cells before the dragged picture goes away.
        with(App::take_drop);
        self.hide_label(false);
        self.data.take();
        unsafe {
            // Nothing for Explorer to do. After a move, it would delete the original.
            *out = DROPEFFECT_NONE;
            self.helper.Drop(data.as_ref(), &point(at), DROPEFFECT_NONE)
        }
    }
}
