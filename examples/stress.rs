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
        let item = |n: i32, _c: i32, _r: i32| format!("{desk}probe{n}.txt"); let here = |n: &String| n.starts_with("::") || std::path::Path::new(n).exists();
        unsafe extern "system" fn kids(h: HWND, l: LPARAM) -> BOOL { (*(l.0 as *mut Vec<isize>)).push(h.0 as isize); TRUE }
        let windows = |what: &str| { let mut v: Vec<isize> = vec![]; if let Some((view, _)) = find_list() { _ = EnumChildWindows(Some(GetAncestor(view, GA_ROOT)), Some(kids), LPARAM(&mut v as *mut _ as isize)); } let mut o: Vec<(i32, i32, i32, i32)> = v.into_iter().map(|h| HWND(h as _)).filter(|h| class(*h) == what && IsWindowVisible(*h).as_bool()).map(|h| { let r = rect(h); (r.left, r.top, r.right, r.bottom) }).collect(); o.sort(); o };
        let load = || store.load().0;
        let ctl = || FindWindowW(w!("DeskSpaceController"), None).unwrap_or_default();
        let free = || find_list().is_some_and(|l| GetWindowRgnBox(l.1, &mut RECT::default()) == RGN_ERROR);
        let mem = |id: u32| { let p = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, id).unwrap(); let mut m = PROCESS_MEMORY_COUNTERS_EX::default(); _ = GetProcessMemoryInfo(p, &mut m as *mut _ as _, size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32); let mut t = [FILETIME::default(); 4]; let [a, b, k, u] = &mut t; _ = GetProcessTimes(p, a, b, k, u); let n = |f: FILETIME| f.dwLowDateTime as f64 / 1e4; _ = CloseHandle(p); (m.PrivateUsage as f64 / 1048576.0, m.WorkingSetSize as f64 / 1048576.0, n(t[2]) + n(t[3])) };
        let two = |containers: bool, a: Vec<String>| Layout { containers, spaces: vec![
            Space { name: "Work".into(), bounds: Area::new(420.0, 60.0, 260.0, 250.0), items: a, gathered: true, ..Default::default() },
            Space { name: "Plain".into(), bounds: Area::new(420.0, 330.0, 260.0, 150.0), gathered: true, ..Default::default() }], ..Default::default() };

        store.save(&two(true, vec![item(1, 0, 0), item(2, 1, 0)])).unwrap();
        let start = || { let t = Instant::now(); let a = Command::new(exe0).spawn().unwrap(); while !hidden() && t.elapsed().as_secs() < 12 { ms(5); } ms(1500); a };
        _ = SetDoubleClickTime(60); let mut app = start(); check("starts", hidden(), String::new());
        let count = || load().spaces.iter().map(|s| s.items.iter().filter(|i| here(i)).count()).sum::<usize>();
        // Every item has a window where the layout says, or is in one Space.
        let whole = |t: &str| { let l = load(); let w = windows("DeskSpaceItem"); let mut o: Vec<_> = l.loose.iter().map(|i| (i.x.round() as i32, i.y.round() as i32)).collect(); o.sort(); let mut w2: Vec<_> = w.iter().map(|r| (r.0, r.1)).collect(); w2.sort(); let ok = o == w2; if !ok { println!("   {t}: layout {o:?}\n   windows {w2:?}"); } ok };
        let total = count() + load().loose.len(); println!("   {total} items"); check("windows match the layout", whole("start"), String::new());
        // Many drags.
        let mut seed = 12345u32; let mut rnd = |n: i32| { seed = seed.wrapping_mul(1103515245).wrapping_add(12345); ((seed >> 16) as i32).rem_euclid(n) };
        let (mut bad, mut moved) = (0, 0);
        for k in 0..(if std::env::var("SHORT").is_ok() { 20 } else { 220 }) {
            let l = load();
            let mut from: Vec<(i32, i32)> = l.loose.iter().filter(|i| i.name.contains("probe")).map(|i| (i.x as i32 + 38, i.y as i32 + 26)).collect();
            for s in &l.spaces { for k in 0..s.items.len() as i32 { from.push((s.bounds.x as i32 + 8 + 78 * (k % 3) + 38, s.bounds.y as i32 + 42 + 98 * (k / 3) + 26)); } }
            let a = from[rnd(from.len() as i32) as usize];
            let b = match rnd(3) { 0 => (rnd(1000) + 10, rnd(700) + 10), 1 => (425 + rnd(250), 70 + rnd(235)), _ => (425 + rnd(250), 335 + rnd(140)) };
            let b = if l.loose.iter().any(|i| !i.name.contains("probe") && (i.x as i32 + 38 - b.0).abs() < 60 && (i.y as i32 + 49 - b.1).abs() < 70) { (760, 560) } else { b };
            _ = SetCursorPos(a.0, a.1); mouse(MOUSEEVENTF_MOVE); ms(rnd(30) as u64); mouse(MOUSEEVENTF_LEFTDOWN); ms(rnd(20) as u64);
            let steps = 2 + rnd(8); for i in 1..=steps { _ = SetCursorPos(a.0 + (b.0 - a.0) * i / steps, a.1 + (b.1 - a.1) * i / steps); mouse(MOUSEEVENTF_MOVE); ms(rnd(12) as u64); }
            match rnd(6) { 0 => { key(VK_ESCAPE); }, 1 => { mouse(MOUSEEVENTF_RIGHTDOWN); mouse(MOUSEEVENTF_RIGHTUP); }, _ => {} }
            mouse(MOUSEEVENTF_LEFTUP); ms(130); if FindWindowW(w!("Notepad"), None).is_ok() { println!("   opened something"); _ = Command::new("taskkill").args(["/F", "/IM", "notepad.exe"]).output(); ms(500); }
            let n = load(); if n != l { moved += 1; }
            let all = n.spaces.iter().map(|s| s.items.iter().filter(|i| here(i)).count()).sum::<usize>() + n.loose.len();
            if all != total || !whole(&format!("{k} {a:?} to {b:?}")) { ms(400); if !whole("again") { bad += 1; shot(&format!("bad-{k}")); } }
        }
        key(VK_ESCAPE); shot("01-after-drags"); check("220 drags", bad == 0, format!("{moved} moved something, {bad} wrong"));
        // The button came up where nobody told.
        let l = load(); let i = l.loose[0].clone(); let p = (i.x as i32 + 38, i.y as i32 + 26); _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(150);
        let w = WindowFromPoint(POINT { x: p.0, y: p.1 }); _ = PostMessageW(Some(w), WM_LBUTTONDOWN, WPARAM(1), LPARAM(0)); ms(5); _ = SetCursorPos(p.0 + 60, p.1 + 60); _ = PostMessageW(Some(w), WM_MOUSEMOVE, WPARAM(1), LPARAM(0)); ms(600);
        check("a lost release ends the drag", whole("lost"), String::new()); let l = load(); mouse(MOUSEEVENTF_LEFTUP); ms(200);
        // Something takes the mouse away.
        let i = l.loose[0].clone(); let p = (i.x as i32 + 38, i.y as i32 + 26); let w = WindowFromPoint(POINT { x: p.0, y: p.1 });
        down(p); go(p, (p.0 + 80, p.1 + 50)); let t = GetWindowThreadProcessId(w, None); let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() }; _ = GetGUIThreadInfo(t, &mut g); println!("   mouse belongs to {}", class(g.hwndCapture)); _ = PostMessageW(Some(g.hwndCapture), WM_CANCELMODE, WPARAM(0), LPARAM(0)); ms(300); check("losing the mouse ends the drag", whole("cancel"), String::new()); up(); check("and nothing moved", load() == l, String::new());
        // Its file goes away during the drag.
        std::fs::write(format!("{desk}gone.txt"), "x").unwrap(); ms(3000); let q = load().loose.iter().find(|l| l.name.contains("gone")).map(|l| (l.x as i32 + 38, l.y as i32 + 26)).unwrap();
        down(q); go(q, (300, 600)); std::fs::remove_file(format!("{desk}gone.txt")).unwrap(); ms(2500); up(); ms(3000); check("deleted during a drag", whole("gone") && !load().loose.iter().any(|l| l.name.contains("gone")), format!("{}", windows("DeskSpaceItem").len()));
        // Many saves of one file.
        let a = mem(app.id()).2; for k in 0..30 { std::fs::write(format!("{desk}probe3.txt"), format!("{k}")).unwrap(); ms(100); } ms(2500); println!("   30 saves of a file: {:.0} ms of work", mem(app.id()).2 - a);
        // "Show desktop icons".
        let view = || find_list().unwrap().0; let toggle = || { SendMessageW(view(), WM_COMMAND, Some(WPARAM(0x7402)), None); };
        let before = windows("DeskSpaceItem"); toggle(); ms(1500); shot("02-icons-off"); check("Show desktop icons off", windows("DeskSpaceItem").is_empty() && windows("DeskSpaceGrip").is_empty(), format!("{} {}", windows("DeskSpaceItem").len(), windows("DeskSpaceGrip").len()));
        toggle(); ms(1500); shot("03-icons-on"); check("and on", windows("DeskSpaceItem") == before && hidden() && windows("DeskSpaceGrip").len() == 2, String::new());
        // The size of the display.
        let res = |w: u32, h: u32| { let mut m = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, dmPelsWidth: w, dmPelsHeight: h, dmFields: DM_PELSWIDTH | DM_PELSHEIGHT, ..Default::default() }; let r = ChangeDisplaySettingsW(Some(&m), CDS_TYPE(0)); ms(4000); println!("   {w} x {h}: {} , now {} x {}", r.0, GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)); };
        let l0 = load(); let before = (windows("DeskSpaceItem"), windows("DeskSpaceGrip"));
        for (w, h) in [(800, 600), (1280, 1024), (1920, 1080)] { res(w, h); shot(&format!("04-{w}")); let all = windows("DeskSpaceItem"); println!("   {} loose", all.len()); check("items are on the display", all.len() >= before.0.len() && all.iter().all(|r| r.0 >= 0 && r.1 >= 0 && r.0 < w as i32 && r.1 < h as i32), format!("{all:?}")); check("still hidden", hidden(), String::new()); }
        let scale = |k: i32| { _ = SystemParametersInfoW(SYSTEM_PARAMETERS_INFO_ACTION(0x9F), k as u32, None, SPIF_UPDATEINIFILE); ms(7000); println!("   scale {}", windows::Win32::UI::HiDpi::GetDpiForWindow(find_list().unwrap().1)); };
        scale(2); shot("05-scaled"); println!("   {:?}\n   {:?}", windows("DeskSpaceItem"), windows("DeskSpaceGrip")); check("items at the new scale", hidden() && windows("DeskSpaceItem").len() >= before.0.len(), String::new());
        scale(0); shot("06-scale-back"); res(1024, 768); ms(2000); shot("07-back"); let now = (windows("DeskSpaceItem"), windows("DeskSpaceGrip")); check("everything is back in its place", now == before, format!("{now:?}\n{before:?}")); check("layout is the same", load() == l0, String::new());
        // The size of the icons.
        { use windows::Win32::UI::Shell::*; use windows::Win32::System::Variant::VARIANT;
          let ws: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)?; let mut h = 0; let f = ws.FindWindowSW(&VARIANT::from(0i32), &VARIANT::default(), SWC_DESKTOP, &mut h, SWFO_NEEDDISPATCH)?; let b: IShellBrowser = f.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?; let v: IFolderView2 = b.QueryActiveShellView()?.cast()?;
          v.SetViewModeAndIconSize(FVM_ICON, 96)?; ms(8000); shot("08-large-icons"); let all = windows("DeskSpaceItem"); check("large icons", all.iter().all(|r| r.2 - r.0 > 90) && hidden(), format!("{all:?}")); v.SetViewModeAndIconSize(FVM_ICON, 48)?; ms(8000); shot("09-usual-icons"); check("usual icons", windows("DeskSpaceItem") == before.0, format!("{:?}", windows("DeskSpaceItem"))); }
        // Deleting Spaces while they are hidden.
        let old = load(); println!("   in Spaces {}", count()); open(); click(Control::Hide, true); ms(500); check("hidden with their items", windows("DeskSpaceGrip").is_empty() && whole("hide"), String::new());
        click(Control::DeleteAll, true); ms(700); key(VK_LEFT); key(VK_RETURN); ms(1000); shot("10-deleted-hidden"); check("their items stay where they were", load().spaces.is_empty() && whole("delete") && old.spaces.iter().all(|s| s.grid.iter().all(|g| load().loose.iter().any(|l| l.name == g.name && (l.x - (s.bounds.x + 8.0 + 78.0 * g.col as f64)).abs() < 3.0))), format!("{:?}", load().loose.iter().map(|l| (l.x, l.y)).collect::<Vec<_>>())); click(Control::Close, true); ms(300);
        // Closing during a drag, and with the box for a new name open.
        let p = load().loose[1].clone(); let p = (p.x as i32 + 38, p.y as i32 + 26); down(p); go(p, (p.0 + 200, p.1 + 60)); _ = PostMessageW(Some(ctl()), WM_CLOSE, WPARAM(0), LPARAM(0)); ms(600); let alive = matches!(app.try_wait(), Ok(None)); up(); ms(1500); check("closes after the drag", alive && matches!(app.try_wait(), Ok(Some(_))) && free(), format!("waited {alive}"));
        for crash in [false, true] {
            app = start(); let p = load().loose[1].clone(); menu("warm-up", (p.x as i32 + 38, p.y as i32 + 26), true); menu("rename", (p.x as i32 + 38, p.y as i32 + 26), false); key(VK_RIGHT); key(VK_RIGHT); key(VK_RETURN); ms(600); let open = !hidden() && !free(); shot(&format!("11-name-{crash}"));
            if crash { _ = app.kill(); } else { _ = PostMessageW(Some(ctl()), WM_CLOSE, WPARAM(0), LPARAM(0)); } _ = app.wait(); ms(700); shot(&format!("12-name-after-{crash}")); check("icons come back with the name box open", open && free(), format!("box {open}, free {}", free())); key(VK_ESCAPE); ms(500);
        }
        println!("--- log\n{}", std::fs::read_to_string(store.folder.join("diagnostics.log")).unwrap_or_default().lines().filter(|l| !l.starts_with(' ')).collect::<Vec<_>>().join("\n"));
    }
    println!("{} failed", failed.get());
    Ok(())
}
