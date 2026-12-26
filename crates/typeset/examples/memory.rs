use suite_core::{book::Book, Project};
use suite_typeset::{layout::Layout, markup, world::W};
fn rss() -> String { std::fs::read_to_string("/proc/self/status").unwrap().lines().filter(|l| l.starts_with("VmHWM") || l.starts_with("VmRSS")).map(|l| l.split_whitespace().nth(1).unwrap().parse::<u64>().unwrap() / 1024).map(|x| x.to_string()).collect::<Vec<_>>().join("/") }
fn main() {
    let v: Vec<String> = std::env::args().collect();
    let d = tempfile::tempdir().unwrap();
    let mut p = Project::create(&d.path().join("a"), "Test", "roman", "de").unwrap();
    let r = p.linear(false).unwrap()[0].1["id"].as_str().unwrap().to_string();
    p.import_nodes(Some(&r), suite_core::sample::novel(v[1].parse().unwrap(), 7)).unwrap();
    let mut b = Book::compile(&mut p, None, true).unwrap();
    b.author = "Test".into();
    println!("Buch {}", rss());
    let mut l = Layout { width: 152.4, height: 228.6, ..Default::default() };
    if v[2] == "ohne" { l.header = "keine".into(); l.folio = "keine".into(); }
    if v[2] == "stuecke" {
        let t = std::time::Instant::now();
        let ziel: usize = v[3].parse().unwrap();
        let mut teile: Vec<Vec<_>> = vec![vec![]];
        let mut n = 0;
        for u in b.units.clone() {
            let w = u.node.plain().split_whitespace().count();
            if u.kind != "scene" && n > ziel { teile.push(vec![]); n = 0; }
            n += w;
            teile.last_mut().unwrap().push(u);
        }
        let mut docs = vec![];
        let mut seiten = 0;
        for t in teile {
            let mut c = b.clone();
            c.units = t;
            let o = markup::build(&c, &l, &markup::Geo { inner: 20.0, outer: 15.0, top: 18.0, bottom: 20.0, bleed: 0.0, print: true, fill: 0, total: 0, start: 0 });
            let d = W::new(o.main(), o.files).unwrap().compile().unwrap();
            seiten += d.pages().len();
            typst::comemo::evict(0);
            if v[4] == "halten" { docs.push(d); }
        }
        println!("{} Seiten {:.1}s {}", seiten, t.elapsed().as_secs_f64(), rss());
        return;
    }
    let o = markup::build(&b, &l, &markup::Geo { inner: 20.0, outer: 15.0, top: 18.0, bottom: 20.0, bleed: 0.0, print: true, fill: 0, total: 0, start: 0 });
    let mut m = o.main();
    if v[2] == "ganzohne" { m = m.replace("#set page(header: kopf(), footer: fuss()", "#set page(header: none, footer: none"); }
    let t = std::time::Instant::now();
    let w = W::new(m, o.files).unwrap();
    let doc = w.compile().unwrap();
    println!("{} Seiten {:.1}s {}", doc.pages().len(), t.elapsed().as_secs_f64(), rss());
    typst::comemo::evict(0);
    println!("nach Leeren {}", rss());
}
