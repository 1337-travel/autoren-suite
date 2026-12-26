//! Abgleich über den eigenen Server: ein Spiegel des Abgleich-Ordners. Zusammengeführt wird weiter nur in `sync.rs`.
use crate::write_file;
use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub struct Remote {
    base: String,
    room: String,
    key: String,
    pub dir: PathBuf,
}
fn agent() -> ureq::Agent {
    crate::web::net().timeout_connect(Some(Duration::from_secs(10))).timeout_global(Some(Duration::from_secs(300))).http_status_as_error(false).max_redirects(0).build().into()
}
fn fail(code: u16, body: &[u8]) -> anyhow::Error {
    let v: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    match v["fehler"].as_str() {
        Some(t) => anyhow!("{t}"),
        None => anyhow!("Der Abgleich-Server antwortet nicht richtig ({code})."),
    }
}
/// Ohne HTTPS nur im eigenen Netz, sonst liefe der Zugangsschlüssel offen durchs Internet.
fn check(u: &str) -> Result<String> {
    let u = u.trim().trim_end_matches('/');
    let p = url::Url::parse(u).or_else(|_| url::Url::parse(&format!("https://{u}"))).map_err(|_| anyhow!("Das ist keine gültige Adresse."))?;
    if p.scheme() != "https" && !(p.scheme() == "http" && crate::web::private(&p)) {
        bail!("Der Abgleich-Server braucht eine Adresse mit https.");
    }
    Ok(p.as_str().trim_end_matches('/').to_string())
}
impl Remote {
    /// Verbindungscode: `https://server/#raum.schluessel`
    pub fn from_code(code: &str, cache: &Path) -> Result<Remote> {
        let bad = || anyhow!("Der Verbindungscode ist unvollständig. Bitte ganz kopieren.");
        let (u, k) = code.trim().split_once('#').ok_or_else(bad)?;
        let (room, key) = k.split_once('.').ok_or_else(bad)?;
        let hexy = |s: &str, n: usize| s.len() == n && s.bytes().all(|c| c.is_ascii_hexdigit());
        if !hexy(room, 32) || !hexy(key, 64) {
            return Err(bad());
        }
        let r = Remote { base: check(u)?, room: room.into(), key: key.into(), dir: cache.join("abgleich").join(room) };
        std::fs::create_dir_all(r.dir.join("t"))?;
        std::fs::create_dir_all(r.dir.join("m"))?;
        Ok(r)
    }
    pub fn create(server: &str, invite: &str, cache: &Path) -> Result<(Remote, String)> {
        let base = check(server)?;
        let mut r = agent().post(format!("{base}/v1/raum")).header("x-einladung", invite).send_empty().map_err(|e| anyhow!("Der Abgleich-Server ist nicht erreichbar: {e}"))?;
        let b = r.body_mut().with_config().limit(100_000).read_to_vec()?;
        if r.status() != 200 {
            return Err(fail(r.status().as_u16(), &b));
        }
        let v: Value = serde_json::from_slice(&b).map_err(|_| fail(200, b""))?;
        let code = format!("{base}/#{}.{}", v["raum"].as_str().unwrap_or(""), v["schluessel"].as_str().unwrap_or(""));
        Ok((Remote::from_code(&code, cache).map_err(|_| fail(200, b""))?, code))
    }
    pub fn base(&self) -> &str {
        &self.base
    }
    pub fn code(&self) -> String {
        format!("{}/#{}.{}", self.base, self.room, self.key)
    }
    /// Raum auf dem Server mit allen Paketen löschen, dazu den eigenen Spiegel.
    pub fn delete(&self) -> Result<()> {
        body(agent().delete(format!("{}/v1/{}/", self.base, self.room)).header("authorization", format!("Bearer {}", self.key)).call(), 100_000)?;
        std::fs::remove_dir_all(&self.dir).ok();
        Ok(())
    }
    fn get(&self, p: &str) -> Result<Vec<u8>> {
        let mut r = agent().get(format!("{}/v1/{}/{p}", self.base, self.room)).header("authorization", format!("Bearer {}", self.key)).call().map_err(|e| anyhow!("Der Abgleich-Server ist nicht erreichbar: {e}"))?;
        let b = r.body_mut().with_config().limit(400_000_000).read_to_vec()?;
        if r.status() != 200 {
            return Err(fail(r.status().as_u16(), &b));
        }
        Ok(b)
    }
    fn seen(&self) -> Value {
        std::fs::read(self.dir.join("spiegel.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(json!({}))
    }
    fn stamp(&self, n: &str) -> Option<String> {
        let m = std::fs::metadata(self.dir.join(n)).ok()?;
        Some(format!("{}-{}", m.len(), m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos()))
    }
    /// Neues vom Server in den Spiegel holen.
    pub fn pull(&self) -> Result<usize> {
        let l: Vec<(String, u64, String)> = serde_json::from_slice(&self.get("")?).map_err(|_| fail(200, b""))?;
        let mut seen = self.seen();
        let mut n = 0;
        for (name, _, tag) in l {
            // Dem Server wird nicht getraut: nur erwartete Namen landen auf der Platte
            if !suite_names(&name) || (seen[&name]["tag"] == json!(tag) && self.dir.join(&name).exists()) {
                continue;
            }
            // Eigene, noch nicht gesendete Änderung geht vor
            if !seen[&name].is_null() && self.stamp(&name).is_some_and(|s| seen[&name]["ort"] != json!(s)) {
                continue;
            }
            let b = self.get(&name)?;
            write_file(&self.dir.join(&name), &b)?;
            seen[&name] = json!({"tag": tag, "ort": self.stamp(&name)});
            n += 1;
            write_file(&self.dir.join("spiegel.json"), seen.to_string().as_bytes())?;
        }
        Ok(n)
    }
    /// Eigenes auf den Server legen.
    pub fn push(&self) -> Result<usize> {
        let mut seen = self.seen();
        let mut names: Vec<String> = vec!["projekt.bin".into(), "abgleich.json".into()];
        for d in ["m", "t"] {
            names.extend(std::fs::read_dir(self.dir.join(d))?.flatten().map(|e| format!("{d}/{}", e.file_name().to_string_lossy())));
        }
        let mut n = 0;
        for name in names.into_iter().filter(|n| suite_names(n)) {
            let Some(s) = self.stamp(&name) else { continue };
            if seen[&name]["ort"] == json!(s) {
                continue;
            }
            let b = std::fs::read(self.dir.join(&name))?;
            let mut r = agent().put(format!("{}/v1/{}/{name}", self.base, self.room)).header("authorization", format!("Bearer {}", self.key)).send(&b[..]).map_err(|e| anyhow!("Der Abgleich-Server ist nicht erreichbar: {e}"))?;
            let a = r.body_mut().with_config().limit(100_000).read_to_vec()?;
            if r.status() != 200 {
                return Err(fail(r.status().as_u16(), &a));
            }
            let v: Value = serde_json::from_slice(&a).unwrap_or(Value::Null);
            seen[&name] = json!({"tag": v["stand"], "ort": s});
            n += 1;
            write_file(&self.dir.join("spiegel.json"), seen.to_string().as_bytes())?;
        }
        Ok(n)
    }
}
fn suite_names(p: &str) -> bool {
    let name = |s: &str| s.len() <= 120 && s.ends_with(".bin") && !s.starts_with('.') && !s.contains("..") && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'.' || c == b'-');
    p == "abgleich.json" || p == "projekt.bin" || p.strip_prefix("t/").or(p.strip_prefix("m/")).is_some_and(name)
}

/// Leseprobe auf dem Server: anlegen, füllen, Rückmeldungen abholen, löschen.
pub struct Portal {
    pub base: String,
    pub id: String,
    pub key: String,
}
fn body(r: std::result::Result<ureq::http::Response<ureq::Body>, ureq::Error>, max: u64) -> Result<Vec<u8>> {
    let mut r = r.map_err(|e| anyhow!("Der Abgleich-Server ist nicht erreichbar: {e}"))?;
    let b = r.body_mut().with_config().limit(max).read_to_vec()?;
    if r.status() != 200 {
        return Err(fail(r.status().as_u16(), &b));
    }
    Ok(b)
}
pub fn portal_create(server: &str, invite: &str) -> Result<Portal> {
    let base = check(server)?;
    let v: Value = serde_json::from_slice(&body(agent().post(format!("{base}/v1/leser")).header("x-einladung", invite).send_empty(), 100_000)?).map_err(|_| fail(200, b""))?;
    Portal::new(&base, v["leser"].as_str().unwrap_or("").into(), v["schluessel"].as_str().unwrap_or("").into())
}
impl Portal {
    pub fn new(server: &str, id: String, key: String) -> Result<Portal> {
        let hexy = |s: &str, n: usize| s.len() == n && s.bytes().all(|c| c.is_ascii_hexdigit());
        if !hexy(&id, 32) || !hexy(&key, 64) {
            return Err(fail(200, b""));
        }
        Ok(Portal { base: check(server)?, id, key })
    }
    fn at(&self, p: &str) -> String {
        format!("{}/v1/leser/{}{p}", self.base, self.id)
    }
    fn auth(&self) -> String {
        format!("Bearer {}", self.key)
    }
    pub fn put(&self, b: &[u8]) -> Result<()> {
        body(agent().put(self.at("/buch")).header("authorization", self.auth()).send(b), 100_000).map(|_| ())
    }
    pub fn answers(&self) -> Result<Vec<String>> {
        let v: Vec<String> = serde_json::from_slice(&body(agent().get(self.at("/antworten")).header("authorization", self.auth()).call(), 1_000_000)?).map_err(|_| fail(200, b""))?;
        Ok(v.into_iter().filter(|n| n.len() == 32 && n.bytes().all(|c| c.is_ascii_hexdigit())).collect())
    }
    pub fn answer(&self, n: &str) -> Result<Vec<u8>> {
        body(agent().get(self.at(&format!("/antwort/{n}"))).header("authorization", self.auth()).call(), 5_000_000)
    }
    pub fn delete(&self) -> Result<()> {
        body(agent().delete(self.at("")).header("authorization", self.auth()).call(), 100_000).map(|_| ())
    }
}
