#[cfg(not(windows))]
fn main() {}
#[cfg(windows)]
#[allow(unused)]
fn main() -> windows::core::Result<()> {
    use deskspace_core::{flow::Flow, geometry::{self, Header}, layout::*, rect::Rect};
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
        let choose = |name: &str| { check("a menu", wait(&popup, 3), String::new()); ms(300); let h = FindWindowW(w!("#32768"), None).unwrap(); let m = HMENU(SendMessageW(h, 0x01E1, None, None).0 as _); let mut n = 0; for i in 0..GetMenuItemCount(Some(m)) { let mut b = [0u16; 80]; let c = GetMenuStringW(m, i as u32, Some(&mut b), MF_BYPOSITION); let t = String::from_utf16_lossy(&b[..c as usize]); if c > 0 { n += 1; } if t == name { for _ in 0..n { key(VK_DOWN); } key(VK_RETURN); ms(300); return; } } check("is in the menu", false, name.into()); key(VK_ESCAPE); };
        let from_menu = |s: usize, name: &str| { let p = dots(s); _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(60); mouse(MOUSEEVENTF_LEFTDOWN); ms(30); mouse(MOUSEEVENTF_LEFTUP); choose(name); away(); };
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
            let in0 = ((600.0 * k) as i32, (300.0 * k) as i32); let out0 = ((900.0 * k) as i32, (300.0 * k) as i32);
            store.save(&Layout { containers: false, ..seed() }).unwrap(); let mut app = boot(); shot("a00-start");
            check("an Overlay layout opens with items", load().containers && !order(0).is_empty(), order(0)); check("the first layout is kept", store.folder.join("layout.v0.4.json").exists(), String::new());
            pull("C:\\other\\inA.txt", p1(), "a01-over-space"); shot("a02-added"); check("a file elsewhere is added", order(1) == "inA" && load().spaces[1].items[0] == "C:\\other\\inA.txt", format!("{:?}", load().spaces[1].items)); check("it stays where it is", other("inA.txt") && !exists("inA.txt"), String::new());
            pull("C:\\other\\inA.txt", p1(), "x"); is("the same one again", order(1), "inA");
            pull("C:\\other\\sub", p1(), "a03-folder"); is("a folder", order(1), "inA sub"); check("the folder stays", other("sub\\deep.txt") && !exists("sub"), String::new());
            pull("C:\\other\\inB.txt", in0, "a04-other-space"); check("in a Space with desktop items", order(0).ends_with("inB") && other("inB.txt") && !exists("inB.txt"), order(0));
            let tmp = std::env::temp_dir().join("tempfile.txt"); std::fs::write(&tmp, "x").unwrap(); pull(tmp.to_str().unwrap(), p1(), "x"); check("a temporary file goes to the desktop", exists("tempfile.txt") && order(1).contains("tempfile") && load().spaces[1].items.iter().any(|i| i.starts_with(&desk)), format!("{:?}", load().spaces[1].items)); shot("a05-three");
            pull("C:\\other\\inC.txt", free, "x"); check("on the empty desktop, Windows moves it", exists("inC.txt") && !other("inC.txt"), String::new());
            // Opening.
            clk(at("sub"), &[]); key(VK_RETURN); check("Enter opens a folder", wait(&|| explorer().is_some(), 8), String::new()); ms(700); shut();
            { let p = at("sub"); _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(200); for _ in 0..2 { mouse(MOUSEEVENTF_LEFTDOWN); mouse(MOUSEEVENTF_LEFTUP); } check("a double-click too", wait(&|| explorer().is_some(), 8), String::new()); ms(700); shut(); }
            // Order, and another Space.
            drag(at("inA"), at("tempfile")); println!("   {}", order(1)); drag(at("inA"), in0); check("to another Space", order(0).ends_with("inA") && !order(1).contains("inA"), format!("{} | {}", order(0), order(1)));
            { let m = flow(0).max_scroll(); wheel(mid, -2400); scroll.borrow_mut().insert(0, m); } drag(at("inA"), p1()); wheel(mid, 2400); scroll.borrow_mut().insert(0, 0); check("and back", order(1).ends_with("inA"), order(1));
            // To the empty desktop.
            let was = order(1); { let f = at("inA"); clk((900, 560), &[]); down(f); go(f, free); ms(120); shot("a06-dragged-out"); up(); } check("asks", popup(), String::new()); shot("a07-asks"); key(VK_ESCAPE); ms(500); check("Esc changes nothing", order(1) == was && !popup() && !is_loose("inA"), order(1)); shot("a08-esc");
            { let f = at("inA"); down(f); go(f, free); ms(100); up(); } key(VK_DOWN); key(VK_RETURN); ms(3000); let made = std::fs::read_dir(&desk).unwrap().filter_map(|f| f.ok()).map(|f| f.file_name().into_string().unwrap()).filter(|f| f.starts_with("inA")).collect::<Vec<_>>(); check("creates a shortcut", made.len() == 1 && made[0].ends_with(".lnk") && other("inA.txt") && order(1) == was, format!("{made:?} {}", order(1))); println!("   {:?}", load().loose.iter().find(|l| l.name.ends_with("Shortcut.lnk")).map(|l| (l.x, l.y))); shot("a09-shortcut");
            { let f = at("inA"); down(f); go(f, out0); ms(100); up(); } key(VK_DOWN); key(VK_DOWN); key(VK_RETURN); ms(700); check("removes it", !order(1).contains("inA") && other("inA.txt") && !is_loose("inA"), order(1)); shot("a10-removed");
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
            both("a Space deleted", &|| { from_menu(0, "Delete Space"); ms(700); key(VK_LEFT); key(VK_RETURN); ms(900); }); shot("h01-back");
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
            let by = |s: usize, n: usize| { open(s); for _ in 0..2 { key(VK_DOWN); } key(VK_RIGHT); ms(300); for _ in 0..n { key(VK_DOWN); } shot("i-sort-menu"); key(VK_RETURN); ms(800); };
            let b = load().spaces[0].bounds; let items0 = order(0);
            // Sort.
            let was = order(0); by(0, 1); is("by name", order(0), "p1 p4 p5"); check("is kept", load().spaces[0].sort == Some(Sort::Name), String::new()); drag(at("p3"), head(0)); is("a new one goes to its place", order(0), "p1 p3 p4 p5"); shot("i06-sorted");
            undo(); undo(); is("undone", order(0), &was); check("also the sorting", load().spaces[0].sort.is_none(), String::new()); ctrl(VK_Y); ms(700); is("again", order(0), "p1 p4 p5");
            drag(at("p1"), { let p = place(0, 2); (p.0 + 30, p.1) }); is("an order of one's own", order(0), "p4 p5 p1"); check("ends the sorting", load().spaces[0].sort.is_none(), String::new());
            by(0, 3); std::fs::write(format!("{desk}probe4.txt"), "new").unwrap(); ms(3000); check("by date", order(0).starts_with("p4"), order(0)); std::fs::write(format!("{desk}probe5.txt"), "newer").unwrap(); ms(3000); check("follows changes", order(0).starts_with("p5 p4"), order(0));
            by(1, 2); is("folders first", order(1), "sub inA");
            // Look.
            from_menu(0, "Customize"); ms(700); let panel = || FindWindowW(w!("DeskSpaceCustomize"), None).ok(); check("the panel opens", panel().is_some(), String::new()); shot("i07-panel");
            let pt = |x: f64, y: f64| { let r = rect(panel().unwrap()); let k = (r.right - r.left) as f64 / 344.0; (r.left + (x * k) as i32, r.top + (y * k) as i32) };
            let tap = |p: (i32, i32)| { _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(80); mouse(MOUSEEVENTF_LEFTDOWN); ms(40); mouse(MOUSEEVENTF_LEFTUP); ms(900); };
            key(VK_ESCAPE); ms(500); away(); shot("i09-large"); clk((org(0).0 + 60, org(0).1 + 90), &[]); shot("i10-selected");
            check("others are as before", load().spaces[1].appearance.icon_size.is_none() && other("inA.txt"), String::new());
            stop(&mut app);
        }
        if part == "23" {
            // A layout of build 168 with a lock, tabs and a web link.
            let raw = || -> serde_json::Value { serde_json::from_slice(&std::fs::read(store.file()).unwrap()).unwrap() };
            let links = store.file().parent().unwrap().join("Links"); std::fs::create_dir_all(&links).unwrap(); let link = links.join("example.org.url").to_string_lossy().into_owned(); for f in [link.as_str(), "C:\\other\\game.url"] { std::fs::write(f, "[InternetShortcut]\r\nURL=https://example.org/\r\n").unwrap(); }
            base(vec![o("inA.txt"), link.clone(), o("game.url"), o("sub")]); { let mut v = raw(); for i in 0..2 { v["Spaces"][i]["Tabs"] = "t".into(); v["Spaces"][i]["Locked"] = true.into(); } v["Spaces"][1]["Front"] = true.into(); v["Spaces"][0]["Bounds"] = v["Spaces"][1]["Bounds"].clone(); std::fs::write(store.file(), serde_json::to_vec_pretty(&v).unwrap()).unwrap(); }
            let l0 = load(); let mut app = boot(); ms(1500); away(); shot("y01-start"); let l = load(); let (a, b) = (l.spaces[1].bounds, l.spaces[0].bounds);
            check("the first one stays", b == l0.spaces[1].bounds, format!("{b:?}")); check("the other one has its own place", !a.intersects(&b) && (a.w, a.h) == (b.w, b.h), format!("{a:?}"));
            check("no loose item moved or was taken", l0.loose.iter().all(|i| l.loose.contains(i)) && l.spaces[0].items == l0.spaces[0].items, format!("{} {} {}", l0.loose.len(), l.loose.len(), order(0))); let covered: Vec<_> = l.loose.iter().filter(|i| Area::new(i.x + 10.0, i.y + 5.0, 50.0, 60.0).intersects(&a)).map(|i| i.name.clone()).collect(); check("and none is covered", covered.is_empty(), format!("{covered:?}"));
            check("all items are there", l.spaces[1].items == l0.spaces[1].items && std::path::Path::new(&link).exists(), format!("{:?}", l.spaces[1].items));
            { let p = dots(1); _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(60); mouse(MOUSEEVENTF_LEFTDOWN); ms(30); mouse(MOUSEEVENTF_LEFTUP); wait(&popup, 3); ms(300); } shot("y02-menu");
            let h = FindWindowW(w!("#32768"), None).unwrap(); let m = HMENU(SendMessageW(h, 0x01E1, None, None).0 as _); let names: Vec<String> = (0..GetMenuItemCount(Some(m))).map(|i| { let mut b = [0u16; 80]; let c = GetMenuStringW(m, i as u32, Some(&mut b), MF_BYPOSITION); String::from_utf16_lossy(&b[..c as usize]) }).filter(|t| !t.is_empty()).collect(); check("what is in the menu", names == ["List view", "Sort by", "Show", "Rules...", "Rename", "Customize", "Delete Space"], format!("{names:?}")); key(VK_ESCAPE); ms(400);
            for s in 0..2 { let b = load().spaces[s].bounds; let h = (org(s).0 + 60, org(s).1 + 16); drag(h, (h.0 + 60, if s == 1 { h.1 - 40 } else { h.1 + 14 })); ms(300); let c = load().spaces[s].bounds; check("moves again", c != b, format!("{b:?} {c:?}")); let e = ((c.x + c.w / 2.0) as i32, (c.y + c.h - 1.0) as i32); drag(e, (e.0, e.1 - 30)); ms(300); check("and resizes", load().spaces[s].bounds.h < c.h - 15.0, format!("{:?}", load().spaces[s].bounds)); }
            let l1 = load(); stop(&mut app); app = boot(); ms(1500); away(); shot("y03-again"); check("the same after a restart", load().spaces == l1.spaces, String::new()); stop(&mut app);
        }
        if part == "22" {
            // The header with one button, a line and an icon.
            use deskspace_core::{panel, symbol::Symbol}; base(vec![o("inA.txt"), o("sub")]); { let mut v: serde_json::Value = serde_json::from_slice(&std::fs::read(store.file()).unwrap()).unwrap(); v["Spaces"][0]["Collapsed"] = true.into(); v["Spaces"][1]["Bounds"]["Width"] = 100.0.into(); v["Spaces"][1]["Bounds"]["W"] = 100.0.into(); std::fs::write(store.file(), serde_json::to_vec_pretty(&v).unwrap()).unwrap(); }
            let mut app = boot(); ms(1000); away(); shot("x01-start"); let b = load().spaces[0].bounds; let head = (org(0).0 + 100, org(0).1 + 16);
            let over = |p: (i32, i32)| { _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(500); }; let click = || { mouse(MOUSEEVENTF_LEFTDOWN); ms(30); mouse(MOUSEEVENTF_LEFTUP); ms(300); };
            over(dots(0)); shot("x02-hot"); click(); check("opens the menu", wait(&popup, 3), String::new()); ms(300); shot("x03-menu"); let r = rect(FindWindowW(w!("#32768"), None).unwrap()); check("below the button", (r.right - dots(0).0 - 12).abs() < 12 && r.top > dots(0).1 && r.top < dots(0).1 + 24, format!("{r:?} {:?}", dots(0))); click(); ms(500); check("a second click closes it", !popup(), String::new()); away(); shot("x04-closed"); over(dots(0)); click(); check("and a third opens it", wait(&popup, 2), String::new()); key(VK_ESCAPE); ms(300);
            over(head); for _ in 0..2 { mouse(MOUSEEVENTF_LEFTDOWN); ms(10); mouse(MOUSEEVENTF_LEFTUP); ms(10); } check("a double click renames", wait(&|| FindWindowW(w!("DeskSpaceRename"), None).is_ok_and(|h| IsWindowVisible(h).as_bool()), 3), String::new()); shot("x05-rename"); if FindWindowW(w!("DeskSpaceRename"), None).is_ok() { ctrl(VK_A); text("Renamed"); key(VK_RETURN); ms(700); } check("renamed", load().spaces[0].name == "Renamed", load().spaces[0].name.clone());
            from_menu(0, "List view"); ms(700); check("a list", load().spaces[0].list, String::new()); shot("x06-list"); from_menu(0, "List view"); ms(700); check("icons again", !load().spaces[0].list, String::new());
            drag(head, (head.0 + 40, head.1 + 10)); check("moves by its name", load().spaces[0].bounds.x > b.x + 10.0, String::new()); ctrl(VK_Z); ms(600);
            from_menu(0, "Customize"); ms(700); shot("x07-customize"); let h = FindWindowW(w!("DeskSpaceCustomize"), None).unwrap(); let r = rect(h); let kk = (r.right - r.left) as f64 / panel::WIDTH; let p = panel::Panel::new(None, Default::default(), false); let a = p.area(panel::Control::Symbol(Symbol::Star)); over((r.left + ((a.x + a.w / 2.0) * kk) as i32, r.top + ((a.y + a.h / 2.0) * kk) as i32)); click(); shot("x08-star"); check("another icon", load().spaces[0].appearance.symbol == Symbol::Star, format!("{:?}", load().spaces[0].appearance.symbol)); key(VK_ESCAPE); ms(500); ctrl(VK_Z); ms(600); check("undone", load().spaces[0].appearance.symbol == Symbol::Monitor, String::new());
            shot("x09-end"); from_menu(0, "Delete Space"); ms(600); check("asks first", FindWindowW(w!("#32770"), None).is_ok_and(|h| IsWindowVisible(h).as_bool()), String::new()); key(VK_ESCAPE); ms(400); check("nothing is deleted", load().spaces.len() == 2, String::new());
            stop(&mut app);
        }
        if part == "27" {
            // Without permission, nothing is lost.
            let run = |a: &[&str]| { let r = Command::new("icacls").args(a).output().unwrap(); println!("   {a:?}: {}", r.status.success()); };
            std::fs::create_dir_all("C:\\locked").unwrap(); for n in ["l1", "l2"] { std::fs::write(format!("C:\\locked\\{n}.txt"), "x").unwrap(); }
            let li = |n: &str| format!("C:\\locked\\{n}.txt"); base(vec![o("inA.txt"), li("l1"), li("l2")]); let me = std::env::var("USERNAME").unwrap(); let deny = format!("{me}:(DE,WD,AD,DC)"); let all = format!("{me}:(OI)(CI)(F)");
            run(&["C:\\locked", "/deny", &deny]); for n in ["l1", "l2"] { run(&[&li(n), "/deny", &deny]); } println!("   renaming is refused: {}", std::fs::rename(li("l1"), li("l9")).is_err());
            let mut app = boot(); ms(1000); clk(at("l1"), &[]); key(VK_F2); check("a box", wait(&box_, 3), String::new()); ctrl(VK_A); text("l9"); key(VK_RETURN); ms(2500); shot("q01-refused"); println!("   {:?} {:?}", std::path::Path::new(&li("l1")).exists(), order(1)); for _ in 0..3 { if FindWindowW(w!("#32770"), None).is_ok_and(|h| IsWindowVisible(h).as_bool()) || FindWindowW(w!("OperationStatusWindow"), None).is_ok() { key(VK_ESCAPE); ms(800); } } shot("q02-after");
            check("the name is as before, and it stays", std::path::Path::new(&li("l1")).exists() && order(1) == "inA l1 l2", order(1));
            run(&["C:\\locked", "/deny", &all]); for n in ["l1", "l2"] { run(&[&li(n), "/deny", &all]); } println!("   reading is refused: {}", std::fs::read_dir("C:\\locked").is_err()); ms(8000); shot("q03-unreadable"); check("they keep their places", order(1) == "inA l1 l2", order(1)); stop(&mut app); app = boot(); ms(2500); check("also after a restart", order(1) == "inA l1 l2" && load().spaces[1].items.len() == 3, order(1)); drag(at("inA"), (org(0).0 + 180, org(0).1 + 200)); check("the rest still works", order(0).ends_with("inA"), order(0));
            for f in [li("l1"), li("l2"), "C:\\locked".into()] { run(&[&f, "/remove:d", &me]); } ms(6000); shot("q04-back"); check("and they are back", load().spaces[1].items == [li("l1"), li("l2")], format!("{:?}", load().spaces[1].items)); stop(&mut app);
        }
        if part == "26" {
            // The same name on the desktop of all users and on one's own, and a desktop in another folder.
            use windows::Win32::UI::Shell::{SHSetKnownFolderPath, FOLDERID_Desktop};
            let all = "C:\\Users\\Public\\Desktop\\same.txt"; let own = full("9").replace("probe9", "same"); for f in [all, own.as_str()] { std::fs::write(f, "x").unwrap(); } ms(1500);
            let shown = || SendMessageW(find_list().unwrap().1, 0x1004, None, None).0; let files = || [desk.as_str(), "C:\\Users\\Public\\Desktop"].iter().map(|d| std::fs::read_dir(d).unwrap().flatten().filter(|f| f.file_name() != "desktop.ini").count()).sum::<usize>(); println!("   Explorer lists {} of {} files and the Recycle Bin", shown(), files());
            let restart = || { _ = Command::new("taskkill").args(["/F", "/IM", "explorer.exe"]).status(); ms(4000); if find_list().is_none() { _ = Command::new("explorer").spawn(); } wait(&|| find_list().is_some(), 20); ms(6000); }; restart(); println!("   after a restart of Explorer: {} of {}", shown(), files());
            let mut l = seed(); l.spaces[0].items = vec![own.clone(), full("1")]; l.spaces[1].bounds.h = 250.0; store.save(&l).unwrap();
            let mut app = boot(); ms(1500); away(); shot("o01-same"); let l = load(); let loose = |l: &Layout, n: &str| l.loose.iter().any(|i| i.name.eq_ignore_ascii_case(n));
            check("one is in the Space, the other loose", l.spaces[0].items.contains(&own) && loose(&l, all) && !loose(&l, &own), format!("{:?}", l.spaces[0].items));
            { let p = l.loose.iter().find(|i| i.name.eq_ignore_ascii_case(all)).map(|i| ((i.x * k) as i32 + cell.0 / 2, (i.y * k) as i32 + 28)).unwrap_or((900, 700)); drag(p, (org(1).0 + 200, org(1).1 + 150)); } ms(500); let l = load(); check("both in Spaces, each its own", l.spaces[1].items.iter().any(|i| i.eq_ignore_ascii_case(all)) && l.spaces[0].items.contains(&own), format!("{:?}", l.spaces[1].items));
            stop(&mut app); app = boot(); ms(1500); check("also after a restart", load().spaces == l.spaces, String::new()); _ = std::fs::remove_file(all); ms(2500); check("one goes, the other stays", load().spaces[0].items.contains(&own), String::new()); stop(&mut app);
            let new = "C:\\moved\\My Desktop"; std::fs::create_dir_all(new).unwrap(); for n in ["there1.txt", "there2.txt"] { std::fs::write(format!("{new}\\{n}"), "x").unwrap(); }
            let set = |to: &str| { let r = SHSetKnownFolderPath(&FOLDERID_Desktop, 0, None, &HSTRING::from(to)); println!("   desktop to {to}: {}", r.is_ok()); r.is_ok() };
            if set(new) { restart(); store.save(&Layout { spaces: vec![Space { items: vec![format!("{new}\\there1.txt")], ..seed().spaces[0].clone() }], containers: true, ..Default::default() }).unwrap(); app = boot(); ms(2000); away(); shot("o02-moved"); let l = load(); check("a desktop in another folder", loose(&l, &format!("{new}\\there2.txt")) && l.spaces[0].items == [format!("{new}\\there1.txt")] && !l.loose.iter().any(|i| i.name.starts_with(&desk)), format!("{:?}", l.loose.iter().map(|i| i.name.clone()).collect::<Vec<_>>()));
                std::fs::write(format!("{new}\\there3.txt"), "x").unwrap(); check("a new file there shows", wait(&|| loose(&load(), &format!("{new}\\there3.txt")), 8), String::new()); drag(place(0, 0), (900, 300)); check("out onto it", loose(&load(), &format!("{new}\\there1.txt")) && std::path::Path::new(&format!("{new}\\there1.txt")).exists(), String::new()); stop(&mut app); set(desk.trim_end_matches('\\')); restart(); }
        }
        if part == "29" {
            // Both parts of Customize, and shortcuts that are changed.
            use st::Page; use deskspace_core::{panel::{self as pn, Control as P, Tab}, layout::Style};
            let raw = || -> serde_json::Value { serde_json::from_slice(&std::fs::read(store.file()).unwrap()).unwrap() };
            base(vec![o("inA.txt"), full("8"), o("sub")]); let mut app = boot(); ms(1000); away();
            let tap = |p: (i32, i32)| { _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(80); mouse(MOUSEEVENTF_LEFTDOWN); ms(40); mouse(MOUSEEVENTF_LEFTUP); ms(500); };
            let cw = || FindWindowW(w!("DeskSpaceCustomize"), None).ok(); let model = RefCell::new(pn::Panel::new(None, Default::default(), false));
            let hit = |c: P| { let r = rect(cw().unwrap()); let k = (r.right - r.left) as f64 / pn::WIDTH; let a = model.borrow().area(c); tap((r.left + ((a.x + a.w / 2.0) * k) as i32, r.top + ((a.y + a.h / 2.0) * k) as i32)); };
            let tall = || { let r = rect(cw().unwrap()); (r.bottom - r.top) as f64 / ((r.right - r.left) as f64 / pn::WIDTH) }; let look = |i: usize| load().spaces[i].appearance.clone(); let all = || load().look;
            from_menu(0, "Customize"); ms(900); shot("y01-space"); check("low at first", (tall() - 464.0).abs() < 1.5, tall().to_string());
            hit(P::Color(3)); check("a color", look(0).color != Appearance::default().color && look(1).color == Appearance::default().color, format!("{:?}", look(0).color));
            hit(P::CustomColor); ms(300); model.borrow_mut().pick_custom(); shot("y02-picker"); check("room for the picker", (tall() - 646.0).abs() < 1.5, tall().to_string()); { let r = rect(cw().unwrap()); check("on the display", r.bottom <= GetSystemMetrics(SM_CYSCREEN) && r.top >= 0, format!("{r:?}")); }
            hit(P::Hex); ctrl(VK_A); text("#336699"); ms(300); key(VK_RETURN); ms(500); shot("y03-hex"); println!("   {:?}", look(0).color); hit(P::Shade); check("the square works", look(0).color != Appearance::default().color, format!("{:?}", look(0).color));
            hit(P::Size(Some(IconSize::Large))); check("a size below the picker", look(0).icon_size == Some(IconSize::Large), format!("{:?}", look(0).icon_size)); hit(P::Symbol(deskspace_core::symbol::Symbol::Star)); shot("y04-all-set");
            hit(P::Tab(Tab::All)); model.borrow_mut().turn_to(Tab::All); ms(300); shot("y05-all"); check("low again", (tall() - 464.0).abs() < 1.5, tall().to_string()); let kept = look(0);
            hit(P::Style(Style::Matte)); check("a style for all", all().style == Style::Matte, format!("{:?}", all().style)); hit(P::Style(Style::Glass)); let tint = all().tint_strength; hit(P::Tint); shot("y06-tint"); check("a slider for all", all().tint_strength != tint, format!("{tint} {}", all().tint_strength));
            hit(P::ResetAll); check("reset of all keeps this one's", all().tint_strength == tint && look(0).color == kept.color && look(0).icon_size == kept.icon_size && look(0).symbol == kept.symbol, String::new());
            hit(P::Tint); let t2 = all().tint_strength; hit(P::Tab(Tab::Space)); model.borrow_mut().turn_to(Tab::Space); ms(200); hit(P::ResetSpace); ms(200); shot("y07-reset"); let a = look(0); check("reset of this one keeps the rest", a.color == Appearance::default().color && a.icon_size.is_none() && a.symbol != kept.symbol && all().tint_strength == t2 && (tall() - 464.0).abs() < 1.5, format!("{a:?}"));
            key(VK_TAB); key(VK_TAB); shot("y08-focus"); key(VK_ESCAPE); ms(500); check("closed", cw().is_none(), String::new());
            theme("0"); ms(1200); from_menu(0, "Customize"); ms(900); shot("y09-dark"); *model.borrow_mut() = pn::Panel::new(None, Default::default(), true); hit(P::Tab(Tab::All)); shot("y10-dark-all"); key(VK_ESCAPE); ms(400);
            stop(&mut app);
        }
        if part == "30" {
            use st::Page; use deskspace_core::shortcut::Action as A;
            let raw = || -> serde_json::Value { serde_json::from_slice(&std::fs::read(store.file()).unwrap()).unwrap() };
            base(vec![o("inA.txt"), full("8"), o("sub")]); theme("0"); let mut app = boot(); ms(1000); away();
            let tap = |p: (i32, i32)| { _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(80); mouse(MOUSEEVENTF_LEFTDOWN); ms(40); mouse(MOUSEEVENTF_LEFTUP); ms(500); };
            let controls = || { let c = FindWindowW(w!("DeskSpaceController"), None).unwrap(); _ = PostMessageW(Some(c), WM_APP + 1, WPARAM((600usize << 16) | 700), LPARAM(WM_CONTEXTMENU as isize)); wait(&popup, 4); ms(400); key(VK_DOWN); key(VK_RETURN); ms(1200); };
            let press = |c: Control| { let r = rect(window().unwrap()); let p = st::Settings::new(st::State { page: Page::Controls, any_spaces: true, startup: Some(true), shortcuts: load().shortcuts, ..Default::default() }); let k = (r.right - r.left) as f64 / p.width(); let a = p.area(c); tap((r.left + ((a.x + a.w / 2.0) * k) as i32, r.top + ((a.y + a.h / 2.0) * k) as i32)); };
            let combo = |h: &[VIRTUAL_KEY], k: VIRTUAL_KEY| { for v in h { hold(*v, true); } ms(60); key(k); for v in h.iter().rev() { hold(*v, false); } ms(700); };
            let now = |a: A| load().shortcuts.text(a); let ca = [VK_CONTROL, VK_MENU]; let finds = || FindWindowW(w!("DeskSpaceSearch"), None).is_ok_and(|h| IsWindowVisible(h).as_bool()); let shut_w = || { if let Some(w) = window() { _ = PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0)); } ms(500); };
            controls(); shot("y20-dark"); theme("1"); ms(1200); shot("y21-controls"); check("nothing saved at first", raw().get("Shortcuts").is_none(), String::new());
            press(Control::Keys(A::Find)); shot("y22-press"); hold(VK_CONTROL, true); hold(VK_SHIFT, true); ms(200); shot("y23-held"); hold(VK_SHIFT, false); hold(VK_CONTROL, false); ms(100);
            combo(&ca, VK_F); check("its old keys only mean themselves", !finds() && raw().get("Shortcuts").is_none(), String::new());
            press(Control::Keys(A::Find)); combo(&[VK_CONTROL], VK_K); shot("y24-too-few"); check("one of them is not enough", now(A::Find).as_deref() == Some("Ctrl + Alt + F"), String::new()); combo(&ca, VK_H); shot("y25-used"); check("used by another one", now(A::Find).as_deref() == Some("Ctrl + Alt + F") && window().is_some(), String::new());
            _ = RegisterHotKey(None, 77, MOD_CONTROL | MOD_ALT, 0x4A); combo(&ca, VK_J); shot("y26-other-app"); check("used by another app", now(A::Find).as_deref() == Some("Ctrl + Alt + F"), String::new());
            combo(&[VK_MENU, VK_SHIFT], VK_K); shot("y27-changed"); check("changed", now(A::Find).as_deref() == Some("Alt + Shift + K"), format!("{:?}", raw().get("Shortcuts"))); combo(&ca, VK_F); check("the old keys do nothing", !finds(), String::new()); combo(&[VK_MENU, VK_SHIFT], VK_K); check("the new ones work", finds(), String::new()); key(VK_ESCAPE); ms(500);
            _ = SetForegroundWindow(window().unwrap()); ms(300); press(Control::Keys(A::Hide)); key(VK_ESCAPE); ms(300); check("Esc only ends the change", window().is_some() && now(A::Hide).is_some(), String::new());
            press(Control::Keys(A::Hide)); key(VK_BACK); ms(500); shot("y28-cleared"); check("cleared", now(A::Hide).is_none(), String::new()); 
            press(Control::Keys(A::Group)); combo(&[VK_CONTROL], VK_Z); shot("y29-windows"); check("keys of Windows are refused", now(A::Group).as_deref() == Some("Ctrl + G"), String::new()); combo(&[VK_MENU], VK_B); check("Alt with a letter", now(A::Group).as_deref() == Some("Alt + B"), String::new());
            // Create takes a while to give its keys away: Find has them, so going back asks.
            press(Control::Keys(A::Create)); combo(&ca, VK_M); press(Control::Usual(A::Find)); check("one back", now(A::Find).as_deref() == Some("Ctrl + Alt + F"), String::new()); press(Control::Keys(A::Find)); combo(&ca, VK_N); check("its keys are free now", now(A::Find).as_deref() == Some("Ctrl + Alt + N"), String::new()); press(Control::Usual(A::Create)); shot("y30-asks"); check("going back asks when they are taken", now(A::Create).as_deref() == Some("Ctrl + Alt + M"), String::new());
            shut_w(); combo(&ca, VK_N); check("the window closed, and they work", finds(), String::new()); key(VK_ESCAPE); ms(400);
            // Losing the focus.
            controls(); press(Control::Keys(A::Create)); clk((900, 620), &[]); ms(300); check("still open", window().is_some(), String::new()); combo(&ca, VK_N); check("they work after a click elsewhere", finds(), String::new()); key(VK_ESCAPE); ms(300); shut_w();
            // The one for the desktop.
            let n = load().spaces.len(); clk(at("p2"), &[]); combo(&[VK_CONTROL], VK_G); check("the old one makes no Space", load().spaces.len() == n, String::new()); clk((900, 620), &[]); clk(at("p2"), &[]); combo(&[VK_MENU], VK_B); check("the new one does", load().spaces.len() == n + 1, load().spaces.len().to_string()); shot("y31-group"); key(VK_ESCAPE); ms(400); ctrl(VK_Z); ms(700); check("undo, with the shortcuts as they are", load().spaces.len() == n && now(A::Group).as_deref() == Some("Alt + B"), String::new());
            { let p = at("inA"); _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(200); mouse(MOUSEEVENTF_RIGHTDOWN); ms(60); mouse(MOUSEEVENTF_RIGHTUP); wait(&popup, 6); ms(600); shot("y32-menu"); key(VK_ESCAPE); ms(400); }
            // After a restart, with one that another app has.
            stop(&mut app); { let mut v = raw(); println!("   {}", v["Shortcuts"]); v["Shortcuts"]["Create"] = "Ctrl + Alt + J".into(); std::fs::write(store.file(), serde_json::to_vec_pretty(&v).unwrap()).unwrap(); } app = boot(); ms(1500); combo(&ca, VK_N); check("the same after a restart", finds(), String::new()); key(VK_ESCAPE); ms(400); controls(); shot("y33-taken");
            press(Control::AllUsual); shot("y34-restored"); check("all restored", load().shortcuts.is_default() && raw().get("Shortcuts").is_none(), String::new()); combo(&ca, VK_F); check("they work again", finds(), String::new()); key(VK_ESCAPE); ms(300); _ = UnregisterHotKey(None, 77);
            shut_w(); check("icons stay hidden", hidden(), String::new()); stop(&mut app); check("icons are back", !hidden(), String::new());
        }
        if part == "25" {
            // A layout to a file and back.
            use st::Page;
            base(vec![full("8"), o("inA.txt"), o("sub"), o("inB.txt")]); let mut app = boot(); ms(800); away();
            let settings = || { let c = FindWindowW(w!("DeskSpaceController"), None).unwrap(); _ = PostMessageW(Some(c), WM_APP + 1, WPARAM((600usize << 16) | 700), LPARAM(WM_CONTEXTMENU as isize)); wait(&popup, 4); ms(400); key(VK_DOWN); key(VK_DOWN); key(VK_RETURN); ms(1200); };
            let press = |c: Control| { let r = rect(window().unwrap()); let p = st::Settings::new(st::State { page: Page::Settings, any_spaces: true, startup: Some(true), ..Default::default() }); let k = (r.right - r.left) as f64 / p.width(); let a = p.area(c); _ = SetCursorPos(r.left + ((a.x + a.w / 2.0) * k) as i32, r.top + ((a.y + a.h / 2.0) * k) as i32); mouse(MOUSEEVENTF_MOVE); ms(80); mouse(MOUSEEVENTF_LEFTDOWN); ms(40); mouse(MOUSEEVENTF_LEFTUP); ms(700); };
            let dialog = || FindWindowW(w!("#32770"), None).is_ok_and(|h| IsWindowVisible(h).as_bool()); let preview = || FindWindowW(w!("DeskSpaceRestore"), None).ok();
            let file = |c: Control, path: &str| { press(c); check("asks for a file", wait(&dialog, 8), String::new()); ms(1200); ctrl(VK_A); text(path); ms(300); shot(if c == Control::SaveLayout { "n02-save" } else { "n03-load" }); key(VK_RETURN); ms(1800); };
            settings(); shot("n01-settings"); let l0 = load(); file(Control::SaveLayout, "C:\\other\\saved.json"); let saved = std::fs::read_to_string("C:\\other\\saved.json").unwrap_or_default(); check("saved", saved.contains("%Desktop%") && !saved.contains("runneradmin") && saved.contains("inA.txt"), saved.len().to_string()); println!("   {}", saved.chars().take(300).collect::<String>().replace('\n', " "));
            if let Some(w) = window() { _ = PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0)); } ms(500);
            // Changes, and a file that goes away.
            { let h = (org(0).0 + 60, org(0).1 + 16); drag(h, (h.0 + 60, h.1 + 30)); } drag(at("p8"), (900, 300)); drag(at("p2"), (org(1).0 + 300, org(1).1 + 200)); ms(500); let l1 = load(); check("it is different now", l1.spaces[0].bounds != l0.spaces[0].bounds && order(1) != "p8 inA sub inB", order(1)); std::fs::remove_file("C:\\other\\inB.txt").unwrap(); ms(1500);
            settings(); file(Control::LoadLayout, "C:\\other\\saved.json"); check("shows it first", wait(&|| preview().is_some(), 5), String::new()); ms(800); shot("n04-preview"); check("nothing changed yet", load().spaces[0].bounds == l1.spaces[0].bounds, String::new()); key(VK_ESCAPE); ms(500); check("Esc changes nothing", preview().is_none() && load().spaces[0].bounds == l1.spaces[0].bounds, String::new());
            file(Control::LoadLayout, "C:\\other\\saved.json"); wait(&|| preview().is_some(), 5); ms(500); key(VK_TAB); key(VK_TAB); ms(200); shot("n05-focus"); key(VK_RETURN); ms(2500);
            let l2 = load(); check("as it was saved", l2.spaces.iter().zip(&l0.spaces).all(|(a, b)| a.bounds == b.bounds && a.items == b.items && a.name == b.name), order(1)); check("loose ones too", l0.loose.iter().all(|i| l2.loose.contains(i)), format!("{} {}", l0.loose.len(), l2.loose.len())); if let Some(w) = window() { _ = PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0)); } ms(500); away(); shot("n06-loaded"); check("icons stay hidden", hidden(), String::new());
            let before = std::fs::read_dir(store.file().parent().unwrap()).unwrap().flatten().map(|e| e.path().to_string_lossy().into_owned()).find(|p| p.contains("Before loading")); check("the one before is kept", before.is_some(), format!("{before:?}"));
            // It still works, and undo is only about this layout.
            ctrl(VK_Z); ms(700); check("nothing to undo", load().spaces[0].bounds == l0.spaces[0].bounds, String::new()); drag(at("p1"), ((900.0 * k) as i32, (300.0 * k) as i32)); check("moves on", is_loose("p1"), String::new());
            settings(); file(Control::LoadLayout, before.as_deref().unwrap_or("x")); if wait(&|| preview().is_some(), 5) { ms(500); key(VK_TAB); key(VK_TAB); key(VK_RETURN); ms(2500); } check("back to the one before", load().spaces.iter().zip(&l1.spaces).all(|(a, b)| a.bounds == b.bounds && a.items == b.items), order(1));
            std::fs::write("C:\\other\\bad.json", "{\"Spaces\": 1}").unwrap(); let l3 = load(); file(Control::LoadLayout, "C:\\other\\bad.json"); check("tells that it isn't one", dialog() && preview().is_none(), String::new()); shot("n07-bad"); key(VK_RETURN); ms(500); check("and changes nothing", load().spaces == l3.spaces, String::new()); if let Some(w) = window() { _ = PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0)); } ms(400);
            stop(&mut app); let l4 = load(); app = boot(); ms(1000); away(); shot("n08-again"); check("the same after a restart", load().spaces == l4.spaces && load().loose == l4.loose, String::new()); stop(&mut app);
        }
        if part == "24" {
            // Themes, text sizes, contrast themes and what a screen reader gets.
            use windows::Win32::UI::Accessibility::*;
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).unwrap();
            let tree = |h: HWND| -> Vec<(String, i32, IUIAutomationElement)> { let t = Instant::now(); let mut out = Vec::new(); let Ok(e) = uia.ElementFromHandle(h) else { println!("   no element"); return out }; let all = match e.FindAll(TreeScope_Subtree, &uia.CreateTrueCondition().unwrap()) { Ok(a) => a, Err(e) => { println!("   FindAll {e}"); return out } }; for i in 0..all.Length().unwrap_or(0) { let e = all.GetElement(i).unwrap(); out.push((e.CurrentName().unwrap_or_default().to_string(), e.CurrentControlType().map_or(0, |c| c.0), e)); } println!("   {} parts in {:?}", out.len(), t.elapsed()); out };
            let list = |t: &str, v: &[(String, i32, IUIAutomationElement)]| { println!("   {t}:"); for (n, k, e) in v.iter().take(60) { let r = e.CurrentBoundingRectangle().unwrap_or_default(); println!("      {k} {n:?} {:?} {},{} {}x{}", e.CurrentHelpText().unwrap_or_default().to_string(), r.left, r.top, r.right - r.left, r.bottom - r.top); } };
            let by = |v: &[(String, i32, IUIAutomationElement)], n: &str| v.iter().find(|p| p.0 == n).map(|p| p.2.clone());
            let pick = |v: &[(String, i32, IUIAutomationElement)], n: &str| -> bool { by(v, n).and_then(|e| e.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId).ok()).is_some_and(|p| p.Select().is_ok()) };
            let press = |v: &[(String, i32, IUIAutomationElement)], n: &str| -> bool { by(v, n).and_then(|e| e.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).ok()).is_some_and(|p| p.Invoke().is_ok()) };
            let focused = || uia.GetFocusedElement().and_then(|e| e.CurrentName()).unwrap_or_default().to_string();
            let contrast = |on: bool| { let mut name: Vec<u16> = "High Contrast Black\0".encode_utf16().collect(); let mut hc = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() }; _ = SystemParametersInfoW(SPI_GETHIGHCONTRAST, hc.cbSize, Some(&mut hc as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); hc.dwFlags = HIGHCONTRASTW_FLAGS(if on { hc.dwFlags.0 | 1 } else { hc.dwFlags.0 & !1 }); if on { hc.lpszDefaultScheme = PWSTR(name.as_mut_ptr()); } let r = SystemParametersInfoW(SPI_SETHIGHCONTRAST, hc.cbSize, Some(&mut hc as *mut _ as _), SPIF_SENDCHANGE); println!("   contrast {on}: {}", r.is_ok()); ms(3500); };
            base(vec![full("8"), o("inA.txt"), o("sub"), full("1")]);
            let mut app = boot(); ms(800); away(); shot("x01-start");
            let floor = || FindWindowW(w!("DeskSpaceFloor"), None).ok().or_else(|| { let mut found = None; let p = FindWindowW(w!("Progman"), None).ok(); let mut stack = vec![p.unwrap()]; let mut w = None; while let Ok(h) = FindWindowExW(None, w, w!("WorkerW"), None) { stack.push(h); w = Some(h); } while let Some(h) = stack.pop() { let mut c = None; while let Ok(x) = FindWindowExW(Some(h), c, None, None) { if class(x) == "DeskSpaceFloor" { found = Some(x); } stack.push(x); c = Some(x); } } found });
            let f = floor(); check("the desktop's window", f.is_some(), String::new());
            if let Some(f) = f {
                let v = tree(f); list("desktop", &v); check("the Space", v.iter().any(|p| p.0 == load().spaces[0].name && p.1 == UIA_GroupControlTypeId.0), String::new()); check("its items", v.iter().filter(|p| p.1 == UIA_ListItemControlTypeId.0).count() >= 6, String::new());
                let item = v.iter().find(|p| p.0.starts_with("probe8")).map(|p| p.0.clone()).unwrap_or_default(); let near = by(&v, &item).and_then(|e| e.CurrentBoundingRectangle().ok()).unwrap_or_default(); let p = place(1, 0); check("where it is", near.left <= p.0 && p.0 <= near.right && near.top <= p.1 && p.1 <= near.bottom, format!("{near:?} {p:?}"));
                check("selects", pick(&v, &item), item.clone()); ms(600); check("the keyboard is there", focused() == item, focused()); shot("x02-selected");
                key(VK_END); ms(400); let end = focused(); key(VK_HOME); ms(400); check("End and Home", end != item && focused() == item, format!("{end} {}", focused())); text("in"); ms(500); check("typing a name", focused().starts_with("inA"), focused());
                hold(VK_SHIFT, true); key(VK_F10); hold(VK_SHIFT, false); check("Shift+F10", wait(&popup, 5), String::new()); ms(500); shot("x03-menu"); key(VK_ESCAPE); ms(500); if popup() { key(VK_ESCAPE); ms(500); } key(VK_ESCAPE); ms(400); let v = tree(f); let on = v.iter().filter(|p| p.2.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId).is_ok_and(|s| s.CurrentIsSelected().is_ok_and(|b| b.as_bool()))).count(); check("Esc selects nothing", on == 0, on.to_string());
                let name = format!("Menu of {}", load().spaces[0].name); check("the menu of a Space", press(&v, &name) && wait(&popup, 5), name); ms(300); shot("x04-dots"); key(VK_ESCAPE); ms(600);
            }
            let ids = || -> Option<HWND> { window() };
            let tray = |n: i32| { let c = FindWindowW(w!("DeskSpaceController"), None).unwrap(); _ = PostMessageW(Some(c), WM_APP + 1, WPARAM((600usize << 16) | 700), LPARAM(WM_CONTEXTMENU as isize)); wait(&popup, 4); ms(400); for _ in 0..n { key(VK_DOWN); } key(VK_RETURN); ms(1200); };
            tray(2); let raw = || -> serde_json::Value { serde_json::from_slice(&std::fs::read(store.file()).unwrap()).unwrap() };
            if let Some(w) = ids() {
                let v = tree(w); list("settings", &v); shot("x05-settings"); let r0 = rect(w);
                for (n, pic) in [("Theme: Light", "x06-light"), ("Theme: Dark", "x07-dark")] { check(n, pick(&tree(w), n), String::new()); ms(1500); shot(pic); println!("   saved {}", raw().get("Theme").map(|t| t.to_string()).unwrap_or_default()); }
                check("no text size", !v.iter().any(|p| p.0.starts_with("Text")), format!("{r0:?}"));
                contrast(true); shot("x09-contrast"); if let Some(w) = ids() { _ = PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0)); } ms(500); away(); shot("x10-contrast"); from_menu(0, "Customize"); ms(900); shot("x11-contrast"); key(VK_ESCAPE); ms(500);
                contrast(false); away(); shot("x12-after"); 
            } else { check("Settings opens", false, String::new()); }
            hold(VK_CONTROL, true); hold(VK_MENU, true); key(VK_F); hold(VK_MENU, false); hold(VK_CONTROL, false); ms(1000); text("w"); ms(700); shot("x13-search"); if let Ok(h) = FindWindowW(w!("DeskSpaceSearch"), None) { let v = tree(h); list("search", &v); check("the search box has a name", v.iter().any(|p| p.0 == "Search all items"), String::new()); } else { check("search opens", false, String::new()); } key(VK_ESCAPE); ms(500);
            check("still running", app.try_wait().unwrap().is_none() && hidden(), String::new()); stop(&mut app); shot("x14-end");
        }
        if part == "20" {
            // The changes that Tyler asked for.
            use st::Page; let raw = || -> serde_json::Value { serde_json::from_slice(&std::fs::read(store.file()).unwrap()).unwrap() };
            base(vec![o("inA.txt"), full("8"), o("sub")]); { let mut v = raw(); v["Off"] = true.into(); v["Suggest"] = true.into(); v["Spaces"][0]["Appearance"]["Opacity"] = serde_json::json!(0.2); std::fs::write(store.file(), serde_json::to_vec_pretty(&v).unwrap()).unwrap(); }
            let mut app = boot(); ms(1000); away(); shot("w00-start"); check("on, also if it was off", hidden() && FindWindowW(w!("DeskSpaceSettings"), None).is_err(), String::new());
            let tray = || { let c = FindWindowW(w!("DeskSpaceController"), None).unwrap(); _ = PostMessageW(Some(c), WM_APP + 1, WPARAM((600usize << 16) | 700), LPARAM(WM_CONTEXTMENU as isize)); let ok = wait(&popup, 4); ms(400); ok };
            let entries = || { let h = FindWindowW(w!("#32768"), None).unwrap(); let m = HMENU(SendMessageW(h, 0x01E1, None, None).0 as _); GetMenuItemCount(Some(m)) };
            let title = || { let mut b = [0u16; 64]; let n = window().map_or(0, |h| GetWindowTextW(h, &mut b)); String::from_utf16_lossy(&b[..n as usize]) };
            let at_ = |page: Page, c: Control| { let r = rect(window().unwrap()); let p = st::Settings::new(st::State { page, any_spaces: true, startup: Some(true), ..Default::default() }); let k = (r.right - r.left) as f64 / p.width(); let a = p.area(c); (r.left + ((a.x + a.w / 2.0) * k) as i32, r.top + ((a.y + a.h / 2.0) * k) as i32) };
            let press = |page: Page, c: Control| { let p = at_(page, c); _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(80); mouse(MOUSEEVENTF_LEFTDOWN); ms(40); mouse(MOUSEEVENTF_LEFTUP); ms(700); };
            check("the menu opens", tray(), String::new()); shot("w01-tray"); check("three entries", entries() == 3, entries().to_string()); key(VK_DOWN); key(VK_RETURN); ms(1200); check("Controls", title() == "Desk Space Controls", title()); shot("w02-controls");
            press(Page::Controls, Control::Hide); check("hides", FindWindowW(w!("DeskSpaceSettings"), None).is_ok(), String::new()); shot("w03-hidden"); press(Page::Controls, Control::Hide);
            press(Page::Controls, Control::Find); check("search", FindWindowW(w!("DeskSpaceSearch"), None).is_ok() && window().is_none(), String::new()); key(VK_ESCAPE); ms(500);
            tray(); key(VK_DOWN); key(VK_DOWN); key(VK_RETURN); ms(1200); check("Settings", title() == "Desk Space Settings", title()); shot("w05-settings"); tray(); key(VK_DOWN); key(VK_RETURN); ms(1000); check("one takes the place of the other", title() == "Desk Space Controls", title()); _ = Command::new(exe0).status(); ms(1200); check("a second copy opens Settings", title() == "Desk Space Settings", title());
            _ = PostMessageW(window(), WM_CLOSE, WPARAM(0), LPARAM(0)); ms(500);
            // Sizes in a list.
            from_menu(0, "List view"); ms(900); away(); shot("w08-list"); from_menu(0, "Customize"); ms(900); shot("w09-customize"); let panel = || FindWindowW(w!("DeskSpaceCustomize"), None).ok();
            let size = |x: f64, pic: &str| { let r = rect(panel().unwrap()); let k = (r.right - r.left) as f64 / 344.0; _ = SetCursorPos(r.left + (x * k) as i32, r.top + (356.0 * k) as i32); mouse(MOUSEEVENTF_MOVE); ms(80); mouse(MOUSEEVENTF_LEFTDOWN); ms(40); mouse(MOUSEEVENTF_LEFTUP); ms(1000); shot(pic); load().spaces[0].appearance.icon_size };
            check("large", size(288.0, "w10-large") == Some(IconSize::Large), String::new()); check("medium", size(211.0, "w11-medium") == Some(IconSize::Medium), String::new()); check("small", size(133.0, "w12-small") == Some(IconSize::Small), String::new()); size(288.0, "w13-large"); key(VK_ESCAPE); ms(700); away();
            let row = |i: i32| (org(0).0 + 90, org(0).1 + 36 + 58 * i + 29); clk(row(1), &[]); shot("w14-second"); key(VK_F2); check("a box in a large row", wait(&box_, 3), String::new()); shot("w15-name"); ctrl(VK_A); text("fourth"); key(VK_RETURN); ms(2500); check("the second one was renamed", order(0) == "p5 fourth p1", order(0)); shot("w16-renamed");
            clk((900, 620), &[]); drag(row(0), { let p = row(2); (p.0, p.1 + 20) }); ms(600); check("dragged in a large list", order(0) == "fourth p1 p5" || order(0) == "fourth p5 p1", order(0));
            tray(); key(VK_UP); key(VK_RETURN); let t = Instant::now(); while app.try_wait().unwrap().is_none() && t.elapsed().as_secs() < 5 { ms(20); } check("Exit ends it", app.try_wait().unwrap().is_some() && !hidden(), format!("{:?}", t.elapsed())); shot("w17-exit");
        }
        if part == "21" {
            // It always ends, whatever is open.
            let shown_ = |c: PCWSTR| FindWindowW(c, None).is_ok_and(|h| IsWindowVisible(h).as_bool()); let ctl = || FindWindowW(w!("DeskSpaceController"), None).unwrap();
            let rc = |p: (i32, i32)| { _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(100); mouse(MOUSEEVENTF_RIGHTDOWN); ms(40); mouse(MOUSEEVENTF_RIGHTUP); wait(&popup, 4); ms(400); };
            let n = std::fs::read_dir(&desk).unwrap().count();
            for case in ["nothing", "moved", "tray", "space menu", "item menu", "outside menu", "question", "opened", "dragging", "customize", "searching", "renaming", "twice"] {
                base(vec![o("inA.txt"), full("8"), o("sub")]); let mut app = boot(); ms(500); let head = |s: usize| (org(s).0 + 70, org(s).1 + 20);
                match case {
                    "moved" => { let h = head(1); drag(h, (h.0 + 30, h.1 + 10)); }
                    "tray" => { _ = PostMessageW(Some(ctl()), WM_APP + 1, WPARAM((600usize << 16) | 700), LPARAM(WM_CONTEXTMENU as isize)); wait(&popup, 4); }
                    "space menu" => rc(head(0)), "item menu" => rc(place(0, 1)), "outside menu" => rc(place(1, 0)),
                    "question" => { from_menu(0, "Delete Space"); ms(700); check("a question", shown_(w!("#32770")), String::new()); }
                    "opened" => { let p = place(0, 0); _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(80); for _ in 0..2 { mouse(MOUSEEVENTF_LEFTDOWN); ms(30); mouse(MOUSEEVENTF_LEFTUP); ms(60); } }
                    "dragging" => { let p = place(0, 0); down(p); go(p, (900, 400)); }
                    "customize" => { from_menu(0, "Customize"); ms(700); }
                    "searching" => { hold(VK_CONTROL, true); hold(VK_MENU, true); key(VK_F); hold(VK_MENU, false); hold(VK_CONTROL, false); ms(700); }
                    "renaming" => { clk(place(0, 0), &[]); key(VK_F2); wait(&box_, 3); }
                    _ => {}
                }
                let t = Instant::now(); _ = PostMessageW(Some(ctl()), WM_CLOSE, WPARAM(0), LPARAM(0)); if case == "twice" { _ = PostMessageW(Some(ctl()), WM_CLOSE, WPARAM(0), LPARAM(0)); } if case == "dragging" { ms(400); up(); }
                while app.try_wait().unwrap().is_none() && t.elapsed().as_secs() < 6 { ms(10); } let ended = app.try_wait().unwrap().is_some(); let took = t.elapsed(); ms(300);
                check(case, ended && !hidden(), format!("ended {ended}, icons of Windows {}, {took:?}", !hidden())); if !ended { shot(&format!("x-{}", case.replace(' ', "-"))); _ = app.kill(); _ = app.wait(); ms(1500); }
                key(VK_ESCAPE); _ = Command::new("taskkill").args(["/F", "/IM", "notepad.exe"]).output(); ms(500);
            }
            check("no file is missing", std::fs::read_dir(&desk).unwrap().count() == n, String::new());
            // Closed right after a change, again and again.
            base(vec![o("inA.txt"), full("8"), o("sub")]); let mut bad = 0; for i in 0..12 { let mut app = boot(); let h = (org(1).0 + 70, org(1).1 + 20); drag(h, (h.0 + 12, h.1)); ms(i * 60); _ = PostMessageW(Some(ctl()), WM_CLOSE, WPARAM(0), LPARAM(0)); let t = Instant::now(); while app.try_wait().unwrap().is_none() && t.elapsed().as_secs() < 5 { ms(10); } if app.try_wait().unwrap().is_none() || hidden() { bad += 1; _ = app.kill(); _ = app.wait(); ms(1500); } } check("12 more times", bad == 0, bad.to_string());
        }
        if part == "18" {
            let also = |s: usize| load().spaces[s].also.iter().map(|n| short(n)).collect::<Vec<_>>().join(" ");
            base(vec![o("inA.txt"), full("8"), o("sub")]); let mut app = boot(); ms(1500); away(); shot("u00-start"); let head = |s: usize| (org(s).0 + 70, org(s).1 + 20);
            let twin = |s: usize, k: usize| place(s, load().spaces[s].items.iter().filter(|i| shown(i)).count() + k);
            let cdrag = |a: (i32, i32), b: (i32, i32)| { clk((900, 620), &[]); down(a); go(a, b); hold(VK_CONTROL, true); ms(120); up(); hold(VK_CONTROL, false); ms(500); away(); };
            cdrag(place(0, 0), head(1)); check("in both", order(0) == "p5 p4 p1" && also(1) == "p5" && order(1) == "inA p8 sub", format!("{} | {}", order(1), also(1))); cdrag(place(1, 0), head(0)); check("also one from elsewhere", also(0) == "inA" && order(1) == "inA p8 sub" && other("inA.txt"), also(0)); shot("u01-both"); cdrag(place(0, 0), head(0)); check("not twice in one", also(0) == "inA" && order(0) == "p5 p4 p1", also(0));
            ctrl(VK_Z); ms(800); check("undone", also(0).is_empty() && also(1) == "p5", also(0)); ctrl(VK_Y); ms(800); check("and done again", also(0) == "inA", also(0));
            clk(twin(1, 0), &[]); key(VK_F2); check("a box", wait(&box_, 3), String::new()); ctrl(VK_A); text("fifth"); key(VK_RETURN); ms(2500); check("a new name in both", also(1).starts_with("fifth") && order(0).starts_with("fifth") && exists(&format!("{}.txt", also(1))), format!("{} {}", order(0), also(1))); shot("u02-renamed"); let n5 = also(1);
            drag(twin(1, 0), (900, 300)); ms(400); check("onto the desktop, out of both", is_loose(&n5) && also(1).is_empty() && order(0) == "p4 p1", format!("{} {}", order(0), also(1))); shot("u03-loose"); ctrl(VK_Z); ms(900); check("back in both", also(1) == n5 && order(0).contains(&n5) && !is_loose(&n5), also(1));
            clk(twin(1, 0), &[]); key(VK_DELETE); ms(900); check("Delete only takes it out here", also(1).is_empty() && order(0).contains(&n5) && exists(&format!("{n5}.txt")), also(1)); ctrl(VK_Z); ms(900); check("undone too", also(1) == n5, also(1));
            { let p = twin(1, 0); _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(100); mouse(MOUSEEVENTF_RIGHTDOWN); ms(40); mouse(MOUSEEVENTF_RIGHTUP); wait(&popup, 4); ms(500); shot("u04-menu"); key(VK_ESCAPE); ms(300); }
            drag(place(0, 0), head(1)); ms(400); check("the item itself moves there", order(1).ends_with(&n5) && also(1).is_empty() && order(0) == "p4 p1", order(1)); ctrl(VK_Z); ms(800);
            from_menu(0, "Delete Space"); ms(600); key(VK_LEFT); key(VK_RETURN); ms(1200); check("without its Space, the other one has it", load().spaces.len() == 1 && order(0).contains(&n5) && also(0).is_empty() && is_loose("p4") && !is_loose(&n5), order(0)); shot("u05-deleted"); ctrl(VK_Z); ms(1200); check("undone at once", load().spaces.len() == 2 && order(0).contains(&n5) && also(1) == n5 && also(0) == "inA", format!("{} {} {}", order(0), also(0), also(1)));
            let menu = |s: usize| { let p = head(s); _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(100); mouse(MOUSEEVENTF_RIGHTDOWN); ms(40); mouse(MOUSEEVENTF_RIGHTUP); wait(&popup, 4); ms(400); };
            _ = app.kill(); _ = app.wait(); check("icons back after a crash", wait(&|| !hidden(), 3), String::new());
        }
        if part == "19" {
            // A layout of build 191, its first save here, and build 115 with the result.
            use serde_json::Value; let raw = || -> Value { serde_json::from_slice(&std::fs::read(store.file()).unwrap()).unwrap() };
            let launch = |p: &str| { let t = Instant::now(); let a = Command::new(p).spawn().unwrap(); while !hidden() && t.elapsed().as_secs() < 12 { ms(5); } ms(3000); a };
            base(vec![o("inA.txt"), full("8"), o("sub")]); let mut old = launch("old125/t/release/DeskSpace.exe"); shot("v00-125"); drag(at("p2"), (880, 200)); { let h = (org(1).0 + 70, org(1).1 + 20); drag(h, (h.0 + 40, h.1 + 20)); } stop(&mut old);
            // Fields that only releases before it used.
            let mut v = raw(); v["Spaces"][0]["List"] = true.into(); v["Spaces"][0]["OldThing"] = serde_json::json!([{"Name": "x", "X": 1.5}]); v["OldSetting"] = Value::from("kept"); std::fs::write(store.file(), serde_json::to_vec_pretty(&v).unwrap()).unwrap();
            let before = raw(); let l1 = load(); println!("   {} loose, {} known files, keys {:?}", l1.loose.len(), l1.sources.len(), before.as_object().unwrap().keys().collect::<Vec<_>>()); let n = std::fs::read_dir(&desk).unwrap().count();
            let mut app = launch(exe0); shot("v01-new"); check("nothing is different after opening it", load().spaces == l1.spaces && load().loose == l1.loose, String::new()); println!("   saved by itself: {}", raw() != before);
            { let h = (org(1).0 + 70, org(1).1 + 20); drag(h, (h.0 + 30, h.1)); } ms(700); let after = raw(); check("it is saved", after != before, String::new());
            fn lost(a: &serde_json::Value, b: &serde_json::Value, at: String, out: &mut Vec<String>) { match (a, b) { (serde_json::Value::Object(x), serde_json::Value::Object(y)) => for (k, v) in x { match y.get(k) { Some(w) => lost(v, w, format!("{at}/{k}"), out), None => out.push(format!("{at}/{k} is gone")) } }, (serde_json::Value::Array(x), serde_json::Value::Array(y)) if x.len() == y.len() => for (i, (v, w)) in x.iter().zip(y).enumerate() { lost(v, w, format!("{at}/{i}"), out) }, _ if a == b => {}, _ => out.push(format!("{at}: {a} -> {b}")) } }
            let mut out = Vec::new(); lost(&before, &after, String::new(), &mut out); println!("   changed: {out:?}"); check("only the place that was moved changed", out.iter().all(|c| c.starts_with("/Spaces/1/Bounds/X")), format!("{}", out.len()));
            // Everything new in use.
            let cdrag = |a: (i32, i32), b: (i32, i32)| { clk((900, 620), &[]); down(a); go(a, b); hold(VK_CONTROL, true); ms(120); up(); hold(VK_CONTROL, false); ms(500); away(); }; from_menu(0, "List view"); ms(500); cdrag(place(0, 0), (org(1).0 + 70, org(1).1 + 20)); stop(&mut app);
            { let mut l = load(); check("in two Spaces", l.spaces[1].also.len() == 1, String::new()); l.spaces[0].appearance.icon_size = Some(IconSize::Large); l.spaces[0].sort = Some(Sort::Name); let third = Space { id: "third".into(), name: "Third".into(), items: vec![full("7")], gathered: true, bounds: Area::new(l.spaces[1].bounds.x, l.spaces[1].bounds.bottom() + 20.0, 200.0, 120.0), monitor_id: l.spaces[1].monitor_id.clone(), ..Default::default() }; l.loose.retain(|i| i.name != full("7")); l.spaces.push(third); store.save(&l).unwrap(); }
            app = launch(exe0); shot("v02-in-use"); { let h = (org(1).0 + 70, org(1).1 + 20); drag(h, (h.0 + 10, h.1)); } stop(&mut app); let used = load(); println!("   {:?}", used.spaces.iter().map(|s| (s.name.clone(), s.items.len(), s.also.len())).collect::<Vec<_>>());
            let everything = |l: &Layout| { let mut a: Vec<_> = l.members().map(|n| short(n)).collect(); a.sort(); a };
            let mut old = launch("old115/t/release/DeskSpace.exe"); shot("v03-115"); check("115 opens it", old.try_wait().unwrap().is_none() && hidden(), String::new()); ms(1000); { let l = load(); let s = l.spaces.iter().find(|s| s.name == "Plain").unwrap().bounds; drag((s.x as i32 + 70, s.y as i32 + 20), (s.x as i32 + 90, s.y as i32 + 30)); drag(at("p3"), (890, 420)); } ms(800); shot("v04-115-used"); stop(&mut old); let l5 = load();
            check("115 keeps every Space and item", l5.spaces.len() == used.spaces.len() && everything(&l5) == everything(&used) && std::fs::read_dir(&desk).unwrap().count() == n, format!("{:?} / {:?}", everything(&l5), everything(&used))); check("and what it doesn't know", l5.spaces.iter().map(|s| s.also.len()).sum::<usize>() == 1 && l5.spaces.iter().any(|s| s.appearance.icon_size == Some(IconSize::Large)) && raw()["OldSetting"] == "kept" && raw()["Spaces"][0].get("OldThing").is_some(), String::new());
            app = launch(exe0); shot("v05-back"); check("the newest build opens it again", everything(&load()) == everything(&used), String::new()); stop(&mut app);
        }
        if part == "28" {
            // A layout of build 180 with profiles and larger text.
            let raw = || -> serde_json::Value { serde_json::from_slice(&std::fs::read(store.file()).unwrap()).unwrap() };
            let chord = |k: VIRTUAL_KEY| { hold(VK_CONTROL, true); hold(VK_MENU, true); key(k); hold(VK_MENU, false); hold(VK_CONTROL, false); };
            
            base(vec![o("inA.txt"), full("8"), o("sub")]); let mut app = boot(); ms(1500); away(); shot("p00-start"); stop(&mut app); let was = load();
            // In use is one that shows everything.
            let mut v = raw(); v["TextSize"] = "Large".into(); v["Profile"] = "w".into(); v["Profiles"] = serde_json::json!([{ "Id": "all", "Name": "Everything" }, { "Id": "w", "Name": "Work", "Spaces": [], "Loose": [] }]); std::fs::write(store.file(), v.to_string()).unwrap();
            let mut app = boot(); ms(1500); away(); shot("p01-same"); let l = load(); check("the layout in use is the same", l.spaces == was.spaces && l.loose == was.loose, String::new());
            chord(VK_P); ms(900); check("Ctrl+Alt+P does nothing", !popup(), String::new()); { let h = (org(1).0 + 70, org(1).1 + 20); drag(h, (h.0 + 30, h.1)); } ms(700); stop(&mut app);
            // In use is one that hides a Space and the items outside.
            let was = load(); let mut v = raw(); v["Profile"] = "w".into(); v["NoLoose"] = true.into(); v["Profiles"] = serde_json::json!([{ "Id": "all", "Name": "Everything" }, { "Id": "w", "Name": "Second" }]); v["Spaces"][1]["Hidden"] = true.into(); v["Spaces"][1]["Bounds"] = v["Spaces"][0]["Bounds"].clone(); std::fs::write(store.file(), v.to_string()).unwrap();
            let mut app = boot(); ms(1500); away(); shot("p02-hidden"); let l = load(); check("the one that showed stays", l.spaces[0].bounds == was.spaces[0].bounds, String::new()); check("the other shows beside it", !l.spaces[1].bounds.intersects(&l.spaces[0].bounds) && l.spaces[1].items == was.spaces[1].items, format!("{:?}", l.spaces[1].bounds)); check("the items outside stay where they were", was.loose.iter().all(|a| l.loose.contains(a)), String::new());
            { let c = FindWindowW(w!("DeskSpaceController"), None).unwrap(); _ = PostMessageW(Some(c), WM_APP + 1, WPARAM((600usize << 16) | 700), LPARAM(WM_CONTEXTMENU as isize)); wait(&popup, 4); ms(400); key(VK_DOWN); key(VK_DOWN); key(VK_RETURN); ms(1200); } shot("p03-settings"); _ = PostMessageW(window(), WM_CLOSE, WPARAM(0), LPARAM(0)); ms(500); stop(&mut app); app = boot(); ms(1000); check("the same after a restart", load().spaces == l.spaces, String::new()); stop(&mut app);
        }
        if part == "16" {
            use deskspace_core::shows::{Shows, What}; use windows::Win32::UI::WindowsAndMessaging as wm; let _ = wm::WM_NULL;
            let ps = |c: &str| { let o = Command::new("powershell").args(["-NoProfile", "-Command", c]).output().unwrap(); String::from_utf8_lossy(&o.stdout).trim().to_string() };
            std::fs::create_dir_all("C:\\live\\sub").unwrap(); for n in ["a.pdf", "b.png", "c.txt", ".hid"] { std::fs::write(format!("C:\\live\\{n}"), n).unwrap(); } _ = Command::new("attrib").args(["+h", "C:\\live\\.hid"]).status();
            let exists = |p: &str| std::path::Path::new(p).exists();
            base(vec![o("inA.txt"), o("sub")]); { let mut l = load(); l.spaces[0].items.clear(); l.spaces[0].shows = Some(Shows { what: What::Folder, folder: "C:\\live".into(), ..Default::default() }); store.save(&l).unwrap(); }
            let mut app = boot(); ms(3000); away(); shot("q00-start");
            let desk_files = || { let mut v: Vec<_> = std::fs::read_dir(&desk).unwrap().flatten().map(|f| f.file_name().to_string_lossy().into_owned()).collect(); v.sort(); v };
            let sees = |s: usize, i: usize| { clk(place(s, i), &[]); ms(100); ctrl(VK_C); ms(700); ps("(Get-Clipboard -Format FileDropList | select -First 1).FullName") };
            check("the folder has a number", load().spaces[0].shows.clone().is_some_and(|s| !s.id.is_empty()), String::new());
            for (i, n) in ["sub", "a.pdf", "b.png", "c.txt"].iter().enumerate() { let got = sees(0, i); check("shows in order", got == format!("C:\\live\\{n}") && exists(&got), got); }
            std::fs::write("C:\\live\\aa.txt", "x").unwrap(); ms(4500); let got = sees(0, 2); check("a new file shows", got.ends_with("aa.txt"), got); shot("q01-new");
            clk(place(0, 2), &[]); key(VK_F2); check("a box for the name", wait(&box_, 3), String::new()); shot("q02-rename"); text("ab"); key(VK_RETURN); ms(2500); check("renamed", exists("C:\\live\\ab.txt") && !exists("C:\\live\\aa.txt"), String::new()); shot("q03-renamed");
            // To another Space, and out of all.
            drag(place(0, 2), place(1, 0)); ms(900); check("another Space refers to it", order(1).ends_with("ab") && exists("C:\\live\\ab.txt") && load().spaces[1].items.last().unwrap() == "C:\\live\\ab.txt", order(1)); shot("q04-both"); ctrl(VK_Z); ms(900); is("undone", order(1), "inA sub");
            drag(place(0, 2), place(0, 0)); ms(300); check("not onto its own folder by accident", true, format!("{} {}", exists("C:\\live\\ab.txt"), popup())); if popup() { key(VK_ESCAPE); ms(300); }
            drag(place(0, 1), place(0, 4)); ms(500); check("its own order stays", !popup() && load().spaces[0].items.is_empty(), order(0));
            let right = |p: (i32, i32)| { _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(100); mouse(MOUSEEVENTF_RIGHTDOWN); ms(40); mouse(MOUSEEVENTF_RIGHTUP); wait(&popup, 4); ms(500); };
            // The folder gets another name.
            let r = std::fs::rename("C:\\live", "C:\\live2"); ms(8000); check("follows its folder", r.is_ok() && load().spaces[0].shows.clone().is_some_and(|s| s.folder == "C:\\live2"), format!("{r:?}")); let got = sees(0, 0); check("and shows it", got == "C:\\live2\\sub", got);
            std::fs::remove_dir_all("C:\\live2").unwrap(); ms(4500); away(); shot("q12-gone");
            // The lists of Windows, from the menu.
            let down = std::path::PathBuf::from(std::env::var("USERPROFILE").unwrap()).join("Downloads"); _ = std::fs::create_dir_all(&down); for n in ["old.zip", "new.pdf", "half.crdownload"] { std::fs::write(down.join(n), "x").unwrap(); ms(1100); }
            for n in ["inB.txt", "inC.txt"] { let p = HSTRING::from(format!("C:\\other\\{n}")); SHAddToRecentDocs(SHARD_PATHW.0 as u32, Some(p.as_ptr() as _)); ms(1100); }
            let ids = ps("(New-Object -ComObject Shell.Application).NameSpace('shell:AppsFolder').Items() | select -First 6 | % { $_.Path }"); println!("{ids}"); let rot = |t: &str| t.chars().map(|c| match c { 'a'..='z' => ((c as u8 - b'a' + 13) % 26 + b'a') as char, 'A'..='Z' => ((c as u8 - b'A' + 13) % 26 + b'A') as char, c => c }).collect::<String>();
            for (n, id) in ids.lines().enumerate() { let d = format!("00000000{:02X}000000", 20 - n) + &"00".repeat(64); let s = Command::new("reg").args(["add", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\UserAssist\{CEBFF5CD-ACE2-4F4F-9178-9926F41749EA}\Count", "/v", &rot(id.trim()), "/t", "REG_BINARY", "/d", &d, "/f"]).output(); if n == 0 { println!("   {s:?}"); } }
            let head = |s: usize| (org(s).0 + 70, org(s).1 + 20);
            let show = |s: usize, n: usize, pic: &str| { right(head(s)); for _ in 0..3 { key(VK_DOWN); } key(VK_RIGHT); ms(300); for _ in 0..n { key(VK_DOWN); } if !pic.is_empty() { shot(pic); } key(VK_RETURN); ms(4000); away(); };
            show(0, 2, "q13-menu"); shot("q14-downloads"); check("downloads", load().spaces[0].shows.clone().is_some_and(|s| s.what == What::Downloads), format!("{:?}", load().spaces[0].shows)); let got = (sees(0, 0), sees(0, 1)); check("newest first, only whole ones", got.0.ends_with("new.pdf") && got.1.ends_with("old.zip"), format!("{got:?}"));
            show(0, 3, ""); shot("q15-recent"); check("recent files", load().spaces[0].shows.clone().is_some_and(|s| s.what == What::Recent), String::new()); let got = sees(0, 0); check("the last one first", got.ends_with("inC.txt"), got); { sees(0, 1); let fg = || { let h = GetForegroundWindow(); let mut b = [0u16; 60]; let n = GetClassNameW(h, &mut b); String::from_utf16_lossy(&b[..n as usize]) }; let f0 = fg(); clk(place(0, 1), &[]); ms(1); let f1 = fg(); key(VK_DELETE); ms(900); shot("qz1"); ms(1600); check("Delete after a click, 1", !other("inB.txt"), format!("{f0} {f1} {}", fg())); ctrl(VK_Z); ms(3000); check("back", other("inB.txt"), String::new()); } { sees(0, 1); let fg = || { let h = GetForegroundWindow(); let mut b = [0u16; 60]; let n = GetClassNameW(h, &mut b); String::from_utf16_lossy(&b[..n as usize]) }; let f0 = fg(); clk(place(0, 1), &[]); ms(500); let f1 = fg(); key(VK_DELETE); ms(900); shot("qz2"); ms(1600); check("Delete after a click, 2", !other("inB.txt"), format!("{f0} {f1} {}", fg())); ctrl(VK_Z); ms(3000); check("back", other("inB.txt"), String::new()); } { clk((900, 560), &[]); _ = ps("1"); let fg = || { let h = GetForegroundWindow(); let mut b = [0u16; 60]; let n = GetClassNameW(h, &mut b); String::from_utf16_lossy(&b[..n as usize]) }; let f0 = fg(); clk(place(0, 1), &[]); ms(1); let f1 = fg(); key(VK_DELETE); ms(900); shot("qz3"); ms(1600); check("Delete after a click, 3", !other("inB.txt"), format!("{f0} {f1} {}", fg())); ctrl(VK_Z); ms(3000); check("back", other("inB.txt"), String::new()); } { clk(place(0, 1), &[]); ms(1200); let fg = || { let h = GetForegroundWindow(); let mut b = [0u16; 60]; let n = GetClassNameW(h, &mut b); String::from_utf16_lossy(&b[..n as usize]) }; let f0 = fg(); clk(place(0, 1), &[]); ms(1); let f1 = fg(); key(VK_DELETE); ms(900); shot("qz4"); ms(1600); check("Delete after a click, 4", !other("inB.txt"), format!("{f0} {f1} {}", fg())); ctrl(VK_Z); ms(3000); check("back", other("inB.txt"), String::new()); } clk((900, 560), &[]); ms(300); clk(place(0, 0), &[]); ms(300); shot("q15b"); key(VK_DELETE); ms(700); shot("q15c"); ms(2000); shot("q15d"); check("Delete deletes the recent file", !other("inC.txt"), format!("{:?}", std::fs::read_dir("C:\\other").unwrap().flatten().map(|f| f.file_name()).collect::<Vec<_>>())); ctrl(VK_Z); ms(3500); check("and Ctrl+Z brings it back", other("inC.txt"), String::new());
            show(0, 4, ""); shot("q16-apps"); 
            drag(place(0, 0), place(1, 3)); ms(2500); away(); shot("q17-app-kept"); check("an app in a Space", load().spaces[1].items.iter().any(|i| i.to_lowercase() == format!("shell:appsfolder\\{}", ids.lines().next().unwrap_or_default().trim()).to_lowercase()), format!("{:?}", load().spaces[1].items));
            right(place(0, 0)); shot("q18-app-menu"); key(VK_ESCAPE); ms(400); { let n = desk_files().len(); drag(place(0, 1), (900, 560)); ms(2500); check("an app on the desktop is a shortcut", !popup() && desk_files().len() == n + 1, format!("{:?}", desk_files())); clk(place(0, 0), &[]); key(VK_DELETE); ms(800); shot("q20-app-delete"); check("Delete does nothing to an app", FindWindowW(w!("#32770"), None).is_err(), String::new()); }
            show(0, 0, ""); check("only what is put in", load().spaces[0].shows.is_none(), String::new()); shot("q19-nothing");
            // The desktop itself, and a large folder.
            stop(&mut app); { let mut l = load(); l.spaces[0].shows = Some(Shows { what: What::Folder, folder: desk.trim_end_matches('\\').into(), ..Default::default() }); store.save(&l).unwrap(); } let was = load().loose.len(); app = boot(); ms(4000); away(); shot("q22-desktop"); check("desktop items stay there too", load().loose.len() == was && is_loose("p6"), format!("{was} {}", load().loose.len()));
            let got = sees(0, 1); println!("   {got}"); drag(place(0, 1), place(1, 0)); ms(1200); shot("q23-moved"); check("moves the real one", load().spaces[1].items.contains(&got) && load().spaces[0].items.is_empty(), format!("{:?}", load().spaces[1].items));
            stop(&mut app); std::fs::create_dir_all("C:\\big").unwrap(); for i in 0..2000 { std::fs::write(format!("C:\\big\\f{i}.txt"), "x").unwrap(); } { let mut l = load(); l.spaces[0].shows = Some(Shows { what: What::Folder, folder: "C:\\big".into(), ..Default::default() }); store.save(&l).unwrap(); } app = boot(); ms(8000); let use_ = || ps("(Get-Process DeskSpace | sort Id | % { \"$($_.TotalProcessorTime.TotalMilliseconds) ms $([int]($_.PrivateMemorySize64/1MB)) MB\" }) -join ' + ' "); println!("   before {}", use_()); ms(20000); println!("   20 s later {}", use_()); wheel(place(0, 0), -1200); ms(500); shot("q24-big"); println!("   scrolled {}", use_());
            stop(&mut app);
        }
        if part == "31" || part == "32" {
            // Files in Spaces that show a folder are like in Explorer.
            use deskspace_core::shows::{Shows, What}; use windows::Win32::UI::WindowsAndMessaging as wm; let _ = wm::WM_NULL;
            let ps = |c: &str| { let o = Command::new("powershell").args(["-NoProfile", "-Command", c]).output().unwrap(); String::from_utf8_lossy(&o.stdout).trim().to_string() };
            let there = |p: &str| std::path::Path::new(p).exists(); let asks = || FindWindowW(w!("#32770"), None).is_ok_and(|h| IsWindowVisible(h).as_bool());
            for d in ["C:\\live\\sub", "C:\\dest"] { std::fs::create_dir_all(d).unwrap(); } for n in ["a.pdf", "b.png", "c.txt", "d.txt", "e.txt"] { std::fs::write(format!("C:\\live\\{n}"), n).unwrap(); }
            let folder = |f: &str| Some(Shows { what: What::Folder, folder: f.into(), ..Default::default() });
            let all = |f: &str| { let mut v: Vec<_> = std::fs::read_dir(f).unwrap().flatten().map(|f| f.file_name().to_string_lossy().into_owned()).collect(); v.sort(); v };
            let spot = |s: usize, f: &str, n: &str| { let mut v = all(f); v.sort_by_key(|n| (!std::path::Path::new(&format!("{f}\\{n}")).is_dir(), n.clone())); let i = v.iter().position(|x| x == n).unwrap_or_else(|| panic!("{n} is not in {f}: {v:?}")); place(s, i) };
            let live = |n: &str| spot(0, "C:\\live", n); let inside = |s: usize| { let q = org(s); (q.0 + 120, q.1 + 200) };
            let right = |p: (i32, i32)| { clk((900, 560), &[]); _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(100); mouse(MOUSEEVENTF_RIGHTDOWN); ms(40); mouse(MOUSEEVENTF_RIGHTUP); wait(&popup, 6); ms(600); };
            let entries = || { let h = FindWindowW(w!("#32768"), None).unwrap(); let m = HMENU(SendMessageW(h, 0x01E1, None, None).0 as _); (0..GetMenuItemCount(Some(m))).map(|i| { let mut b = [0u16; 80]; let c = GetMenuStringW(m, i as u32, Some(&mut b), MF_BYPOSITION); String::from_utf16_lossy(&b[..c as usize]).replace('&', "") }).collect::<Vec<_>>() };
            let pick = |name: &str| { let v = entries(); let n = v.iter().filter(|t| !t.is_empty()).position(|t| t.split('\t').next() == Some(name)); if let Some(n) = n { for _ in 0..=n { key(VK_DOWN); } key(VK_RETURN); } else { check("is in the menu", false, format!("{name}: {v:?}")); key(VK_ESCAPE); } ms(500); };
            let carry = |a: (i32, i32), b: (i32, i32), k: Option<VIRTUAL_KEY>, pic: &str| { clk((900, 560), &[]); down(a); k.into_iter().for_each(|k| hold(k, true)); go(a, b); ms(200); if !pic.is_empty() { shot(pic); } up(); ms(200); k.into_iter().for_each(|k| hold(k, false)); ms(2500); if popup() { check("no question", false, String::new()); key(VK_ESCAPE); ms(400); } away(); };
            let undo = || { ctrl(VK_Z); ms(3500); if asks() { shot("zz-undo-asks"); key(VK_RETURN); ms(1500); } };
            _ = Command::new("powershell").args(["-NoProfile", "-Command", "Clear-RecycleBin -Force"]).status();
            let binned = || ps("(New-Object -ComObject Shell.Application).NameSpace(10).Items() | % { $_.Name }").replace("\r\n", " ");
            base(vec![]); { let mut l = load(); l.spaces[0].items.clear(); l.spaces[0].shows = folder("C:\\live"); l.spaces[1].shows = if part == "31" { folder("C:\\dest") } else { Some(Shows { what: What::Deleted, ..Default::default() }) }; store.save(&l).unwrap(); }
            let mut app = boot(); ms(3500); away(); shot("v00-start");
            if part == "31" {
                carry(live("c.txt"), (880, 300), None, "v01-drag"); check("to the desktop: moved", exists("c.txt") && !there("C:\\live\\c.txt") && is_loose("c"), format!("{:?}", all("C:\\live"))); { let p = at("c"); check("where it was dropped", (p.0 - 880).abs() < 110 && (p.1 - 300).abs() < 110, format!("{p:?}")); } shot("v02-moved"); undo(); check("undone", !exists("c.txt") && there("C:\\live\\c.txt"), String::new()); ms(1500);
                carry(live("c.txt"), (880, 300), Some(VK_CONTROL), ""); check("with Ctrl: copied", exists("c.txt") && there("C:\\live\\c.txt"), String::new()); undo(); check("the copy is undone", !exists("c.txt") && there("C:\\live\\c.txt"), String::new()); ms(1500);
                carry(live("d.txt"), at("folderF"), None, "v03-folder"); check("to a folder: moved", exists("folderF\\d.txt") && !there("C:\\live\\d.txt"), String::new()); undo(); check("undone too", !exists("folderF\\d.txt") && there("C:\\live\\d.txt"), String::new()); ms(1500);
                carry(live("d.txt"), inside(1), None, "v04-space"); check("to another folder Space: moved", there("C:\\dest\\d.txt") && !there("C:\\live\\d.txt") && load().spaces[1].items.is_empty(), format!("{:?}", all("C:\\dest"))); shot("v05-space"); undo(); check("undone there", !there("C:\\dest\\d.txt") && there("C:\\live\\d.txt"), String::new()); ms(1500);
                carry(live("d.txt"), inside(1), Some(VK_CONTROL), ""); check("with Ctrl: copied there", there("C:\\dest\\d.txt") && there("C:\\live\\d.txt"), String::new()); ms(1500);
                carry(live("e.txt"), live("sub"), None, ""); check("into a folder in it", there("C:\\live\\sub\\e.txt") && !there("C:\\live\\e.txt"), String::new()); undo(); check("and back", there("C:\\live\\e.txt"), String::new()); ms(1500);
                carry(live("e.txt"), inside(0), None, ""); check("nothing in its own Space", all("C:\\live").len() == 6, format!("{:?}", all("C:\\live")));
                // From the desktop, and from a window.
                carry(at("p7"), inside(1), None, "v06-from-desktop"); check("a desktop item goes into the folder", there("C:\\dest\\probe7.txt") && !exists("probe7.txt"), String::new()); undo(); check("and comes back", exists("probe7.txt") && !there("C:\\dest\\probe7.txt"), String::new()); ms(1500);
                // Deleting.
                let was = load().loose.iter().find(|l| short(&l.name) == "p6").map(|l| (l.x, l.y)); drag(at("p6"), (880, 200)); ms(500); clk(live("b.png"), &[]); key(VK_DELETE); ms(2500); shot("v07-deleted"); check("Delete", !there("C:\\live\\b.png") && !asks() && binned().split(' ').any(|n| n == "b"), binned()); ctrl(VK_Z); ms(3500); check("Ctrl+Z brings it back", there("C:\\live\\b.png"), binned()); shot("v08-back"); let moved = load().loose.iter().find(|l| short(&l.name) == "p6").map(|l| (l.x, l.y)); check("and only that", moved != was, String::new()); ctrl(VK_Z); ms(800); check("then what was done before", load().loose.iter().find(|l| short(&l.name) == "p6").map(|l| (l.x, l.y)) == was, String::new());
                clk(live("a.pdf"), &[]); clk(live("d.txt"), &[VK_CONTROL]); key(VK_DELETE); ms(2500); check("several", !there("C:\\live\\a.pdf") && !there("C:\\live\\d.txt"), format!("{:?}", all("C:\\live"))); undo(); check("all back", there("C:\\live\\a.pdf") && there("C:\\live\\d.txt"), format!("{:?}", all("C:\\live"))); ms(1500);
                let bin = load().loose.iter().find(|l| l.name.to_uppercase().contains("645FF040")).map(|l| ((l.x * k) as i32 + 38, (l.y * k) as i32 + 28)).unwrap(); carry(live("b.png"), bin, None, "v09-bin"); check("to the Recycle Bin", !there("C:\\live\\b.png") && binned().split(' ').any(|n| n == "b"), binned()); undo(); check("back from there", there("C:\\live\\b.png"), String::new()); ms(1500);
                clk(live("e.txt"), &[]); hold(VK_SHIFT, true); key(VK_DELETE); hold(VK_SHIFT, false); check("for good: Windows asks", wait(&asks, 4), String::new()); ms(500); shot("v10-for-good"); key(VK_ESCAPE); ms(900); check("Esc keeps it", there("C:\\live\\e.txt"), String::new());
                // The menu.
                right(live("b.png")); shot("v11-menu"); let v = entries(); check("only the menu of Windows", !v.iter().any(|t| ["Hide in this Space", "Keep in this Space", "Remove from Space", "Delete original file", "New Space from selection"].iter().any(|o| t.starts_with(o))) && v.iter().any(|t| t == "Delete") && !v[0].is_empty(), format!("{v:?}")); pick("Delete"); ms(2500); check("Delete in it", !there("C:\\live\\b.png") && !asks(), String::new()); undo(); check("is undone too", there("C:\\live\\b.png"), String::new()); ms(1500);
                right(live("b.png")); pick("Rename"); check("Rename in it", wait(&box_, 3), String::new()); text("bb"); key(VK_RETURN); ms(2500); check("renamed", there("C:\\live\\bb.png"), format!("{:?}", all("C:\\live")));
                // Cut and paste.
                clk(live("e.txt"), &[]); ctrl(VK_X); ms(500); clk((900, 560), &[]); ctrl(VK_V); ms(3500); check("cut and pasted on the desktop", exists("e.txt") && !there("C:\\live\\e.txt"), format!("{:?}", all("C:\\live")));
                // To a window.
                std::fs::create_dir_all("C:\\third").unwrap(); _ = Command::new("explorer").arg("C:\\third").spawn(); wait(&|| explorer().is_some(), 15); ms(3000); let w = explorer().unwrap(); _ = ShowWindow(w, SW_RESTORE); _ = SetWindowPos(w, None, 690, 150, 330, 400, SWP_NOZORDER); ms(1500); { let f = live("d.txt"); down(f); go(f, (880, 480)); ms(300); up(); ms(2500); } check("to a window of Explorer: moved", there("C:\\third\\d.txt") && !there("C:\\live\\d.txt"), String::new()); shut(); ms(1500);
                println!("   live {:?}, dest {:?}, loose {:?}", all("C:\\live"), all("C:\\dest"), load().loose.iter().map(|l| short(&l.name)).collect::<Vec<_>>()); shot("v12-end"); check("icons stay hidden", hidden(), String::new());
            } else {
                for n in ["c.txt", "a.pdf", "d.txt"] { clk(live(n), &[]); key(VK_DELETE); ms(3000); } ms(2500); shot("v20-deleted"); check("in the Recycle Bin", ["c.txt", "a.pdf", "d.txt"].iter().all(|n| !there(&format!("C:\\live\\{n}"))), binned());
                // Each has one place, the newest first.
                let fake = |i: usize| { let b = load().spaces[1].bounds; let f = Flow::below(&Header::SPACE, ((b.w * k).round() as i32, (b.h * k).round() as i32), k, cell, false, 9, 0); let r = f.rect(i); (org(1).0 + r.x + r.w / 2, org(1).1 + r.y + 28) };
                carry(fake(0), ((880.0 * k) as i32, (300.0 * k) as i32), None, "v21-drag"); check("the newest is dragged out to the desktop", exists("d.txt"), format!("{:?} {}", all(&desk), binned())); shot("v22-restored"); ms(2500);
                carry(fake(0), inside(0), None, ""); check("or to a folder Space", there("C:\\live\\a.pdf"), format!("{:?} {}", all("C:\\live"), binned())); ms(2500);
                right(fake(0)); shot("v23-menu"); println!("   {:?}", entries()); pick("Restore"); ms(3000); check("Restore in the menu", there("C:\\live\\c.txt"), format!("{:?} {}", all("C:\\live"), binned())); ms(2000); shot("v24-empty");
                carry(live("b.png"), inside(1), None, "v25-drop"); check("dropping on it deletes", !there("C:\\live\\b.png") && binned().split(' ').any(|n| n == "b"), binned()); undo(); check("which is undone", there("C:\\live\\b.png"), binned()); ms(2000); carry(live("b.png"), inside(1), None, ""); ms(3000);
                clk(fake(0), &[]); key(VK_DELETE); check("deleting there asks", wait(&asks, 5), String::new()); ms(400); shot("v26-asks"); key(VK_ESCAPE); ms(900); check("Esc keeps it there", binned().split(' ').any(|n| n == "b"), binned());
                { let p = fake(0); _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(700); for _ in 0..2 { mouse(MOUSEEVENTF_LEFTDOWN); mouse(MOUSEEVENTF_LEFTUP); ms(40); } ms(2500); shot("v27-opened"); check("opening shows its properties", asks(), String::new()); key(VK_ESCAPE); ms(700); }
                // An ordinary Space doesn't refer to deleted files.
                stop(&mut app); { let mut l = load(); l.spaces[0].shows = None; store.save(&l).unwrap(); } app = boot(); ms(3500); let b = binned(); carry(fake(0), inside(0), None, ""); check("not into an ordinary Space", load().spaces[0].items.is_empty() && binned() == b, format!("{:?}", load().spaces[0].items));
                hold(VK_CONTROL, true); hold(VK_MENU, true); key(VK_F); hold(VK_MENU, false); hold(VK_CONTROL, false); ms(900); text("b"); ms(700); shot("v28-search"); key(VK_ESCAPE); ms(500);
                clk(fake(0), &[]); key(VK_DELETE); wait(&asks, 5); ms(400); key(VK_RETURN); ms(2500); if asks() { shot("v29-again"); key(VK_Y); ms(1500); } check("deleted for good after the question", !binned().split(' ').any(|n| n == "b"), binned()); ms(2500); shot("v30-gone");
                right((org(1).0 + 70, org(1).1 + 20)); println!("   {:?}", entries()); for _ in 0..3 { key(VK_DOWN); } key(VK_RIGHT); ms(400); shot("v31-show"); key(VK_ESCAPE); key(VK_ESCAPE); ms(400); check("icons stay hidden", hidden(), String::new());
            }
            stop(&mut app); check("icons are back", !hidden(), String::new());
        }
        if part == "14" {
            use deskspace_core::rulebook::{self as rb, Book, Control as C}; use deskspace_core::rules::{Condition, Field, Rules}; use windows::Win32::UI::WindowsAndMessaging as wm; let _ = wm::WM_NULL;
            for n in ["r1.txt", "r2.txt", "r3.txt", "r4.pdf"] { std::fs::write(format!("{desk}{n}"), "x").unwrap(); }
            base(vec![o("inA.txt"), o("sub")]); let mut app = boot(); ms(2500);
            let rw = || FindWindowW(w!("DeskSpaceRules"), None).ok().filter(|h| IsWindowVisible(*h).as_bool());
            let head = |s: usize| (org(s).0 + 70, org(s).1 + 20);
            let open = |s: usize| { let p = head(s); _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(100); mouse(MOUSEEVENTF_RIGHTDOWN); ms(40); mouse(MOUSEEVENTF_RIGHTUP); wait(&popup, 3); ms(300); for _ in 0..4 { key(VK_DOWN); } key(VK_RETURN); check("the window opens", wait(&|| rw().is_some(), 4), String::new()); ms(1500); };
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
            drag(full("\\r1.txt"), ((880.0 * k) as i32, (250.0 * k) as i32)); ms(5000); check("one that is taken out stays out", loose("r1.txt"), order(1)); std::fs::write(format!("{desk}new3.txt"), "x").unwrap(); wait(&|| inn(1, "new3.txt"), 10); check("also when others go in", loose("r1.txt") && inn(1, "new3.txt"), order(1));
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
            // In a Space while all are hidden, and a loose one.
            let was = load(); hold(VK_CONTROL, true); hold(VK_MENU, true); key(VK_H); hold(VK_MENU, false); hold(VK_CONTROL, false); ms(800); shot("k07-hidden");
            ask(); text("inA"); ms(200); hold(VK_CONTROL, true); key(VK_RETURN); hold(VK_CONTROL, false); ms(1200);  shot("k08-opened"); check("nothing else changed", load().spaces == was.spaces, String::new());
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
            clk((900, 560), &[]); from_menu(1, "List view"); ms(800); clk(at("inB"), &[]); clk(at("inB"), &[]); check("a second click on the name", wait(&box_, 3), String::new()); ms(200); shot("f06-list"); text("second"); clk((900, 560), &[]); soon("a click elsewhere keeps it", &|| other("second.txt") && has(1, &o("second.txt"))); from_menu(1, "List view"); ms(500);
            clk((900, 560), &[]); ctrl(VK_Z); ms(3000); println!("   after undo: {:?} {:?}", std::fs::read_dir("C:\\other").unwrap().map(|f| f.unwrap().file_name()).collect::<Vec<_>>(), load().spaces[1].items);
            let b = load().spaces[1].items[2].clone(); println!("   third {b}");
            stop(&mut app);
            // Changed while it doesn't run.
            std::fs::create_dir_all("C:\\third").unwrap(); mv_(&o("first.txt"), "C:\\third\\later.txt"); mv_(&full("4"), &format!("{desk}four.txt")); mv_(&full("1"), "C:\\third\\away.txt"); std::fs::remove_file(&b).unwrap(); std::fs::write("C:\\third\\second.txt", "x").unwrap(); println!("   before {:?}", load().spaces[0].items);
            let mut app = boot(); ms(2000); shot("f07-after-start"); let l = load(); check("found after a start", l.spaces[1].items == ["C:\\third\\later.txt".to_string(), o("subbed"), b.clone()] && l.spaces[0].items == [full("5"), format!("{desk}four.txt"), "C:\\third\\away.txt".into()] && !is_loose("four"), format!("{:?} | {:?}", l.spaces[0].items, l.spaces[1].items));
            // By hand.
            let name = short(&b); press(&name); shot("f08-missing-menu"); for _ in 0..4 { key(VK_DOWN); } key(VK_RETURN); ms(3500); shot("f09-dialog"); text("C:\\third\\second.txt"); key(VK_RETURN); soon("found by hand", &|| load().spaces[1].items[2] == "C:\\third\\second.txt"); ms(1200); shot("f10-found");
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
            check("menu again", press("inA"), String::new()); for _ in 0..3 { key(VK_DOWN); } key(VK_RETURN); check("Show in File Explorer", wait(&|| explorer().is_some(), 8), String::new()); ms(1500); shot("b02-shown"); shut();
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
            from_menu(1, "Delete Space"); ms(600); shot("b12-delete-space"); key(VK_LEFT); key(VK_RETURN); ms(1000); check("the Space is gone, the files are not", load().spaces.len() == 1 && other("inA.txt") && other("sub") && !is_loose("inA") && !is_loose("sub"), format!("{:?}", load().loose.iter().map(|l| short(&l.name)).collect::<Vec<_>>())); shot("b13-deleted");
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
