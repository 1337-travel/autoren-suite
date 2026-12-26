//! Sonderausgaben: Kapitelbild, Rahmen, Farbschnitt, Doppelseite, Bildtext, Nachrichten, zweispaltiger Text, Verszahlen, Schnittmarken, fremde Schriften.
use serde_json::json;
use suite_core::{book::Book, sample, Node, Project};
use suite_typeset::{layout::*, pdf};

fn png(f: impl Fn(u32, u32) -> [u8; 3], w: u32, h: u32) -> Vec<u8> {
    let mut b = std::io::Cursor::new(vec![]);
    image::RgbImage::from_fn(w, h, |x, y| image::Rgb(f(x, y))).write_to(&mut b, image::ImageFormat::Png).unwrap();
    b.into_inner()
}
fn book(lang: &str) -> (Book, [String; 3]) {
    let t = tempfile::tempdir().unwrap();
    let mut p = Project::create(&t.path().join("Buch"), "Sonderausgabe", "roman", lang).unwrap();
    let m = p.linear(false).unwrap()[0].1["id"].as_str().unwrap().to_string();
    let a = p.media_add("a.png", "image/png", &png(|x, y| [(x / 12) as u8, (y / 10) as u8, 150], 2600, 2000)).unwrap();
    let o = p.media_add("o.png", "image/png", &png(|x, y| if (x as i32 - 150).pow(2) + (y as i32 - 60).pow(2) < 2500 { [20, 40, 160] } else { [255, 255, 255] }, 300, 120)).unwrap();
    let k = p.media_add("k.png", "image/png", &png(|x, y| if ((x / 40) + (y / 40)) % 2 == 0 { [200, 30, 60] } else { [250, 200, 60] }, 400, 1600)).unwrap();
    let msg = |s: &str, n: &str, t: &str| Node::new("message").with("side", s).with("name", n).children(vec![Node::text(t)]);
    let cell = |t: &str, l: &str| { let mut x = Node::text(t); if !l.is_empty() { x = x.mark({ let mut m = suite_core::Mark::new("lang"); m.attrs.insert("lang".into(), json!(l)); m }) } Node::new("table_cell").children(vec![Node::new("paragraph").children(vec![x])]) };
    let mut v = vec![Node::para("Anna schaute auf ihr Telefon."), msg("l", "Jakob", "Bist du schon da?"), msg("r", "", "Fast. Der Fluss steht bis zur Brücke, ich muss außen herum."), msg("l", "Jakob", "Pass auf dich auf.")];
    v.push(Node::new("table").with("parallel", true).children(vec![Node::new("table_row").children(vec![cell("The river rose overnight.", "en"), cell("Der Fluss stieg über Nacht.", "")]), Node::new("table_row").children(vec![cell("في البدء كانت الكلمة", "ar"), cell("Im Anfang war das Wort.", "")]), Node::new("table_row").children(vec![cell("בראשית ברא", "he"), cell("Am Anfang schuf", "")])]));
    v.push(Node::new("verse").children((1..=12).flat_map(|i| vec![Node::text(&format!("Zeile Nummer {i} des Gedichts")), Node::new("hard_break")]).take(23).collect()));
    v.push(Node::new("image").with("src", a.as_str()).with("alt", "Fluss").with("full", true).with("overlay", "Es war einmal\nein *Fluss*.").with("ink", "hell").with("pos", "oben"));
    v.push(Node::para("Nach dem Vollbild."));
    v.push(Node::new("image").with("src", a.as_str()).with("alt", "Fluss").with("spread", true));
    v.push(Node::para("Nach der Doppelseite."));
    p.import_nodes(Some(&m), vec![(None, "chapter".into(), "Eins".into(), json!({}), None), (Some(0), "scene".into(), "A".into(), json!({}), Some(sample::scene(&mut sample::Rng(3), 900))), (Some(0), "scene".into(), "B".into(), json!({}), Some(Node::doc(v))), (None, "chapter".into(), "Zwei".into(), json!({"image": a}), None), (Some(3), "scene".into(), "C".into(), json!({}), Some(sample::scene(&mut sample::Rng(4), 900)))]).unwrap();
    p.collection_put("settings", "project", &json!({"author":"Ben Test"}), false).unwrap();
    let mut b = Book::compile(&mut p, None, true).unwrap();
    for s in [&a, &o, &k] {
        let (_, m, d) = p.media_get(s).unwrap();
        b.media.insert(s.to_string(), (m, d));
    }
    (b, [a, o, k])
}
#[test]
fn alles_in_einem() {
    std::fs::create_dir_all("/tmp/satz").unwrap();
    let (b, [a, o, k]) = book("de");
    let base = Layout { printer: "pdf".into(), color: true, bleed: true, sep_image: o, verse_numbers: 5, ..Default::default() };
    for (n, l) in [
        ("sonder1", Layout { chapter_image: a.clone(), chapter_image_place: "seite".into(), edge_image: k.clone(), marks: true, ..base.clone() }),
        ("sonder2", Layout { chapter_image: a.clone(), frame: "doppelt".into(), edge_color: "#7a1f3d".into(), edge_all: true, ..base.clone() }),
        ("sonder3", Layout { chapter_image: "karte".into(), frame: "ecken".into(), ..base.clone() }),
    ] {
        let mut s = pdf::typeset(&b, &l, true).unwrap_or_else(|e| panic!("{n}: {e:#}"));
        let d = pdf::print_pdf(&mut s, &b, &l, false).unwrap();
        std::fs::write(format!("/tmp/satz/{n}.pdf"), d).unwrap();
        assert_eq!(s.report.errors(), 0, "{n}: {:?}", s.report.checks);
        // In Stücken gesetzt kommt dieselbe Seitenzahl heraus
        let t = pdf::typeset_with(&b, &l, true, &pdf::Extra { words: 500, ..Default::default() }).unwrap();
        assert_eq!(t.pages(), s.pages(), "{n}");
    }
    // Farbschnitt ohne Anschnitt ist ein Fehler
    let s = pdf::typeset(&b, &Layout { edge_color: "#7a1f3d".into(), ..Default::default() }, true).unwrap();
    assert!(s.report.errors() > 0);
}
#[test]
fn von_rechts_nach_links() {
    let (mut b, _) = book("ar");
    b.title = "النهر".into();
    for u in b.units.iter_mut().filter(|u| u.kind == "scene") {
        u.node = Node::doc((0..14).map(|_| Node::para("ارتفع النهر في الليل، وعدّت آنا درجات السلم التي ما زالت ظاهرة فوق الماء. لم يقل أحد شيئًا، حتى الصياد العجوز بقي صامتًا.")).collect());
    }
    let l = Layout { printer: "pdf".into(), color: true, font: "Noto Naskh Arabic".into(), hyphenate: false, ..Default::default() };
    b.media.clear();
    let mut s = pdf::typeset(&b, &l, true).unwrap();
    std::fs::write("/tmp/satz/arabisch.pdf", pdf::print_pdf(&mut s, &b, &l, false).unwrap()).unwrap();
    assert_eq!(s.report.errors(), 0, "{:?}", s.report.checks);
}
#[test]
fn eigene_schrift() {
    let (mut b, _) = book("de");
    let d = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fonts/CourierPrime_400Regular.ttf")).unwrap();
    let (fam, w, it, ok) = suite_typeset::world::font_info(&d).unwrap();
    assert_eq!((fam.as_str(), w.as_str(), it, ok), ("Courier Prime", "400", false, true));
    assert!(suite_typeset::world::font_info(b"kein font").is_none());
    b.fonts = vec![(fam, w, it, d)];
    let l = Layout { font: "Courier Prime".into(), ..Default::default() };
    assert!(pdf::typeset(&b, &l, true).unwrap().pages() > 4);
    assert!(pdf::typeset_with(&b, &l, true, &pdf::Extra { words: 500, ..Default::default() }).unwrap().segs.len() > 1);
}
