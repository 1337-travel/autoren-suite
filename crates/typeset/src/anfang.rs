//! Wo beginnt welche Buchseite im Text? Liest den obersten Satzteil jeder gesetzten Seite und findet ihn im Manuskript wieder.
use crate::pdf::Set;
use typst::layout::{Frame, FrameItem, Point, Transform};

/// Beginn einer Seite: Seitenzahl ab 1, Szene, Absatz, Stelle in UTF-16.
#[derive(Debug, Clone, PartialEq)]
pub struct Anfang { pub page: usize, pub unit: usize, pub block: usize, pub off: usize }

/// Zeichen für den Vergleich: ohne Leerzeichen, Trennstriche und Satzzeichen, klein, Ligaturen aufgelöst.
fn klar(c: char, o: &mut String) {
    match c {
        'ﬁ' => o.push_str("fi"), 'ﬂ' => o.push_str("fl"), 'ﬀ' => o.push_str("ff"), 'ﬃ' => o.push_str("ffi"), 'ﬄ' => o.push_str("ffl"),
        c if c.is_alphanumeric() => o.extend(c.to_lowercase()),
        _ => {}
    }
}
/// Zeilen einer Seite von oben nach unten.
fn zeilen(f: &Frame) -> Vec<String> {
    fn geh(f: &Frame, t: Transform, o: &mut Vec<(i64, i64, String)>) {
        for (p, i) in f.items() {
            match i {
                FrameItem::Group(g) => geh(&g.frame, t.pre_concat(Transform::translate(p.x, p.y)).pre_concat(g.transform), o),
                FrameItem::Text(x) => { let q = Point::new(p.x, p.y).transform(t); o.push(((q.y.to_pt() * 2.0).round() as i64, (q.x.to_pt() * 10.0) as i64, x.text.to_string())); }
                _ => {}
            }
        }
    }
    let mut v = vec![];
    geh(f, Transform::identity(), &mut v);
    v.sort_by_key(|x| (x.0, x.1));
    let mut z: Vec<(i64, String)> = vec![];
    for (y, _, s) in v {
        if !z.last().is_some_and(|l| y - l.0 <= 6) { z.push((y, String::new())); }
        let l = &mut z.last_mut().unwrap().1;
        s.chars().for_each(|c| klar(c, l));
    }
    z.into_iter().map(|x| x.1).filter(|x| !x.is_empty()).collect()
}
/// `text`: je Szene ihre Textabsätze, in der Reihenfolge des Buchs.
pub fn anfaenge(s: &Set, text: &[Vec<String>]) -> Vec<Anfang> {
    let mut alles = String::new();
    let mut wo: Vec<(usize, usize, usize)> = vec![];
    for (u, b) in text.iter().enumerate() { for (k, t) in b.iter().enumerate() { wo.push((alles.len(), u, k)); t.chars().for_each(|c| klar(c, &mut alles)); } }
    let (mut o, mut ab, mut seite) = (vec![], 0usize, 0usize);
    for g in &s.segs {
        for p in g.doc.pages().iter().skip(g.skip) {
            seite += 1;
            let z = zeilen(&p.frame);
            // Kopfzeile, Kapitelzahl und Überschrift stehen nicht im Text. Die erste Zeile, die passt, zählt
            for i in 0..z.len().min(7) {
                let kopf: String = z[i..].iter().take(3).flat_map(|x| x.chars()).take(46).collect();
                if kopf.chars().count() < 14 { continue; }
                // Nur ein Stück voraus suchen, sonst springt eine zufällige Stelle weit nach hinten
                let mut bis = (ab + 24_000).min(alles.len());
                while !alles.is_char_boundary(bis) { bis += 1; }
                let kurz: String = z[i].chars().take(46).collect();
                let hit = alles[ab..bis].find(&kopf).or_else(|| if kurz.chars().count() >= 18 { alles[ab..bis].find(&kurz) } else { None });
                let Some(h) = hit else { continue };
                let h = ab + h;
                let (start, unit, block) = wo[wo.partition_point(|x| x.0 <= h) - 1];
                // Zurück in die Zählung des Absatzes
                let (mut n, mut off, mut tmp) = (start, 0usize, String::new());
                for c in text[unit][block].chars() {
                    tmp.clear();
                    klar(c, &mut tmp);
                    if n >= h && !tmp.is_empty() { break; }
                    n += tmp.len();
                    off += c.len_utf16();
                }
                // „Anführungszeichen“ am Absatzanfang gehören mit auf die Seite
                if off <= 2 { off = 0; }
                o.push(Anfang { page: seite, unit, block, off });
                ab = h;
                break;
            }
        }
        seite += g.pad;
    }
    o
}
