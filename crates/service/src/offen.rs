//! Projekte in Cloud-Ordnern: anderswo geöffnet, Konfliktkopien, noch nicht geladene Dateien.
//! `offen.json` im Projektordner sagt, welcher Rechner gerade schreibt. Sie wird mit dem Ordner abgeglichen.
//! Auf demselben Rechner entscheidet eine Dateisperre außerhalb des Ordners, damit nach einem Absturz nichts hängen bleibt.
use crate::{free_dir, write_file, App, A};
use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use suite_core::project::{now, Project};

const FILE: &str = "offen.json";
/// Länger als ein Herzschlag plus gewöhnliche Verzögerung der Cloud
const FRESH: i64 = 12 * 60_000;

pub(crate) fn host() -> String {
    for k in ["COMPUTERNAME", "HOSTNAME", "NAME"] {
        if let Some(v) = std::env::var(k).ok().filter(|v| !v.trim().is_empty()) {
            return v;
        }
    }
    std::fs::read_to_string("/etc/hostname").ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "Rechner".into())
}
#[derive(Default)]
pub(crate) struct Held {
    dir: Option<PathBuf>,
    /// Sperre auf diesem Rechner, endet mit dem Programm
    lock: Option<std::fs::File>,
}
fn guard_path(dir: &Path) -> PathBuf {
    let p = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.into());
    std::env::temp_dir().join(format!("autoren-suite-{}.sperre", &hex::encode(Sha256::digest(p.to_string_lossy().as_bytes()))[..16]))
}
fn try_guard(dir: &Path) -> Option<std::fs::File> {
    let f = std::fs::File::options().create(true).append(true).open(guard_path(dir)).ok()?;
    match f.try_lock() {
        Ok(()) => Some(f),
        Err(_) => None,
    }
}
fn read(dir: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(dir.join(FILE)).ok()?).ok()
}
/// Nur in der Cloud ausgelagert, noch nicht auf diesem Rechner
fn away(p: &Path) -> bool {
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if p.with_file_name(format!(".{name}.icloud")).exists() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // OFFLINE, RECALL_ON_OPEN, RECALL_ON_DATA_ACCESS
        if std::fs::metadata(p).is_ok_and(|m| m.file_attributes() & (0x1000 | 0x40000 | 0x400000) != 0) {
            return true;
        }
    }
    false
}
/// Kopien, die Cloud-Programme anlegen, wenn zwei Geräte dieselbe Datei geändert haben.
pub(crate) fn copies(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let n = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            // projekt-LAPTOP.db, projekt (Konfliktkopie …).db, projekt 2.db, projekt.sync-conflict-….db
            n.starts_with("projekt") && n.ends_with(".db") && n != "projekt.db" && std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() > 4096)
        })
        .collect();
    v.sort();
    v
}
/// Konfliktkopie in einem eigenen Ordner öffnen, das Original bleibt unberührt.
fn open_copy(f: &Path) -> Result<(tempfile::TempDir, Project)> {
    let t = tempfile::tempdir()?;
    std::fs::create_dir_all(t.path().join("media"))?;
    std::fs::copy(f, t.path().join("projekt.db")).context("Datei kann nicht gelesen werden")?;
    let p = Project::open(t.path())?;
    Ok((t, p))
}
fn put_aside(dir: &Path, f: &Path) -> Result<()> {
    let d = dir.join("konflikte");
    std::fs::create_dir_all(&d)?;
    let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut to = d.join(format!("{name}.alt"));
    let mut n = 2;
    while to.exists() {
        to = d.join(format!("{name}.{n}.alt"));
        n += 1;
    }
    std::fs::rename(f, to).with_context(|| format!("Datei ist gesperrt oder noch geöffnet: {}", f.display()))
}

impl App {
    fn mark(&self, dir: &Path) {
        write_file(&dir.join(FILE), json!({"id": self.run_id, "host": host(), "ts": now()}).to_string().as_bytes()).ok();
    }
    /// Beim Öffnen: Marke setzen, die des vorigen Projekts entfernen.
    pub(crate) fn hold(&self, dir: &Path, view: bool) {
        self.release();
        let mut h = self.held.lock().unwrap_or_else(|e| e.into_inner());
        if view {
            return;
        }
        h.lock = try_guard(dir);
        h.dir = Some(dir.into());
        self.mark(dir);
    }
    pub(crate) fn release(&self) {
        let mut h = self.held.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(d) = h.dir.take() {
            if read(&d).is_some_and(|v| v["id"] == json!(self.run_id)) {
                std::fs::remove_file(d.join(FILE)).ok();
            }
        }
        h.lock = None;
    }
    /// Herzschlag. Gibt den Namen des Rechners zurück, der das Projekt inzwischen auch geöffnet hat.
    pub(crate) fn beat(&self) -> Option<String> {
        let h = self.held.lock().unwrap_or_else(|e| e.into_inner());
        let d = h.dir.as_ref()?;
        let other = read(d).filter(|v| v["id"] != json!(self.run_id) && now() - v["ts"].as_i64().unwrap_or(0) < FRESH);
        if other.is_none() {
            self.mark(d);
        }
        other.map(|v| v["host"].as_str().unwrap_or("").to_string())
    }
    /// Vor dem Öffnen: Wer arbeitet gerade daran, was liegt noch in der Cloud?
    pub(crate) fn peek(&self, dir: &Path) -> Result<Value> {
        let db = dir.join("projekt.db");
        let cloud = suite_core::project::cloud_folder(dir);
        if away(&db) || !db.exists() && dir.join(".projekt.db.icloud").exists() {
            return Ok(json!({"away": true, "cloud": cloud}));
        }
        let mut o = json!({"cloud": cloud});
        let mine = self.held.lock().unwrap_or_else(|e| e.into_inner()).dir.as_deref() == Some(dir);
        if let Some(v) = read(dir).filter(|v| v["id"] != json!(self.run_id) && !mine) {
            let age = now() - v["ts"].as_i64().unwrap_or(0);
            let name = v["host"].as_str().unwrap_or("").to_string();
            let here = name == host();
            // Auf diesem Rechner weiß es die Sperre genau
            if here && try_guard(dir).is_none() {
                o["busy"] = json!({"host": name, "here": true, "ts": v["ts"]});
            } else if !here && age < FRESH {
                o["busy"] = json!({"host": name, "here": false, "ts": v["ts"]});
            } else if !here && age < 30 * 86_400_000 {
                o["left"] = json!({"host": name, "ts": v["ts"]});
            }
        }
        Ok(o)
    }
    pub(crate) fn conflict(&self, cmd: &str, a: &A) -> Result<Value> {
        let dir = self.with(|p| Ok(p.dir.clone()))?;
        let pick = || -> Result<PathBuf> {
            let n = a.s("name")?;
            copies(&dir).into_iter().find(|p| p.file_name().is_some_and(|x| x.to_string_lossy() == n)).ok_or_else(|| anyhow!("Datei nicht gefunden"))
        };
        match cmd {
            "list" => {
                let id = self.with(|p| Ok(p.meta("project_id")))?;
                Ok(json!(copies(&dir)
                    .iter()
                    .map(|f| {
                        let m = std::fs::metadata(f).ok();
                        let ts = m.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64);
                        let mut o = json!({"name": f.file_name().map(|n| n.to_string_lossy()), "ts": ts});
                        match open_copy(f).and_then(|(_t, p)| Ok((p.total_words()?, p.meta("project_id") == id))) {
                            Ok((w, same)) => {
                                o["words"] = json!(w);
                                o["same"] = json!(same);
                            }
                            Err(e) => o["error"] = json!(format!("{e:#}")),
                        }
                        o
                    })
                    .collect::<Vec<_>>()))
            }
            // Beide Fassungen zusammenführen. Vorher entsteht ein Stand, die Kopie wandert in den Ordner „konflikte“.
            "merge" => {
                let f = pick()?;
                let (_t, mut other) = open_copy(&f)?;
                let r = self.with(|p| {
                    if other.meta("project_id") != p.meta("project_id") {
                        bail!("Diese Datei gehört zu einem anderen Projekt.");
                    }
                    p.snapshot_create(None, "Vor dem Zusammenführen", "auto")?;
                    for (sha, name, mime, _) in other.media_list()? {
                        // Die Dateien selbst liegen im gemeinsamen Medienordner
                        if let Ok(d) = std::fs::read(p.media_path(&sha)) {
                            p.media_add(&name, &mime, &d)?;
                        }
                    }
                    let mut scenes = vec![];
                    for i in other.scene_ids() {
                        scenes.push((i.clone(), other.scene_state(&i, None)?));
                    }
                    p.merge_remote(&other.structure_export()?, &scenes)
                })?;
                drop(other);
                put_aside(&dir, &f)?;
                Ok(json!(r))
            }
            // Als eigenes Projekt neben das jetzige legen
            "split" => {
                let f = pick()?;
                let title = self.with(|p| Ok(p.collection_get("settings", "project")["title"].as_str().unwrap_or("Projekt").to_string()))?;
                let to = free_dir(dir.parent().unwrap_or(&dir), &format!("{title} Konfliktkopie"));
                std::fs::create_dir_all(to.join("media"))?;
                std::fs::copy(&f, to.join("projekt.db"))?;
                for e in std::fs::read_dir(dir.join("media"))?.flatten().filter(|e| e.path().is_file()) {
                    std::fs::copy(e.path(), to.join("media").join(e.file_name()))?;
                }
                let p = Project::open(&to)?;
                p.set_meta("project_id", &suite_core::project::new_id())?;
                drop(p);
                put_aside(&dir, &f)?;
                Ok(json!(to.to_string_lossy()))
            }
            "aside" => put_aside(&dir, &pick()?).map(|_| json!(true)),
            _ => bail!("Unbekannter Befehl: conflict.{cmd}"),
        }
    }
}
