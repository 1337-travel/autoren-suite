//! `liste <Datei>`: jede Zeile prüfen und Funde ausgeben, zum Messen von Fehlalarmen.
fn main() {
    let d = concat!(env!("CARGO_MANIFEST_DIR"), "/../style/daten/");
    let g = suite_german::German::new(&std::fs::read(format!("{d}de_tokenizer.bin")).unwrap(), &std::fs::read(format!("{d}de_rules.bin")).unwrap()).unwrap();
    let s = std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
    let t = std::time::Instant::now();
    for l in s.lines().filter(|l| !l.trim().is_empty()) {
        let u: Vec<u16> = l.encode_utf16().collect();
        for h in g.check(l, false) {
            let c = |a: usize, b: usize| String::from_utf16_lossy(&u[a.min(u.len())..b.min(u.len())]);
            println!("{}\t{}[{}]{}\t{:?}\t{}", h.rule, c(h.from.saturating_sub(50), h.from), c(h.from, h.to), c(h.to, h.to + 40), h.rep, h.msg);
        }
    }
    eprintln!("{} Zeichen in {:?}", s.chars().count(), t.elapsed());
}
