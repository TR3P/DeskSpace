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
        if std::env::var("SCALE").is_ok() {
            let list = || Command::new("powershell").args(["-NoProfile", "-Command", "Set-DisplayResolution 1920 1080 -Force"]).status();
            _ = list(); ms(3000);
            let r = SystemParametersInfoW(SYSTEM_PARAMETERS_INFO_ACTION(0x9F), 2, None, SPIF_UPDATEINIFILE); ms(3000);
            _ = Command::new("taskkill").args(["/F", "/IM", "explorer.exe"]).status(); ms(4000); if find_list().is_none() { _ = Command::new("explorer").spawn(); } ms(12000);
            _ = Command::new("powershell").args(["-NoProfile", "-Command", "(New-Object -ComObject Shell.Application).MinimizeAll()"]).status(); ms(2000);
        }
        let exe0 = "target/release/DeskSpace.exe";
        let window = || FindWindowW(w!("DeskSpaceSettings"), None).ok();
        let open = || { let t = Instant::now(); if window().is_none() { _ = Command::new(exe0).status(); while window().is_none() && t.elapsed().as_secs() < 4 { ms(5); } ms(500); } window() };
        let rect = |h: HWND| { let mut r = RECT::default(); _ = GetWindowRect(h, &mut r); r };
        let center = |c: Control, containers: bool| { let r = rect(window().unwrap()); let p = st::Settings::new(st::State { containers, any_spaces: true, startup: Some(true), hotkeys: [true; 2], ..Default::default() }); let k = (r.right - r.left) as f64 / st::WIDTH; let a = p.area(c); (r.left + ((a.x + a.w / 2.0) * k) as i32, r.top + ((a.y + a.h / 2.0) * k) as i32) };
        let click = |c: Control, containers: bool| { let p = center(c, containers); _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(60); mouse(MOUSEEVENTF_LEFTDOWN); ms(30); mouse(MOUSEEVENTF_LEFTUP); ms(60); };
        let theme = |light: &str| { _ = Command::new("reg").args(["add", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "/v", "AppsUseLightTheme", "/t", "REG_DWORD", "/d", light, "/f"]).status(); };
        let store = Store::new(std::path::PathBuf::from(std::env::var("LOCALAPPDATA").unwrap()).join("DeskSpace").join("Native"));
        let item = |n: i32, _c: i32, _r: i32| format!("{desk}probe{n}.txt"); let here = |n: &String| n.starts_with("::") || std::path::Path::new(n).exists();
        let load = || store.load().0;
        let part = std::env::var("PART").unwrap(); let on = part != "3"; let busy = part == "4"; let exe0 = if part == "2" { "old/target/release/DeskSpace.exe" } else { exe0 };
        let tree = || { let mut o = vec![]; if let Ok(p) = FindWindowW(w!("Progman"), None) { let mut n = GetWindow(p, GW_CHILD); while let Ok(h) = n { o.push(format!("{}{:x}", class(h).replace("DeskSpace", ""), h.0 as usize)); n = GetWindow(h, GW_HWNDNEXT); } } o.join(" ") };
        // Another app on the desktop asks Explorer for a wallpaper window of its own.
        let ask = || if let Ok(p) = FindWindowW(w!("Progman"), None) { for l in [0, 1] { SendMessageTimeoutW(p, 0x052C, WPARAM(0xD), LPARAM(l), SMTO_ABORTIFHUNG, 1000, None); } };
        let l = Layout { containers: on, spaces: vec![Space { name: "Work".into(), bounds: Area::new(420.0, 60.0, 260.0, 250.0), items: if on { vec![item(1, 0, 0), item(2, 0, 0)] } else { vec![] }, gathered: true, ..Default::default() }], ..Default::default() };
        store.save(&l).unwrap();
        let pixels = |x0: i32, y0: i32, w: i32, h: i32| -> Vec<u32> { let dc = GetDC(None); let mem = CreateCompatibleDC(Some(dc)); let bmp = CreateCompatibleBitmap(dc, w, h); let old = SelectObject(mem, bmp.into()); _ = BitBlt(mem, 0, 0, w, h, Some(dc), x0, y0, SRCCOPY); let mut o = vec![]; for y in (0..h).step_by(5) { for x in (0..w).step_by(5) { o.push(GetPixel(mem, x, y).0); } } SelectObject(mem, old); _ = DeleteObject(bmp.into()); _ = DeleteDC(mem); ReleaseDC(None, dc); o };
        let look = || (pixels(430, 110, 230, 190), pixels(0, 0, 160, 600));
        let gap = |a: &Vec<u32>, b: &Vec<u32>| a.iter().zip(b).filter(|(a, b)| (0..3).any(|k| ((**a >> (8 * k)) as u8).abs_diff((**b >> (8 * k)) as u8) > 6)).count() * 100 / a.len();
        _ = SetCursorPos(900, 600); let bare = look(); shot("a-bare");
        let quit = |app: &mut std::process::Child| { if let Ok(c) = FindWindowW(w!("DeskSpaceController"), None) { _ = PostMessageW(Some(c), WM_CLOSE, WPARAM(0), LPARAM(0)); } ms(2000); if app.try_wait().ok().flatten().is_none() { println!("   had to stop it"); _ = app.kill(); } };
        let mut app = Command::new(exe0).spawn().unwrap(); ms(16000); let good = look(); shot("b-good");
        println!("   good against bare: Space {}%, left {}%", gap(&good.0, &bare.0), gap(&good.1, &bare.1));
        for (t, wp, lp) in [("asked again", 0xD, 1), ("asked with 0", 0, 0)] { println!("   {}", tree()); if let Ok(p) = FindWindowW(w!("Progman"), None) { SendMessageTimeoutW(p, 0x052C, WPARAM(wp), LPARAM(lp), SMTO_ABORTIFHUNG, 1000, None); } ms(2500); let n = look(); println!("   {t}: Space against good {}%, left {}%: {}", gap(&n.0, &good.0), gap(&n.1, &good.1), tree()); }
        quit(&mut app);
        let explorers = || String::from_utf8_lossy(&Command::new("tasklist").args(["/FI", "IMAGENAME eq explorer.exe", "/NH", "/FO", "CSV"]).output().unwrap().stdout).matches("explorer.exe").count();
        for k in 0..7u64 {
            // As at sign-in: the app is there first, and Explorer follows.
            let load: Vec<_> = if busy { (0..8).map(|_| Command::new("powershell").args(["-NoProfile", "-Command", "$t=[DateTime]::Now.AddSeconds(14); while([DateTime]::Now -lt $t){}"]).spawn().unwrap()).collect() } else { vec![] };
            _ = Command::new("taskkill").args(["/F", "/IM", "explorer.exe"]).output(); ms(k * 60);
            let mut app = Command::new(exe0).arg("--startup").spawn().unwrap(); ms(1500);
            if explorers() == 0 { _ = Command::new("explorer").spawn(); }
            for j in 0..6 { ms(150 + 170 * k); ask(); if k % 2 == 1 && j > 2 { break; } } println!("   {}", tree());
            let mut seen = vec![]; for _ in 0..4 { ms(3000); let n = look(); seen.push((gap(&n.0, &good.0), gap(&n.0, &bare.0), gap(&n.1, &good.1))); }
            let last = *seen.last().unwrap(); let ok = last.1 > 30 && last.2 < 5; shot(&format!("c{k}"));
            check(&format!("start {k}"), ok, format!("Space against good, against bare, left against good: {seen:?}")); println!("   {}", tree());
            for mut l in load { _ = l.wait(); } quit(&mut app);
        }
    }
    println!("--- log\n{}", std::fs::read_to_string(deskspace_log()).unwrap_or_default());
    println!("{} failed", failed.get());
    Ok(())
}
#[cfg(windows)]
fn deskspace_log() -> std::path::PathBuf { std::path::PathBuf::from(std::env::var("LOCALAPPDATA").unwrap()).join("DeskSpace").join("Native").join("diagnostics.log") }
