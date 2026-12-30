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
        let item = |n: i32, col, row| GridItem { name: format!("{desk}probe{n}.txt"), col, row };
        {
            // The same menu from Explorer itself, for comparison.
            let ic = icons::Icons::open(find_list().unwrap().1)?;
            let at = ic.items()?.into_iter().find(|i| i.name.contains("probe1.")).unwrap().at;
            for k in 0..4 { menu(&format!("explorer-{k}"), (at.0 + 24, at.1 + 24), true); }
            menu("native-rename", (at.0 + 24, at.1 + 24), false); key(VK_RIGHT); key(VK_RIGHT); key(VK_RETURN); ms(500); shot("00-native-rename"); key(VK_ESCAPE); ms(300);
            for k in 0..3 { menu(&format!("explorer-empty-{k}"), (800, 420), true); }
        }
        shot("00-before");
        if std::env::var("SCALE").is_ok() {
            let k = windows::Win32::UI::HiDpi::GetDpiForSystem() as f64 / 96.0; let k2 = { let dc = GetDC(None); GetDeviceCaps(Some(dc), LOGPIXELSX) as f64 / 96.0 };
            println!("   scale {k} {k2}, screen {} x {}", GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            let l = Layout { containers: true, spaces: vec![Space { name: "Work".into(), bounds: Area::new(420.0, 60.0, 360.0, 250.0), grid: vec![item(1, 0, 0), item(2, 1, 0)], gathered: true, ..Default::default() }], ..Default::default() };
            store.save(&l).unwrap();
            let mut app = Command::new("target/release/DeskSpace.exe").spawn().unwrap(); ms(5000); shot("01-start");
            let list = find_list().unwrap().1; let sp = SendMessageW(list, 0x1033, None, None).0; let (sx, sy) = ((sp & 0xffff) as i32, (sp >> 16) as i32);
            let ld = store.load().0; println!("   spacing {sx} {sy}, {:?} {:?}", ld.spaces[0].bounds, ld.loose.iter().map(|l| (l.name.rsplit('\\').next().unwrap().to_string(), l.x, l.y)).collect::<Vec<_>>());
            let k2 = SendMessageW(FindWindowW(w!("Progman"), None).unwrap(), 0, None, None).0 as f64 * 0.0 + windows::Win32::UI::HiDpi::GetDpiForWindow(list) as f64 / 96.0; println!("   list scale {k2}"); for f in [1.0, 1.25, 1.5] { println!("   {f}: {}", under((500.0 * f) as i32, (120.0 * f) as i32)); }
            let e = ld.loose.iter().find(|l| l.name.contains("probe3.")).unwrap();
            for f in [k2] { let from = ((e.x * f) as i32 + sx / 2, (e.y * f) as i32 + 40); let to = ((428.0 * f) as i32 + sx * 2 + sx / 2, (94.0 * f) as i32 + 40); down(from); go(from, to); ms(80); shot("02-hover"); up(); shot("03-dropped"); }
            println!("   {:?}", store.load().0.spaces[0].grid);
            let p = ((428.0 * k2) as i32 + sx / 2, (94.0 * k2) as i32 + 40); menu("scaled", p, true); menu("rename", p, false); key(VK_RIGHT); key(VK_RIGHT); key(VK_RETURN); ms(500); shot("04-name-box"); key(VK_ESCAPE); ms(500); shot("05-after");
            theme("1"); open(); shot("06-settings-light"); println!("   settings {:?}", window().map(rect)); if window().is_some() { click(Control::Close, true); ms(300); } check("closes", window().is_none(), String::new());
            theme("0"); open(); shot("07-settings-dark"); if window().is_some() { click(Control::Overlay, true); ms(1500); shot("08-overlay"); click(Control::Containers, false); ms(3000); shot("09-containers"); click(Control::Close, true); ms(300); }
            _ = PostMessageW(Some(FindWindowW(w!("DeskSpaceController"), None).unwrap_or_default()), WM_CLOSE, WPARAM(0), LPARAM(0)); ms(1500); println!("   exited {:?}, hidden {}", app.try_wait(), hidden());
            return Ok(());
        }
        let l = Layout { containers: true, spaces: vec![
            Space { name: "Work".into(), bounds: Area::new(420.0, 60.0, 260.0, 250.0), grid: vec![item(1, 0, 0), item(2, 1, 0)], gathered: true, ..Default::default() },
            Space { name: "Plain".into(), bounds: Area::new(420.0, 420.0, 260.0, 150.0), ..Default::default() }], ..Default::default() };
        store.save(&l).unwrap();
        let exe = "target/release/DeskSpace.exe";
        let start = || { let t = Instant::now(); let a = Command::new(exe).spawn().unwrap(); while !hidden() && t.elapsed().as_secs() < 12 { ms(5); } println!("   icons handed over after {:?}", t.elapsed()); ms(1500); a };
        let mut app = start();
        check("Explorer's icons are hidden", hidden(), String::new());
        shot("01-start");
        let load = || store.load().0;
        let cells = || { let mut v: Vec<(String, i32, i32)> = load().spaces[0].grid.iter().map(|i| (i.name.rsplit('\\').next().unwrap().replace(".txt", ""), i.col, i.row)).collect(); v.sort(); v };
        let loose = |t: &str| load().loose.iter().find(|l| l.name.contains(t)).map(|l| (l.x as i32 + 39, l.y as i32 + 26));
        println!("   loose {:?}", load().loose.iter().map(|l| (l.name.rsplit('\\').next().unwrap().to_string(), l.x, l.y)).collect::<Vec<_>>());
        let mid = |s: (i32, i32), col: i32, row: i32| (s.0 + 8 + 78 * col + 39, s.1 + 34 + 98 * row + 26);
        let s = (420, 60); let c = |n: &str, a: i32, b: i32| (n.to_string(), a, b);
        let pixel = |p: (i32, i32)| { let dc = GetDC(None); let v = GetPixel(dc, p.0, p.1).0; ReleaseDC(None, dc); v };

        let from = loose("probe3.").unwrap(); down(from); go(from, mid(s, 2, 1)); ms(80); shot("02-hover");
        let t = Instant::now(); mouse(MOUSEEVENTF_LEFTUP); while cells().len() < 3 && t.elapsed().as_secs() < 3 { ms(1); } println!("   saved {:?} after the drop", t.elapsed()); shot("03-dropped");
        check("drop on a cell", cells() == [c("probe1", 0, 0), c("probe2", 1, 0), c("probe3", 2, 1)], format!("{:?}", cells()));
        check("the item takes clicks", under(mid(s, 2, 1).0, mid(s, 2, 1).1) == "DeskSpaceGrip", under(mid(s, 2, 1).0, mid(s, 2, 1).1));
        let edge = (s.0 + 8 + 78 + 4, s.1 + 60);
        let from = loose("probe4.").unwrap(); down(from); go(from, edge); ms(100); shot("04-insert"); key(VK_ESCAPE); ms(200); mouse(MOUSEEVENTF_LEFTUP); ms(300);
        check("Esc sends it back", loose("probe4.") == Some(from) && cells().len() == 3 && under(from.0, from.1) == "DeskSpaceItem", format!("{:?}", cells()));
        down(from); go(from, edge); ms(100); up();
        check("insert", cells() == [c("probe1", 0, 0), c("probe2", 2, 0), c("probe3", 2, 1), c("probe4", 1, 0)], format!("{:?}", cells()));
        down(mid(s, 1, 0)); go(mid(s, 1, 0), mid(s, 0, 1)); up();
        check("move within the Space", cells().contains(&c("probe4", 0, 1)), format!("{:?}", cells()));
        down(mid(s, 0, 1)); go(mid(s, 0, 1), (250, 640)); ms(60); shot("05-out"); up(); shot("06-out-dropped");
        check("out on the desktop", cells().len() == 3 && loose("probe4.").is_some(), format!("{:?} {:?}", cells(), loose("probe4.")));
        let from = loose("probe5.").unwrap(); down(from); go(from, mid(s, 0, 0)); up();
        check("an occupied cell refuses it", loose("probe5.") == Some(from) && cells().len() == 3, format!("{:?}", cells()));

        for k in 0..4 { let w = menu(&format!("space-{k}"), mid(s, 0, 0), true); check("menu in a Space", w > 280, format!("{w}")); }
        for k in 0..2 { let w = menu(&format!("loose-{k}"), loose("probe5.").unwrap(), true); check("menu of a loose item", w > 280, format!("{w}")); }
        let w = menu("empty", (800, 420), true); check("menu of the empty desktop", (150..250).contains(&w), format!("{w}"));
        // Rename through the menu.
        menu("rename", mid(s, 0, 0), false); key(VK_RIGHT); key(VK_RIGHT); shot("07-on-rename"); key(VK_RETURN); ms(500); println!("   box: {:?}", FindWindowExW(Some(find_list().unwrap().1), None, w!("Edit"), None)); shot("08-name-box"); text("fresh name"); shot("08b-typing"); key(VK_RETURN); ms(2500); shot("09-renamed");
        if FindWindowW(w!("MozillaWindowClass"), None).is_ok() { _ = Command::new("taskkill").args(["/F", "/IM", "firefox.exe"]).status(); ms(1000); }
        check("rename through the menu", cells().iter().any(|i| i.0.contains("fresh name") && (i.1, i.2) == (0, 0)) && hidden(), format!("{:?}", cells()));
        menu("delete", loose("probe5.").unwrap(), false); for _ in 0..4 { key(VK_RIGHT); } key(VK_RETURN); ms(2500);
        check("delete through the menu", !std::path::Path::new(&format!("{desk}probe5.txt")).exists() && loose("probe5.").is_none(), format!("{:?}", loose("probe5."))); shot("10-deleted");
        std::fs::write(format!("{desk}newfile.txt"), "x").unwrap(); let t = Instant::now(); while loose("newfile").is_none() && t.elapsed().as_secs() < 8 { ms(10); }
        check("a new file shows up", loose("newfile").is_some(), format!("{:?}", t.elapsed())); ms(300); shot("11-new-file");
        let p = loose("folderF").unwrap(); _ = SetCursorPos(p.0, p.1); for _ in 0..2 { mouse(MOUSEEVENTF_LEFTDOWN); mouse(MOUSEEVENTF_LEFTUP); ms(60); }
        let t = Instant::now(); let mut w = None; while w.is_none() && t.elapsed().as_secs() < 8 { w = FindWindowW(w!("CabinetWClass"), None).ok(); ms(10); } ms(1500); shot("12-opened");
        check("double-click opens a folder", w.is_some(), format!("{:?}, in front {}", t.elapsed(), w == Some(GetForegroundWindow()))); if let Some(w) = w { _ = PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0)); ms(800); }

        let q = loose("probe8.").unwrap(); menu("rename-loose", q, false); key(VK_RIGHT); key(VK_RIGHT); key(VK_RETURN); ms(500); shot("12b-loose-name"); text("a longer name here"); shot("12c-loose-typing"); key(VK_ESCAPE); ms(700); shot("12d-cancelled");
        check("Esc keeps the name", loose("probe8.").is_some() && hidden(), String::new());
        // Moving a Space.
        let grip = WindowFromPoint(POINT { x: s.0 + 60, y: s.1 + 17 }); let h = (s.0 + 60, s.1 + 17); down(h); go(h, (h.0 + 20, h.1 + 20));
        let mut steps = vec![]; for k in 0..60 { let x = h.0 + 20 + k * 3; let t = Instant::now(); _ = SetCursorPos(x, h.1 + 20); mouse(MOUSEEVENTF_MOVE); SendMessageW(grip, WM_MOUSEMOVE, Some(WPARAM(1)), Some(LPARAM(0))); steps.push(t.elapsed().as_micros() as f64 / 1000.0); }
        shot("13-moving"); let back = (h.0 + 197, h.1 + 20); go(back, h); up(); steps.sort_by(f64::total_cmp); println!("   a step of moving a Space: middle {:.1} ms, slowest {:.1} ms", steps[30], steps[59]);
        let e = (s.0 + 257, s.1 + 120); down(e); go(e, (e.0 - 200, e.1)); ms(50); shot("14-resizing"); up();
        let b = load().spaces[0].bounds; check("resize stops at the outermost item", (249..=252).contains(&(b.w as i32)), format!("{b:?}"));

        { let p = (560, 330); let old = load().spaces[1].bounds; println!("   {old:?}"); _ = SetCursorPos(560, 500); mouse(MOUSEEVENTF_MOVE); ms(300); shot("14b-inside"); check("inside an empty part", under(560, 500) == "SHELLDLL_DefView", under(560, 500)); _ = SetCursorPos(p.0, p.1 + 330); mouse(MOUSEEVENTF_MOVE); ms(300); check("sensor back", under(560, 500) == "DeskSpaceSensor", under(560, 500)); }
            // Dropping a file from a folder between the items.
            std::fs::write(format!("{desk}folderF\\dropped.txt"), "x").unwrap(); _ = Command::new("explorer").arg(format!("{desk}folderF")).spawn(); ms(3500);
            if let Ok(w) = FindWindowW(w!("CabinetWClass"), None) { _ = SetWindowPos(w, None, 0, 0, 400, 400, SWP_NOZORDER); ms(1500); shot("d1-folder"); { let y = 180; let a = (225, y); down(a); go(a, (560, 500)); ms(300); shot(&format!("d2-over{y}")); up(); ms(1500); } shot("d3-dropped"); check("a file can be dropped in a Space", std::path::Path::new(&format!("{desk}dropped.txt")).exists(), String::new()); _ = std::fs::remove_file(format!("{desk}dropped.txt")); _ = PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0)); }
        // Memory and work, with 100 items.
        let mem = |id: u32| { let p = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, id).unwrap(); let mut m = PROCESS_MEMORY_COUNTERS_EX::default(); _ = GetProcessMemoryInfo(p, &mut m as *mut _ as _, size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32); let mut t = [FILETIME::default(); 4]; let [a, b, k, u] = &mut t; _ = GetProcessTimes(p, a, b, k, u); let n = |f: FILETIME| f.dwLowDateTime as f64 / 1e4; (m.PrivateUsage as f64 / 1048576.0, m.WorkingSetSize as f64 / 1048576.0, n(t[2]) + n(t[3])) };
        println!("   with 15 items: private {:.1} MB, in memory {:.1} MB", mem(app.id()).0, mem(app.id()).1);
        for k in 0..86 { std::fs::write(format!("{desk}extra file {k}.txt"), "x").unwrap(); } ms(6000); shot("15-hundred");
        let a = mem(app.id()); ms(20000); let b = mem(app.id());
        println!("   {} loose items: private {:.1} MB, in memory {:.1} MB, {:.0} ms of work in 20 s", load().loose.len(), b.0, b.1, b.2 - a.2); ms(5000); println!("   later: private {:.1} MB, in memory {:.1} MB", mem(app.id()).0, mem(app.id()).1);
        let o = Command::new("powershell").args(["-NoProfile", "-Command", "Get-Process DeskSpace | % { '{0} {1:n1} MB private, {2:n1} MB in memory' -f $_.Id, ($_.PrivateMemorySize64/1MB), ($_.WorkingSet64/1MB) }"]).output().unwrap(); println!("{}", String::from_utf8_lossy(&o.stdout));

        // Overlay and back.
        let ctl = || FindWindowW(w!("DeskSpaceController"), None).unwrap();
        for k in 0..86 { _ = std::fs::remove_file(format!("{desk}extra file {k}.txt")); } ms(5000);
        unsafe extern "system" fn kids(h: HWND, l: LPARAM) -> BOOL { (*(l.0 as *mut Vec<isize>)).push(h.0 as isize); TRUE }
        // Where every window of DeskSpace on the desktop is.
        let windows = |what: &str| { let mut v: Vec<isize> = vec![]; _ = EnumChildWindows(Some(FindWindowW(w!("Progman"), None).unwrap()), Some(kids), LPARAM(&mut v as *mut _ as isize)); let mut o: Vec<(i32, i32, i32, i32)> = v.into_iter().map(|h| HWND(h as _)).filter(|h| class(*h) == what && IsWindowVisible(*h).as_bool()).map(|h| { let r = rect(h); (r.left, r.top, r.right, r.bottom) }).collect(); o.sort(); o };
        let native = || { let mut v: Vec<_> = icons::Icons::open(find_list().unwrap().1).unwrap().items().unwrap().into_iter().map(|i| (i.name.clone(), i.at.0, i.at.1)).collect(); v.sort(); v };
        let sorted = |l: &Layout| { let mut a: Vec<_> = l.loose.iter().map(|i| (i.name.clone(), i.x as i32, i.y as i32)).collect(); a.sort(); (a, l.spaces.iter().map(|s| (s.bounds, s.grid.clone())).collect::<Vec<_>>()) };
        let state = |on: bool| { let l = load(); (windows("DeskSpaceGrip"), if on { windows("DeskSpaceItem") } else { vec![] }, native(), l.spaces.iter().map(|s| s.bounds).collect::<Vec<_>>(), if on { Some(sorted(&l)) } else { None }) };
        let to = |on: bool| { click(if on { Control::Containers } else { Control::Overlay }, !on); let t = Instant::now(); while (load().containers != on || hidden() != on) && t.elapsed().as_secs() < 8 { ms(5); } let d = t.elapsed(); ms(500); d };
        println!("--- settings");
        theme("1"); let t = Instant::now(); let w = open(); check("a second copy opens Settings", w.is_some() && w == Some(GetForegroundWindow()), format!("{:?} {:?}", t.elapsed(), w.map(rect))); shot("16-settings");
        let before = native();
        let c0 = state(true); println!("   to Overlay {:?}", to(false)); shot("17-overlay");
        check("Overlay shows Explorer's icons", !hidden() && !load().containers, String::new());
        // Move a Space in Overlay and check that it is apart.
        click(Control::Close, false); ms(400); check("closes", window().is_none(), String::new());
        let g = windows("DeskSpaceGrip")[0]; let h = (g.0 + 60, g.1 + 15); down(h); go(h, (h.0 + 90, h.1 + 25)); up();
        let g2 = windows("DeskSpaceGrip")[1]; check("a Space moves in Overlay", g2.0 == g.0 + 90 && g2.1 == g.1 + 25, format!("{g:?} {g2:?}"));
        let q = native().into_iter().find(|i| i.0.contains("probe7.")).unwrap(); let from = (q.1 + 24, q.2 + 24); down(from); go(from, (900, 600)); up(); ms(500); let q = native().into_iter().find(|i| i.0.contains("probe8.")).unwrap(); let from = (q.1 + 24, q.2 + 24); down(from); go(from, (g2.0 + 130, g2.1 + 150)); up(); ms(500);
        check("an icon moves in Overlay", native() != before, String::new()); let before = native();
        open(); let o0 = state(false); shot("17b-overlay-moved");
        println!("   to Containers {:?}", to(true)); ms(500); shot("18-containers"); let c1 = state(true);
        check("Containers is as it was", c1.0 == c0.0 && c1.1 == c0.1 && c1.3 == c0.3 && c1.4 == c0.4, format!("{:?}\n{:?}", (&c1.0, &c1.3), (&c0.0, &c0.3)));
        let (mut bad, mut slow) = (0, Duration::ZERO);
        for k in 0..25 {
            slow = slow.max(to(false)); let o = state(false); if o != o0 { bad += 1; println!("   {k} Overlay differs: {:?}\n{:?}", o, o0); }
            slow = slow.max(to(true)); let c = state(true); if c != c1 { bad += 1; println!("   {k} Containers differs: {:?}\n{:?}", c, c1); }
        }
        check("50 switches change nothing", bad == 0, format!("{bad} differ, slowest {slow:?}")); shot("18b-after-switches");
        for k in 0..12 { let c = center(if k % 2 == 0 { Control::Overlay } else { Control::Containers }, k % 2 == 0); _ = SetCursorPos(c.0, c.1); mouse(MOUSEEVENTF_MOVE); ms(10); mouse(MOUSEEVENTF_LEFTDOWN); mouse(MOUSEEVENTF_LEFTUP); ms(15 + 12 * (k as u64 % 5)); }
        ms(3000); let now = state(true); check("fast switches change nothing", now == c1 && hidden(), format!("{}", hidden()));
        to(false); let fast = state(false); check("and Overlay neither", fast == o0 && !hidden(), String::new());
        for _ in 0..2 { click(Control::Containers, false); ms(5); click(Control::Overlay, true); } ms(3000); check("a cancelled switch leaves Overlay", state(false) == o0 && !hidden(), format!("hidden {}, containers {}", hidden(), load().containers));
        // Match.
        to(true); click(Control::Match, true); ms(700); shot("18c-question"); key(VK_RETURN); ms(500);
        check("No leaves it alone", state(true) == c1, String::new());
        click(Control::Match, true); ms(700); key(VK_LEFT); key(VK_RETURN); ms(1500); shot("18d-matched"); let m = load();
        check("Spaces match", m.spaces.iter().map(|s| s.bounds).collect::<Vec<_>>() == o0.3 && m.containers, format!("{:?}", m.spaces.iter().map(|s| s.bounds).collect::<Vec<_>>()));
        check("loose items match", m.loose.iter().all(|i| { let n = before.iter().find(|n| n.0 == i.name).unwrap(); (n.1 - i.x as i32).abs() < 40 && (n.2 - i.y as i32).abs() < 12 }), format!("{} loose, in Spaces {:?}", m.loose.len(), m.spaces.iter().map(|s| s.grid.len()).collect::<Vec<_>>()));
        check("the icon in the Space is in its grid", m.spaces[0].grid.len() == 1 && m.spaces[0].grid[0].name.contains("probe8."), format!("{:?}", m.spaces[0].grid)); check("Windows' icons stay", native() == before, String::new());
        to(false); check("Overlay is still the same", state(false) == o0, String::new());
        // Keyboard, startup, hiding, creating, deleting.
        click(Control::Startup, false); ms(4000); shot("18e-startup"); let task = || String::from_utf8_lossy(&Command::new("schtasks").args(["/query", "/fo", "csv", "/nh"]).output().unwrap().stdout).lines().filter(|l| l.contains("Desk")).map(String::from).collect::<Vec<_>>(); println!("   tasks {:?}", task()); click(Control::Startup, false); ms(4000); println!("   tasks {:?}", task());
        click(Control::Hide, false); ms(500); check("hides", windows("DeskSpaceGrip").is_empty(), String::new()); shot("18f-hidden"); click(Control::Hide, false); ms(500); check("shows", windows("DeskSpaceGrip") == o0.0, String::new());
        key(VK_ESCAPE); ms(400); check("Esc closes", window().is_none(), String::new());
        open(); key(VK_TAB); key(VK_TAB); ms(200); shot("18g-keyboard"); key(VK_SPACE); let t = Instant::now(); while !hidden() && t.elapsed().as_secs() < 5 { ms(10); } check("keyboard turns Containers on", hidden(), format!("{:?}", t.elapsed())); ms(500);
        click(Control::Create, true); ms(600); check("Create closes Settings", window().is_none(), String::new()); shot("18h-drawing"); let a = (720, 520); down(a); go(a, (980, 690)); up(); key(VK_RETURN); ms(800); shot("18i-created");
        let n = load().spaces.len(); check("a new Space", n == 3, format!("{:?}", load().spaces.iter().map(|s| s.bounds).collect::<Vec<_>>()));
        open(); let c2 = state(true); to(false); shot("18j-new-in-overlay"); let o2 = state(false); check("the others stay in Overlay", o2.3[..2] == o0.3[..2] && o2.0.len() == 3, format!("{:?}", o2.3)); to(true); check("and in Containers", state(true) == c2, String::new());
        click(Control::Close, true); ms(300);
        _ = SetCursorPos(600, 500); _ = PostMessageW(Some(ctl()), WM_APP + 1, WPARAM(600 | 500 << 16), LPARAM(WM_CONTEXTMENU as isize)); ms(700); shot("18k-tray-menu"); key(VK_DOWN); key(VK_RETURN); ms(800); check("Settings from the tray menu", window().is_some(), String::new());
        if window().is_some() { theme("0"); ms(3000); shot("18l-dark"); let r = rect(window().unwrap()); let h = (r.left + 250, r.top + 20); down(h); go(h, (h.0 - 100, h.1)); up(); check("moves by its title", rect(window().unwrap()).left == r.left - 100, String::new()); go((500, 300), (505, 300)); click(Control::Close, true); ms(300); }

        // Crashes.
        let t = Instant::now(); _ = app.kill(); _ = app.wait(); while hidden() && t.elapsed().as_secs() < 5 { ms(5); }
        check("icons come back after a crash", !hidden(), format!("{:?}", t.elapsed())); ms(500); shot("19-crashed");
        app = start(); check("starts again after a crash", hidden(), String::new());
        _ = Command::new("taskkill").args(["/F", "/IM", "explorer.exe"]).status(); ms(1500); if FindWindowW(w!("Progman"), None).is_err() { _ = Command::new("explorer.exe").spawn(); }
        let t = Instant::now(); while find_list().is_none() && t.elapsed().as_secs() < 20 { ms(50); } let shown = !hidden(); while !hidden() && t.elapsed().as_secs() < 30 { ms(50); }
        check("recovers after a crash of Explorer", hidden() && matches!(app.try_wait(), Ok(None)), format!("icons there at first {shown}, taken over after {:?}", t.elapsed())); ms(2000); shot("20-explorer-restarted");
        ms(500); open(); shot("20b-settings-again"); click(Control::DeleteAll, true); ms(700); key(VK_LEFT); key(VK_RETURN); ms(1000); shot("20c-all-deleted"); check("Delete all", load().spaces.is_empty() && hidden(), String::new());
        let t = Instant::now(); _ = PostMessageW(Some(ctl()), WM_CLOSE, WPARAM(0), LPARAM(0)); while !matches!(app.try_wait(), Ok(Some(_))) && t.elapsed().as_secs() < 6 { ms(10); }
        check("exits and shows the icons", !hidden() && matches!(app.try_wait(), Ok(Some(_))), format!("{:?}", t.elapsed())); ms(500); shot("21-exited");
        let left = Command::new("tasklist").args(["/FI", "IMAGENAME eq DeskSpace.exe", "/NH"]).output().unwrap(); println!("   still running: {}", String::from_utf8_lossy(&left.stdout).trim());
        println!("--- log\n{}", std::fs::read_to_string(store.folder.join("diagnostics.log")).unwrap_or_default().lines().filter(|l| !l.starts_with(' ')).collect::<Vec<_>>().join("\n"));
    }
    println!("{} failed", failed.get());
    Ok(())
}
