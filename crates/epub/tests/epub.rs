use serde_json::json;
use suite_core::book::Book;
use suite_core::{sample, Project};
use suite_epub::*;

#[test]
fn alle_laeden() {
    let t = tempfile::tempdir().unwrap();
    let mut p = Project::create(&t.path().join("Buch"), "Die Mühle & der <Fluss>", "roman", "de").unwrap();
    let m = p.linear(false).unwrap().iter().find(|x| x.1["kind"] == "manuscript").unwrap().1["id"].as_str().unwrap().to_string();
    p.import_nodes(Some(&m), sample::novel(45_000, 7)).unwrap();
    let mut b = std::io::Cursor::new(vec![]);
    image::RgbImage::from_fn(1600, 2560, |x, y| image::Rgb([(x / 7) as u8, (y / 11) as u8, 90])).write_to(&mut b, image::ImageFormat::Png).unwrap();
    let sha = p.media_add("titel.png", "image/png", &b.into_inner()).unwrap();
    p.import_nodes(Some(&m), vec![(None, "chapter".into(), "Alle Bausteine".into(), json!({}), None), (Some(0), "scene".into(), "Bausteine".into(), json!({}), Some(sample::everything(Some(&sha))))]).unwrap();
    p.collection_put("sources", "q", &json!({"key":"mann1901","type":"book","title":"Buddenbrooks","author":"Mann, Thomas","year":"1901","publisher":"S. Fischer"}), true).unwrap();
    p.collection_put("settings", "project", &json!({"author":"Ben Test","description":"Ein Roman."}), false).unwrap();
    let b = Book::compile(&mut p, None, true).unwrap();
    std::fs::create_dir_all("/tmp/satz").unwrap();
    for store in ["generisch", "kindle", "apple", "kobo", "tolino"] {
        let pl = b.units.iter().filter(|u| u.kind == "chapter").enumerate().map(|(i, u)| (u.id.clone(), i as u32 * 12 + 7)).collect();
        let o = Opts { store: store.into(), cover: sha.clone(), cover_alt: "Titelbild".into(), page_list: pl, print_isbn: "978-3-16-148410-0".into(), identifier: "urn:uuid:0190a1b2-0000-7000-8000-000000000001".into(), drop_cap: true, chapter_number: "nummer".into(), toc_page: store == "kindle", ..Default::default() };
        let (d, r) = build(&b, &o).unwrap();
        std::fs::write(format!("/tmp/satz/{store}.epub"), d).unwrap();
        assert_eq!(r.errors(), 0, "{store}: {:?}", r.checks);
    }
}

/// Ein Kapitel mit 90.000 Wörtern in einer einzigen Szene, mit Fußnoten, Register und Verweisen quer durch.
#[test]
fn riesenkapitel_wird_geteilt() {
    use suite_core::Node;
    let t = tempfile::tempdir().unwrap();
    let mut p = Project::create(&t.path().join("Buch"), "Lang", "roman", "de").unwrap();
    let m = p.linear(false).unwrap()[0].1["id"].as_str().unwrap().to_string();
    let mut r = sample::Rng(5);
    p.import_nodes(Some(&m), vec![(None, "chapter".into(), "Eins".into(), json!({}), None), (Some(0), "scene".into(), "A".into(), json!({}), Some(sample::scene(&mut r, 90_000))), (Some(0), "scene".into(), "B".into(), json!({}), Some(sample::scene(&mut r, 3_000))), (None, "chapter".into(), "Zwei".into(), json!({}), None), (Some(3), "scene".into(), "C".into(), json!({}), Some(sample::scene(&mut r, 500)))]).unwrap();
    let mut b = Book::compile(&mut p, None, true).unwrap();
    let id = b.units.iter().find(|u| u.title == "B").unwrap().id.clone();
    let par = |t: &str, x: Node| Node::new("paragraph").children(vec![Node::text(t), x]);
    b.units.last_mut().unwrap().node.content.push(par("Zurück zu ", Node::new("xref").with("target", id.as_str()).with("text", "Szene B")));
    let a = b.units.iter_mut().find(|u| u.title == "A").unwrap();
    let n = a.node.content.len();
    a.node.content.insert(n - 5, par("Spät ", Node::new("index_mark").with("term", "Ende")));
    a.node.content.insert(n - 5, par("Spät ", Node::new("footnote").with("text", "Die letzte Note")));
    let words = b.words();
    let (d, r) = build(&b, &Opts { store: "kindle".into(), identifier: "x".into(), print_isbn: "978-3-16-148410-0".into(), page_list: [(id.clone(), 300)].into(), ..Default::default() }).unwrap();
    std::fs::create_dir_all("/tmp/satz").unwrap();
    std::fs::write("/tmp/satz/riese.epub", &d).unwrap();
    assert_eq!(r.errors(), 0, "{:?}", r.checks);
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(&d)).unwrap();
    let (mut parts, mut seen) = (0, 0);
    for i in 0..z.len() {
        let mut f = z.by_index(i).unwrap();
        let name = f.name().unwrap().to_string();
        if name.ends_with(".xhtml") {
            let mut s = String::new();
            std::io::Read::read_to_string(&mut f, &mut s).unwrap();
            assert!(s.len() < 300_000, "{name}: {}", s.len());
            if name.contains("t002") {
                parts += 1;
                seen += regex_words(&s);
            }
        }
    }
    assert!(parts >= 3, "{parts}");
    assert!(seen > words * 95 / 100, "{seen} von {words}");
}
fn regex_words(s: &str) -> usize {
    let mut t = String::new();
    let mut tag = false;
    for c in s.chars() {
        match c {
            '<' => { tag = true; t.push(' ') }
            '>' => tag = false,
            c if !tag => t.push(c),
            _ => {}
        }
    }
    t.split_whitespace().count()
}

/// Sprechblasen, zweisprachiger Text, Schmuckbilder, Arabisch und ein Bilderbuch mit festen Seiten.
#[test]
fn sonderformen() {
    use suite_core::{Mark, Node};
    let t = tempfile::tempdir().unwrap();
    let mut p = Project::create(&t.path().join("Buch"), "Der Fluss", "kinderbuch", "de").unwrap();
    let m = p.linear(false).unwrap()[0].1["id"].as_str().unwrap().to_string();
    let mut b = std::io::Cursor::new(vec![]);
    image::RgbImage::from_fn(1600, 1200, |x, y| image::Rgb([(x / 7) as u8, (y / 5) as u8, 120])).write_to(&mut b, image::ImageFormat::Png).unwrap();
    let a = p.media_add("a.png", "image/png", &b.into_inner()).unwrap();
    let ar = |t: &str| { let mut m = Mark::new("lang"); m.attrs.insert("lang".into(), json!("ar")); Node::new("table_cell").children(vec![Node::new("paragraph").children(vec![Node::text(t).mark(m)])]) };
    let v = vec![
        Node::para("Anna schaute auf ihr Telefon."),
        Node::new("message").with("side", "l").with("name", "Jakob").children(vec![Node::text("Bist du da?")]),
        Node::new("message").with("side", "r").children(vec![Node::text("Fast.")]),
        Node::new("table").with("parallel", true).children(vec![Node::new("table_row").children(vec![ar("في البدء"), Node::new("table_cell").children(vec![Node::para("Im Anfang")])])]),
        Node::new("image").with("src", a.as_str()).with("alt", "Ein Fluss").with("full", true).with("overlay", "Es war einmal\nein *Fluss*.").with("ink", "hell").with("pos", "oben"),
        Node::new("image").with("src", a.as_str()).with("alt", "Das Meer").with("spread", true),
        Node::para("Ende."),
    ];
    p.import_nodes(Some(&m), vec![(None, "chapter".into(), "Eins".into(), json!({"image": a}), None), (Some(0), "scene".into(), "A".into(), json!({}), Some(Node::doc(v))), (Some(0), "scene".into(), "B".into(), json!({}), Some(Node::para("Zweite Szene.")).map(|x| Node::doc(vec![x])))]).unwrap();
    let mut b = Book::compile(&mut p, None, true).unwrap();
    let (_, mime, d) = p.media_get(&a).unwrap();
    b.media.insert(a.clone(), (mime, d));
    for (n, lang, o) in [("chat", "de", Opts { chapter_image: "karte".into(), sep_image: a.clone(), ..Default::default() }), ("arabisch", "ar", Opts::default()), ("bilderbuch", "de", Opts { fixed: (1024, 768), cover: a.clone(), store: "kindle".into(), ..Default::default() })] {
        b.lang = lang.into();
        let (d, r) = build(&b, &Opts { identifier: "x".into(), ..o }).unwrap();
        std::fs::write(format!("/tmp/satz/{n}.epub"), &d).unwrap();
        assert_eq!(r.errors(), 0, "{n}: {:?}", r.checks);
    }
}

#[test]
fn no_automatic_certification() {
    use std::io::{Cursor, Read};
    let t = tempfile::tempdir().unwrap();
    let mut p = Project::create(&t.path().join("Buch"), "Roman", "roman", "de").unwrap();
    let m = p.linear(false).unwrap().into_iter().find(|x| x.1["kind"] == "manuscript").unwrap().1["id"].as_str().unwrap().to_string();
    p.import_nodes(Some(&m), sample::novel(1000, 3)).unwrap();
    let mut b = Book::compile(&mut p, None, true).unwrap();
    b.author = "Author".into();
    let opts = Opts { identifier: "0190a1b2-0000-7000-8000-000000000001".into(), ..Opts::default() };
    let (data, _) = build(&b, &opts).unwrap();
    let mut z = zip::ZipArchive::new(Cursor::new(data)).unwrap();
    let mut opf = String::new();
    z.by_name("OEBPS/inhalt.opf").unwrap().read_to_string(&mut opf).unwrap();
    assert!(opf.contains("schema:accessibilityFeature"));
    assert!(!opf.contains("certifiedBy") && !opf.contains("conformsTo"));
}
