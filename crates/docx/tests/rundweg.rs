use rand::{rngs::StdRng, Rng, SeedableRng};
use serde_json::json;
use std::collections::BTreeMap;
use suite_core::book::{Book, Unit};
use suite_core::revise::resolve;
use suite_core::{Mark, Node};
use suite_docx::merge::{merge, Input, Merged};
use suite_docx::{read, write, Opts};

fn unit(id: &str, kind: &str, title: &str, node: Node) -> Unit {
    Unit { id: id.into(), kind: kind.into(), title: title.into(), synopsis: String::new(), depth: (kind == "scene") as usize, number: 0, node, meta: Default::default() }
}
fn buch() -> Book {
    let mut p = Node::new("paragraph");
    p.content = vec![
        Node::text("Der "),
        Node::text("alte").mark(Mark::new("em")),
        Node::text(" Müller ging & schlief <nie>. "),
        Node::new("footnote").with("text", "Eine *kursive* Notiz [vgl. @Kant1781, S. 5] am Rand"),
        Node::text("Er las"),
        Node::new("citation").with("keys", "Kant1781").with("locator", "S. 12"),
        Node::text(" viel."),
        Node::new("index_mark").with("term", "Müller").with("see", "Mahlwerk"),
        Node::text(" Und").mark(Mark::new("comment").with("id", "k1")),
        Node::text(" dann").mark(Mark::new("strong")).mark(Mark::new("comment").with("id", "k1")),
        Node::text(" kam der Regen."),
    ];
    let cell = |t: &str| Node::new("table_cell").children(vec![Node::para(t)]);
    let table = Node::new("table").children(vec![
        Node::new("table_row").children(vec![Node::new("table_header").children(vec![Node::para("Kopf A")]), Node::new("table_header").children(vec![Node::para("Kopf B")])]),
        Node::new("table_row").children(vec![cell("1").with("rowspan", 2), cell("2")]),
        Node::new("table_row").children(vec![cell("3")]),
        Node::new("table_row").children(vec![cell("breit").with("colspan", 2)]),
    ]);
    let li = |t: &str| Node::new("list_item").children(vec![Node::para(t)]);
    let mut nested = li("zwei");
    nested.content.push(Node::new("bullet_list").children(vec![li("innen eins"), li("innen zwei")]));
    let s1 = Node::doc(vec![
        p,
        Node::para("Zweiter Absatz mit genug Text, damit man ihn wiederfindet."),
        Node::new("scene_break"),
        Node::new("heading").with("level", 3).children(vec![Node::text("Zwischentitel")]),
        Node::new("blockquote").children(vec![Node::para("Ein Zitat."), Node::para("Zweite Zeile.")]),
        Node::new("bullet_list").children(vec![li("eins"), nested, li("drei")]),
        Node::new("ordered_list").children(vec![li("erstens"), li("zweitens")]),
        table,
        Node::new("message").with("side", "l").with("name", "Jakob").children(vec![Node::text("Bist du schon da?")]),
        Node::new("message").with("side", "r").children(vec![Node::text("Fast, der Fluss steht bis zur Brücke.")]),
        Node::new("table").with("parallel", true).children(vec![Node::new("table_row").children(vec![Node::new("table_cell").children(vec![Node::para("The river rose.")]), Node::new("table_cell").children(vec![Node::para("Der Fluss stieg.")])])]),
        Node::new("callout").with("title", "Merke").children(vec![Node::para("Kasteninhalt.")]),
        Node::para("Rechtsbündig.").with("align", "right"),
        Node::new("verse").children(vec![Node::text("Erste Zeile"), Node::new("hard_break"), Node::text("zweite Zeile")]),
    ]);
    let s2 = Node::doc(vec![Node::para("In der zweiten Szene regnet es immer noch."), Node::para("Anna wartet am Fenster."), Node::para("Niemand kommt.")]);
    let mut b = Book { title: "Die Mühle".into(), author: "Ben Beispiel".into(), lang: "de".into(), ..Default::default() };
    b.units = vec![unit("ch1", "chapter", "Kapitel 1", Node::doc(vec![])), unit("s1", "scene", "Regen", s1), unit("s2", "scene", "Fenster", s2), unit("ch2", "chapter", "Kapitel 2", Node::doc(vec![Node::para("Text direkt im Kapitel.")])), unit("s3", "scene", "Leer", Node::doc(vec![Node::para("Schluss.")]))];
    b.comments.insert("k1".into(), json!({"id":"k1","author":"Ben","date":"2026-12-23T03:00:00.123Z","text":"Stimmt das?\nBitte prüfen."}));
    b.comments.insert("k2".into(), json!({"id":"k2","author":"Lena","date":"2026-12-23T04:00:00Z","text":"Ja.","parent":"k1","resolved":true}));
    b
}
fn base(b: &Book) -> BTreeMap<String, Node> {
    b.units.iter().filter(|u| !u.node.content.is_empty()).map(|u| (u.id.clone(), u.node.clone())).collect()
}
fn go(b: &Book, ours: &BTreeMap<String, Node>, file: &[u8]) -> Merged {
    let imp = read(file).unwrap();
    let ba = base(b);
    let order: Vec<String> = b.units.iter().map(|u| u.id.clone()).filter(|i| ba.contains_key(i)).collect();
    let titles = b.units.iter().filter(|u| u.kind != "scene").map(|u| (u.id.clone(), u.title.clone())).collect();
    merge(&imp, &Input { base: &ba, ours, order: &order, titles: &titles, comments: &b.comments, check_format: true, now: "2026-12-24T00:00:00Z".into(), ignore: vec![b.title.clone(), b.author.clone()] })
}
/// LibreOffice verträgt keine zwei gleichzeitigen Starts, deshalb nacheinander.
static LO: std::sync::Mutex<()> = std::sync::Mutex::new(());
fn soffice(d: &[u8], script: &str) -> Vec<u8> {
    let _g = LO.lock().unwrap_or_else(|e| e.into_inner());
    let t = tempfile::tempdir().unwrap();
    let (i, o) = (t.path().join("in.docx"), t.path().join("out.docx"));
    std::fs::write(&i, d).unwrap();
    // Die Python-Brücke von LibreOffice stürzt gelegentlich ohne Meldung ab: dann noch einmal
    let mut r = None;
    for _ in 0..4 {
        let x = std::process::Command::new("python3").arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/lo.py")).args([i.as_os_str(), o.as_os_str()]).arg(script).output().unwrap();
        let again = !x.status.success() && x.stderr.is_empty();
        r = Some(x);
        if !again {
            break;
        }
    }
    let r = r.unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    std::fs::read(o).unwrap()
}

#[test]
fn unveraendert_hin_und_zurueck() {
    let b = buch();
    let f = write(&b, &Opts::default()).unwrap();
    std::fs::write("/tmp/test.docx", &f).unwrap();
    let m = go(&b, &base(&b), &f);
    assert!(m.scenes.is_empty(), "geändert: {:#?}", m.scenes.keys());
    assert!(m.reports.is_empty() && m.comments.is_empty() && m.titles.is_empty() && m.lost.is_empty() && m.warnings.is_empty(), "{:?} {:?} {:?} {:?} {:?}", m.reports, m.comments, m.titles, m.lost, m.warnings);
}

#[test]
fn unveraendert_durch_libreoffice() {
    let b = buch();
    let f = soffice(&write(&b, &Opts::default()).unwrap(), "");
    let m = go(&b, &base(&b), &f);
    for (k, v) in &m.scenes {
        println!("{k}: {}", serde_json::to_string_pretty(v).unwrap());
    }
    assert!(m.scenes.is_empty() && m.reports.is_empty() && m.lost.is_empty() && m.comments.is_empty(), "{:?} {:?} {:?}", m.reports, m.lost, m.comments);
}

#[test]
fn lektorat_in_libreoffice() {
    let b = buch();
    // Suchen/Ersetzen mit Protokoll, neuer Absatz, gelöschter Absatz, Kommentar
    let f = soffice(&write(&b, &Opts::default()).unwrap(), r#"
ersetze("regnet", "schüttet")
ersetze("Anna wartet", "Berta sitzt")
absatz_nach("Berta sitzt", "Ein ganz neuer Absatz.")
loesche_absatz("Niemand kommt.")
kommentar("Zwischentitel", "Titel streichen?")
fett("Zweiter Absatz")
ersetze(" am Rand", " im Text")
"#);
    std::fs::write("/tmp/lektorat.docx", &f).unwrap();
    // Der Autor hat inzwischen selbst weitergeschrieben
    let mut ours = base(&b);
    ours.get_mut("s2").unwrap().content[1] = Node::para("Anna wartet ungeduldig am großen Fenster.");
    ours.get_mut("s2").unwrap().content.push(Node::para("Vom Autor ergänzt."));
    let m = go(&b, &ours, &f);
    let s2 = &m.scenes["s2"];
    assert_eq!(resolve(s2, false, None), ours["s2"], "Ablehnen muss den heutigen Stand ergeben");
    let a = resolve(s2, true, None).plain();
    assert!(a.contains("In der zweiten Szene schüttet es immer noch."), "{a}");
    assert!(a.contains("Berta sitzt ungeduldig am großen Fenster."), "{a}");
    assert!(a.contains("Ein ganz neuer Absatz.\n"), "{a}");
    assert!(!a.contains("Niemand") && a.ends_with("Vom Autor ergänzt."), "{a}");
    let s1 = &m.scenes["s1"];
    // Änderung in der Fußnote: alte und neue Fassung als Vorschlag, der Beleg darin bleibt ein Beleg
    let mut notes = vec![];
    s1.walk(&mut |n| if n.kind == "footnote" { notes.push((n.has_mark("del"), n.has_mark("ins"), n.attr("text").to_string())) });
    assert_eq!(notes, [(true, false, "Eine *kursive* Notiz [vgl. @Kant1781, S. 5] am Rand".to_string()), (false, true, "Eine *kursive* Notiz [vgl. @Kant1781, S. 5] im Text".to_string())]);
    assert_eq!(resolve(s1, false, None).content[0], b.units[1].node.content[0]);
    let mut hit = false;
    s1.walk(&mut |n| hit |= n.has_mark("comment") && n.text.as_deref() == Some("Zwischentitel"));
    assert!(hit);
    assert_eq!(m.comments.len(), 1);
    assert!(m.reports.iter().any(|r| r.formats >= 1), "{:?}", m.reports);
    assert_eq!(resolve(s1, false, None).plain(), b.units[1].node.plain());
}

/// Zufällige Lektorate, während der Autor weiterarbeitet.
#[test]
fn zufall() {
    for seed in 0..400u64 {
        let mut r = StdRng::seed_from_u64(seed);
        let w = |r: &mut StdRng| ["Haus", "Baum", "läuft", "schnell", "und", "der", "Nacht", "rot"][r.gen_range(0..8)].to_string();
        let para = |r: &mut StdRng| Node::para(&format!("P{} {}.", r.gen::<u16>(), (0..r.gen_range(3..12)).map(|_| w(r)).collect::<Vec<_>>().join(" ")));
        let mut b = Book { title: "T".into(), lang: "de".into(), ..Default::default() };
        for s in 0..3 {
            let c = (0..r.gen_range(1..7)).map(|_| para(&mut r)).collect();
            b.units.push(unit(&format!("s{s}"), "scene", "x", Node::doc(c)));
        }
        let ba = base(&b);
        // Lektorin
        let mut e = b.clone();
        let mut n = 0;
        for u in &mut e.units {
            let mut out: Vec<Node> = vec![];
            for p in u.node.content.clone() {
                n += 1;
                let id = Mark::new("ins").with("id", format!("x{n}")).with("author", "Lena").with("date", format!("2026-01-01T00:{:02}:{:02}Z", n / 60, n % 60));
                let del = Mark { kind: "del".into(), attrs: id.attrs.clone() };
                let t = p.plain();
                let cut = t.char_indices().map(|c| c.0).nth(r.gen_range(3..t.chars().count())).unwrap();
                match r.gen_range(0..7) {
                    0 => out.push(Node::new("paragraph").children(vec![Node::text(&t[..cut]), Node::text("NEU ").mark(id), Node::text(&t[cut..])])),
                    1 => out.push(Node::new("paragraph").children(vec![Node::text(&t[..cut]).mark(del), Node::text(&t[cut..])])),
                    2 => {
                        let mut a = Node::para(&t[..cut]);
                        a.attrs.insert("mark_ins".into(), serde_json::Value::Object(id.attrs.clone()));
                        out.push(a);
                        out.push(Node::para(&t[cut..]));
                    }
                    3 => {
                        let mut a = Node::para(&t);
                        a.attrs.insert("mark_ins".into(), serde_json::Value::Object(id.attrs.clone()));
                        out.push(a);
                        out.push(Node::new("paragraph").children(vec![Node::text("Ganz neuer Absatz.").mark(id)]));
                    }
                    4 => {
                        let mut a = Node::new("paragraph").children(vec![Node::text(&t).mark(del.clone())]);
                        a.attrs.insert("mark_del".into(), serde_json::Value::Object(del.attrs.clone()));
                        out.push(a);
                    }
                    _ => out.push(p),
                }
            }
            u.node.content = out;
        }
        let mut f = write(&e, &Opts { anchors: true, ..Default::default() }).unwrap();
        if seed % 5 == 4 {
            f = write(&e, &Opts { anchors: false, ..Default::default() }).unwrap();
        }
        // Autor
        let mut ours = ba.clone();
        if seed % 2 == 1 {
            for v in ours.values_mut() {
                let i = r.gen_range(0..v.content.len());
                match r.gen_range(0..4) {
                    0 => v.content.insert(i, para(&mut r)),
                    1 => { let t = v.content[i].plain(); v.content[i] = Node::para(&format!("{t} Autorzusatz.")); }
                    2 => { let t = v.content[i].plain(); v.content[i] = Node::para(&t.replacen("und", "oder", 1)); }
                    _ => {}
                }
            }
        }
        let m = go(&b, &ours, &f);
        assert!(m.lost.is_empty(), "Seed {seed}: verloren {:?}", m.lost);
        for (id, o) in &ours {
            let got = m.scenes.get(id).unwrap_or(o);
            assert_eq!(resolve(got, false, None).plain(), o.plain(), "Seed {seed} {id}: Ablehnen");
            if seed % 2 == 0 {
                if resolve(got, true, None).plain() != resolve(&e.units.iter().find(|u| u.id == *id).unwrap().node, true, None).plain() {
                    for u in &e.units { println!("E {} {}", u.id, serde_json::to_string(&u.node.content).unwrap()); }
                    println!("G {}", serde_json::to_string(&got.content).unwrap());
                    println!("R {:?}", m.reports);
                }
                let want = e.units.iter().find(|u| u.id == *id).unwrap();
                assert_eq!(resolve(got, true, None).plain(), resolve(&want.node, true, None).plain(), "Seed {seed} {id}: Annehmen");
            }
        }
    }
}

#[test]
fn boesartige_dateien() {
    assert!(read(b"kein zip").is_err());
    assert!(suite_docx::xml::parse("<!DOCTYPE a [<!ENTITY x SYSTEM \"file:///etc/passwd\">]><a>&x;</a>").is_err());
    assert!(suite_docx::xml::parse(&"<a>".repeat(5000)).is_err());
}

#[test]
fn private_comments_stay_in_editorial_copies() {
    let b = buch();
    assert!(!read(&write(&b, &Opts::default()).unwrap()).unwrap().comments.is_empty());
    for layout in ["rein", "normseite"] {
        let o = Opts { layout: layout.into(), anchors: false, track: false, ..Opts::default() };
        assert!(read(&write(&b, &o).unwrap()).unwrap().comments.is_empty());
    }
}
