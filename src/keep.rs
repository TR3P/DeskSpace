//! Packs pictures for a file, so that they are there at the next start before Windows has any. Most of a
//! picture of an item is empty, so equal pixels in a row are written once.
use crate::tile::Tile;

/// The largest side of a picture that is taken from a file.
const MOST: i32 = 4096;

/// Each run is its length, and then one pixel.
pub fn pack(t: &Tile) -> Vec<u8> {
    let mut out = Vec::new();
    let mut run: Option<(&[u8], u16)> = None;
    for p in t.px.chunks_exact(4) {
        match &mut run {
            Some((q, n)) if *q == p && *n < u16::MAX => *n += 1,
            _ => {
                put(&mut out, run);
                run = Some((p, 1));
            }
        }
    }
    put(&mut out, run);
    out
}

fn put(out: &mut Vec<u8>, run: Option<(&[u8], u16)>) {
    if let Some((p, n)) = run {
        out.extend(n.to_le_bytes());
        out.extend(p);
    }
}

/// None if that is not a whole picture of this size.
pub fn unpack(bytes: &[u8], w: i32, h: i32) -> Option<Tile> {
    if !(1..=MOST).contains(&w) || !(1..=MOST).contains(&h) || bytes.len() % 6 != 0 {
        return None;
    }
    let size = w as usize * h as usize * 4;
    let count: usize = bytes.chunks_exact(6).map(|r| u16::from_le_bytes([r[0], r[1]]) as usize * 4).sum();
    if count != size {
        return None;
    }
    let mut px = Vec::with_capacity(size);
    for r in bytes.chunks_exact(6) {
        for _ in 0..u16::from_le_bytes([r[0], r[1]]) {
            px.extend(&r[2..]);
        }
    }
    Some(Tile { w, h, px })
}

/// Whether these bytes are a whole ID of an item: parts that start with their length, and an empty one
/// at the end. Windows reads on past the end of anything else.
pub fn is_id(bytes: &[u8]) -> bool {
    let mut at = 0;
    while let Some(len) = bytes.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize) {
        match len {
            0 => return at + 2 == bytes.len(),
            1 => return false,
            _ => at += len,
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_come_back_as_they_were() {
        let mut t = Tile::new(300, 300);
        assert_eq!(pack(&t).len(), 12);
        for (i, p) in t.px.iter_mut().enumerate().filter(|(i, _)| i / 4 % 300 > 250) {
            *p = (i * 7) as u8;
        }
        let bytes = pack(&t);
        assert_eq!(unpack(&bytes, 300, 300), Some(t));
        assert_eq!(unpack(&bytes, 300, 299), None);
        assert_eq!(unpack(&bytes[..bytes.len() - 1], 300, 300), None);
        assert_eq!(unpack(&bytes[6..], 300, 300), None);
        assert_eq!(unpack(&[], 0, 0), None);
    }

    #[test]
    fn broken_ids_are_refused() {
        assert!(is_id(&[0, 0]) && is_id(&[4, 0, 1, 2, 3, 0, 9, 0, 0]));
        for bad in [&[][..], &[0], &[0, 0, 0], &[4, 0, 1, 2], &[9, 0, 1, 2, 0, 0], &[1, 0, 0, 0], &[4, 0, 1, 2, 0]] {
            assert!(!is_id(bad), "{bad:?}");
        }
    }
}
