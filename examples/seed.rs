fn main() {
    use deskspace_core::{layout::*, shows::*};
    let store = Store::new(std::path::PathBuf::from(std::env::var("LOCALAPPDATA").unwrap()).join("DeskSpace").join("Native"));
    if std::env::args().nth(1).is_some() {
        let l = store.load().0;
        for s in &l.spaces { println!("   {}: {} items", s.name, s.items.len()); }
        println!("   {} loose", l.loose.len());
        return;
    }
    let desk = std::env::var("USERPROFILE").unwrap() + "\\Desktop\\";
    let space = |name: &str, x: f64, y: f64, items: std::ops::Range<i32>| Space { name: name.into(), bounds: Area::new(x, y, 250.0, 260.0), items: items.map(|i| format!("{desk}probe{i}.txt")).collect(), gathered: true, ..Default::default() };
    let mut list = space("List", 680.0, 20.0, 10..20);
    list.list = true;
    let mut big = space("Large", 680.0, 320.0, 20..24);
    big.appearance.icon_size = Some(IconSize::Large);
    let mut folder = space("Folder", 400.0, 320.0, 0..0);
    folder.shows = Some(Shows { what: What::Folder, folder: "C:\\live".into(), ..Default::default() });
    let l = Layout { containers: true, spaces: vec![space("Work", 400.0, 20.0, 1..10), list, big, folder], ..Default::default() };
    store.save(&l).unwrap();
}
