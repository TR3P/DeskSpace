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
        let part = std::env::var("PART").unwrap(); let exe0 = if part == "2" { "old/target/release/DeskSpace.exe" } else { exe0 };
        let quit = |app: &mut std::process::Child| { if let Ok(c) = FindWindowW(w!("DeskSpaceController"), None) { _ = PostMessageW(Some(c), WM_CLOSE, WPARAM(0), LPARAM(0)); } ms(1500); if app.try_wait().ok().flatten().is_none() { println!("   had to stop it"); _ = app.kill(); } };
        let f = if part == "3" { 0.0 } else { 0.5 };
        let base = Layout { containers: true, spaces: vec![Space { name: "Work".into(), bounds: Area::new(420.0 + f, 260.0 + f, 200.0 + f, 150.0 + f), items: vec![item(1, 0, 0), item(2, 0, 0)], gathered: true, ..Default::default() }], ..Default::default() };
        store.save(&base).unwrap(); let mut app = Command::new(exe0).spawn().unwrap(); let t = Instant::now(); while load().loose.iter().filter(|i| i.name.contains("probe")).count() < 6 && t.elapsed().as_secs() < 20 { ms(200); } ms(1500); let mut l = load(); println!("   {} loose after {:?}", l.loose.len(), t.elapsed()); quit(&mut app);
        let mut free = [(if part == "3" { 440.0 } else { 330.0 }, if part == "3" { 290.0 } else { 250.0 }), (330.0, 380.0), (690.0, 200.0), (700.0, 330.0), (470.0, 130.0), (590.0, 500.0)].into_iter();
        for i in &mut l.loose { if i.name.contains("probe") { if let Some(p) = free.next() { (i.x, i.y) = p; } } }
        store.save(&l).unwrap(); let mut app = Command::new(exe0).spawn().unwrap(); ms(4000); shot("a-start");
        let windows = |name: &str| -> Vec<(i32, i32, i32, i32)> {
            unsafe extern "system" fn all(h: HWND, l: LPARAM) -> BOOL { if IsWindowVisible(h).as_bool() { (*(l.0 as *mut Vec<isize>)).push(h.0 as isize); } TRUE }
            let mut v: Vec<isize> = vec![]; _ = EnumChildWindows(FindWindowW(w!("Progman"), None).ok(), Some(all), LPARAM(&mut v as *mut _ as isize));
            let mut o: Vec<_> = v.into_iter().map(|h| HWND(h as _)).filter(|h| class(*h) == name).map(|h| { let mut r = RECT::default(); _ = GetWindowRect(h, &mut r); (r.left, r.top, r.right, r.bottom) }).collect(); o.sort(); o };
        let start = windows("DeskSpaceItem"); println!("   {start:?}");
        let mut seed = 99u32; let mut rnd = |n: i32| { seed = seed.wrapping_mul(1103515245).wrapping_add(12345); ((seed >> 16) as i32).rem_euclid(n) };
        let over = |a: &(i32, i32, i32, i32), b: &(i32, i32, i32, i32), m: i32| (a.2 - m).min(b.2 - m) > (a.0 + m).max(b.0 + m) && (a.3 - m).min(b.3 - m) > (a.1 + m).max(b.1 + m);
        let mut stops = 0; let (mut jumped, mut covered, mut clash, mut resized, mut pushed, mut lost, mut slow) = (0, 0, 0, 0, 0, 0, 0u128); let t = Instant::now(); let mut k = 0; let mut last = start.clone();
        while t.elapsed().as_secs() < 65 {
            let g = windows("DeskSpaceGrip")[0]; let (sx, sy) = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1)][k % 8]; let back = k % 3 == 2; k += 1;
            let at = |s: i32, a: i32, b: i32| match s { 1 => b - 5, -1 => a + 4, _ => (a + b) / 2 };
            let from = (at(sx, g.0, g.2), at(sy, g.1, g.3)); _ = SetCursorPos(from.0, from.1); mouse(MOUSEEVENTF_MOVE); ms(30); mouse(MOUSEEVENTF_LEFTDOWN); ms(20);
            let mut p = from; for n in 0..if back { 3 } else { 2 } { let q = if n == 2 { from } else { (from.0 + rnd(500) - 250, from.1 + rnd(400) - 200) }; for i in 1..=6 { _ = SetCursorPos(p.0 + (q.0 - p.0) * i / 6, p.1 + (q.1 - p.1) * i / 6); mouse(MOUSEEVENTF_MOVE); ms(12); }
                let u = Instant::now(); ms(60); slow = slow.max(u.elapsed().as_millis()); let (w, s) = (windows("DeskSpaceItem"), windows("DeskSpaceGrip")[0]); if w.iter().any(|i| over(i, &s, 2)) { covered += 1; println!("   {k} {sx} {sy} covered while dragging: {s:?} {w:?}"); } if w != start { pushed += 1; println!("   {k} moved while dragging: {w:?}"); } p = q; }
            let during = windows("DeskSpaceItem"); mouse(MOUSEEVENTF_LEFTUP); ms(160);
            let (g2, now) = (windows("DeskSpaceGrip")[0], windows("DeskSpaceItem")); resized += (g2 != g) as i32;
            if now != during { jumped += 1; println!("   {k} side {sx} {sy}: {g:?} to {g2:?}, jumped on release: {:?} to {:?}", during.iter().filter(|i| !now.contains(i)).collect::<Vec<_>>(), now.iter().filter(|i| !during.contains(i)).collect::<Vec<_>>()); }
            if back && now != last { lost += 1; println!("   {k} not back: {last:?} {now:?}"); }
            covered += now.iter().any(|i| over(i, &g2, 2)) as i32; clash += (0..now.len()).any(|a| (0..a).any(|b| over(&now[a], &now[b], 3))) as i32;
            stops += now.iter().any(|i| over(i, &(g2.0 - 6, g2.1 - 6, g2.2 + 6, g2.3 + 6), 2)) as i32; if k == 9 || k == 30 { shot(&format!("k{k}")); } last = now;
        }
        println!("   {k} drags, {resized} changed the size, {pushed} pushed something"); check("nothing jumps on release", jumped == 0, format!("{jumped}")); check("none is covered", covered == 0, format!("{covered}")); check("none on another", clash == 0, format!("{clash}")); check("back with the edge", lost == 0, format!("{lost}")); check("no item ever moved", pushed == 0 && last == start, format!("{pushed}")); check("items stopped it", stops > 5, format!("{stops}")); shot("z-end");
        // Esc-like end: the mouse is taken away. Then a restart.
        quit(&mut app); let mut app = Command::new(exe0).spawn().unwrap(); ms(4000); check("same after a restart", windows("DeskSpaceItem") == last, format!("{:?} {last:?}", windows("DeskSpaceItem"))); check("icons hidden while it runs", hidden(), String::new()); quit(&mut app); check("icons are back after exit", !hidden(), String::new());
    }
    println!("{} failed", failed.get());
    Ok(())
}
