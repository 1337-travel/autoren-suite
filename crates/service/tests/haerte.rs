//! Härtetest: großes Sachbuch, beschädigte Dateien, zufällige Änderungen auf zwei Geräten.
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::Path;
use std::time::Instant;
use suite_core::sample::Rng;
use suite_core::{Mark, Node};
use suite_service::App;

fn call(a: &App, c: &str, v: Value) -> Value {
    a.call(c, &v).unwrap_or_else(|e| panic!("{c}: {e:#}"))
}
fn png(n: u32, w: u32, h: u32) -> Vec<u8> {
    let i = image::RgbImage::from_fn(w, h, |x, y| image::Rgb([(x * 255 / w) as u8, (y * 255 / h) as u8, (n * 37 % 256) as u8]));
    let mut o = std::io::Cursor::new(vec![]);
    i.write_to(&mut o, image::ImageFormat::Png).unwrap();
    o.into_inner()
}
struct Size {
    chapters: usize,
    paras: usize,
    tables: usize,
    notes: usize,
    images: usize,
    index: usize,
    changes: usize,
    px: u32,
}
/// Sachbuch mit allem, was Verlage an großen Dateien schwierig finden.
fn reference(a: &App, dir: &Path, z: &Size) -> Vec<String> {
    let template: Vec<Value> = (0..z.chapters).map(|c| json!({"kind": "chapter", "title": format!("Kapitel über {c}"), "children": [{"kind": "scene", "title": format!("Abschnitt {c}")}]})).collect();
    call(a, "project.create", json!({"title": "Handbuch der Mühlen", "parent": dir, "author": "Ben", "archetype": "sachbuch", "template": template}));
    let imgs: Vec<String> = (0..z.images).map(|i| call(a, "media.add", json!({"name": format!("bild{i}.png"), "mime": "image/png", "data": b64(&png(i as u32, z.px, z.px * 2 / 3))}))["sha"].as_str().unwrap().to_string()).collect();
    let mut r = Rng(99);
    let mut o = vec![];
    let total = z.chapters * z.paras;
    let every = |n: usize, i: usize| n > 0 && i * n / total != (i + 1) * n / total;
    let (mut i, mut tn, mut im) = (0, 0, 0);
    let ids = scenes(a);
    for id in &ids {
        let mut v = vec![];
        for p in 0..z.paras {
            if p % 12 == 0 {
                v.push(Node::new("heading").with("level", 2 + (p % 24 != 0) as i64).children(vec![Node::text(&format!("Abschnitt {}", i))]));
            }
            let mut c = vec![Node::text(&(0..5).map(|_| suite_core::sample::sentence(&mut r)).collect::<Vec<_>>().join(" "))];
            // Mehrere Fußnoten je Absatz, wenn es viele sind
            for k in 0..z.notes / total + ((i * (z.notes % total) / total != (i + 1) * (z.notes % total) / total) as usize) {
                c.push(Node::new("footnote").with("text", format!("Vgl. *Mühlenkunde*, Band {k}, S. {i}: {}", r.pick(&["ebenda", "mit weiteren Nachweisen", "anders noch die ältere Fassung von 1781"]))));
                c.push(Node::text(" Weiter im Text."));
            }
            for k in 0..z.index / total + ((i * (z.index % total) / total != (i + 1) * (z.index % total) / total) as usize) {
                c.push(Node::new("index_mark").with("term", format!("{}{}", r.pick(&["Mahlwerk", "Wehr", "Ölmühle", "Äschenfang", "Zahnrad"]), (i + k) % 240)));
            }
            if every(z.changes, i) {
                let m = |k: &str| Mark::new(k).with("id", format!("a{i}")).with("author", "Lektorat").with("date", "2026-12-20T10:00:00Z");
                c.push(Node::text(" gestrichen").mark(m("del")));
                c.push(Node::text(" eingefügt").mark(m("ins")));
            }
            v.push(Node::new("paragraph").children(c));
            if every(z.tables, i) {
                let row = |h: bool, k: usize| Node::new("table_row").children((0..4).map(|s| Node::new(if h { "table_header" } else { "table_cell" }).children(vec![Node::para(&format!("Wert {k}.{s}"))])).collect());
                v.push(Node::new("table").with("caption", format!("Tabelle {tn}")).children((0..18).map(|k| row(k == 0, k)).collect()));
                tn += 1;
            }
            if every(z.images, i) {
                v.push(Node::new("image").with("src", imgs[im].clone()).with("alt", format!("Mühle Nummer {im} am Bach")).with("caption", format!("Abb. {im}: Eine *Mühle*")));
                im += 1;
            }
            i += 1;
        }
        call(a, "scene.set", json!({"id": id, "doc": Node::doc(v)}));
    }
    o.extend(ids);
    assert_eq!((tn, im), (z.tables, z.images));
    o
}
fn b64(d: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    d.chunks(3).flat_map(|c| {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        (0..4).map(move |i| if i <= c.len() { T[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' })
    }).collect()
}
fn scenes(a: &App) -> Vec<String> {
    fn go(v: &Value, o: &mut Vec<String>) {
        for n in v.as_array().unwrap() {
            if n["trashed"].is_null() {
                if n["kind"] == "scene" {
                    o.push(n["id"].as_str().unwrap().into());
                }
                go(&n["children"], o);
            }
        }
    }
    let mut o = vec![];
    go(&call(a, "project.state", json!({}))["binder"], &mut o);
    o
}
fn part(zipfile: &[u8], f: &str) -> String {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(zipfile)).unwrap();
    let mut s = String::new();
    z.by_name(f).unwrap().read_to_string(&mut s).unwrap();
    s
}

#[test]
fn grosses_sachbuch() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let a = App::new(&d.join("cfg"));
    let mut at = Instant::now();
    let mut lap = |s: &str| {
        println!("{s}: {:.1} s", at.elapsed().as_secs_f32());
        at = Instant::now();
    };
    let ids = reference(&a, d, &Size { chapters: 30, paras: 60, tables: 40, notes: 1200, images: 80, index: 1200, changes: 500, px: 600 });
    lap("anlegen");
    let f = d.join("b.docx");
    let r = call(&a, "export.docx", json!({"path": f}));
    println!("{r}");
    lap("docx");
    let raw = std::fs::read(&f).unwrap();
    let (doc, notes) = (part(&raw, "word/document.xml"), part(&raw, "word/footnotes.xml"));
    let n = |s: &str, k: &str| s.matches(k).count();
    assert_eq!(n(&notes, "Mühlenkunde"), 1200);
    assert_eq!((n(&doc, "<w:tbl>"), n(&doc, "<w:drawing>"), n(&doc, "<w:ins "), n(&doc, "<w:del ")), (40, 80, 500, 500));
    assert_eq!(n(&doc, " XE "), 1200);
    let w = call(&a, "import.word_check", json!({"path": f, "format": true}));
    lap("Rückweg prüfen");
    let changed = w["changed"].as_array().or(w["scenes"].as_array()).map(|v| v.len());
    println!("{}", w.to_string().chars().take(400).collect::<String>());
    assert!(changed.unwrap_or(0) == 0, "unverändert zurück");
    call(&a, "import.word_cancel", json!({}));
    let e = d.join("b.epub");
    let r = call(&a, "export.epub", json!({"path": e, "opts": {}}));
    lap("epub");
    println!("{}", r.to_string().chars().take(300).collect::<String>());
    let l = call(&a, "layout.templates", json!({}))["templates"].as_array().unwrap().iter().find(|t| t["id"] == "sachbuch").unwrap()["layout"].clone();
    let r = call(&a, "export.pdf", json!({"path": d.join("b.pdf"), "layout": l}));
    lap("pdf");
    println!("{}", r.to_string().chars().take(900).collect::<String>());
    // Speichern einer Szene bleibt flott
    let mut n = call(&a, "scene.node", json!({"id": ids[3]}));
    n["content"][1]["content"][0]["text"] = json!("Geändert.");
    call(&a, "scene.set", json!({"id": ids[3], "doc": n}));
    lap("Szene speichern");
    if let Ok(o) = std::env::var("HAERTE_AUS") {
        for x in ["b.docx", "b.epub", "b.pdf"] {
            std::fs::copy(d.join(x), Path::new(&o).join(x)).unwrap();
        }
    }
}

/// Datei verfälschen: Bytes kippen, Stücke löschen, verdoppeln, vertauschen, Zahlen aufblasen.
fn damage(d: &[u8], r: &mut Rng) -> Vec<u8> {
    let mut v = d.to_vec();
    for _ in 0..1 + r.below(4) {
        if v.is_empty() {
            break;
        }
        let i = r.below(v.len());
        let most = if r.below(3) == 0 { 4000 } else { 40 };
        let l = (1 + r.below(most)).min(v.len() - i);
        match r.below(8) {
            0 => v[i] = r.next() as u8,
            1 => v[i] ^= 1 << r.below(8),
            2 => drop(v.drain(i..i + l)),
            3 => {
                let c = v[i..i + l].to_vec();
                let j = r.below(v.len());
                v.splice(j..j, c);
            }
            4 => v.truncate(i),
            5 => {
                // Ganze XML-Marken löschen oder verdoppeln
                if let (Some(s), Some(e)) = (v[..i].iter().rposition(|c| *c == b'<'), v[i..].iter().position(|c| *c == b'>')) {
                    let c = v[s..=i + e].to_vec();
                    if r.below(2) == 0 {
                        v.drain(s..=i + e);
                    } else {
                        v.splice(s..s, c);
                    }
                }
            }
            6 => {
                if let Some(p) = v[i..].iter().position(|c| c.is_ascii_digit()) {
                    let big: &[&[u8]] = &[b"-1", b"0", b"99999999999999999999", b"2147483647", b"65536", b"1e308", b""];
                    v.splice(i + p..i + p + 1, big[r.below(big.len())].iter().copied());
                }
            }
            _ => {
                let j = r.below(v.len());
                v.swap(i, j);
            }
        }
    }
    v
}
fn unzip(d: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(d)).unwrap();
    (0..z.len()).map(|i| {
        let mut f = z.by_index(i).unwrap();
        let mut b = vec![];
        f.read_to_end(&mut b).unwrap();
        (f.name().unwrap().into_owned(), b)
    }).collect()
}
fn rezip(v: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    for (n, b) in v {
        z.start_file(n.as_str(), zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)).unwrap();
        z.write_all(b).unwrap();
    }
    z.finish().unwrap().into_inner()
}

/// Kein Importer darf abstürzen, hängen oder das offene Buch beschädigen.
/// Anzahl über HAERTE_RUNDEN einstellbar.
#[test]
fn beschaedigte_dateien() {
    let rounds: usize = std::env::var("HAERTE_RUNDEN").ok().and_then(|x| x.parse().ok()).unwrap_or(60);
    let seed: u64 = std::env::var("HAERTE_START").ok().and_then(|x| x.parse().ok()).unwrap_or(4711);
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let a = App::new(&d.join("cfg"));
    let ids = reference(&a, d, &Size { chapters: 2, paras: 6, tables: 2, notes: 6, images: 2, index: 6, changes: 4, px: 20 });
    call(&a, "coll.put", json!({"name": "comments", "id": "k1", "patch": {"author": "Ben", "text": "Stimmt das?"}}));
    let before = call(&a, "scene.node", json!({"id": ids[0]}));
    let mut seeds: BTreeMap<&str, Vec<u8>> = BTreeMap::new();
    call(&a, "export.docx", json!({"path": d.join("s.docx")}));
    seeds.insert("docx", std::fs::read(d.join("s.docx")).unwrap());
    let b = [("Heading", "INT. MÜHLE - NACHT"), ("Action", "Anna *zählt* die Stufen."), ("Character", "ANNA"), ("Parenthetical", "(leise)"), ("Dialogue", "Wer ist da?")];
    seeds.insert("fdx", format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><FinalDraft DocumentType=\"Script\" Version=\"5\"><Content>{}</Content><TitlePage><Content><Paragraph><Text>Mühle</Text></Paragraph></Content></TitlePage></FinalDraft>", b.iter().map(|(k, x)| format!("<Paragraph Number=\"1\" Type=\"{k}\"><Text Style=\"Bold+Italic\">{x}</Text></Paragraph>")).collect::<String>()).into_bytes());
    seeds.insert("fountain", "Title: Mühle\nAuthor: Ben\n\n# Akt 1\n\nINT. MÜHLE - NACHT #1A#\n\nAnna *zählt* die **Stufen**. [[Notiz]]\n\nANNA ^\n(leise)\nWer ist da?\n\n/* weg */\n\n> CUT TO:\n\n~La la\n\n===\n".as_bytes().to_vec());
    seeds.insert("rtf", br"{\rtf1\ansi\ansicpg1252\deff0{\fonttbl{\f0 Times;}}{\stylesheet{\s1 heading 1;}}{\info{\title x}}\pard\s1 Kapitel \'c4rger\par\pard\fs24 Text mit {\b fett} und \i kursiv\i0  und \u8222?Zitat\u8220?.{\footnote\pard Eine Note}\par\trowd\cellx100\cellx200 a\cell b\cell\row{\pict\pngblip 89504e47}\bin5 abcde\par}".to_vec());
    seeds.insert("md", "# Eins\n\nText *kursiv* **fett** [^1] {++neu++} {--alt--} [@Kant, S. 3]\n\n[^1]: Note *hier*\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n- eins\n  - zwei\n\n> Zitat\n\n![Alt](media/x)\n\n***\n\n```\ncode\n```\n".as_bytes().to_vec());
    seeds.insert("txt", "Kapitel 1\r\n\r\nEin Absatz.\r\n\r\nNoch einer.".as_bytes().to_vec());
    let docx = unzip(&seeds["docx"]);
    let mut r = Rng(seed);
    let (mut good, mut bad, mut slow) = (0, 0, 0f32);
    let mut fails: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let place = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let hook = std::panic::take_hook();
    let pl = place.clone();
    std::panic::set_hook(Box::new(move |i| *pl.lock().unwrap() = format!("{} {}", i.location().map(|l| l.to_string()).unwrap_or_default(), i)));
    for round in 0..rounds {
        for (ext, s) in &seeds {
            let v = if *ext == "docx" && r.below(5) > 0 {
                let mut p = docx.clone();
                let k = if r.below(2) == 0 { p.iter().position(|(n, _)| n == "word/document.xml").unwrap() } else { r.below(p.len()) };
                p[k].1 = damage(&p[k].1, &mut r);
                rezip(&p)
            } else {
                damage(s, &mut r)
            };
            let f = d.join(format!("kaputt.{ext}"));
            std::fs::write(&f, &v).unwrap();
            for (c, arg) in [("import.file", json!({"path": f, "preview": true, "fresh": true})), ("import.word_check", json!({"path": f}))] {
                if c == "import.word_check" && *ext != "docx" {
                    continue;
                }
                let at = Instant::now();
                match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| a.call(c, &arg))) {
                    Ok(Ok(_)) => good += 1,
                    Ok(Err(_)) => bad += 1,
                    Err(_) => {
                        let w = place.lock().unwrap().clone();
                        let keep = std::env::temp_dir().join(format!("absturz-{}-{round}.{ext}", fails.len()));
                        fails.entry(w).or_insert_with(|| {
                            std::fs::write(&keep, &v).ok();
                            (0, keep.display().to_string())
                        }).0 += 1;
                    }
                }
                slow = slow.max(at.elapsed().as_secs_f32());
            }
        }
    }
    std::panic::set_hook(hook);
    println!("gelesen {good}, abgelehnt {bad}, längste {slow:.2} s");
    for (k, v) in &fails {
        println!("ABSTURZ {v:?} {k}");
    }
    assert!(fails.is_empty());
    assert!(slow < 20.0);
    assert_eq!(call(&a, "scene.node", json!({"id": ids[0]})), before);
}

/// Eine beschädigte Projektdatei oder Sicherung: klare Meldung, kein Absturz, und die Sicherung hilft.
#[test]
fn beschaedigtes_projekt() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let a = App::new(&d.join("cfg"));
    let ids = reference(&a, d, &Size { chapters: 3, paras: 8, tables: 1, notes: 4, images: 1, index: 4, changes: 2, px: 20 });
    let want = call(&a, "scene.node", json!({"id": ids[1]}));
    let b = call(&a, "backup.now", json!({}));
    println!("{b}");
    let zipf = std::path::PathBuf::from(b["path"].as_str().or(b.as_str()).expect("Pfad der Sicherung"));
    let dir = std::path::PathBuf::from(call(&a, "project.state", json!({}))["path"].as_str().unwrap());
    call(&a, "project.close", json!({}));
    let db = std::fs::read(dir.join("projekt.db")).unwrap();
    let good = std::fs::read(&zipf).unwrap();
    let mut r = Rng(77);
    let (mut opened, mut refused) = (0, 0);
    for i in 0..150 {
        let x = d.join("X");
        std::fs::remove_dir_all(&x).ok();
        std::fs::create_dir_all(&x).unwrap();
        std::fs::write(x.join("projekt.db"), damage(&db, &mut r)).unwrap();
        let c = App::new(&d.join("cfg2"));
        match c.call("project.open", &json!({"dir": x})) {
            Ok(_) => {
                opened += 1;
                for id in scenes(&c) {
                    c.call("scene.node", &json!({"id": id})).ok();
                }
                c.call("project.close", &json!({})).ok();
            }
            Err(e) => {
                refused += 1;
                if i < 6 {
                    println!("{e:#}");
                }
            }
        }
        std::fs::write(d.join("k.zip"), damage(&good, &mut r)).unwrap();
        c.call("backup.restore", &json!({"path": d.join("k.zip"), "file": d.join("k.zip"), "parent": d.join("R")})).ok();
    }
    println!("geöffnet {opened}, abgelehnt {refused}");
    assert!(refused > 0);
    let l = call(&a, "backup.find", json!({"dir": dir}));
    assert_eq!((l[0]["match"].clone(), l[0]["path"].clone()), (json!(true), json!(zipf)));
    let c = App::new(&d.join("cfg3"));
    call(&c, "backup.restore", json!({"path": zipf, "file": zipf, "parent": d.join("Z")}));
    assert_eq!(call(&c, "scene.node", json!({"id": ids[1]})), want);
}

/// Zwei Geräte ändern zufällig alles Mögliche, gleichen ab und zu ab und müssen am Ende gleich sein.
#[test]
fn zufall_auf_zwei_geraeten() {
    let steps: usize = std::env::var("HAERTE_SCHRITTE").ok().and_then(|x| x.parse().ok()).unwrap_or(1500);
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let (a, b) = (App::new(&d.join("a")), App::new(&d.join("b")));
    reference(&a, &d.join("A"), &Size { chapters: 4, paras: 5, tables: 1, notes: 2, images: 1, index: 2, changes: 2, px: 20 });
    let made = call(&a, "sync.setup", json!({"dir": d.join("Wolke"), "pass": "ein langes Passwort"}));
    let dir = std::fs::read_dir(d.join("Wolke")).unwrap().next().unwrap().unwrap().path();
    assert!(made["code"].is_string());
    call(&b, "sync.join", json!({"dir": dir, "pass": "ein langes Passwort", "parent": d.join("B"), "title": "B"}));
    let mut r = Rng(2026);
    let all = |x: &App| {
        fn go(v: &Value, o: &mut Vec<(String, String)>) {
            for n in v.as_array().into_iter().flatten() {
                o.push((n["id"].as_str().unwrap().into(), n["kind"].as_str().unwrap().into()));
                go(&n["children"], o);
            }
        }
        let mut o = vec![];
        go(&call(x, "project.state", json!({}))["binder"], &mut o);
        o
    };
    let start = Instant::now();
    let mut errs: BTreeMap<String, usize> = BTreeMap::new();
    for i in 0..steps {
        let x = if r.below(2) == 0 { &a } else { &b };
        let nodes = all(x);
        let (id, kind) = nodes[r.below(nodes.len())].clone();
        let (id2, _) = nodes[r.below(nodes.len())].clone();
        let (cmd, arg) = match r.below(16) {
            0..=5 if kind == "scene" => {
                let mut n = call(x, "scene.node", json!({"id": id}));
                if !n["content"].is_array() {
                    n["content"] = json!([]);
                }
                let l = n["content"].as_array().map_or(0, |v| v.len());
                let p = json!({"type": "paragraph", "content": [{"type": "text", "text": suite_core::sample::sentence(&mut r)}]});
                let v = n["content"].as_array_mut().unwrap();
                match r.below(4) {
                    0 if l > 1 => drop(v.remove(r.below(l))),
                    1 if l > 0 => v[r.below(l)] = p,
                    2 if l > 1 => v.swap(0, l - 1),
                    _ => v.insert(r.below(l + 1), p),
                }
                ("scene.set", json!({"id": id, "doc": n, "label": "Test"}))
            }
            6 => ("node.create", json!({"parent": if kind == "scene" { Value::Null } else { json!(id) }, "kind": *r.pick(&["scene", "chapter", "folder"]), "title": format!("Neu {i}")})),
            7 | 8 => ("node.move", json!({"ids": [id], "parent": id2, "index": r.below(4)})),
            9 => ("node.update", json!({"ids": [id], "patch": {"title": format!("Titel {i}"), "tension": r.below(10)}})),
            10 => ("node.trash", json!({"ids": [id], "on": r.below(3) > 0})),
            11 => ("coll.put", json!({"name": "codex", "id": format!("e{}", r.below(6)), "patch": {"name": format!("Figur {i}"), "kind": "figur"}})),
            12 if r.below(3) == 0 => ("coll.delete", json!({"name": "codex", "id": format!("e{}", r.below(6))})),
            13 => ("undo", json!({})),
            14 => ("redo", json!({})),
            _ => ("sync.run", json!({})),
        };
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| x.call(cmd, &arg))) {
            Ok(Err(e)) => *errs.entry(format!("{cmd}: {e:#}").chars().take(110).collect()).or_default() += 1,
            Ok(_) => {}
            Err(_) => panic!("Absturz bei Schritt {i}: {cmd} {arg}"),
        }
        if i % 500 == 0 {
            println!("{i}: {} Knoten, {:.1} s", nodes.len(), start.elapsed().as_secs_f32());
        }
        if r.below(400) == 0 {
            // Programm zwischendurch neu starten
            let p = call(x, "project.state", json!({}))["path"].clone();
            call(x, "project.close", json!({}));
            call(x, "project.open", json!({"dir": p}));
        }
    }
    println!("{errs:#?}");
    for _ in 0..3 {
        call(&a, "sync.run", json!({}));
        call(&b, "sync.run", json!({}));
    }
    let (na, nb) = (all(&a), all(&b));
    assert_eq!(na, nb, "gleiche Gliederung");
    // „updated“ ist der Zeitpunkt auf diesem Gerät
    fn clean(v: &mut Value) {
        match v {
            Value::Object(m) => {
                m.remove("updated");
                m.values_mut().for_each(clean);
            }
            Value::Array(l) => l.iter_mut().for_each(clean),
            _ => {}
        }
    }
    let [ba, bb] = [&a, &b].map(|x| {
        let mut v = call(x, "project.state", json!({}))["binder"].take();
        clean(&mut v);
        v
    });
    let mut k = std::collections::BTreeMap::new();
    fn diff(p: String, x: &Value, y: &Value, o: &mut std::collections::BTreeMap<String, (Value, Value)>) {
        match (x, y) {
            (Value::Object(a), Value::Object(b)) => a.keys().chain(b.keys().filter(|k| !a.contains_key(*k))).for_each(|k| diff(format!("{p}.{k}"), &x[k], &y[k], o)),
            (Value::Array(a), Value::Array(b)) if a.len() == b.len() => a.iter().zip(b).enumerate().for_each(|(i, (x, y))| diff(format!("{p}[{i}]"), x, y, o)),
            _ if x != y => drop(o.insert(p, (x.clone(), y.clone()))),
            _ => {}
        }
    }
    diff(String::new(), &ba, &bb, &mut k);
    assert!(k.is_empty(), "{:#?}", k.iter().take(6).collect::<Vec<_>>());
    let mut words = 0;
    for (id, k) in &na {
        if k == "scene" {
            let (x, y) = (call(&a, "scene.node", json!({"id": id})), call(&b, "scene.node", json!({"id": id})));
            assert_eq!(x, y);
            words += x.to_string().len();
        }
    }
    assert_eq!(call(&a, "coll.get", json!({"name": "codex"})), call(&b, "coll.get", json!({"name": "codex"})));
    println!("{} Knoten, {words} Zeichen", na.len());
    // Kein Knoten verloren oder doppelt
    let mut u: Vec<_> = na.iter().map(|x| &x.0).collect();
    u.sort();
    u.dedup();
    assert_eq!(u.len(), na.len());
}
