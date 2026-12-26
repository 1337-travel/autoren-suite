//! Schriften holen und verwalten. Der Katalog und kleine Proben liegen dem Programm bei, geladen wird erst auf Klick.
use crate::laden::aus_zip;
use crate::{write_file, App, A};
use anyhow::{anyhow, bail, Context, Result};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::sync::OnceLock;
use suite_typeset::world::font_info;

static KATALOG: &str = include_str!("../daten/schriften.json");
static PROBEN: &[u8] = include_bytes!("../daten/proben.bin");
fn katalog() -> &'static Value {
    static K: OnceLock<Value> = OnceLock::new();
    K.get_or_init(|| serde_json::from_str(KATALOG).unwrap_or(json!({})))
}
fn eintrag(id: &str) -> Result<&'static Value> {
    katalog()["schriften"].as_array().into_iter().flatten().find(|e| e["id"] == json!(id)).ok_or_else(|| anyhow!("Diese Schrift steht nicht im Katalog."))
}
fn adresse(pfad: &str) -> String {
    let p: String = url::form_urlencoded::byte_serialize(pfad.as_bytes()).collect::<String>().replace("%2F", "/").replace('+', "%20");
    format!("https://raw.githubusercontent.com/google/fonts/{}/{p}", katalog()["stand"].as_str().unwrap_or("main"))
}
fn sha(b: &[u8]) -> String { hex::encode(Sha256::digest(b)) }

impl App {
    fn schriften_liste(&self) -> Result<Value> {
        let v: Value = std::fs::read(self.lager("Schriften")?.join("liste.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(json!({}));
        Ok(if v.is_object() { v } else { json!({}) })
    }
    fn schriften_schreiben(&self, v: &Value) -> Result<()> {
        write_file(&self.lager("Schriften")?.join("liste.json"), v.to_string().as_bytes())
    }
    /// Eine Datei prüfen und beschreiben. Ohne gültige Schrift gibt es einen klaren Fehler.
    fn schrift_ablegen(&self, name: &str, d: &[u8], staerke: Option<(i64, i64)>) -> Result<(String, Value)> {
        if d.len() > 30_000_000 { bail!("Die Schriftdatei ist zu groß."); }
        if d.starts_with(b"wOF2") || d.starts_with(b"wOFF") { bail!("„{name}“ ist eine Web-Schrift (WOFF). Für Bücher brauchst du die Datei mit der Endung .ttf oder .otf, meist liegt sie im selben Download."); }
        let (fam, w, it, embed) = std::panic::catch_unwind(|| font_info(d)).ok().flatten().ok_or_else(|| anyhow!("„{name}“ ist keine Schrift im Format TTF oder OTF."))?;
        let s = sha(d);
        let ext = if d.starts_with(b"OTTO") { "otf" } else { "ttf" };
        write_file(&self.lager("Schriften")?.join(format!("{s}.{ext}")), d)?;
        let w = staerke.filter(|x| x.0 != x.1).map(|x| format!("{} {}", x.0, x.1)).or(staerke.map(|x| x.0.to_string())).unwrap_or(w);
        Ok((fam, json!({"sha": s, "ext": ext, "w": w, "it": it, "embed": embed, "size": d.len(), "name": name})))
    }
    fn schrift_datei(&self, f: &Value) -> Result<Vec<u8>> {
        let (s, e) = (f["sha"].as_str().unwrap_or(""), f["ext"].as_str().unwrap_or("ttf"));
        if s.len() != 64 || !s.chars().all(|c| c.is_ascii_hexdigit()) { bail!("Ungültige Daten"); }
        std::fs::read(self.lager("Schriften")?.join(format!("{s}.{e}"))).context("Die Schriftdatei fehlt. Lade die Schrift noch einmal.")
    }
    /// Alle Dateien einer geholten Familie, für Vorschau und Satz.
    pub(crate) fn schrift_familie(&self, fam: &str) -> Vec<(String, String, bool, Vec<u8>)> {
        let Ok(l) = self.schriften_liste() else { return vec![] };
        l.as_object().into_iter().flatten().filter(|(_, v)| v["family"] == json!(fam)).flat_map(|(_, v)| v["files"].as_array().cloned().unwrap_or_default()).filter_map(|f| Some((fam.to_string(), f["w"].as_str().unwrap_or("400").to_string(), f["it"] == json!(true), self.schrift_datei(&f).ok()?))).collect()
    }
    pub(crate) fn schriften(&self, cmd: &str, a: &A) -> Result<Value> {
        match cmd {
            "katalog" => Ok(katalog().clone()),
            "proben" => {
                let mut o = serde_json::Map::new();
                for i in a.ids("ids").iter().take(200) {
                    let Ok(e) = eintrag(i) else { continue };
                    let (s, n) = (e["p"][0].as_u64().unwrap_or(0) as usize, e["p"][1].as_u64().unwrap_or(0) as usize);
                    if let Some(b) = PROBEN.get(s..s + n) { o.insert(i.clone(), json!(B64.encode(b))); }
                }
                Ok(Value::Object(o))
            }
            // Kleine Web-Fassung für die Vorschau mit eigenem Text (rund 20 KB), bleibt danach hier liegen
            "vorschau" => {
                let e = eintrag(a.s("id")?)?;
                let slug: String = e["n"].as_str().unwrap_or("").to_lowercase().replace(' ', "-");
                let f = self.lager("Schriften")?.join("Vorschau");
                std::fs::create_dir_all(&f).ok();
                let f = f.join(format!("{slug}.woff2"));
                if let Ok(b) = std::fs::read(&f) { return Ok(json!(B64.encode(b))); }
                self.darf("schriften")?;
                let b = self.holen(&format!("https://cdn.jsdelivr.net/fontsource/fonts/{slug}@latest/latin-400-normal.woff2"), "Schriften ansehen", 3_000_000, 20)?;
                if !b.starts_with(b"wOF2") { bail!("Die Vorschau ist nicht verfügbar."); }
                std::fs::write(&f, &b).ok();
                Ok(json!(B64.encode(b)))
            }
            "holen" => {
                let id = a.s("id")?;
                let e = eintrag(id)?;
                self.darf("schriften")?;
                let mut files = vec![];
                let mut fam = String::new();
                for x in e["F"].as_array().into_iter().flatten() {
                    let n = x[0].as_str().unwrap_or("");
                    let d = self.holen(&adresse(&format!("{id}/{n}")), "Schriften laden", 30_000_000, 90)?;
                    let (f, mut v) = self.schrift_ablegen(n, &d, Some((x[2].as_i64().unwrap_or(400), x[3].as_i64().unwrap_or(400))))?;
                    v["it"] = json!(x[1] == json!(1));
                    if fam.is_empty() { fam = f; }
                    files.push(v);
                }
                if files.is_empty() { bail!("Diese Schrift steht nicht im Katalog."); }
                let lf = match e["l"].as_str() { Some("APACHE2") => "LICENSE.txt", Some("UFL") => "LICENCE.txt", _ => "OFL.txt" };
                let liz = self.holen(&adresse(&format!("{id}/{lf}")), "Schriften laden", 200_000, 30).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
                let mut l = self.schriften_liste()?;
                l[id] = json!({"family": fam, "n": e["n"], "l": e["l"], "von": e["d"], "url": format!("https://github.com/google/fonts/tree/{}/{id}", katalog()["stand"].as_str().unwrap_or("main")), "ts": chrono::Utc::now().timestamp_millis(), "lizenztext": liz, "files": files, "k": e["k"]});
                self.schriften_schreiben(&l)?;
                let mut o = l[id].clone();
                o.as_object_mut().map(|m| m.remove("lizenztext"));
                o["id"] = json!(id);
                Ok(o)
            }
            // Eigene Dateien, auch ein ganzes ZIP. Zusammen gehört, was denselben Familiennamen trägt.
            "dazu" => {
                let mut roh = vec![];
                for p in a.ids("paths") {
                    let p = Path::new(&p);
                    let n = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    if n.to_lowercase().ends_with(".zip") {
                        // Statische Schnitte und variable Dateien liegen oft doppelt im ZIP: die variablen reichen
                        let mut v = aus_zip(p, &["ttf", "otf"], 30_000_000)?;
                        if v.iter().any(|x| x.0.contains('[') || x.0.contains("Variable")) { v.retain(|x| x.0.contains('[') || x.0.contains("Variable")); }
                        roh.extend(v);
                    } else {
                        roh.push((n, std::fs::read(p).context("Datei kann nicht gelesen werden")?));
                    }
                }
                if roh.is_empty() { bail!("Darin liegt keine Schrift im Format TTF oder OTF."); }
                let mut l = self.schriften_liste()?;
                let mut neu: Vec<String> = vec![];
                let mut nein = false;
                for (n, d) in roh {
                    let (fam, v) = self.schrift_ablegen(&n, &d, achse(&d))?;
                    nein |= v["embed"] == json!(false);
                    let id = format!("eigen/{fam}");
                    if !l[&id].is_object() { l[&id] = json!({"family": fam, "n": fam, "l": "", "ts": chrono::Utc::now().timestamp_millis(), "files": []}); }
                    let fs = l[&id]["files"].as_array_mut().unwrap();
                    fs.retain(|x| !(x["w"] == v["w"] && x["it"] == v["it"]));
                    fs.push(v);
                    if !neu.contains(&fam) { neu.push(fam); }
                }
                self.schriften_schreiben(&l)?;
                Ok(json!({"families": neu, "embed": !nein}))
            }
            "liste" => {
                let mut l = self.schriften_liste()?;
                for v in l.as_object_mut().into_iter().flat_map(|m| m.values_mut()) { v.as_object_mut().map(|m| m.remove("lizenztext")); }
                Ok(l)
            }
            "lizenz" => Ok(self.schriften_liste()?[a.s("id")?]["lizenztext"].clone()),
            "datei" => {
                let l = self.schriften_liste()?;
                let v = &l[a.s("id")?]["files"];
                Ok(json!(v.as_array().into_iter().flatten().filter_map(|f| Some(json!({"w": f["w"], "it": f["it"], "data": B64.encode(self.schrift_datei(f).ok()?)}))).collect::<Vec<_>>()))
            }
            "weg" => {
                let mut l = self.schriften_liste()?;
                let x = l.as_object_mut().and_then(|m| m.remove(a.s("id").unwrap_or("")));
                self.schriften_schreiben(&l)?;
                // Dateien nur löschen, wenn keine andere Familie sie braucht
                let rest = l.to_string();
                for f in x.iter().flat_map(|x| x["files"].as_array().cloned().unwrap_or_default()) {
                    let s = f["sha"].as_str().unwrap_or("");
                    if s.len() == 64 && !rest.contains(s) { std::fs::remove_file(self.lager("Schriften")?.join(format!("{s}.{}", f["ext"].as_str().unwrap_or("ttf")))).ok(); }
                }
                Ok(json!(true))
            }
            // Für Druck und E-Book reist die Schrift im Projekt mit, sonst fehlt sie auf dem nächsten Gerät
            "nehmen" => {
                let fam = a.s("family")?;
                let have = self.with(|p| Ok(p.collection_get("settings", "schriften")))?;
                if have.as_object().is_some_and(|m| m.values().any(|v| v["family"] == json!(fam))) { return Ok(json!(0)); }
                let l = self.schriften_liste()?;
                let mut patch = serde_json::Map::new();
                for f in l.as_object().into_iter().flatten().filter(|(_, v)| v["family"] == json!(fam)).flat_map(|(_, v)| v["files"].as_array().cloned().unwrap_or_default()) {
                    let d = self.schrift_datei(&f)?;
                    let s = self.with(|p| p.media_add(f["name"].as_str().unwrap_or("Schrift.ttf"), "font/ttf", &d))?;
                    patch.insert(s, json!({"family": fam, "weight": f["w"], "italic": f["it"], "embed": f["embed"]}));
                }
                let n = patch.len();
                if n > 0 { self.with(|p| p.collection_put("settings", "schriften", &Value::Object(patch), false))?; }
                Ok(json!(n))
            }
            _ => bail!("Unbekannter Befehl: schriften.{cmd}"),
        }
    }
}
/// Stärken einer variablen Schrift aus der fvar-Tabelle.
fn achse(d: &[u8]) -> Option<(i64, i64)> {
    let u16a = |i: usize| d.get(i..i + 2).map(|x| u16::from_be_bytes([x[0], x[1]]) as usize);
    let u32a = |i: usize| d.get(i..i + 4).map(|x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]) as usize);
    for k in 0..u16a(4)? {
        let r = 12 + k * 16;
        if d.get(r..r + 4)? == b"fvar" {
            let o = u32a(r + 8)?;
            let (at, n, sz) = (o + u16a(o + 4)?, u16a(o + 8)?, u16a(o + 10)?);
            for i in 0..n {
                let p = at + i * sz;
                if d.get(p..p + 4)? == b"wght" { return Some(((u32a(p + 4)? >> 16) as i64, (u32a(p + 12)? >> 16) as i64)); }
            }
        }
    }
    None
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn katalog_ist_ganz() {
        let k = katalog()["schriften"].as_array().unwrap();
        assert!(k.len() > 1000);
        for e in k {
            let (s, n) = (e["p"][0].as_u64().unwrap() as usize, e["p"][1].as_u64().unwrap() as usize);
            assert!(PROBEN[s..s + n].starts_with(b"wOF2"), "{}", e["n"]);
            assert!(matches!(e["l"].as_str(), Some("OFL" | "APACHE2" | "UFL")) && !e["F"].as_array().unwrap().is_empty());
        }
        assert_eq!(adresse("ofl/lora/Lora[wght].ttf"), format!("https://raw.githubusercontent.com/google/fonts/{}/ofl/lora/Lora%5Bwght%5D.ttf", katalog()["stand"].as_str().unwrap()));
    }
}
