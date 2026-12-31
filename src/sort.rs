//! The order of the items in a Space that is sorted. Folders come first, as in Explorer.
use crate::layout::Sort;
use std::cmp::{Ordering, Reverse};

/// What an item is sorted by.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Key {
    /// The name that shows.
    pub label: String,
    /// The extension.
    pub kind: String,
    /// It is a folder, or something like the Recycle Bin.
    pub folder: bool,
    /// When it was last changed, in seconds. 0 if that isn't known.
    pub modified: u64,
}

pub fn compare(by: Sort, a: &Key, b: &Key) -> Ordering {
    let first = match by {
        Sort::Name => Ordering::Equal,
        Sort::Type => a.kind.to_lowercase().cmp(&b.kind.to_lowercase()),
        Sort::Modified => Reverse(a.modified).cmp(&Reverse(b.modified)),
    };
    b.folder.cmp(&a.folder).then(first).then_with(|| by_name(&a.label, &b.label))
}

/// Without a difference between small and capital letters, and with numbers by their value, so 10 comes
/// after 9.
fn by_name(a: &str, b: &str) -> Ordering {
    let (a, b) = (a.to_lowercase(), b.to_lowercase());
    let (mut x, mut y) = (a.as_str(), b.as_str());
    let digits = |s: &str| s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    while let (Some(c), Some(d)) = (x.chars().next(), y.chars().next()) {
        let (n, m) = (digits(x), digits(y));
        let (order, skip) = if n > 0 && m > 0 {
            let (p, q) = (x[..n].trim_start_matches('0'), y[..m].trim_start_matches('0'));
            (p.len().cmp(&q.len()).then(p.cmp(q)), (n, m))
        } else {
            (c.cmp(&d), (c.len_utf8(), d.len_utf8()))
        };
        if order != Ordering::Equal {
            return order;
        }
        (x, y) = (&x[skip.0..], &y[skip.1..]);
    }
    x.len().cmp(&y.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(by: Sort) -> String {
        let key = |label: &str, kind: &str, folder, modified| Key { label: label.into(), kind: kind.into(), folder, modified };
        let mut all = [
            key("b10", "txt", false, 5),
            key("B9", "PNG", false, 9),
            key("a", "txt", false, 0),
            key("z", "", true, 1),
            key("b009x", "png", false, 7),
        ];
        all.sort_by(|a, b| compare(by, a, b));
        all.map(|k| k.label).join(" ")
    }

    #[test]
    fn sorts_like_explorer() {
        assert_eq!(order(Sort::Name), "z a B9 b009x b10");
        assert_eq!(order(Sort::Type), "z B9 b009x a b10");
        assert_eq!(order(Sort::Modified), "z B9 b009x b10 a");
    }
}
