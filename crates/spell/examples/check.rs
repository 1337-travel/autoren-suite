use std::io::Read;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let t = std::time::Instant::now();
    let s = suite_spell::Speller::load(a[1].as_ref(), a[2].as_ref(), "de").unwrap();
    eprintln!("laden {:?}", t.elapsed());
    let mut x = String::new();
    std::io::stdin().read_to_string(&mut x).unwrap();
    let t = std::time::Instant::now();
    let m = s.check(&x, &|_| false);
    eprintln!("{} Wörter, {} Fehler, {:?}", x.split_whitespace().count(), m.len(), t.elapsed());
    for w in m {
        println!("{}", w.word);
    }
    for w in ["Rythmus", "Standart", "nähmlich", "vieleicht", "Hausstür"] {
        let t = std::time::Instant::now();
        eprintln!("{w} {} {:?} {:?}", s.ok(w), s.suggest(w), t.elapsed());
    }
}
