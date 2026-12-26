//! `suite-dev <port> <cfg-ordner> [dist]`: nur für Entwicklung und Tests, lauscht nur lokal.
use serde_json::{json, Value};
use std::sync::Arc;
use tiny_http::{Header, Response, Server};

fn main() {
    let v: Vec<String> = std::env::args().collect();
    // Testprojekt erzeugen: suite-dev buch <ordner> <wörter>
    if v.get(1).map(|s| s.as_str()) == Some("buch") {
        let mut p = suite_core::Project::create(std::path::Path::new(&v[2]), "Die Mühle am Fluss", "roman", "de").unwrap();
        let r = p.linear(false).unwrap()[0].1["id"].as_str().unwrap().to_string();
        p.import_nodes(Some(&r), suite_core::sample::novel(v[3].parse().unwrap(), 7)).unwrap();
        return;
    }
    // Steckbriefe fremder Bücher als JSON-Zeilen: suite-dev steckbrief <dateien …>
    if v.get(1).map(|s| s.as_str()) == Some("steckbrief") {
        for f in &v[2..] {
            let n = f.rsplit('/').next().unwrap_or("");
            match suite_service::lesen::lesen(n, &std::fs::read(f).unwrap()) {
                Ok(b) => println!("{}", serde_json::json!({"datei": n, "titel": b.titel, "autor": b.autor, "sprache": b.sprache, "genre": b.genre, "kapitel": b.kap.iter().map(|k| (k.t.clone(), k.worte(), k.aus)).collect::<Vec<_>>(), "profil": suite_service::buecher::steckbrief(&b.kap, &b.sprache)})),
                Err(e) => eprintln!("{n}: {e:#}"),
            }
        }
        return;
    }
    // Dokument mit allen Bausteinen als JSON: suite-dev alles <bild-kennung>
    if v.get(1).map(|s| s.as_str()) == Some("alles") {
        println!("{}", serde_json::to_string(&suite_core::sample::everything(v.get(2).map(|s| s.as_str()))).unwrap());
        return;
    }
    let port = v.get(1).cloned().unwrap_or("5199".into());
    let app = Arc::new(suite_service::App::new(std::path::Path::new(v.get(2).map(|s| s.as_str()).unwrap_or("/tmp/suite-cfg"))));
    let dist = v.get(3).cloned().unwrap_or("app/dist".into());
    // Dieselbe Sicherheitsregel wie im echten Fenster, damit Tests dieselben Verbote treffen
    let conf: Value = serde_json::from_str(include_str!("../../../app/src-tauri/tauri.conf.json")).unwrap();
    let csp: Arc<str> = conf["app"]["security"]["csp"].as_str().unwrap().into();
    let s = Arc::new(Server::http(format!("127.0.0.1:{port}")).unwrap());
    let mut t = vec![];
    for _ in 0..4 {
        let (s, app, dist, csp) = (s.clone(), app.clone(), dist.clone(), csp.clone());
        t.push(std::thread::spawn(move || {
            while let Ok(mut q) = s.recv() {
                let url = q.url().split('?').next().unwrap_or("/").to_string();
                let (code, ct, body) = if url == "/api" {
                    let mut b = String::new();
                    q.as_reader().read_to_string(&mut b).ok();
                    let v: Value = serde_json::from_str(&b).unwrap_or(json!({}));
                    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| app.call(v["cmd"].as_str().unwrap_or(""), &v["args"])));
                    match r {
                        Ok(Ok(v)) => (200, "application/json", v.to_string().into_bytes()),
                        Ok(Err(e)) => (400, "application/json", json!({"error": format!("{e:#}")}).to_string().into_bytes()),
                        Err(_) => (500, "application/json", json!({"error": "Absturz im Dienst"}).to_string().into_bytes()),
                    }
                } else {
                    let f = format!("{dist}{}", if url == "/" { "/index.html" } else { &url });
                    let ct = match f.rsplit('.').next().unwrap_or("") { "html" => "text/html; charset=utf-8", "js" | "mjs" => "text/javascript", "css" => "text/css", "svg" => "image/svg+xml", "wasm" => "application/wasm", "json" => "application/json", _ => "application/octet-stream" };
                    match std::fs::read(&f) {
                        Ok(d) if !url.contains("..") => (200, ct, d),
                        _ => (404, "text/plain", b"404".to_vec()),
                    }
                };
                q.respond(Response::from_data(body).with_status_code(code).with_header(Header::from_bytes("Content-Type", ct).unwrap()).with_header(Header::from_bytes("Content-Security-Policy", csp.as_bytes()).unwrap())).ok();
            }
        }));
    }
    for x in t {
        x.join().ok();
    }
}
