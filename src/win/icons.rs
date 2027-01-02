//! Reads the desktop items of Explorer through the documented shell interfaces. No file is touched,
//! and Explorer's own icons stay where they are.
use super::outside;
use deskspace_core::theme;
use windows::core::{w, Interface, Result, PWSTR};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemAlloc, CoTaskMemFree, IDataObject, IServiceProvider, CLSCTX_LOCAL_SERVER};
use windows::Win32::System::Ole::IDropTarget;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::Common::{ITEMIDLIST, STRRET};
use windows::Win32::UI::Shell::*;

/// The ID of an item within the desktop folder.
pub struct Pidl(pub *mut ITEMIDLIST);

// It is plain memory that belongs to its owner.
unsafe impl Send for Pidl {}

impl Pidl {
    pub fn is(&self, other: &Pidl) -> bool {
        unsafe { ILIsEqual(self.0, other.0).as_bool() }
    }

    /// For a file. Windows allows that, and the ID means the same later.
    pub fn bytes(&self) -> Vec<u8> {
        unsafe { std::slice::from_raw_parts(self.0 as *const u8, ILGetSize(Some(self.0)) as usize) }.to_vec()
    }

    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if !deskspace_core::keep::is_id(bytes) {
            return None;
        }
        unsafe {
            let p = CoTaskMemAlloc(bytes.len());
            (!p.is_null()).then(|| {
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), p as *mut u8, bytes.len());
                Self(p as _)
            })
        }
    }
}

impl Clone for Pidl {
    fn clone(&self) -> Self {
        Self(unsafe { ILClone(self.0) })
    }
}

impl Drop for Pidl {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(Some(self.0 as _)) };
    }
}

#[derive(Clone)]
pub struct Item {
    pub pidl: Pidl,
    /// The path of a file, or the ID of something like the Recycle Bin.
    pub name: String,
    /// The name that Explorer shows.
    pub label: String,
    /// It is somewhere else than on the desktop, and a Space refers to it.
    pub outside: bool,
    /// Such a file isn't there now.
    pub missing: bool,
    /// Where Explorer has the top-left corner of its picture, in screen pixels.
    pub at: (i32, i32),
}

/// How Explorer arranges the icons, in pixels. It is the same on every display.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Arrangement {
    pub spacing: (i32, i32),
    pub icon: i32,
    /// "Align icons to grid" is on.
    pub snap: bool,
    /// The names have a shadow.
    pub shadow: bool,
    /// The names have a background of their own, in this color and with this ink.
    pub plate: Option<(u32, u32)>,
}

pub struct Icons {
    view: IFolderView2,
    folder: IShellFolder,
    list: HWND,
}

/// "Use drop shadows for icon labels on the desktop" in the performance options of Windows.
fn name_shadow() -> bool {
    let (mut on, mut size) = (1u32, 4u32);
    let key = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced");
    unsafe { _ = RegGetValueW(HKEY_CURRENT_USER, key, w!("ListviewShadow"), RRF_RT_REG_DWORD, None, Some(&mut on as *mut _ as _), Some(&mut size)) };
    on != 0
}

impl Icons {
    /// Connects to the desktop of Explorer. `list` is the window that shows the icons.
    pub fn open(list: HWND) -> Result<Self> {
        unsafe {
            let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)?;
            let (desktop, none) = (VARIANT::from(0i32), VARIANT::default());
            let mut hwnd = 0;
            let found = windows.FindWindowSW(&desktop, &none, SWC_DESKTOP, &mut hwnd, SWFO_NEEDDISPATCH)?;
            let browser: IShellBrowser = found.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
            Ok(Self { view: browser.QueryActiveShellView()?.cast()?, folder: SHGetDesktopFolder()?, list })
        }
    }

    pub fn arrangement(&self) -> Result<Arrangement> {
        unsafe {
            let (mut spacing, mut mode, mut icon) = (POINT::default(), FOLDERVIEWMODE::default(), 0);
            self.view.GetSpacing(&mut spacing)?;
            self.view.GetViewModeAndIconSize(&mut mode, &mut icon)?;
            let flags = self.view.GetCurrentFolderFlags()?;
            let snap = flags & (FWF_SNAPTOGRID.0 | FWF_AUTOARRANGE.0) as u32 != 0;
            // Windows tells the spacing in pixels, but not the size of an icon.
            let icon = icon * (GetDpiForWindow(self.list) as i32).max(96) / 96;
            Ok(Arrangement { spacing: (spacing.x, spacing.y), icon, snap, shadow: name_shadow(), plate: theme::now().contrast.map(|c| (c.back, c.text)) })
        }
    }

    pub fn count(&self) -> Result<usize> {
        Ok(unsafe { self.view.ItemCount(SVGIO_ALLVIEW)? } as usize)
    }

    pub fn items(&self) -> Result<Vec<Item>> {
        unsafe {
            let mut out = Vec::new();
            for i in 0..self.view.ItemCount(SVGIO_ALLVIEW)? {
                // One can disappear in the meantime.
                let Ok(pidl) = self.view.Item(i).map(Pidl) else { continue };
                let (Ok(name), Ok(mut p)) = (self.text(&pidl, SHGDN_FORPARSING), self.view.GetItemPosition(pidl.0)) else { continue };
                let label = self.text(&pidl, SHGDN_NORMAL).unwrap_or_default();
                _ = ClientToScreen(self.list, &mut p);
                out.push(Item { pidl, name, label, outside: false, missing: false, at: (p.x, p.y) });
            }
            Ok(out)
        }
    }

    unsafe fn text(&self, pidl: &Pidl, kind: SHGDNF) -> Result<String> {
        let (mut name, mut text) = (STRRET::default(), PWSTR::null());
        self.folder.GetDisplayNameOf(pidl.0, kind, &mut name)?;
        StrRetToStrW(&mut name, Some(pidl.0), &mut text)?;
        let out = String::from_utf16_lossy(text.as_wide());
        CoTaskMemFree(Some(text.0 as _));
        Ok(out)
    }

    /// Selects items in Explorer, so that its menu is about them. "Rename" is about the first one.
    pub fn select(&self, first: &Item, others: &[&Item]) -> Result<()> {
        let flags = SVSI_SELECT.0 | SVSI_DESELECTOTHERS.0 | SVSI_FOCUSED.0 | SVSI_NOTAKEFOCUS.0;
        let others: Vec<_> = others.iter().map(|i| i.pidl.0 as *const ITEMIDLIST).collect();
        unsafe {
            self.view.SelectAndPositionItems(1, &(first.pidl.0 as *const _), None, flags as u32)?;
            if others.is_empty() {
                return Ok(());
            }
            self.view.SelectAndPositionItems(others.len() as u32, others.as_ptr(), None, (SVSI_SELECT.0 | SVSI_NOTAKEFOCUS.0) as u32)
        }
    }

    /// Opens the box for a new name on the first selected item.
    pub fn rename(&self) -> Result<()> {
        unsafe { self.view.DoRename() }
    }

    /// The files of these items, for dragging them.
    pub fn data(&self, items: &[&Item]) -> Result<IDataObject> {
        if items.iter().any(|i| i.outside) {
            return outside::data(&items.iter().map(|i| i.pidl.clone()).collect::<Vec<_>>());
        }
        let items: Vec<_> = items.iter().map(|i| i.pidl.0 as *const ITEMIDLIST).collect();
        unsafe { self.folder.GetUIObjectOf(HWND::default(), &items, None) }
    }

    /// What an item takes dragged files with, or the desktop itself. None if it doesn't take any.
    pub fn target(&self, item: Option<&Item>) -> Option<IDropTarget> {
        unsafe {
            match item {
                Some(i) if i.outside => outside::target(&i.pidl),
                Some(i) => self.folder.GetUIObjectOf(HWND::default(), &[i.pidl.0 as *const _], None),
                None => self.folder.CreateViewObject(HWND::default()),
            }
            .ok()
        }
    }

    pub fn select_none(&self) -> Result<()> {
        unsafe { self.view.cast::<IShellView>()?.SelectItem(std::ptr::null(), SVSI_DESELECTOTHERS.0 as u32) }
    }
}
