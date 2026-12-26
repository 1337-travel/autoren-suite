//! Checks the list of frequently typing errors against the dictionary: left must be wrong, right correct.
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let s = suite_spell::Speller::load(a[1].as_ref(), a[2].as_ref(), "de").unwrap();
    let t = std::fs::read_to_string(&a[3]).unwrap();
    let l = t.split("const FALSCH: &str = \"").nth(1).unwrap().split("\";").next().unwrap();
    for p in l.split(['|', '\n']) {
        let Some((x, y)) = p.trim().split_once(' ') else { continue };
        if x.to_lowercase() == y.to_lowercase() { println!("gleich {x}"); continue }
        let mut g = x.chars(); let g = g.next().map(|c| c.to_uppercase().collect::<String>() + g.as_str()).unwrap();
        if s.ok(x) || s.ok(&g) { println!("RICHTIG {x} {}", s.ok(x)); }
        for w in y.split('_') { if !s.ok(w) { println!("FALSCHES ZIEL {x} {w}"); } }
    }
}
