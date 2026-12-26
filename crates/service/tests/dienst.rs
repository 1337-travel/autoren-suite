use serde_json::{json, Value};
use std::path::Path;
use suite_service::App;

fn app(d: &Path, n: &str) -> App {
    App::new(&d.join(n))
}
fn call(a: &App, c: &str, v: Value) -> Value {
    a.call(c, &v).unwrap_or_else(|e| panic!("{c}: {e:#}"))
}
fn scenes(a: &App) -> Vec<String> {
    fn go(v: &Value, o: &mut Vec<String>) {
        for n in v.as_array().unwrap() {
            if n["kind"] == "scene" && n["trashed"].is_null() {
                o.push(n["id"].as_str().unwrap().into());
            }
            if n["trashed"].is_null() {
                go(&n["children"], o);
            }
        }
    }
    let mut o = vec![];
    go(&call(a, "project.state", json!({}))["binder"], &mut o);
    o
}
fn text(a: &App, id: &str) -> String {
    let n: suite_core::Node = serde_json::from_value(call(a, "scene.node", json!({"id": id}))).unwrap();
    n.plain()
}
fn set(a: &App, id: &str, ps: &[&str]) {
    let n = suite_core::Node::doc(ps.iter().map(|p| suite_core::Node::para(p)).collect());
    call(a, "scene.set", json!({"id": id, "doc": n}));
}

#[test]
fn ablauf() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let a = app(d, "cfg");
    let s = call(&a, "project.create", json!({"title": "Die Mühle: Teil 1/2", "parent": d, "author": "Ben", "template": [{"kind": "chapter", "title": "Auftakt", "children": [{"kind": "scene", "title": "Eins"}]}]}));
    assert_eq!(s["binder"][0]["children"][0]["title"], "Auftakt");
    assert_eq!(s["binder"][0]["children"].as_array().unwrap().len(), 1);
    let md = d.join("roman.md");
    std::fs::write(&md, "---\nx: 1\n---\n# Teil A\n\n## Der Anfang\n\nEs war *Nacht*. Anna schlief.\n\n***\n\nAm Morgen kam der Müller.\n\n## Das Ende\n\nSchluss.[^1]\n\n[^1]: Notiz.\n").unwrap();
    let p = call(&a, "import.file", json!({"path": md, "preview": true}));
    assert_eq!((p["chapters"].as_i64(), p["scenes"].as_i64()), (Some(2), Some(3)), "{p}");
    call(&a, "import.file", json!({"path": md}));
    let ids = scenes(&a);
    assert_eq!(ids.len(), 3, "leere Startszene ist weg");
    assert_eq!(text(&a, &ids[1]), "Am Morgen kam der Müller.");
    // Word-Rundweg
    let w = d.join("lektorat.docx");
    call(&a, "export.docx", json!({"path": w, "layout": "lektorat"}));
    set(&a, &ids[1], &["Am Morgen kam der Müller zu spät."]);
    assert_eq!(call(&a, "import.file", json!({"path": w}))["word_return"], true);
    let r = call(&a, "import.word_check", json!({"path": w}));
    assert_eq!(r["scenes"], json!([]), "{r}");
    call(&a, "import.word_apply", json!({}));
    assert_eq!(text(&a, &ids[1]), "Am Morgen kam der Müller zu spät.");
    // Ausgaben
    for (c, v) in [("epub", json!({"path": d.join("b.epub"), "opts": {}, "font": "EB Garamond"})), ("pdf", json!({"path": d.join("b.pdf"), "layout": {}})), ("pdf", json!({"path": d.join("s.pdf"), "layout": {}, "mode": "schirm"})), ("docx", json!({"path": d.join("n.docx"), "layout": "normseite"})), ("text", json!({"path": d.join("b2.md"), "format": "md"})), ("text", json!({"path": d.join("b.fountain"), "format": "fountain"})), ("text", json!({"path": d.join("b.fdx"), "format": "fdx"}))] {
        let r = call(&a, &format!("export.{c}"), v.clone());
        assert!(Path::new(v["path"].as_str().unwrap()).exists(), "{c}");
        println!("{c} {r}");
    }
    let r = call(&a, "layout.run", json!({"layout": {}}));
    assert!(r["pages"].as_i64().unwrap() > 2);
    assert!(call(&a, "layout.page", json!({"i": 2})).as_str().unwrap().starts_with("<svg"));
    // Codex, Stil, Kopie, Suche, Undo
    let c = call(&a, "coll.put", json!({"name": "codex", "patch": {"name": "Müller", "kind": "figur"}}));
    let wh = call(&a, "codex.where", json!({}));
    assert_eq!(wh[&ids[1]][c.as_str().unwrap()], 1, "{wh}");
    assert_eq!(call(&a, "search", json!({"q": "Müller"})).as_array().unwrap().len(), 1);
    let k = call(&a, "node.duplicate", json!({"id": ids[1]}));
    let now = scenes(&a);
    assert_eq!(now[2], k.as_str().unwrap());
    assert_eq!(text(&a, &now[2]), text(&a, &ids[1]));
    call(&a, "undo", json!({}));
    call(&a, "undo", json!({}));
    assert_eq!(scenes(&a).len(), 3);
    assert!(call(&a, "style.analyze", json!({"ids": ids}))["metrics"]["words"].as_i64().unwrap() > 5);
    // Exposé, Durchgang, Umzug, Thesaurus
    call(&a, "node.update", json!({"ids": [ids[1]], "patch": {"synopsis": "Der Müller kommt zu spät"}}));
    let r = call(&a, "export.expose", json!({"path": d.join("expose.docx")}));
    assert_eq!(r["missing"], 2, "{r}");
    std::fs::copy(d.join("expose.docx"), "/tmp/expose.docx").ok();
    let mut n = suite_core::Node::doc(vec![suite_core::Node::para("Alt ")]);
    n.content[0].content.push(suite_core::Node::text("neu").mark(suite_core::Mark::new("revision").with("level", 2)));
    let keep = call(&a, "scene.node", json!({"id": ids[2]}));
    call(&a, "scene.set", json!({"id": ids[2], "doc": n}));
    assert_eq!(call(&a, "pass.clear", json!({"level": 1})), json!([]));
    assert_eq!(call(&a, "pass.clear", json!({"level": 2})), json!([ids[2]]));
    assert_eq!(text(&a, &ids[2]), "Alt neu");
    call(&a, "scene.set", json!({"id": ids[2], "doc": keep}));
    let th = d.join("openthesaurus.txt");
    std::fs::write(&th, format!("# x\n{}Haus;Gebäude;Bude (ugs.)\ngehen;laufen;schreiten (geh.)\n", "a;b\n".repeat(600))).unwrap();
    // Mitgeliefert, ohne Einrichten
    let hat = |v: &Value, w: &str| v["groups"].as_array().unwrap().iter().flat_map(|g| g.as_array().unwrap()).any(|x| x.as_str().unwrap().starts_with(w));
    assert!(hat(&call(&a, "thes.look", json!({"word": "Häuser"})), "Heim"));
    assert!(hat(&call(&a, "thes.look", json!({"word": "lief"})), "rennen"));
    assert!(hat(&call(&a, "thes.look", json!({"word": "houses", "lang": "en"})), "home"));
    assert_eq!(call(&a, "thes.look", json!({"word": "maison", "lang": "fr"}))["missing"], true);
    call(&a, "thes.set", json!({"path": th}));
    assert_eq!(call(&a, "thes.look", json!({"word": "Hauses"}))["groups"][0][0], "Gebäude");
    assert_eq!(call(&a, "thes.look", json!({"word": "geht"}))["word"], "gehen");
    let v = call(&a, "project.move", json!({"parent": d.join("neu")}));
    assert_ne!(v["path"], s["path"]);
    assert_eq!(scenes(&a), ids);
    // Sicherung
    let b = call(&a, "backup.now", json!({}));
    assert_eq!(call(&a, "backup.list", json!({})).as_array().unwrap().len(), 1);
    let before = text(&a, &ids[0]);
    let r = call(&a, "backup.restore", json!({"file": b["path"], "parent": d}));
    assert_ne!(r["path"], s["path"]);
    assert_eq!(text(&a, &ids[0]), before);
    assert!(a.call("gibtesnicht", &json!({})).is_err());
}

#[test]
fn abgleich_zwischen_zwei_rechnern() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let (a, b) = (app(d, "a"), app(d, "b"));
    call(&a, "project.create", json!({"title": "Buch", "parent": d.join("A")}));
    let s = scenes(&a)[0].clone();
    set(&a, &s, &["Hallo von A.", "Zweiter Absatz."]);
    let img = call(&a, "media.add", json!({"name": "x.txt", "data": "SGFsbG8="}));
    assert!(a.call("sync.setup", &json!({"dir": d.join("Wolke"), "pass": "kurz"})).is_err());
    let code = call(&a, "sync.setup", json!({"dir": d.join("Wolke"), "pass": "ein altes Passwort"}))["code"].as_str().unwrap().to_string();
    assert!(a.call("sync.setup", &json!({"dir": d.join("Wolke"), "pass": "noch ein Passwort"})).is_err());
    let neu = call(&a, "sync.password", json!({"pass": "ein langes Passwort"}))["code"].as_str().unwrap().to_string();
    assert_ne!(code, neu);
    let dir = std::fs::read_dir(d.join("Wolke")).unwrap().next().unwrap().unwrap().path();
    // Nichts Lesbares im Ordner
    for e in std::fs::read_dir(dir.join("t")).unwrap().flatten() {
        assert!(!String::from_utf8_lossy(&std::fs::read(e.path()).unwrap()).contains("Hallo"));
        assert!(!e.file_name().to_string_lossy().contains(&s));
    }
    assert!(b.call("sync.join", &json!({"dir": dir, "pass": "falsches Passwort", "parent": d.join("B")})).is_err());
    assert!(b.call("sync.join", &json!({"dir": dir, "pass": "ein altes Passwort", "parent": d.join("B")})).is_err());
    let c = app(d, "c");
    call(&c, "sync.join", json!({"dir": dir, "pass": neu.to_lowercase(), "parent": d.join("C"), "title": "Mit Code"}));
    assert_eq!(text(&c, &s), "Hallo von A.\nZweiter Absatz.");
    call(&b, "sync.join", json!({"dir": dir, "pass": "ein langes Passwort", "parent": d.join("B"), "title": "Buch"}));
    assert_eq!(scenes(&b), [s.clone()]);
    assert_eq!(text(&b, &s), "Hallo von A.\nZweiter Absatz.");
    assert_eq!(call(&b, "media.get", json!({"sha": img["sha"]}))["data"], "SGFsbG8=");
    // Beide ändern gleichzeitig, einer löscht nur
    set(&b, &s, &["Hallo von A."]);
    call(&a, "node.create", json!({"parent": null, "kind": "folder", "title": "Neu von A"}));
    for _ in 0..2 {
        call(&a, "sync.run", json!({}));
        call(&b, "sync.run", json!({}));
    }
    assert_eq!(text(&a, &s), "Hallo von A.", "reine Löschung kommt an");
    let dir_a = call(&a, "project.state", json!({}))["path"].clone();
    call(&a, "project.close", json!({}));
    call(&a, "project.open", json!({"dir": dir_a}));
    assert_eq!(text(&a, &s), "Hallo von A.", "auch nach dem Neustart");
    assert_eq!(call(&b, "project.state", json!({}))["binder"][1]["title"], "Neu von A");
    // Ruhe: ohne Änderung wird nichts mehr geschrieben
    assert_eq!(call(&a, "sync.run", json!({}))["sent"], 0);
    let r = call(&b, "sync.run", json!({}));
    assert_eq!(r["sent"], 0, "{r}");
}

#[test]
fn webseite_speichern() {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            let mut b = [0; 4096];
            let n = s.read(&mut b).unwrap();
            let r = String::from_utf8_lossy(&b[..n]).to_string();
            let (ct, body): (&str, Vec<u8>) = if r.starts_with("GET /b.png") { ("image/png", vec![137, 80, 78, 71, 1, 2, 3]) } else if r.contains("/v2/check") { ("application/json", b"{\"matches\":[]}".to_vec()) } else {
                ("text/html; charset=utf-8", format!("<html><head><title>Mühlenkunde</title><script>x()</script></head><body><nav>Menü</nav><article><h1>Mühlenkunde</h1>{}<img src=\"/b.png\" alt=\"Rad\"></article></body></html>", "<p>Das Mühlrad dreht sich seit vielen Jahren im Fluss, und niemand weiß genau, wer es einmal gebaut hat, obwohl alle darüber reden.</p>".repeat(8)).into_bytes())
            };
            s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: {ct}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes()).unwrap();
            s.write_all(&body).unwrap();
        }
    });
    let t = tempfile::tempdir().unwrap();
    let a = app(t.path(), "c");
    call(&a, "project.create", json!({"title": "X", "parent": t.path()}));
    let r = call(&a, "web.clip", json!({"url": format!("http://127.0.0.1:{port}/artikel")}));
    assert_eq!(r["title"], "Mühlenkunde");
    assert!(r["html"].as_str().unwrap().contains("data-sha=\""), "{r}");
    assert!(!r["html"].as_str().unwrap().contains("script"));
    assert_eq!(call(&a, "web.languagetool", json!({"url": format!("http://127.0.0.1:{port}"), "text": "Hallo & so"}))["matches"], json!([]));
}

#[test]
fn reihe() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let a = app(d, "cfg");
    let two = call(&a, "project.create", json!({"title": "Band 2", "parent": d}));
    let s2 = scenes(&a)[0].clone();
    set(&a, &s2, &["Marek kam zurück."]);
    let p2 = two["path"].clone();
    let id = call(&a, "coll.put", json!({"name": "codex", "patch": {"name": "Marek", "kind": "figur", "series": true, "changed": 5, "look": "alt", "x": 7}}));
    let one = call(&a, "project.create", json!({"title": "Band 1", "parent": d}));
    let s1 = scenes(&a)[0].clone();
    set(&a, &s1, &["Marek ging fort."]);
    assert!(a.call("series.add", &json!({"dir": one["path"]})).is_err());
    let l = call(&a, "series.add", json!({"dir": p2}));
    assert_eq!(l.as_array().unwrap().len(), 2);
    call(&a, "series.codex", json!({}));
    let c = call(&a, "coll.get", json!({"name": "codex"}));
    assert_eq!(c[id.as_str().unwrap()]["look"], "alt");
    assert!(c[id.as_str().unwrap()].get("x").is_none());
    call(&a, "coll.put", json!({"name": "codex", "id": id, "patch": {"look": "jung", "changed": 9}}));
    call(&a, "series.codex", json!({}));
    let r = call(&a, "series.refactor", json!({"find": "Marek", "replace": "Milan", "apply": true}));
    assert_eq!((r[0]["count"].as_i64(), r[1]["count"].as_i64()), (Some(1), Some(1)));
    call(&a, "export.epub", json!({"path": d.join("box.epub"), "opts": {}, "boxset": "Beide Bände"}));
    let r = call(&a, "export.pdf", json!({"path": d.join("box.pdf"), "layout": {"printer": "pdf"}, "boxset": "Beide Bände"}));
    assert!(r["report"]["pages"].as_i64().unwrap() > 6);
    call(&a, "project.open", json!({"dir": p2}));
    assert_eq!(text(&a, &s2), "Milan kam zurück.");
    assert_eq!(call(&a, "coll.get", json!({"name": "codex"}))[id.as_str().unwrap()]["look"], "jung");
    assert_eq!(call(&a, "series.list", json!({})).as_array().unwrap().len(), 2, "die Reihe ist auch vom anderen Band aus bekannt");
}

/// Ein zurückgesetzter Ordner oder Server darf nichts löschen, muss auffallen und heilt von selbst.
#[test]
fn abgleich_erkennt_alten_stand() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let (a, b) = (app(d, "a"), app(d, "b"));
    call(&a, "project.create", json!({"title": "Buch", "parent": d.join("A")}));
    let s = scenes(&a)[0].clone();
    set(&a, &s, &["Erster Stand."]);
    call(&a, "sync.setup", json!({"dir": d.join("Wolke"), "pass": "ein langes Passwort"}));
    let dir = std::fs::read_dir(d.join("Wolke")).unwrap().next().unwrap().unwrap().path();
    call(&b, "sync.join", json!({"dir": dir, "pass": "ein langes Passwort", "parent": d.join("B"), "title": "Buch"}));
    let copy = |from: &std::path::Path, to: &std::path::Path| {
        std::fs::remove_dir_all(to).ok();
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap().flatten() {
            std::fs::copy(e.path(), to.join(e.file_name())).unwrap();
        }
    };
    copy(&dir.join("t"), &d.join("alt"));
    set(&a, &s, &["Zweiter Stand, viel weiter."]);
    call(&a, "sync.run", json!({}));
    let r = call(&b, "sync.run", json!({}));
    assert_eq!(r["stale"], 0);
    assert!(text(&b, &s).contains("Zweiter Stand"));
    // Jemand spielt den alten Ordner zurück
    copy(&d.join("alt"), &dir.join("t"));
    let r = call(&b, "sync.run", json!({}));
    assert!(r["stale"].as_u64().unwrap() >= 1, "{r}");
    assert!(text(&b, &s).contains("Zweiter Stand"));
    // Gerät A merkt es ebenfalls und schreibt seine Dateien neu
    assert!(call(&a, "sync.run", json!({}))["stale"].as_u64().unwrap() >= 1);
    call(&b, "sync.run", json!({}));
    call(&a, "sync.run", json!({}));
    assert_eq!(call(&b, "sync.run", json!({}))["stale"], 0);
    assert_eq!(call(&a, "sync.run", json!({}))["stale"], 0);
    assert!(text(&a, &s).contains("Zweiter Stand") && text(&b, &s).contains("Zweiter Stand"));
}
#[test]
fn abgleich_ueber_server() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let (_s, port) = suite_relay::start("127.0.0.1:0", suite_relay::Config { dir: d.join("server"), invite: "sesam".into(), max_file: 5_000_000, max_room: 20_000_000 }).unwrap();
    let url = format!("http://127.0.0.1:{port}");
    let (a, b) = (app(d, "a"), app(d, "b"));
    call(&a, "project.create", json!({"title": "Buch", "parent": d.join("A")}));
    let s = scenes(&a)[0].clone();
    set(&a, &s, &["Geheimer Satz.", "Zweiter Absatz."]);
    let pass = "ein langes Passwort";
    assert!(a.call("sync.setup", &json!({"server": url, "invite": "falsch", "pass": pass})).is_err());
    assert!(a.call("sync.setup", &json!({"server": "http://example.com", "pass": pass})).unwrap_err().to_string().contains("https"));
    let r = call(&a, "sync.setup", json!({"server": url, "invite": "sesam", "pass": pass}));
    let link = r["link"].as_str().unwrap().to_string();
    // Auf dem Server steht nichts Lesbares, auch nicht der Zugangsschlüssel
    let mut n = 0;
    fn walk(p: &std::path::Path, f: &mut dyn FnMut(&std::path::Path)) {
        for e in std::fs::read_dir(p).unwrap().flatten() {
            if e.path().is_dir() { walk(&e.path(), f) } else { f(&e.path()) }
        }
    }
    let secret = link.rsplit('.').next().unwrap().to_string();
    walk(&d.join("server"), &mut |p| {
        n += 1;
        let c = String::from_utf8_lossy(&std::fs::read(p).unwrap()).into_owned();
        assert!(!c.contains("Geheimer") && !c.contains(&secret) && !c.contains(pass));
    });
    assert!(n >= 4);
    let mut wrong = link.clone();
    wrong.pop();
    wrong.push(if link.ends_with('0') { '1' } else { '0' });
    assert!(b.call("sync.join", &json!({"link": wrong, "pass": pass, "parent": d.join("B")})).is_err());
    assert!(b.call("sync.join", &json!({"link": link, "pass": "falsches Passwort", "parent": d.join("B")})).is_err());
    call(&b, "sync.join", json!({"link": link, "pass": pass, "parent": d.join("B"), "title": "Buch"}));
    assert_eq!(text(&b, &s), "Geheimer Satz.\nZweiter Absatz.");
    // Beide schreiben zugleich
    set(&a, &s, &["Geheimer Satz.", "Zweiter Absatz.", "Von A."]);
    set(&b, &s, &["Von B.", "Geheimer Satz.", "Zweiter Absatz."]);
    for _ in 0..2 {
        call(&a, "sync.run", json!({}));
        call(&b, "sync.run", json!({}));
    }
    assert_eq!(text(&a, &s), "Von B.\nGeheimer Satz.\nZweiter Absatz.\nVon A.");
    assert_eq!(text(&a, &s), text(&b, &s));
    // Neues Passwort gilt für das dritte Gerät
    let code = call(&b, "sync.password", json!({"pass": "ein ganz neues Passwort"}))["code"].as_str().unwrap().to_string();
    let c = app(d, "c");
    assert!(c.call("sync.join", &json!({"link": link, "pass": pass, "parent": d.join("C")})).is_err());
    call(&c, "sync.join", json!({"link": link, "pass": code, "parent": d.join("C"), "title": "Drei"}));
    assert_eq!(text(&c, &s), text(&a, &s));
    // Fremde Pfade
    let (room, key) = link.split_once('#').unwrap().1.split_once('.').unwrap();
    for p in ["zugang", "../zugang", "t/../zugang", "t/..%2fzugang", "t/.bin"] {
        assert!(ureq::get(format!("{url}/v1/{room}/{p}")).header("authorization", format!("Bearer {key}")).call().is_err(), "{p}");
    }
    // Durchprobieren wird gebremst, der richtige Schlüssel danach auch
    for _ in 0..25 {
        let _ = ureq::get(format!("{url}/v1/{room}/")).header("authorization", "Bearer x").call();
    }
    assert!(a.call("sync.run", &json!({})).unwrap_err().to_string().contains("Fehlversuche"));
}

#[test]
fn update_nur_mit_signatur() {
    use ed25519_dalek::{Signer, SigningKey};
    use sha2::{Digest, Sha256};
    let k = SigningKey::from_bytes(&[7; 32]);
    let other = SigningKey::from_bytes(&[8; 32]);
    let sign = |k: &SigningKey, v: Value| {
        let t = v.to_string();
        json!({"inhalt": t, "signatur": hex::encode(k.sign(t.as_bytes()).to_bytes())}).to_string().into_bytes()
    };
    let exe = vec![5u8; 300_000];
    let files = std::sync::Arc::new(std::sync::Mutex::new((vec![], exe.clone())));
    let srv = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let base = format!("http://{}", srv.server_addr().to_ip().unwrap());
    let f2 = files.clone();
    std::thread::spawn(move || {
        while let Ok(r) = srv.recv() {
            let g = f2.lock().unwrap();
            let b = if r.url() == "/stand.json" { g.0.clone() } else { g.1.clone() };
            r.respond(tiny_http::Response::from_data(b)).ok();
        }
    });
    let stand = |v: &str, part: u64| json!({"version": v, "anteil": part, "notizen": {"de": "Neu"}, "windows": {"url": format!("{base}/i.exe"), "sha256": hex::encode(Sha256::digest(&exe)), "groesse": exe.len()}});
    let t = tempfile::tempdir().unwrap();
    let a = App::signed_by(&t.path().join("cfg"), &hex::encode(k.verifying_key().to_bytes()));
    call(&a, "app.prefs", json!({"update_adresse": format!("{base}/stand.json")}));
    // Fremde oder nachträglich geänderte Beschreibung
    files.lock().unwrap().0 = sign(&other, stand("99.0.0", 100));
    assert!(a.call("update.check", &json!({})).unwrap_err().to_string().contains("Signatur"));
    files.lock().unwrap().0 = String::from_utf8(sign(&k, stand("99.0.0", 100))).unwrap().replace("99.0.0", "99.0.1").into_bytes();
    assert!(a.call("update.check", &json!({})).is_err());
    // Ältere und gleiche Fassung: nichts
    files.lock().unwrap().0 = sign(&k, stand("0.1.0", 100));
    assert_eq!(call(&a, "update.check", json!({"now": true}))["new"], false);
    // Verteilstufe 0 %: nur auf ausdrückliche Suche
    files.lock().unwrap().0 = sign(&k, stand("99.0.0", 0));
    assert_eq!(call(&a, "update.check", json!({}))["new"], false);
    assert_eq!(call(&a, "update.check", json!({"now": true}))["new"], true);
    // Untergeschobener Installer
    files.lock().unwrap().1 = vec![6; 300_000];
    assert!(a.call("update.load", &json!({})).unwrap_err().to_string().contains("beschädigt"));
    assert!(a.update_ready().is_err());
    files.lock().unwrap().1 = exe.clone();
    call(&a, "update.load", json!({}));
    let p = a.update_ready().unwrap();
    assert_eq!(call(&a, "update.check", json!({"now": true}))["ready"], true);
    // Nach dem Laden auf der Platte verändert: wird nicht gestartet
    std::fs::write(&p, b"boese").unwrap();
    assert!(a.update_ready().is_err());
    // Lizenz
    std::fs::write(t.path().join("l.json"), sign(&k, json!({"art": "lizenz", "name": "Ben", "stufe": "pro"}))).unwrap();
    assert_eq!(call(&a, "license.read", json!({"path": t.path().join("l.json")}))["name"], "Ben");
    assert_eq!(call(&a, "license.status", json!({}))["stufe"], "pro");
    std::fs::write(t.path().join("l.json"), sign(&other, json!({"art": "lizenz", "name": "Ben", "stufe": "pro"}))).unwrap();
    assert!(a.call("license.read", &json!({"path": t.path().join("l.json")})).is_err());
}

#[test]
fn andere_geraete_abmelden() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let (_s, port) = suite_relay::start("127.0.0.1:0", suite_relay::Config { dir: d.join("server"), invite: String::new(), max_file: 5_000_000, max_room: 20_000_000 }).unwrap();
    let pass = "ein langes Passwort";
    for (n, how) in [("ordner", json!({"dir": d.join("Wolke"), "pass": pass})), ("server", json!({"server": format!("http://127.0.0.1:{port}"), "pass": pass}))] {
        let (a, b, c) = (app(d, &format!("a{n}")), app(d, &format!("b{n}")), app(d, &format!("c{n}")));
        call(&a, "project.create", json!({"title": format!("Buch {n}"), "parent": d.join(format!("A{n}"))}));
        let s = scenes(&a)[0].clone();
        set(&a, &s, &["Eins."]);
        let link = call(&a, "sync.setup", how)["link"].clone();
        let at = |x: &App| { let v = call(x, "sync.status", json!({})); if v["link"].is_string() { json!({"link": v["link"]}) } else { json!({"dir": v["dir"]}) } };
        let join = |x: &App, w: Value, to: &str| { let mut w = w; w["pass"] = json!(pass); w["parent"] = json!(d.join(to)); w["title"] = json!("X"); x.call("sync.join", &w) };
        let first = at(&a);
        join(&b, first.clone(), &format!("B{n}")).unwrap();
        assert!(a.call("sync.renew", &json!({"pass": "falsches Passwort"})).is_err());
        call(&a, "sync.run", json!({})); // alter Zustand gilt weiter
        let code = call(&a, "sync.renew", json!({"pass": pass}))["code"].as_str().unwrap().to_string();
        assert!(code.len() > 10);
        set(&a, &s, &["Eins.", "Nur für mich."]);
        call(&a, "sync.run", json!({}));
        // B hat noch seinen alten Text, bekommt aber nichts Neues mehr
        assert!(b.call("sync.run", &json!({})).is_err(), "{n}");
        assert_eq!(text(&b, &s), "Eins.");
        if link.is_string() {
            assert!(join(&c, json!({"link": link}), "Calt").is_err());
        }
        join(&c, at(&a), &format!("C{n}")).unwrap();
        assert_eq!(text(&c, &s), "Eins.\nNur für mich.");
    }
}
#[test]
fn druckdaten_pruefen() {
    use suite_typeset::layout::{rules, set_print_data, spine, Layout};
    let l = Layout { printer: "ingram".into(), paper: "weiss".into(), binding: "paperback".into(), ..Default::default() };
    assert_eq!((rules(&l).ink, rules(&l).max), (240, 1200));
    let k = Layout { printer: "kdp".into(), paper: "creme".into(), binding: "paperback".into(), color: false, ..Default::default() };
    assert!((spine(&k, 300).unwrap() - 19.05).abs() < 0.01);
    assert_eq!(rules(&Layout { width: 215.9, height: 279.4, ..k.clone() }).max, 550);
    assert_eq!(rules(&Layout { width: 209.9, height: 297.0, paper: "weiss".into(), ..k.clone() }).max, 780);
    assert_eq!(rules(&Layout { binding: "hardcover".into(), ..k }).min, 75);
    assert!(!set_print_data("{}") && !set_print_data(r#"{"stand":"2099-01-01","anbieter":{}}"#));
}

#[test]
fn stale_word_preview_preserves_new_edits() {
    let t = tempfile::tempdir().unwrap();
    let a = app(t.path(), "cfg");
    call(&a, "project.create", json!({"title":"Book", "parent":t.path()}));
    let id = scenes(&a)[0].clone();
    set(&a, &id, &["Before"]);
    let path = t.path().join("edit.docx");
    call(&a, "export.docx", json!({"path":path, "layout":"lektorat"}));
    call(&a, "import.word_check", json!({"path":path}));
    set(&a, &id, &["During preview"]);
    assert!(a.call("import.word_apply", &json!({})).is_err());
    assert_eq!(text(&a, &id), "During preview");
}

#[test]
fn standalone_markdown_includes_illustrations() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("project");
    let mut book = suite_core::Project::create(&p, "Art", "roman", "en").unwrap();
    let sha = book.media_add("photo.png", "image/png", b"picture").unwrap();
    let id = book.manuscript(false).unwrap().into_iter().find(|(_,m)| m["kind"]=="scene").unwrap().1["id"].as_str().unwrap().to_string();
    let image = suite_core::Node::new("image").with("src", sha.as_str());
    book.set_scenes("Add art", vec![(id,suite_core::Node::doc(vec![image]))]).unwrap();
    drop(book);
    let a = app(t.path(), "cfg");
    let path = t.path().join("book.md");
    a.publish(&p, "md", &path).unwrap();
    assert!(std::fs::read_to_string(path).unwrap().contains(&format!("media/{sha}")));
    assert_eq!(std::fs::read(t.path().join("media").join(sha)).unwrap(), b"picture");
}

#[test]
fn failed_final_backup_keeps_the_book_open() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let a = app(d, "cfg");
    let blocked = d.join("file");
    std::fs::write(&blocked, b"not a directory").unwrap();
    call(&a, "project.create", json!({"title":"Probe", "parent":d}));
    call(&a, "app.prefs", json!({"backup_dir":blocked}));
    let before = call(&a, "project.state", json!({}));
    let err = a.call("project.close", &json!({})).unwrap_err();
    assert!(err.to_string().starts_with("BACKUP_FAILED: "), "{err}");
    assert_eq!(call(&a, "project.state", json!({}))["path"], before["path"]);
    call(&a, "project.close", json!({"skipBackup":true}));
    assert!(a.call("project.state", &json!({})).is_err());
    assert_eq!(std::fs::read(&blocked).unwrap(), b"not a directory");
}
