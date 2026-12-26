//! Gemeinsam arbeiten: Einladung, Rollen, Anwesenheit, Vorschläge nach Person.
use base64::Engine;
use serde_json::{json, Value};
use suite_core::{Mark, Node};
use suite_service::App;

fn app(t: &tempfile::TempDir, n: &str) -> App {
    App::new(&t.path().join(n))
}
fn call(a: &App, c: &str, v: Value) -> Value {
    a.call(c, &v).unwrap_or_else(|e| panic!("{c}: {e:#}"))
}
/// Änderung so schicken, wie der Editor es tut: als Yjs-Update gegen den jetzigen Stand
fn type_in(a: &App, id: &str, n: &Node) -> anyhow::Result<Value> {
    let b64 = base64::engine::general_purpose::STANDARD;
    let st = b64.decode(call(a, "scene.state", json!({"id": id})).as_str().unwrap()).unwrap();
    let d = suite_core::ydoc::new_doc();
    suite_core::ydoc::apply(&d, &st).unwrap();
    let u = suite_core::ydoc::set_content(&d, n);
    a.call("scene.update", &json!({"id": id, "data": b64.encode(u)}))
}
fn node(a: &App, id: &str) -> Node {
    serde_json::from_value(call(a, "scene.node", json!({"id": id}))).unwrap()
}
#[test]
fn lektorat_und_kommentare() {
    let t = tempfile::tempdir().unwrap();
    let anna = app(&t, "anna");
    call(&anna, "app.prefs", json!({"author": "Anna"}));
    let p = call(&anna, "project.create", json!({"title": "Fluss", "parent": t.path().join("a"), "kind": "roman", "lang": "de"}));
    fn scene(v: &Value) -> Option<String> {
        if v["kind"] == "scene" { return v["id"].as_str().map(String::from); }
        v["children"].as_array()?.iter().find_map(scene)
    }
    let id = p["binder"].as_array().unwrap().iter().find_map(scene).unwrap();
    type_in(&anna, &id, &Node::doc(vec![Node::para("Der Fluss stieg über Nacht."), Node::para("Anna zählte die Stufen.")])).unwrap();
    std::fs::create_dir_all(t.path().join("wolke")).unwrap();
    call(&anna, "sync.setup", json!({"dir": t.path().join("wolke"), "pass": "ein langes Passwort"}));
    let i = call(&anna, "sync.invite", json!({"name": "Lena", "role": "lektorat"}));
    let k = call(&anna, "sync.invite", json!({"name": "Karl", "role": "kommentar"}));
    let c = call(&anna, "sync.invite", json!({"name": "Cem", "role": "coautor"}));
    let folder = t.path().join("wolke").join(i["dir"].as_str().unwrap());
    assert_eq!(call(&anna, "sync.people", json!({})).as_array().unwrap().len(), 3);
    let join = |n: &str, code: &Value| {
        let a = app(&t, n);
        let r = call(&a, "sync.join", json!({"dir": folder, "pass": code["code"], "parent": t.path().join(format!("{n}-p")), "title": "Fluss"}));
        (a, r)
    };
    let (lena, r) = join("lena", &i);
    assert_eq!((r["role"].as_str(), r["person"].as_str()), (Some("lektorat"), Some("Lena")));
    // Direkt ändern geht nicht, vorschlagen schon
    assert!(type_in(&lena, &id, &Node::doc(vec![Node::para("Der Bach stieg über Nacht."), Node::para("Anna zählte die Stufen.")])).unwrap_err().to_string().contains("Rolle"));
    assert!(lena.call("node.create", &json!({"kind": "scene", "title": "x"})).is_err());
    assert!(lena.call("coll.put", &json!({"name": "settings", "id": "project", "patch": {"title": "Meins"}})).is_err());
    let m = |k: &str, i: &str| { let mut m = Mark::new(k); for (a, b) in [("id", i), ("author", "Lena"), ("date", "2026-12-24T00:00:00Z")] { m.attrs.insert(a.into(), json!(b)); } m };
    let v = Node::doc(vec![Node::new("paragraph").children(vec![Node::text("Der "), Node::text("Fluss").mark(m("del", "1")), Node::text("Strom").mark(m("ins", "2")), Node::text(" stieg über Nacht.")]), Node::para("Anna zählte die Stufen.")]);
    type_in(&lena, &id, &v).unwrap();
    call(&lena, "coll.put", json!({"name": "comments", "id": "k1", "patch": {"author": "Lena", "text": "Stärker?", "scene": id}}));
    call(&lena, "sync.run", json!({"scene": id}));
    // Karl darf nur kommentieren
    let (karl, _) = join("karl", &k);
    assert!(type_in(&karl, &id, &v).is_ok(), "gleicher Text ist erlaubt");
    let mut w = v.clone();
    w.content.push(Node::new("paragraph").children(vec![Node::text("Neu").mark(m("ins", "9"))]));
    assert!(type_in(&karl, &id, &w).is_err());
    // Anna sieht Vorschläge, Kommentar und wer da ist
    let r = call(&anna, "sync.run", json!({"scene": id}));
    assert_eq!(r["present"][0]["name"], "Lena");
    assert_eq!(r["present"][0]["scene"], json!(id));
    assert_eq!(r["waiting"], 0);
    assert_eq!(call(&anna, "project.state", json!({}))["comments"]["k1"]["text"], "Stärker?");
    let by = call(&anna, "scene.authors", json!({}));
    assert_eq!((by[0]["name"].as_str(), by[0]["count"].as_u64()), (Some("Lena"), Some(2)));
    // Der Co-Autor schreibt frei und nimmt Lenas Vorschläge an
    let (cem, r) = join("cem", &c);
    assert_eq!(r["role"], "coautor");
    call(&cem, "scene.resolve", json!({"ids": [id], "accept": true, "author": "Lena"}));
    assert_eq!(node(&cem, &id).content[0].plain(), "Der Strom stieg über Nacht.");
    call(&cem, "sync.run", json!({"scene": Value::Null}));
    call(&anna, "sync.run", json!({"scene": id}));
    assert_eq!(node(&anna, &id).content[0].plain(), "Der Strom stieg über Nacht.");
    // Einladung zurückziehen: Der Code öffnet nichts mehr
    let who = call(&anna, "sync.people", json!({}));
    let karl_id = who.as_array().unwrap().iter().find(|x| x["name"] == "Karl").unwrap()["id"].clone();
    assert_eq!(call(&anna, "sync.uninvite", json!({"id": karl_id})).as_array().unwrap().len(), 2);
    assert!(app(&t, "karl2").call("sync.join", &json!({"dir": folder, "pass": k["code"], "parent": t.path().join("k2"), "title": "F"})).is_err());
    // Neues Passwort lässt Einladungen gelten
    call(&anna, "sync.password", json!({"pass": "noch ein Passwort"}));
    assert!(app(&t, "lena2").call("sync.join", &json!({"dir": folder, "pass": i["code"], "parent": t.path().join("l2"), "title": "F"})).is_ok());
}
