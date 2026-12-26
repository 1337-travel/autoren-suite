//! Belege im selben Stil in PDF, E-Book und Word, dazu eigene Stildatei und eigenes Druckprofil.
use serde_json::{json, Value};
use std::io::Read;
use suite_core::Node;
use suite_service::App;

fn call(a: &App, c: &str, v: Value) -> Value {
    a.call(c, &v).unwrap_or_else(|e| panic!("{c}: {e:#}"))
}
fn part(f: &std::path::Path, n: &str) -> String {
    let mut z = zip::ZipArchive::new(std::fs::File::open(f).unwrap()).unwrap();
    let mut s = String::new();
    z.by_name(n).unwrap().read_to_string(&mut s).unwrap();
    s
}
fn plain(x: &str) -> String {
    let mut o = String::new();
    let mut tag = false;
    for c in x.chars() {
        match c { '<' => tag = true, '>' => tag = false, c if !tag => o.push(c), _ => {} }
    }
    o.replace("&amp;", "&").replace("&quot;", "\"").replace('\u{a0}', " ")
}
#[test]
fn belege_ueberall_gleich() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let a = App::new(&d.join("cfg"));
    let v = call(&a, "project.create", json!({"title": "Mühlen", "parent": d, "author": "Ben", "template": [{"kind": "chapter", "title": "Eins", "children": [{"kind": "scene", "title": "S"}]}]}));
    let id = v["binder"][0]["children"][0]["children"][0]["id"].as_str().or(v["binder"][0]["children"][0]["id"].as_str()).unwrap().to_string();
    call(&a, "coll.put", json!({"name": "sources", "id": "q1", "patch": {"key": "kant", "type": "book", "author": "Kant, Immanuel", "title": "Kritik der reinen Vernunft", "year": "1781", "publisher": "Hartknoch", "place": "Riga"}}));
    call(&a, "coll.put", json!({"name": "sources", "id": "q2", "patch": {"key": "arendt", "type": "article", "author": "Arendt, Hannah", "title": "Mühlen & Macht", "journal": "Merkur", "year": "1951", "pages": "3--9"}}));
    let c = |k: &str, l: &str, p: &str| Node::new("citation").with("keys", k).with("locator", l).with("prefix", p);
    let n = Node::doc(vec![Node::new("paragraph").children(vec![Node::text("Alles mahlt "), c("kant", "S. 12", "vgl."), Node::text(" und "), c("arendt", "", ""), Node::new("footnote").with("text", "Mehr dazu [@kant, S. 5]"), Node::text(".")])]);
    call(&a, "scene.set", json!({"id": id, "doc": n}));
    let l0 = call(&a, "layout.templates", json!({}))["templates"][0]["layout"].clone();
    // Fußnotenstil aus eigener Datei
    std::fs::write(d.join("eigen.csl"), r#"<?xml version="1.0" encoding="utf-8"?><style xmlns="http://purl.org/net/xbiblio/csl" class="in-text" version="1.0"><info><title>Mein Stil</title><id>http://example.org/mein</id><updated>2026-01-01T00:00:00+00:00</updated></info><citation><layout prefix="{" suffix="}" delimiter=" / "><names variable="author"><name form="short"/></names><text variable="locator" prefix=" @"/></layout></citation><bibliography><layout><names variable="author"/><text variable="title" prefix=" : " font-style="italic"/></layout></bibliography></style>"#).unwrap();
    std::fs::write(d.join("falsch.csl"), "<html/>").unwrap();
    assert!(a.call("layout.style", &json!({"path": d.join("falsch.csl")})).is_err());
    assert_eq!(call(&a, "layout.style", json!({"path": d.join("eigen.csl")}))["name"], "Mein Stil");
    for (style, want, note) in [("chicago-author-date", "(vgl. Kant 1781, 12)", false), ("chicago-notes", "vgl. Immanuel Kant, Kritik der reinen Vernunft (Hartknoch, 1781), 12.", true), ("datei", "vgl. {Kant @12}", false)] {
        let mut l = l0.clone();
        l["cite_style"] = json!(style);
        call(&a, "coll.put", json!({"name": "settings", "id": "layout", "patch": {"cite_style": style}}));
        let (w, e, p) = (d.join(format!("{style}.docx")), d.join(format!("{style}.epub")), d.join(format!("{style}.pdf")));
        call(&a, "export.docx", json!({"path": w, "layout": "rein"}));
        let r = call(&a, "export.epub", json!({"path": e, "opts": {}}));
        assert_eq!(r["errors"], 0, "{r}");
        call(&a, "export.pdf", json!({"path": p, "layout": l, "mode": "bildschirm"}));
        let (doc, foot) = (plain(&part(&w, "word/document.xml")), plain(&part(&w, "word/footnotes.xml")));
        assert!(if note { &foot } else { &doc }.contains(want), "{style} Word: {doc} | {foot}");
        assert!(!foot.contains('@') || style == "datei", "{foot}");
        assert!(doc.contains("Literatur") && doc.contains("Merkur") == (style != "datei"), "{doc}");
        let names: Vec<String> = { let z = zip::ZipArchive::new(std::fs::File::open(&e).unwrap()).unwrap(); let v = z.file_names().map(|x| x.unwrap().into_owned()).collect(); v };
        let all: String = names.iter().filter(|n| n.ends_with(".xhtml")).map(|n| plain(&part(&e, n))).collect();
        assert!(all.contains(want), "{style} EPUB: {all}");
        if let Ok(o) = std::process::Command::new("pdftotext").arg(&p).arg("-").output() {
            let x = String::from_utf8_lossy(&o.stdout).split_whitespace().collect::<Vec<_>>().join(" ").replace("- ", "");
            assert!(x.contains(&want[..12]) && x.contains("Literatur"), "{style} PDF: {x}");
        }
        if let Ok(o) = std::env::var("BELEGE_AUS") {
            for f in [&w, &e, &p] {
                std::fs::copy(f, std::path::Path::new(&o).join(f.file_name().unwrap())).unwrap();
            }
        }
    }
    // Lektoratsfassung: Beleg geschützt, kein Verzeichnis, Rückweg unverändert
    let w = d.join("lektorat.docx");
    call(&a, "export.docx", json!({"path": w}));
    assert!(!plain(&part(&w, "word/document.xml")).contains("Literatur"));
    let r = call(&a, "import.word_check", json!({"path": w, "format": true}));
    assert_eq!((r["scenes"].as_array().unwrap().len(), r["lost"].clone()), (0, json!(0)), "{r}");
    // Aktive Zotero-Felder
    let w = d.join("zotero.docx");
    call(&a, "export.docx", json!({"path": w, "layout": "rein", "zotero": true}));
    let x = part(&w, "word/document.xml");
    assert!(x.contains("ADDIN ZOTERO_ITEM CSL_CITATION") && x.contains("ADDIN ZOTERO_BIBL"));
    assert_eq!(x.matches("fldCharType=\"begin\"").count(), x.matches("fldCharType=\"end\"").count());
    let j = x.split("CSL_CITATION ").nth(1).unwrap().split(" </w:instrText>").next().unwrap().replace("&quot;", "\"").replace("&amp;", "&");
    let j: Value = serde_json::from_str(&j).unwrap();
    assert_eq!((j["citationItems"][0]["locator"].clone(), j["citationItems"][0]["itemData"]["author"][0]["family"].clone()), (json!("12"), json!("Kant")));
    if let Ok(o) = std::env::var("BELEGE_AUS") {
        std::fs::copy(&w, std::path::Path::new(&o).join("zotero.docx")).unwrap();
    }
    // Druckprofil: falsche Datei abgelehnt, CMYK-Profil landet in der PDF
    let icc = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/icc/");
    assert!(a.call("layout.icc", &json!({"path": format!("{icc}sRGB.icc")})).is_err());
    let r = call(&a, "layout.icc", json!({"path": format!("{icc}f270.icc")}));
    let mut l = l0;
    l["icc"] = r["sha"].clone();
    call(&a, "export.pdf", json!({"path": d.join("icc.pdf"), "layout": l}));
    let p = std::fs::read(d.join("icc.pdf")).unwrap();
    let has = |s: &str| p.windows(s.len()).any(|w| w == s.as_bytes());
    assert!(has("(Custom)") && !has("(FOGRA39)"), "{r}");
}
