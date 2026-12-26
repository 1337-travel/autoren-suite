use serde_json::json;
use std::time::Instant;
use suite_core::book::Book;
use suite_core::sample;
use suite_core::{Node, Project};
use suite_typeset::layout::*;
use suite_typeset::*;

fn book(words: usize, all: bool) -> Book {
    let t = tempfile::tempdir().unwrap();
    let mut p = Project::create(&t.path().join("Buch"), "Die Mühle am Fluss", "roman", "de").unwrap();
    let m = p.linear(false).unwrap().iter().find(|x| x.1["kind"] == "manuscript").unwrap().1["id"].as_str().unwrap().to_string();
    p.import_nodes(Some(&m), sample::novel(words, 7)).unwrap();
    if all {
        let png = {
            let mut i = image::RgbImage::new(900, 600);
            for (x, y, q) in i.enumerate_pixels_mut() {
                *q = image::Rgb([(x / 4) as u8, (y / 3) as u8, 140]);
            }
            let mut b = std::io::Cursor::new(vec![]);
            i.write_to(&mut b, image::ImageFormat::Png).unwrap();
            b.into_inner()
        };
        let sha = p.media_add("muehle.png", "image/png", &png).unwrap();
        let ids = p.import_nodes(Some(&m), vec![(None, "chapter".into(), "Alle Bausteine".into(), json!({}), None), (Some(0), "scene".into(), "Bausteine".into(), json!({}), Some(sample::everything(Some(&sha))))]).unwrap();
        assert_eq!(ids.len(), 2);
        p.collection_put("sources", "mann1901", &json!({"key":"mann1901","type":"book","title":"Buddenbrooks","author":"Mann, Thomas","year":"1901","publisher":"S. Fischer"}), true).unwrap();
    }
    p.collection_put("settings", "project", &json!({"author":"Ben Test"}), false).unwrap();
    Book::compile(&mut p, None, true).unwrap()
}
fn out(n: &str, d: &[u8]) {
    std::fs::create_dir_all("/tmp/satz").unwrap();
    std::fs::write(format!("/tmp/satz/{n}"), d).unwrap();
}

#[test]
fn alle_vorlagen() {
    let b = book(5000, true);
    for (id, _, l) in templates() {
        let mut s = pdf::typeset(&b, &l, true).unwrap_or_else(|e| panic!("{id}: {e:#}"));
        assert!(s.report.pages > 3, "{id}");
        let x = pdf::print_pdf(&mut s, &b, &l, id != "klassik").unwrap_or_else(|e| panic!("{id}: {e:#}"));
        assert_eq!(s.report.errors(), 0, "{id}: {:?}", s.report.checks);
        out(&format!("{id}.pdf"), &x);
        let sc = pdf::screen_pdf(&s, true).unwrap_or_else(|e| panic!("{id}: {e:#}"));
        if id == "sachbuch" {
            out("sachbuch-schirm.pdf", &sc);
        }
    }
}
#[test]
fn bundsteg_rechnet_nach() {
    let b = book(60_000, false);
    let mut l = Layout::default();
    l.printer = "kdp".into();
    let s = pdf::typeset(&b, &l, true).unwrap();
    println!("{:?}", s.report);
    assert!(s.report.gutter >= min_gutter(&l, s.report.pages));
}
#[test]
fn gross_und_schnell() {
    let b = book(240_000, false);
    let t = Instant::now();
    let s = pdf::typeset(&b, &Layout::default(), true).unwrap();
    println!("{} Wörter, {} Seiten, {} Durchläufe, {:?}", b.words(), s.report.pages, s.report.passes, t.elapsed());
}
#[test]
fn barcode() {
    let (c, bars) = cover::ean13("978-3-16-148410-0").unwrap();
    assert_eq!(c, "9783161484100");
    assert_eq!(bars.len(), 95);
    assert!(cover::ean13("9783161484101").is_err());
}
#[test]
fn boeser_text_bleibt_text() {
    let mut b = book(800, false);
    b.units.last_mut().unwrap().node = Node::doc(vec![Node::para("#panic(\"x\") $x$ *a _b @c <d> ``` // /* \\ #import \"x\" = Titel - - + 1. ~ -- ---")]);
    b.title = "\" #panic() \\".into();
    let s = pdf::typeset(&b, &Layout::default(), false).unwrap();
    assert!(s.report.pages > 1);
}
#[test]
fn umschlag() {
    for (binding, x3) in [("taschenbuch", false), ("hardcover", true)] {
        let mut l = Layout::default();
        l.printer = "kdp".into();
        l.binding = binding.into();
        let c = cover::Cover { title: "Die Mühle am Fluss".into(), subtitle: "Roman".into(), author: "Ben Test".into(), blurb: "Als das Wasser steigt, findet Anna im Speicher einen Brief ohne Absender.\n\nEin Roman über Schweigen, Schuld und einen Fluss, der nichts vergisst.".into(), isbn: "978-3-16-148410-0".into(), addon: "51800".into(), background: [90.0, 70.0, 40.0, 30.0], ink: [0.0, 0.0, 10.0, 0.0], font: "EB Garamond".into(), barcode: true, guides: false, title_size: 34.0, ..Default::default() };
        let o = cover::cover(&c, &l, 226, None, x3, &[]).unwrap();
        println!("{binding}: {} × {} Rücken {} {:?}", o.width, o.height, o.spine, o.report.checks);
        assert_eq!(o.report.errors(), 0);
        out(&format!("umschlag-{binding}.pdf"), &o.pdf);
    }
}

#[test]
fn drehbuch_seitenwechsel() {
    let mut b = book(800, false);
    let sp = |k: &str, t: &str| Node::new("screenplay").with("kind", k).children(vec![Node::text(t)]);
    let mut v = vec![sp("scene", "INNEN. MÜHLE – NACHT")];
    for i in 0..14 {
        v.push(sp("action", "Regen."));
        v.push(sp("character", if i % 2 == 0 { "Anna" } else { "Jakob" }));
        v.push(sp("paren", "(leise)"));
        v.push(sp("dialogue", &"Ich habe nie gesagt, dass ich bleiben will, und du hast nie gefragt. ".repeat(9)));
    }
    let l = templates().into_iter().find(|t| t.0 == "drehbuch").unwrap().2;
    let n = b.units.len();
    b.units.truncate(n.min(3));
    b.units.last_mut().unwrap().node = Node::doc(v);
    let s = pdf::typeset(&b, &l, false).unwrap();
    out("rede.pdf", &pdf::screen_pdf(&s, false).unwrap());
    assert!(!pdf::unit_pages(&s).is_empty());
    assert!(pdf::cite_styles().len() > 50);
}

#[test]
fn drehbuch_gesperrte_seiten() {
    let mut b = book(800, false);
    let sp = |k: &str, t: String| Node::new("screenplay").with("kind", k).children(vec![Node::text(&t)]);
    let mut v = vec![];
    for i in 0..40 {
        v.push(sp("scene", format!("INNEN. ZIMMER {i} – NACHT")));
        v.push(sp("action", format!("Regen schlägt gegen Fenster Nummer {i}. {}", "Jemand geht langsam durch den Flur. ".repeat(4))));
        v.push(sp("character", if i % 2 == 0 { "Anna".into() } else { "Jakob".into() }));
        v.push(sp("dialogue", format!("Das ist die Antwort Nummer {i}, und mehr sage ich dazu nicht.")));
    }
    b.units.truncate(3);
    b.units.last_mut().unwrap().node = Node::doc(v.clone());
    let mut l = templates().into_iter().find(|t| t.0 == "drehbuch").unwrap().2;
    let s = pdf::typeset(&b, &l, false).unwrap();
    let lk = pdf::lock_pages(&s, &b);
    let names = |k: &[suite_typeset::layout::Lock]| k.iter().flat_map(|x| x.labels.clone()).collect::<Vec<_>>();
    let n0 = names(&lk);
    assert_eq!(n0, (1..=n0.len()).map(|i| i.to_string()).collect::<Vec<_>>());
    assert!(n0.len() >= 6, "{n0:?}");
    // Gesperrt und unverändert: gleiche Seiten
    l.locked = lk.clone();
    l.revision = "Blau, 24.12.2026".into();
    let s1 = pdf::typeset(&b, &l, false).unwrap();
    assert_eq!(s1.pages(), s.pages());
    assert_eq!(names(&pdf::lock_pages(&s1, &b)), n0);
    // Viel Neues auf Seite 3: 3A und 3B entstehen, der Rest bleibt
    let at = lk[2].index + 1;
    let mut w = v.clone();
    for i in 0..5 {
        w.insert(at, sp("action", format!("Ganz neuer Absatz {i}. {}", "Die Tür fällt zu, niemand sieht hin. ".repeat(12))));
    }
    b.units.last_mut().unwrap().node = Node::doc(w);
    let s2 = pdf::typeset(&b, &l, false).unwrap();
    out("sperre.pdf", &pdf::screen_pdf(&s2, false).unwrap());
    let lk2 = pdf::lock_pages(&s2, &b);
    let n2 = names(&lk2);
    println!("{n2:?}");
    assert!(n2.contains(&"3A".to_string()) && n2.contains(&"4".to_string()) && n2.last() == n0.last());
    // Zweite Sperre mit 3A, dann noch mehr Text auf Seite 3: zwischen 3 und 3A entsteht 3AA oder ein freier Buchstabe, nichts doppelt
    l.locked = lk2;
    let s3 = pdf::typeset(&b, &l, false).unwrap();
    assert_eq!(names(&pdf::lock_pages(&s3, &b)), n2);
    let mut w = b.units.last().unwrap().node.content.clone();
    for i in 0..3 {
        w.insert(at, sp("action", format!("Noch ein Einschub {i}. {}", "Es klopft dreimal an der Wand. ".repeat(14))));
    }
    b.units.last_mut().unwrap().node = Node::doc(w);
    let n3 = names(&pdf::lock_pages(&pdf::typeset(&b, &l, false).unwrap(), &b));
    println!("{n3:?}");
    let mut d = n3.clone();
    d.sort();
    d.dedup();
    assert_eq!(d.len(), n3.len(), "{n3:?}");
    assert_eq!(n3.last(), n0.last());
    // Seite 5 ganz gestrichen: die davor heißt 4-5
    l.locked = lk.clone();
    let mut w = v.clone();
    w.drain(lk[4].index..lk[5].index);
    b.units.last_mut().unwrap().node = Node::doc(w);
    let n4 = names(&pdf::lock_pages(&pdf::typeset(&b, &l, false).unwrap(), &b));
    println!("{n4:?}");
    assert!(n4.contains(&"4-5".to_string()) && !n4.contains(&"5".to_string()) && n4.contains(&"6".to_string()), "{n4:?}");
    // Nur die Überschrift von Seite 5 umbenannt oder gestrichen: die Seite bleibt
    for f in [0, 1] {
        let mut w = v.clone();
        if f == 0 {
            w[lk[4].index] = sp("scene", "AUSSEN. HOF – NACHT".into());
        } else {
            w.remove(lk[4].index);
        }
        b.units.last_mut().unwrap().node = Node::doc(w);
        assert_eq!(names(&pdf::lock_pages(&pdf::typeset(&b, &l, false).unwrap(), &b)), n0, "Fall {f}");
    }
}
