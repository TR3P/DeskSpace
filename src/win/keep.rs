//! Keeps the names and pictures of all items in a file, so that Spaces are full at the next start before
//! Explorer has listed the desktop. Whatever changed in the meantime is corrected after that.
use super::icons::{Arrangement, Item, Pidl};
use super::log;
use super::pictures::Shape;
use deskspace_core::keep::{pack, unpack};
use deskspace_core::tile::Tile;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const VERSION: u32 = 1;

fn file() -> PathBuf {
    log::folder().join("pictures.cache")
}

/// Its size, and how many bytes it has in the file.
type Place = (i32, i32, usize);

#[derive(Serialize, Deserialize)]
struct Line {
    name: String,
    label: String,
    id: Vec<u8>,
    outside: bool,
    missing: bool,
    modified: u64,
    at: (i32, i32),
    picture: Option<Place>,
    own: Option<(Shape, Place)>,
}

#[derive(Serialize, Deserialize)]
struct Head {
    version: u32,
    arrangement: Arrangement,
    items: Vec<Line>,
}

pub struct Kept {
    pub item: Item,
    pub modified: u64,
    pub picture: Option<Tile>,
    pub own: Option<(Shape, Tile)>,
}

pub struct Saved {
    pub arrangement: Arrangement,
    pub items: Vec<Kept>,
}

/// An item to save: when it was changed, its picture, and that for its Space.
pub type Entry<'a> = (&'a Item, u64, Option<&'a Tile>, Option<(Shape, &'a Tile)>);

/// The file: the length of the list, the list, and then all pictures in its order.
pub fn bytes<'a>(arrangement: Arrangement, items: impl Iterator<Item = Entry<'a>>) -> Vec<u8> {
    let mut pictures: Vec<u8> = Vec::new();
    let mut put = |t: &Tile| {
        let packed = pack(t);
        pictures.extend(&packed);
        (t.w, t.h, packed.len())
    };
    let items = items.map(|(i, modified, picture, own)| Line {
        name: i.name.clone(),
        label: i.label.clone(),
        id: i.pidl.bytes(),
        outside: i.outside,
        missing: i.missing,
        modified,
        at: i.at,
        picture: picture.map(&mut put),
        own: own.map(|(shape, t)| (shape, put(t))),
    });
    let head = Head { version: VERSION, arrangement, items: items.collect() };
    let head = serde_json::to_vec(&head).unwrap_or_default();
    let mut out = (head.len() as u32).to_le_bytes().to_vec();
    out.extend(head);
    out.extend(pictures);
    out
}

/// None if the file is from another version, or damaged. Then everything loads like at the first start.
fn read(bytes: &[u8]) -> Option<Saved> {
    let len = u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?) as usize;
    let head: Head = serde_json::from_slice(bytes.get(4..4 + len)?).ok()?;
    if head.version != VERSION {
        return None;
    }
    let mut rest = &bytes[4 + len..];
    let mut take = |(w, h, len): Place| {
        let part = rest.get(..len)?;
        rest = &rest[len..];
        unpack(part, w, h)
    };
    let mut items = Vec::new();
    for l in head.items {
        let picture = match l.picture {
            Some(p) => Some(take(p)?),
            None => None,
        };
        let own = match l.own {
            Some((shape, p)) => Some((shape, take(p)?)),
            None => None,
        };
        let item = Item { pidl: Pidl::from_bytes(&l.id)?, name: l.name, label: l.label, outside: l.outside, missing: l.missing, at: l.at };
        items.push(Kept { item, modified: l.modified, picture, own });
    }
    Some(Saved { arrangement: head.arrangement, items })
}

pub fn load() -> Option<Saved> {
    read(&std::fs::read(file()).ok()?)
}

/// Writes it next to the old one first, so that there is always a whole one.
pub fn save(bytes: &[u8]) {
    let write = |to: &Path| {
        let new = to.with_extension("new");
        std::fs::write(&new, bytes)?;
        std::fs::rename(new, to)
    };
    if let Err(e) = write(&file()) {
        log::add(&format!("The pictures could not be saved: {e}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_come_back_from_the_file() {
        let arrangement = Arrangement { spacing: (76, 100), icon: 48, snap: true, shadow: true, plate: None };
        let id = [4, 0, 1, 2, 0, 0];
        let item = |name: &str| Item { pidl: Pidl::from_bytes(&id).unwrap(), name: name.into(), label: "Ä".into(), outside: false, missing: true, at: (-5, 7) };
        let (a, b) = (item("a"), item("b"));
        let (mut big, small) = (Tile::new(76, 100), Tile::new(3, 2));
        big.px[9] = 200;
        let shape = Shape::Row(None, 1.25);
        let out = bytes(arrangement, [(&a, 5, Some(&big), None), (&b, 0, None, Some((shape, &small)))].into_iter());
        let back = read(&out).unwrap();
        assert!(back.arrangement == arrangement && back.items.len() == 2);
        let (x, y) = (&back.items[0], &back.items[1]);
        assert!(x.item.name == "a" && x.item.label == "Ä" && x.item.missing && x.item.at == (-5, 7) && x.modified == 5);
        assert!(x.item.pidl.bytes() == id && x.picture.as_ref() == Some(&big) && x.own.is_none());
        assert!(y.picture.is_none() && y.own.as_ref().is_some_and(|o| o.0 == shape && o.1 == small));
        for cut in [0, 3, 50, out.len() - 1] {
            assert!(read(&out[..cut]).is_none());
        }
    }
}
