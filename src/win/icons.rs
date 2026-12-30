//! Reads and moves the desktop icons through the documented shell interfaces. Explorer keeps
//! drawing them and handling their clicks, and no file is touched.
use windows::core::{Interface, Result, PWSTR};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::{ClientToScreen, ScreenToClient};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, IServiceProvider, CLSCTX_LOCAL_SERVER};
use windows::Win32::System::Ole::IDropTarget;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::Common::{ITEMIDLIST, STRRET};
use windows::Win32::UI::Shell::*;

/// The ID of an item within the desktop folder.
struct Pidl(*mut ITEMIDLIST);

impl Drop for Pidl {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(Some(self.0 as _)) };
    }
}

pub struct Item {
    pidl: Pidl,
    /// The path of a file, or the ID of something like the Recycle Bin.
    pub name: String,
    /// The top-left corner of its picture, in screen pixels.
    pub at: (i32, i32),
}

/// How Explorer arranges the icons, in pixels. It is the same on every display.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arrangement {
    pub spacing: (i32, i32),
    pub icon: i32,
    /// "Auto arrange icons" is on.
    pub auto: bool,
    /// "Align icons to grid" is on.
    pub snap: bool,
}

pub struct Icons {
    view: IFolderView2,
    folder: IShellFolder,
    list: HWND,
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
            let on = |f: FOLDERFLAGS| flags & f.0 as u32 != 0;
            Ok(Arrangement { spacing: (spacing.x, spacing.y), icon, auto: on(FWF_AUTOARRANGE), snap: on(FWF_SNAPTOGRID) })
        }
    }

    pub fn items(&self) -> Result<Vec<Item>> {
        unsafe {
            let mut out = Vec::new();
            for i in 0..self.view.ItemCount(SVGIO_ALLVIEW)? {
                // One can disappear in the meantime.
                let Ok(pidl) = self.view.Item(i).map(Pidl) else { continue };
                let (Ok(name), Ok(mut p)) = (self.name(&pidl), self.view.GetItemPosition(pidl.0)) else { continue };
                _ = ClientToScreen(self.list, &mut p);
                out.push(Item { pidl, name, at: (p.x, p.y) });
            }
            Ok(out)
        }
    }

    /// Where an item is now, in screen pixels. None if it is gone.
    pub fn position(&self, item: &Item) -> Option<(i32, i32)> {
        unsafe {
            let mut p = self.view.GetItemPosition(item.pidl.0).ok()?;
            _ = ClientToScreen(self.list, &mut p);
            Some((p.x, p.y))
        }
    }

    /// Whether Windows does something with files that are dropped on this item, like a folder or an app.
    pub fn takes_drops(&self, item: &Item) -> bool {
        // Explorer asks for the same thing. The attributes of an item can't tell, they say yes for a text file.
        let ids = [item.pidl.0 as *const ITEMIDLIST];
        unsafe { self.folder.GetUIObjectOf::<IDropTarget>(self.list, &ids, None) }.is_ok()
    }

    /// Turns off "Auto arrange icons" and "Align icons to grid", which would move items off their cells.
    pub fn arrange_freely(&self) -> Result<()> {
        unsafe { self.view.SetCurrentFolderFlags((FWF_AUTOARRANGE.0 | FWF_SNAPTOGRID.0) as u32, 0) }
    }

    unsafe fn name(&self, pidl: &Pidl) -> Result<String> {
        let (mut name, mut text) = (STRRET::default(), PWSTR::null());
        self.folder.GetDisplayNameOf(pidl.0, SHGDN_FORPARSING, &mut name)?;
        StrRetToStrW(&mut name, Some(pidl.0), &mut text)?;
        let out = String::from_utf16_lossy(text.as_wide());
        CoTaskMemFree(Some(text.0 as _));
        Ok(out)
    }

    pub fn is_selected(&self, item: &Item) -> bool {
        unsafe { self.view.GetSelectionState(item.pidl.0) }.is_ok_and(|s| s & SVSI_SELECT.0 as u32 != 0)
    }

    /// Moves items to these screen positions, all in one call. Doesn't select them.
    pub fn place(&self, items: &[(&Item, (i32, i32))]) -> Result<()> {
        if items.is_empty() {
            return Ok(());
        }
        let ids: Vec<_> = items.iter().map(|(i, _)| i.pidl.0 as *const ITEMIDLIST).collect();
        let points: Vec<_> = items
            .iter()
            .map(|&(_, (x, y))| {
                let mut p = POINT { x, y };
                unsafe { _ = ScreenToClient(self.list, &mut p) };
                p
            })
            .collect();
        unsafe { self.view.SelectAndPositionItems(ids.len() as u32, ids.as_ptr(), Some(points.as_ptr()), SVSI_POSITIONITEM.0 as u32) }
    }
}
