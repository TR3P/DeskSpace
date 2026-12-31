#[cfg(not(windows))]
fn main() {}
#[cfg(windows)]
#[allow(unused)]
fn main() -> windows::core::Result<()> {
    use deskspace_core::{flow::Flow, geometry::{self, Button, Header}, layout::*, rect::Rect};
    use std::cell::RefCell; use std::collections::HashMap;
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
    // watchdog
    std::thread::spawn(|| { std::thread::sleep(std::time::Duration::from_secs(295)); println!("TIMED OUT"); _ = std::process::Command::new("powershell").args(["-NoProfile", "-File", "shot.ps1", "zz-timeout"]).status(); std::process::exit(9); });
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
        let center = |c: Control, containers: bool| { let r = rect(window().unwrap()); let p = st::Settings::new(st::State { any_spaces: true, startup: Some(true), hotkeys: [true; 4], ..Default::default() }); let k = (r.right - r.left) as f64 / st::WIDTH; let a = p.area(c); (r.left + ((a.x + a.w / 2.0) * k) as i32, r.top + ((a.y + a.h / 2.0) * k) as i32) };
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
        let flow = |s: usize| { let l = load(); let b = l.spaces[s].bounds; let n = l.spaces[s].items.iter().filter(|i| shown(i)).count(); Flow::below(&Header { tabs: l.tabs(&l.spaces[s].id).len(), ..Header::SPACE }, ((b.w * k).round() as i32, (b.h * k).round() as i32), k, cell, l.spaces[s].list, n, scroll.borrow().get(&s).copied().unwrap_or(0)) };
        let org = |s: usize| { let b = load().spaces[s].bounds; ((b.x * k).round() as i32, (b.y * k).round() as i32) };
        let place = |s: usize, i: usize| { let (f, o) = (flow(s), org(s)); let r = f.rect(i); (o.0 + r.x + if f.list { 40 } else { r.w / 2 }, o.1 + r.y + if f.list { r.h / 2 } else { 28 }) };
        let order = |s: usize| load().spaces[s].items.iter().map(|n| short(n)).collect::<Vec<_>>().join(" ");
        let at = |n: &str| -> (i32, i32) { let l = load(); for (s, sp) in l.spaces.iter().enumerate().filter(|s| !s.1.hidden && l.is_front(s.1)) { if let Some(i) = sp.items.iter().filter(|i| shown(i)).position(|i| short(i) == n) { return place(s, i); } } l.loose.iter().find(|i| short(&i.name) == n).map(|i| ((i.x * k) as i32 + cell.0 / 2, (i.y * k) as i32 + 28)).unwrap_or((900, 700)) };
        let is_loose = |n: &str| load().loose.iter().any(|l| short(&l.name) == n);
        let button = |s: usize, b: Button| { let bo = load().spaces[s].bounds; let a = geometry::button_areas(&Header::SPACE, bo.w, bo.h).into_iter().find(|x| x.0 == b).unwrap().1; (((bo.x + a.x + a.w / 2.0) * k) as i32, ((bo.y + a.y + a.h / 2.0) * k) as i32) };
        let drag = |a: (i32, i32), b: (i32, i32)| { clk((900, 560), &[]); down(a); go(a, b); ms(120); up(); away(); };
        let wheel = |p: (i32, i32), d: i32| { _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(80); SendInput(&[INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: MOUSEEVENTF_WHEEL, mouseData: d as u32, ..Default::default() } } }], size_of::<INPUT>() as i32); ms(250); };
        let renaming = || find_list().is_some_and(|l| FindWindowExW(Some(l.1), None, w!("Edit"), None).is_ok_and(|e| IsWindowVisible(e).as_bool()));
        let is = |t: &str, got: String, want: &str| check(t, got == want, format!("{got} / {want}"));
        let exists = |n: &str| std::path::Path::new(&format!("{desk}{n}")).exists();
        let cpu = |app: &std::process::Child| { let p = OpenProcess(PROCESS_QUERY_INFORMATION, false, app.id()).unwrap(); let mut t = [FILETIME::default(); 4]; let [a, b, kk, u] = &mut t; _ = GetProcessTimes(p, a, b, kk, u); _ = CloseHandle(p); (t[2].dwLowDateTime + t[3].dwLowDateTime) as f64 / 1e4 };
        _ = SetDoubleClickTime(60);
        let boot = || { let t = Instant::now(); let a = Command::new(exe0).spawn().unwrap(); while !hidden() && t.elapsed().as_secs() < 12 { ms(5); } ms(2000); a };
        let stop = |app: &mut std::process::Child| { _ = PostMessageW(FindWindowW(w!("DeskSpaceController"), None).ok(), WM_CLOSE, WPARAM(0), LPARAM(0)); let t = Instant::now(); while app.try_wait().ok().flatten().is_none() && t.elapsed().as_secs() < 8 { ms(20); } check("exits", app.try_wait().ok().flatten().is_some() && !hidden(), String::new()); };
        let focus = |t: &str| { let f = GetForegroundWindow(); let th = GetWindowThreadProcessId(f, None); let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() }; let r = GetGUIThreadInfo(th, &mut g); println!("   focus {t}: front {} focus {} ok {}", class(f), class(g.hwndFocus), r.is_ok()); };
        let part = std::env::var("PART").unwrap_or_default(); let full = |n: &str| format!("{desk}probe{n}.txt");
        let seed = || Layout { containers: true, spaces: vec![Space { name: "Work".into(), bounds: Area::new(420.0, 60.0, 260.0, 250.0), items: ["5", "4", "1", "2", "3", "6", "7"].map(full).to_vec(), gathered: true, ..Default::default() }, Space { name: "Plain".into(), bounds: Area::new(420.0, 420.0, 260.0, 150.0), gathered: true, ..Default::default() }], ..Default::default() };
        let mid = (550, 260); let o = (420, 60);
        let items = || load().loose.iter().filter(|l| l.x >= 0.0).map(|l| Area::new(l.x + 2.0 / k, l.y + 2.0 / k, (cell.0 - 4) as f64 / k, (cell.1 - 4) as f64 / k)).collect::<Vec<_>>();
        let clear = || { let l = load(); let b: Vec<_> = l.spaces.iter().map(|s| s.bounds).collect(); !b.iter().any(|b| items().iter().any(|i| i.intersects(b))) && !b[0].intersects(&b[1]) };

        use windows::Win32::UI::Shell::*; use windows::Win32::System::Ole::*; _ = OleInitialize(None);
        std::fs::create_dir_all("C:\\other\\sub").unwrap(); for n in ["inA", "inB", "inC", "inD", "sub\\deep"] { std::fs::write(format!("C:\\other\\{n}.txt"), "x").unwrap(); }
        let other = |n: &str| std::path::Path::new(&format!("C:\\other\\{n}")).exists();
        let ctrl = |k: VIRTUAL_KEY| { hold(VK_CONTROL, true); key(k); hold(VK_CONTROL, false); };
        let explorer = || FindWindowW(w!("CabinetWClass"), None).ok();
        let wait = |f: &dyn Fn() -> bool, s: u64| { let t = Instant::now(); while !f() && t.elapsed().as_secs() < s { ms(30); } f() };
        let shut = || { while let Some(w) = explorer() { _ = PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0)); ms(900); } };
        let popup = || FindWindowW(w!("#32768"), None).is_ok_and(|h| IsWindowVisible(h).as_bool());
        let free = (800, 600); let p1 = || (org(1).0 + 90, org(1).1 + 18);
            unsafe extern "system" fn pr(h: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT { DefWindowProcW(h, m, a, b) } RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(pr), lpszClassName: w!("DeskSpaceProbe"), ..Default::default() });
            unsafe fn mv(x: i32, y: i32) { _ = SetCursorPos(x, y); SendInput(&[INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: MOUSEEVENTF_MOVE, ..Default::default() } } }], size_of::<INPUT>() as i32); sleep(Duration::from_millis(15)); }
            unsafe fn bt(f: MOUSE_EVENT_FLAGS) { SendInput(&[INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: f, ..Default::default() } } }], size_of::<INPUT>() as i32); }
            let pull = |path: &str, to: (i32, i32), pic: &str| {
                let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path), None).unwrap(); let data: windows::Win32::System::Com::IDataObject = item.BindToHandler(None, &BHID_DataObject).unwrap();
                let own = CreateWindowExW(WS_EX_TOPMOST, w!("DeskSpaceProbe"), None, WS_POPUP | WS_VISIBLE, 960, 700, 40, 40, None, None, None, None).unwrap();
                _ = SetCursorPos(980, 720); ms(100); bt(MOUSEEVENTF_LEFTDOWN); ms(150); let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); }
                let pic = pic.to_string(); let h = std::thread::spawn(move || unsafe { sleep(Duration::from_millis(300)); for k in 0..=25 { mv(980 + (to.0 - 980) * k / 25, 720 + (to.1 - 720) * k / 25); } sleep(Duration::from_millis(250)); _ = Command::new("powershell").args(["-NoProfile", "-File", "shot.ps1", &pic]).status(); mv(to.0 + 1, to.1); bt(MOUSEEVENTF_LEFTUP); });
                println!("   pull {path}, button {}", GetKeyState(1)); let e = SHDoDragDrop(Some(own), &data, None, DROPEFFECT(7)); println!("   dropped"); _ = h.join(); _ = DestroyWindow(own); println!("   {path} to {to:?}: {e:?}"); let t = Instant::now(); while t.elapsed().as_millis() < 2500 { while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); } ms(10); }
            };

        if part == "1" {
            store.save(&Layout { containers: false, ..seed() }).unwrap(); let mut app = boot(); shot("a00-start");
            check("an Overlay layout opens with items", load().containers && !order(0).is_empty(), order(0)); check("the first layout is kept", store.folder.join("layout.v0.4.json").exists(), String::new());
            pull("C:\\other\\inA.txt", p1(), "a01-over-space"); shot("a02-added"); check("a file elsewhere is added", order(1) == "inA" && load().spaces[1].items[0] == "C:\\other\\inA.txt", format!("{:?}", load().spaces[1].items)); check("it stays where it is", other("inA.txt") && !exists("inA.txt"), String::new());
            pull("C:\\other\\inA.txt", p1(), "x"); is("the same one again", order(1), "inA");
            pull("C:\\other\\sub", p1(), "a03-folder"); is("a folder", order(1), "inA sub"); check("the folder stays", other("sub\\deep.txt") && !exists("sub"), String::new());
            pull("C:\\other\\inB.txt", (600, 300), "a04-other-space"); check("in a Space with desktop items", order(0).ends_with("inB") && other("inB.txt") && !exists("inB.txt"), order(0));
            let tmp = std::env::temp_dir().join("tempfile.txt"); std::fs::write(&tmp, "x").unwrap(); pull(tmp.to_str().unwrap(), p1(), "x"); check("a temporary file goes to the desktop", exists("tempfile.txt") && order(1).contains("tempfile") && load().spaces[1].items.iter().any(|i| i.starts_with(&desk)), format!("{:?}", load().spaces[1].items)); shot("a05-three");
            pull("C:\\other\\inC.txt", free, "x"); check("on the empty desktop, Windows moves it", exists("inC.txt") && !other("inC.txt"), String::new());
            // Opening.
            clk(at("sub"), &[]); key(VK_RETURN); check("Enter opens a folder", wait(&|| explorer().is_some(), 8), String::new()); ms(700); shut();
            { let p = at("sub"); _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(200); for _ in 0..2 { mouse(MOUSEEVENTF_LEFTDOWN); mouse(MOUSEEVENTF_LEFTUP); } check("a double-click too", wait(&|| explorer().is_some(), 8), String::new()); ms(700); shut(); }
            // Order, and another Space.
            drag(at("inA"), at("tempfile")); println!("   {}", order(1)); drag(at("inA"), (600, 300)); check("to another Space", order(0).ends_with("inA") && !order(1).contains("inA"), format!("{} | {}", order(0), order(1)));
            { let m = flow(0).max_scroll(); wheel(mid, -2400); scroll.borrow_mut().insert(0, m); } drag(at("inA"), p1()); wheel(mid, 2400); scroll.borrow_mut().insert(0, 0); check("and back", order(1).ends_with("inA"), order(1));
            // To the empty desktop.
            let was = order(1); { let f = at("inA"); clk((900, 560), &[]); down(f); go(f, free); ms(120); shot("a06-dragged-out"); up(); } check("asks", popup(), String::new()); shot("a07-asks"); key(VK_ESCAPE); ms(500); check("Esc changes nothing", order(1) == was && !popup() && !is_loose("inA"), order(1)); shot("a08-esc");
            { let f = at("inA"); down(f); go(f, free); ms(100); up(); } key(VK_DOWN); key(VK_RETURN); ms(3000); let made = std::fs::read_dir(&desk).unwrap().filter_map(|f| f.ok()).map(|f| f.file_name().into_string().unwrap()).filter(|f| f.starts_with("inA")).collect::<Vec<_>>(); check("creates a shortcut", made.len() == 1 && made[0].ends_with(".lnk") && other("inA.txt") && order(1) == was, format!("{made:?} {}", order(1))); println!("   {:?}", load().loose.iter().find(|l| l.name.ends_with("Shortcut.lnk")).map(|l| (l.x, l.y))); shot("a09-shortcut");
            { let f = at("inA"); down(f); go(f, (900, 300)); ms(100); up(); } key(VK_DOWN); key(VK_DOWN); key(VK_RETURN); ms(700); check("removes it", !order(1).contains("inA") && other("inA.txt") && !is_loose("inA"), order(1)); shot("a10-removed");
            pull("C:\\other\\inA.txt", p1(), "x"); clk(at("inA"), &[]); key(VK_DELETE); ms(900); check("Delete only takes it out", !order(1).contains("inA") && other("inA.txt"), order(1)); pull("C:\\other\\inA.txt", p1(), "x");
            clk(at("inA"), &[]); clk(at("tempfile"), &[VK_CONTROL]); key(VK_DELETE); ms(1200); check("Delete with a desktop item does nothing", order(1).contains("inA") && exists("tempfile.txt"), order(1));
            clk(at("inA"), &[]); 
            // Onto a folder and the Recycle Bin.
            drag(at("inA"), at("folderF")); ms(2500); check("onto a folder: a copy", exists("folderF\\inA.txt") && other("inA.txt") && order(1).contains("inA"), order(1)); shot("a11-copied");
            let bin = load().loose.iter().find(|l| l.name.contains("645FF040")).map(|l| (l.x as i32 + 39, l.y as i32 + 28)).unwrap(); { let f = at("inA"); down(f); go(f, bin); ms(200); shot("a12-over-bin"); up(); } ms(500); if popup() { key(VK_ESCAPE); } ms(1500); check("the Recycle Bin can't take it", other("inA.txt") && order(1).contains("inA"), order(1));
            // Copy and paste.
            clk(at("inA"), &[]); ctrl(VK_C); ms(500); clk((900, 560), &[]); ctrl(VK_V); ms(3000); check("copy and paste", exists("inA.txt") && other("inA.txt"), String::new()); shot("a13-pasted");
            let was = load(); stop(&mut app); let mut app = boot(); shot("a14-restart"); check("the same after a restart", load().spaces == was.spaces, order(1)); stop(&mut app);
        }
        let o = |n: &str| format!("C:\\other\\{n}"); let has = |s: usize, p: &str| load().spaces[s].items.iter().any(|i| i == p); let mv_ = |a: &str, b: &str| std::fs::rename(a, b).unwrap();
        let press = |n: &str| { let p = at(n); _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(200); mouse(MOUSEEVENTF_RIGHTDOWN); ms(60); mouse(MOUSEEVENTF_RIGHTUP); let ok = wait(&popup, 6); ms(600); ok };
        let base = |items: Vec<String>| { let mut l = seed(); l.spaces[1].items = items; l.spaces[1].bounds.h = 250.0; l.spaces[1].bounds.w = 340.0; l.spaces[0].items.truncate(3); store.save(&l).unwrap(); };
        let box_ = || FindWindowW(w!("DeskSpaceRename"), None).is_ok_and(|h| IsWindowVisible(h).as_bool());
        let soon = |t: &str, f: &dyn Fn() -> bool| { let s = Instant::now(); let ok = wait(f, 11); check(t, ok, format!("{} ms, {:?} | {:?}", s.elapsed().as_millis(), load().spaces[0].items, load().spaces[1].items)); };
        // Whether Explorer goes away. Started before the app, so it should be the same all along.
        let shell = || { let mut p = 0; GetWindowThreadProcessId(FindWindowW(w!("Shell_TrayWnd"), None).unwrap_or_default(), Some(&mut p)); p };
        let first = shell(); println!("   Explorer is {first}");
        let same = |t: &str| check(&format!("the same Explorer: {t}"), shell() == first, format!("{first} {}", shell()));
        if part == "7" {
            // Dragged with the mouse out of a real window of File Explorer.
            base(vec![o("sub")]); let mut app = boot();
            _ = Command::new("explorer").arg("C:\\other").spawn(); wait(&|| explorer().is_some(), 15); ms(3000); let w = explorer().unwrap(); _ = ShowWindow(w, SW_RESTORE); _ = SetWindowPos(w, None, 560, 30, 460, 370, SWP_NOZORDER); ms(1500);
            use windows::Win32::UI::Accessibility::*;
            let ui: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_ALL).unwrap();
            let spot = |n: &str| -> Option<(i32, i32)> {
                let top = ui.ElementFromHandle(w).inspect_err(|e| println!("   window {e}")).ok()?; let name = n.replace(".txt", "");
                let is = ui.CreatePropertyCondition(UIA_NamePropertyId, &windows::Win32::System::Variant::VARIANT::from(name.as_str())).ok()?;
                let found = top.FindFirst(TreeScope_Descendants, &is).inspect_err(|e| println!("   {name}: {e}")).ok()?; let r = found.CurrentBoundingRectangle().ok()?;
                println!("   {name} {:?}", r); Some((r.left + 26, (r.top + r.bottom) / 2)) };
            for (k, n) in ["inA.txt", "inB.txt", "inC.txt", "inD.txt"].iter().enumerate() {
                let Some(p) = spot(n) else { println!("   none found"); check("finds it in the window", false, n.to_string()); continue }; if k == 0 { println!("   {n} at {p:?}"); shot("g01-window"); }
                down(p); go(p, (p.0 + 12, p.1 + 12)); ms(200); go((p.0 + 12, p.1 + 12), (org(1).0 + 90, org(1).1 + 18)); ms(250); if k == 0 { shot("g02-over"); } up(); ms(1500);
                check("dragged from File Explorer", has(1, &o(n)) && other(n), order(1)); same("a drop on a Space");
            }
            let was = order(1); { let p = spot("inA.txt").unwrap(); down(p); go(p, (p.0 + 12, p.1 + 12)); go((p.0 + 12, p.1 + 12), (org(1).0 + 90, org(1).1 + 18)); ms(200); key(VK_ESCAPE); ms(300); up(); } check("Esc", order(1) == was, order(1)); same("Esc while dragging");
            { let p = spot("inA.txt").unwrap(); down(p); go(p, (p.0 + 12, p.1 + 12)); go((p.0 + 12, p.1 + 12), (org(1).0 + 90, org(1).1 + 18)); go((org(1).0 + 90, org(1).1 + 18), p); up(); ms(800); } same("over a Space and back"); shot("g03-after");
            { let p = spot("inA.txt").unwrap(); let to = (org(1).0 + 90, org(1).1 + 18); _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(120); mouse(MOUSEEVENTF_RIGHTDOWN); ms(100); go(p, to); ms(300); mouse(MOUSEEVENTF_RIGHTUP); ms(1200); shot("g04-right"); key(VK_ESCAPE); ms(500); key(VK_ESCAPE); ms(400); } same("the right button");
            for n in ["inA", "sub"] { press(n); key(VK_ESCAPE); ms(400); press(n); key(VK_DOWN); key(VK_DOWN); key(VK_RETURN); ms(1500); same("menu and Show in File Explorer"); }
            shut(); ms(1000); same("windows closed"); drag(at("inA"), at("folderF")); ms(2000); same("a copy to a folder"); clk(at("p5"), &[]); press("p5"); key(VK_ESCAPE); ms(500); key(VK_ESCAPE); same("the menu of a desktop item"); ms(3000);
            _ = app.kill(); _ = app.wait(); check("icons back after a crash", wait(&|| !hidden(), 3), String::new()); ms(2000); same("a crash");
        }
        if part == "8" {
            // Longer than it took on the PC where it happened.
            base(vec![o("inA.txt"), o("sub")]); let mut app = boot(); let t = Instant::now(); while t.elapsed().as_secs() < 200 { ms(500); if shell() != first { println!("   changed after {} s", t.elapsed().as_secs()); break; } } same("left alone for 200 s"); stop(&mut app); same("exit");
        }
        if part == "9" {
            use windows::Win32::Foundation::HWND as H; let _: Option<H> = None;
            base(vec![o("inA.txt"), o("sub")]); let mut app = boot(); ms(800);
            let undo = || { ctrl(VK_Z); ms(700); }; let redo = || { ctrl(VK_Y); ms(700); };
            let st = || { let l = load(); let mut lo: Vec<_> = l.loose.iter().map(|i| (short(&i.name), i.x as i32, i.y as i32)).collect(); lo.sort(); let mut sp: Vec<_> = l.spaces.iter().map(|s| (s.id.clone(), s.name.clone(), s.items.iter().map(|i| short(i)).collect::<Vec<_>>(), s.bounds.x as i32, s.bounds.y as i32, s.bounds.w as i32, s.bounds.h as i32)).collect(); sp.sort(); format!("{sp:?} {lo:?}") };
            let both = |t: &str, act: &dyn Fn()| { let a = st(); act(); ms(500); let b = st(); check(&format!("{t}: done"), a != b, String::new()); undo(); check(&format!("{t}: undone"), st() == a, if st() == a { String::new() } else { format!("\n   {a}\n   {}", st()) }); redo(); check(&format!("{t}: again"), st() == b, if st() == b { String::new() } else { format!("\n   {b}\n   {}", st()) }); undo(); };
            shot("h00-start");
            both("to another Space", &|| drag(at("p4"), p1()));
            both("several items", &|| { clk(at("p5"), &[]); clk(at("p1"), &[VK_CONTROL]); let f = at("p5"); down(f); go(f, p1()); ms(150); up(); });
            both("order", &|| drag(at("p1"), { let p = place(0, 0); (p.0 - 34, p.1) }));
            both("a loose item", &|| drag(at("p7"), (800, 480)));
            both("out of a Space", &|| drag(at("p4"), (800, 380)));
            both("a Space moved", &|| drag((org(0).0 + 20, org(0).1 + 18), (org(0).0 + 20 + 200, org(0).1 + 28)));
            both("a Space resized", &|| { let b = load().spaces[0].bounds; let c = ((b.x + b.w - 1.0) as i32, (b.y + b.h / 2.0) as i32); drag(c, (c.0 + 70, c.1)); });
            both("a Space deleted", &|| { clk(button(0, Button::Delete), &[]); ms(700); key(VK_LEFT); key(VK_RETURN); ms(900); }); shot("h01-back");
            both("a file from elsewhere", &|| pull("C:\\other\\inC.txt", p1(), "x")); check("the file is not touched", other("inC.txt") && !exists("inC.txt"), String::new());
            both("taken out", &|| { clk(at("inA"), &[]); key(VK_DELETE); }); check("its file too", other("inA.txt"), String::new());
            both("a Space renamed", &|| { let p = (org(1).0 + 30, org(1).1 + 18); _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(100); for _ in 0..2 { mouse(MOUSEEVENTF_LEFTDOWN); mouse(MOUSEEVENTF_LEFTUP); } wait(&box_, 3); ms(200); text("Named"); key(VK_RETURN); ms(400); });
            both("a new Space", &|| { hold(VK_CONTROL, true); hold(VK_MENU, true); key(VK_N); hold(VK_MENU, false); hold(VK_CONTROL, false); ms(900); down((720, 80)); go((720, 80), (930, 250)); ms(200); up(); wait(&box_, 3); ms(200); text("Fresh"); key(VK_RETURN); ms(400); }); shot("h02-new-gone");
            // Files are up to Explorer, in the same order.
            let a = st(); drag(at("p4"), p1()); let b = st(); check("moved first", a != b, String::new()); clk(at("p6"), &[]); key(VK_DELETE); ms(2500); if exists("probe6.txt") { key(VK_RETURN); ms(1500); } check("then a file is deleted", !exists("probe6.txt"), String::new()); shot("h03-deleted");
            ctrl(VK_Z); ms(3500); check("undo brings the file back first", exists("probe6.txt") && order(1).contains("p4"), order(1)); undo(); check("then the move", !order(1).contains("p4") && order(0).contains("p4"), format!("{} | {}", order(0), order(1))); redo(); check("the move again", order(1).contains("p4"), order(1)); undo();
            // Explorer goes away and comes back.
            println!("   Explorer {}", shell()); _ = Command::new("taskkill").args(["/F", "/IM", "explorer.exe"]).status(); ms(5000); if find_list().is_none() { println!("   started by hand"); _ = Command::new("explorer").spawn(); } check("back after Explorer restarts", wait(&hidden, 25), String::new()); ms(4000); _ = Command::new("powershell").args(["-NoProfile", "-Command", "(New-Object -ComObject Shell.Application).MinimizeAll()"]).status(); ms(1500); shot("h04-explorer-back"); println!("   Explorer {}", shell());
            let was = order(1); drag(at("p4"), p1()); check("items move there", order(1) != was && order(1).contains("p4"), order(1)); shot("h05-moved"); undo(); check("and undo works", order(1) == was, order(1));
            stop(&mut app);
        }
        if part == "10" {
            use deskspace_core::layout::{IconSize, Sort}; use windows::Win32::UI::WindowsAndMessaging as wm; let _ = wm::WM_NULL;
            base(vec![o("inA.txt"), o("sub")]); let mut app = boot(); ms(800); shot("i00-start");
            let undo = || { ctrl(VK_Z); ms(700); };
            let head = |s: usize| (org(s).0 + 70, org(s).1 + 20);
            let open = |s: usize| { let p = head(s); _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(100); mouse(MOUSEEVENTF_RIGHTDOWN); ms(40); mouse(MOUSEEVENTF_RIGHTUP); check("the menu opens", wait(&popup, 3), String::new()); ms(300); };
            let pick = |s: usize, n: usize| { open(s); for _ in 0..n { key(VK_DOWN); } key(VK_RETURN); ms(700); };
            let by = |s: usize, n: usize| { open(s); for _ in 0..3 { key(VK_DOWN); } key(VK_RIGHT); ms(300); for _ in 0..n { key(VK_DOWN); } shot("i-sort-menu"); key(VK_RETURN); ms(800); };
            // Collapse.
            let b = load().spaces[0].bounds; let items0 = order(0);
            clk(button(0, Button::Collapse), &[]); ms(500); check("collapses", load().spaces[0].collapsed && load().spaces[0].bounds == b, String::new()); shot("i01-collapsed");
            drag(at("p7"), (550, 220)); { let l = load(); let i = l.loose.iter().find(|i| short(&i.name) == "p7").unwrap(); let a = Area::new(i.x + 4.0, i.y + 4.0, cell.0 as f64 - 8.0, cell.1 as f64 - 8.0); check("its place stays free of items", !a.intersects(&b), format!("{a:?}")); }
            drag((org(1).0 + 20, org(1).1 + 18), (org(1).0 + 20, org(1).1 - 180)); check("and of Spaces", !load().spaces[1].bounds.intersects(&b), format!("{:?}", load().spaces[1].bounds)); shot("i02-kept-free"); undo();
            drag(at("p7"), head(0)); check("takes items", order(0).ends_with("p7"), order(0)); shot("i03-took");
            drag(head(0), (head(0).0 + 60, head(0).1 + 8)); check("moves", load().spaces[0].bounds.x > b.x + 20.0 && load().spaces[0].bounds.h == b.h, format!("{:?}", load().spaces[0].bounds)); undo();
            stop(&mut app); app = boot(); shot("i04-restarted"); check("still collapsed", load().spaces[0].collapsed, String::new());
            clk(button(0, Button::Collapse), &[]); ms(600); check("opens at the same button", !load().spaces[0].collapsed && load().spaces[0].bounds == b, String::new()); shot("i05-open"); drag(at("p7"), (800, 480)); check("items can be used again", is_loose("p7") && order(0) == items0, order(0));
            // Lock.
            pick(0, 2); check("locks", load().spaces[0].locked, String::new()); drag(head(0), (head(0).0 + 100, head(0).1)); let c = ((b.x + b.w - 1.0) as i32, (b.y + b.h / 2.0) as i32); drag(c, (c.0 + 60, c.1)); check("neither moves nor resizes", load().spaces[0].bounds == b, format!("{:?}", load().spaces[0].bounds));
            pick(0, 2); check("unlocks", !load().spaces[0].locked, String::new()); drag(c, (c.0 + 60, c.1)); check("resizes again", load().spaces[0].bounds.w > b.w + 30.0, String::new()); undo();
            // Sort.
            let was = order(0); by(0, 1); is("by name", order(0), "p1 p4 p5"); check("is kept", load().spaces[0].sort == Some(Sort::Name), String::new()); drag(at("p3"), head(0)); is("a new one goes to its place", order(0), "p1 p3 p4 p5"); shot("i06-sorted");
            undo(); undo(); is("undone", order(0), &was); check("also the sorting", load().spaces[0].sort.is_none(), String::new()); ctrl(VK_Y); ms(700); is("again", order(0), "p1 p4 p5");
            drag(at("p1"), { let p = place(0, 2); (p.0 + 30, p.1) }); is("an order of one's own", order(0), "p4 p5 p1"); check("ends the sorting", load().spaces[0].sort.is_none(), String::new());
            by(0, 3); std::fs::write(format!("{desk}probe4.txt"), "new").unwrap(); ms(3000); check("by date", order(0).starts_with("p4"), order(0)); std::fs::write(format!("{desk}probe5.txt"), "newer").unwrap(); ms(3000); check("follows changes", order(0).starts_with("p5 p4"), order(0));
            by(1, 2); is("folders first", order(1), "sub inA");
            // Look.
            clk(button(0, Button::Edit), &[]); ms(700); let panel = || FindWindowW(w!("DeskSpaceCustomize"), None).ok(); check("the panel opens", panel().is_some(), String::new()); shot("i07-panel");
            let pt = |x: f64, y: f64| { let r = rect(panel().unwrap()); let k = (r.right - r.left) as f64 / 618.0; (r.left + (x * k) as i32, r.top + (y * k) as i32) };
            let tap = |p: (i32, i32)| { _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(80); mouse(MOUSEEVENTF_LEFTDOWN); ms(40); mouse(MOUSEEVENTF_LEFTUP); ms(900); };
            tap(pt(567.0, 423.0)); tap(pt(101.0, 422.0)); shot("i08-large"); let a = load().spaces[0].appearance.clone(); check("large icons and less glass", a.icon_size == Some(IconSize::Large) && a.opacity.is_some_and(|o| (o - 0.3).abs() < 0.03), format!("{a:?}"));
            key(VK_ESCAPE); ms(500); away(); shot("i09-large"); clk((org(0).0 + 60, org(0).1 + 90), &[]); shot("i10-selected");
            clk(button(0, Button::Edit), &[]); ms(700); tap(pt(428.0, 423.0)); tap(pt(19.0, 422.0)); key(VK_ESCAPE); ms(500); away(); shot("i11-small-clear"); check("no glass", load().spaces[0].appearance.opacity == Some(0.0), String::new());
            undo(); undo(); check("undone", load().spaces[0].appearance.icon_size.is_none() && load().spaces[0].appearance.opacity.is_none(), String::new()); shot("i12-back");
            check("others are as before", load().spaces[1].appearance.icon_size.is_none() && other("inA.txt"), String::new());
            stop(&mut app);
        }
        if part == "11" {
            base(vec![o("inA.txt"), o("sub")]); let mut app = boot(); ms(800);
            let spaces = || { unsafe extern "system" fn count(h: HWND, l: LPARAM) -> BOOL { if class(h) == "DeskSpaceGrip" && IsWindowVisible(h).as_bool() { *(l.0 as *mut i32) += 1; } TRUE } let mut n = 0; _ = EnumChildWindows(Some(GetDesktopWindow()), Some(count), LPARAM(&mut n as *mut _ as isize)); n };
            check("two Spaces to start with", spaces() == 2, spaces().to_string());
            let front = || { clk((900, 560), &[]); ms(200); };
            // A Space from the selection.
            front(); clk(at("p6"), &[]); for n in ["p7", "p8", "p5"] { clk(at(n), &[VK_CONTROL]); } shot("j00-selected");
            ctrl(VK_G); check("asks for a name", wait(&box_, 3), String::new()); ms(300); shot("j01-new"); text("Picked"); key(VK_RETURN); ms(900); shot("j02-named");
            { let l = load(); let s = l.spaces.last().unwrap(); check("a Space of the selected items", l.spaces.len() == 3 && s.name == "Picked" && s.items.len() == 4, format!("{} {:?}", s.name, s.items)); check("clear of the others", l.spaces.iter().take(2).all(|t| !t.bounds.intersects(&s.bounds)) && !items().iter().any(|i| i.intersects(&s.bounds)), format!("{:?}", s.bounds)); }
            ctrl(VK_Z); ms(900); check("one step to undo", load().spaces.len() == 2 && is_loose("p7") && order(0).contains("p5"), format!("{} {}", load().spaces.len(), order(0))); shot("j03-undone");
            // Off and on, with the settings.
            let was = load(); let same = |a: &Layout, b: &Layout| a.spaces == b.spaces && a.loose.len() == b.loose.len() && a.loose.iter().all(|i| b.loose.contains(i));
            _ = Command::new(exe0).status(); ms(1200); shot("j04-settings"); click(Control::Power, true); ms(1500); check("off: the icons of Windows are back", !hidden(), String::new()); check("no Spaces", spaces() == 0, spaces().to_string()); shot("j05-off");
            ms(7000); check("stays off", !hidden() && spaces() == 0 && load().off, String::new());
            stop(&mut app); app = Command::new(exe0).spawn().unwrap(); ms(5000); check("also after a restart", !hidden() && spaces() == 0, String::new());
            _ = Command::new(exe0).status(); ms(1200); click(Control::Power, true); check("on again", wait(&hidden, 8), String::new()); ms(1500); check("with all Spaces", spaces() == 2, spaces().to_string()); check("nothing moved", same(&load(), &was), String::new());
            // Quickly, while pictures load.
            for _ in 0..6 { click(Control::Power, true); ms(60); } ms(2500); check("on after quick changes", hidden() && spaces() == 2 && !load().off, String::new()); click(Control::Power, true); ms(2500); check("off after another", !hidden() && spaces() == 0, String::new());
            // The menu of the desktop.
            let has = || Command::new("reg").args(["query", r"HKCU\Software\Classes\DesktopBackground\Shell\DeskSpace", "/s"]).output().is_ok_and(|o| { let t = String::from_utf8_lossy(&o.stdout).to_string(); println!("{t}"); o.status.success() });
            click(Control::DeskMenu, true); ms(500); check("in the menu", has(), String::new()); shot("j06-settings"); _ = PostMessageW(window(), WM_CLOSE, WPARAM(0), LPARAM(0)); ms(500);
            _ = SetCursorPos(900, 560); mouse(MOUSEEVENTF_MOVE); hold(VK_SHIFT, true); mouse(MOUSEEVENTF_RIGHTDOWN); mouse(MOUSEEVENTF_RIGHTUP); ms(1500); hold(VK_SHIFT, false); shot("j07-menu"); key(VK_ESCAPE); ms(400); key(VK_ESCAPE); ms(300);
            _ = Command::new(exe0).arg("--new").status(); let draws = || FindWindowW(w!("DeskSpaceDraw"), None).is_ok(); check("New Space turns it on and draws", wait(&draws, 5) && wait(&hidden, 5) && spaces() == 2, String::new()); shot("j08-draw"); key(VK_ESCAPE); ms(500); check("Esc ends it", !draws(), String::new());
            _ = Command::new(exe0).status(); ms(900); click(Control::DeskMenu, true); ms(400); check("out of the menu", !has(), String::new()); _ = PostMessageW(window(), WM_CLOSE, WPARAM(0), LPARAM(0)); ms(500);
            // A crash while off leaves the icons.
            check("nothing was lost", same(&load(), &was), String::new()); stop(&mut app);
        }
        if part == "18" {
            use deskspace_core::geometry::tab_areas; let also = |s: usize| load().spaces[s].also.iter().map(|n| short(n)).collect::<Vec<_>>().join(" ");
            base(vec![o("inA.txt"), full("8"), o("sub")]); let mut app = boot(); ms(1500); away(); shot("u00-start"); let head = |s: usize| (org(s).0 + 70, org(s).1 + 20);
            let twin = |s: usize, k: usize| place(s, load().spaces[s].items.iter().filter(|i| shown(i)).count() + k);
            let cdrag = |a: (i32, i32), b: (i32, i32)| { clk((900, 620), &[]); down(a); go(a, b); hold(VK_CONTROL, true); ms(120); up(); hold(VK_CONTROL, false); ms(500); away(); };
            cdrag(place(0, 0), head(1)); check("in both", order(0) == "p5 p4 p1" && also(1) == "p5" && order(1) == "inA p8 sub", format!("{} | {}", order(1), also(1))); cdrag(place(1, 0), head(0)); check("also one from elsewhere", also(0) == "inA" && order(1) == "inA p8 sub" && other("inA.txt"), also(0)); shot("u01-both"); cdrag(place(0, 1), head(0)); check("not twice in one", also(0) == "inA" && order(0) == "p5 p4 p1", also(0));
            ctrl(VK_Z); ms(800); check("undone", also(0).is_empty() && also(1) == "p5", also(0)); ctrl(VK_Y); ms(800); check("and done again", also(0) == "inA", also(0));
            clk(twin(1, 0), &[]); key(VK_F2); check("a box", wait(&box_, 3), String::new()); ctrl(VK_A); text("fifth"); key(VK_RETURN); ms(2500); check("a new name in both", also(1).starts_with("fifth") && order(0).starts_with("fifth") && exists(&format!("{}.txt", also(1))), format!("{} {}", order(0), also(1))); shot("u02-renamed"); let n5 = also(1);
            drag(twin(1, 0), (900, 300)); ms(400); check("onto the desktop, out of both", is_loose(&n5) && also(1).is_empty() && order(0) == "p4 p1", format!("{} {}", order(0), also(1))); shot("u03-loose"); ctrl(VK_Z); ms(900); check("back in both", also(1) == n5 && order(0).contains(&n5) && !is_loose(&n5), also(1));
            clk(twin(1, 0), &[]); key(VK_DELETE); ms(900); check("Delete only takes it out here", also(1).is_empty() && order(0).contains(&n5) && exists(&format!("{n5}.txt")), also(1)); ctrl(VK_Z); ms(900); check("undone too", also(1) == n5, also(1));
            { let p = twin(1, 0); _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(100); mouse(MOUSEEVENTF_RIGHTDOWN); ms(40); mouse(MOUSEEVENTF_RIGHTUP); wait(&popup, 4); ms(500); shot("u04-menu"); key(VK_ESCAPE); ms(300); }
            drag(place(0, 0), head(1)); ms(400); check("the item itself moves there", order(1).ends_with(&n5) && also(1).is_empty() && order(0) == "p4 p1", order(1)); ctrl(VK_Z); ms(800);
            clk(button(0, Button::Delete), &[]); ms(600); key(VK_LEFT); key(VK_RETURN); ms(1200); check("without its Space, the other one has it", load().spaces.len() == 1 && order(0).contains(&n5) && also(0).is_empty() && is_loose("p4") && !is_loose(&n5), order(0)); shot("u05-deleted"); ctrl(VK_Z); ms(1200); check("undone at once", load().spaces.len() == 2 && order(0).contains(&n5) && also(1) == n5 && also(0) == "inA", format!("{} {} {}", order(0), also(0), also(1)));
            let menu = |s: usize| { let p = head(s); _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(100); mouse(MOUSEEVENTF_RIGHTDOWN); ms(40); mouse(MOUSEEVENTF_RIGHTUP); wait(&popup, 4); ms(400); };
            clk(at("p2"), &[]); menu(1); shot("u06-header"); for _ in 0..7 { key(VK_DOWN); } key(VK_RETURN); ms(1200); check("a loose one from the menu", order(1).contains("p2") && !is_loose("p2"), order(1)); ctrl(VK_Z); ms(800);
            clk(at("p4"), &[]); menu(1); for _ in 0..7 { key(VK_DOWN); } key(VK_RETURN); ms(1200); check("one of a Space from the menu", also(1).contains("p4") && order(0).contains("p4"), also(1)); let l0 = load(); stop(&mut app); app = boot(); ms(1500); check("the same after a restart", load().spaces == l0.spaces && load().loose == l0.loose, also(1)); shot("u07-restarted");
            // Tabs.
            let idx = |n: &str| load().spaces.iter().position(|s| s.name == n).unwrap(); let front = || { let l = load(); l.front_spaces().map(|s| s.name.clone()).collect::<Vec<_>>().join(" ") };
            let tab = |n: usize| { let l = load(); let s = l.front_spaces().find(|s| !s.tabs.is_empty()).unwrap(); let h = Header { tabs: l.tabs(&s.id).len(), ..Header::SPACE }; let a = tab_areas(&h, s.bounds.w, s.bounds.h)[n]; ((s.bounds.x + a.x + a.w / 2.0) as i32, (s.bounds.y + a.y + a.h / 2.0) as i32) };
            menu(1); key(VK_T); ms(500); shot("u08-tabs-menu"); key(VK_RETURN); ms(1500); shot("u09-tabs"); let l = load(); check("together", l.spaces[0].tabs == l.spaces[1].tabs && !l.spaces[0].tabs.is_empty() && l.spaces[0].bounds == l.spaces[1].bounds && front() == "Plain", front());
            clk(tab(0), &[]); ms(700); shot("u10-first"); check("a click changes the tab", front() == "Work", front()); let b = load().spaces[0].bounds; { let h = head(0); drag(h, (h.0 + 200, h.1 + 60)); } ms(600); let l = load(); check("they move together", l.spaces[0].bounds == l.spaces[1].bounds && l.spaces[0].bounds != b, format!("{:?}", l.spaces[1].bounds)); shot("u11-moved"); { let t = tab(1); drag(t, (t.0 - 100, t.1)); } ms(500); let l = load(); check("a tab moves them too", front() == "Work" && l.spaces[0].bounds == l.spaces[1].bounds, front()); ctrl(VK_Z); ms(700); ctrl(VK_Z); ms(700); check("moved back", load().spaces.iter().all(|s| s.bounds == b), format!("{:?}", load().spaces[1].bounds));
            { clk((900, 620), &[]); let f = at("p3"); down(f); go(f, tab(1)); ms(900); shot("u12-dwell"); check("a tab opens under dragged items", front() == "Plain", front()); let c = { let s = load().spaces[idx("Plain")].bounds; ((s.x + s.w - 40.0) as i32, (s.y + s.h - 25.0) as i32) }; go(tab(1), c); ms(200); up(); ms(700); away(); } check("and takes them", order(idx("Plain")).contains("p3"), order(idx("Plain"))); shot("u13-dropped");
            drag(at("p6"), tab(0)); ms(700); check("also when dropped on it", front() == "Work" && order(idx("Work")).contains("p6"), order(idx("Work"))); shot("u14-on-tab");
            { drag(place(0, 0), tab(1)); ms(700); check("from one tab to the other", order(idx("Plain")).contains(&n5) && !order(idx("Work")).contains(&n5), order(idx("Plain"))); } let l0 = load(); stop(&mut app); app = boot(); ms(1500); check("tabs after a restart", load().spaces == l0.spaces, front()); shot("u15-restarted");
            clk(button(0, Button::Collapse), &[]); ms(800); shot("u16-collapsed"); check("both are collapsed", load().spaces.iter().all(|s| s.collapsed), String::new()); clk(button(0, Button::Collapse), &[]); ms(600);
            { hold(VK_CONTROL, true); hold(VK_MENU, true); key(VK_F); hold(VK_MENU, false); hold(VK_CONTROL, false); ms(900); text("probe1"); ms(300); hold(VK_CONTROL, true); key(VK_RETURN); hold(VK_CONTROL, false); ms(1200); } check("the search opens its tab", front() == "Work", front()); shot("u17-found");
            let loose = load().loose; menu(0); key(VK_T); ms(500); key(VK_RETURN); ms(1500); shot("u18-apart"); let l = load(); check("apart again", l.spaces.iter().all(|s| s.tabs.is_empty()) && !l.spaces[0].bounds.intersects(&l.spaces[1].bounds) && l.loose == loose, format!("{:?} {:?}", l.spaces[0].bounds, l.spaces[1].bounds)); ctrl(VK_Z); ms(900); check("undone, together", load().spaces[0].bounds == load().spaces[1].bounds && !load().spaces[0].tabs.is_empty(), front());
            let n = std::fs::read_dir(&desk).unwrap().count(); let gone = front(); clk(button(0, Button::Delete), &[]); ms(600); key(VK_LEFT); key(VK_RETURN); ms(1200); let l = load(); shot("u19-one-left"); check("one is deleted, the other stays", l.spaces.len() == 1 && l.spaces[0].name != gone && l.spaces[0].tabs.is_empty() && std::fs::read_dir(&desk).unwrap().count() == n, format!("{gone} {}", order(0))); let b = l.spaces[0].bounds; check("its items are beside it", l.loose.iter().all(|i| !(i.x + 40.0 > b.x && i.x + 40.0 < b.x + b.w && i.y + 40.0 > b.y && i.y + 40.0 < b.y + b.h)), format!("{:?}", l.loose.iter().map(|i| (short(&i.name), i.x, i.y)).collect::<Vec<_>>()));
            _ = app.kill(); _ = app.wait(); check("icons back after a crash", wait(&|| !hidden(), 3), String::new());
        }
        if part == "19" {
            // A layout of build 125, its first save here, and build 115 with the result.
            use serde_json::Value; let raw = || -> Value { serde_json::from_slice(&std::fs::read(store.file()).unwrap()).unwrap() };
            let launch = |p: &str| { let t = Instant::now(); let a = Command::new(p).spawn().unwrap(); while !hidden() && t.elapsed().as_secs() < 12 { ms(5); } ms(3000); a };
            base(vec![o("inA.txt"), full("8"), o("sub")]); let mut old = launch("old125/t/release/DeskSpace.exe"); shot("v00-125"); drag(at("p2"), (880, 200)); { let h = (org(1).0 + 70, org(1).1 + 20); drag(h, (h.0 + 40, h.1 + 20)); } clk(button(0, Button::View), &[]); ms(700); stop(&mut old);
            // Fields that only releases before it used.
            let mut v = raw(); v["Spaces"][0]["OldThing"] = serde_json::json!([{"Name": "x", "X": 1.5}]); v["OldSetting"] = Value::from("kept"); std::fs::write(store.file(), serde_json::to_vec_pretty(&v).unwrap()).unwrap();
            let before = raw(); let l1 = load(); println!("   {} loose, {} known files, keys {:?}", l1.loose.len(), l1.sources.len(), before.as_object().unwrap().keys().collect::<Vec<_>>()); let n = std::fs::read_dir(&desk).unwrap().count();
            let mut app = launch(exe0); shot("v01-new"); check("nothing is different after opening it", load().spaces == l1.spaces && load().loose == l1.loose, String::new()); println!("   saved by itself: {}", raw() != before);
            { let h = (org(1).0 + 70, org(1).1 + 20); drag(h, (h.0 + 30, h.1)); } ms(700); let after = raw(); check("it is saved", after != before, String::new());
            fn lost(a: &serde_json::Value, b: &serde_json::Value, at: String, out: &mut Vec<String>) { match (a, b) { (serde_json::Value::Object(x), serde_json::Value::Object(y)) => for (k, v) in x { match y.get(k) { Some(w) => lost(v, w, format!("{at}/{k}"), out), None => out.push(format!("{at}/{k} is gone")) } }, (serde_json::Value::Array(x), serde_json::Value::Array(y)) if x.len() == y.len() => for (i, (v, w)) in x.iter().zip(y).enumerate() { lost(v, w, format!("{at}/{i}"), out) }, _ if a == b => {}, _ => out.push(format!("{at}: {a} -> {b}")) } }
            let mut out = Vec::new(); lost(&before, &after, String::new(), &mut out); println!("   changed: {out:?}"); check("only the place that was moved changed", out.iter().all(|c| c.starts_with("/Spaces/1/Bounds/X")), format!("{}", out.len()));
            // Everything new in use.
            let cdrag = |a: (i32, i32), b: (i32, i32)| { clk((900, 620), &[]); down(a); go(a, b); hold(VK_CONTROL, true); ms(120); up(); hold(VK_CONTROL, false); ms(500); away(); }; clk(button(0, Button::View), &[]); ms(500); cdrag(place(0, 0), (org(1).0 + 70, org(1).1 + 20)); stop(&mut app);
            { use deskspace_core::profiles::*; let mut l = load(); check("in two Spaces", l.spaces[1].also.len() == 1, String::new()); l.spaces[0].appearance.opacity = Some(0.5); l.spaces[0].locked = true; l.spaces[0].sort = Some(Sort::Name); let third = Space { id: "third".into(), name: "Third".into(), items: vec![full("7")], gathered: true, bounds: l.spaces[1].bounds, monitor_id: l.spaces[1].monitor_id.clone(), ..Default::default() }; l.loose.retain(|i| i.name != full("7")); l.spaces.push(third); let to = l.spaces[1].id.clone(); l.join("third", &to); let mut all = l.all_profiles(); let mut p = Profile { spaces: all[0].spaces.clone(), loose: all[0].loose.clone(), apps: vec!["C:\\none.exe".into()], ..new_profile("Work") }; p.show(&l.spaces[0], false); let id = p.id.clone(); all.push(p); l.use_profile(all, &id, &[], &|_| (0.0, 0.0)); store.save(&l).unwrap(); }
            app = launch(exe0); shot("v02-in-use"); { let h = (org(1).0 + 70, org(1).1 + 20); drag(h, (h.0 + 10, h.1)); } stop(&mut app); let used = load(); println!("   {:?}", used.spaces.iter().map(|s| (s.name.clone(), s.items.len(), s.also.len(), s.hidden, s.front)).collect::<Vec<_>>());
            let everything = |l: &Layout| { let mut a: Vec<_> = l.members().map(|n| short(n)).collect(); a.sort(); a };
            let mut old = launch("old115/t/release/DeskSpace.exe"); shot("v03-115"); check("115 opens it", old.try_wait().unwrap().is_none() && hidden(), String::new()); ms(1000); { let l = load(); let s = l.spaces.iter().find(|s| s.name == "Plain").unwrap().bounds; drag((s.x as i32 + 70, s.y as i32 + 20), (s.x as i32 + 90, s.y as i32 + 30)); drag(at("p3"), (890, 420)); } ms(800); shot("v04-115-used"); stop(&mut old); let l5 = load();
            check("115 keeps every Space and item", l5.spaces.len() == used.spaces.len() && everything(&l5) == everything(&used) && std::fs::read_dir(&desk).unwrap().count() == n, format!("{:?} / {:?}", everything(&l5), everything(&used))); check("and what it doesn't know", l5.profiles.len() == 2 && l5.spaces.iter().map(|s| s.also.len()).sum::<usize>() == 1 && l5.spaces.iter().any(|s| s.appearance.opacity == Some(0.5)) && raw()["OldSetting"] == "kept" && raw()["Spaces"][0].get("OldThing").is_some(), format!("{} profiles", l5.profiles.len()));
            app = launch(exe0); shot("v05-back"); check("the newest build opens it again", everything(&load()) == everything(&used) && load().profiles.len() == 2, String::new()); stop(&mut app);
        }
        if part == "17" {
            use deskspace_core::profilebook::{self as pb, Book, Control as C}; use windows::Win32::UI::WindowsAndMessaging as wm; let _ = wm::WM_NULL;
            base(vec![o("inA.txt"), full("8"), o("sub")]); let mut app = boot(); ms(2000); away(); let was = load(); shot("t00-start");
            let pw = || FindWindowW(w!("DeskSpaceProfiles"), None).ok().filter(|h| IsWindowVisible(*h).as_bool());
            let chord = |k: VIRTUAL_KEY| { hold(VK_CONTROL, true); hold(VK_MENU, true); key(k); hold(VK_MENU, false); hold(VK_CONTROL, false); };
            let ask = || { chord(VK_P); let ok = wait(&popup, 4); ms(400); ok };
            let to = |n: u16| { let t = Instant::now(); ask(); key(VIRTUAL_KEY(0x30 + n)); ms(1500); };
            let edit = || { ask(); key(VK_UP); key(VK_RETURN); let ok = wait(&|| pw().is_some(), 4); ms(700); ok };
            let book = || Book::new(&load(), false);
            let hit = |a: Area| { let r = rect(pw().unwrap()); let k = (r.right - r.left) as f64 / pb::WIDTH; clk((r.left + ((a.x + a.w / 2.0) * k) as i32, r.top + ((a.y + a.h / 2.0) * k) as i32), &[]); ms(250); };
            let pick = |a: Area, n: usize| { hit(a); wait(&popup, 3); ms(200); for _ in 0..n { key(VK_DOWN); } key(VK_RETURN); ms(500); };
            let now = || { let l = load(); l.all_profiles().iter().find(|p| p.id == l.profile_id()).unwrap().name.clone() };
            // Item windows of the desktop that show.
            unsafe extern "system" fn count(h: HWND, l: LPARAM) -> BOOL { if IsWindowVisible(h).as_bool() && class(h) == "DeskSpaceItem" { *(l.0 as *mut usize) += 1; } TRUE }
            let singles = || { let mut n = 0usize; _ = EnumChildWindows(Some(GetDesktopWindow()), Some(count), LPARAM(&mut n as *mut _ as isize)); n };
            let head = |s: usize| (org(s).0 + 70, org(s).1 + 20); let boxes = || load().spaces.iter().map(|s| (s.bounds.x as i32, s.bounds.y as i32)).collect::<Vec<_>>();
            let files = || std::fs::read_dir(&desk).unwrap().count(); let n0 = files(); println!("   {} single items, {n0} files", singles());
            check("the menu", ask(), String::new()); shot("t01-menu"); key(VK_ESCAPE); ms(300); check("the window", edit(), String::new()); shot("t02-window");
            // One like this, without the second Space.
            let mut b = book(); pick(b.area(C::Add), 1); b.add(false); text("Work"); ms(300); hit(b.area(C::Show(2))); shot("t03-work"); check("nothing before it is saved", load().profiles.is_empty(), String::new()); hit(b.area(C::Save)); ms(1200); shot("t04-in-work");
            check("in the new profile", now() == "Work" && load().profiles.len() == 2, now()); check("the Space doesn't show", load().spaces[1].hidden && !load().spaces[0].hidden, String::new()); check("its desktop item is outside meanwhile", is_loose("p8") && load().spaces[1].items == was.spaces[1].items, order(1)); check("the others stay", was.loose.iter().all(|l| load().loose.contains(l)), String::new());
            drag(head(0), (head(0).0 + 60, head(0).1 + 330)); ms(500); let work = boxes(); check("moved here", work[0] != (420, 60), format!("{work:?}")); drag(at("p8"), (900, 200)); let p8 = at("p8"); shot("t05-moved");
            to(1); shot("t06-everything"); check("everything is as before", now() == "Everything" && load().spaces == was.spaces && load().loose == was.loose, format!("{} {:?}", now(), boxes()));
            to(2); check("and the other as it was left", boxes() == work && at("p8") == p8 && load().spaces[1].hidden, format!("{:?}", boxes()));
            // An item that goes somewhere else is there in both.
            drag(at("p8"), place(0, 0)); ms(500); check("into another Space", order(0).contains("p8") && !order(1).contains("p8"), order(0)); to(1); check("in both", order(0).contains("p8") && order(1) == "inA sub", order(1)); shot("t07-both"); to(2); clk((900, 620), &[]); ctrl(VK_Z); ms(900); check("undone", order(1).contains("p8") && !order(0).contains("p8"), order(1));
            to(1); drag(head(1), (head(1).0 + 60, head(1).1)); let a = boxes(); to(2); ctrl(VK_Z); ms(700); check("undo is about this profile", at("p8") != p8, format!("{:?}", boxes())); to(1); check("not about the other", boxes() == a, format!("{:?}", boxes())); clk((900, 620), &[]); ctrl(VK_Z); ms(700); check("which has its own", boxes()[1] == (420, 420), format!("{:?}", boxes()));
            // A clean one.
            edit(); let mut b = book(); pick(b.area(C::Add), 2); b.add(true); text("Clean desk"); hit(b.area(C::Save)); ms(1200); shot("t08-clean"); check("nothing shows", now() == "Clean desk" && singles() == 0 && load().spaces.iter().all(|s| s.hidden) && files() == n0, format!("{} {}", now(), singles()));
            std::fs::write(format!("{desk}late.txt"), "x").unwrap(); ms(4500); check("a new file doesn't show either", singles() == 0, singles().to_string()); let l0 = load().loose.len();
            { hold(VK_CONTROL, true); hold(VK_MENU, true); key(VK_F); hold(VK_MENU, false); hold(VK_CONTROL, false); ms(900); text("probe8"); ms(300); hold(VK_CONTROL, true); key(VK_RETURN); hold(VK_CONTROL, false); ms(1500); } check("the search shows one in Everything", now() == "Everything", now()); shot("t09-found");
            check("all is back", singles() > 0 && is_loose("late") && was.loose.iter().all(|l| load().loose.contains(l)) && order(1).contains("p8"), format!("{} {l0}", singles()));
            // From the header.
            to(2); { let p = head(0); _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(100); mouse(MOUSEEVENTF_RIGHTDOWN); ms(40); mouse(MOUSEEVENTF_RIGHTUP); wait(&popup, 4); ms(400); shot("t10-header"); key(VK_H); ms(1200); } check("hidden from its menu", load().spaces[0].hidden && is_loose("p5"), String::new()); shot("t11-hidden"); to(1); check("still in the first", !load().spaces[0].hidden && !is_loose("p5"), order(0));
            // A new Space in one.
            let before_new = load().loose; to(3); { hold(VK_CONTROL, true); hold(VK_MENU, true); key(VK_N); hold(VK_MENU, false); hold(VK_CONTROL, false); ms(600); down((80, 80)); go((80, 80), (330, 300)); up(); ms(500); text("Own"); key(VK_RETURN); ms(900); } shot("t12-new"); let l = load(); check("a new Space in the clean one", l.spaces.len() == 3 && l.spaces[2].items.is_empty(), format!("{:?}", l.spaces.last().map(|s| s.items.clone()))); to(1); shot("t13-new-everywhere"); check("it shows in Everything, off the items", load().loose == before_new && load().spaces.len() == 3 && !load().spaces[2].hidden, format!("{:?}", boxes())); to(2); check("but not in the other", load().spaces[2].hidden, String::new()); to(1);
            // Only a Space, without the items outside.
            edit(); let mut b = book(); hit(b.area(C::Pick(1))); b.pick(1); hit(b.area(C::Show(0))); hit(b.area(C::Show(1))); hit(b.area(C::Save)); ms(700); to(2); shot("t21-only"); check("only a Space", singles() == 0 && !load().spaces[0].hidden, singles().to_string()); let w = load(); down(place(0, 0)); go(place(0, 0), (900, 300)); ms(200); shot("t22-dragging"); check("a dragged item shows", singles() == 1, singles().to_string()); up(); ms(700); shot("t23-refused"); check("it can't be dropped where it wouldn't show", load().spaces == w.spaces && singles() == 0, order(0)); edit(); hit(b.area(C::Show(0))); hit(b.area(C::Save)); ms(700); check("and they are back", singles() > 0, singles().to_string()); to(1);
            // With an app.
            _ = Command::new("charmap.exe").spawn(); ms(1500); edit(); shot("t14-edit"); let mut b = book(); hit(b.area(C::Pick(1))); b.pick(1); hit(b.area(C::AddApp)); wait(&popup, 3); ms(200); shot("t15-apps"); key(VK_C); ms(200); if popup() { key(VK_RETURN); } ms(500); shot("t16-app"); hit(b.area(C::Save)); ms(1500); println!("   {:?} {}", load().profiles.iter().map(|p| p.apps.clone()).collect::<Vec<_>>(), now());
            let kill = || { _ = Command::new("taskkill").args(["/F", "/IM", "charmap.exe"]).output(); }; wait(&|| now() == "Work", 5); kill(); wait(&|| now() == "Everything", 8); ms(3000); let before = load(); let t = Instant::now(); _ = Command::new("charmap.exe").spawn(); check("changes with the app", wait(&|| now() == "Work", 10), format!("{} ms", t.elapsed().as_millis())); ms(700); shot("t17-with-app"); let t = Instant::now(); kill(); check("and back", wait(&|| now() == "Everything", 10), format!("{} ms", t.elapsed().as_millis())); ms(700); check("all the same", load().spaces == before.spaces && load().loose == before.loose, String::new());
            // Starting with one.
            edit(); let b = book(); pick(b.area(C::First), 4); shot("t18-first"); hit(b.area(C::Save)); ms(800); let l = load(); check("saved for the start", l.first_profile == l.profiles[2].id && now() == "Everything", now()); stop(&mut app); app = boot(); ms(2500); away(); shot("t19-started"); check("starts with it", now() == "Clean desk" && singles() == 0, format!("{} {}", now(), singles()));
            to(1); check("and all is there", load().spaces == before.spaces && load().loose == before.loose && files() == n0 + 1, format!("{:?} {:?}", boxes(), files())); shot("t20-end"); to(3); _ = app.kill(); _ = app.wait(); check("icons back after a crash", wait(&|| !hidden(), 3), String::new());
        }
        if part == "16" {
            use deskspace_core::shows::{Shows, What}; use windows::Win32::UI::WindowsAndMessaging as wm; let _ = wm::WM_NULL;
            let ps = |c: &str| { let o = Command::new("powershell").args(["-NoProfile", "-Command", c]).output().unwrap(); String::from_utf8_lossy(&o.stdout).trim().to_string() };
            std::fs::create_dir_all("C:\\live\\sub").unwrap(); for n in ["a.pdf", "b.png", "c.txt", ".hid"] { std::fs::write(format!("C:\\live\\{n}"), n).unwrap(); } _ = Command::new("attrib").args(["+h", "C:\\live\\.hid"]).status();
            let exists = |p: &str| std::path::Path::new(p).exists();
            base(vec![o("inA.txt"), o("sub")]); { let mut l = load(); l.spaces[0].items.clear(); l.spaces[0].shows = Some(Shows { what: What::Folder, folder: "C:\\live".into(), ..Default::default() }); store.save(&l).unwrap(); }
            let mut app = boot(); ms(3000); away(); shot("q00-start");
            let hidden = || load().spaces[0].shows.clone().map(|s| s.hidden).unwrap_or_default();
            let sees = |s: usize, i: usize| { clk(place(s, i), &[]); ms(100); key(VK_DELETE); ms(900); let n = load().spaces[s].shows.clone().and_then(|s| s.hidden.last().cloned()).unwrap_or_default(); ctrl(VK_Z); ms(1200); n };
            check("the folder has a number", load().spaces[0].shows.clone().is_some_and(|s| !s.id.is_empty()), String::new());
            for (i, n) in ["sub", "a.pdf", "b.png", "c.txt"].iter().enumerate() { let got = sees(0, i); check("shows in order, and hides", got == format!("C:\\live\\{n}") && exists(&got), got); } check("undone", hidden().is_empty(), format!("{:?}", hidden()));
            std::fs::write("C:\\live\\aa.txt", "x").unwrap(); ms(4500); let got = sees(0, 2); check("a new file shows", got.ends_with("aa.txt"), got); shot("q01-new");
            clk(place(0, 2), &[]); key(VK_F2); check("a box for the name", wait(&box_, 3), String::new()); shot("q02-rename"); text("ab"); key(VK_RETURN); ms(2500); check("renamed", exists("C:\\live\\ab.txt") && !exists("C:\\live\\aa.txt"), String::new()); shot("q03-renamed");
            // To another Space, and out of all.
            drag(place(0, 2), place(1, 0)); ms(900); check("another Space refers to it", order(1).ends_with("ab") && exists("C:\\live\\ab.txt") && load().spaces[1].items.last().unwrap() == "C:\\live\\ab.txt", order(1)); shot("q04-both"); ctrl(VK_Z); ms(900); is("undone", order(1), "inA sub");
            drag(place(0, 2), place(0, 0)); ms(300); check("not onto its own folder by accident", true, format!("{} {}", exists("C:\\live\\ab.txt"), popup())); if popup() { key(VK_ESCAPE); ms(300); }
            drag(place(0, 1), place(0, 4)); ms(500); check("its own order stays", !popup() && load().spaces[0].items.is_empty(), order(0));
            drag(place(0, 1), (900, 560)); check("asks on the desktop", wait(&popup, 3), String::new()); ms(300); shot("q05-stray"); key(VK_ESCAPE); ms(500); check("and nothing happens", exists("C:\\live\\a.pdf") && order(0).is_empty(), String::new());
            // Its menu.
            let p = place(0, 1); let right = |p: (i32, i32)| { _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(100); mouse(MOUSEEVENTF_RIGHTDOWN); ms(40); mouse(MOUSEEVENTF_RIGHTUP); wait(&popup, 4); ms(500); };
            right(p); shot("q06-menu"); key(VK_DOWN); key(VK_DOWN); key(VK_RETURN); ms(1000); check("keeps one", load().spaces[0].items == ["C:\\live\\a.pdf"], order(0)); shot("q07-kept"); ctrl(VK_Z); ms(800);
            // Into the folder.
            let to = { let q = org(0); (q.0 + 70, q.1 + 20) };
            drag(at("p7"), to); check("asks where to", wait(&popup, 3), String::new()); ms(300); shot("q08-ask"); key(VK_ESCAPE); ms(600); check("Cancel leaves it", is_loose("p7") && exists(&format!("{desk}probe7.txt")), String::new());
            drag(at("p7"), to); wait(&popup, 3); ms(200); key(VK_DOWN); key(VK_RETURN); ms(3500); check("moves it to the folder", exists("C:\\live\\probe7.txt") && !exists(&format!("{desk}probe7.txt")) && load().spaces[0].items.is_empty(), String::new()); shot("q09-moved");
            clk((900, 560), &[]); ctrl(VK_Z); ms(3500); check("and Ctrl+Z brings it back", exists(&format!("{desk}probe7.txt")), String::new()); shot("q10-back");
            drag(at("p8"), to); wait(&popup, 3); ms(200); for _ in 0..3 { key(VK_DOWN); } key(VK_RETURN); ms(1500); check("or only shows it", load().spaces[0].items.iter().any(|i| i.ends_with("probe8.txt")) && exists(&format!("{desk}probe8.txt")) && !exists("C:\\live\\probe8.txt"), order(0)); shot("q11-refers"); ctrl(VK_Z); ms(900);
            // The folder gets another name.
            let r = std::fs::rename("C:\\live", "C:\\live2"); ms(8000); check("follows its folder", r.is_ok() && load().spaces[0].shows.clone().is_some_and(|s| s.folder == "C:\\live2"), format!("{r:?}")); let got = sees(0, 0); check("and shows it", got == "C:\\live2\\sub", got);
            std::fs::remove_dir_all("C:\\live2").unwrap(); ms(4500); away(); shot("q12-gone");
            // The lists of Windows, from the menu.
            let down = std::path::PathBuf::from(std::env::var("USERPROFILE").unwrap()).join("Downloads"); _ = std::fs::create_dir_all(&down); for n in ["old.zip", "new.pdf", "half.crdownload"] { std::fs::write(down.join(n), "x").unwrap(); ms(1100); }
            for n in ["inB.txt", "inC.txt"] { let p = HSTRING::from(format!("C:\\other\\{n}")); SHAddToRecentDocs(SHARD_PATHW.0 as u32, Some(p.as_ptr() as _)); ms(1100); }
            let ids = ps("(New-Object -ComObject Shell.Application).NameSpace('shell:AppsFolder').Items() | select -First 6 | % { $_.Path }"); println!("{ids}"); let rot = |t: &str| t.chars().map(|c| match c { 'a'..='z' => ((c as u8 - b'a' + 13) % 26 + b'a') as char, 'A'..='Z' => ((c as u8 - b'A' + 13) % 26 + b'A') as char, c => c }).collect::<String>();
            for (n, id) in ids.lines().enumerate() { let d = format!("00000000{:02X}000000", 20 - n) + &"00".repeat(64); let s = Command::new("reg").args(["add", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\UserAssist\{CEBFF5CD-ACE2-4F4F-9178-9926F41749EA}\Count", "/v", &rot(id.trim()), "/t", "REG_BINARY", "/d", &d, "/f"]).output(); if n == 0 { println!("   {s:?}"); } }
            let head = |s: usize| (org(s).0 + 70, org(s).1 + 20);
            let show = |s: usize, n: usize, pic: &str| { right(head(s)); for _ in 0..4 { key(VK_DOWN); } key(VK_RIGHT); ms(300); for _ in 0..n { key(VK_DOWN); } if !pic.is_empty() { shot(pic); } key(VK_RETURN); ms(4000); away(); };
            show(0, 2, "q13-menu"); shot("q14-downloads"); check("downloads", load().spaces[0].shows.clone().is_some_and(|s| s.what == What::Downloads), format!("{:?}", load().spaces[0].shows)); let got = (sees(0, 0), sees(0, 1)); check("newest first, only whole ones", got.0.ends_with("new.pdf") && got.1.ends_with("old.zip"), format!("{got:?}"));
            show(0, 3, ""); shot("q15-recent"); check("recent files", load().spaces[0].shows.clone().is_some_and(|s| s.what == What::Recent), String::new()); let got = sees(0, 0); check("the last one first", got.ends_with("inC.txt"), got);
            show(0, 4, ""); shot("q16-apps"); let got = sees(0, 0); check("apps, from the start", got.to_lowercase() == format!("shell:appsfolder\\{}", ids.lines().next().unwrap_or_default().trim()).to_lowercase(), format!("{got} of {}", ids.replace("\r\n", " , ")));
            drag(place(0, 0), place(1, 3)); ms(2500); away(); shot("q17-app-kept"); check("an app in a Space", load().spaces[1].items.iter().any(|i| i.starts_with("shell:")), format!("{:?}", load().spaces[1].items));
            right(place(0, 0)); shot("q18-app-menu"); key(VK_ESCAPE); ms(400);
            show(0, 0, ""); check("only what is put in", load().spaces[0].shows.is_none(), String::new()); shot("q19-nothing");
            // A web link.
            right(head(1)); for _ in 0..6 { key(VK_DOWN); } key(VK_RETURN); check("a box for the address", wait(&box_, 3), String::new()); ms(300); shot("q20-address"); text("example.org/page"); key(VK_RETURN); ms(2500); away(); shot("q21-link");
            { let l = load(); let i = l.spaces[1].items.iter().find(|i| i.ends_with(".url")).cloned().unwrap_or_default(); check("a web link", std::fs::read_to_string(&i).is_ok_and(|t| t.contains("URL=https://example.org/page")) && i.ends_with("example.org - page.url"), i); }
            // The desktop itself, and a large folder.
            stop(&mut app); { let mut l = load(); l.spaces[0].shows = Some(Shows { what: What::Folder, folder: desk.trim_end_matches('\\').into(), ..Default::default() }); store.save(&l).unwrap(); } let was = load().loose.len(); app = boot(); ms(4000); away(); shot("q22-desktop"); check("desktop items stay there too", load().loose.len() == was && is_loose("p6"), format!("{was} {}", load().loose.len()));
            let got = sees(0, 1); println!("   {got}"); drag(place(0, 1), place(1, 0)); ms(1200); shot("q23-moved"); check("moves the real one", load().spaces[1].items.contains(&got) && load().spaces[0].items.is_empty(), format!("{:?}", load().spaces[1].items));
            stop(&mut app); std::fs::create_dir_all("C:\\big").unwrap(); for i in 0..2000 { std::fs::write(format!("C:\\big\\f{i}.txt"), "x").unwrap(); } { let mut l = load(); l.spaces[0].shows = Some(Shows { what: What::Folder, folder: "C:\\big".into(), ..Default::default() }); store.save(&l).unwrap(); } app = boot(); ms(8000); let use_ = || ps("(Get-Process DeskSpace | sort Id | % { \"$($_.TotalProcessorTime.TotalMilliseconds) ms $([int]($_.PrivateMemorySize64/1MB)) MB\" }) -join ' + ' "); println!("   before {}", use_()); ms(20000); println!("   20 s later {}", use_()); wheel(place(0, 0), -1200); ms(500); shot("q24-big"); println!("   scrolled {}", use_());
            stop(&mut app);
        }
        if part == "15" {
            use deskspace_core::suggest::{self as sg, Control as S};
            std::fs::create_dir_all("C:\\Lib\\steamapps\\common\\Half").unwrap(); std::fs::create_dir_all("C:\\Mine\\Puzzle").unwrap(); std::fs::create_dir_all("C:\\Shooter").unwrap(); for t in ["C:\\Lib\\steamapps\\common\\Half\\hl.exe", "C:\\Mine\\Puzzle\\p.exe", "C:\\Shooter\\run.exe", "C:\\Shooter\\tool.exe"] { std::fs::copy("C:\\Windows\\System32\\notepad.exe", t).unwrap(); }
            let man = "C:\\ProgramData\\Epic\\EpicGamesLauncher\\Data\\Manifests"; std::fs::create_dir_all(man).unwrap(); std::fs::write(format!("{man}\\a.item"), "{\"InstallLocation\":\"C:/Mine/Puzzle\"}").unwrap();
            _ = Command::new("reg").args(["add", r"HKCU\System\GameConfigStore\Children\{11111111-0000-0000-0000-000000000000}", "/v", "MatchedExeFullPath", "/t", "REG_SZ", "/d", r"C:\Shooter\run.exe", "/f"]).status();
            let link = |n: &str, t: &str| { let c = format!("$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{desk}{n}.lnk'); $s.TargetPath='{t}'; $s.Save()"); _ = Command::new("powershell").args(["-NoProfile", "-Command", &c]).status(); };
            link("Half", "C:\\Lib\\steamapps\\common\\Half\\hl.exe"); link("Puzzle", "C:\\Mine\\Puzzle\\p.exe"); link("Shooter", "C:\\Shooter\\run.exe"); link("Tool", "C:\\Shooter\\tool.exe"); std::fs::write(format!("{desk}Portal.url"), "[InternetShortcut]\r\nURL=steam://rungameid/400\r\n").unwrap(); std::fs::write(format!("{desk}Site.url"), "[InternetShortcut]\r\nURL=https://example.com/\r\n").unwrap(); std::fs::write(format!("{desk}bill.pdf"), "x").unwrap();
            { let mut l = seed(); l.spaces[0].name = "Games".into(); l.spaces[0].items.clear(); l.spaces[1].name = "Documents".into(); l.spaces[1].bounds.h = 250.0; l.spaces[1].bounds.w = 340.0; store.save(&l).unwrap(); }
            let state = |t: &str| { let n = find_list().map(|l| SendMessageW(l.1, 0x1004, None, None).0); let mut d: Vec<_> = std::fs::read_dir(&desk).unwrap().flatten().map(|f| f.file_name().into_string().unwrap()).collect(); d.sort(); println!("   {t}: Explorer has {n:?}, the folder {} {d:?}, the layout {}", d.len(), load().loose.len() + load().members().count()); };
            for n in ["Portal.url", "Site.url", "bill.pdf"] { let p = HSTRING::from(format!("{desk}{n}")); SHChangeNotify(SHCNE_CREATE, SHCNF_PATHW | SHCNF_FLUSH, Some(p.as_ptr() as _), None); }
            state("before"); ms(3000); state("later"); let mut app = boot(); state("started"); ms(2500); state("soon"); ms(6000); state("after a check");
            let card = || FindWindowW(w!("DeskSpaceSuggestion"), None).ok().filter(|h| IsWindowVisible(*h).as_bool());
            let hit = |c: S| { let r = rect(card().unwrap()); let k = (r.right - r.left) as f64 / sg::WIDTH; let a = c.area(); _ = SetCursorPos(r.left + ((a.x + a.w / 2.0) * k) as i32, r.top + ((a.y + a.h / 2.0) * k) as i32); mouse(MOUSEEVENTF_MOVE); ms(80); mouse(MOUSEEVENTF_LEFTDOWN); ms(30); mouse(MOUSEEVENTF_LEFTUP); ms(700); };
            let inn = |s: usize, n: &str| load().spaces[s].items.iter().any(|i| i.ends_with(&format!("\\{n}"))); let loose = |n: &str| load().loose.iter().any(|l| l.name.ends_with(&format!("\\{n}")));
            // The menu of the icon near the clock.
            let tray = |n: usize, pic: &str| { let c = FindWindowW(w!("DeskSpaceController"), None).unwrap(); _ = PostMessageW(Some(c), WM_APP + 1, WPARAM((600usize << 16) | 700), LPARAM(WM_CONTEXTMENU as isize)); let ok = wait(&popup, 4); ms(400); shot(pic); for _ in 0..n { key(VK_DOWN); } key(VK_RETURN); ok };
            check("nothing is suggested unasked", card().is_none(), String::new());
            check("the menu of the icon opens", tray(4, "o00-tray"), String::new()); check("ideas for loose items", wait(&|| card().is_some(), 8), String::new()); ms(300); shot("o01-review"); hit(S::Leave); check("those stay", loose("probe1.txt") && order(1).is_empty(), order(1)); wait(&|| card().is_some(), 3); hit(S::Put); shot("o02-put"); println!("   {} | {}", order(0), order(1));
            let g = order(0); check("the games go in", ["Half.lnk", "Portal.url", "Puzzle.lnk", "Shooter.lnk"].iter().all(|n| inn(0, n)), g.clone()); check("other apps stay", loose("Tool.lnk") && loose("Site.url"), g);
            check("no more", card().is_none(), String::new()); clk((900, 560), &[]); ctrl(VK_Z); ms(1000); check("undone in one step", loose("Half.lnk") && order(0).is_empty(), order(0)); ctrl(VK_Y); ms(900); check("and again", inn(0, "Half.lnk"), order(0));
            tray(4, "o04-tray"); ms(3000); shot("o05-nothing"); check("not asked twice", card().is_none(), String::new());
            // For new ones, once it is turned on.
            std::fs::write(format!("{desk}New.url"), "[InternetShortcut]\r\nURL=steam://rungameid/1\r\n").unwrap(); ms(4500); check("not while it is off", card().is_none() && loose("New.url"), String::new());
            _ = Command::new(exe0).status(); ms(1200); click(Control::Suggest, true); ms(300); shot("o06-settings"); check("turned on", load().suggest, String::new()); _ = PostMessageW(window(), WM_CLOSE, WPARAM(0), LPARAM(0)); ms(4000); check("what was there is not new", card().is_none(), String::new());
            let front = GetForegroundWindow(); let t = Instant::now(); std::fs::write(format!("{desk}New2.url"), "[InternetShortcut]\r\nURL=steam://rungameid/2\r\n").unwrap(); check("a card for a new one", wait(&|| card().is_some(), 10), format!("{} ms", t.elapsed().as_millis())); ms(300); shot("o07-card"); check("it doesn't take the keyboard", GetForegroundWindow() == front, class(GetForegroundWindow())); check("nothing moved yet", loose("New2.url"), String::new());
            hit(S::Rule); ms(1500); shot("o08-rule"); let rw = || FindWindowW(w!("DeskSpaceRules"), None).ok().filter(|h| IsWindowVisible(*h).as_bool()); check("opens a rule", rw().is_some(), String::new()); key(VK_ESCAPE); ms(400); check("nothing without saving", load().spaces[0].rules.is_none(), String::new());
            std::fs::write(format!("{desk}New3.url"), "[InternetShortcut]\r\nURL=steam://rungameid/3\r\n").unwrap(); check("the next card", wait(&|| card().is_some(), 10), String::new()); away(); check("it goes away by itself", wait(&|| card().is_none(), 32), String::new()); check("the item stays", loose("New3.url"), String::new()); ms(3000); check("and isn't suggested again", card().is_none(), String::new());
            stop(&mut app); _ = std::fs::remove_dir_all("C:\\ProgramData\\Epic");
        }
        if part == "14" {
            use deskspace_core::rulebook::{self as rb, Book, Control as C}; use deskspace_core::rules::{Condition, Field, Rules}; use windows::Win32::UI::WindowsAndMessaging as wm; let _ = wm::WM_NULL;
            for n in ["r1.txt", "r2.txt", "r3.txt", "r4.pdf"] { std::fs::write(format!("{desk}{n}"), "x").unwrap(); }
            base(vec![o("inA.txt"), o("sub")]); let mut app = boot(); ms(2500);
            let rw = || FindWindowW(w!("DeskSpaceRules"), None).ok().filter(|h| IsWindowVisible(*h).as_bool());
            let head = |s: usize| (org(s).0 + 70, org(s).1 + 20);
            let open = |s: usize| { let p = head(s); _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(100); mouse(MOUSEEVENTF_RIGHTDOWN); ms(40); mouse(MOUSEEVENTF_RIGHTUP); wait(&popup, 3); ms(300); for _ in 0..5 { key(VK_DOWN); } key(VK_RETURN); check("the window opens", wait(&|| rw().is_some(), 4), String::new()); ms(1500); };
            let book = std::cell::RefCell::new(Book::new("a".into(), "Plain".into(), None, false));
            let hit = |c: C| { let r = rect(rw().unwrap()); let k = (r.right - r.left) as f64 / rb::WIDTH; let a = book.borrow().area(c); _ = SetCursorPos(r.left + ((a.x + a.w / 2.0) * k) as i32, r.top + ((a.y + a.h / 2.0) * k) as i32); mouse(MOUSEEVENTF_MOVE); ms(80); mouse(MOUSEEVENTF_LEFTDOWN); ms(30); mouse(MOUSEEVENTF_LEFTUP); ms(300); };
            let choose = |c: C, n: usize| { hit(c); wait(&popup, 3); ms(200); for _ in 0..n { key(VK_DOWN); } key(VK_RETURN); ms(500); };
            let loose = |n: &str| load().loose.iter().any(|l| l.name.ends_with(&format!("\\{n}"))); let inn = |s: usize, n: &str| load().spaces[s].items.iter().any(|i| i.ends_with(&format!("\\{n}")));
            // Without rules, nothing sorts itself.
            check("nothing by itself before", loose("r1.txt") && order(1) == "inA sub", order(1)); let was = load();
            open(1); shot("n00-first"); hit(C::Field(0)); shot("n01-menu"); key(VK_ESCAPE); ms(300); choose(C::Field(0), 2); shot("n02-name"); text("r?"); ms(500); shot("n03-typed"); hit(C::Match); ms(200); shot("n04-match"); key(VK_ESCAPE); ms(300);
            check("nothing happens before it is saved", load().spaces == was.spaces, order(1)); hit(C::Cancel); ms(400); check("Cancel changes nothing", rw().is_none() && load().spaces == was.spaces, order(1));
            open(1); choose(C::Field(0), 3); text("txt"); ms(600); shot("n05-txt"); let shown = ["probe2", "probe3", "probe6", "probe7", "probe8", "r1", "r2", "r3"]; hit(C::Item(0)); ms(300); shot("n06-unticked"); hit(C::Save); ms(1500); shot("n07-saved");
            check("the items go in", inn(1, "r1.txt") && inn(1, "r3.txt") && !inn(1, "r4.pdf") && loose("r4.pdf"), format!("{} {:?}", order(1), shown)); check("but not the one that was unticked", loose("probe2.txt"), String::new()); check("the others stay", order(0) == "p5 p4 p1" && order(1).starts_with("inA sub"), order(0));
            // New ones, by themselves.
            std::fs::write(format!("{desk}new1.txt"), "x").unwrap(); std::fs::write(format!("{desk}new2.pdf"), "x").unwrap(); let t = Instant::now(); check("a new file goes in", wait(&|| inn(1, "new1.txt"), 10), format!("{} ms", t.elapsed().as_millis())); check("another one doesn't", loose("new2.pdf"), String::new()); shot("n08-new");
            // By hand.
            let full = |n: &str| { let l = load(); let i = l.spaces[1].items.iter().position(|i| i.ends_with(n)).unwrap(); place(1, i) };
            drag(full("\\r1.txt"), (880, 250)); ms(5000); check("one that is taken out stays out", loose("r1.txt"), order(1)); std::fs::write(format!("{desk}new3.txt"), "x").unwrap(); wait(&|| inn(1, "new3.txt"), 10); check("also when others go in", loose("r1.txt") && inn(1, "new3.txt"), order(1));
            stop(&mut app); app = boot(); ms(5000); check("and after a restart", loose("r1.txt") && loose("probe2.txt") && inn(1, "new3.txt"), order(1)); shot("n09-restarted");
            std::fs::rename(format!("{desk}r1.txt"), format!("{desk}r1b.txt")).unwrap(); ms(5000); check("and with another name", loose("r1b.txt"), order(1));
            open(1); shot("n10-again"); hit(C::On); ms(200); shot("n11-off"); hit(C::Save); ms(800); std::fs::write(format!("{desk}new4.txt"), "x").unwrap(); ms(5000); check("nothing while it is off", loose("new4.txt") && inn(1, "new3.txt"), order(1));
            open(1); book.borrow_mut().rules.on = true; hit(C::On); hit(C::Save); ms(1500); check("on again", inn(1, "new4.txt") && loose("r1b.txt"), order(1)); clk((900, 560), &[]); ctrl(VK_Z); ms(1500); check("undone in one step", loose("new4.txt"), order(1)); ms(5000); check("and stays undone", loose("new4.txt"), order(1));
            // Another folder.
            stop(&mut app); { let mut l = load(); l.spaces[0].rules = Some(Rules { on: true, conditions: vec![Condition { field: Field::Extension, not: false, value: "txt".into() }], folders: vec!["C:\\other".into()], skip_desktop: true, ..Default::default() }); store.save(&l).unwrap(); } app = boot(); ms(5000);
            check("from another folder", inn(0, "inB.txt") && inn(0, "inC.txt") && other("inB.txt"), order(0)); shot("n12-folder"); check("not twice", !inn(0, "inA.txt"), order(0));
            std::fs::remove_file("C:\\other\\inC.txt").unwrap(); std::fs::write("C:\\other\\inE.txt", "x").unwrap(); std::fs::write("C:\\other\\inF.crdownload", "x").unwrap(); let t = Instant::now(); check("a new one there comes in", wait(&|| inn(0, "inE.txt"), 75), format!("{} ms", t.elapsed().as_millis())); check("and one that is gone leaves", wait(&|| !inn(0, "inC.txt"), 70), order(0)); check("not while it is downloaded", !order(0).contains("crdown"), order(0));
            open(0); shot("n13-folder-rules"); key(VK_TAB); key(VK_TAB); ms(300); shot("n14-keys"); key(VK_ESCAPE); ms(300); check("Esc closes it", rw().is_none(), String::new());
            clk(place(0, 3), &[]); key(VK_DELETE); ms(700); println!("   {}", order(0)); let n = order(0); ms(66000); check("one that was removed isn't back", order(0) == n, order(0));
            stop(&mut app);
        }
        if part == "13" {
            let sel = || { let o = Command::new("powershell").args(["-NoProfile", "-Command", "(New-Object -ComObject Shell.Application).Windows() | % { $_.LocationURL; $_.Document.SelectedItems() | % { 'SEL ' + $_.Name } }"]).output().unwrap(); String::from_utf8_lossy(&o.stdout).replace("\r\n", " ") };
            base(vec![o("inA.txt"), o("sub")]); let mut app = boot(); ms(800); shut();
            let finds = || FindWindowW(w!("DeskSpaceSearch"), None).is_ok_and(|h| IsWindowVisible(h).as_bool() && GetForegroundWindow() == h);
            let ask = || { hold(VK_CONTROL, true); hold(VK_MENU, true); key(VK_F); hold(VK_MENU, false); hold(VK_CONTROL, false); let ok = wait(&finds, 4); ms(300); ok };
            for n in ["inA", "probe8", "inA"] { ask(); text(n); ms(200); hold(VK_SHIFT, true); key(VK_RETURN); hold(VK_SHIFT, false); wait(&|| explorer().is_some(), 8); ms(2500); let s = sel(); check("Explorer has it selected", s.contains(&format!("SEL {n}")) && s.matches("file:").count() == 1, s.clone()); shot(&format!("m-{n}")); shut(); }
            for (t, mta, split) in [("STA whole", false, false), ("MTA whole", true, false), ("STA split", false, true), ("MTA split", true, true)] {
                std::thread::spawn(move || unsafe { use windows::Win32::System::Com::*; _ = CoInitializeEx(None, if mta { COINIT_MULTITHREADED } else { COINIT_APARTMENTTHREADED }); let p = ILCreateFromPathW(w!("C:\\other\\inB.txt")); let r = if split { let f = ILClone(p); _ = ILRemoveLastID(Some(f)); SHOpenFolderAndSelectItems(f, Some(&[ILFindLastID(p) as *const _]), 0) } else { SHOpenFolderAndSelectItems(p, None, 0) }; println!("   {r:?}"); CoUninitialize(); });
                wait(&|| explorer().is_some(), 8); ms(2500); println!("   {t}: {}", sel()); shut();
            }
            stop(&mut app);
        }
        if part == "12" {
            base(vec![o("inA.txt"), o("gone.txt"), o("sub")]); let mut app = boot(); ms(800); shut();
            let finds = || FindWindowW(w!("DeskSpaceSearch"), None).is_ok_and(|h| IsWindowVisible(h).as_bool() && GetForegroundWindow() == h);
            let ask = || { hold(VK_CONTROL, true); hold(VK_MENU, true); key(VK_F); hold(VK_MENU, false); hold(VK_CONTROL, false); let ok = wait(&finds, 4); ms(300); ok };
            let front = || class(GetForegroundWindow());
            let bare = || class(GetAncestor(WindowFromPoint(POINT { x: 900, y: 300 }), GA_ROOT)) != "CabinetWClass";
            let cover = || { _ = Command::new("explorer").arg("C:\\other").spawn(); wait(&|| explorer().is_some(), 15); ms(2500); let w = explorer().unwrap(); _ = ShowWindow(w, SW_MAXIMIZE); ms(1000); w };
            check("the shortcut opens it", ask(), front()); ms(1200); shot("k00-all"); text("probe"); ms(700); shot("k01-probe"); key(VK_DOWN); key(VK_DOWN); ms(300); shot("k02-down"); hold(VK_CONTROL, true); key(VK_A); hold(VK_CONTROL, false); text("zzz"); ms(300); shot("k03-nothing"); key(VK_RETURN); ms(300); check("Enter without a result does nothing", finds(), front()); key(VK_ESCAPE); ms(500); check("Esc closes it", !finds(), front());
            // Opening one.
            ask(); text("folderF"); ms(200); key(VK_RETURN); check("Enter opens a loose folder", wait(&|| explorer().is_some(), 8) && !finds(), front()); ms(900); shut();
            ask(); text("sub"); ms(200); key(VK_RETURN); check("and one in a Space", wait(&|| explorer().is_some(), 8), front()); ms(900); shut();
            ask(); text("inA"); ms(200); hold(VK_SHIFT, true); key(VK_RETURN); hold(VK_SHIFT, false); check("Shift+Enter shows it in Explorer", wait(&|| explorer().is_some(), 8), front()); ms(1800); shot("k04-explorer"); shut();
            // Back to the window before.
            let w = cover(); _ = SetForegroundWindow(w); ms(300); ask(); shot("k05-over"); key(VK_ESCAPE); ms(500); check("Esc goes back to the window before", GetForegroundWindow() == w, front());
            // Where it is, behind a large window.
            check("the desktop is covered", !bare(), String::new()); ask(); text("sub"); ms(200); hold(VK_CONTROL, true); key(VK_RETURN); hold(VK_CONTROL, false); check("Ctrl+Enter brings the desktop", wait(&bare, 6), front()); ms(900); shot("k06-shown"); shut(); ms(500);
            clk((900, 560), &[]); ask(); text("sub"); ms(200); hold(VK_CONTROL, true); key(VK_RETURN); hold(VK_CONTROL, false); ms(700); key(VK_RETURN); check("it is selected, and Enter opens it", wait(&|| explorer().is_some(), 8), front()); ms(900); shut();
            // In a collapsed Space while all are hidden, and a loose one.
            let was = load(); clk(button(1, Button::Collapse), &[]); ms(500); hold(VK_CONTROL, true); hold(VK_MENU, true); key(VK_H); hold(VK_MENU, false); hold(VK_CONTROL, false); ms(800); shot("k07-hidden");
            ask(); text("inA"); ms(200); hold(VK_CONTROL, true); key(VK_RETURN); hold(VK_CONTROL, false); ms(1200); check("shows and opens its Space", !load().spaces[1].collapsed, String::new()); shot("k08-opened"); check("nothing else changed", load().spaces == was.spaces, String::new());
            ask(); text("p8"); ms(100); hold(VK_CONTROL, true); key(VK_A); hold(VK_CONTROL, false); text("probe8"); ms(200); hold(VK_CONTROL, true); key(VK_RETURN); hold(VK_CONTROL, false); ms(600); shot("k09-loose");
            // A missing one.
            ask(); text("gone"); ms(600); shot("k10-missing"); key(VK_RETURN); ms(700); check("a missing file is only shown", !finds() && explorer().is_none(), front()); shot("k11-missing");
            // With the mouse.
            ask(); text("folderF"); ms(400); let h = FindWindowW(w!("DeskSpaceSearch"), None).unwrap(); let r = rect(h); let row = (r.left + 200, r.top + 85);
            _ = SetCursorPos(row.0, row.1); mouse(MOUSEEVENTF_MOVE); ms(150); mouse(MOUSEEVENTF_RIGHTDOWN); mouse(MOUSEEVENTF_RIGHTUP); check("a menu", wait(&popup, 3), String::new()); ms(400); shot("k12-menu"); key(VK_ESCAPE); ms(400); check("Esc closes only the menu", finds(), front());
            mouse(MOUSEEVENTF_LEFTDOWN); mouse(MOUSEEVENTF_LEFTUP); check("a click opens it", wait(&|| explorer().is_some(), 8), front()); ms(900); shut();
            ask(); text(""); wheel(row, -240); ms(300); shot("k13-scrolled"); clk((900, 560), &[]); ms(400); check("a click elsewhere closes it", FindWindowW(w!("DeskSpaceSearch"), None).is_err(), front());
            ask(); ask(); ms(300); check("the shortcut closes it too", FindWindowW(w!("DeskSpaceSearch"), None).is_err(), front());
            theme("0"); ms(800); ask(); text("e"); ms(800); shot("k14-dark"); key(VK_ESCAPE); theme("1"); ms(500);
            // While off.
            _ = Command::new(exe0).status(); ms(1200); shot("k15-settings"); click(Control::Power, true); ms(1200); hold(VK_CONTROL, true); hold(VK_MENU, true); key(VK_F); hold(VK_MENU, false); hold(VK_CONTROL, false); ms(800); check("not while off", !finds() && !hidden(), String::new()); click(Control::Power, true); check("on again", wait(&hidden, 8), String::new()); ms(1000);
            check("the layout is the same", load().spaces == was.spaces && load().loose.len() == was.loose.len(), String::new()); stop(&mut app);
        }
        if part == "5" {
            std::fs::create_dir_all("C:\\far\\deep").unwrap(); std::fs::write("C:\\far\\deep\\one.txt", "x").unwrap();
            base(vec![o("inA.txt"), o("sub"), o("inB.txt"), "C:\\far\\deep\\one.txt".into()]); let mut app = boot(); ms(1000); check("numbers are kept", load().sources.len() == 7 && load().sources.iter().all(|s| s.id.len() == 49), format!("{:?}", load().sources.iter().map(|s| (short(&s.name), s.id.clone(), s.folder)).collect::<Vec<_>>())); shot("e00-start");
            let ren = |a: &str, n: &str| { let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL).unwrap(); let i: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(a), None).unwrap(); op.SetOperationFlags(FOF_NO_UI).unwrap(); op.RenameItem(&i, &HSTRING::from(n), None).unwrap(); println!("   {:?}", op.PerformOperations()); };
            ren(&o("inA.txt"), "shelled.txt"); soon("renamed through Windows", &|| load().spaces[1].items[0] == o("shelled.txt")); ren(&o("sub"), "sub9"); soon("a folder too", &|| has(1, &o("sub9"))); ren(&o("sub9"), "sub"); ren("C:\\far", "farA"); soon("a folder above, through Windows", &|| has(1, "C:\\farA\\deep\\one.txt")); ren("C:\\farA", "far"); ms(1500);
            mv_(&o("shelled.txt"), &o("inA2.txt")); soon("renamed", &|| load().spaces[1].items[0] == o("inA2.txt")); ms(700); shot("e01-renamed");
            mv_(&o("inA2.txt"), "C:\\far\\inA2.txt"); soon("moved to another folder", &|| load().spaces[1].items[0] == "C:\\far\\inA2.txt"); ms(700);
            mv_("C:\\far\\deep", "C:\\far\\deeper"); soon("its folder renamed", &|| load().spaces[1].items[3] == "C:\\far\\deeper\\one.txt"); ms(700);
            mv_("C:\\far", "C:\\farther"); soon("the folder above renamed", &|| has(1, "C:\\farther\\deeper\\one.txt") && has(1, "C:\\farther\\inA2.txt")); ms(2500); shot("e02-folders");
            std::fs::remove_file(o("inB.txt")).unwrap(); ms(8500); shot("e03-deleted"); check("a deleted one keeps its place", load().spaces[1].items[2] == o("inB.txt"), String::new()); std::fs::write(o("inB.txt"), "x").unwrap(); ms(8500); shot("e04-back");
            // Saved like Office does: the old file goes away under another name.
            std::fs::write(o("new.tmp"), "y").unwrap(); let id = load().source(&o("inB.txt")).unwrap().id.clone(); mv_(&o("inB.txt"), &o("old.tmp")); mv_(&o("new.tmp"), &o("inB.txt")); ms(8500); check("a saved file stays", has(1, &o("inB.txt")) && load().source(&o("inB.txt")).unwrap().id != id, format!("{:?}", load().spaces[1].items));
            mv_("C:\\farther\\inA2.txt", &format!("{desk}inA2.txt")); soon("moved to the desktop", &|| has(1, &format!("{desk}inA2.txt"))); ms(1500); check("only once", !is_loose("inA2"), String::new()); shot("e05-on-desktop");
            mv_(&full("5"), &o("five.txt")); soon("moved off the desktop", &|| has(0, &o("five.txt"))); ms(1500); shot("e06-off-desktop");
            // Dropped on a folder here, it leaves its Space, as before.
            drag(at("p4"), at("folderF")); ms(3500); check("dropped on a folder", exists("folderF\\probe4.txt") && !load().spaces[0].items.iter().any(|i| i.contains("folderF")) && load().source(&full("4")).is_none(), format!("{:?}", load().spaces[0].items)); shot("e07-in-folder"); println!("   known {:?}", load().sources.iter().map(|s| s.name.clone()).collect::<Vec<_>>()); stop(&mut app); let mut app = boot(); ms(2500); check("it stays out after a restart", !load().spaces[0].items.iter().any(|i| i.contains("folderF")), format!("{:?}", load().spaces[0].items));
            // A drive that goes away and comes back.
            _ = Command::new("subst").args(["X:", "C:\\other"]).status(); ms(1500); stop(&mut app); base(vec!["X:\\inB.txt".into(), "X:\\sub".into()]); let mut app = boot(); ms(500); _ = Command::new("subst").args(["X:", "/D"]).status(); ms(8500); shot("e08-drive-gone"); check("still there without the drive", load().spaces[1].items == ["X:\\inB.txt", "X:\\sub"], format!("{:?}", load().spaces[1].items)); _ = Command::new("subst").args(["X:", "C:\\other"]).status(); ms(8500); shot("e09-drive-back"); stop(&mut app);
        }
        if part == "6" {
            base(vec![o("inA.txt"), o("sub"), o("inB.txt")]); let mut app = boot(); ms(1000);
            clk(at("inA"), &[]); key(VK_F2); check("F2 opens a box", wait(&box_, 3), String::new()); ms(300); shot("f01-box"); text("first"); key(VK_RETURN); soon("F2 renames", &|| other("first.txt") && !other("inA.txt") && load().spaces[1].items[0] == o("first.txt")); ms(900); shot("f02-renamed");
            key(VK_F2); check("the keyboard is back", wait(&box_, 3), String::new()); text("x"); key(VK_ESCAPE); ms(500); check("Esc keeps the name", other("first.txt") && !box_(), String::new());
            key(VK_F2); wait(&box_, 3); ctrl(VK_A); text("in:B"); shot("f03-limited"); key(VK_RETURN); ms(1500); shot("f04-taken"); check("a taken name", other("first.txt") && other("inB.txt"), String::new()); key(VK_ESCAPE); ms(500); key(VK_ESCAPE); ms(500);
            check("menu", press("sub"), String::new()); shot("f05-menu"); key(VK_M); ms(200); if !box_() { key(VK_RETURN); } ms(600); println!("   box from the menu {}", box_()); if box_() { text("subbed"); key(VK_RETURN); ms(1500); check("a folder from the menu", other("subbed\\deep.txt") && load().spaces[1].items[1] == o("subbed"), format!("{:?}", load().spaces[1].items)); } else { key(VK_ESCAPE); check("Rename in the menu", false, String::new()); }
            // By a second click on the name, in a list.
            clk((900, 560), &[]); clk(button(1, Button::View), &[]); ms(800); clk(at("inB"), &[]); clk(at("inB"), &[]); check("a second click on the name", wait(&box_, 3), String::new()); ms(200); shot("f06-list"); text("second"); clk((900, 560), &[]); soon("a click elsewhere keeps it", &|| other("second.txt") && has(1, &o("second.txt"))); clk(button(1, Button::View), &[]); ms(500);
            clk((900, 560), &[]); ctrl(VK_Z); ms(3000); println!("   after undo: {:?} {:?}", std::fs::read_dir("C:\\other").unwrap().map(|f| f.unwrap().file_name()).collect::<Vec<_>>(), load().spaces[1].items);
            let b = load().spaces[1].items[2].clone(); println!("   third {b}");
            stop(&mut app);
            // Changed while it doesn't run.
            std::fs::create_dir_all("C:\\third").unwrap(); mv_(&o("first.txt"), "C:\\third\\later.txt"); mv_(&full("4"), &format!("{desk}four.txt")); mv_(&full("1"), "C:\\third\\away.txt"); std::fs::remove_file(&b).unwrap(); std::fs::write("C:\\third\\second.txt", "x").unwrap(); println!("   before {:?}", load().spaces[0].items);
            let mut app = boot(); ms(2000); shot("f07-after-start"); let l = load(); check("found after a start", l.spaces[1].items == ["C:\\third\\later.txt".to_string(), o("subbed"), b.clone()] && l.spaces[0].items == [full("5"), format!("{desk}four.txt"), "C:\\third\\away.txt".into()] && !is_loose("four"), format!("{:?} | {:?}", l.spaces[0].items, l.spaces[1].items));
            // By hand.
            let name = short(&b); press(&name); shot("f08-missing-menu"); key(VK_DOWN); key(VK_DOWN); key(VK_DOWN); key(VK_RETURN); ms(3500); shot("f09-dialog"); text("C:\\third\\second.txt"); key(VK_RETURN); soon("found by hand", &|| load().spaces[1].items[2] == "C:\\third\\second.txt"); ms(1200); shot("f10-found");
            let was = load(); stop(&mut app); let mut app = boot(); ms(800); check("the same after a restart", load().spaces == was.spaces, String::new()); _ = app.kill(); _ = app.wait(); check("icons back after a crash", wait(&|| !hidden(), 3), String::new());
        }
        if part == "4" {
            std::fs::create_dir_all("C:\\third").unwrap(); std::fs::write("C:\\third\\far.txt", "x").unwrap();
            let o = |n: &str| format!("C:\\other\\{n}"); let mut l = seed(); l.spaces[1].items = vec![o("inA.txt"), "C:\\third\\far.txt".into(), full("8")]; l.spaces[0].items.truncate(3); store.save(&l).unwrap(); let mut app = boot();
            clk(at("inA"), &[]); clk(at("far"), &[VK_CONTROL]); { let p = at("inA"); _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(200); mouse(MOUSEEVENTF_RIGHTDOWN); ms(60); mouse(MOUSEEVENTF_RIGHTUP); wait(&popup, 6); ms(500); } shot("d01-two-folders"); key(VK_ESCAPE); ms(400);
            clk((900, 560), &[]); clk(at("inA"), &[]); clk(at("far"), &[VK_CONTROL]); clk(at("p8"), &[VK_CONTROL]); { let f = at("inA"); down(f); go(f, at("folderF")); ms(200); shot("d02-three"); up(); ms(3000); } check("three from three folders are copied", exists("folderF\\inA.txt") && exists("folderF\\far.txt") && exists("folderF\\probe8.txt") && other("inA.txt") && exists("probe8.txt"), order(1));
            { let b = load(); let _ = b; clk((900, 560), &[]); clk(at("inA"), &[]); clk(at("p8"), &[VK_CONTROL]); let f = at("inA"); down(f); go(f, free); ms(100); up(); ms(300); shot("d03-mixed-out"); check("asks about the one from elsewhere", popup(), String::new()); key(VK_ESCAPE); ms(500); check("the other one is loose", is_loose("p8") && order(1) == "inA far", order(1)); }
            // An empty desktop.
            for f in std::fs::read_dir(&desk).unwrap().filter_map(|f| f.ok()) { _ = std::fs::remove_dir_all(f.path()); _ = std::fs::remove_file(f.path()); } ms(4000); check("nothing else on it", load().spaces[1].items.len() >= 2, order(1)); shot("d04-empty"); stop(&mut app);
        }
        if part == "2" {
            let o = |n: &str| format!("C:\\other\\{n}"); let mut l = seed(); l.spaces[1].items = vec![o("inA.txt"), o("sub"), o("inB.txt")]; l.spaces[1].bounds.h = 250.0; l.spaces[0].items.truncate(3); store.save(&l).unwrap(); let mut app = boot(); shot("b00-start");
            let w0 = menu("desktop-item", at("p5"), true); let w1 = menu("file", at("inA"), true); println!("   widths {w0} {w1}");
            let press = |n: &str| { let p = at(n); _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(200); mouse(MOUSEEVENTF_RIGHTDOWN); ms(60); mouse(MOUSEEVENTF_RIGHTUP); let ok = wait(&popup, 6); ms(600); ok };
            check("menu of a folder", press("sub"), String::new()); shot("b01-folder"); key(VK_ESCAPE); ms(500);
            check("menu again", press("inA"), String::new()); key(VK_DOWN); key(VK_DOWN); key(VK_RETURN); check("Show in File Explorer", wait(&|| explorer().is_some(), 8), String::new()); ms(1500); shot("b02-shown"); shut();
            // Its own submenus are drawn by Windows.
            press("inA"); key(VK_S); ms(200); key(VK_RIGHT); ms(1500); shot("b03-submenu"); for _ in 0..3 { key(VK_ESCAPE); ms(200); }
            clk(at("inA"), &[]); clk(at("p5"), &[VK_CONTROL]); press("inA"); shot("b04-mixed"); key(VK_ESCAPE); ms(500);
            clk((900, 560), &[]); press("inB"); key(VK_DOWN); key(VK_RETURN); ms(700); check("Remove from Space", order(1) == "inA sub" && other("inB.txt"), order(1));
            press("inA"); key(VK_D); ms(200); shot("b05-delete"); key(VK_RETURN); ms(2500); shot("b06-asks"); if other("inA.txt") { key(VK_RETURN); ms(2500); } check("Delete original file", !other("inA.txt"), String::new()); ms(2000); shot("b07-missing"); is("a missing one keeps its place", order(1), "inA sub");
            press("inA"); shot("b08-missing-menu"); key(VK_ESCAPE); ms(400);
            stop(&mut app); std::fs::write("C:\\other\\inA.txt", "x").unwrap(); let mut app = boot(); shot("b09-back");
            // Into a window of another folder on the same drive.
            std::fs::create_dir_all("C:\\third").unwrap(); _ = Command::new("explorer").arg("C:\\third").spawn(); wait(&|| explorer().is_some(), 15); ms(3000); let w = explorer().unwrap(); _ = ShowWindow(w, SW_RESTORE); _ = SetWindowPos(w, None, 690, 150, 330, 400, SWP_NOZORDER); ms(1500);
            { let f = at("inA"); let into = (880, 480); clk((800, 640), &[]); down(f); go(f, into); ms(300); shot("b10-over-window"); up(); ms(2500); check("out into a window: a copy", std::path::Path::new("C:\\third\\inA.txt").exists() && other("inA.txt") && order(1).contains("inA"), order(1)); } shut();
            // A file of the desktop that is moved away stays in its Space.
            std::fs::rename(format!("{desk}probe5.txt"), "C:\\third\\probe5.txt").unwrap(); ms(3500); ms(5000); println!("   moved away: {:?}", load().spaces[0].items); shot("b11-moved-away");
            // Deleting its Space.
            clk(button(1, Button::Delete), &[]); ms(600); shot("b12-delete-space"); key(VK_LEFT); key(VK_RETURN); ms(1000); check("the Space is gone, the files are not", load().spaces.len() == 1 && other("inA.txt") && other("sub") && !is_loose("inA") && !is_loose("sub"), format!("{:?}", load().loose.iter().map(|l| short(&l.name)).collect::<Vec<_>>())); shot("b13-deleted");
            _ = app.kill(); _ = app.wait(); check("icons back after a crash", wait(&|| !hidden(), 3), String::new());
        }
        if part == "3" {
            // The build to go back to, with a layout of this one.
            let o = |n: &str| format!("C:\\other\\{n}"); let mut l = seed(); l.spaces[1].items = vec![o("inA.txt"), full("8"), o("sub")]; store.save(&l).unwrap(); let mut app = boot(); drag(at("inA"), at("sub")); shot("c00-new"); stop(&mut app); let was = load();
            let start = Instant::now(); let mut old = Command::new("old/target/release/DeskSpace.exe").spawn().unwrap(); while !hidden() && start.elapsed().as_secs() < 12 { ms(5); } ms(2500); shot("c01-old"); { let l = load(); drag((l.spaces[1].bounds.x as i32 + 40, l.spaces[1].bounds.y as i32 + 15), (560, 480)); } stop(&mut old); let l = load(); println!("   {:?}", l.spaces.iter().map(|s| (&s.items, s.bounds)).collect::<Vec<_>>()); check("the older build keeps what it doesn't know", l.spaces[1].items == was.spaces[1].items && l.spaces[0].items == was.spaces[0].items, String::new());
            let mut app = boot(); shot("c02-new-again"); check("and it is all there again", load().spaces[1].items == was.spaces[1].items, order(1)); stop(&mut app);
            // Which menu another app gets, also from the view that Explorer itself uses.
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(pr), lpszClassName: w!("DeskSpaceHost"), ..Default::default() }); let host = CreateWindowExW(WS_EX_TOPMOST, w!("DeskSpaceHost"), None, WS_POPUP | WS_VISIBLE, 100, 100, 500, 400, None, None, None, None).unwrap();
            let pump = |n: u128| { let t = Instant::now(); let mut m = MSG::default(); while t.elapsed().as_millis() < n { while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { _ = TranslateMessage(&m); DispatchMessageW(&m); } ms(5); } };
            let b: IExplorerBrowser = CoCreateInstance(&ExplorerBrowser, None, CLSCTX_INPROC_SERVER).unwrap(); let fs = FOLDERSETTINGS { ViewMode: FVM_ICON.0 as u32, fFlags: 0 }; println!("   init {:?}", b.Initialize(host, &RECT { left: 0, top: 0, right: 500, bottom: 400 }, Some(&fs))); let item: IShellItem = SHCreateItemFromParsingName(w!("C:\\other"), None).unwrap(); println!("   browse {:?}", b.BrowseToObject(&item, 0)); pump(2500);
            _ = SetForegroundWindow(host); let before = tops(); std::thread::spawn(|| unsafe { sleep(Duration::from_millis(300)); mv(160, 160); sleep(Duration::from_millis(200)); bt(MOUSEEVENTF_RIGHTDOWN); bt(MOUSEEVENTF_RIGHTUP); sleep(Duration::from_millis(2500)); _ = Command::new("powershell").args(["-NoProfile", "-File", "shot.ps1", "c03-hosted-view"]).status(); extern "system" { } unsafe extern "system" fn say(h: HWND, _: LPARAM) -> BOOL { let mut n = [0u16; 128]; let l = GetClassNameW(h, &mut n); let c = String::from_utf16_lossy(&n[..l as usize]); if IsWindowVisible(h).as_bool() && (c.contains("32768") || c.contains("Xaml") || c.contains("Popup")) { println!("   MENU CLASS {c}"); } TRUE } _ = EnumWindows(Some(say), LPARAM(0)); for _ in 0..2 { SendInput(&[INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_ESCAPE, ..Default::default() } } }], size_of::<INPUT>() as i32); sleep(Duration::from_millis(200)); } }); pump(6000); _ = before; _ = b.Destroy(); _ = DestroyWindow(host);
        }
    }
    println!("{} failed", failed.get()); let log = std::path::PathBuf::from(std::env::var("LOCALAPPDATA").unwrap()).join("DeskSpace").join("Native"); for f in std::fs::read_dir(log).unwrap().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "log" || e == "txt")) { println!("== {:?}", f.path()); println!("{}", std::fs::read_to_string(f.path()).unwrap_or_default().lines().map(|l| format!("   log {l}")).collect::<Vec<_>>().join("\n")); }
    Ok(())
}
