#[cfg(windows)]
#[path = "../src/win/icons.rs"]
#[allow(dead_code)]
mod icons;
#[cfg(not(windows))]
fn main() {}
#[cfg(windows)]
#[allow(unused)]
fn main() -> windows::core::Result<()> {
    use deskspace_core::layout::*;
    use deskspace_core::settings::{self as st, Control};
    use std::{cell::Cell, collections::HashSet, process::Command, thread::sleep, time::{Duration, Instant}};
    use windows::core::*;
    use windows::Win32::Foundation::*;
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::System::Com::*;
    use windows::Win32::System::ProcessStatus::*;
    use windows::Win32::System::Threading::*;
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    use windows::Win32::UI::WindowsAndMessaging::*;
    let ms = |n| sleep(Duration::from_millis(n));
    unsafe fn class(h: HWND) -> String { let mut n = [0u16; 128]; let l = GetClassNameW(h, &mut n); String::from_utf16_lossy(&n[..l as usize]) }
    unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL { if IsWindowVisible(h).as_bool() { (*(l.0 as *mut HashSet<isize>)).insert(h.0 as isize); } TRUE }
    let tops = || { let mut s: HashSet<isize> = HashSet::new(); unsafe { _ = EnumWindows(Some(add), LPARAM(&mut s as *mut _ as isize)); } s };
    let failed = Cell::new(0);
    let check = |t: &str, ok: bool, d: String| { println!("{} {t}: {d}", if ok { "PASS" } else { failed.set(failed.get() + 1); "FAIL" }); };
    let shot = |n: &str| { _ = Command::new("powershell").args(["-NoProfile", "-File", "shot.ps1", n]).status(); };
    unsafe {
        _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let desk = std::env::var("USERPROFILE").unwrap() + "\\Desktop\\";
        let find_list = || -> Option<(HWND, HWND)> {
            let progman = FindWindowW(w!("Progman"), None).ok()?;
            let mut view = FindWindowExW(Some(progman), None, w!("SHELLDLL_DefView"), None); let mut worker = None;
            while view.is_err() { let host = FindWindowExW(None, worker, w!("WorkerW"), None).ok()?; view = FindWindowExW(Some(host), None, w!("SHELLDLL_DefView"), None); worker = Some(host); }
            Some((view.clone().ok()?, FindWindowExW(Some(view.ok()?), None, w!("SysListView32"), None).ok()?))
        };
        let hidden = || find_list().is_some_and(|l| GetWindowRgnBox(l.1, &mut RECT::default()) == NULLREGION);
        for t in ["System Properties", "Performance Options"] { let t = HSTRING::from(t); if let Ok(w) = FindWindowW(None, &t) { _ = PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0)); ms(400); } }
        let mouse = |f: MOUSE_EVENT_FLAGS| { SendInput(&[INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: f, ..Default::default() } } }], size_of::<INPUT>() as i32); };
        let key = |k: VIRTUAL_KEY| { for f in [KEYBD_EVENT_FLAGS(0), KEYEVENTF_KEYUP] { SendInput(&[INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, dwFlags: f, ..Default::default() } } }], size_of::<INPUT>() as i32); } ms(60); };
        let text = |t: &str| for c in t.encode_utf16() { for f in [KEYEVENTF_UNICODE, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP] { SendInput(&[INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wScan: c, dwFlags: f, ..Default::default() } } }], size_of::<INPUT>() as i32); } ms(20); };
        let go = |a: (i32, i32), b: (i32, i32)| for k in 0..=15 { _ = SetCursorPos(a.0 + (b.0 - a.0) * k / 15, a.1 + (b.1 - a.1) * k / 15); mouse(MOUSEEVENTF_MOVE); ms(15); };
        let under = |x, y| class(WindowFromPoint(POINT { x, y }));
        let down = |a: (i32, i32)| { _ = SetCursorPos(a.0, a.1); mouse(MOUSEEVENTF_MOVE); ms(120); mouse(MOUSEEVENTF_LEFTDOWN); ms(80); };
        let up = || { mouse(MOUSEEVENTF_LEFTUP); ms(400); };
        // Opens a menu with a real right-click. Tells the time until it shows, and the width.
        let menu = |t: &str, p: (i32, i32), close: bool| -> i32 {
            _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(150);
            let w = under(p.0, p.1);
            let before = tops(); let start = Instant::now(); mouse(MOUSEEVENTF_RIGHTDOWN); mouse(MOUSEEVENTF_RIGHTUP);
            let size = || tops().difference(&before).map(|h| { let mut r = RECT::default(); _ = GetWindowRect(HWND(*h as _), &mut r); (r.right - r.left, r.bottom - r.top) }).filter(|r| r.1 > 100).max();
            while size().is_none() && start.elapsed().as_millis() < 5000 { ms(2); }
            let t1 = start.elapsed().as_millis(); ms(900);
            println!("   menu {t} on {w}: {t1} ms, {:?}", size()); let w = size().map_or(0, |s| s.0);
            if close { shot(&format!("menu-{t}")); key(VK_ESCAPE); ms(500); key(VK_ESCAPE); ms(400); }
            w
        };
        let exe0 = std::env::var("EXE").unwrap_or("target/release/DeskSpace.exe".into()); let exe0 = exe0.as_str();
        let window = || FindWindowW(w!("DeskSpaceSettings"), None).ok();
        let open = || { let t = Instant::now(); if window().is_none() { _ = Command::new(exe0).status(); while window().is_none() && t.elapsed().as_secs() < 4 { ms(5); } ms(500); } window() };
        let rect = |h: HWND| { let mut r = RECT::default(); _ = GetWindowRect(h, &mut r); r };
        let center = |c: Control, containers: bool| { let r = rect(window().unwrap()); let p = st::Settings::new(st::State { containers, any_spaces: true, startup: Some(true), hotkeys: [true; 2], ..Default::default() }); let k = (r.right - r.left) as f64 / st::WIDTH; let a = p.area(c); (r.left + ((a.x + a.w / 2.0) * k) as i32, r.top + ((a.y + a.h / 2.0) * k) as i32) };
        let click = |c: Control, containers: bool| { let p = center(c, containers); _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(60); mouse(MOUSEEVENTF_LEFTDOWN); ms(30); mouse(MOUSEEVENTF_LEFTUP); ms(60); };
        let theme = |light: &str| { _ = Command::new("reg").args(["add", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "/v", "AppsUseLightTheme", "/t", "REG_DWORD", "/d", light, "/f"]).status(); };
        let store = Store::new(std::path::PathBuf::from(std::env::var("LOCALAPPDATA").unwrap()).join("DeskSpace").join("Native"));

        theme("1");
        let list = || find_list().unwrap().1;
        let native = |n: &str| icons::Icons::open(list()).unwrap().items().unwrap().into_iter().find(|i| i.name.contains(n)).unwrap().at;
        for (n, x, y) in [("probe1.", 860, 130), ("probe2.", 950, 230)] { let a = native(n); let f = (a.0 + 24, a.1 + 24); down(f); go(f, (x, y)); up(); println!("   {n} {:?}", native(n)); }
        store.save(&Layout { spaces: vec![Space { name: "Work".into(), bounds: Area::new(810.0, 60.0, 200.0, 260.0), ..Default::default() }, Space { name: "Empty".into(), bounds: Area::new(810.0, 360.0, 200.0, 160.0), ..Default::default() }], ..Default::default() }).unwrap();
        let mut app = Command::new(exe0).spawn().unwrap(); ms(4000); open(); ms(500); println!("   settings {:?}", window().map(rect));
        const W: i32 = 1024; const H: i32 = 700;
        let grab = || -> Vec<u8> { let dc = GetDC(None); let m = CreateCompatibleDC(Some(dc)); let b = CreateCompatibleBitmap(dc, W, H); let o = SelectObject(m, b.into()); _ = BitBlt(m, 0, 0, W, H, Some(dc), 0, 0, SRCCOPY); SelectObject(m, o);
            let mut i = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: W, biHeight: -H, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() }; let mut px = vec![0u8; (W * H * 4) as usize];
            GetDIBits(m, b, 0, H as u32, Some(px.as_mut_ptr() as _), &mut i, DIB_RGB_COLORS); _ = DeleteObject(b.into()); _ = DeleteDC(m); ReleaseDC(None, dc); px };
        // Writes a picture as text that the shots step turns into a JPEG.
        let save = |n: &str, px: &[u8]| { let mut f = b"BM".to_vec(); let z = px.len() as u32; f.extend((54 + z).to_le_bytes()); f.extend([0; 4]); f.extend(54u32.to_le_bytes()); f.extend(40u32.to_le_bytes()); f.extend(W.to_le_bytes()); f.extend((-H).to_le_bytes()); f.extend([1, 0, 32, 0]); f.extend([0; 24]); f.extend(px); std::fs::write(format!("shots/{n}.bmp"), f).unwrap(); _ = Command::new("powershell").args(["-NoProfile", "-Command", &format!("Add-Type -AssemblyName System.Drawing; $i=[Drawing.Image]::FromFile(\"$PWD\\shots\\{n}.bmp\"); $i.Save(\"$PWD\\shots\\{n}.jpg\",[Drawing.Imaging.ImageFormat]::Jpeg); $i.Dispose(); Remove-Item shots\\{n}.bmp")]).status(); };
        let mut on = false;
        for k in 0..8 {
            let p = center(if on { Control::Overlay } else { Control::Containers }, on); _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(500);
            let before = grab(); let start = Instant::now(); mouse(MOUSEEVENTF_LEFTDOWN); mouse(MOUSEEVENTF_LEFTUP);
            let mut frames = vec![]; while start.elapsed().as_millis() < if k == 0 { 1500 } else { 700 } { let t = start.elapsed().as_millis(); let f = grab(); if frames.last().is_none_or(|l: &(u128, Vec<u8>)| l.1 != f) { frames.push((t, f)); } }
            ms(600); let after = grab(); on = !on;
            let far = |a: &[u8], b: &[u8]| (0..3).any(|c| a[c].abs_diff(b[c]) > 24);
            let score = |f: &[u8]| { let mut n = [0; 2]; for y in 0..H { for x in (0..225).chain(800..W) { let i = ((y * W + x) * 4) as usize; if far(&f[i..], &before[i..]) && far(&f[i..], &after[i..]) { n[(x > 700) as usize] += 1; } } } n };
            let changed = { let mut n = [0; 2]; for y in 0..H { for x in (0..225).chain(800..W) { let i = ((y * W + x) * 4) as usize; if far(&before[i..], &after[i..]) { n[(x > 700) as usize] += 1; } } } n };
            println!("{k} to {}: between before and after {changed:?}; frames (ms, pixels like neither, left and right) {:?}", if on { "Containers" } else { "Overlay" }, frames.iter().map(|f| (f.0, score(&f.1))).collect::<Vec<_>>());
            if (2..4).contains(&k) { let tag = std::env::var("TAG").unwrap_or("new".into()); save(&format!("{tag}{k}-0before"), &before); save(&format!("{tag}{k}-9after"), &after); let mut n = 1; for f in &frames { if score(&f.1).iter().sum::<i32>() > 60 && n < 7 { save(&format!("{tag}{k}-{n}at{}", f.0), &f.1); n += 1; } } }
        }
        if std::env::var("EXE").is_err() {
            click(Control::Containers, false); ms(2500); click(Control::Close, true); ms(300);
            let label = |x, y| { _ = SetCursorPos(x, y); mouse(MOUSEEVENTF_MOVE); ms(250); println!("   ({x}, {y}): {}", under(x, y)); };
            label(700, 600); label(900, 290); shot("h1-between"); check("the space between items is free", under(900, 290) != "DeskSpaceSensor" && under(900, 290) != "DeskSpaceGrip", under(900, 290));
            let w = menu("between", (900, 290), true); check("menu between items is that of the desktop", w < 280, format!("{w}"));
            label(900, 120); shot("h2-item"); label(982, 77); shot("h3-delete"); label(955, 77); shot("h4-edit"); label(700, 600); shot("h5-out"); check("the sensor waits again", under(900, 290) == "DeskSpaceSensor", under(900, 290));
            label(900, 450); shot("h6-empty-space"); label(700, 600);
            for (k, style) in [Style::Matte, Style::Outline].into_iter().enumerate() { _ = PostMessageW(Some(FindWindowW(w!("DeskSpaceController"), None).unwrap()), WM_CLOSE, WPARAM(0), LPARAM(0)); ms(2000); let mut l = store.load().0; l.look.style = style; store.save(&l).unwrap(); app = Command::new(exe0).spawn().unwrap(); ms(4000); label(900, 290); shot(&format!("s{k}-inside")); label(982, 77); shot(&format!("s{k}-hot")); label(700, 600); }
            // Dropping a file from a folder between the items.
            std::fs::write(format!("{desk}folderF\\dropped.txt"), "x").unwrap(); _ = Command::new("explorer").arg(format!("{desk}folderF")).spawn(); ms(3500);
            if let Ok(w) = FindWindowW(w!("CabinetWClass"), None) { _ = SetWindowPos(w, None, 0, 0, 780, 600, SWP_NOZORDER); ms(1500); shot("d1-folder"); for y in [140] { let a = (150, y); down(a); go(a, (900, 290)); ms(300); shot(&format!("d2-over{y}")); up(); ms(1500); } shot("d3-dropped"); println!("   dropped on the desktop: {}", std::path::Path::new(&format!("{desk}dropped.txt")).exists()); _ = PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0)); }
        }
        _ = PostMessageW(Some(FindWindowW(w!("DeskSpaceController"), None).unwrap()), WM_CLOSE, WPARAM(0), LPARAM(0)); ms(2500); println!("   exited {:?}", app.try_wait());
        if std::env::var("EXE").is_err() {
        // The names, on plain gray.
        let raw = |n: &str| { let px = grab(); let mut out = String::new(); for y in 100..300 { for x in 0..160 { let i = ((y * W + x) * 4) as usize; for c in 0..3 { out += &format!("{:02x}", px[i + c]); } } } for (k, l) in out.as_bytes().chunks(8000).enumerate() { println!("RAW {n} {k} {}", std::str::from_utf8(l).unwrap()); } };
        let mut bmp = b"BM".to_vec(); bmp.extend((54u32 + 64 * 4).to_le_bytes()); bmp.extend([0; 4]); bmp.extend(54u32.to_le_bytes()); bmp.extend(40u32.to_le_bytes()); bmp.extend(8i32.to_le_bytes()); bmp.extend(8i32.to_le_bytes()); bmp.extend([1, 0, 32, 0]); bmp.extend([0; 24]); bmp.extend([160u8; 256]); std::fs::write("C:\\Users\\Public\\gray.bmp", bmp).unwrap();
        let path: Vec<u16> = "C:\\Users\\Public\\gray.bmp\0".encode_utf16().collect(); _ = SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(path.as_ptr() as _), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE);
        let mut app: Option<std::process::Child> = None;
        for shadow in ["0", "1"] {
            _ = Command::new("reg").args(["add", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "/v", "ListviewShadow", "/t", "REG_DWORD", "/d", shadow, "/f"]).status();
            _ = Command::new("taskkill").args(["/F", "/IM", "explorer.exe"]).status(); ms(2500); if FindWindowW(w!("Progman"), None).is_err() { _ = Command::new("explorer.exe").spawn(); } ms(9000); _ = SetCursorPos(500, 720);
            shot(&format!("g{shadow}")); raw(&format!("native{shadow}"));
            if app.is_none() { app = Some(Command::new(exe0).spawn().unwrap()); ms(4000); }
            open(); click(Control::Containers, false); ms(2500); _ = SetCursorPos(500, 720); ms(500); shot(&format!("c{shadow}")); raw(&format!("ours{shadow}")); click(Control::Overlay, true); ms(1000); click(Control::Close, false); ms(300);
        }
        _ = PostMessageW(Some(FindWindowW(w!("DeskSpaceController"), None).unwrap()), WM_CLOSE, WPARAM(0), LPARAM(0)); ms(1500);
        }
    }
    println!("{} failed", failed.get());
    Ok(())
}
