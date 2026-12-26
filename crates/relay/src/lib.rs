//! Ablage für verschlüsselte Abgleich-Pakete.
//!
//! Der Server kennt weder Passwort noch Projektschlüssel. Er sieht: Raumkennung, Dateinamen (Prüfsummen), Größen, Zeiten, IP-Adressen.
//!
//! `POST /v1/raum` legt einen Raum an (Kopf `x-einladung`, falls verlangt) und liefert `{raum, schluessel}`.
//! `GET /v1/<raum>/` listet, `GET|PUT /v1/<raum>/<pfad>` liest und schreibt. Zugang über `Authorization: Bearer <schluessel>`.
use anyhow::{anyhow, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tiny_http::{Header, Method, Request, Response, Server};

#[derive(Clone)]
pub struct Config {
    pub dir: PathBuf,
    /// Leer: jeder darf einen Raum anlegen
    pub invite: String,
    pub max_file: u64,
    pub max_room: u64,
}
struct State {
    cfg: Config,
    /// Fehlversuche je Absender: gegen Durchprobieren
    bad: Mutex<HashMap<String, (u32, Instant)>>,
    write: Mutex<()>,
}
type Out = (u16, &'static str, Vec<u8>);
fn js(s: u16, v: Value) -> Out {
    (s, "application/json", v.to_string().into_bytes())
}
fn err(s: u16, t: &str) -> Out {
    js(s, json!({"fehler": t}))
}
fn rnd(n: usize) -> Result<String> {
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).map_err(|e| anyhow!("{e}"))?;
    Ok(hex::encode(b))
}
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |x, (a, b)| x | (a ^ b)) == 0
}
/// Nur die Namen, die der Abgleich benutzt. Alles andere, auch „..“, wird abgelehnt.
pub fn path_ok(p: &str) -> bool {
    let name = |s: &str| s.len() <= 120 && s.ends_with(".bin") && !s.starts_with('.') && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'.' || c == b'-') && !s.contains("..");
    p == "abgleich.json" || p == "projekt.bin" || p.strip_prefix("t/").or(p.strip_prefix("m/")).is_some_and(name)
}
fn list(d: &Path) -> Vec<(String, u64, String)> {
    let mut o = vec![];
    for (pre, sub) in [("", d.to_path_buf()), ("t/", d.join("t")), ("m/", d.join("m"))] {
        for e in std::fs::read_dir(sub).into_iter().flatten().flatten() {
            let n = format!("{pre}{}", e.file_name().to_string_lossy());
            if let (true, Ok(m)) = (path_ok(&n), e.metadata()) {
                let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0);
                o.push((n, m.len(), format!("{:x}-{t:x}", m.len())));
            }
        }
    }
    o.sort();
    o
}
fn hexy(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|c| c.is_ascii_hexdigit())
}
impl State {
    /// Leseproben. Lesen und Antworten braucht nur die (nicht erratbare) Kennung, alles andere den Schlüssel der Autorin.
    fn readers(&self, r: &mut Request, rest: &str, invite: &str, auth: &str, fail: &dyn Fn(u16, &str) -> Out) -> Result<Out> {
        let root = self.cfg.dir.join("leser");
        if rest.is_empty() {
            if *r.method() != Method::Post {
                return Ok(err(405, "Nicht erlaubt."));
            }
            if !self.cfg.invite.is_empty() && !same(invite.as_bytes(), self.cfg.invite.as_bytes()) {
                return Ok(fail(403, "Der Einladungscode stimmt nicht."));
            }
            let (id, key) = (rnd(16)?, rnd(32)?);
            std::fs::create_dir_all(root.join(&id).join("a"))?;
            std::fs::write(root.join(&id).join("zugang"), hex::encode(Sha256::digest(key.as_bytes())))?;
            return Ok(js(200, json!({"leser": id, "schluessel": key})));
        }
        let (id, what) = rest.strip_prefix('/').map(|x| x.split_once('/').unwrap_or((x, ""))).unwrap_or(("", ""));
        let d = root.join(id);
        if !hexy(id) || !d.join("zugang").exists() {
            return Ok(fail(404, "Diese Leseprobe gibt es nicht mehr."));
        }
        let owner = std::fs::read(d.join("zugang")).is_ok_and(|k| same(&k, hex::encode(Sha256::digest(auth.strip_prefix("Bearer ").unwrap_or("").as_bytes())).as_bytes()));
        let read = |r: &mut Request, max: u64| -> Result<Option<Vec<u8>>> {
            let mut b = vec![];
            r.as_reader().take(max + 1).read_to_end(&mut b)?;
            Ok((b.len() as u64 <= max).then_some(b))
        };
        let save = |p: &Path, b: &[u8]| -> Result<()> {
            let t = p.with_extension("neu");
            std::fs::write(&t, b)?;
            Ok(std::fs::rename(&t, p)?)
        };
        match (r.method().clone(), what) {
            (Method::Get, "buch") => Ok(std::fs::read(d.join("buch")).map(|b| (200, "application/octet-stream", b)).unwrap_or_else(|_| err(404, "Nicht gefunden."))),
            (Method::Post, "antwort") => {
                let Some(b) = read(r, 2_000_000)? else { return Ok(err(413, "Datei ist zu groß.")) };
                let _g = self.write.lock().unwrap_or_else(|e| e.into_inner());
                // Grenze gegen Zumüllen: der Link kann weitergegeben worden sein
                if std::fs::read_dir(d.join("a"))?.count() >= 500 {
                    return Ok(err(507, "Hier sind schon sehr viele Rückmeldungen."));
                }
                save(&d.join("a").join(rnd(16)?), &b)?;
                Ok(js(200, json!({"ok": true})))
            }
            _ if !owner => Ok(fail(403, "Kein Zugang zu dieser Leseprobe.")),
            (Method::Put, "buch") => {
                let Some(b) = read(r, self.cfg.max_file)? else { return Ok(err(413, "Datei ist zu groß.")) };
                save(&d.join("buch"), &b)?;
                Ok(js(200, json!({"ok": true})))
            }
            (Method::Get, "antworten") => {
                let mut v: Vec<(std::time::SystemTime, String)> = std::fs::read_dir(d.join("a"))?.flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.file_name().to_string_lossy().into_owned()))).filter(|x| hexy(&x.1)).collect();
                v.sort();
                Ok(js(200, json!(v.into_iter().map(|x| x.1).collect::<Vec<_>>())))
            }
            (Method::Get, w) if w.strip_prefix("antwort/").is_some_and(hexy) => Ok(std::fs::read(d.join("a").join(&w[8..])).map(|b| (200, "application/octet-stream", b)).unwrap_or_else(|_| err(404, "Nicht gefunden."))),
            (Method::Delete, "") => {
                std::fs::remove_dir_all(&d)?;
                Ok(js(200, json!({"ok": true})))
            }
            _ => Ok(err(405, "Nicht erlaubt.")),
        }
    }
    fn handle(&self, r: &mut Request) -> Result<Out> {
        let head = |r: &Request, k: &str| r.headers().iter().find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(k)).map(|h| h.value.as_str().to_string()).unwrap_or_default();
        // Hinter einem Reverse-Proxy steht der echte Absender im Kopf; nur dem eigenen Rechner glauben
        let peer = r.remote_addr().map(|a| a.ip()).filter(|i| !i.is_loopback()).map(|i| i.to_string()).unwrap_or_else(|| head(r, "x-forwarded-for").rsplit(',').next().unwrap_or("").trim().to_string());
        {
            let mut b = self.bad.lock().unwrap_or_else(|e| e.into_inner());
            b.retain(|_, v| v.1.elapsed() < Duration::from_secs(600));
            if b.get(&peer).is_some_and(|v| v.0 >= 20) {
                return Ok(err(429, "Zu viele Fehlversuche. Bitte später noch einmal."));
            }
        }
        let fail = |s: u16, t: &str| {
            self.bad.lock().unwrap_or_else(|e| e.into_inner()).entry(peer.clone()).or_insert((0, Instant::now())).0 += 1;
            err(s, t)
        };
        let url = r.url().split('?').next().unwrap_or("").to_string();
        if url == "/v1/ok" {
            return Ok(js(200, json!({"dienst": "autoren-suite-abgleich", "version": 1})));
        }
        if url == "/v1/raum" && *r.method() == Method::Post {
            if !self.cfg.invite.is_empty() && !same(head(r, "x-einladung").as_bytes(), self.cfg.invite.as_bytes()) {
                return Ok(fail(403, "Der Einladungscode stimmt nicht."));
            }
            let (id, key) = (rnd(16)?, rnd(32)?);
            let d = self.cfg.dir.join(&id);
            std::fs::create_dir_all(d.join("t"))?;
            std::fs::create_dir_all(d.join("m"))?;
            std::fs::write(d.join("zugang"), hex::encode(Sha256::digest(key.as_bytes())))?;
            return Ok(js(200, json!({"raum": id, "schluessel": key})));
        }
        if let Some(id) = url.strip_prefix("/l/") {
            // Immer dieselbe Seite: ob es die Leseprobe gibt, zeigt erst der Abruf
            return Ok(if hexy(id) { (200, "text/html; charset=utf-8", include_bytes!("portal.html").to_vec()) } else { err(404, "Nicht gefunden.") });
        }
        if let Some(rest) = url.strip_prefix("/v1/leser") {
            return self.readers(r, rest, &head(r, "x-einladung"), &head(r, "authorization"), &fail);
        }
        let Some((id, path)) = url.strip_prefix("/v1/").and_then(|x| x.split_once('/')) else { return Ok(err(404, "Nicht gefunden.")) };
        if id.len() != 32 || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Ok(fail(404, "Nicht gefunden."));
        }
        let d = self.cfg.dir.join(id);
        let auth = head(r, "authorization");
        let given = hex::encode(Sha256::digest(auth.strip_prefix("Bearer ").unwrap_or("").as_bytes()));
        // Falscher Raum und falscher Schlüssel antworten gleich
        if !std::fs::read(d.join("zugang")).is_ok_and(|k| same(&k, given.as_bytes())) {
            return Ok(fail(403, "Kein Zugang zu diesem Abgleich."));
        }
        if path.is_empty() && *r.method() == Method::Delete {
            let _g = self.write.lock().unwrap_or_else(|e| e.into_inner());
            std::fs::remove_dir_all(&d)?;
            return Ok(js(200, json!({"ok": true})));
        }
        if path.is_empty() && *r.method() == Method::Get {
            return Ok(js(200, json!(list(&d))));
        }
        if !path_ok(path) {
            return Ok(err(400, "Unzulässiger Name."));
        }
        let f = d.join(path);
        match r.method() {
            Method::Get => match std::fs::read(&f) {
                Ok(b) => Ok((200, "application/octet-stream", b)),
                Err(_) => Ok(err(404, "Nicht gefunden.")),
            },
            Method::Put => {
                let mut b = vec![];
                r.as_reader().take(self.cfg.max_file + 1).read_to_end(&mut b)?;
                if b.len() as u64 > self.cfg.max_file {
                    return Ok(err(413, "Datei ist zu groß."));
                }
                let _g = self.write.lock().unwrap_or_else(|e| e.into_inner());
                let l = list(&d);
                let old = l.iter().find(|x| x.0 == path).map(|x| x.1).unwrap_or(0);
                if l.iter().map(|x| x.1).sum::<u64>() - old + b.len() as u64 > self.cfg.max_room {
                    return Ok(err(507, "Der Platz für diesen Abgleich ist voll."));
                }
                // Erst daneben schreiben, dann umbenennen: nie halbe Dateien
                let tmp = f.with_extension("neu");
                let mut h = std::fs::File::create(&tmp)?;
                h.write_all(&b)?;
                h.sync_all()?;
                std::fs::rename(&tmp, &f)?;
                let tag = list(&d).into_iter().find(|x| x.0 == path).map(|x| x.2).unwrap_or_default();
                Ok(js(200, json!({"stand": tag})))
            }
            _ => Ok(err(405, "Nicht erlaubt.")),
        }
    }
}
/// Startet den Server und kehrt sofort zurück. Der Rückgabewert nennt den belegten Port.
pub fn start(addr: &str, cfg: Config) -> Result<(Arc<Server>, u16)> {
    std::fs::create_dir_all(&cfg.dir)?;
    let s = Arc::new(Server::http(addr).map_err(|e| anyhow!("{e}"))?);
    let port = s.server_addr().to_ip().map(|a| a.port()).unwrap_or(0);
    let st = Arc::new(State { cfg, bad: Default::default(), write: Mutex::new(()) });
    for _ in 0..8 {
        let (s, st) = (s.clone(), st.clone());
        std::thread::spawn(move || {
            while let Ok(mut r) = s.recv() {
                let (code, ct, b) = st.handle(&mut r).unwrap_or_else(|e| {
                    eprintln!("{e:#}");
                    err(500, "Fehler auf dem Server.")
                });
                let n = b.len();
                let mut x = Response::new(code.into(), vec![], Cursor::new(b), Some(n), None);
                for (k, v) in [("Content-Type", ct), ("Cache-Control", "no-store"), ("X-Content-Type-Options", "nosniff"), ("Referrer-Policy", "no-referrer"), ("X-Frame-Options", "DENY"), ("Content-Security-Policy", if ct.starts_with("text/html") { "default-src 'none'; connect-src 'self'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; frame-src 'self' about: blob:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'" } else { "default-src 'none'" })] {
                    x.add_header(Header::from_bytes(k, v).unwrap());
                }
                let _ = r.respond(x);
            }
        });
    }
    Ok((s, port))
}
