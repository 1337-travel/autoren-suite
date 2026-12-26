//! Wie oft Grundformen in Romanen vorkommen: romanwoerter <sprache> <texte …> → „wort<TAB>zipf×100“ für alles, was dort deutlich häufiger ist als in gewöhnlichen Texten.
use std::collections::HashMap;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (mut c, mut in_b, mut n): (HashMap<String, usize>, HashMap<String, usize>, usize) = Default::default();
    for f in &a[2..] {
        let t: Vec<String> = std::fs::read_to_string(f).unwrap().lines().map(String::from).collect();
        let w: usize = t.iter().map(|x| x.split_whitespace().count()).sum();
        n += w;
        for (g, k) in suite_style::grundformen(&t, &a[1]) { *c.entry(g.clone()).or_default() += k; *in_b.entry(g).or_default() += 1; }
    }
    let d = suite_style::sprache::get(a[1] == "de").unwrap();
    let mut o: Vec<(String, f64)> = c.into_iter().filter(|(g, k)| *k >= 60 && in_b[g] * 4 >= a.len() - 2).filter_map(|(g, k)| { let z = (k as f64 / n as f64 * 1e9).log10(); (z > d.zipf(&g).unwrap_or(0.0) + 0.2).then_some((g, z)) }).collect();
    o.sort_by(|x, y| x.0.cmp(&y.0));
    for (g, z) in o { println!("{g}\t{}", (z * 100.0).round()); }
}
