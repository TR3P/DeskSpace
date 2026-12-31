//! Draws text, and puts finished pictures on windows.
use super::fill;
use deskspace_core::geometry::{self, Header};
use deskspace_core::glass::{self, Backdrop, Picture};
use deskspace_core::layout::{Area, Look, Style};
use deskspace_core::panel::{self, Align, DrawText, Text};
use deskspace_core::raster::{blend, Canvas};
use deskspace_core::rect::Rect;
use std::cell::RefCell;
use std::collections::HashMap;
use windows::core::Result;
use windows::Win32::Foundation::{COLORREF, HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// A 32-bit bitmap that GDI can draw on and we can write to.
pub struct Bitmap {
    pub dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    len: usize,
}

impl Bitmap {
    pub fn new(w: i32, h: i32) -> Result<Self> {
        unsafe {
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
            let dc = CreateCompatibleDC(None);
            let old = SelectObject(dc, bitmap.into());
            Ok(Self { dc, bitmap, old, bits: bits as *mut u8, len: (w * h * 4) as usize })
        }
    }

    pub fn pixels(&mut self) -> &mut [u8] {
        unsafe {
            _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, self.len)
        }
    }

    /// Gets ready to write in white with a font. Returns what to select again at the end.
    fn ink(&self, font: HFONT) -> HGDIOBJ {
        unsafe {
            SetTextColor(self.dc, COLORREF(0xffffff));
            SetBkMode(self.dc, TRANSPARENT);
            SelectObject(self.dc, font.into())
        }
    }

    /// How much white text fills each pixel.
    fn cover(&mut self) -> Vec<[u8; 3]> {
        self.pixels().chunks_exact(4).map(|p| [p[0], p[1], p[2]]).collect()
    }
}

impl Drop for Bitmap {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            _ = DeleteObject(self.bitmap.into());
            _ = DeleteDC(self.dc);
        }
    }
}

pub const NORMAL: &str = "Segoe UI";
pub const SEMIBOLD: &str = "Segoe UI Semibold";
/// The icons of Windows 11.
const SYMBOLS: &str = "Segoe Fluent Icons";

pub fn font(family: &str, size: f64, scale: f64) -> HFONT {
    let mut f = LOGFONTW {
        lfHeight: -(size * scale).round() as i32,
        lfWeight: FW_NORMAL.0 as i32,
        lfQuality: ANTIALIASED_QUALITY,
        ..Default::default()
    };
    fill(&mut f.lfFaceName, family);
    unsafe { CreateFontIndirectW(&f) }
}

/// Draws one line of text, centered vertically and cut off with an ellipsis. GDI leaves the alpha
/// channel undefined, so it draws white on black, and the brightness becomes the coverage.
fn draw_line(c: &mut Canvas, text: &str, area: Area, family: &str, t: Text) -> Result<()> {
    let px = |v: f64| (v * c.scale).round() as i32;
    let (x, y, w, h) = (px(area.x), px(area.y), px(area.w), px(area.h));
    if text.is_empty() || w <= 0 || h <= 0 {
        return Ok(());
    }
    let mut bitmap = Bitmap::new(w, h)?;
    unsafe {
        let font = font(family, t.size, c.scale);
        let old = bitmap.ink(font);
        let side = match t.align {
            Align::Left => DT_LEFT,
            Align::Center => DT_CENTER,
            Align::Right => DT_RIGHT,
        };
        let mut r = RECT { left: 0, top: 0, right: w, bottom: h };
        let mut text: Vec<u16> = text.encode_utf16().collect();
        DrawTextW(bitmap.dc, &mut text, &mut r, side | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX);
        SelectObject(bitmap.dc, old);
        _ = DeleteObject(font.into());
    }
    for (row, line) in bitmap.pixels().chunks_exact(w as usize * 4).enumerate() {
        for (col, p) in line.chunks_exact(4).enumerate() {
            let cover = p[0].max(p[1]).max(p[2]);
            let (cx, cy) = (x + col as i32, y + row as i32);
            if cover > 0 && cx >= 0 && cy >= 0 && cx < c.w && cy < c.h {
                blend(&mut c.px[((cy * c.w + cx) * 4) as usize..][..4], t.color, cover as f32 / 255.0);
            }
        }
    }
    Ok(())
}

/// The font of Windows' own icons.
fn icon_font() -> Result<HFONT> {
    let mut f = LOGFONTW::default();
    unsafe {
        SystemParametersInfoW(SPI_GETICONTITLELOGFONT, size_of::<LOGFONTW>() as u32, Some(&mut f as *mut _ as _), Default::default())?;
        Ok(CreateFontIndirectW(&f))
    }
}

/// How much the name of a desktop item fills each pixel of an area, and where it is in there. It
/// uses the font of Windows' own icons and wraps like them.
pub fn label(text: &str, w: i32, h: i32) -> Result<(Vec<[u8; 3]>, Rect)> {
    let mut bitmap = Bitmap::new(w, h)?;
    let mut text: Vec<u16> = text.encode_utf16().collect();
    let mut used = RECT { left: 0, top: 0, right: w, bottom: h };
    unsafe {
        let font = icon_font()?;
        let old = bitmap.ink(font);
        let flags = DT_CENTER | DT_WORDBREAK | DT_EDITCONTROL | DT_END_ELLIPSIS | DT_NOPREFIX;
        let mut r = used;
        // Whole lines only.
        let mut size = SIZE::default();
        _ = GetTextExtentPoint32W(bitmap.dc, &[b'X' as u16], &mut size);
        r.bottom = (h / size.cy.max(1)).max(1) * size.cy;
        DrawTextW(bitmap.dc, &mut text.clone(), &mut r.clone(), flags);
        DrawTextW(bitmap.dc, &mut text, &mut used, flags | DT_CALCRECT);
        used.bottom = used.bottom.min(r.bottom);
        SelectObject(bitmap.dc, old);
        _ = DeleteObject(font.into());
    }
    let cover = bitmap.cover();
    let width = (used.right - used.left).clamp(0, w);
    Ok((cover, Rect::new((w - width) / 2, 0, width, used.bottom.clamp(0, h))))
}

/// The name of a desktop item on one line, with its size.
pub fn label_line(text: &str) -> Result<(Vec<[u8; 3]>, i32, i32)> {
    let text: Vec<u16> = text.encode_utf16().collect();
    unsafe {
        let font = icon_font()?;
        let mut size = SIZE::default();
        let measure = Bitmap::new(1, 1)?;
        let old = SelectObject(measure.dc, font.into());
        _ = GetTextExtentPoint32W(measure.dc, &text, &mut size);
        SelectObject(measure.dc, old);
        // Longer than any Space needs.
        let (w, h) = (size.cx.clamp(1, 2000), size.cy.max(1));
        let mut bitmap = Bitmap::new(w, h)?;
        let old = bitmap.ink(font);
        _ = TextOutW(bitmap.dc, 0, 0, &text);
        SelectObject(bitmap.dc, old);
        _ = DeleteObject(font.into());
        Ok((bitmap.cover(), w, h))
    }
}

/// Draws text with GDI.
pub struct Ink;

impl DrawText for Ink {
    fn text(&mut self, canvas: &mut Canvas, text: &str, area: Area, style: Text) {
        _ = draw_line(canvas, text, area, if style.bold { SEMIBOLD } else { NORMAL }, style);
    }

    fn symbol(&mut self, canvas: &mut Canvas, symbol: char, area: Area, color: u32) {
        _ = draw_line(canvas, symbol.encode_utf8(&mut [0; 4]), area, SYMBOLS, Text { size: area.h, bold: false, color, align: Align::Center });
    }
}

/// Draws the name of a Space on its header, and the icon before it.
pub fn draw_title(c: &mut Canvas, header: &Header, name: &str, symbol: Option<(char, u32)>, dark: bool) {
    let (w, h) = (c.w as f64 / c.scale, c.h as f64 / c.scale);
    if let Some((area, (symbol, color))) = geometry::icon_area(header, w).zip(symbol) {
        Ink.symbol(c, symbol, area, color);
    }
    let area = geometry::title_area(header, w, h);
    let color = if dark { 0xEB181818 } else { 0xEBFFFFFF };
    let text = Text { size: header.text, bold: false, color, align: Align::Left };
    _ = draw_line(c, name, area, NORMAL, text);
}

/// Draws the names of the Spaces that share this place, and whether each is in front.
pub fn draw_tabs(c: &mut Canvas, header: &Header, names: &[(&str, bool)], dark: bool) {
    let all = geometry::tab_areas(header, c.w as f64 / c.scale, c.h as f64 / c.scale);
    for (a, (name, front)) in all.into_iter().zip(names) {
        let (ink, chip) = if dark { (0x181818, 0x24000000) } else { (0xFFFFFF, 0x38FFFFFF) };
        if *front {
            c.fill_round(chip, a, 7.0);
        }
        let color = ink | if *front { 0xF0000000 } else { 0xA8000000 };
        let inner = Area::new(a.x + 8.0, a.y, (a.w - 16.0).max(0.0), a.h);
        _ = draw_line(c, name, inner, NORMAL, Text { size: 13.0, bold: false, color, align: Align::Center });
    }
}

/// Draws the hint at the top of the screen while a Space is drawn.
pub fn hint(c: &mut Canvas, text: &str, area: Area) {
    let style = Text { size: 14.0, bold: false, color: deskspace_core::raster::TEXT, align: Align::Center };
    _ = draw_line(c, text, area, NORMAL, style);
}

/// Writes a line in the middle of an area.
pub fn note(c: &mut Canvas, text: &str, area: Area, color: u32) {
    _ = draw_line(c, text, area, NORMAL, Text { size: 13.0, bold: false, color, align: Align::Center });
}

/// Shows a premultiplied picture on a layered window that is not behind the icons.
pub fn show_popup(hwnd: HWND, r: Rect, px: &[u8]) -> Result<()> {
    let mut bitmap = Bitmap::new(r.w, r.h)?;
    bitmap.pixels().copy_from_slice(px);
    let size = SIZE { cx: r.w, cy: r.h };
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
        ..Default::default()
    };
    unsafe {
        let from = POINT::default();
        UpdateLayeredWindow(hwnd, None, None, Some(&size), Some(bitmap.dc), Some(&from), COLORREF(0), Some(&blend), ULW_ALPHA)
    }
}

struct Surface {
    bitmap: Bitmap,
    w: i32,
    h: i32,
}

thread_local! {
    /// What each window shows. Kept apart from the app, so painting never has to wait for it.
    static SURFACES: RefCell<HashMap<isize, Surface>> = RefCell::new(HashMap::new());
}

/// Sets the opaque picture of a window.
///
/// Windows behind the icons are painted the ordinary way, because per-pixel transparency
/// (`UpdateLayeredWindow`) succeeds there without anything appearing on the screen.
pub fn show(hwnd: HWND, w: i32, h: i32, px: &[u8]) -> Result<()> {
    let mut bitmap = Bitmap::new(w, h)?;
    bitmap.pixels().copy_from_slice(px);
    SURFACES.with(|s| s.borrow_mut().insert(hwnd.0 as isize, Surface { bitmap, w, h }));
    unsafe { _ = RedrawWindow(Some(hwnd), None, None, RDW_INVALIDATE | RDW_UPDATENOW) };
    Ok(())
}

/// Replaces the top rows of the picture that `show` put on a window.
pub fn show_top(hwnd: HWND, px: &[u8]) {
    let area = SURFACES.with(|s| {
        let mut s = s.borrow_mut();
        let f = s.get_mut(&(hwnd.0 as isize))?;
        f.bitmap.pixels().get_mut(..px.len())?.copy_from_slice(px);
        Some(RECT { left: 0, top: 0, right: f.w, bottom: px.len() as i32 / (f.w * 4) })
    });
    if let Some(area) = area {
        unsafe { _ = RedrawWindow(Some(hwnd), Some(&area), None, RDW_INVALIDATE | RDW_UPDATENOW) };
    }
}

/// Cuts a window to the first and last column of each row.
pub fn set_outline(hwnd: HWND, rows: &[(i32, i32)]) {
    let mut rects: Vec<RECT> = Vec::new();
    for (y, &(left, right)) in rows.iter().enumerate().filter(|(_, r)| r.1 > r.0) {
        let y = y as i32;
        match rects.last_mut() {
            Some(last) if last.left == left && last.right == right && last.bottom == y => last.bottom += 1,
            _ => rects.push(RECT { left, top: y, right, bottom: y + 1 }),
        }
    }
    set_region(hwnd, &rects);
}

/// Cuts a window to these rectangles.
pub fn set_region(hwnd: HWND, rects: &[RECT]) {
    unsafe {
        let region = CreateRectRgn(0, 0, 0, 0);
        for r in rects {
            let part = CreateRectRgnIndirect(r);
            CombineRgn(Some(region), Some(region), Some(part), RGN_OR);
            _ = DeleteObject(part.into());
        }
        // The window owns the region from here on.
        SetWindowRgn(hwnd, Some(region), false);
    }
}

pub fn paint_window(hwnd: HWND) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(hwnd, &mut ps);
        SURFACES.with(|s| {
            if let Some(f) = s.borrow().get(&(hwnd.0 as isize)) {
                _ = BitBlt(dc, 0, 0, f.w, f.h, Some(f.bitmap.dc), 0, 0, SRCCOPY);
            }
        });
        _ = EndPaint(hwnd, &ps);
    }
}

pub fn forget(hwnd: HWND) {
    SURFACES.with(|s| s.borrow_mut().remove(&(hwnd.0 as isize)));
}

/// The colors a window should show at these points, relative to its corner.
pub fn window_colors(hwnd: HWND, points: &[(i32, i32)]) -> Vec<[u8; 3]> {
    SURFACES.with(|s| match s.borrow_mut().get_mut(&(hwnd.0 as isize)) {
        Some(f) => pick(f.bitmap.pixels(), f.w, points),
        None => Vec::new(),
    })
}

/// The colors that are on the screen at these points, relative to the corner of `r`.
pub fn screen_colors(r: Rect, points: &[(i32, i32)]) -> Result<Vec<[u8; 3]>> {
    let mut bitmap = Bitmap::new(r.w, r.h)?;
    unsafe {
        let screen = GetDC(None);
        let copied = BitBlt(bitmap.dc, 0, 0, r.w, r.h, Some(screen), r.x, r.y, SRCCOPY | CAPTUREBLT);
        ReleaseDC(None, screen);
        copied?;
    }
    Ok(pick(bitmap.pixels(), r.w, points))
}

fn pick(px: &[u8], w: i32, points: &[(i32, i32)]) -> Vec<[u8; 3]> {
    points
        .iter()
        .map(|&(x, y)| {
            let i = ((y * w + x) * 4) as usize;
            [px[i], px[i + 1], px[i + 2]]
        })
        .collect()
}

pub fn app_icon() -> HICON {
    unsafe {
        let module = windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap_or_default();
        LoadIconW(Some(module.into()), windows::core::PCWSTR(1 as _))
            .or_else(|_| LoadIconW(None, IDI_APPLICATION))
            .unwrap_or_default()
    }
}

/// Draws one Space of each style, the Customize panel and the Settings window in memory. Used to check
/// a build without touching the desktop or the saved layout.
pub fn smoke_test() -> std::process::ExitCode {
    let monitor = Rect::new(0, 0, 400, 300);
    let picture = Picture { w: 100, h: 75, px: vec![[0.4, 0.5, 0.6]; 7500] };
    let backdrops = [Backdrop { monitor, picture, shrink: 4 }];
    let mut ok = true;
    for scale in [1.0, 1.25, 1.5, 2.0] {
        for style in Style::ALL {
            let look = Look { style, ..Default::default() };
            let name = "Wörk & play";
            let mut p = glass::draw(&Header::SMALL, monitor, &backdrops, &look, None, scale);
            let before = p.px.clone();
            let mut c = Canvas { px: &mut p.px, w: monitor.w, h: monitor.h, scale };
            draw_title(&mut c, &Header::SMALL, name, None, p.dark_title);
            ok &= before != p.px && p.px.chunks(4).all(|p| p[3] == 255);

            let (w, h) = ((panel::WIDTH * scale) as i32, (panel::HEIGHT * scale) as i32);
            let mut px = vec![0; (w * h * 4) as usize];
            let view = panel::Panel::new("Work".into(), None, look, false);
            view.draw(&mut Canvas { px: &mut px, w, h, scale }, &mut Ink);
            // Some text is where the first label goes.
            let label = |x: i32, y: i32| px[(((y as f64 * scale) as i32 * w + (x as f64 * scale) as i32) * 4) as usize];
            ok &= (18..60).any(|x| (56..72).any(|y| label(x, y) < 100));
        }
        ok &= super::settings::sample(scale);
    }
    if ok { std::process::ExitCode::SUCCESS } else { std::process::ExitCode::FAILURE }
}
