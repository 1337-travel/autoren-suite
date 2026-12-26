use rand::{rngs::StdRng, Rng, SeedableRng};
use serde_json::json;
use std::io::{BufRead, BufReader};
use suite_core::{Mark, Node, Project};

fn neu() -> (tempfile::TempDir, Project) {
    let t = tempfile::tempdir().unwrap();
    let p = Project::create(&t.path().join("Buch"), "Testbuch", "novel", "de").unwrap();
    (t, p)
}
fn scenes(p: &Project) -> Vec<String> {
    p.manuscript(false).unwrap().iter().filter(|(_, m)| m["kind"] == "scene").map(|(_, m)| m["id"].as_str().unwrap().to_string()).collect()
}

#[test]
fn speichern_und_oeffnen() {
    let (t, mut p) = neu();
    let s = scenes(&p)[0].clone();
    p.set_scenes("x", vec![(s.clone(), Node::doc(vec![Node::para("Der Müller mahlt."), Node::para("Zweiter Absatz.")]))]).unwrap();
    p.node_update(&[s.clone()], &json!({"title": "Mühle", "synopsis": "Es wird gemahlen", "custom": {"Ort": "Tal"}})).unwrap();
    p.collection_put("codex", "", &json!({"name": "Anna", "kind": "figur"}), false).unwrap();
    drop(p);
    let mut p = Project::open(&t.path().join("Buch")).unwrap();
    assert_eq!(p.scene_node(&s).unwrap().plain(), "Der Müller mahlt.\nZweiter Absatz.");
    assert_eq!(p.manuscript(false).unwrap()[1].1["title"], "Mühle");
    assert_eq!(p.collection("codex").as_object().unwrap().len(), 1);
    assert_eq!(p.search("müll", 10).unwrap().as_array().unwrap().len(), 1);
    assert_eq!(p.search("gemahlen", 10).unwrap().as_array().unwrap().len(), 1);
    assert_eq!(p.total_words().unwrap(), 5);
}

#[test]
fn teilen_zusammenfuehren_undo() {
    let (_t, mut p) = neu();
    let s = scenes(&p)[0].clone();
    let voll = Node::doc(vec![Node::para("A"), Node::para("B"), Node::para("C")]);
    p.set_scenes("x", vec![(s.clone(), voll.clone())]).unwrap();
    let n = p.scene_split(&s, 1, "Teil 2").unwrap();
    assert_eq!(scenes(&p), vec![s.clone(), n.clone()]);
    assert_eq!(p.scene_node(&n).unwrap().plain(), "B\nC");
    p.undo().unwrap();
    assert_eq!(scenes(&p), vec![s.clone()]);
    assert_eq!(p.scene_node(&s).unwrap(), voll);
    p.redo().unwrap();
    assert_eq!(p.scene_node(&s).unwrap().plain(), "A");
    assert_eq!(scenes(&p).len(), 2);
    p.scene_merge(&[s.clone(), n.clone()]).unwrap();
    assert_eq!(p.scene_node(&s).unwrap(), voll);
    assert_eq!(scenes(&p).len(), 1);
    p.undo().unwrap();
    assert_eq!(p.scene_node(&s).unwrap().plain(), "A");
    assert_eq!(scenes(&p).len(), 2);
}

#[test]
fn verschieben() {
    let (_t, mut p) = neu();
    let root = p.binder().unwrap()[0]["id"].as_str().unwrap().to_string();
    let ids: Vec<String> = (0..5).map(|i| p.node_create(Some(&root), None, "scene", &format!("S{i}"), &json!({})).unwrap()).collect();
    let t = |p: &Project| p.binder().unwrap()[0]["children"].as_array().unwrap().iter().map(|c| c["title"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    p.node_move(&[ids[0].clone(), ids[1].clone()], Some(&root), 6).unwrap();
    assert_eq!(t(&p), ["Kapitel 1", "S2", "S3", "S4", "S0", "S1"]);
    p.node_move(&[ids[1].clone()], Some(&root), 0).unwrap();
    assert_eq!(t(&p), ["S1", "Kapitel 1", "S2", "S3", "S4", "S0"]);
    p.undo().unwrap();
    p.undo().unwrap();
    assert_eq!(t(&p), ["Kapitel 1", "S0", "S1", "S2", "S3", "S4"]);
    assert!(p.node_move(&[root.clone()], Some(&ids[0]), 0).is_err());
    assert_eq!(t(&p).len(), 6);
}

#[test]
fn ersetzen_ueber_auszeichnung() {
    let (_t, mut p) = neu();
    let s = scenes(&p)[0].clone();
    let mut a = Node::new("paragraph");
    a.content = vec![Node::text("Da kam An"), Node::text("na her").mark(Mark::new("em")), Node::text("ein. Annas Hund bellte. Anna!")];
    p.set_scenes("x", vec![(s.clone(), Node::doc(vec![a]))]).unwrap();
    let v = p.refactor("Anna", "Berta", false, true, true, true, None, false).unwrap();
    assert_eq!(v["count"], 2);
    let v = p.refactor("Anna", "Berta", false, true, false, true, None, true).unwrap();
    assert_eq!(v["count"], 3);
    assert_eq!(p.scene_node(&s).unwrap().plain(), "Da kam Berta herein. Bertas Hund bellte. Berta!");
    p.undo().unwrap();
    assert_eq!(p.scene_node(&s).unwrap().plain(), "Da kam Anna herein. Annas Hund bellte. Anna!");
    let v = p.refactor(r"(\w+) Hund", "$1 Katze", true, true, false, false, None, true).unwrap();
    assert_eq!(v["count"], 1);
    assert!(p.scene_node(&s).unwrap().plain().contains("Annas Katze"));
}

#[test]
fn sicherung_pruefen_und_zurueckspielen() {
    let (t, mut p) = neu();
    let s = scenes(&p)[0].clone();
    p.set_scenes("x", vec![(s.clone(), Node::doc(vec![Node::para("Wichtig")]))]).unwrap();
    let sha = p.media_add("a.png", "image/png", b"bild").unwrap();
    let z = p.backup(&t.path().join("Backups"), false).unwrap();
    let neu = t.path().join("Zurück");
    suite_core::project::restore_backup(&z, &neu).unwrap();
    let mut q = Project::open(&neu).unwrap();
    assert_eq!(q.scene_node(&s).unwrap().plain(), "Wichtig");
    assert_eq!(q.media_get(&sha).unwrap().2, b"bild");
    std::fs::write(t.path().join("kaputt.zip"), b"nix").unwrap();
    assert!(suite_core::project::restore_backup(&t.path().join("kaputt.zip"), &t.path().join("Q")).is_err());
}

#[test]
fn papierkorb_und_waisen() {
    let (t, mut p) = neu();
    let s = scenes(&p)[0].clone();
    p.set_scenes("x", vec![(s.clone(), Node::doc(vec![Node::para("Text")]))]).unwrap();
    p.node_trash(&[s.clone()], true).unwrap();
    assert_eq!(p.purge_trash(30).unwrap(), 0);
    assert_eq!(p.purge_trash(0).unwrap(), 1);
    assert!(p.scene_node(&s).unwrap().content.is_empty());
    // Text ohne Knoten wird wiederhergestellt
    let d = suite_core::ydoc::new_doc();
    let u = suite_core::ydoc::set_content(&d, &Node::doc(vec![Node::para("Verlorener Text")]));
    drop(p);
    {
        let c = rusqlite::Connection::open(t.path().join("Buch/projekt.db")).unwrap();
        c.execute("INSERT INTO scene_updates(scene,data,ts) VALUES('waise',?1,1)", [u]).unwrap();
    }
    let mut p = Project::open(&t.path().join("Buch")).unwrap();
    assert_eq!(p.scene_node("waise").unwrap().plain(), "Verlorener Text");
    assert!(p.linear(false).unwrap().iter().any(|(_, m)| m["title"] == "Wiederhergestellte Szenen"));
}

#[test]
fn neuere_version_nur_lesbar() {
    let (t, p) = neu();
    p.set_meta("format", "99").unwrap();
    let s = scenes(&p)[0].clone();
    drop(p);
    let mut p = Project::open(&t.path().join("Buch")).unwrap();
    assert!(p.read_only);
    assert!(p.set_scenes("x", vec![(s, Node::doc(vec![Node::para("x")]))]).is_err());
}

/// Spike D: Prozess mitten im Schreiben beenden. Alles Bestätigte muss noch da sein.
#[test]
fn absturz() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("Buch");
    let exe = std::env::current_exe().unwrap().ancestors()
        .map(|dir| dir.join("examples/absturz").with_extension(std::env::consts::EXE_EXTENSION))
        .find(|path| path.is_file())
        .expect("Build the absturz example before running the crash test");
    let mut last = 0usize;
    for round in 0..8 {
        let mut c = std::process::Command::new(&exe).arg(&dir).stdout(std::process::Stdio::piped()).spawn().unwrap();
        let mut r = BufReader::new(c.stdout.take().unwrap());
        let mut l = String::new();
        let goal = 37 + round * 29;
        for _ in 0..goal {
            l.clear();
            r.read_line(&mut l).unwrap();
        }
        c.kill().unwrap();
        c.wait().unwrap();
        while { let mut x = String::new(); let n = r.read_line(&mut x).unwrap(); if n > 0 && x.ends_with('\n') { l = x; } n > 0 } {}
        let ack: usize = l.trim().parse().unwrap();
        assert!(ack > last);
        let mut p = Project::open(&dir).unwrap();
        let s = scenes(&p)[0].clone();
        let n = p.scene_node(&s).unwrap().content.len();
        assert!(n >= ack, "Runde {round}: bestätigt {ack}, vorhanden {n}");
        last = n;
    }
}

/// Zwei Geräte arbeiten offline weiter und gleichen sich dann ab.
#[test]
fn zwei_geraete_konvergieren() {
    for seed in 0..6u64 {
        let mut r = StdRng::seed_from_u64(seed);
        let (t, mut a) = neu();
        let z = a.backup(&t.path().join("b"), true).unwrap();
        suite_core::project::restore_backup(&z, &t.path().join("B")).unwrap();
        let mut b = Project::open(&t.path().join("B")).unwrap();
        for _runde in 0..4 {
            for p in [&mut a, &mut b] {
                for _ in 0..40 {
                    aktion(p, &mut r);
                }
            }
            sync(&mut a, &mut b);
            sync(&mut b, &mut a);
            sync(&mut a, &mut b);
            let strip = |p: &Project| {
                let mut v = p.binder().unwrap();
                fn go(v: &mut serde_json::Value) {
                    for n in v.as_array_mut().unwrap() {
                        n.as_object_mut().unwrap().remove("updated");
                        go(&mut n["children"]);
                    }
                }
                go(&mut v);
                v
            };
            assert_eq!(strip(&a), strip(&b), "Struktur, Seed {seed}");
            for id in a.scene_ids() {
                assert_eq!(a.scene_node(&id).unwrap(), b.scene_node(&id).unwrap(), "Szene {id}, Seed {seed}");
            }
            assert_eq!(a.collection("codex"), b.collection("codex"));
        }
    }
}
fn sync(from: &mut Project, to: &mut Project) {
    let s = from.structure_export().unwrap();
    let v: Vec<_> = from.scene_ids().into_iter().map(|i| { let d = from.scene_state(&i, None).unwrap(); (i, d) }).collect();
    to.merge_remote(&s, &v).unwrap();
}
fn aktion(p: &mut Project, r: &mut StdRng) {
    let all: Vec<_> = p.linear(false).unwrap();
    let pick = |r: &mut StdRng| all[r.gen_range(0..all.len())].1["id"].as_str().unwrap().to_string();
    let sc: Vec<String> = all.iter().filter(|(_, m)| m["kind"] == "scene").map(|(_, m)| m["id"].as_str().unwrap().into()).collect();
    match r.gen_range(0..10) {
        0 => { let x = pick(r); p.node_create(Some(&x), None, "scene", "Neu", &json!({})).unwrap(); }
        1 => { let (x, y) = (pick(r), pick(r)); let _ = p.node_move(&[x], Some(&y), 0); }
        2 if sc.len() > 3 => { let x = sc[r.gen_range(0..sc.len())].clone(); p.node_trash(&[x], true).unwrap(); }
        3 if !sc.is_empty() => { let x = sc[r.gen_range(0..sc.len())].clone(); let n = p.scene_node(&x).unwrap().content.len(); if n > 1 { p.scene_split(&x, r.gen_range(1..n), "Teil").unwrap(); } }
        4 if sc.len() > 4 => { let i = r.gen_range(0..sc.len() - 1); p.scene_merge(&[sc[i].clone(), sc[i + 1].clone()]).unwrap(); }
        5 => { p.undo().unwrap(); }
        6 => { let x = pick(r); p.node_update(&[x], &json!({"title": format!("T{}", r.gen_range(0..99))})).unwrap(); }
        7 => { let k = format!("e{}", r.gen_range(0..5)); p.collection_put("codex", &k, &json!({"name": format!("N{}", r.gen_range(0..99)), format!("f{}", r.gen_range(0..3)): 1}), false).unwrap(); }
        _ if !sc.is_empty() => {
            let x = sc[r.gen_range(0..sc.len())].clone();
            let mut n = p.scene_node(&x).unwrap();
            let at = r.gen_range(0..=n.content.len());
            if r.gen_bool(0.3) && at < n.content.len() { n.content.remove(at); } else { n.content.insert(at, Node::para(&format!("Absatz {}", r.gen::<u16>()))); }
            p.set_scenes("tippen", vec![(x, n)]).unwrap();
        }
        _ => {}
    }
}

#[test]
fn fehler_mitten_in_der_aktion_und_undo_ohne_waisen() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path().join("P");
    let mut p = Project::create(&d, "X", "roman", "de").unwrap();
    let root = p.manuscript(false).unwrap()[0].1["id"].as_str().unwrap().to_string();
    let a = p.node_create(Some(&root), None, "scene", "A", &json!({})).unwrap();
    let before = p.binder().unwrap().to_string();
    // zweiter Eintrag fehlt: der erste darf nicht halb verschoben bleiben
    assert!(p.node_move(&[a.clone(), "gibtsnicht".into()], None, 0).is_err());
    assert_eq!(p.binder().unwrap().to_string(), before);
    let ids = p.import_nodes(Some(&root), vec![(None, "scene".into(), "Neu".into(), json!({}), Some(Node::para("Text")).map(|n| Node::doc(vec![n])))]).unwrap();
    p.undo().unwrap();
    drop(p);
    let mut p = Project::open(&d).unwrap();
    assert!(!p.scene_ids().contains(&ids[0]));
    assert_eq!(p.binder().unwrap().as_array().unwrap().len(), 1, "kein Ordner mit wiederhergestellten Szenen");
    assert!(p.scene_node(&a).is_ok());
}

#[test]
fn required_media_must_be_present() {
    let (_t, mut p) = neu();
    let id = scenes(&p)[0].clone();
    let sha = "a".repeat(64);
    p.set_scenes("image", vec![(id, Node::doc(vec![Node::new("image").with("src", sha.as_str())]))]).unwrap();
    let mut b = suite_core::book::Book::compile(&mut p, None, true).unwrap();
    assert!(b.require_images().is_err());
    b.media.insert(sha, ("image/png".into(), vec![1]));
    b.require_images().unwrap();
}

#[test]
fn incomplete_backups_are_never_promoted() {
    let (t, mut p) = neu();
    let dst = t.path().join("backups");
    let sha = p.media_add("page.png", "image/png", b"page").unwrap();
    std::fs::write(p.media_path(&sha), b"fake").unwrap();
    assert!(p.backup(&dst, false).is_err());
    std::fs::remove_file(p.media_path(&sha)).unwrap();
    assert!(p.backup(&dst, false).is_err());
    assert_eq!(std::fs::read_dir(dst).unwrap().count(), 0);
}

#[test]
fn publication_omits_blank_drafts_but_keeps_art() {
    let (_t, mut p) = neu();
    let mut b = suite_core::book::Book::compile(&mut p, None, true).unwrap();
    let mut art = b.units.iter().find(|u| u.kind == "scene").unwrap().clone();
    art.node = Node::doc(vec![Node::new("image")]);
    b.units.push(art);
    b.omit_blank_scenes();
    assert_eq!(b.units.iter().filter(|u| u.kind == "scene").count(), 1);
}
