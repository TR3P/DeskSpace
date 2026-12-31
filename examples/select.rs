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
        let load = || store.load().0;
        let two = |a: Vec<GridItem>| Layout { containers: true, spaces: vec![
            Space { name: "Work".into(), bounds: Area::new(420.0, 60.0, 260.0, 250.0), grid: a, gathered: true, ..Default::default() },
            Space { name: "Plain".into(), bounds: Area::new(420.0, 330.0, 260.0, 150.0), gathered: true, ..Default::default() }], ..Default::default() };
        store.save(&two(vec![item(1, 0, 0), item(2, 2, 0)])).unwrap();
        let t = Instant::now(); let mut app = Command::new(exe0).spawn().unwrap(); while !hidden() && t.elapsed().as_secs() < 12 { ms(5); } ms(2000);
        let short = |n: &str| n.rsplit('\\').next().unwrap().replace(".txt", "").replace("probe", "p");
        // Every item and the middle of its picture.
        let all = || -> Vec<(String, (i32, i32))> { let l = load(); let k = load().loose.iter().map(|i| (short(&i.name), (i.x as i32 + 38, i.y as i32 + 26))).chain(l.spaces.iter().flat_map(|s| s.grid.iter().map(|g| (short(&g.name), (s.bounds.x as i32 + 8 + 78 * g.col + 38, s.bounds.y as i32 + 34 + 98 * g.row + 26))))).collect::<Vec<_>>(); k };
        let at = |n: &str| all().into_iter().find(|i| i.0 == n).map(|i| i.1).unwrap_or((900, 700));
        let cells = |s: usize| { let l = load(); let mut c: Vec<_> = l.spaces[s].grid.iter().map(|g| (g.row, g.col, short(&g.name))).collect(); c.sort(); c.into_iter().map(|c| format!("{}{}={}", c.1, c.0, c.2)).collect::<Vec<_>>().join(" ") };
        let colors = || -> Vec<(String, u32)> { let dc = GetDC(None); let o = all().into_iter().map(|(n, p)| (n, GetPixel(dc, p.0 - 32, p.1 + 2).0)).collect(); ReleaseDC(None, dc); o };
        let hold = |k: VIRTUAL_KEY, on: bool| { SendInput(&[INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, dwFlags: if on { KEYBD_EVENT_FLAGS(0) } else { KEYEVENTF_KEYUP }, ..Default::default() } } }], size_of::<INPUT>() as i32); ms(30); };
        let away = || { _ = SetCursorPos(900, 560); mouse(MOUSEEVENTF_MOVE); ms(350); };
        let clk = |p: (i32, i32), keys: &[VIRTUAL_KEY]| { _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(60); keys.iter().for_each(|k| hold(*k, true)); mouse(MOUSEEVENTF_LEFTDOWN); ms(30); mouse(MOUSEEVENTF_LEFTUP); keys.iter().for_each(|k| hold(*k, false)); ms(60); away(); };
        let base = || { clk((900, 560), &[]); ms(200); colors() };
        let sel = |b: &Vec<(String, u32)>| { let mut o: Vec<String> = colors().into_iter().zip(b).filter(|(a, b)| a != *b).map(|a| a.0.0).collect(); o.sort(); o.join(" ") };
        let is = |t: &str, got: String, want: &str| check(t, got == want, format!("{got} / {want}"));
        _ = SetDoubleClickTime(60);
        println!("   {:?}", all()); println!("   floor under empty: {} / between items in a Space: {}", under(900, 560), under(540, 280));
        let b = base(); is("nothing selected", sel(&b), ""); { let dc = GetDC(None); let c: Vec<_> = [(38, 614), (116, 26), (300, 614)].iter().map(|p| format!("{:06x}", GetPixel(dc, p.0, p.1).0)).collect(); check("no old icons behind", c[..2].iter().all(|c| c != "ffffff"), format!("{c:?}")); } shot("s00");
        clk(at("p4"), &[]); is("click", sel(&b), "p4"); shot("s01-selected");
        clk(at("p5"), &[]); is("click another", sel(&b), "p5");
        clk(at("p4"), &[VK_CONTROL]); is("ctrl adds", sel(&b), "p4 p5");
        clk(at("p1"), &[VK_CONTROL]); is("ctrl adds one in a Space", sel(&b), "p1 p4 p5"); shot("s02-three");
        clk(at("p5"), &[VK_CONTROL]); is("ctrl takes out", sel(&b), "p1 p4");
        clk(at("p4"), &[]); is("a click on one of several keeps only it", sel(&b), "p4");
        let near = { let p = at("p4"); all().into_iter().filter(|i| i.1.0 == p.0 && i.1.1 > p.1 && i.1.1 <= p.1 + 230).map(|i| i.0).collect::<Vec<_>>() };
        let mut want: Vec<_> = near.iter().cloned().chain(["p4".to_string()]).collect(); want.sort(); println!("   below p4: {near:?}");
        if let Some(l) = near.iter().max_by_key(|n| at(n).1) { clk(at(l), &[VK_SHIFT]); is("shift takes the range", sel(&b), &want.join(" ")); clk(at("p1"), &[VK_CONTROL]); clk(at("p2"), &[VK_SHIFT, VK_CONTROL]); want.extend(["p1".into(), "p2".into()]); want.sort(); is("ctrl+shift adds a range in a Space", sel(&b), &want.join(" ")); shot("s03-ranges"); }
        clk((900, 560), &[VK_CONTROL]); is("ctrl on the desktop keeps it", sel(&b), &want.join(" "));
        clk((540, 280), &[]); is("a click between items in a Space clears", sel(&b), "");
        // The box.
        let right = all().iter().filter(|i| i.1.0 < 420).map(|i| i.1.0).max().unwrap() + 45;
        let from = (right.min(410), 700);
        let inside = |to: (i32, i32)| { let mut o: Vec<_> = all().into_iter().filter(|(_, p)| p.0 + 24 >= to.0 && p.0 - 24 <= from.0 && p.1 + 70 >= to.1 && p.1 - 24 <= from.1).map(|i| i.0).collect(); o.sort(); o.join(" ") };
        let to = (at("p4").0 - 10, at("p4").1 + 10); println!("   box {from:?} {} to {to:?}", under(from.0, from.1));
        let cpu = || { let p = OpenProcess(PROCESS_QUERY_INFORMATION, false, app.id()).unwrap(); let mut t = [FILETIME::default(); 4]; let [a, b, k, u] = &mut t; _ = GetProcessTimes(p, a, b, k, u); _ = CloseHandle(p); (t[2].dwLowDateTime + t[3].dwLowDateTime) as f64 / 1e4 };
        down(from); go(from, to); ms(150); shot("s04-box"); println!("   during the box: {}", sel(&b)); up(); away(); is("the box selects", sel(&b), &inside(to)); shot("s05-boxed");
        hold(VK_CONTROL, true); down((right.min(410), 705)); let f2 = (right.min(410), 705); go(f2, (at("p4").0 - 10, at("p4").1 + 10)); up(); hold(VK_CONTROL, false); away(); is("a box with ctrl toggles", sel(&b), "");
        clk(at("p1"), &[]); hold(VK_SHIFT, true); down(from); go(from, to); up(); hold(VK_SHIFT, false); away(); { let mut w: Vec<_> = inside(to).split(' ').map(String::from).collect(); w.push("p1".into()); w.sort(); is("a box with shift adds", sel(&b), &w.join(" ")); }
        clk(at("p1"), &[]); hold(VK_SHIFT, true); down(from); go(from, to); key(VK_ESCAPE); ms(100); is("esc ends the box", sel(&b), "p1"); up(); hold(VK_SHIFT, false); away(); is("and it stays so", sel(&b), "p1");
        down((900, 540)); let c = cpu(); let t = Instant::now(); for k in 0..100 { let q = (900 - 8 * k, 540 - 5 * k); _ = SetCursorPos(q.0, q.1); mouse(MOUSEEVENTF_MOVE); ms(8); } println!("   box of 800x500, 100 steps: {:.0} ms of work in {} ms", cpu() - c, t.elapsed().as_millis()); shot("s06-large-box"); up(); away(); println!("   large box: {}", sel(&b));
        ms(500); let c = cpu(); ms(3000); println!("   3 s with a selection: {:.0} ms of work", cpu() - c);
        // Several into a Space.
        base(); clk(at("p5"), &[]); clk(at("p4"), &[VK_CONTROL]); clk(at("p6"), &[VK_CONTROL]); let a = at("p5"); let old = all();
        down(a); go(a, (544, 120)); ms(150); shot("s07-drag-three"); up(); away(); shot("s08-dropped"); println!("   {}", cells(0)); check("three went in", load().spaces[0].grid.len() == 5 && cells(0).starts_with("00=p1 10=") && cells(0).contains("20=p2"), cells(0));
        // Esc.
        let l = load(); let q = at("p4"); down(q); go(q, (800, 600)); ms(100); shot("s09-out"); key(VK_ESCAPE); ms(300); up(); away(); check("esc sends all back", load() == l, cells(0));
        // Out to the desktop.
        let q = at("p4"); let was: Vec<_> = ["p4", "p5", "p6"].iter().map(|n| at(n)).collect(); down(q); go(q, (800, 600)); up(); away(); shot("s10-on-desktop"); println!("   {was:?} to {:?}", ["p4", "p5", "p6"].map(|n| at(n))); check("three went out", load().spaces[0].grid.len() == 2, cells(0));
        // Too many for the Space.
        let b = base(); for n in ["p4", "p5", "p6", "p3"] { clk(at(n), &[VK_CONTROL]); } is("four selected", sel(&b), "p3 p4 p5 p6"); let l = load(); let q = at("p4"); down(q); go(q, (466, 390)); ms(120); shot("s11-refused"); up(); away(); check("too many are refused", load() == l, cells(1));
        clk(at("p3"), &[VK_CONTROL]); let q = at("p4"); down(q); go(q, (466, 390)); ms(120); shot("s12-fits"); up(); away(); check("three fit", load().spaces[1].grid.len() == 3, cells(1));
        // From two Spaces and the desktop at once, between two items.
        base(); clk(at("p3"), &[]); clk(at("p4"), &[VK_CONTROL]); { let q = at("p3"); down(q); go(q, (544, 120)); up(); away(); } println!("   {} | {}", cells(0), cells(1)); let want = cells(0); check("mixed", load().spaces[0].grid.len() == 4 && load().spaces[1].grid.len() == 2, want);
        base(); clk(at("p5"), &[]); clk(at("p6"), &[VK_CONTROL]); { let q = at("p5"); down(q); let e = (428 + 78 + 4, 120); go(q, e); ms(120); shot("s13-insert"); up(); away(); } println!("   {}", cells(0)); check("between two", load().spaces[0].grid.len() == 6 && load().spaces[1].grid.is_empty(), cells(0)); shot("s14");
        // Swapping places within a full Space.
        // Menus.
        base(); clk(at("p5"), &[]); clk(at("p6"), &[VK_CONTROL]); let w = menu("two", at("p6"), true); check("menu of two", w > 250, format!("{w}")); let b2 = { let c = colors(); base(); c }; _ = b2;
        let w = menu("empty", (800, 420), true); check("menu of the desktop", (150..250).contains(&w), format!("{w}"));
        let w = menu("empty-in-space", (540, 400), true); check("menu of the desktop in a Space", (150..250).contains(&w), format!("{w}"));
        clk(at("p5"), &[]); clk(at("p6"), &[VK_CONTROL]); menu("item-first", at("p6"), false); let w = menu("then-empty", (250, 650), false); ms(300); shot("s15a"); println!("   {w}"); if w == 0 { let w = menu("then-empty2", (250, 650), true); check("menu of the desktop after that of an item", (150..250).contains(&w), format!("{w}")); } else { check("menu of the desktop right after that of an item", (150..250).contains(&w), format!("{w}")); key(VK_ESCAPE); ms(500); }
        base(); clk(at("p5"), &[]); clk(at("p6"), &[VK_CONTROL]); menu("delete-two", at("p6"), false); shot("s15-menu"); for _ in 0..4 { key(VK_RIGHT); } shot("s16-on-delete"); key(VK_RETURN); ms(3000); shot("s17-after-delete"); check("deleted both", [5, 6].iter().all(|n| !std::path::Path::new(&format!("{desk}probe{n}.txt")).exists()), String::new()); println!("   deleted p5 {} p6 {}: {}", !std::path::Path::new(&format!("{desk}probe5.txt")).exists(), !std::path::Path::new(&format!("{desk}probe6.txt")).exists(), cells(0));
        key(VK_ESCAPE); key(VK_ESCAPE);
        // A click elsewhere saves a new name.
        base(); menu("rename", at("p1"), false); key(VK_RIGHT); key(VK_RIGHT); key(VK_RETURN); ms(500); text("clicked"); ms(200); clk((900, 560), &[]); ms(2500); shot("s18-renamed"); check("a click on the desktop saves the name", std::path::Path::new(&format!("{desk}clicked.txt")).exists() && hidden(), cells(0));
        menu("rename2", at("p2"), false); key(VK_RIGHT); key(VK_RIGHT); key(VK_RETURN); ms(500); text("onitem"); ms(200); clk(at("p8"), &[]); ms(2500); shot("s19-renamed"); check("a click on an item saves it too", std::path::Path::new(&format!("{desk}onitem.txt")).exists() && hidden(), cells(0));
        // A second click on the name, and F2.
        let under_name = |n: &str| { let p = at(n); (p.0, p.1 + 34) };
        let renaming = || find_list().is_some_and(|l| FindWindowExW(Some(l.1), None, w!("Edit"), None).is_ok_and(|e| IsWindowVisible(e).as_bool()));
        _ = SetDoubleClickTime(500);
        for (n, new) in [("p3", "again"), ("folderF", "dirG")] {
            base(); ms(600); clk(under_name(n), &[]); ms(700); check("the first click only selects", !renaming(), n.into()); clk(under_name(n), &[]); check("not right away", !renaming(), String::new()); ms(700); check("a second click on the name renames", renaming(), n.into()); shot(&format!("s20-{n}")); text(new); shot(&format!("s21-{n}")); key(VK_RETURN); ms(2500);
            println!("   {:?}", all().iter().map(|i| i.0.clone()).collect::<Vec<_>>()); check("it has the new name", all().iter().any(|i| i.0 == new) && hidden(), String::new());
        }
        clk(at("again"), &[]); ms(700); clk(at("again"), &[]); ms(900); check("a click on the picture doesn't rename", !renaming(), String::new());
        for (n, new) in [("again", "f2space"), ("p7", "f2loose"), ("dirG", "f2dir")] { base(); clk(at(n), &[]); ms(600); key(VK_F2); ms(600); check("F2 renames", renaming(), n.into()); shot(&format!("s22-{n}")); text(new); key(VK_RETURN); ms(2500); check("it has the new name", all().iter().any(|i| i.0 == new) && hidden(), format!("{:?}", all().iter().map(|i| i.0.clone()).collect::<Vec<_>>())); }
        key(VK_F2); ms(500); check("it stays selected for another F2", renaming(), String::new()); key(VK_ESCAPE); ms(700); check("esc", !renaming() && hidden(), String::new());
        base(); key(VK_F2); ms(500); check("F2 without a selection does nothing", !renaming(), String::new());
        clk(at("p7"), &[]); clk(at("f2loose"), &[]); clk(at("p3"), &[VK_CONTROL]); clk(at("f2space"), &[VK_CONTROL]); ms(600); key(VK_F2); ms(500); shot("s23-f2-two"); text("both"); key(VK_RETURN); ms(3000); println!("   {:?}", all().iter().map(|i| i.0.clone()).collect::<Vec<_>>()); check("F2 for two", all().iter().filter(|i| i.0.starts_with("both")).count() == 2, String::new()); shot("s24");
        // F2 goes to another app that is in front.
        clk(at("f2dir"), &[]); open(); ms(500); check("F2 is free in another window", RegisterHotKey(None, 77, HOT_KEY_MODIFIERS(0), VK_F2.0 as u32).is_ok(), String::new()); _ = UnregisterHotKey(None, 77); click(Control::Close, false); ms(400);
        // Double-click.
        _ = SetDoubleClickTime(500); ms(600); let p = at("p8"); _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(100); for _ in 0..2 { mouse(MOUSEEVENTF_LEFTDOWN); ms(30); mouse(MOUSEEVENTF_LEFTUP); ms(60); } ms(3000); check("double-click opens", FindWindowW(w!("Notepad"), None).is_ok(), String::new()); _ = Command::new("taskkill").args(["/F", "/IM", "notepad.exe"]).output(); ms(500);
        // Back to Overlay: the floor goes.
        open(); click(Control::Overlay, true); ms(1500); click(Control::Close, false); ms(300); check("Overlay has no floor", under(900, 560) != "DeskSpaceFloor", under(900, 560));
        _ = PostMessageW(Some(FindWindowW(w!("DeskSpaceController"), None).unwrap()), WM_CLOSE, WPARAM(0), LPARAM(0)); ms(2500); check("exits", app.try_wait().ok().flatten().is_some(), String::new());
    }
    println!("{} failed", failed.get());
    Ok(())
}
