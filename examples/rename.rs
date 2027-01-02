#[cfg(not(windows))]
fn main() {}
#[cfg(windows)]
#[allow(unused)]
fn main() -> windows::core::Result<()> {
    use deskspace_core::{flow::Flow, geometry::{self, Header}, layout::*, rect::Rect};
    use std::cell::RefCell; use std::collections::HashMap;
    use deskspace_core::settings::{self as st, Control};
    use deskspace_core::shows::{Shows, What};
    use std::{cell::Cell, collections::HashSet, process::Command, thread::sleep, time::{Duration, Instant}};
    use windows::core::*;
    use windows::Win32::Foundation::*;
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::System::Com::*;
    use windows::Win32::System::ProcessStatus::*;
    use windows::Win32::System::Threading::*;
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    use windows::Win32::UI::WindowsAndMessaging::*;
    // watchdog
    std::thread::spawn(|| { std::thread::sleep(std::time::Duration::from_secs(900)); println!("TIMED OUT"); _ = std::process::Command::new("powershell").args(["-NoProfile", "-File", "shot.ps1", "zz-timeout"]).status(); std::process::exit(9); });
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
        let center = |c: Control, containers: bool| { let r = rect(window().unwrap()); let p = st::Settings::new(st::State { any_spaces: true, startup: Some(true), ..Default::default() }); let k = (r.right - r.left) as f64 / p.width(); let a = p.area(c); (r.left + ((a.x + a.w / 2.0) * k) as i32, r.top + ((a.y + a.h / 2.0) * k) as i32) };
        let click = |c: Control, containers: bool| { let p = center(c, containers); _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(60); mouse(MOUSEEVENTF_LEFTDOWN); ms(30); mouse(MOUSEEVENTF_LEFTUP); ms(60); };
        let theme = |light: &str| { _ = Command::new("reg").args(["add", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "/v", "AppsUseLightTheme", "/t", "REG_DWORD", "/d", light, "/f"]).status(); };
        let store = Store::new(std::path::PathBuf::from(std::env::var("LOCALAPPDATA").unwrap()).join("DeskSpace").join("Native"));
        let hold = |k: VIRTUAL_KEY, on: bool| { SendInput(&[INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, dwFlags: if on { KEYBD_EVENT_FLAGS(0) } else { KEYEVENTF_KEYUP }, ..Default::default() } } }], size_of::<INPUT>() as i32); ms(30); };
        let away = || { _ = SetCursorPos(900, 560); mouse(MOUSEEVENTF_MOVE); ms(350); };
        let clk = |p: (i32, i32), keys: &[VIRTUAL_KEY]| { _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(60); keys.iter().for_each(|k| hold(*k, true)); mouse(MOUSEEVENTF_LEFTDOWN); ms(30); mouse(MOUSEEVENTF_LEFTUP); keys.iter().for_each(|k| hold(*k, false)); ms(60); away(); };

        let load = || store.load().0;
        let sp = SendMessageW(find_list().unwrap().1, 0x1033, None, None).0; let cell = ((sp & 0xffff) as i32, (sp >> 16) as i32); println!("   cell {cell:?}");
        let k = windows::Win32::UI::HiDpi::GetDpiForWindow(find_list().unwrap().1) as f64 / 96.0;
        let short = |n: &str| n.rsplit('\\').next().unwrap().replace(".txt", "").replace("probe", "p");
        let shown = |i: &str| std::path::Path::new(i).exists() || i.starts_with("::") || !i.starts_with(&desk);
        let scroll: RefCell<HashMap<usize, i32>> = RefCell::default();
        let flow = |s: usize| { let l = load(); let b = l.spaces[s].bounds; let n = l.spaces[s].items.iter().filter(|i| shown(i)).count(); Flow::below(&Header::SPACE, ((b.w * k).round() as i32, (b.h * k).round() as i32), k, if l.spaces[s].list { (0, deskspace_core::flow::list_row(l.spaces[s].appearance.icon_size, k)) } else { cell }, l.spaces[s].list, n, scroll.borrow().get(&s).copied().unwrap_or(0)) };
        let org = |s: usize| { let b = load().spaces[s].bounds; ((b.x * k).round() as i32, (b.y * k).round() as i32) };
        let place = |s: usize, i: usize| { let (f, o) = (flow(s), org(s)); let r = f.rect(i); (o.0 + r.x + if f.list { 40 } else { r.w / 2 }, o.1 + r.y + if f.list { r.h / 2 } else { 28 }) };
        let order = |s: usize| load().spaces[s].items.iter().map(|n| short(n)).collect::<Vec<_>>().join(" ");
        let at = |n: &str| -> (i32, i32) { let l = load(); for (s, sp) in l.spaces.iter().enumerate() { if let Some(i) = sp.items.iter().filter(|i| shown(i)).position(|i| short(i) == n) { return place(s, i); } } l.loose.iter().find(|i| short(&i.name) == n).map(|i| ((i.x * k) as i32 + cell.0 / 2, (i.y * k) as i32 + 28)).unwrap_or((900, 700)) };
        let is_loose = |n: &str| load().loose.iter().any(|l| short(&l.name) == n);
        let dots = |s: usize| { let bo = load().spaces[s].bounds; let a = geometry::menu_area(&Header::SPACE, bo.w, bo.h).unwrap(); (((bo.x + a.x + a.w / 2.0) * k) as i32, ((bo.y + a.y + a.h / 2.0) * k) as i32) };
        let drag = |a: (i32, i32), b: (i32, i32)| { clk((900, 560), &[]); down(a); go(a, b); ms(120); up(); away(); };
        let wheel = |p: (i32, i32), d: i32| { _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(80); SendInput(&[INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: MOUSEEVENTF_WHEEL, mouseData: d as u32, ..Default::default() } } }], size_of::<INPUT>() as i32); ms(250); };
        let renaming = || find_list().is_some_and(|l| FindWindowExW(Some(l.1), None, w!("Edit"), None).is_ok_and(|e| IsWindowVisible(e).as_bool()));
        let is = |t: &str, got: String, want: &str| check(t, got == want, format!("{got} / {want}"));
        let exists = |n: &str| std::path::Path::new(&format!("{desk}{n}")).exists();
        let cpu = |app: &std::process::Child| { let p = OpenProcess(PROCESS_QUERY_INFORMATION, false, app.id()).unwrap(); let mut t = [FILETIME::default(); 4]; let [a, b, kk, u] = &mut t; _ = GetProcessTimes(p, a, b, kk, u); _ = CloseHandle(p); (t[2].dwLowDateTime + t[3].dwLowDateTime) as f64 / 1e4 };
        
        let boot = || { let t = Instant::now(); let a = Command::new(exe0).spawn().unwrap(); while !hidden() && t.elapsed().as_secs() < 12 { ms(5); } ms(2000); a };
        let stop = |app: &mut std::process::Child| { _ = PostMessageW(FindWindowW(w!("DeskSpaceController"), None).ok(), WM_CLOSE, WPARAM(0), LPARAM(0)); let t = Instant::now(); while app.try_wait().ok().flatten().is_none() && t.elapsed().as_secs() < 8 { ms(20); } check("exits", app.try_wait().ok().flatten().is_some() && !hidden(), String::new()); };
        let focus = |t: &str| { let f = GetForegroundWindow(); let th = GetWindowThreadProcessId(f, None); let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() }; let r = GetGUIThreadInfo(th, &mut g); println!("   focus {t}: front {} focus {} ok {}", class(f), class(g.hwndFocus), r.is_ok()); };
        let part = std::env::var("PART").unwrap_or_default(); let full = |n: &str| format!("{desk}probe{n}.txt");
        let seed = || Layout { containers: true, spaces: vec![Space { name: "Work".into(), bounds: Area::new(420.0, 60.0, 260.0, 250.0), items: ["5", "4", "1", "2", "3", "6", "7"].map(full).to_vec(), gathered: true, ..Default::default() }, Space { name: "Plain".into(), bounds: Area::new(420.0, 420.0, 260.0, 150.0), gathered: true, ..Default::default() }], ..Default::default() };
        let mid = (550, 260); let o = (420, 60);
        let items = || load().loose.iter().filter(|l| l.x >= 0.0).map(|l| Area::new(l.x + 2.0 / k, l.y + 2.0 / k, (cell.0 - 4) as f64 / k, (cell.1 - 4) as f64 / k)).collect::<Vec<_>>();
        let clear = || { let l = load(); let b: Vec<_> = l.spaces.iter().map(|s| s.bounds).collect(); !b.iter().any(|b| items().iter().any(|i| i.intersects(b))) && !b[0].intersects(&b[1]) };


        println!("   double click {} ms", GetDoubleClickTime());
        std::fs::create_dir_all("C:\\other").unwrap(); std::fs::write("C:\\other\\outer.txt", "x").unwrap();
        let box_ = || renaming() || FindWindowW(w!("DeskSpaceRename"), None).is_ok_and(|h| IsWindowVisible(h).as_bool());
        let free = (900, 620);
        let tap = |p: (i32, i32), held: u64, by: i32| { _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(80); mouse(MOUSEEVENTF_LEFTDOWN); ms(held); if by != 0 { _ = SetCursorPos(p.0 + by, p.1); mouse(MOUSEEVENTF_MOVE); ms(20); } mouse(MOUSEEVENTF_LEFTUP); };
        let soon = |t: u64| -> String { let s = Instant::now(); while !box_() && s.elapsed().as_millis() < t as u128 { ms(5); } if box_() { format!("RENAME after {}0 ms", s.elapsed().as_millis() / 10) } else { "no".into() } };
        let closing = || { if box_() { key(VK_ESCAPE); ms(400); } };
        // pic, name, beside the name, the name of the next one below
        let all = |how: &str, pic: (i32, i32), name: (i32, i32), side: (i32, i32), below: (i32, i32)| {
            let run = |t: &str, f: &dyn Fn()| { closing(); tap(free, 30, 0); ms(900); f(); let r = soon(2000); println!("RESULT {how} | {t} | {r}"); if t == "name, name" || t == "name, picture" { shot(&format!("{}-{}", how.replace(' ', "_"), t.replace(", ", "_"))); } closing(); };
            run("name, name", &|| { tap(name, 30, 0); ms(1000); tap(name, 30, 0); });
            run("picture, name", &|| { tap(pic, 30, 0); ms(1000); tap(name, 30, 0); });
            run("name, picture", &|| { tap(name, 30, 0); ms(1000); tap(pic, 30, 0); });
            run("picture, picture", &|| { tap(pic, 30, 0); ms(1000); tap(pic, 30, 0); });
            run("name, beside it", &|| { tap(name, 30, 0); ms(1000); tap(side, 30, 0); });
            run("name, name after 600 ms", &|| { tap(name, 30, 0); ms(520); tap(name, 30, 0); });
            run("name, name after 5 s", &|| { tap(name, 30, 0); ms(5000); tap(name, 30, 0); });
            run("name, name, pointer leaves", &|| { tap(name, 30, 0); ms(1000); tap(name, 30, 0); ms(60); _ = SetCursorPos(name.0 + 8, name.1 + 200); mouse(MOUSEEVENTF_MOVE); });
            run("name, name held 900 ms", &|| { tap(name, 30, 0); ms(1000); tap(name, 900, 0); });
            run("name, name with 2 px move", &|| { tap(name, 30, 0); ms(1000); tap(name, 60, 2); });
            run("selected with an arrow key, name", &|| { tap(name, 30, 0); ms(700); key(VK_DOWN); ms(700); tap(below, 30, 0); });
            run("all selected, name", &|| { hold(VK_CONTROL, true); key(VK_A); hold(VK_CONTROL, false); ms(700); tap(name, 30, 0); });
            run("all selected, name, name", &|| { hold(VK_CONTROL, true); key(VK_A); hold(VK_CONTROL, false); ms(700); tap(name, 30, 0); ms(1000); tap(name, 30, 0); });
            run("name, Shift+name", &|| { tap(name, 30, 0); ms(1000); hold(VK_SHIFT, true); tap(name, 30, 0); hold(VK_SHIFT, false); });
            run("name, Ctrl+name", &|| { tap(name, 30, 0); ms(1000); hold(VK_CONTROL, true); tap(name, 30, 0); hold(VK_CONTROL, false); });
            run("name, other app in front, name", &|| { tap(name, 30, 0); ms(700); let n = Command::new("charmap.exe").spawn(); ms(2500); let f = GetForegroundWindow(); println!("   in front: {}", class(f)); _ = SetWindowPos(f, None, 620, 300, 0, 0, SWP_NOSIZE | SWP_NOZORDER); ms(300); tap(name, 30, 0); let r = soon(1500); println!("   at that click: {r}"); _ = n.map(|mut c| c.kill()); });
            run("name, other app in front, name, name", &|| { tap(name, 30, 0); ms(700); let n = Command::new("charmap.exe").spawn(); ms(2500); _ = SetWindowPos(GetForegroundWindow(), None, 620, 300, 0, 0, SWP_NOSIZE | SWP_NOZORDER); ms(300); tap(name, 30, 0); ms(1000); closing(); tap(name, 30, 0); let r = soon(1500); println!("   at that click: {r}"); _ = n.map(|mut c| c.kill()); });
            run("name, name, Esc, name", &|| { tap(name, 30, 0); ms(1000); tap(name, 30, 0); soon(1500); closing(); ms(900); tap(name, 30, 0); });
            run("name, name, key", &|| { tap(name, 30, 0); ms(1000); tap(name, 30, 0); ms(100); key(VK_SHIFT); });
            run("name, name, click elsewhere", &|| { tap(name, 30, 0); ms(1000); tap(name, 30, 0); ms(150); tap(free, 30, 0); });
            run("name, name, Enter, name", &|| { tap(name, 30, 0); ms(1000); tap(name, 30, 0); soon(1500); key(VK_RETURN); ms(900); tap(name, 30, 0); });
            run("name, name, arrow key", &|| { tap(name, 30, 0); ms(1000); tap(name, 30, 0); ms(100); key(VK_DOWN); });
            run("name, double click", &|| { tap(name, 30, 0); ms(1000); let b = tops(); tap(name, 20, 0); mouse(MOUSEEVENTF_LEFTDOWN); ms(20); mouse(MOUSEEVENTF_LEFTUP); let r = soon(2500); println!("   at that click: {r}, opened {:?}", tops().difference(&b).map(|h| class(HWND(*h as _))).collect::<Vec<_>>()); _ = Command::new("taskkill").args(["/F", "/IM", "notepad.exe"]).output(); ms(500); });
            run("F2", &|| { tap(name, 30, 0); ms(700); key(VK_F2); });
        };
        let n = |x: i32| x;
        _ = std::fs::remove_dir_all(std::path::PathBuf::from(std::env::var("LOCALAPPDATA").unwrap()).join("DeskSpace"));
        // Where the items are.
        let mut app = boot(); ms(1500); tap(free, 30, 0); shot("a-start"); let l = load(); println!("   {:?}", l.loose.iter().map(|i| (short(&i.name), i.x, i.y)).collect::<Vec<_>>());
        let spot = |s: &str| { let i = l.loose.iter().find(|i| short(&i.name) == s).unwrap_or_else(|| panic!("no {s}")); ((i.x * k) as i32, (i.y * k) as i32) };
        let (c1, c2) = (spot("p2"), spot("p3"));
        let parts = |c: (i32, i32)| ((c.0 + cell.0 / 2, c.1 + 26), (c.0 + cell.0 / 2, c.1 + 64), (c.0 + 5, c.1 + 64));
        let (a, b) = (parts(c1), parts(c2));
        stop(&mut app); ms(2500);
        if part == "1" { all("windows", a.0, a.1, a.2, b.1); }
        if part == "2" { let mut app = boot(); ms(1500); all("loose", a.0, a.1, a.2, b.1); stop(&mut app); ms(1500); }
        for list in [false, true] {
            if !(if list { ["5", "6"] } else { ["3", "4"] }).contains(&&*part) { continue; }
            let mut l = seed(); l.spaces = vec![Space { name: "Work".into(), bounds: Area::new(420.0, 60.0, 260.0, 330.0), list, items: [full("5"), full("4"), "C:\\other\\outer.txt".into(), full("1"), full("6"), full("7"), full("8")].to_vec(), gathered: true, ..Default::default() }]; store.save(&l).unwrap();
            let mut app = boot(); ms(1500); shot(&format!("space-{list}"));
            for (t, i) in [("item", 0), ("outside file", 2)] {
                if (i == 0) != ["3", "5"].contains(&&*part) { continue; }
                let (f, o) = (flow(0), org(0)); let cols = (0..7).filter(|&j| f.rect(j).y == f.rect(0).y).count();
                let at = |j: usize| { let r = f.rect(j); let c = (o.0 + r.x, o.1 + r.y); if list { ((c.0 + 14, c.1 + r.h / 2), (c.0 + 48, c.1 + r.h / 2), (c.0 + r.w - 8, c.1 + r.h / 2)) } else { parts(c) } };
                let (a, b) = (at(i), at(i + cols)); all(&format!("{} {t}", if list { "list" } else { "icons" }), a.0, a.1, a.2, b.1);
            }
            stop(&mut app); ms(1500);
        }
        println!("failed {}", failed.get());
    }
    Ok(())
}
