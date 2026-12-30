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
        let exe0 = "target/release/DeskSpace.exe";
        let window = || FindWindowW(w!("DeskSpaceSettings"), None).ok();
        let open = || { let t = Instant::now(); if window().is_none() { _ = Command::new(exe0).status(); while window().is_none() && t.elapsed().as_secs() < 4 { ms(5); } ms(500); } window() };
        let rect = |h: HWND| { let mut r = RECT::default(); _ = GetWindowRect(h, &mut r); r };
        let center = |c: Control, containers: bool| { let r = rect(window().unwrap()); let p = st::Settings::new(st::State { containers, any_spaces: true, startup: Some(true), hotkeys: [true; 2], ..Default::default() }); let k = (r.right - r.left) as f64 / st::WIDTH; let a = p.area(c); (r.left + ((a.x + a.w / 2.0) * k) as i32, r.top + ((a.y + a.h / 2.0) * k) as i32) };
        let click = |c: Control, containers: bool| { let p = center(c, containers); _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(60); mouse(MOUSEEVENTF_LEFTDOWN); ms(30); mouse(MOUSEEVENTF_LEFTUP); ms(60); };
        let theme = |light: &str| { _ = Command::new("reg").args(["add", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "/v", "AppsUseLightTheme", "/t", "REG_DWORD", "/d", light, "/f"]).status(); };
        let store = Store::new(std::path::PathBuf::from(std::env::var("LOCALAPPDATA").unwrap()).join("DeskSpace").join("Native"));
        let item = |n: i32, col, row| GridItem { name: format!("{desk}probe{n}.txt"), col, row };
        unsafe extern "system" fn kids(h: HWND, l: LPARAM) -> BOOL { (*(l.0 as *mut Vec<isize>)).push(h.0 as isize); TRUE }
        let windows = |what: &str| { let mut v: Vec<isize> = vec![]; if let Some((view, _)) = find_list() { _ = EnumChildWindows(Some(GetAncestor(view, GA_ROOT)), Some(kids), LPARAM(&mut v as *mut _ as isize)); } let mut o: Vec<(i32, i32, i32, i32)> = v.into_iter().map(|h| HWND(h as _)).filter(|h| class(*h) == what && IsWindowVisible(*h).as_bool()).map(|h| { let r = rect(h); (r.left, r.top, r.right, r.bottom) }).collect(); o.sort(); o };
        let load = || store.load().0;
        let ctl = || FindWindowW(w!("DeskSpaceController"), None).unwrap_or_default();
        let free = || find_list().is_some_and(|l| GetWindowRgnBox(l.1, &mut RECT::default()) == RGN_ERROR);
        let mem = |id: u32| { let p = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, id).unwrap(); let mut m = PROCESS_MEMORY_COUNTERS_EX::default(); _ = GetProcessMemoryInfo(p, &mut m as *mut _ as _, size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32); let mut t = [FILETIME::default(); 4]; let [a, b, k, u] = &mut t; _ = GetProcessTimes(p, a, b, k, u); let n = |f: FILETIME| f.dwLowDateTime as f64 / 1e4; _ = CloseHandle(p); (m.PrivateUsage as f64 / 1048576.0, m.WorkingSetSize as f64 / 1048576.0, n(t[2]) + n(t[3])) };
        let two = |containers: bool, a: Vec<GridItem>| Layout { containers, spaces: vec![
            Space { name: "Work".into(), bounds: Area::new(420.0, 60.0, 260.0, 250.0), grid: a, gathered: true, ..Default::default() },
            Space { name: "Plain".into(), bounds: Area::new(420.0, 330.0, 260.0, 150.0), gathered: true, ..Default::default() }], ..Default::default() };

        let mid = |v: &mut Vec<f64>| { v.sort_by(f64::total_cmp); (v[v.len() / 2], v[v.len() - 1]) };
        let run = |name: &str, exe: &str, containers: bool| {
            store.save(&two(containers, if containers { vec![item(1, 0, 0), item(2, 1, 0)] } else { vec![] })).unwrap();
            let mut first = vec![]; let mut app = None;
            for k in 0..5 { let t = Instant::now(); let mut a = Command::new(exe).spawn().unwrap(); while windows("DeskSpaceGrip").len() < 2 || containers && !hidden() { if t.elapsed().as_secs() > 12 { break; } ms(1); } first.push(t.elapsed().as_secs_f64() * 1000.0); ms(1500); if k < 4 { _ = PostMessageW(Some(ctl()), WM_CLOSE, WPARAM(0), LPARAM(0)); let t = Instant::now(); while matches!(a.try_wait(), Ok(None)) && t.elapsed().as_secs() < 2 { ms(10); } _ = a.kill(); _ = a.wait(); ms(500); } else { app = Some(a); } }
            let mut app = app.unwrap(); let s = mid(&mut first); println!("{name}: ready in {:.0} ms (slowest {:.0})", s.0, s.1);
            // The first start looks at the screen once.
            go((900, 700), (910, 700)); ms(26000); let a = mem(app.id()); ms(20000); let b = mem(app.id()); println!("{name}: idle {:.0} ms of work in 20 s, private {:.1} MB, in memory {:.1} MB", b.2 - a.2, b.0, b.1);
            let g = windows("DeskSpaceGrip")[0]; let h = (g.0 + 60, g.1 + 15); let grip = WindowFromPoint(POINT { x: h.0, y: h.1 });
            let mut steps = vec![]; let c0 = mem(app.id()).2; down(h); go(h, (h.0 + 10, h.1 + 10)); for k in 0..80 { let x = h.0 + 10 + k * 3; let t = Instant::now(); _ = SetCursorPos(x, h.1 + 10); mouse(MOUSEEVENTF_MOVE); SendMessageW(grip, WM_MOUSEMOVE, Some(WPARAM(1)), Some(LPARAM(0))); steps.push(t.elapsed().as_secs_f64() * 1000.0); } go((h.0 + 247, h.1 + 10), h); up(); let c1 = mem(app.id()).2; let s = mid(&mut steps); println!("{name}: a step of a move {:.1} ms (slowest {:.1}), {:.0} ms of work", s.0, s.1, c1 - c0);
            let mut steps = vec![]; let e = (g.2 - 2, g.1 + 120); down(e); go(e, (e.0 + 10, e.1)); for k in 0..80 { let x = e.0 + 10 + k * 3; let t = Instant::now(); _ = SetCursorPos(x, e.1); mouse(MOUSEEVENTF_MOVE); SendMessageW(grip, WM_MOUSEMOVE, Some(WPARAM(1)), Some(LPARAM(0))); steps.push(t.elapsed().as_secs_f64() * 1000.0); } go((e.0 + 247, e.1), e); up(); let s = mid(&mut steps); println!("{name}: a step of a resize {:.1} ms (slowest {:.1})", s.0, s.1);
            let c0 = mem(app.id()).2; for _ in 0..40 { _ = SetCursorPos(h.0, h.1); mouse(MOUSEEVENTF_MOVE); ms(25); _ = SetCursorPos(900, 700); mouse(MOUSEEVENTF_MOVE); ms(25); } println!("{name}: 40 times onto a header and off: {:.0} ms of work", mem(app.id()).2 - c0);
            if containers {
                let c0 = mem(app.id()).2; for k in 0..30 { std::fs::write(format!("{desk}probe3.txt"), format!("{k}")).unwrap(); ms(100); } ms(2500); println!("{name}: 30 saves of a file: {:.0} ms of work", mem(app.id()).2 - c0);
                let c0 = mem(app.id()).2; let (a, b) = ((420 + 8 + 38, 60 + 34 + 26), (420 + 8 + 78 + 38, 60 + 34 + 26)); for _ in 0..40 { _ = SetCursorPos(a.0, a.1); mouse(MOUSEEVENTF_MOVE); ms(25); _ = SetCursorPos(b.0, b.1); mouse(MOUSEEVENTF_MOVE); ms(25); } println!("{name}: 80 times from item to item: {:.0} ms of work", mem(app.id()).2 - c0);
                let l = load(); let i = l.loose.iter().find(|l| l.name.contains("probe4.")).unwrap(); let from = (i.x as i32 + 38, i.y as i32 + 26); let mut d = vec![]; for _ in 0..8 { for (a, b) in [(from, (420 + 8 + 38, 60 + 34 + 98 + 26)), ((420 + 8 + 38, 60 + 34 + 98 + 26), from)] { down(a); go(a, b); ms(100); let n = load(); let t = Instant::now(); mouse(MOUSEEVENTF_LEFTUP); while load() == n && t.elapsed().as_secs() < 2 { ms(1); } d.push(t.elapsed().as_secs_f64() * 1000.0); ms(300); } } let s = mid(&mut d); println!("{name}: a drop is done in {:.1} ms (slowest {:.1})", s.0, s.1);
            }
            _ = PostMessageW(Some(ctl()), WM_CLOSE, WPARAM(0), LPARAM(0)); let t = Instant::now(); while matches!(app.try_wait(), Ok(None)) && t.elapsed().as_secs() < 3 { ms(10); } _ = app.kill(); _ = app.wait(); ms(800);
        };
        for round in 0..2 { run("overlay main", ".\main.exe", false); run("overlay new", exe0, false); }
        for k in 0..86 { std::fs::write(format!("{desk}extra file {k}.txt"), "x").unwrap(); } ms(6000);
        run("containers #78", ".\old.exe", true); run("containers new", exe0, true);
        for f in ["main.exe", "old.exe", exe0] { println!("{f}: {} KB", std::fs::metadata(f).unwrap().len() / 1024); }
    }
    println!("{} failed", failed.get());
    Ok(())
}
