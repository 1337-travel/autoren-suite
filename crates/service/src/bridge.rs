//! Annahme von Seiten aus der Browser-Erweiterung. Hört nur auf 127.0.0.1 und nur, wenn es eingeschaltet ist.
use crate::{App, A};
use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};
use std::io::{Cursor, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tiny_http::{Header, Method, Request, Response, Server};

pub const PORT: u16 = 38917;
const MAX: u64 = 30_000_000;

#[derive(Default)]
pub struct Bridge {
    run: Mutex<Option<(Arc<Server>, Arc<AtomicBool>, u16)>>,
    inbox: Arc<Mutex<Vec<Value>>>,
}
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && !a.is_empty() && a.iter().zip(b).fold(0, |x, (a, b)| x | (a ^ b)) == 0
}
fn answer(r: &mut Request, token: &str, port: u16, inbox: &Mutex<Vec<Value>>) -> (u16, Value, String) {
    let head = |k: &str| r.headers().iter().find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(k)).map(|h| h.value.as_str().to_string()).unwrap_or_default();
    let origin = head("origin");
    let no = |s: u16, t: &str| (s, json!({"fehler": t}), String::new());
    // Host prüfen: sonst käme eine Webseite über einen umgebogenen Namen herein
    if head("host") != format!("127.0.0.1:{port}") {
        return no(403, "Nur auf diesem Rechner.");
    }
    if !["chrome-extension://", "moz-extension://"].iter().any(|p| origin.starts_with(p)) {
        return no(403, "Nur die Browser-Erweiterung darf hier etwas ablegen.");
    }
    if *r.method() == Method::Options {
        return (204, Value::Null, origin);
    }
    if !same(head("x-code").as_bytes(), token.as_bytes()) {
        return (401, json!({"fehler": "Der Kopplungscode stimmt nicht."}), origin);
    }
    if *r.method() != Method::Post {
        return (405, json!({"fehler": "Nicht erlaubt."}), origin);
    }
    if r.url() == "/ok" {
        return (200, json!({"ok": true}), origin);
    }
    let mut b = vec![];
    if r.as_reader().take(MAX + 1).read_to_end(&mut b).is_err() || b.len() as u64 > MAX {
        return (413, json!({"fehler": "Die Seite ist zu groß."}), origin);
    }
    let v: Value = serde_json::from_slice(&b).unwrap_or(Value::Null);
    let url = v["url"].as_str().unwrap_or("");
    if !(url.starts_with("https://") || url.starts_with("http://")) || v["html"].as_str().is_none_or(|h| h.is_empty()) {
        return (400, json!({"fehler": "Diese Seite lässt sich nicht speichern."}), origin);
    }
    let mut g = inbox.lock().unwrap_or_else(|e| e.into_inner());
    if g.len() >= 20 {
        return (429, json!({"fehler": "Es warten schon viele Seiten. Bitte ein Projekt öffnen."}), origin);
    }
    g.push(json!({"url": url, "html": v["html"]}));
    (200, json!({"ok": true}), origin)
}
impl Bridge {
    pub fn start(&self, port: u16, token: String) -> Result<u16> {
        let mut g = self.run.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((s, stop, _)) = g.take() {
            stop.store(true, Ordering::SeqCst);
            s.unblock();
        }
        let s = Arc::new(Server::http(("127.0.0.1", port)).map_err(|_| anyhow!("Der Anschluss {port} ist belegt. Läuft das Programm schon einmal?"))?);
        let port = s.server_addr().to_ip().map(|a| a.port()).unwrap_or(port);
        let stop = Arc::new(AtomicBool::new(false));
        let (s2, st, inbox) = (s.clone(), stop.clone(), self.inbox.clone());
        std::thread::spawn(move || {
            while !st.load(Ordering::SeqCst) {
                let Ok(mut r) = s2.recv() else { break };
                let (code, v, origin) = answer(&mut r, &token, port, &inbox);
                let b = if v.is_null() { vec![] } else { v.to_string().into_bytes() };
                let n = b.len();
                let mut x = Response::new(code.into(), vec![], Cursor::new(b), Some(n), None);
                let mut add = |k: &str, v: &str| {
                    if let Ok(h) = Header::from_bytes(k, v) {
                        x.add_header(h);
                    }
                };
                add("Content-Type", "application/json");
                if !origin.is_empty() {
                    add("Access-Control-Allow-Origin", &origin);
                    add("Access-Control-Allow-Headers", "content-type, x-code");
                    add("Access-Control-Allow-Methods", "POST");
                }
                let _ = r.respond(x);
            }
        });
        *g = Some((s, stop, port));
        Ok(port)
    }
    pub fn stop(&self) {
        if let Some((s, stop, _)) = self.run.lock().unwrap_or_else(|e| e.into_inner()).take() {
            stop.store(true, Ordering::SeqCst);
            s.unblock();
        }
    }
}
impl App {
    pub(crate) fn bridge(&self, cmd: &str, a: &A) -> Result<Value> {
        match cmd {
            "on" => {
                let mut b = [0u8; 16];
                getrandom::fill(&mut b).map_err(|e| anyhow!("Kein Zufall verfügbar: {e}"))?;
                let port = self.br.start(a.i("port", PORT as i64) as u16, hex::encode(b))?;
                self.set_prefs(&json!({"bruecke": {"code": hex::encode(b), "port": port}}))?;
                self.bridge("status", a)
            }
            "off" => {
                self.br.stop();
                self.set_prefs(&json!({"bruecke": null}))?;
                Ok(json!({"on": false}))
            }
            // Nach dem Programmstart wieder anschalten, wenn es an war
            "resume" => {
                let p = self.prefs()["bruecke"].clone();
                if let Some(c) = p["code"].as_str() {
                    self.br.start(p["port"].as_u64().unwrap_or(PORT as u64) as u16, c.to_string())?;
                }
                self.bridge("status", a)
            }
            "status" => {
                let on = self.br.run.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|r| r.2);
                Ok(json!({"on": on.is_some(), "port": on, "code": self.prefs()["bruecke"]["code"]}))
            }
            "take" => Ok(json!(std::mem::take(&mut *self.br.inbox.lock().unwrap_or_else(|e| e.into_inner())))),
            _ => bail!("Unbekannter Befehl: bridge.{cmd}"),
        }
    }
}
