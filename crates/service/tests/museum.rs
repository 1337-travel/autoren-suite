//! Projektdateien früherer Fassungen müssen sich immer öffnen lassen. Neue Fassung mit
//! `MUSEUM_NEU=1 cargo test -p suite-service --test museum` anlegen, wenn sich das Format ändert. Alte nie löschen.
use serde_json::{json, Value};
use suite_service::App;

fn call(a: &App, c: &str, v: Value) -> Value {
    a.call(c, &v).unwrap_or_else(|e| panic!("{c}: {e:#}"))
}
const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/museum");

#[test]
fn alte_projekte_oeffnen() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    if std::env::var("MUSEUM_NEU").is_ok() {
        let a = App::new(&d.join("neu"));
        call(&a, "project.create", json!({"title": "Museum", "parent": d.join("P"), "author": "Ben", "template": [{"kind": "part", "title": "Teil", "children": [{"kind": "chapter", "title": "Kapitel", "children": [{"kind": "scene", "title": "Alles"}, {"kind": "scene", "title": "Zwei"}]}]}]}));
        let s = |v: &Value| v["binder"][0]["children"][0]["children"][0]["children"].clone();
        let l = s(&call(&a, "project.state", json!({})));
        let (one, two) = (l[0]["id"].as_str().unwrap().to_string(), l[1]["id"].as_str().unwrap().to_string());
        let img = call(&a, "media.add", json!({"name": "x.png", "mime": "image/png", "data": "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=="}))["sha"].as_str().unwrap().to_string();
        call(&a, "scene.set", json!({"id": one, "doc": suite_core::sample::everything(Some(&img))}));
        call(&a, "scene.set", json!({"id": two, "doc": suite_core::Node::doc(vec![suite_core::Node::para("Erster Stand.")])}));
        call(&a, "snap.create", json!({"scene": two, "name": "Erster"}));
        call(&a, "scene.set", json!({"id": two, "doc": suite_core::Node::doc(vec![suite_core::Node::para("Zweiter Stand.")])}));
        call(&a, "node.update", json!({"ids": [two], "patch": {"synopsis": "Kurz.", "tension": 7, "date": "2026-01-02", "keywords": ["a", "b"]}}));
        for (n, i, p) in [("codex", "f1", json!({"name": "Anna", "kind": "figur"})), ("comments", "k1", json!({"author": "Ben", "text": "Hm"})), ("sources", "q1", json!({"key": "kant", "title": "Kritik"}))] {
            call(&a, "coll.put", json!({"name": n, "id": i, "patch": p}));
        }
        let b = call(&a, "backup.now", json!({}));
        std::fs::copy(b["path"].as_str().unwrap(), format!("{DIR}/{}.zip", env!("CARGO_PKG_VERSION"))).unwrap();
    }
    let mut n = 0;
    for f in std::fs::read_dir(DIR).unwrap().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|x| x == "zip")) {
        let a = App::new(&d.join(format!("cfg{n}")));
        let v = call(&a, "backup.restore", json!({"file": f, "parent": d.join(format!("Z{n}"))}));
        let l = v["binder"][0]["children"][0]["children"][0]["children"].clone();
        let node = |i: usize| -> suite_core::Node { serde_json::from_value(call(&a, "scene.node", json!({"id": l[i]["id"]}))).unwrap() };
        assert_eq!(node(0).plain(), suite_core::sample::everything(Some("x")).plain(), "{f:?}");
        assert_eq!((node(1).plain().as_str(), l[1]["tension"].clone(), l[1]["synopsis"].clone()), ("Zweiter Stand.", json!(7), json!("Kurz.")));
        let s = call(&a, "snap.list", json!({"scene": l[1]["id"]}));
        assert!(s.to_string().contains("Erster"), "{s}");
        assert_eq!(call(&a, "coll.get", json!({"name": "codex"}))["f1"]["name"], "Anna");
        // Weiterarbeiten geht
        call(&a, "scene.set", json!({"id": l[1]["id"], "doc": suite_core::Node::doc(vec![suite_core::Node::para("Dritter Stand.")])}));
        assert_eq!(node(1).plain(), "Dritter Stand.");
        n += 1;
    }
    assert!(n > 0);
}
