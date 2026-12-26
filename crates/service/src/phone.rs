//! Mobile phone in your own Wi-Fi: notes and text from mobile phone to open book, and the book for reading on mobile phone.
//! It only runs as long as the window is open. The access is a long random part in the address.
use crate::{App, A};
use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};
use std::io::{Cursor, Read};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tiny_http::{Header, Method, Request, Response, Server};

const PAGE: &str = include_str!("phone.html");
const MAX: u64 = 400_000;
/// So many wrong addresses, then it's over
const MISSES: u32 = 40;

#[derive(Default)]
pub struct Phone {
    run: Mutex<Option<(Arc<Server>, Arc<AtomicBool>, String, u16)>>,
    inbox: Arc<Mutex<Vec<Value>>>,
    book: Arc<Mutex<String>>,
    seen: Arc<Mutex<Option<Instant>>>,
}
struct Ctx {
    token: String,
    page: String,
    inbox: Arc<Mutex<Vec<Value>>>,
    book: Arc<Mutex<String>>,
    seen: Arc<Mutex<Option<Instant>>>,
    miss: AtomicU32,
}
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && !a.is_empty() && a.iter().zip(b).fold(0, |x, (a, b)| x | (a ^ b)) == 0
}
fn answer(r: &mut Request, c: &Ctx) -> (u16, &'static str, Vec<u8>) {
    // Only devices in your own network
    let near = r.remote_addr().is_some_and(|a| match a.ip() {
        std::net::IpAddr::V4(i) => i.is_private() || i.is_loopback() || i.is_link_local(),
        std::net::IpAddr::V6(i) => i.is_loopback() || (i.segments()[0] & 0xffc0) == 0xfe80 || (i.segments()[0] & 0xfe00) == 0xfc00,
    });
    let path = r.url().split('?').next().unwrap_or("").trim_start_matches('/').to_string();
    let (tok, rest) = path.split_once('/').map(|(a, b)| (a, b.trim_end_matches('/'))).unwrap_or((path.as_str(), ""));
    if !near || !same(tok.as_bytes(), c.token.as_bytes()) {
        c.miss.fetch_add(1, Ordering::SeqCst);
        return (404, "text/plain; charset=utf-8", "Nicht gefunden.".into());
    }
    *c.seen.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
    match (r.method(), rest) {
        (Method::Get, "") => (200, "text/html; charset=utf-8", c.page.clone().into_bytes()),
        (Method::Get, "buch") => (200, "application/json", c.book.lock().unwrap_or_else(|e| e.into_inner()).clone().into_bytes()),
        (Method::Post, "ablegen") => {
            let json_type = r.headers().iter().any(|h| h.field.equiv("Content-Type") && h.value.as_str().starts_with("application/json"));
            let mut b = vec![];
            if !json_type || r.as_reader().take(MAX + 1).read_to_end(&mut b).is_err() || b.len() as u64 > MAX {
                return (413, "application/json", b"{}".to_vec());
            }
            let v: Value = serde_json::from_slice(&b).unwrap_or(Value::Null);
            let t = v["text"].as_str().unwrap_or("").trim();
            let id = v["id"].as_str().unwrap_or("");
            if t.is_empty() || id.is_empty() || id.len() > 80 {
                return (400, "application/json", b"{}".to_vec());
            }
            let mut g = c.inbox.lock().unwrap_or_else(|e| e.into_inner());
            if g.len() >= 200 {
                return (429, "application/json", b"{}".to_vec());
            }
            // If the mobile phone sends the same thing again after a break, it only arrives once
            if !g.iter().any(|x| x["id"] == json!(id)) {
                g.push(json!({"id": id, "kind": if v["kind"] == json!("text") { "text" } else { "notiz" }, "text": t, "scene": v["scene"]}));
            }
            (200, "application/json", b"{\"ok\":true}".to_vec())
        }
        _ => (404, "text/plain; charset=utf-8", "Nicht gefunden.".into()),
    }
}
/// Own address in the home network. Nothing is sent, the system only chooses the way.
fn address() -> Option<std::net::Ipv4Addr> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    match s.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(i) if !i.is_loopback() && !i.is_unspecified() => Some(i),
        _ => None,
    }
}
impl Phone {
    fn start(&self, words: &Value, any: bool) -> Result<(String, u16)> {
        self.stop();
        let mut b = [0u8; 16];
        getrandom::fill(&mut b).map_err(|e| anyhow!("Kein Zufall verfügbar: {e}"))?;
        let token = hex::encode(b);
        let host = if any { "0.0.0.0" } else { "127.0.0.1" };
        let s = Arc::new(Server::http((host, 38921)).or_else(|_| Server::http((host, 0))).map_err(|e| anyhow!("Der Zugang fürs Handy lässt sich nicht öffnen: {e}"))?);
        let port = s.server_addr().to_ip().map(|a| a.port()).unwrap_or(0);
        let stop = Arc::new(AtomicBool::new(false));
        let ctx = Ctx { token: token.clone(), page: PAGE.replace("__TEXTE__", &words.to_string().replace("</", "<\\/")), inbox: self.inbox.clone(), book: self.book.clone(), seen: self.seen.clone(), miss: AtomicU32::new(0) };
        let (s2, st) = (s.clone(), stop.clone());
        std::thread::spawn(move || {
            while !st.load(Ordering::SeqCst) && ctx.miss.load(Ordering::SeqCst) < MISSES {
                let Ok(Some(mut r)) = s2.recv_timeout(Duration::from_millis(500)) else { continue };
                let (code, mime, body) = answer(&mut r, &ctx);
                let n = body.len();
                let mut x = Response::new(code.into(), vec![], Cursor::new(body), Some(n), None);
                for (k, v) in [("Content-Type", mime), ("Cache-Control", "no-store"), ("X-Content-Type-Options", "nosniff"), ("Referrer-Policy", "no-referrer"), ("X-Frame-Options", "DENY"), ("Content-Security-Policy", "default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'; form-action 'none'; base-uri 'none'")] {
                    if let Ok(h) = Header::from_bytes(k, v) {
                        x.add_header(h);
                    }
                }
                let _ = r.respond(x);
            }
        });
        *self.run.lock().unwrap_or_else(|e| e.into_inner()) = Some((s, stop, token.clone(), port));
        Ok((token, port))
    }
    pub fn stop(&self) {
        if let Some((s, stop, ..)) = self.run.lock().unwrap_or_else(|e| e.into_inner()).take() {
            stop.store(true, Ordering::SeqCst);
            s.unblock();
        }
        *self.seen.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.book.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
}
impl App {
    pub(crate) fn phone(&self, cmd: &str, a: &A) -> Result<Value> {
        match cmd {
            "start" => {
                let local = a.b("local");
                let (t, p) = self.ph.start(a.v("words"), !local)?;
                *self.ph.book.lock().unwrap_or_else(|e| e.into_inner()) = a.v("book").to_string();
                let ip = if local { Some(std::net::Ipv4Addr::LOCALHOST) } else { address() };
                let Some(ip) = ip else {
                    self.ph.stop();
                    bail!("Dieser Rechner ist gerade in keinem Netz. Verbinde ihn mit deinem WLAN.");
                };
                Ok(json!({"url": format!("http://{ip}:{p}/{t}/")}))
            }
            "book" => {
                *self.ph.book.lock().unwrap_or_else(|e| e.into_inner()) = a.v("book").to_string();
                Ok(json!(true))
            }
            "take" => {
                let v = std::mem::take(&mut *self.ph.inbox.lock().unwrap_or_else(|e| e.into_inner()));
                let on = self.ph.seen.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|t| t.elapsed() < Duration::from_secs(40));
                Ok(json!({"items": v, "connected": on}))
            }
            "stop" => {
                self.ph.stop();
                Ok(json!(true))
            }
            _ => bail!("Unbekannter Befehl: phone.{cmd}"),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    fn req(p: u16, s: &str) -> String {
        let mut c = std::net::TcpStream::connect(("127.0.0.1", p)).unwrap();
        c.write_all(s.as_bytes()).unwrap();
        let mut o = String::new();
        c.read_to_string(&mut o).ok();
        o
    }
    #[test]
    fn nur_mit_adresse() {
        let t = tempfile::tempdir().unwrap();
        let app = App::new(&t.path().join("cfg"));
        let u = app.call("phone.start", &json!({"local": true, "book": {"title": "Suppe"}, "words": {"da": "</script>"}})).unwrap()["url"].as_str().unwrap().to_string();
        let r = u.trim_start_matches("http://127.0.0.1:");
        let (port, tok) = r.trim_end_matches('/').split_once('/').unwrap();
        let p: u16 = port.parse().unwrap();
        let g = |path: &str| req(p, &format!("GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n"));
        assert!(g("/falsch/buch").starts_with("HTTP/1.1 404"));
        assert!(g(&format!("/{tok}/buch")).contains("Suppe"));
        let h = g(&format!("/{tok}/"));
        assert!(h.contains("Content-Security-Policy") && h.contains("<\\/script>"));
        let post = |b: &str| req(p, &format!("POST /{tok}/ablegen HTTP/1.1\r\nHost: x\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{b}", b.len()));
        let b = r#"{"id":"1","kind":"notiz","text":" Idee "}"#;
        assert!(post(b).starts_with("HTTP/1.1 200"));
        post(b);
        let v = app.call("phone.take", &json!({})).unwrap();
        assert_eq!((v["items"].as_array().unwrap().len(), v["items"][0]["text"].as_str(), v["connected"].as_bool()), (1, Some("Idee"), Some(true)));
        app.call("phone.stop", &json!({})).unwrap();
        std::thread::sleep(Duration::from_millis(700));
        assert!(std::net::TcpStream::connect(("127.0.0.1", p)).map(|mut c| { c.write_all(b"GET / HTTP/1.1\r\n\r\n").ok(); let mut o = String::new(); c.set_read_timeout(Some(Duration::from_millis(400))).ok(); c.read_to_string(&mut o).ok(); o }).unwrap_or_default().is_empty());
    }
}
