//! Gemeinsames der beiden Läden: Netzzugriff nur mit Erlaubnis, Liste der Verbindungen, neue Dateien im Download-Ordner.
use crate::{write_file, App, A};
use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Für Tests: Ist `SUITE_LADEN` gesetzt, gehen alle Zugriffe an diesen Rechner (`http://127.0.0.1:1234/<host>/<pfad>`).
fn ziel(u: &str) -> String {
    match std::env::var("SUITE_LADEN") {
        Ok(b) if !b.is_empty() => format!("{}/{}", b.trim_end_matches('/'), u.trim_start_matches("https://")),
        _ => u.into(),
    }
}
pub(crate) fn host(u: &str) -> &str {
    u.trim_start_matches("https://").split('/').next().unwrap_or("")
}
impl App {
    /// Erlaubnis für `schriften` oder `buecher`. Ohne sie geht nichts hinaus.
    pub(crate) fn darf(&self, was: &str) -> Result<()> {
        if self.prefs()["netz"][was] != json!(true) {
            bail!("Dafür braucht das Programm deine Erlaubnis, ins Internet zu gehen.");
        }
        Ok(())
    }
    pub(crate) fn holen(&self, u: &str, zweck: &str, max: u64, secs: u64) -> Result<Vec<u8>> {
        if !u.starts_with("https://") { bail!("Das ist keine gültige Adresse."); }
        self.verbindung(host(u), zweck);
        let ag: ureq::Agent = crate::web::net().timeout_connect(Some(Duration::from_secs(12))).timeout_global(Some(Duration::from_secs(secs))).user_agent(format!("Autoren-Suite/{} ({}; laedt nur auf Klick)", env!("CARGO_PKG_VERSION"), std::env::consts::OS)).build().into();
        let mut r = ag.get(ziel(u)).call().map_err(|e| match e {
            ureq::Error::StatusCode(404) => anyhow!("Die Datei gibt es dort nicht mehr."),
            ureq::Error::StatusCode(c @ (403 | 429 | 503)) => anyhow!("{} lässt gerade keine weiteren Zugriffe zu ({c}). Bitte später noch einmal versuchen.", host(u)),
            e => anyhow!("{} ist nicht erreichbar: {e}", host(u)),
        })?;
        r.body_mut().with_config().limit(max).read_to_vec().context("Die Datei ist zu groß oder der Empfang ist abgebrochen.")
    }
    /// Wann hat das Programm zuletzt mit wem gesprochen? Nur Rechnername, Zweck und Zeit, nur auf diesem Rechner.
    pub(crate) fn verbindung(&self, h: &str, zweck: &str) {
        let f = self.cfg.join("verbindungen.json");
        let mut v: Value = std::fs::read(&f).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(json!({}));
        let n = v[h]["n"].as_i64().unwrap_or(0) + 1;
        v[h] = json!({"n": n, "ts": chrono::Utc::now().timestamp_millis(), "zweck": zweck});
        write_file(&f, v.to_string().as_bytes()).ok();
    }
    pub(crate) fn netz(&self, cmd: &str, a: &A) -> Result<Value> {
        match cmd {
            "liste" => Ok(std::fs::read(self.cfg.join("verbindungen.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(json!({}))),
            "leeren" => { std::fs::remove_file(self.cfg.join("verbindungen.json")).ok(); Ok(json!(true)) }
            "ordner" => Ok(json!(self.downloads().map(|p| p.to_string_lossy().into_owned()))),
            // Fertige neue Dateien seit einem Zeitpunkt. Halbe Downloads und fremde Endungen bleiben außen vor.
            "neu" => {
                let Some(d) = self.downloads() else { return Ok(json!([])) };
                let seit = a.i("since", 0);
                let ext = a.ids("ext");
                let now = std::time::SystemTime::now();
                let mut o = vec![];
                for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                    let n = e.file_name().to_string_lossy().into_owned();
                    let Ok(m) = e.metadata() else { continue };
                    let x = n.rsplit('.').next().unwrap_or("").to_lowercase();
                    if !m.is_file() || m.len() < 100 || !ext.contains(&x) || [".crdownload", ".part", ".download"].iter().any(|t| d.join(format!("{n}{t}")).exists()) { continue; }
                    // Unter Windows behält eine kopierte Datei ihr altes Änderungsdatum, dann zählt das Anlegen
                    let t = [m.modified().ok(), m.created().ok()].into_iter().flatten().max().unwrap_or(std::time::UNIX_EPOCH);
                    let ms = t.duration_since(std::time::UNIX_EPOCH).map(|x| x.as_millis() as i64).unwrap_or(0);
                    if ms < seit || now.duration_since(m.modified().unwrap_or(now)).unwrap_or_default() < Duration::from_millis(900) { continue; }
                    if x == "zip" && !passt(&e.path(), &ext) { continue; }
                    o.push(json!({"path": e.path().to_string_lossy(), "name": n, "size": m.len(), "ts": ms}));
                }
                o.sort_by_key(|x| -x["ts"].as_i64().unwrap_or(0));
                o.truncate(12);
                Ok(json!(o))
            }
            _ => bail!("Unbekannter Befehl: netz.{cmd}"),
        }
    }
    /// Einstellungen, eigene Wörter und die Liste der geholten Schriften in eine Datei und zurück.
    pub(crate) fn einstellungen(&self, cmd: &str, a: &A) -> Result<Value> {
        // Was nur zu diesem Rechner gehört, bleibt hier: Pfade, Netzadressen, Erlaubnisse, zuletzt geöffnete Bücher
        const HIER: [&str; 20] = ["recent", "reihen", "ordner", "backup_dir", "lager", "downloads", "netz", "neues", "bruecke", "leser_server", "stimme_programm", "stimme_modell", "stimme_angaben", "woerterbuch", "modelle", "lt_url", "fuehrung", "letzte", "token", "geraet"];
        match cmd {
            "mitnehmen" => {
                let mut p = self.prefs();
                if let Some(m) = p.as_object_mut() { m.retain(|k, _| !HIER.contains(&k.as_str())); }
                let l = self.schriften("liste", a)?;
                let v = json!({"autoren-suite": "einstellungen", "version": 1, "einstellungen": p, "woerter": self.own_words(), "schriften": l.as_object().map(|m| m.keys().filter(|k| !k.starts_with("eigen/")).cloned().collect::<Vec<_>>())});
                write_file(Path::new(a.s("path")?), serde_json::to_string_pretty(&v)?.as_bytes())?;
                Ok(json!(true))
            }
            "holen" => {
                let v: Value = std::fs::read(a.s("path")?).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
                if v["autoren-suite"] != json!("einstellungen") { bail!("Das ist keine Datei mit Einstellungen der Autoren-Suite."); }
                let mut p = v["einstellungen"].clone();
                if let Some(m) = p.as_object_mut() { m.retain(|k, _| !HIER.contains(&k.as_str())); }
                self.set_prefs(&p)?;
                let mut w = self.own_words();
                w.extend(v["woerter"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).map(String::from));
                w.sort();
                w.dedup();
                write_file(&self.cfg.join("eigene-woerter.txt"), (w.join("\n") + "\n").as_bytes())?;
                let da = self.schriften("liste", a)?;
                Ok(json!({"prefs": self.prefs(), "fehlt": v["schriften"].as_array().into_iter().flatten().filter(|i| i.as_str().is_some_and(|i| !da[i].is_object())).collect::<Vec<_>>()}))
            }
            "lager" => {
                let gr = |d: &Path| std::fs::read_dir(d).into_iter().flatten().flatten().filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum::<u64>();
                let (s, b) = (self.lager("Schriften")?, self.lager("Buecher")?);
                Ok(json!({"ort": s.parent().map(|p| p.to_string_lossy().into_owned()), "schriften": gr(&s), "buecher": gr(&b)}))
            }
            // Geholte Schriften und Bücher an einen anderen Ort legen. Erst alles kopieren, dann umschalten.
            "umziehen" => {
                let neu = PathBuf::from(a.s("dir")?).join("Autoren-Suite Bibliothek");
                let alt = (self.lager("Schriften")?, self.lager("Buecher")?);
                if alt.0.parent() == Some(neu.as_path()) { return self.einstellungen("lager", a); }
                for (d, n) in [(&alt.0, "Schriften"), (&alt.1, "Buecher")] {
                    let z = neu.join(n);
                    std::fs::create_dir_all(&z).with_context(|| format!("Der Ordner ist nicht erreichbar: {}", z.display()))?;
                    for e in std::fs::read_dir(d)?.flatten().filter(|e| e.path().is_file()) { std::fs::copy(e.path(), z.join(e.file_name())).context("Nicht alles ließ sich kopieren. Es bleibt alles, wo es war.")?; }
                }
                self.set_prefs(&json!({"lager": neu.to_string_lossy()}))?;
                for d in [&alt.0, &alt.1] { for e in std::fs::read_dir(d)?.flatten().filter(|e| e.path().is_file()) { std::fs::remove_file(e.path()).ok(); } }
                std::fs::remove_dir_all(alt.0.join("Vorschau")).ok();
                self.einstellungen("lager", a)
            }
            _ => bail!("Unbekannter Befehl: einstellungen.{cmd}"),
        }
    }
    fn downloads(&self) -> Option<PathBuf> {
        if let Some(d) = self.prefs()["downloads"].as_str().map(PathBuf::from).filter(|d| d.is_dir()) { return Some(d); }
        dirs::download_dir().filter(|d| d.is_dir()).or_else(|| { let h = std::env::var("USERPROFILE").or(std::env::var("HOME")).ok()?; Some(Path::new(&h).join("Downloads")).filter(|d| d.is_dir()) })
    }
    /// Ordner für geladene Schriften und Bücher: neben den Einstellungen oder dort, wo der Nutzer will.
    pub(crate) fn lager(&self, was: &str) -> Result<PathBuf> {
        let d = self.prefs()["lager"].as_str().filter(|s| !s.is_empty()).map(PathBuf::from).unwrap_or_else(|| self.cfg.clone()).join(was);
        std::fs::create_dir_all(&d).with_context(|| format!("Der Ordner ist nicht erreichbar: {}", d.display()))?;
        Ok(d)
    }
}
/// Liegt im ZIP etwas mit passender Endung?
fn passt(p: &Path, ext: &[String]) -> bool {
    let Ok(f) = std::fs::File::open(p) else { return false };
    let Ok(z) = zip::ZipArchive::new(f) else { return false };
    let ok = z.file_names().take(3000).flatten().any(|n| { let x = n.rsplit('.').next().unwrap_or("").to_lowercase(); x != "zip" && ext.contains(&x) });
    ok
}
/// Dateien aus einem ZIP, ohne es auszupacken: nur gewünschte Endungen, mit Grenzen für Anzahl und Größe.
pub(crate) fn aus_zip(p: &Path, ext: &[&str], je: u64) -> Result<Vec<(String, Vec<u8>)>> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(p).context("Datei kann nicht gelesen werden")?).map_err(|_| anyhow!("Das ZIP ist beschädigt."))?;
    let mut o = vec![];
    let mut all = 0;
    for i in 0..z.len().min(3000) {
        let f = z.by_index(i)?;
        let n = f.name().map(|n| n.to_string()).unwrap_or_default();
        if !f.is_file() || n.contains("__MACOSX") || !ext.contains(&n.rsplit('.').next().unwrap_or("").to_lowercase().as_str()) || f.size() > je { continue; }
        let mut b = vec![];
        f.take(je).read_to_end(&mut b)?;
        all += b.len();
        if all > 300 << 20 || o.len() > 200 { break; }
        o.push((n.rsplit(['/', '\\']).next().unwrap_or("").to_string(), b));
    }
    Ok(o)
}
