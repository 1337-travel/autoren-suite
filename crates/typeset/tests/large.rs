//! Long books: Set in pieces and split into volumes.
use serde_json::json;
use suite_core::{book::Book, sample, Node, Project};
use suite_typeset::{bands, layout::*, pdf};

fn book(words: usize) -> Book {
    let t = tempfile::tempdir().unwrap();
    let mut p = Project::create(&t.path().join("Buch"), "Die Mühle am Fluss", "roman", "de").unwrap();
    let m = p.linear(false).unwrap()[0].1["id"].as_str().unwrap().to_string();
    p.import_nodes(Some(&m), sample::novel(words, 7)).unwrap();
    p.collection_put("settings", "project", &json!({"author":"Ben Test"}), false).unwrap();
    let mut b = Book::compile(&mut p, None, true).unwrap();
    // At the beginning a reference to the rear, at the end of one forward, with registers and footnotes
    let ch: Vec<String> = b.units.iter().filter(|u| u.kind == "chapter").map(|u| u.id.clone()).collect();
    let mark = |t: &str| Node::new("index_mark").with("term", t);
    let scenes: Vec<usize> = b.units.iter().enumerate().filter(|x| x.1.kind == "scene").map(|x| x.0).collect();
    let (a, z) = (scenes[0], *scenes.last().unwrap());
    let par = |t: &str, x: Node| Node::new("paragraph").children(vec![Node::text(t), x]);
    b.units[a].node.content.insert(0, par("Nach hinten: ", Node::new("xref").with("target", ch.last().unwrap().as_str()).with("text", "Schluss")));
    b.units[z].node.content.insert(0, par("Nach vorn: ", Node::new("xref").with("target", ch[0].as_str()).with("text", "Anfang")));
    for i in &scenes {
        b.units[*i].node.content.push(par("Register ", mark("Hochwasser")));
        b.units[*i].node.content.push(par("Fuß", Node::new("footnote").with("text", format!("Note {i}").as_str())));
    }
    b
}
fn text(d: &[u8], n: &str) -> String {
    std::fs::create_dir_all("/tmp/satz").unwrap();
    let f = format!("/tmp/satz/{n}.pdf");
    std::fs::write(&f, d).unwrap();
    let o = std::process::Command::new("pdftotext").args(["-layout", &f, "-"]).output().expect("pdftotext");
    String::from_utf8_lossy(&o.stdout).into_owned()
}
/// Words without upheaval and separation so that two versions can be compared
fn pages(s: &str) -> Vec<String> {
    s.split('\u{c}').map(|p| p.split_whitespace().collect::<Vec<_>>().join(" ")).collect()
}
#[test]
fn stuecke_wie_ein_dokument() {
    let b = book(40_000);
    for start in ["rechts", "neue"] {
        let l = Layout { toc: true, chapter_start: start.into(), printer: "bod".into(), ..Default::default() };
        let one = pdf::typeset(&b, &l, true).unwrap();
        let mut many = pdf::typeset_with(&b, &l, true, &pdf::Extra { words: 6000, ..Default::default() }).unwrap();
        assert!(many.segs.len() > 4, "{}", many.segs.len());
        assert_eq!(one.pages(), many.pages(), "{start}");
        assert_eq!(pdf::unit_pages(&one), pdf::unit_pages(&many));
        let mut one = one;
        let a = pages(&text(&pdf::print_pdf(&mut one, &b, &l, false).unwrap(), "ganz"));
        let z = pages(&text(&pdf::print_pdf(&mut many, &b, &l, false).unwrap(), "stuecke"));
        assert_eq!(many.report.errors(), 0, "{:?}", many.report.checks);
        assert_eq!(a.len(), z.len());
        let dots = |s: &String| s.replace(['.', ' ', '\u{2060}'], "");
        for (i, (x, y)) in a.iter().zip(&z).enumerate() {
            assert_eq!(dots(x), dots(y), "{start} Seite {}", i + 1);
        }
        let s = pdf::screen_pdf(&many, true).unwrap();
        assert!(text(&s, "stuecke-schirm").contains("Nach vorn"));
    }
}
#[test]
fn drei_baende() {
    let b = book(60_000);
    let l = Layout { toc: true, printer: "epubli".into(), ..Default::default() };
    let p = bands::propose(&b, &l, 3).unwrap();
    assert_eq!(p.bands.len(), 3);
    let n: Vec<u32> = p.bands.iter().map(|x| x.pages).collect();
    assert!(n.iter().max().unwrap() - n.iter().min().unwrap() < p.total / 5, "{n:?}");
    let l = Layout { bands: p.bands.iter().enumerate().map(|(i, x)| Band { start: x.start.clone(), title: ["Wasser", "Eis", "Dampf"][i].into(), isbn: format!("978-3-16-14841{i}-0") }).collect(), band_toc: true, band_end: true, ..l };
    let mut v = bands::typeset_bands(&b, &l, true, false).unwrap();
    assert_eq!(v.len(), 3);
    let total: usize = v.iter().map(|x| x.set.pages()).sum();
    let mut t = vec![];
    for x in v.iter_mut() {
        assert_eq!(x.set.pages() % 4, 0);
        t.push(text(&pdf::print_pdf(&mut x.set, &x.book, &l, false).unwrap(), &format!("band{}", x.nr)));
        assert_eq!(x.set.report.errors(), 0, "{:?}", x.set.report.checks);
    }
    // Continuous counting
    assert_eq!(v[1].set.offset as usize, v[0].set.pages());
    assert!(v[2].set.known.pages.values().all(|p| p.1 as usize <= total && p.1 > v[2].set.offset));
    // Reference to another volume with the right page
    let last = b.units.iter().rfind(|u| u.kind == "chapter").unwrap();
    let page = v[2].set.known.pages[&format!("u-{}", last.id)].1;
    let one = t[0].split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(one.contains(&format!("Nach hinten: Bd. III, S. {page}")), "{page} {}", &one[one.find("Nach hinten").unwrap()..][..60]);
    assert!(one.contains("Band I") && one.contains("Wasser") && one.contains("Ende von Band I") && one.contains("Alle Bände") && one.contains("978-3-16-148410-0"));
    assert!(!one.contains("Stichwortverzeichnis"));
    assert!(!t[2].contains("Ende von Band"));
    let three = t[2].split_whitespace().collect::<Vec<_>>().join(" ");
    let i = three.rfind("Hochwasser, I: ").expect("Gesamtregister");
    assert!(three[i..].contains("; II: ") && three[i..].contains("; III: "), "{}", &three[i..]);
    assert!(!t.iter().any(|x| x.contains(" 000")));
    // Process each volume separately.
    let l = Layout { band_pages: "neu".into(), band_index: "jeder".into(), ..l };
    let v = bands::typeset_bands(&b, &l, true, false).unwrap();
    assert!(v.iter().all(|x| x.set.offset == 0));
    // A deleted chapter is reported, not silently passed over
    let mut l = l;
    l.bands[1].start = "weg".into();
    assert!(bands::typeset_bands(&b, &l, true, false).is_err());
}
