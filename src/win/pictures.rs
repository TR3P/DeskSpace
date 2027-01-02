//! Loads the pictures of desktop items on a thread of its own, since some take a while.
use super::app::WM_PICTURES;
use super::icons::{Arrangement, Pidl};
use super::paint::{label, label_line, Bitmap};
use deskspace_core::flow;
use deskspace_core::layout::IconSize;
use deskspace_core::rect::Rect;
use deskspace_core::tile::Tile;
use std::sync::{Arc, Mutex};
use windows::core::Result;
use windows::Win32::Foundation::{E_FAIL, HWND, LPARAM, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::SystemServices::SFGAO_LINK;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, DrawIconEx, PeekMessageW, PostMessageW, DI_NORMAL, HICON, MSG, PM_REMOVE};

/// How a Space shows an item, if it isn't like on the desktop.
#[derive(Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Shape {
    /// In a list with icons of this size, on a display with this scale.
    Row(Option<IconSize>, f64),
    /// With an icon of another size.
    Icon(Arrangement),
    /// Only the icon, in this size, for the search.
    Small(i32),
}

pub struct Job {
    pub name: String,
    pub label: String,
    pub pidl: Pidl,
    pub shape: Option<Shape>,
    /// It isn't there, so it is shown paler.
    pub dim: bool,
}

/// The name of each item, what the picture is for, and the picture.
pub type Loaded = Vec<(String, Option<Shape>, Tile)>;

/// How many load at the same time, so that one that takes long doesn't hold up the others.
const THREADS: usize = 4;

/// Loads pictures, and posts each to the controller as soon as it is ready.
pub fn load(controller: HWND, jobs: Vec<Job>, a: Arrangement) {
    let controller = controller.0 as isize;
    let threads = jobs.len().min(THREADS);
    let jobs = Arc::new(Mutex::new(jobs.into_iter()));
    for _ in 0..threads {
        let jobs = jobs.clone();
        std::thread::spawn(move || unsafe {
            _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let arrow = arrow(arrow_size(a.icon));
            loop {
                // Not held while the picture loads.
                let Some(j) = jobs.lock().ok().and_then(|mut j| j.next()) else { break };
                let loaded: Loaded = vec![(j.name.clone(), j.shape, drawn(&j, a, arrow))];
                let loaded = Box::into_raw(Box::new(loaded));
                if PostMessageW(Some(HWND(controller as _)), WM_PICTURES, WPARAM(0), LPARAM(loaded as isize)).is_err() {
                    drop(Box::from_raw(loaded));
                }
            }
            _ = arrow.map(|i| DestroyIcon(i));
            CoUninitialize();
        });
    }
}

/// The pictures of a message, with all others that arrived since.
pub unsafe fn take(controller: HWND, first: LPARAM) -> Loaded {
    let mut all = *Box::from_raw(first.0 as *mut Loaded);
    let mut msg = MSG::default();
    while PeekMessageW(&mut msg, Some(controller), WM_PICTURES, WM_PICTURES, PM_REMOVE).as_bool() {
        all.extend(*Box::from_raw(msg.lParam.0 as *mut Loaded));
    }
    all
}

unsafe fn drawn(job: &Job, a: Arrangement, arrow: Option<HICON>) -> Tile {
    let mut out = match job.shape {
        None => tile(job, a, arrow),
        Some(Shape::Row(size, scale)) => row(job, a, size, scale),
        Some(Shape::Small(size)) => small(job, size),
        Some(Shape::Icon(a)) => {
            let arrow = self::arrow(arrow_size(a.icon));
            let out = tile(job, a, arrow);
            _ = arrow.map(|i| DestroyIcon(i));
            out
        }
    };
    if job.dim {
        out.dim();
    }
    out
}

/// The space above the picture in a cell, like Explorer leaves it.
const MARGIN: i32 = 7;

/// Where the name goes in a cell. There is room for two lines.
pub fn label_area(a: &Arrangement) -> Rect {
    let top = MARGIN + a.icon + 3;
    Rect::new(2, top, (a.spacing.0 - 4).max(1), (a.spacing.1 - top - 2).max(1))
}

/// Where the name starts in a row of a list. The icon is before it.
pub fn row_text(size: Option<IconSize>, scale: f64) -> i32 {
    flow::small_icon(size, scale) + (14.0 * scale).round() as i32
}

/// A row of a list: a small icon, and the whole name next to it.
unsafe fn row(job: &Job, a: Arrangement, size: Option<IconSize>, scale: f64) -> Tile {
    let (icon, h) = (flow::small_icon(size, scale), flow::list_row(size, scale));
    let (left, top) = ((6.0 * scale).round() as i32, (h - icon) / 2);
    let text = label_line(&job.label).ok();
    let mut tile = Tile::new(row_text(size, scale) + text.as_ref().map_or(0, |t| t.1) + 3, h);
    tile.add(&small(job, icon), left, top);
    if let Some((cover, w, line)) = text {
        let area = Rect::new(row_text(size, scale), (h - line) / 2, w, line);
        match a.plate {
            Some(plate) => tile.add_plate(&cover, area, Rect::new(0, 0, w, line), plate),
            None => tile.add_text(&cover, area, a.shadow),
        }
    }
    tile
}

/// Only the icon, without the name.
unsafe fn small(job: &Job, icon: i32) -> Tile {
    let mut tile = Tile::new(icon, icon);
    if let Ok((picture, is_link)) = picture(&job.pidl, icon) {
        tile.add(&picture, (icon - picture.w) / 2, (icon - picture.h) / 2);
        let size = icon / 2;
        if let Some(arrow) = is_link.then(|| arrow(size)).flatten() {
            if let Ok(arrow) = draw_icon(arrow, size) {
                tile.add(&arrow, 0, icon - arrow.h);
            }
            _ = DestroyIcon(arrow);
        }
    }
    tile
}

unsafe fn tile(job: &Job, a: Arrangement, arrow: Option<HICON>) -> Tile {
    let mut tile = Tile::new(a.spacing.0, a.spacing.1);
    let corner = ((a.spacing.0 - a.icon) / 2, MARGIN);
    if let Ok((picture, is_link)) = picture(&job.pidl, a.icon) {
        // Thumbnails can be smaller, or not square.
        tile.add(&picture, corner.0 + (a.icon - picture.w) / 2, corner.1 + a.icon - picture.h);
        if let Some(arrow) = arrow.filter(|_| is_link).and_then(|i| draw_icon(i, arrow_size(a.icon)).ok()) {
            tile.add(&arrow, corner.0, corner.1 + a.icon - arrow.h);
        }
    }
    let area = label_area(&a);
    if let Ok((cover, text)) = label(&job.label, area.w, area.h) {
        match a.plate {
            Some(plate) => tile.add_plate(&cover, area, text, plate),
            None => tile.add_text(&cover, area, a.shadow),
        }
        tile.catch_clicks(Rect::new(area.x + text.x, area.y + text.y, text.w, text.h));
    }
    tile.catch_clicks(Rect::new(corner.0, corner.1, a.icon, a.icon));
    tile
}

unsafe fn picture(pidl: &Pidl, size: i32) -> Result<(Tile, bool)> {
    let item: IShellItem = SHCreateItemFromIDList(pidl.0)?;
    let is_link = item.GetAttributes(SFGAO_LINK).is_ok_and(|a| a.0 & SFGAO_LINK.0 != 0);
    let images: IShellItemImageFactory = windows::core::Interface::cast(&item)?;
    let bitmap = images.GetImage(SIZE { cx: size, cy: size }, SIIGBF_RESIZETOFIT)?;
    let tile = read_bitmap(bitmap);
    _ = DeleteObject(bitmap.into());
    Ok((tile?, is_link))
}

unsafe fn read_bitmap(bitmap: HBITMAP) -> Result<Tile> {
    let mut info = BITMAP::default();
    GetObjectW(bitmap.into(), size_of::<BITMAP>() as i32, Some(&mut info as *mut _ as _));
    let mut tile = Tile::new(info.bmWidth, info.bmHeight);
    let mut format = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: tile.w,
            biHeight: -tile.h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let dc = CreateCompatibleDC(None);
    let rows = GetDIBits(dc, bitmap, 0, tile.h as u32, Some(tile.px.as_mut_ptr() as _), &mut format, DIB_RGB_COLORS);
    _ = DeleteDC(dc);
    if rows == 0 {
        return Err(E_FAIL.into());
    }
    if tile.px.chunks_exact(4).all(|p| p[3] == 0) {
        // A picture without transparency.
        tile.px.chunks_exact_mut(4).for_each(|p| p[3] = 255);
    } else if tile.px.chunks_exact(4).any(|p| p[..3].iter().any(|c| *c > p[3])) {
        for p in tile.px.chunks_exact_mut(4) {
            let a = p[3] as u32;
            p[..3].iter_mut().for_each(|c| *c = (*c as u32 * a / 255) as u8);
        }
    }
    Ok(tile)
}

/// The arrow fills the lower left part of its own picture. This makes it as large as in Explorer.
fn arrow_size(icon: i32) -> i32 {
    icon * 2 / 3
}

/// The arrow that Windows puts on shortcuts.
unsafe fn arrow(size: i32) -> Option<HICON> {
    let mut info = SHSTOCKICONINFO { cbSize: size_of::<SHSTOCKICONINFO>() as u32, ..Default::default() };
    SHGetStockIconInfo(SIID_LINK, SHGSI_ICONLOCATION, &mut info).ok()?;
    let mut icon = HICON::default();
    let path = windows::core::PCWSTR(info.szPath.as_ptr());
    SHDefExtractIconW(path, info.iIcon, 0, Some(&mut icon), None, size as u32).ok().ok()?;
    (!icon.is_invalid()).then_some(icon)
}

unsafe fn draw_icon(icon: HICON, size: i32) -> Result<Tile> {
    let mut bitmap = Bitmap::new(size, size)?;
    DrawIconEx(bitmap.dc, 0, 0, icon, size, size, 0, None, DI_NORMAL)?;
    Ok(Tile { w: size, h: size, px: bitmap.pixels().to_vec() })
}
