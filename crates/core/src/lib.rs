pub mod codex;
pub mod book;
pub mod revise;
pub mod sample;
pub mod diff;
pub mod doc;
pub mod markdown;
pub mod project;
pub mod ydoc;
pub use doc::{Mark, Node};
pub use project::Project;

/// Breite und Höhe eines Bilds aus den ersten Bytes (PNG, JPEG, GIF, WebP), ohne es zu entpacken.
pub fn media_size(d: &[u8]) -> Option<(u32, u32)> {
    let be = |i: usize| d.get(i..i + 2).map(|x| u16::from_be_bytes([x[0], x[1]]) as u32);
    let le = |i: usize| d.get(i..i + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as u32);
    if d.starts_with(b"\x89PNG") {
        let n = |i: usize| d.get(i..i + 4).map(|x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]));
        return Some((n(16)?, n(20)?));
    }
    if d.starts_with(b"GIF8") {
        return Some((le(6)?, le(8)?));
    }
    if d.starts_with(b"RIFF") && d.get(8..12) == Some(b"WEBP") {
        let t = |i: usize| d.get(i..i + 3).map(|x| u32::from_le_bytes([x[0], x[1], x[2], 0]));
        return match d.get(12..16)? {
            b"VP8X" => Some((t(24)? + 1, t(27)? + 1)),
            b"VP8L" => {
                let x = d.get(21..25)?;
                let v = u32::from_le_bytes([x[0], x[1], x[2], x[3]]);
                Some(((v & 0x3fff) + 1, (v >> 14 & 0x3fff) + 1))
            }
            _ => Some((le(26)? & 0x3fff, le(28)? & 0x3fff)),
        };
    }
    if d.starts_with(&[0xff, 0xd8]) {
        let mut i = 2;
        while i + 9 < d.len() {
            if d[i] != 0xff {
                i += 1;
                continue;
            }
            let m = d[i + 1];
            if (0xc0..=0xcf).contains(&m) && !matches!(m, 0xc4 | 0xc8 | 0xcc) {
                return Some((be(i + 7)?, be(i + 5)?));
            }
            i += if m == 0xff { 1 } else if (0xd0..=0xd9).contains(&m) || m == 1 { 2 } else { 2 + be(i + 2)? as usize };
        }
    }
    None
}
