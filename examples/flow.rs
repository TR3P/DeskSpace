#[cfg(windows)]
#[path = "../src/win/icons.rs"]
#[allow(dead_code)]
mod icons;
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
    std::thread::spawn(|| { std::thread::sleep(std::time::Duration::from_secs(170)); println!("TIMED OUT"); _ = std::process::Command::new("powershell").args(["-NoProfile", "-File", "shot.ps1", "zz-timeout"]).status(); std::process::exit(9); });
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
        let hold = |k: VIRTUAL_KEY, on: bool| { SendInput(&[INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, dwFlags: if on { KEYBD_EVENT_FLAGS(0) } else { KEYEVENTF_KEYUP }, ..Default::default() } } }], size_of::<INPUT>() as i32); ms(30); };
        let away = || { _ = SetCursorPos(900, 560); mouse(MOUSEEVENTF_MOVE); ms(350); };
        let clk = |p: (i32, i32), keys: &[VIRTUAL_KEY]| { _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(60); keys.iter().for_each(|k| hold(*k, true)); mouse(MOUSEEVENTF_LEFTDOWN); ms(30); mouse(MOUSEEVENTF_LEFTUP); keys.iter().for_each(|k| hold(*k, false)); ms(60); away(); };

        let load = || store.load().0;
        let sp = SendMessageW(find_list().unwrap().1, 0x1033, None, None).0; let cell = ((sp & 0xffff) as i32, (sp >> 16) as i32); println!("   cell {cell:?}");
        let k = windows::Win32::UI::HiDpi::GetDpiForWindow(find_list().unwrap().1) as f64 / 96.0;
        let short = |n: &str| n.rsplit('\\').next().unwrap().replace(".txt", "").replace("probe", "p");
        let scroll: RefCell<HashMap<usize, i32>> = RefCell::default();
        let flow = |s: usize| { let l = load(); let b = l.spaces[s].bounds; let n = l.spaces[s].items.iter().filter(|i| std::path::Path::new(i).exists() || i.starts_with("::")).count(); Flow::new(((b.w * k).round() as i32, (b.h * k).round() as i32), k, cell, l.spaces[s].list, n, scroll.borrow().get(&s).copied().unwrap_or(0)) };
        let org = |s: usize| { let b = load().spaces[s].bounds; ((b.x * k).round() as i32, (b.y * k).round() as i32) };
        let place = |s: usize, i: usize| { let (f, o) = (flow(s), org(s)); let r = f.rect(i); (o.0 + r.x + if f.list { 40 } else { r.w / 2 }, o.1 + r.y + if f.list { r.h / 2 } else { 28 }) };
        let order = |s: usize| load().spaces[s].items.iter().map(|n| short(n)).collect::<Vec<_>>().join(" ");
        let at = |n: &str| -> (i32, i32) { let l = load(); for (s, sp) in l.spaces.iter().enumerate() { if let Some(i) = sp.items.iter().filter(|i| std::path::Path::new(i).exists() || i.starts_with("::")).position(|i| short(i) == n) { return place(s, i); } } l.loose.iter().find(|i| short(&i.name) == n).map(|i| ((i.x * k) as i32 + cell.0 / 2, (i.y * k) as i32 + 28)).unwrap_or((900, 700)) };
        let is_loose = |n: &str| load().loose.iter().any(|l| short(&l.name) == n);
        let button = |s: usize, b: Button| { let bo = load().spaces[s].bounds; let a = geometry::button_areas(&Header::CONTAINERS, bo.w, bo.h).into_iter().find(|x| x.0 == b).unwrap().1; (((bo.x + a.x + a.w / 2.0) * k) as i32, ((bo.y + a.y + a.h / 2.0) * k) as i32) };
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
        if part == "1" {
        // The layout of a build with cells.
        let dir = std::path::PathBuf::from(std::env::var("LOCALAPPDATA").unwrap()).join("DeskSpace").join("Native"); std::fs::create_dir_all(&dir).unwrap();
        let q = |n: &str| format!("{desk}{n}").replace('\\', "\\\\");
        std::fs::write(dir.join("layout.json"), format!(r#"{{"Containers":true,"Spaces":[{{"Id":"w","Name":"Work","Gathered":true,"Bounds":{{"X":420,"Y":60,"W":260,"H":250}},"Grid":[{{"Name":"{}","Col":0,"Row":1}},{{"Name":"{}","Col":1,"Row":0}}]}},{{"Id":"p","Name":"Plain","Gathered":true,"Bounds":{{"X":420,"Y":420,"W":260,"H":150}}}}],"Loose":[]}}"#, q("probe2.txt"), q("probe1.txt"))).unwrap();
        println!("   read {:?}", store.load().0.spaces.iter().map(|s| (s.bounds, s.items.len())).collect::<Vec<_>>());
        let mut app = boot(); shot("f00-start");
        is("cells become an order", order(0), "p1 p2"); check("a copy of the old layout", dir.join("layout.cells.json").exists(), String::new());
        check("clicks reach the items", under(at("p1").0, at("p1").1) == "DeskSpaceGrip" && under(at("p3").0, at("p3").1) == "DeskSpaceItem", format!("{:?} {:?}", at("p1"), at("p3")));
        // To the end, wherever they are dropped.
        drag(at("p3"), at("p1")); is("on an item: to the end", order(0), "p1 p2 p3");
        clk(at("p4"), &[]); clk(at("p5"), &[VK_CONTROL]); let f = at("p4"); down(f); go(f, (o.0 + 60, o.1 + 20)); ms(100); shot("f01-hover-header"); up(); away(); is("two on the header: to the end", order(0), "p1 p2 p3 p4 p5"); shot("f02-five");
        // Changing the order.
        clk((900, 560), &[]); let f = at("p5"); down(f); go(f, at("p1")); ms(150); shot("f03-reorder"); up(); away(); is("last to first", order(0), "p5 p1 p2 p3 p4");
        drag(at("p5"), at("p2")); is("first to third", order(0), "p1 p2 p5 p3 p4");
        { let f = at("p1"); drag(f, (at("p4").0 + cell.0, at("p4").1)); } is("to the end", order(0), "p2 p5 p3 p4 p1");
        clk((900, 560), &[]); clk(at("p2"), &[]); clk(at("p3"), &[VK_CONTROL]); { let f = at("p2"); down(f); go(f, at("p1")); ms(120); shot("f04-two"); up(); away(); } is("two at once", order(0), "p5 p4 p1 p2 p3");
        { let f = at("p4"); down(f); go(f, at("p2")); ms(60); key(VK_ESCAPE); ms(300); up(); away(); } is("Esc keeps the order", order(0), "p5 p4 p1 p2 p3");
        clk((900, 560), &[]);
        // More than fit.
        drag(at("p6"), mid); drag(at("p7"), mid); shot("f05-scrollbar"); is("seven", order(0), "p5 p4 p1 p2 p3 p6 p7"); println!("   {:?}", flow(0).max_scroll());
        let m = flow(0).max_scroll(); check("it scrolls", m > 0, format!("{m}")); scroll.borrow_mut().insert(0, m); shot("f06-end"); let pic = at("p7"); drag(pic, (800, 600)); check("it shows the end after a drop", is_loose("p7"), order(0)); drag(at("p7"), mid); 
        wheel(mid, 120); scroll.borrow_mut().insert(0, 0); shot("f07-wheel-up"); drag(at("p5"), (800, 600)); check("the wheel goes up", is_loose("p5"), order(0)); is("order", order(0), "p4 p1 p2 p3 p6 p7"); drag(at("p5"), mid); wheel(mid, -120); wheel(mid, -120); { let m = flow(0).max_scroll(); scroll.borrow_mut().insert(0, m); } shot("f08-wheel-down");
        { let (all, th) = flow(0).bar().unwrap(); let o = org(0); let a = (o.0 + th.x + 2, o.1 + th.y + th.h / 2); down(a); go(a, (a.0, a.1 - 200)); shot("f09-thumb"); up(); away(); scroll.borrow_mut().insert(0, 0); let f = at("p4"); drag(f, (800, 600)); check("the thumb scrolls", is_loose("p4"), order(0)); drag(at("p4"), mid); }
        { let (all, _) = flow(0).bar().unwrap(); let o = org(0); clk((o.0 + all.x + 6, o.1 + all.y + 4), &[]); scroll.borrow_mut().insert(0, 0); let f = at("p1"); drag(f, (800, 600)); check("a click on the track", is_loose("p1"), order(0)); drag(at("p1"), mid); wheel(mid, 1200); scroll.borrow_mut().insert(0, 0); }
        // Scrolls along while something is dragged.
        println!("   {}", order(0)); { let first = load().spaces[0].items[0].clone(); let n = short(&first); let f = at(&n); let b = (org(0).0 + 40, org(0).1 + 236); down(f); go(f, b); ms(900); shot("f10-auto-scroll"); up(); away(); println!("   {}", order(0)); let i = load().spaces[0].items.iter().position(|x| *x == first).unwrap(); check("scrolls while reordering", i >= 6, format!("{i}")); }
        wheel(mid, 1200); wheel(mid, 1200);
        stop(&mut app); }
        if part == "2" {
            store.save(&seed()).unwrap(); let mut app = boot(); shot("f00-start");
        // List.
        clk(button(0, Button::View), &[]); check("list on", load().spaces[0].list, String::new()); ms(500); shot("f11-list"); _ = SetCursorPos(button(0, Button::View).0, button(0, Button::View).1); mouse(MOUSEEVENTF_MOVE); ms(300); shot("f12-list-buttons");
        let before = order(0); let names: Vec<_> = before.split(' ').map(String::from).collect(); { let f = at(&names[2]); clk(f, &[]); shot("f13-list-selected"); down(f); go(f, at(&names[0])); ms(120); shot("f14-list-drag"); up(); away(); } is("order in the list", order(0), &{ let mut n = names.clone(); let x = n.remove(2); n.insert(0, x); n.join(" ") });
        { let n = short(&load().spaces[0].items[1]); clk(at(&n), &[]); ms(100); key(VK_F2); ms(600); check("F2 in a list", renaming(), n.clone()); shot("f15-list-name"); text("inlist"); key(VK_RETURN); ms(2500); check("renamed", exists("inlist.txt") && order(0).contains("inlist"), order(0)); shot("f16-list-renamed"); let w = menu("list", at("inlist"), true); check("menu in a list", w > 250, format!("{w}")); }
        { let f = at("inlist"); drag(f, (800, 600)); check("out of the list", is_loose("inlist"), format!("{:?}", at("inlist"))); shot("f17-out"); drag(at("inlist"), mid); is("back at the end", order(0).split(' ').last().unwrap().into(), "inlist"); shot("f18-list-end"); }
        // Search, only in one Space.
        drag(at("p8"), (org(1).0 + 100, org(1).1 + 90)); is("in the other Space", order(1), "p8");
        clk(button(0, Button::Search), &[]); ms(300); shot("f19-search"); text("PROBE1"); ms(300); shot("f20-found"); key(VK_RETURN); ms(300); shot("f21-kept"); let full = order(0); is("nothing moved", order(0), &full);
        { scroll.borrow_mut().insert(0, 0); let f = place(0, 0); drag(f, (800, 600)); check("only the found one shows", is_loose("p1"), order(0)); drag(at("p1"), mid); }
        ms(300); shot("f22-after-drop"); clk(button(0, Button::View), &[]); check("icons again", !load().spaces[0].list, String::new()); wheel(mid, 1200); shot("f23-icons");
        clk(button(0, Button::Search), &[]); ms(300); text("1"); key(VK_RETURN); ms(200); clk(button(0, Button::Search), &[]); ms(200); shot("f24-cleared"); clk(button(0, Button::Search), &[]); ms(300); text("2"); key(VK_ESCAPE); ms(300); shot("f25-esc");
        { let n = order(0).split(' ').next().unwrap().to_string(); let f = at(&n); drag(f, (800, 600)); check("all show after Esc", is_loose(&n), order(0)); drag(at(&n), mid); wheel(mid, 1200); }
        stop(&mut app); }
        if part == "3" {
            store.save(&seed()).unwrap(); let mut app = boot(); shot("f00-start");
        // Loose items stop Spaces.
        println!("   loose {:?}", items().iter().map(|a| (a.x as i32, a.y as i32)).collect::<Vec<_>>());
        { let o = org(0); let h = (o.0 + 40, o.1 + 20); down(h); go(h, (h.0 - 400, h.1)); ms(150); shot("f26-stopped"); up(); away(); let b = load().spaces[0].bounds; let right = items().iter().filter(|i| i.y < b.bottom() && i.bottom() > b.y).map(|i| i.right()).fold(0.0, f64::max); check("a Space stops at a loose item", b.x < 420.0 && (b.x - right).abs() < 2.0 && clear(), format!("{b:?} {right}")); }
        let mut r = 12345u32; let mut rnd = |n: i32| { r = r.wrapping_mul(1103515245).wrapping_add(12345); ((r >> 16) as i32) % n }; let mut bad = 0; let mut c = cpu(&app); let mut steps = 0;
        for j in 0..50 { let s = (rnd(2)) as usize; let b = load().spaces[s].bounds; let (x, y) = (b.x as i32, b.y as i32); let a = if j % 3 == 0 { (b.right() as i32 - 3, b.bottom() as i32 - 3) } else if j % 3 == 1 { (x + 2, y + 60) } else { (x + 12, y + 20) }; down(a); for _ in 0..3 { go((a.0, a.1), (rnd(1000), rnd(700))); steps += 16; } up(); if !clear() { bad += 1; println!("   {j}: {:?}", load().spaces.iter().map(|s| s.bounds).collect::<Vec<_>>()); shot(&format!("f27-bad-{j}")); } }
        check("50 random moves never cover an item", bad == 0, format!("{bad}; {:.1} ms of work per step", (cpu(&app) - c) / steps as f64)); shot("f28-after-random");
        stop(&mut app); { let l = load(); println!("   {:?} {} {}", l.spaces.iter().map(|s| s.bounds).collect::<Vec<_>>(), order(0), order(1)); let mut l = l; l.spaces[0].bounds = Area::new(420.0, 60.0, 260.0, 250.0); l.spaces[1].bounds = Area::new(420.0, 420.0, 260.0, 150.0); store.save(&l).unwrap(); }
        let was = load(); let mut app = boot(); check("the same after a restart", load() == was, String::new()); shot("f29-restart");
        // A new Space around a loose item.
        { let n = load().loose.iter().filter(|l| l.x < 300.0).max_by_key(|l| (l.y + l.x) as i32).map(|l| (short(&l.name), l.x, l.y)).unwrap(); println!("   around {n:?}"); open(); click(Control::Create, true); ms(600); let a = ((n.1 + 20.0) as i32, (n.2 + 20.0) as i32); down((a.0 + 150, a.1 + 60)); go((a.0 + 150, a.1 + 60), a); up(); key(VK_RETURN); ms(800); shot("f30-drawn"); let l = load(); check("a new Space takes what it is drawn on", l.spaces.len() == 3 && order(2).contains(&n.0), order(2)); let bounds = l.spaces[2].bounds; println!("   {bounds:?}"); check("clear", clear(), String::new()); clk(button(2, Button::Delete), &[]); ms(500); key(VK_LEFT); key(VK_RETURN); ms(800); shot("f31-deleted"); check("its item is loose again", load().spaces.len() == 2 && is_loose(&n.0), String::new()); }
        stop(&mut app); }
        if part == "4" {
            store.save(&seed()).unwrap(); let mut app = boot(); shot("f00-start");
        // Keys.
        println!("--- keys"); let down_to = |n: &str| { clk(at(n), &[]); };
        let first = order(0).split(' ').next().unwrap().to_string(); let second = order(0).split(' ').nth(1).unwrap().to_string(); focus("start"); clk(at(&first), &[]); focus("click"); key(VK_RIGHT); focus("right"); shot("f32-right"); key(VK_F2); ms(500); check("rename after an arrow", renaming(), String::new()); text("arrow"); key(VK_RETURN); ms(2500); is("the arrow went to the second", order(0).split(' ').nth(1).unwrap().into(), "arrow");
        for _ in 0..3 { key(VK_DOWN); } ms(200); shot("f33-down-scrolled");
        std::fs::write(format!("{desk}kill1.txt"), "x").unwrap(); std::fs::write(format!("{desk}kill2.txt"), "x").unwrap(); ms(3500); check("new files are off the Spaces", clear() && is_loose("kill1"), format!("{:?}", at("kill1")));
        clk(at("kill1"), &[]); clk(at("kill2"), &[VK_CONTROL]); focus("loose"); key(VK_DELETE); ms(100); focus("deleted"); ms(2400); shot("f34-deleted"); check("Delete", !exists("kill1.txt") && !exists("kill2.txt") && exists("arrow.txt"), String::new());
        hold(VK_CONTROL, true); key(VK_Z); hold(VK_CONTROL, false); ms(2500); check("Ctrl+Z", exists("kill1.txt") && exists("kill2.txt"), format!("{} {}", exists("kill1.txt"), exists("kill2.txt")));
        clk(at("kill1"), &[]); hold(VK_CONTROL, true); key(VK_C); ms(800); key(VK_V); hold(VK_CONTROL, false); ms(3000); let copy = std::fs::read_dir(&desk).unwrap().filter_map(|f| f.ok()).map(|f| f.file_name().into_string().unwrap()).filter(|f| f.starts_with("kill1")).collect::<Vec<_>>(); check("Ctrl+C, Ctrl+V", copy.len() == 2, format!("{copy:?}")); shot("f35-copied");
        clk((900, 560), &[]); key(VK_DELETE); ms(1500); check("Delete without a selection", exists("kill1.txt") && exists("arrow.txt") && exists("kill2.txt"), String::new());
        hold(VK_CONTROL, true); key(VK_A); hold(VK_CONTROL, false); ms(200); shot("f36-all");
        clk(at("folderF"), &[]); key(VK_RETURN); let t = Instant::now(); let mut w = None; while w.is_none() && t.elapsed().as_secs() < 8 { w = FindWindowW(w!("CabinetWClass"), None).ok(); ms(10); } check("Enter opens", w.is_some(), format!("{:?}", t.elapsed())); ms(1000); if let Some(w) = w { _ = PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0)); ms(800); }
        open(); ms(300); click(Control::Close, true); ms(500); clk(at("kill2"), &[]); key(VK_DELETE); ms(2500); check("Delete after another window", !exists("kill2.txt"), String::new());
        // Overlay.
        open(); click(Control::Overlay, true); ms(1500); shot("f37-overlay"); click(Control::Containers, false); ms(2500); shot("f38-containers"); click(Control::Close, true); ms(400); check("clear after switching", clear(), String::new()); stop(&mut app);
        }
        if part == "5" {
            store.save(&seed()).unwrap(); let mut app = boot(); let undo = || { hold(VK_CONTROL, true); key(VK_Z); hold(VK_CONTROL, false); ms(2500); };
            drag(at("p8"), at("folderF")); ms(1500); shot("g01-into-folder"); check("into a folder", exists("folderF\\probe8.txt") && !exists("probe8.txt"), String::new());
            clk((900, 560), &[]); undo(); check("undo", exists("probe8.txt"), String::new()); shot("g02-undone");
            { let f = at("p1"); clk((900, 560), &[]); down(f); go(f, at("folderF")); ms(200); shot("g03-over-folder"); go(at("folderF"), (800, 600)); ms(100); shot("g04-beside"); go((800, 600), at("folderF")); ms(100); key(VK_ESCAPE); ms(300); up(); away(); check("Esc over a folder", exists("probe1.txt") && order(0) == "p5 p4 p1 p2 p3 p6 p7", order(0)); }
            clk((900, 560), &[]); clk(at("p1"), &[]); clk(at("p2"), &[VK_CONTROL]); { let f = at("p1"); down(f); go(f, at("folderF")); ms(100); up(); away(); ms(2000); } check("two from a Space into a folder", exists("folderF\\probe1.txt") && exists("folderF\\probe2.txt") && !exists("probe1.txt"), order(0)); shot("g05-two-in");
            undo(); println!("   after undo: {} {} | {}", exists("probe1.txt"), exists("probe2.txt"), order(0));
            let bin = load().loose.iter().find(|l| l.name.contains("645FF040")).map(|l| (l.x as i32 + 39, l.y as i32 + 28)).unwrap();
            drag(at("p5"), bin); ms(2000); shot("g06-bin"); check("into the Recycle Bin", !exists("probe5.txt"), String::new()); clk((900, 560), &[]); undo(); check("undo from the bin", exists("probe5.txt"), String::new()); shot("g07-undone");
            drag(at("folderF"), mid); is("a folder in a Space", order(0).split(' ').last().unwrap().into(), "folderF"); let m = flow(0).max_scroll(); scroll.borrow_mut().insert(0, m); shot("g08-folder-in-space");
            drag(at("p3"), at("folderF")); ms(1500); check("into a folder in the same Space", exists("folderF\\probe3.txt"), order(0)); { let m = flow(0).max_scroll(); wheel(mid, -1200); scroll.borrow_mut().insert(0, m); }
            std::fs::write(format!("{desk}late.txt"), "x").unwrap(); ms(3000); drag(at("late"), at("folderF")); ms(1500); check("into a folder in a Space from outside", exists("folderF\\late.txt"), order(0)); shot("g09");
            { let m = flow(0).max_scroll(); wheel(mid, -1200); scroll.borrow_mut().insert(0, m); } { let f = at("p7"); let t = at("folderF"); let n = order(0); clk((900, 560), &[]); down(f); go(f, (t.0 + cell.0 / 2 - 5, t.1)); ms(150); shot("g10-beside-folder"); up(); away(); check("past a folder", exists("probe7.txt") && order(0).ends_with("p7"), format!("{n} / {}", order(0))); }
            { std::fs::write(format!("{desk}copyme.txt"), "x").unwrap(); ms(3000); drag(at("folderF"), (800, 600)); let f = at("copyme"); clk((900, 560), &[]); hold(VK_CONTROL, true); hold(VK_CONTROL, false); down(f); hold(VK_CONTROL, true); go(f, at("folderF")); ms(150); mouse(MOUSEEVENTF_LEFTUP); ms(150); hold(VK_CONTROL, false); ms(2000); away(); check("Ctrl copies", exists("folderF\\copyme.txt") && exists("copyme.txt"), String::new()); }
            stop(&mut app); }
        if part == "6" {
            use windows::Win32::UI::Shell::*; use windows::Win32::System::Ole::*;
            _ = OleInitialize(None);
            store.save(&seed()).unwrap(); std::fs::create_dir_all("C:\\other").unwrap(); for n in ["inA", "inB", "inC", "inD"] { std::fs::write(format!("C:\\other\\{n}.txt"), "x").unwrap(); }
            let mut app = boot(); _ = Command::new("explorer").arg("C:\\other").spawn(); let t = Instant::now(); let mut w = None; while w.is_none() && t.elapsed().as_secs() < 15 { w = FindWindowW(w!("CabinetWClass"), None).ok(); ms(50); } ms(3000);
            let w = w.unwrap(); _ = ShowWindow(w, SW_RESTORE); _ = SetWindowPos(w, None, 690, 150, 330, 400, SWP_NOZORDER); ms(1500); shot("h00-window"); let into = (880, 480);
            let other = |n: &str| std::path::Path::new(&format!("C:\\other\\{n}")).exists();
            { let f = at("p8"); clk((560, 640), &[]); down(f); go(f, (600, 640)); go((600, 640), into); ms(300); shot("h01-over-window"); up(); ms(2500); check("out into a window", other("probe8.txt") && !exists("probe8.txt"), String::new()); shot("h02-moved"); }
            { let f = at("p1"); down(f); go(f, into); ms(200); go(into, (org(1).0 + 100, org(1).1 + 90)); ms(200); shot("h03-back"); up(); ms(500); is("out and back in, to another Space", order(1), "p1"); check("still a file", exists("probe1.txt") && !other("probe1.txt"), String::new()); shot("h04"); }
            { let f = at("p1"); down(f); go(f, into); ms(200); key(VK_ESCAPE); ms(500); up(); is("Esc over a window", order(1), "p1"); check("nothing moved", !other("probe1.txt"), String::new()); }
            clk(at("p2"), &[]); clk(at("p3"), &[VK_CONTROL]); { let f = at("p2"); down(f); go(f, into); ms(200); up(); ms(2500); check("two out", other("probe2.txt") && other("probe3.txt") && !exists("probe2.txt"), order(0)); shot("h05-two"); }
            // From other windows. This process is the source.
            _ = PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0)); ms(1000);
            unsafe extern "system" fn pr(h: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT { DefWindowProcW(h, m, a, b) } RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(pr), lpszClassName: w!("DeskSpaceProbe"), ..Default::default() });
            unsafe fn mv(x: i32, y: i32) { _ = SetCursorPos(x, y); SendInput(&[INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: MOUSEEVENTF_MOVE, ..Default::default() } } }], size_of::<INPUT>() as i32); sleep(Duration::from_millis(15)); }
            unsafe fn bt(f: MOUSE_EVENT_FLAGS) { SendInput(&[INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: f, ..Default::default() } } }], size_of::<INPUT>() as i32); }
            _ = open(); ms(500); let sw = window().unwrap(); let r = rect(sw); let grab = ((r.left + r.right) / 2, r.top + 12); println!("   grab {grab:?}");
            let pull = |path: &str, to: (i32, i32), pic: &str| {
                let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path), None).unwrap(); let data: windows::Win32::System::Com::IDataObject = item.BindToHandler(None, &BHID_DataObject).unwrap();
                let own = CreateWindowExW(WS_EX_TOPMOST, w!("DeskSpaceProbe"), None, WS_POPUP | WS_VISIBLE, 960, 700, 40, 40, None, None, None, None).unwrap();
                _ = SetCursorPos(980, 720); ms(100); bt(MOUSEEVENTF_LEFTDOWN); ms(150); let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); }
                let pic = pic.to_string(); let h = std::thread::spawn(move || unsafe { sleep(Duration::from_millis(300)); for k in 0..=25 { mv(980 + (to.0 - 980) * k / 25, 720 + (to.1 - 720) * k / 25); } sleep(Duration::from_millis(250)); _ = Command::new("powershell").args(["-NoProfile", "-File", "shot.ps1", &pic]).status(); mv(to.0 + 1, to.1); bt(MOUSEEVENTF_LEFTUP); });
                println!("   pull {path}, button {}", GetKeyState(1)); let e = SHDoDragDrop(Some(own), &data, None, DROPEFFECT(7)); println!("   dropped"); _ = h.join(); _ = DestroyWindow(own); println!("   {path} to {to:?}: {e:?}"); let t = Instant::now(); while t.elapsed().as_millis() < 2500 { while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); } ms(10); }
            };
            click(Control::Close, true); ms(300);
            pull("C:\\other\\inA.txt", at("p5"), "h06-from-window"); check("into a Space, at the end", order(0).ends_with("inA") && exists("inA.txt"), order(0)); shot("h07");
            pull("C:\\other\\inB.txt", (840, 300), "h08-to-desktop"); { let p = at("inB"); check("on the desktop, where it was dropped", is_loose("inB") && (p.0 - 840).abs() < 80 && (p.1 - 300).abs() < 100, format!("{p:?}")); shot("h09"); }
            pull("C:\\other\\inC.txt", at("folderF"), "h10-to-folder"); check("into a folder", exists("folderF\\inC.txt"), String::new());
            pull(&format!("{desk}inB.txt"), (org(1).0 + 100, org(1).1 + 100), "h11-known"); check("one of the desktop into a Space", order(1).ends_with("inB") && exists("inB.txt"), order(1));
            { let hid = icons::Icons::open(find_list().unwrap().1).unwrap().items().unwrap().into_iter().find(|i| i.name.contains("645FF040")).unwrap().at; println!("   the hidden bin {hid:?}"); let b = load().loose.iter().find(|l| l.name.contains("645FF040")).map(|l| (l.x as i32 + 39, l.y as i32 + 28)).unwrap(); drag(b, (600, 640)); shot("h12-bin-moved"); pull("C:\\other\\inD.txt", b, "h13-old-bin-place"); check("not into a hidden icon", exists("inD.txt"), format!("{:?}", at("inD"))); shot("h14"); }
            stop(&mut app); }
    }
    println!("{} failed", failed.get());
    Ok(())
}
