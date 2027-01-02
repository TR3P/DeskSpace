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
    std::thread::spawn(|| { std::thread::sleep(std::time::Duration::from_secs(150)); println!("TIMED OUT"); _ = std::process::Command::new("powershell").args(["-NoProfile", "-File", "shot.ps1", "zz-timeout"]).status(); std::process::exit(9); });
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
        let wait = |f: &dyn Fn() -> bool, s: u64| { let t = Instant::now(); while !f() && t.elapsed().as_secs() < s { ms(30); } f() };
        let ps = |c: &str| { let o = Command::new("powershell").args(["-NoProfile", "-Command", c]).output().unwrap(); String::from_utf8_lossy(&o.stdout).trim().to_string() };
        let asks = || FindWindowW(w!("#32770"), None).is_ok_and(|h| IsWindowVisible(h).as_bool());
        for d in ["live", "ref"] { std::fs::create_dir_all(format!("C:\\{d}")).unwrap(); } for i in 10..70 { for d in ["live", "ref"] { std::fs::write(format!("C:\\{d}\\x{i}.txt"), "x").unwrap(); } }
        for i in 1..=5 { std::fs::write(format!("C:\\live\\f{i}.txt"), "x").unwrap(); std::fs::write(format!("C:\\del{i}.txt"), "x").unwrap(); }
        _ = ps("Clear-RecycleBin -Force; Add-Type -AssemblyName Microsoft.VisualBasic; 1..5 | % { [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile(\"C:\\del$_.txt\",'OnlyErrorDialogs','SendToRecycleBin'); Start-Sleep -Milliseconds 300 }");
        let mut l = seed(); let small = Appearance { icon_size: Some(IconSize::Large), ..Default::default() };
        let space = |n: &str, y: f64, list: bool| Space { name: n.into(), id: n.into(), bounds: Area::new(760.0, y, 250.0, 225.0), list, gathered: true, ..Default::default() };
        l.spaces = vec![Space { items: ["1", "2", "3", "4"].map(full).into_iter().chain((10..70).map(|i| format!("C:\\ref\\x{i}.txt"))).collect(), ..space("list", 10.0, true) }, Space { shows: Some(Shows { what: What::Deleted, ..Default::default() }), ..space("bin", 245.0, true) }, Space { appearance: small, shows: Some(Shows { what: What::Folder, folder: "C:\\live".into(), ..Default::default() }), ..space("folder", 480.0, false) }];
        store.save(&l).unwrap();
        let mut app = boot(); ms(6000); away(); shot("f0-start");
        let rows = |s: usize, n: usize| { let b = l.spaces[s].bounds; let f = Flow::below(&Header::SPACE, (b.w as i32, b.h as i32), k, (0, deskspace_core::flow::list_row(None, k)), true, n.max(1), 0); let r = f.rect(n.saturating_sub(1)); (b.x as i32 + 125, b.y as i32 + r.y + r.h / 2, r.y + r.h) };
        let (x0, y0, w, h) = (760, 0, 250, 720);
        let screen = GetDC(None); let dc = CreateCompatibleDC(Some(screen));
        let mut info = BITMAPINFO::default(); info.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() };
        let mut bits = std::ptr::null_mut(); let bmp = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).unwrap(); SelectObject(dc, bmp.into());
        // Watches the three Spaces, and compares each picture with the last one.
        let watch = |what: &str, press: VIRTUAL_KEY, areas: [(i32, i32); 3]| {
            let (t, mut frames, mut shots) = (Instant::now(), Vec::<(u128, Vec<u8>)>::new(), 0);
            let mut pressed = false;
            while t.elapsed().as_millis() < 4500 {
                if !pressed && t.elapsed().as_millis() > 200 { pressed = true; for f in [KEYBD_EVENT_FLAGS(0), KEYEVENTF_KEYUP] { SendInput(&[INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: press, dwFlags: f, ..Default::default() } } }], size_of::<INPUT>() as i32); } }
                _ = BitBlt(dc, 0, 0, w, h, Some(screen), x0, y0, SRCCOPY); _ = GdiFlush(); shots += 1;
                let px = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
                if frames.last().is_none_or(|f| f.1 != px) { frames.push((t.elapsed().as_millis(), px.to_vec())); }
            }
            let last = &frames.last().unwrap().1;
            for (name, (top, bottom)) in ["list Space", "rest of the bin Space", "folder Space, large icons"].iter().zip(areas) {
                if bottom <= top { continue; }
                let part = (top * w * 4) as usize..(bottom * w * 4) as usize;
                let off: Vec<_> = frames.iter().map(|f| (f.0, f.1[part.clone()].chunks(4).zip(last[part.clone()].chunks(4)).filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > 24)).count())).filter(|f| f.1 > 30).collect();
                check(&format!("{what}: {name} stays"), off.is_empty(), format!("{shots} looks, {} pictures, wrong (ms, pixels) {off:?}", frames.len()));
            }
        };
        let text_only = |s: usize, to: i32| { let b = l.spaces[s].bounds; (b.y as i32 + 40, b.y as i32 + to) };
        // The oldest is the last row, so the others stay where they are.
        for n in [5usize, 4, 3, 2, 1] {
            let r = rows(1, n); clk((r.0 - 60, r.1), &[]); key(VK_DELETE);
            let asked = wait(&asks, 5); ms(300); if n == 5 { shot("f1-asks"); }
            watch(&format!("deleting {n} of 5"), VK_RETURN, [text_only(0, 220), text_only(1, if n > 1 { rows(1, n - 1).2 } else { 0 }), text_only(2, 220)]);
            let left = ps("(New-Object -ComObject Shell.Application).NameSpace(10).Items().Count"); check("deleted after the question", asked && left == (n - 1).to_string(), left);
        }
        shot("f2-empty");
        let b = l.spaces[2].bounds; clk((b.x as i32 + 50, b.y as i32 + 80), &[]);
        watch("deleting in the folder Space", VK_DELETE, [text_only(0, 220), (0, 0), (0, 0)]); println!("   left {}", std::fs::read_dir("C:\\live").unwrap().count());
        shot("f3-end"); stop(&mut app);
    }
    println!("{} failed", failed.get()); Ok(())
}
