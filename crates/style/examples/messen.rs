//! Hinweise je 1.000 Wörter auf echten Büchern und Stichproben zum Nachlesen: messen <sprache> <je prüfung> <dateien …> (eine Zeile je Absatz)
use std::collections::BTreeMap;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let k: usize = a[2].parse().unwrap();
    let mut n: BTreeMap<&str, (usize, Vec<String>)> = BTreeMap::new();
    let mut w = 0;
    for f in &a[3..] {
        let b: Vec<String> = std::fs::read_to_string(f).unwrap().lines().filter(|l| !l.trim().is_empty()).map(String::from).collect();
        let r = suite_style::analyze(&b, &suite_style::Opts { lang: a[1].clone(), ..Default::default() });
        w += r.metrics.words;
        println!("{f}: {} W., {:.1} je 1.000", r.metrics.words, r.findings.len() as f64 / r.metrics.words as f64 * 1000.0);
        for x in &r.findings {
            let u: Vec<u16> = b[x.block].encode_utf16().collect();
            let (p, q) = (x.from.saturating_sub(70), (x.to + 60).min(u.len()));
            let s = format!("{}[{}]{}  << {}", String::from_utf16_lossy(&u[p..x.from]), String::from_utf16_lossy(&u[x.from..x.to.min(x.from + 160)]), String::from_utf16_lossy(&u[x.to.min(q)..q]), x.hint);
            let e = n.entry(x.cat).or_default();
            e.0 += 1;
            e.1.push(s);
        }
    }
    for (c, (z, l)) in n {
        println!("\n=== {c}: {z}, {:.2} je 1.000", z as f64 / w as f64 * 1000.0);
        for i in 0..k.min(l.len()) { println!("  {}", l[(i * 7919 + 13) % l.len()]); }
    }
}
