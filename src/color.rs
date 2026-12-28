//! Converts colors for the color picker: hue, saturation and brightness, and hex codes.

/// Hue, saturation and brightness, each from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hsv {
    pub h: f64,
    pub s: f64,
    pub v: f64,
}

impl Hsv {
    pub fn to_rgb(self) -> [u8; 3] {
        let h = self.h.rem_euclid(1.0) * 6.0;
        [5.0, 3.0, 1.0].map(|n: f64| {
            let k = (n + h).rem_euclid(6.0);
            let v = self.v - self.v * self.s * k.min(4.0 - k).clamp(0.0, 1.0);
            (v * 255.0).round() as u8
        })
    }

    /// Moves to this color. Gray has no hue and black has no saturation either, so those keep
    /// what they were.
    pub fn set_rgb(&mut self, rgb: [u8; 3]) {
        let [r, g, b] = rgb.map(|c| c as f64 / 255.0);
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let d = max - min;
        self.v = max;
        if max > 0.0 {
            self.s = d / max;
        }
        if d > 0.0 {
            let h = if max == r {
                (g - b) / d
            } else if max == g {
                (b - r) / d + 2.0
            } else {
                (r - g) / d + 4.0
            };
            self.h = (h / 6.0).rem_euclid(1.0);
        }
    }
}

pub fn to_hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// Reads a hex code of 6 digits, or of 3 that each count twice. The # may be left out.
pub fn from_hex(text: &str) -> Option<[u8; 3]> {
    let text = text.trim();
    let digits: Option<Vec<u8>> =
        text.strip_prefix('#').unwrap_or(text).chars().map(|c| c.to_digit(16).map(|d| d as u8)).collect();
    match digits?[..] {
        [a, b, c, d, e, f] => Some([a << 4 | b, c << 4 | d, e << 4 | f]),
        [a, b, c] => Some([a * 17, b * 17, c * 17]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_of_color_survives_the_round_trip() {
        let steps = || (0..=255u8).step_by(15);
        for r in steps() {
            for g in steps() {
                for b in steps() {
                    let mut c = Hsv { h: 0.3, s: 0.4, v: 0.5 };
                    c.set_rgb([r, g, b]);
                    assert_eq!(c.to_rgb(), [r, g, b]);
                }
            }
        }
        for c in crate::glass::COLORS {
            let mut hsv = Hsv { h: 0.0, s: 0.0, v: 0.0 };
            hsv.set_rgb(c);
            assert_eq!(hsv.to_rgb(), c);
        }
        assert_eq!(Hsv { h: 1.0 / 3.0, s: 1.0, v: 1.0 }.to_rgb(), [0, 255, 0]);
    }

    #[test]
    fn gray_and_black_keep_the_hue() {
        let mut c = Hsv { h: 0.6, s: 0.7, v: 0.8 };
        c.set_rgb([0, 0, 0]);
        assert_eq!(c, Hsv { h: 0.6, s: 0.7, v: 0.0 });
        c.set_rgb([255, 255, 255]);
        assert_eq!(c, Hsv { h: 0.6, s: 0.0, v: 1.0 });
    }

    #[test]
    fn reads_hex_codes() {
        assert_eq!(from_hex(" #2f7BF0 "), Some([0x2f, 0x7b, 0xf0]));
        assert_eq!(from_hex("fa0"), Some([0xff, 0xaa, 0x00]));
        for bad in ["", "#", "#12345", "#1234567", "##123456", "+12345", "red", "ééé"] {
            assert_eq!(from_hex(bad), None, "{bad}");
        }
        assert_eq!(to_hex([0x2f, 0x7b, 0x0a]), "#2F7B0A");
    }
}
