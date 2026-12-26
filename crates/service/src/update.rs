//! Updates aus dem Programm heraus: signierte Beschreibung holen, Installer laden, prüfen, starten.
//! Übertragen wird nur der Aufruf der Adresse mit Version und Betriebssystem. Alles ist abschaltbar.
use crate::{write_file, App, A};
use anyhow::{anyhow, bail, Context, Result};
use ed25519_dalek::{Signature, VerifyingKey};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// Öffentlicher Schlüssel des Herausgebers. Der geheime Teil liegt nur beim Herausgeber.
pub const PUBLISHER: &str = include_str!("../../../installer/schluessel.pub");
pub const ADDRESS: &str = "https://github.com/1337-travel/autoren-suite/releases/latest/download/stand.json";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Signierter Text: `{"inhalt": "<json als text>", "signatur": "<hex>"}`. Signiert ist genau der Text, nichts wird umformatiert.
pub fn open_signed(b: &[u8], key: &str) -> Result<Value> {
    let bad = || anyhow!("Die Signatur stimmt nicht. Die Datei wird nicht benutzt.");
    let v: Value = serde_json::from_slice(b).map_err(|_| bad())?;
    let (t, s) = (v["inhalt"].as_str().ok_or_else(bad)?, v["signatur"].as_str().ok_or_else(bad)?);
    let k: [u8; 32] = hex::decode(key.trim()).ok().and_then(|k| k.try_into().ok()).ok_or_else(bad)?;
    let s: [u8; 64] = hex::decode(s).ok().and_then(|k| k.try_into().ok()).ok_or_else(bad)?;
    VerifyingKey::from_bytes(&k).map_err(|_| bad())?.verify_strict(t.as_bytes(), &Signature::from_bytes(&s)).map_err(|_| bad())?;
    serde_json::from_str(t).map_err(|_| bad())
}
/// Größer im Sinne von 2.10.0 > 2.9.1
pub fn newer(a: &str, b: &str) -> bool {
    let n = |s: &str| s.split('.').map(|x| x.parse::<u32>().unwrap_or(0)).chain([0, 0, 0]).take(3).collect::<Vec<_>>();
    n(a) > n(b)
}
#[derive(Default)]
pub struct Progress {
    pub have: AtomicU64,
    pub all: AtomicU64,
}
fn get(url: &str, limit: u64, secs: u64) -> Result<ureq::http::Response<ureq::Body>> {
    let u = url::Url::parse(url).map_err(|_| anyhow!("Das ist keine gültige Adresse."))?;
    if u.scheme() != "https" && !(u.scheme() == "http" && crate::web::private(&u)) {
        bail!("Updates werden nur über https geladen.");
    }
    let ag: ureq::Agent = crate::web::net().timeout_connect(Some(Duration::from_secs(10))).timeout_global(Some(Duration::from_secs(secs))).user_agent(format!("Autoren-Suite/{VERSION} ({})", std::env::consts::OS)).build().into();
    let r = ag.get(url).call().map_err(|e| match e {
        ureq::Error::StatusCode(404) => anyhow!("Unter der Update-Adresse liegt noch keine Fassung."),
        e => anyhow!("Die Update-Adresse ist nicht erreichbar: {e}"),
    })?;
    if r.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok()).is_some_and(|n| n > limit) {
        bail!("Die Update-Datei ist unerwartet groß.");
    }
    Ok(r)
}
pub fn sha_file(p: &Path) -> Result<String> {
    let mut h = Sha256::new();
    std::io::copy(&mut std::fs::File::open(p)?, &mut h)?;
    Ok(hex::encode(h.finalize()))
}
impl App {
    /// Druckdaten reisen in der signierten Beschreibung mit und gelten sofort.
    fn take_print_data(&self, v: &Value) {
        let d = &v["druckdaten"];
        if d.is_object() && suite_typeset::layout::set_print_data(&d.to_string()) {
            write_file(&self.cfg.join("druckdaten.json"), d.to_string().as_bytes()).ok();
        }
    }
    fn up_dir(&self) -> PathBuf {
        self.cfg.join("updates")
    }
    /// Stufenweise Verteilung: jedes Gerät hat eine feste Zufallszahl von 0 bis 99.
    fn bucket(&self) -> Result<u64> {
        if let Some(n) = self.prefs()["update_los"].as_u64() {
            return Ok(n);
        }
        let mut b = [0u8; 2];
        getrandom::fill(&mut b).map_err(|e| anyhow!("Kein Zufall verfügbar: {e}"))?;
        let n = u16::from_le_bytes(b) as u64 % 100;
        self.set_prefs(&json!({"update_los": n}))?;
        Ok(n)
    }
    /// Der geladene Installer, noch einmal geprüft. Erst danach darf er gestartet werden.
    pub fn update_ready(&self) -> Result<PathBuf> {
        let d = self.up_dir();
        let v = open_signed(&std::fs::read(d.join("stand.json")).map_err(|_| anyhow!("Es ist kein Update geladen."))?, &self.publisher)?;
        let f = d.join("Installer.exe");
        if !newer(v["version"].as_str().unwrap_or(""), VERSION) || sha_file(&f).map_err(|_| anyhow!("Es ist kein Update geladen."))? != v["windows"]["sha256"].as_str().unwrap_or("-") {
            bail!("Die geladene Datei ist beschädigt. Bitte noch einmal laden.");
        }
        Ok(f)
    }
    /// Für das Schließen des Fensters: nur wenn geladen, geprüft und nicht abgeschaltet.
    pub fn update_on_close(&self) -> Option<PathBuf> {
        (self.prefs()["update_beim_schliessen"] != json!(false)).then(|| self.update_ready().ok()).flatten()
    }
    pub(crate) fn update(&self, cmd: &str, a: &A) -> Result<Value> {
        let addr = self.prefs()["update_adresse"].as_str().filter(|s| !s.trim().is_empty()).unwrap_or(ADDRESS).to_string();
        match cmd {
            "check" => {
                let mut r = match get(&addr, 200_000, 20) {
                    Ok(r) => r,
                    // Die tägliche Prüfung im Hintergrund meldet fehlendes Netz nicht als Fehler
                    Err(e) if !a.b("now") => return Ok(json!({"new": false, "version": VERSION, "offline": e.to_string()})),
                    Err(e) => return Err(e),
                };
                let raw = r.body_mut().with_config().limit(200_000).read_to_vec()?;
                let v = open_signed(&raw, &self.publisher)?;
                self.take_print_data(&v);
                let ver = v["version"].as_str().unwrap_or("").to_string();
                self.set_prefs(&json!({"update_zuletzt": chrono::Local::now().timestamp_millis()}))?;
                // Beim Knopf „Jetzt suchen“ zählt die Verteilstufe nicht
                let turn = a.b("now") || self.bucket()? < v["anteil"].as_u64().unwrap_or(100);
                if !newer(&ver, VERSION) || !turn {
                    return Ok(json!({"new": false, "version": VERSION}));
                }
                // Unter Linux kümmert sich die Paketverwaltung oder der Nutzer ums Einspielen
                if !cfg!(windows) && !a.b("probe") && v[std::env::consts::OS].is_object() {
                    return Ok(json!({"new": true, "manual": v[std::env::consts::OS]["seite"], "version": ver, "notes": v["notizen"], "date": v["datum"], "current": VERSION}));
                }
                std::fs::create_dir_all(self.up_dir())?;
                write_file(&self.up_dir().join("angebot.json"), &raw)?;
                let ready = self.update_ready().is_ok() && open_signed(&std::fs::read(self.up_dir().join("stand.json"))?, &self.publisher)?["version"] == v["version"];
                Ok(json!({"new": true, "version": ver, "notes": v["notizen"], "size": v["windows"]["groesse"], "date": v["datum"], "ready": ready, "current": VERSION}))
            }
            "load" => {
                let d = self.up_dir();
                let raw = std::fs::read(d.join("angebot.json")).map_err(|_| anyhow!("Es ist kein Update geladen."))?;
                let v = open_signed(&raw, &self.publisher)?;
                let w = &v["windows"];
                let size = w["groesse"].as_u64().unwrap_or(0);
                self.up.all.store(size, Ordering::Relaxed);
                self.up.have.store(0, Ordering::Relaxed);
                let mut r = get(w["url"].as_str().unwrap_or(""), 500_000_000, 1800)?;
                let tmp = d.join("Installer.teil");
                {
                    use std::io::{Read, Write};
                    let mut f = std::fs::File::create(&tmp).context("Kann nicht schreiben")?;
                    let mut s = r.body_mut().as_reader().take(500_000_000);
                    let mut b = vec![0u8; 65536];
                    loop {
                        let n = s.read(&mut b)?;
                        if n == 0 {
                            break;
                        }
                        f.write_all(&b[..n])?;
                        self.up.have.fetch_add(n as u64, Ordering::Relaxed);
                    }
                    f.sync_all()?;
                }
                if sha_file(&tmp)? != w["sha256"].as_str().unwrap_or("-") {
                    std::fs::remove_file(&tmp).ok();
                    bail!("Die geladene Datei ist beschädigt. Bitte noch einmal laden.");
                }
                std::fs::rename(&tmp, d.join("Installer.exe"))?;
                write_file(&d.join("stand.json"), &raw)?;
                Ok(json!({"ready": true, "version": v["version"]}))
            }
            "progress" => Ok(json!({"have": self.up.have.load(Ordering::Relaxed), "all": self.up.all.load(Ordering::Relaxed)})),
            _ => bail!("Unbekannter Befehl: update.{cmd}"),
        }
    }
    /// Lizenzdatei prüfen. Welche Stufe was kostet und was sie öffnet, steht noch nicht fest: Bis dahin schaltet nichts davon etwas ab.
    pub(crate) fn license(&self, cmd: &str, a: &A) -> Result<Value> {
        let f = self.cfg.join("lizenz.json");
        match cmd {
            "read" => {
                let b = std::fs::read(a.s("path")?).map_err(|_| anyhow!("Datei kann nicht gelesen werden"))?;
                let v = open_signed(&b, &self.publisher).map_err(|_| anyhow!("Das ist keine gültige Lizenzdatei."))?;
                if v["art"] != json!("lizenz") {
                    bail!("Das ist keine gültige Lizenzdatei.");
                }
                write_file(&f, &b)?;
                Ok(v)
            }
            "status" => Ok(std::fs::read(&f).ok().and_then(|b| open_signed(&b, &self.publisher).ok()).unwrap_or(Value::Null)),
            "remove" => {
                std::fs::remove_file(&f).ok();
                Ok(Value::Null)
            }
            _ => bail!("Unbekannter Befehl: license.{cmd}"),
        }
    }
}
