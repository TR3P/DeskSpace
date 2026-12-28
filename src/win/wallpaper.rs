//! Reads the current wallpaper of each display, and prepares the blurred and sharp copies.
use super::desktop::Monitor;
use super::{from_wide, wide};
use deskspace_core::rect::Rect;
use deskspace_core::glass::{blur, place, Backdrop, Fit, Picture};
use std::path::PathBuf;
use std::time::SystemTime;
use windows::core::{w, Result, PCWSTR, PWSTR};
use windows::Win32::Foundation::{COLORREF, GENERIC_READ};
use windows::Win32::Graphics::Gdi::{GetSysColor, COLOR_DESKTOP};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::StructuredStorage::{PropVariantClear, PROPVARIANT};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::{DesktopWallpaper, IDesktopWallpaper};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Everything that decides how the desktop background looks. Compared to notice changes.
#[derive(Clone, PartialEq, Debug)]
pub struct Wallpaper {
    fit: Fit,
    color: u32,
    /// The place, scale and picture of each display.
    screens: Vec<(Rect, f64, Option<PictureFile>)>,
}

/// The wallpaper of one display before it is blurred, `shrink` times smaller. Kept while the blur
/// is being changed, so the file is not read again for every step.
pub struct Small {
    shrink: i32,
    w: usize,
    h: usize,
    px: Vec<[u8; 3]>,
}

/// A file, and when it last changed.
type PictureFile = (PathBuf, Option<SystemTime>);

fn take(s: PWSTR) -> String {
    unsafe {
        let out = s.to_string().unwrap_or_default();
        CoTaskMemFree(Some(s.0 as _));
        out
    }
}

fn picture_file(path: String) -> Option<PictureFile> {
    let cached = || {
        let appdata = std::env::var_os("APPDATA")?;
        Some(PathBuf::from(appdata).join(r"Microsoft\Windows\Themes\TranscodedWallpaper"))
    };
    if path.is_empty() {
        return None;
    }
    let mut file = PathBuf::from(path);
    if !file.exists() {
        // The original was moved or deleted, and Windows is showing its own copy.
        file = cached().filter(|p| p.exists())?;
    }
    let changed = file.metadata().and_then(|m| m.modified()).ok();
    Some((file, changed))
}

pub fn current(monitors: &[Monitor]) -> Wallpaper {
    from_shell(monitors).unwrap_or_else(|_| {
        let mut buf = [0u16; 1024];
        let ok = unsafe {
            SystemParametersInfoW(SPI_GETDESKWALLPAPER, buf.len() as u32, Some(buf.as_mut_ptr() as _), Default::default())
        };
        let path = if ok.is_ok() { from_wide(&buf) } else { String::new() };
        Wallpaper {
            fit: Fit::Fill,
            color: unsafe { GetSysColor(COLOR_DESKTOP) },
            screens: monitors.iter().map(|m| (m.rect, m.scale, picture_file(path.clone()))).collect(),
        }
    })
}

fn from_shell(monitors: &[Monitor]) -> Result<Wallpaper> {
    unsafe {
        let shell: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
        let fit = match shell.GetPosition()?.0 {
            0 => Fit::Center,
            1 => Fit::Tile,
            2 => Fit::Stretch,
            3 => Fit::Fit,
            5 => Fit::Span,
            _ => Fit::Fill,
        };
        let COLORREF(color) = shell.GetBackgroundColor()?;
        let mut paths = Vec::new();
        for i in 0..shell.GetMonitorDevicePathCount()? {
            let id = wide(&take(shell.GetMonitorDevicePathAt(i)?));
            let id = PCWSTR(id.as_ptr());
            // Displays that are remembered but not connected have no rectangle.
            if let (Ok(r), Ok(p)) = (shell.GetMonitorRECT(id), shell.GetWallpaper(id)) {
                paths.push((super::desktop::to_rect(r), take(p)));
            }
        }
        let screens = monitors
            .iter()
            .map(|m| {
                let path = paths.iter().max_by_key(|(r, _)| r.overlap_area(&m.rect)).map(|(_, p)| p.clone());
                (m.rect, m.scale, path.and_then(picture_file))
            })
            .collect();
        Ok(Wallpaper { fit, color, screens })
    }
}

impl Wallpaper {
    fn desktop(&self) -> Rect {
        let edge = |f: fn(&Rect) -> i32| self.screens.iter().map(move |s| f(&s.0));
        let (x, y) = (edge(|r| r.x).min().unwrap_or(0), edge(|r| r.y).min().unwrap_or(0));
        let right = edge(Rect::right).max().unwrap_or(0);
        let bottom = edge(Rect::bottom).max().unwrap_or(0);
        Rect::new(x, y, right - x, bottom - y)
    }

    /// The wallpaper as it looks on one display, `shrink` times smaller. Also returns its size.
    fn picture(&self, screen: usize, shrink: i32) -> (usize, usize, Vec<[u8; 3]>) {
        let (monitor, _, file) = &self.screens[screen];
        let small = |v: i32| (v as f32 / shrink as f32).round() as i32;
        let (w, h) = (small(monitor.w).max(1), small(monitor.h).max(1));
        let [r, g, b, _] = self.color.to_le_bytes();
        let mut out = vec![[r, g, b]; (w * h) as usize];
        let Some((path, _)) = file else { return (w as usize, h as usize, out) };
        let mut at = Rect::default();
        let loaded = load(path, |iw, ih| {
            let r = place(iw, ih, self.fit, *monitor, self.desktop());
            at = Rect::new(small(r.x), small(r.y), small(r.w).max(1), small(r.h).max(1));
            (at.w as u32, at.h as u32)
        });
        if let Ok(bgra) = loaded {
            for (i, px) in out.iter_mut().enumerate() {
                let (mut x, mut y) = (i as i32 % w - at.x, i as i32 / w - at.y);
                if self.fit == Fit::Tile {
                    (x, y) = (x.rem_euclid(at.w), y.rem_euclid(at.h));
                }
                if x >= 0 && y >= 0 && x < at.w && y < at.h {
                    let p = &bgra[((y * at.w + x) * 4) as usize..];
                    *px = [p[2], p[1], p[0]];
                }
            }
        }
        (w as usize, h as usize, out)
    }

    /// `small` holds what an earlier call for the same wallpaper loaded.
    pub fn backdrops(&self, strength: f64, small: &mut Vec<Small>) -> Vec<Backdrop> {
        let blurred = |i: usize| {
            let (monitor, scale, _) = &self.screens[i];
            let (sigma, shrink) = blur(strength, *scale);
            if small.get(i).is_none_or(|s| s.shrink != shrink) {
                let (w, h, px) = self.picture(i, shrink);
                small.truncate(i);
                small.push(Small { shrink, w, h, px });
            }
            let Small { w, h, px, .. } = &small[i];
            let mut picture = Picture { w: *w, h: *h, px: px.iter().map(|p| p.map(|v| v as f32 / 255.0)).collect() };
            picture.blur(sigma / shrink as f32);
            Backdrop { monitor: *monitor, picture, shrink, sharp: None }
        };
        (0..self.screens.len()).map(blurred).collect()
    }

    /// Loads the wallpaper at full size, which only outlines need.
    pub fn sharpen(&self, backdrops: &mut [Backdrop]) {
        for (i, b) in backdrops.iter_mut().enumerate().filter(|(_, b)| b.sharp.is_none()) {
            b.sharp = Some(self.picture(i, 1).2);
        }
    }
}

/// Decodes a picture, turned upright, at the size that `size` picks from its full size.
fn load(path: &std::path::Path, size: impl FnOnce(i32, i32) -> (u32, u32)) -> Result<Vec<u8>> {
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let name = wide(&path.to_string_lossy());
        let decoder =
            wic.CreateDecoderFromFilename(PCWSTR(name.as_ptr()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
        let frame = decoder.GetFrame(0)?;
        let (mut iw, mut ih) = (0, 0);
        frame.GetSize(&mut iw, &mut ih)?;
        let turn = match orientation(&frame) {
            2 => WICBitmapTransformFlipHorizontal,
            3 => WICBitmapTransformRotate180,
            4 => WICBitmapTransformFlipVertical,
            5 => WICBitmapTransformOptions(WICBitmapTransformRotate270.0 | WICBitmapTransformFlipHorizontal.0),
            6 => WICBitmapTransformRotate90,
            7 => WICBitmapTransformOptions(WICBitmapTransformRotate90.0 | WICBitmapTransformFlipHorizontal.0),
            8 => WICBitmapTransformRotate270,
            _ => WICBitmapTransformRotate0,
        };
        let sideways = turn.0 & 1 != 0;
        let (w, h) = if sideways { size(ih as i32, iw as i32) } else { size(iw as i32, ih as i32) };
        let scaler = wic.CreateBitmapScaler()?;
        let (sw, sh) = if sideways { (h, w) } else { (w, h) };
        scaler.Initialize(&frame, sw, sh, WICBitmapInterpolationModeFant)?;
        let bgra = wic.CreateFormatConverter()?;
        bgra.Initialize(&scaler, &GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut bytes = vec![0u8; (w * h * 4) as usize];
        if turn == WICBitmapTransformRotate0 {
            bgra.CopyPixels(std::ptr::null(), w * 4, &mut bytes)?;
        } else {
            // Turning needs random access, so it works on a decoded copy.
            let copy = wic.CreateBitmapFromSource(&bgra, WICBitmapCacheOnLoad)?;
            let turned = wic.CreateBitmapFlipRotator()?;
            turned.Initialize(&copy, turn)?;
            turned.CopyPixels(std::ptr::null(), w * 4, &mut bytes)?;
        }
        Ok(bytes)
    }
}

/// The EXIF orientation, or 1 when there is none.
unsafe fn orientation(frame: &IWICBitmapFrameDecode) -> u16 {
    let Ok(meta) = frame.GetMetadataQueryReader() else { return 1 };
    let mut v = PROPVARIANT::default();
    let mut out = 1;
    if meta.GetMetadataByName(w!("/app1/ifd/{ushort=274}"), &mut v).is_ok() {
        out = u16::try_from(&v).unwrap_or(1);
    }
    _ = PropVariantClear(&mut v);
    out
}
