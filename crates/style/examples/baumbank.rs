//! Misst die Passiv-Prüfung an der von Menschen ausgezeichneten Baumbank (Testteil und Entwicklungsteil, nicht im Training).
//! cargo run --release -p suite-style --example baumbank -- <Ordner> [zeigen]
use suite_style::{analyze, Opts};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    for (l, fs) in [("de", ["de_gsd-ud-dev", "de_gsd-ud-test"]), ("en", ["en_ewt-ud-dev", "en_ewt-ud-test"])] {
        let o = Opts { lang: l.into(), skip_dialogue: false, ..Default::default() };
        let (mut tp, mut fp, mut miss, mut n) = (0, 0, 0, 0);
        for f in fs {
            for s in std::fs::read_to_string(format!("{}/{f}.conllu", a[1])).unwrap().split("\n\n") {
                let Some(t) = s.lines().find_map(|x| x.strip_prefix("# text = ")) else { continue };
                n += 1;
                let gold = s.lines().any(|x| { let c: Vec<&str> = x.split('\t').collect(); c.len() > 7 && c[7] == "aux:pass" && (l == "en" || c[2] == "werden") });
                let hit = analyze(&[t.to_string()], &o).findings.iter().any(|f| f.cat == "passiv");
                match (gold, hit) { (true, true) => tp += 1, (false, true) => { fp += 1; if a.len() > 2 { println!("{l} zu viel: {t}") } } (true, false) => { miss += 1; if a.len() > 2 { println!("{l} übersehen: {t}") } } _ => {} }
            }
        }
        println!("{l}: {n} Sätze, Passiv Präzision {:.1} %, gefunden {:.1} %", tp as f64 / (tp + fp) as f64 * 100.0, tp as f64 / (tp + miss) as f64 * 100.0);
    }
}
