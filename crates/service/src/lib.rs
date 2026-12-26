//! The desktop app and test server share the App::call("befehl", {…}) interface.
mod bridge;
#[path = "books.rs"]
pub mod buecher;
mod export;
mod grammar;
#[path = "phone.rs"]
mod handy;
mod import;
#[path = "catalog.rs"]
mod katalog;
#[path = "store.rs"]
mod laden;
#[path = "read.rs"]
pub mod lesen;
#[path = "more.rs"]
mod mehr;
#[path = "open_projects.rs"]
mod offen;
#[path = "message.rs"]
mod meldung;
#[path = "writing_log.rs"]
mod protokoll;
mod reader;
mod remote;
mod recover;
pub mod report;
#[path = "fonts.rs"]
mod schriften;
mod series;
mod spell;
mod sync;
pub mod thes;
#[path = "migration.rs"]
mod umzug;
mod update;
pub mod extra;
mod voice;
#[path = "preview.rs"]
mod vorschau;
mod web;
#[path = "workbench.rs"]
mod werkbank;

use anyhow::{anyhow, bail, Context, Result};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use suite_core::codex::Matcher;
use suite_core::project::{self, Project};
use suite_core::{diff, Node};

#[derive(Default)]
pub struct State {
    pub p: Option<Project>,
    /// Word return waiting for confirmation
    pub word: Option<import::Pending>,
}
pub struct App {
    st: Mutex<State>,
    /// Last movement run for the preview
    set: Mutex<Vec<suite_typeset::pdf::Set>>,
    cfg: PathBuf,
    prefs: Mutex<Value>,
    br: bridge::Bridge,
    up: update::Progress,
    sp: spell::Spell,
    publisher: String,
    /// This current programme
    run_id: String,
    held: Mutex<offen::Held>,
    ph: handy::Phone,
    /// Last built e-book for the device preview
    ebook: Mutex<Vec<u8>>,
    regal: buecher::Regal,
}

/// Comfortable access to arguments.
pub struct A<'a>(pub &'a Value);
impl<'a> A<'a> {
    pub fn s(&self, k: &str) -> Result<&'a str> {
        self.0.get(k).and_then(|v| v.as_str()).ok_or_else(|| anyhow!("Angabe fehlt: {k}"))
    }
    pub fn so(&self, k: &str) -> Option<&'a str> {
        self.0.get(k).and_then(|v| v.as_str()).filter(|s| !s.is_empty())
    }
    pub fn b(&self, k: &str) -> bool {
        self.0.get(k).and_then(|v| v.as_bool()).unwrap_or(false)
    }
    pub fn i(&self, k: &str, d: i64) -> i64 {
        self.0.get(k).and_then(|v| v.as_i64()).unwrap_or(d)
    }
    pub fn ids(&self, k: &str) -> Vec<String> {
        match self.0.get(k) {
            Some(Value::Array(a)) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
            Some(Value::String(s)) => vec![s.clone()],
            _ => vec![],
        }
    }
    pub fn list(&self, k: &str) -> Option<Vec<String>> {
        self.0.get(k).filter(|v| v.is_array()).map(|_| self.ids(k))
    }
    pub fn v(&self, k: &str) -> &'a Value {
        self.0.get(k).unwrap_or(&Value::Null)
    }
    pub fn data(&self, k: &str) -> Result<Vec<u8>> {
        B64.decode(self.s(k)?).context("Ungültige Daten")
    }
}
pub fn write_file(p: &Path, d: &[u8]) -> Result<()> {
    let t = p.with_extension(format!("{}.teil", p.extension().and_then(|e| e.to_str()).unwrap_or("")));
    std::fs::write(&t, d).with_context(|| format!("Kann nicht schreiben: {}", p.display()))?;
    std::fs::rename(&t, p).inspect_err(|_| { std::fs::remove_file(&t).ok(); }).with_context(|| format!("Datei ist gesperrt oder noch geöffnet: {}", p.display()))
}
pub fn mime_of(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap_or("").to_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "m4a" => "audio/mp4",
        "mp4" => "video/mp4",
        "txt" | "md" => "text/plain",
        "html" | "htm" => "text/html",
        _ => "application/octet-stream",
    }
}

impl App {
    pub fn new(cfg: &Path) -> App {
        App::signed_by(cfg, update::PUBLISHER)
    }
    /// Like new, with a publisher key override for tests.
    pub fn signed_by(cfg: &Path, publisher: &str) -> App {
        std::fs::create_dir_all(cfg).ok();
        report::watch(cfg);
        if let Ok(d) = std::fs::read_to_string(cfg.join("print_data.json")) {
            suite_typeset::layout::set_print_data(&d);
        }
        let prefs = std::fs::read(cfg.join("einstellungen.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(json!({}));
        App { st: Mutex::new(State::default()), set: Mutex::new(vec![]), cfg: cfg.into(), prefs: Mutex::new(prefs), br: Default::default(), up: Default::default(), sp: Default::default(), publisher: publisher.trim().into(), run_id: suite_core::project::new_id(), held: Default::default(), ebook: Default::default(), regal: Default::default(), ph: Default::default() }
    }
    fn lock(&self) -> MutexGuard<'_, State> {
        self.st.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn with<T>(&self, f: impl FnOnce(&mut Project) -> Result<T>) -> Result<T> {
        f(self.lock().p.as_mut().ok_or_else(|| anyhow!("Kein Projekt geöffnet."))?)
    }
    fn prefs(&self) -> Value {
        self.prefs.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    fn set_prefs(&self, patch: &Value) -> Result<Value> {
        let mut g = self.prefs.lock().unwrap_or_else(|e| e.into_inner());
        if !g.is_object() {
            *g = json!({});
        }
        for (k, v) in patch.as_object().into_iter().flatten() {
            if v.is_null() {
                g.as_object_mut().unwrap().remove(k);
            } else {
                g[k] = v.clone();
            }
        }
        write_file(&self.cfg.join("einstellungen.json"), &serde_json::to_vec_pretty(&*g)?)?;
        Ok(g.clone())
    }
    fn remember(&self, dir: &Path, title: &str) -> Result<()> {
        let mut r = self.prefs()["recent"].as_array().cloned().unwrap_or_default();
        let d = dir.to_string_lossy().to_string();
        // What the shelf already knows about the book remains
        let mut e = r.iter().position(|x| x["path"] == json!(d)).map(|i| r.remove(i)).filter(Value::is_object).unwrap_or(json!({}));
        e["path"] = json!(d);
        e["title"] = json!(title);
        e["ts"] = json!(project::now());
        r.insert(0, e);
        r.truncate(20);
        self.set_prefs(&json!({"recent": r})).map(|_| ())
    }
    fn backup_dir(&self, p: &Project) -> PathBuf {
        match self.prefs()["backup_dir"].as_str().filter(|s| !s.is_empty()) {
            Some(d) => PathBuf::from(d),
            None => self.cfg.join("Sicherungen"),
        }
        .join(p.meta("project_id").unwrap_or_default().chars().take(8).collect::<String>())
    }
    fn state(&self, p: &Project) -> Result<Value> {
        Ok(json!({
            "path": p.dir.to_string_lossy(),
            "conflicts": offen::copies(&p.dir).len(),
            "sync": self.sync_key(&p.meta("project_id").unwrap_or_default()).is_some(),
            "role": p.meta("rolle").unwrap_or_default(),
            "person": p.meta("person").unwrap_or_default(),
            "id": p.meta("project_id"),
            "read_only": p.read_only,
            "cloud": project::cloud_folder(&p.dir),
            "binder": p.binder()?,
            "settings": p.collection("settings"),
            "codex": p.collection("codex"),
            "comments": p.collection("comments"),
            "sources": p.collection("sources"),
            "plot": p.collection("plot"),
            "boards": p.collection("boards"),
            "relations": p.collection("relations"),
            "events": p.collection("events"),
            "backup_dir": self.backup_dir(p).to_string_lossy(),
        }))
    }
    /// Before closing the program: day stand and backup.
    pub fn shutdown(&self) {
        // Last resort when the OS is already shutdown down.
        let _ = self.shutdown_checked(false);
    }
    pub fn shutdown_checked(&self, skip_backup: bool) -> Result<()> {
        let mut g = self.lock();
        if let Some(p) = g.p.as_mut() {
            if !p.read_only {
                p.track_day().ok();
                if !skip_backup {
                    p.backup(&self.backup_dir(p), false)
                        .map_err(|e| anyhow!("BACKUP_FAILED: {e:#}"))?;
                }
            }
        }
        g.p = None;
        drop(g);
        self.ph.stop();
        self.release();
        Ok(())
    }

    /// Invited for review and comments do not change any layout or settings.
    fn guest(&self, cmd: &str, a: &A) -> Result<()> {
        let writes = matches!(cmd, "werkbank.mischen" | "node.create" | "node.update" | "node.move" | "node.trash" | "node.purge" | "node.duplicate" | "undo" | "redo" | "scene.set" | "scene.split" | "scene.merge" | "scene.resolve" | "snap.restore" | "recover.take" | "katalog.more" | "pass.resolve" | "sync.setup" | "sync.password" | "sync.renew" | "sync.invite" | "sync.uninvite")
            || (matches!(cmd, "coll.put" | "coll.delete") && a.so("name") != Some("comments") && a.so("id") != Some("local"))
            || (cmd == "refactor" && a.b("apply"))
            || ((cmd.starts_with("import.") || cmd.starts_with("series.")) && !a.b("preview"));
        if writes {
            let role = self.lock().p.as_ref().and_then(|p| p.meta("rolle")).unwrap_or_default();
            if matches!(role.as_str(), "lektorat" | "kommentar") {
                bail!("Deine Rolle erlaubt diese Änderung nicht.");
            }
        }
        Ok(())
    }
    pub fn call(&self, cmd: &str, args: &Value) -> Result<Value> {
        let a = A(args);
        let ok = Ok(json!(true));
        self.guest(cmd, &a)?;
        match cmd {
            // ---------- Programme ---------
            "app.info" => Ok(json!({"version": env!("CARGO_PKG_VERSION"), "prefs": self.prefs(), "open": self.lock().p.is_some(), "home": home(), "os": std::env::consts::OS})),
            "app.prefs" => self.set_prefs(args),
            // Error protocol: only local, without text content
            "report.add" => {
                report::add(&self.cfg.join("fehler.log"), &format!("Oberfläche {}  {}", a.so("where").unwrap_or("").chars().take(300).collect::<String>(), report::scrub(a.s("what")?)));
                ok
            }
            "report.read" => {
                let s = std::fs::read_to_string(self.cfg.join("fehler.log")).unwrap_or_default();
                let head = format!("Autoren-Suite {}, {} {}\n", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH);
                Ok(json!({"text": head + &s, "count": s.lines().count()}))
            }
            "report.save" => {
                write_file(Path::new(a.s("path")?), a.s("text")?.as_bytes())?;
                ok
            }
            "report.clear" => {
                std::fs::remove_file(self.cfg.join("fehler.log")).ok();
                ok
            }
            // ----------- Project ---------
            "project.create" => {
                let title = a.s("title")?.trim();
                if title.is_empty() {
                    bail!("Das Projekt braucht einen Titel.");
                }
                let dir = match a.so("dir") {
                    Some(d) => PathBuf::from(d),
                    None => free_dir(&PathBuf::from(a.s("parent")?), title),
                };
                let mut p = Project::create(&dir, title, a.so("archetype").unwrap_or("roman"), a.so("lang").unwrap_or("de"))?;
                if let Some(t) = a.0.get("template").and_then(|t| t.as_array()) {
                    import::template(&mut p, t)?;
                }
                if a.so("author").is_some() {
                    p.collection_put("settings", "project", &json!({"author": a.s("author")?}), false)?;
                }
                self.open_set(p)
            }
            "project.demo" => self.demo(&a),
            // Reports without book text: the interface sends the building blocks
            "export.report" => {
                write_file(Path::new(a.s("path")?), &suite_typeset::report::report(&args["doc"])?)?;
                ok
            }
            // Save finished text of the interface (codex as web page)
            "export.file" => {
                write_file(Path::new(a.s("path")?), a.s("text")?.as_bytes())?;
                ok
            }
            "export.epubcheck" => self.check_epub(&a),
            "project.open" => {
                let mut p = Project::open(Path::new(a.s("dir")?))?;
                if a.b("view") {
                    p.view_only();
                }
                self.open_set(p)
            }
            "project.peek" => self.peek(Path::new(a.s("dir")?)),
            "project.close" => {
                self.shutdown_checked(a.b("skipBackup"))?;
                self.set.lock().unwrap_or_else(|e| e.into_inner()).clear();
                ok
            }
            "project.state" => {
                let g = self.lock();
                self.state(g.p.as_ref().ok_or_else(|| anyhow!("Kein Projekt geöffnet."))?)
            }
            "project.tick" => {
                let pr = self.prefs();
                let mut g = self.lock();
                let p = g.p.as_mut().ok_or_else(|| anyhow!("Kein Projekt geöffnet."))?;
                let days = p.track_day()?;
                let mut o = json!({"days": days});
                if let Some(h) = self.beat() {
                    o["elsewhere"] = json!(h);
                }
                if !p.read_only && pr["backup"] != json!(false) && p.backup_due(pr["backup_minutes"].as_i64().unwrap_or(30)) {
                    let d = self.backup_dir(p);
                    match p.backup(&d, false) {
                        Ok(f) => o["backup"] = json!(f.to_string_lossy()),
                        Err(e) => o["backup_error"] = json!(format!("{e:#}")),
                    }
                    let s = p.collection_get("settings", "local");
                    if let Some(m) = s["mirror"].as_str().filter(|m| !m.is_empty()) {
                        if let Err(e) = p.write_mirror(Path::new(m)) {
                            o["backup_error"] = json!(format!("Lesbare Kopie: {e:#}"));
                        }
                    }
                }
                Ok(o)
            }
            // Home: Stand of the open book remember, remove book from the shelf (the files remain)
            "shelf.put" => {
                let d = self.lock().p.as_ref().map(|p| p.dir.to_string_lossy().to_string()).ok_or_else(|| anyhow!("Kein Projekt geöffnet."))?;
                let mut r = self.prefs()["recent"].as_array().cloned().unwrap_or_default();
                let Some(e) = r.iter_mut().find(|x| x["path"] == json!(d)) else { return ok };
                for (k, v) in args["info"].as_object().into_iter().flatten().filter(|(k, _)| !matches!(k.as_str(), "path" | "ts")) {
                    e[k] = v.clone();
                }
                self.set_prefs(&json!({"recent": r}))
            }
            "shelf.drop" => {
                let mut r = self.prefs()["recent"].as_array().cloned().unwrap_or_default();
                r.retain(|x| x["path"] != args["path"]);
                self.set_prefs(&json!({"recent": r}))
            }
            "project.days" => self.with(|p| p.track_day()),
            "backup.now" => {
                let mut g = self.lock();
                let p = g.p.as_mut().ok_or_else(|| anyhow!("Kein Projekt geöffnet."))?;
                let d = a.so("dir").map(PathBuf::from).unwrap_or(self.backup_dir(p));
                let f = p.backup(&d, a.so("dir").is_some())?;
                Ok(json!({"path": f.to_string_lossy()}))
            }
            "backup.list" => {
                let g = self.lock();
                let p = g.p.as_ref().ok_or_else(|| anyhow!("Kein Projekt geöffnet."))?;
                let mut v: Vec<Value> = std::fs::read_dir(self.backup_dir(p)).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "zip")).filter_map(|e| {
                    let m = e.metadata().ok()?;
                    let ts = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as i64;
                    Some(json!({"path": e.path().to_string_lossy(), "name": e.file_name().to_string_lossy(), "size": m.len(), "ts": ts}))
                }).collect();
                v.sort_by_key(|x| -x["ts"].as_i64().unwrap_or(0));
                Ok(json!(v))
            }
            // All backups, even without an open project. First the one whose name matches the folder.
            "backup.find" => {
                let dir = a.so("dir").unwrap_or("");
                let folder = Path::new(dir).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let title = self.prefs()["recent"].as_array().into_iter().flatten().find(|r| r["path"] == json!(dir)).and_then(|r| r["title"].as_str().map(String::from)).unwrap_or(folder);
                let mut roots = vec![self.cfg.join("Sicherungen")];
                roots.extend(self.prefs()["backup_dir"].as_str().filter(|s| !s.is_empty()).map(PathBuf::from));
                let mut v: Vec<Value> = roots.iter().flat_map(|r| std::fs::read_dir(r).into_iter().flatten().flatten()).flat_map(|d| std::fs::read_dir(d.path()).into_iter().flatten().flatten()).filter(|e| e.path().extension().is_some_and(|x| x == "zip")).filter_map(|e| {
                    let m = e.metadata().ok()?;
                    let name = e.file_name().to_string_lossy().to_string();
                    let ts = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as i64;
                    Some(json!({"path": e.path().to_string_lossy(), "match": !title.is_empty() && name.starts_with(&title), "name": name, "size": m.len(), "ts": ts}))
                }).collect();
                v.sort_by_key(|x| (x["match"] != json!(true), -x["ts"].as_i64().unwrap_or(0)));
                v.truncate(60);
                Ok(json!(v))
            }
            "backup.restore" => {
                let f = PathBuf::from(a.s("file")?);
                project::verify_backup(&f)?;
                let name = f.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or("Projekt".into());
                let dir = free_dir(Path::new(a.s("parent")?), &name);
                project::restore_backup(&f, &dir)?;
                self.open_set(Project::open(&dir)?)
            }
            // Move project folder: copy, check, open. The old folder remains in place.
            "project.move" => {
                let parent = PathBuf::from(a.s("parent")?);
                if let Some(c) = project::cloud_folder(&parent) {
                    bail!("Auch dieser Ordner wird von {c} abgeglichen. Bitte einen Ordner nur auf diesem Rechner wählen.");
                }
                let (old, title) = self.with(|p| Ok((p.dir.clone(), p.collection_get("settings", "project")["title"].as_str().unwrap_or("Projekt").to_string())))?;
                let tmp = self.cfg.join("umzug");
                let zip = self.with(|p| p.backup(&tmp, true))?;
                let dir = free_dir(&parent, &title);
                project::restore_backup(&zip, &dir)?;
                std::fs::remove_file(&zip).ok();
                let mut v = self.open_set(Project::open(&dir)?)?;
                v["old"] = json!(old.to_string_lossy());
                Ok(v)
            }
            "thes.set" => self.thes_set(a.s("path")?),
            "thes.look" => self.thes_look(a.s("word")?.trim(), a.so("lang").unwrap_or("de")),
            "mirror.write" => {
                let d = PathBuf::from(a.s("dir")?);
                Ok(json!({"files": self.with(|p| p.write_mirror(&d))?}))
            }
            // ------------ Binders --------
            "node.create" => self.with(|p| Ok(json!(p.node_create(a.so("parent"), a.0.get("index").and_then(|i| i.as_u64()).map(|i| i as usize), a.s("kind")?, a.so("title").unwrap_or(""), a.v("extra"))?))),
            "node.update" => self.with(|p| p.node_update(&a.ids("ids"), a.v("patch"))).and(ok),
            "node.move" => self.with(|p| p.node_move(&a.ids("ids"), a.so("parent"), a.i("index", 0) as usize)).and(ok),
            "node.trash" => self.with(|p| p.node_trash(&a.ids("ids"), a.0.get("on").and_then(|x| x.as_bool()).unwrap_or(true))).and(ok),
            "node.purge" => self.with(|p| Ok(json!(p.purge_trash(a.i("days", 0))?))),
            "node.duplicate" => self.with(|p| import::duplicate(p, a.s("id")?)).map(|i| json!(i)),
            "undo" => self.with(|p| p.undo()).map(|v| json!(v)),
            "redo" => self.with(|p| p.redo()).map(|v| json!(v)),
            // ---------- Text ---------
            "scene.state" => self.with(|p| Ok(json!(B64.encode(p.scene_state(a.s("id")?, None)?)))),
            "scene.update" => {
                let d = a.data("data")?;
                self.with(|p| {
                    // Guests don't change the text themselves: Lektorat suggests, commentators leave him alone
                    let role = p.meta("rolle").unwrap_or_default();
                    if matches!(role.as_str(), "lektorat" | "kommentar") {
                        let id = a.s("id")?;
                        let (old, new) = (p.scene_node(id)?, p.scene_preview(id, &d)?);
                        let same = if role == "lektorat" { suite_core::revise::original(&old) == suite_core::revise::original(&new) } else { old.plain_all() == new.plain_all() };
                        if !same {
                            bail!("Deine Rolle erlaubt diese Änderung nicht.");
                        }
                    }
                    Ok(()) })?;
                self.with(|p| Ok(serde_json::to_value(p.scene_update(a.s("id")?, &d)?)?))
            }
            "scene.node" => self.with(|p| Ok(serde_json::to_value(p.scene_node(a.s("id")?)?)?)),
            "scene.nodes" => self.with(|p| {
                let mut m = Map::new();
                for i in a.ids("ids") {
                    m.insert(i.clone(), serde_json::to_value(p.scene_node(&i)?)?);
                }
                Ok(Value::Object(m))
            }),
            "scene.set" => {
                let n: Node = serde_json::from_value(a.v("doc").clone()).context("Ungültiger Text")?;
                self.with(|p| p.set_scenes(a.so("label").unwrap_or("Text ersetzen"), vec![(a.s("id")?.into(), n)])).and(ok)
            }
            "scene.split" => self.with(|p| Ok(json!(p.scene_split(a.s("id")?, a.i("block", 0) as usize, a.so("title").unwrap_or(""))?))),
            "scene.merge" => self.with(|p| p.scene_merge(&a.ids("ids"))).and(ok),
            // Accept or reject proposed changes
            "scene.resolve" => self.with(|p| {
                let mut only = a.list("only");
                let acc = a.b("accept");
                let mut v = vec![];
                for i in a.ids("ids") {
                    let n = p.scene_node(&i)?;
                    if let Some(w) = a.so("author") {
                        only = Some(suite_core::revise::by_author(&n).remove(w).unwrap_or_default().into_iter().collect());
                    }
                    if suite_core::revise::has_changes(&n) {
                        v.push((i, suite_core::revise::resolve(&n, acc, only.as_deref())));
                    }
                }
                let c = v.iter().map(|x| x.0.clone()).collect::<Vec<_>>();
                p.set_scenes(if acc { "Änderungen annehmen" } else { "Änderungen ablehnen" }, v)?;
                Ok(json!(c))
            }),
            "scene.changes" => self.with(|p| {
                let mut o = Map::new();
                for (_, m) in p.manuscript(false)? {
                    let id = m["id"].as_str().unwrap_or("").to_string();
                    let c = suite_core::revise::count_changes(&p.scene_node(&id)?);
                    if c > 0 {
                        o.insert(id, json!(c));
                    }
                }
                Ok(Value::Object(o))
            }),
            // Open proposals by person
            "scene.authors" => self.with(|p| {
                let mut o: std::collections::BTreeMap<String, (usize, Vec<String>)> = Default::default();
                for (_, m) in p.manuscript(false)? {
                    let id = m["id"].as_str().unwrap_or("").to_string();
                    for (n, c) in suite_core::revise::by_author(&p.scene_node(&id)?) {
                        let e = o.entry(n).or_default();
                        e.0 += c.len();
                        e.1.push(id.clone());
                    }
                }
                Ok(json!(o.into_iter().map(|(n, c)| json!({"name": n, "count": c.0, "scenes": c.1})).collect::<Vec<_>>()))
            }),
            // ---------- Collections ---------
            "coll.get" => self.with(|p| Ok(p.collection(a.s("name")?))),
            "coll.put" => self.with(|p| Ok(json!(p.collection_put(a.s("name")?, a.so("id").unwrap_or(""), a.v("patch"), a.b("replace"))?))),
            "coll.delete" => self.with(|p| p.collection_delete(a.s("name")?, &a.ids("ids"))).and(ok),
            // ---------- Codex ---------
            "codex.scan" => self.with(|p| {
                let m = Matcher::new(&p.collection("codex"));
                let mut o = Map::new();
                for i in a.ids("ids") {
                    let n = p.scene_node(&i)?;
                    o.insert(i, m.blocks(&n));
                }
                Ok(Value::Object(o))
            }),
            "codex.where" => self.with(|p| {
                let m = Matcher::new(&p.collection("codex"));
                let mut o: Map<String, Value> = Map::new();
                for (_, s) in p.manuscript(false)? {
                    let id = s["id"].as_str().unwrap_or("").to_string();
                    let mut c: std::collections::BTreeMap<String, i64> = Default::default();
                    for b in p.scene_node(&id)?.textblocks() {
                        for (e, _, _) in m.find(&b.plain()) {
                            *c.entry(e).or_default() += 1;
                        }
                    }
                    if !c.is_empty() {
                        o.insert(id, json!(c));
                    }
                }
                Ok(Value::Object(o))
            }),
            // Last mention before a scene
            "codex.last" => self.with(|p| {
                let want = a.s("id")?;
                let all = p.collection("codex");
                // Only this entry, otherwise the search would be sluggish in long books
                let mut one = Map::new();
                one.insert(want.to_string(), all[want].clone());
                let m = Matcher::new(&Value::Object(one));
                let l: Vec<String> = p.manuscript(false)?.into_iter().filter(|(_, s)| s["kind"] != "chapter" && s["kind"] != "part").filter_map(|(_, s)| s["id"].as_str().map(String::from)).collect();
                let at = l.iter().position(|x| x == a.so("scene").unwrap_or("")).unwrap_or(0);
                for (ago, id) in l[..at].iter().rev().enumerate() {
                    let n = p.scene_node(id)?;
                    for b in n.textblocks().iter().rev() {
                        let t = b.plain();
                        if let Some((_, x, y)) = m.find(&t).pop() {
                            let u: Vec<u16> = t.encode_utf16().collect();
                            return Ok(json!({"scene": id, "ago": ago + 1, "text": String::from_utf16_lossy(&u[x.saturating_sub(50)..(y + 50).min(u.len())]).trim()}));
                        }
                    }
                }
                Ok(Value::Null)
            }),
            // Any mention of an entry with environment and wording, in the order of the book
            "codex.mentions" => self.with(|p| {
                let want = a.s("id")?;
                let all = p.collection("codex");
                let m = Matcher::new(&all);
                let max = a.i("limit", 2000) as usize;
                let (mut o, mut forms) = (vec![], std::collections::BTreeMap::<String, usize>::new());
                for (_, s) in p.manuscript(false)? {
                    let id = s["id"].as_str().unwrap_or("").to_string();
                    for (k, b) in p.scene_node(&id)?.textblocks().iter().enumerate() {
                        let t = b.plain_masked();
                        let hits: Vec<_> = m.find(&t).into_iter().filter(|h| h.0 == want).collect();
                        if hits.is_empty() {
                            continue;
                        }
                        let u: Vec<u16> = t.encode_utf16().collect();
                        let cut = |a: usize, b: usize| String::from_utf16_lossy(&u[a.min(u.len())..b.min(u.len())]);
                        for (_, x, y) in hits {
                            *forms.entry(cut(x, y)).or_default() += 1;
                            if o.len() < max {
                                o.push(json!({"scene": id, "block": k, "from": x, "to": y, "word": cut(x, y), "before": cut(x.saturating_sub(48), x), "after": cut(y, y + 64)}));
                            }
                        }
                    }
                }
                Ok(json!({"hits": o, "forms": forms}))
            }),
            // ---------- Search and replace ---------
            "search" => self.with(|p| p.search(a.s("q")?, a.i("limit", 60) as usize)),
            "refactor" => self.with(|p| p.refactor(a.s("find")?, a.so("replace").unwrap_or(""), a.b("regex"), a.b("case"), a.b("whole"), a.b("meta"), a.list("scenes"), a.b("apply"))),
            // ----------- Stands --------
            "snap.create" => self.with(|p| Ok(json!(p.snapshot_create(a.so("scene"), a.so("name").unwrap_or(""), a.so("kind").unwrap_or("hand"))?))),
            "snap.list" => self.with(|p| p.snapshots(a.so("scene"))),
            "snap.data" => self.with(|p| p.snapshot_data(a.s("id")?)),
            "snap.restore" => self.with(|p| p.snapshot_restore(a.s("id")?, a.s("scene")?)).and(ok),
            "snap.diff" => self.with(|p| {
                let scene = a.s("scene")?;
                let get = |p: &mut Project, k: &str| -> Result<Node> {
                    match a.so(k) {
                        Some(id) => {
                            let v = p.snapshot_data(id)?;
                            Ok(serde_json::from_value(if v.get("type").is_some() { v } else { v[scene]["doc"].clone() }).unwrap_or(Node::doc(vec![])))
                        }
                        None => p.scene_node(scene),
                    }
                };
                let (x, y) = (get(p, "a")?, get(p, "b")?);
                Ok(serde_json::to_value(diff::docs(&x, &y))?)
            }),
            "diff.words" => Ok(serde_json::to_value(diff::words(a.s("a")?, a.s("b")?))?),
            // ----------- Media ---------
            "media.add" => {
                let (name, d) = match a.so("path") {
                    Some(f) => (Path::new(f).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), std::fs::read(f).context("Datei kann nicht gelesen werden")?),
                    None => (a.so("name").unwrap_or("Datei").to_string(), a.data("data")?),
                };
                let mime = a.so("mime").map(String::from).unwrap_or(mime_of(&name).into());
                let sha = self.with(|p| p.media_add(&name, &mime, &d))?;
                Ok(json!({"sha": sha, "name": name, "mime": mime, "size": d.len(), "pixels": suite_docx::write::image_size(&d)}))
            }
            "media.get" => {
                let (n, m, d) = self.with(|p| p.media_get(a.s("sha")?))?;
                Ok(json!({"name": n, "mime": m, "data": B64.encode(d)}))
            }
            "media.list" => self.with(|p| Ok(json!(p.media_list()?.into_iter().map(|(s, n, m, z)| json!({"sha": s, "name": n, "mime": m, "size": z})).collect::<Vec<_>>()))),
            "index.text" => self.with(|p| p.index_text(a.s("ref")?, a.so("kind").unwrap_or("datei"), a.so("title").unwrap_or(""), a.s("body")?)).and(ok),
            // ---------- Style ---------
            "style.focus" => {
                let lang = a.so("lang").unwrap_or("de").to_string();
                let kind = a.s("kind")?.to_string();
                self.with(|p| {
                    let mut o = Map::new();
                    for i in a.ids("ids") {
                        let b: Vec<String> = p.scene_node(&i)?.textblocks().iter().map(|b| b.plain_masked()).collect();
                        o.insert(i, json!(suite_style::focus(&b, &lang, &kind)));
                    }
                    Ok(Value::Object(o))
                })
            }
            "style.analyze" => {
                let mut o: suite_style::Opts = serde_json::from_value(a.v("opts").clone()).unwrap_or_default();
                // Names from the codex are not repeat errors
                for e in self.with(|p| Ok(p.collection("codex")))?.as_object().into_iter().flat_map(|m| m.values()) {
                    for w in [&e["name"], &e["aliases"]].iter().filter_map(|x| x.as_str()).flat_map(|s| s.split([' ', ',', ';'])).filter(|w| w.chars().count() > 2) {
                        let w = w.to_lowercase();
                        o.whitelist.extend([format!("{w}s"), w]);
                    }
                }
                let ids = a.ids("ids");
                let mut blocks = vec![];
                let mut map = vec![];
                self.with(|p| {
                    for i in &ids {
                        for (k, b) in p.scene_node(i)?.textblocks().iter().enumerate() {
                            blocks.push(b.plain_masked());
                            map.push((i.clone(), k));
                        }
                    }
                    Ok(())
                })?;
                let r = suite_style::analyze(&blocks, &o);
                let mut v = serde_json::to_value(&r)?;
                for (f, x) in r.findings.iter().zip(v["findings"].as_array_mut().unwrap()) {
                    let u: Vec<u16> = blocks[f.block].encode_utf16().skip(f.from).take((f.to - f.from).min(120)).collect();
                    x["word"] = json!(String::from_utf16_lossy(&u));
                    // The sentence all around to understand the place in a list
                    let all: Vec<u16> = blocks[f.block].encode_utf16().collect();
                    let (a, b) = (f.from.min(all.len()), f.to.min(all.len()));
                    let vor = String::from_utf16_lossy(&all[a.saturating_sub(70)..a]);
                    let nach = String::from_utf16_lossy(&all[b..(b + 80).min(all.len())]);
                    let vor = if a > 70 { vor.split_once(' ').map(|x| format!("… {}", x.1)).unwrap_or(vor) } else { vor };
                    let nach = if b + 80 < all.len() { nach.rsplit_once(' ').map(|x| format!("{} …", x.0)).unwrap_or(nach) } else { nach };
                    x["um"] = json!([vor, nach]);
                }
                v["blocks"] = json!(map);
                Ok(v)
            }
            "style.frequencies" => {
                let t = self.with(|p| {
                    let mut v = vec![];
                    for (_, m) in p.manuscript(false)? {
                        v.push(p.scene_node(m["id"].as_str().unwrap_or(""))?.plain());
                    }
                    Ok(v)
                })?;
                let lang = a.so("lang").unwrap_or("de");
                let mut l = suite_style::frequencies(&t, lang, a.i("top", 200) as usize);
                if let Some(d) = grammar::german().filter(|_| lang.starts_with("de")) {
                    // Names do not know the lexicon, and they usually stand without an article: "Natalie went, but "the pocket watch"
                    let mut n: std::collections::HashMap<String, (usize, usize)> = l.iter().filter(|x| !x.name && x.word.starts_with(char::is_uppercase) && d.unbekannt(&x.word) && d.unbekannt(&x.word.to_lowercase())).map(|x| (x.word.clone(), (0, 0))).collect();
                    for x in &t {
                        let mut davor = String::new();
                        for w in x.split(|c: char| c.is_whitespace() || "»«„“”‚‘,.;:!?()".contains(c)).filter(|w| !w.is_empty()) {
                            if let Some(e) = n.get_mut(w) {
                                e.0 += 1;
                                let v = davor.as_str();
                                e.1 += (v.starts_with(char::is_lowercase) && (["im", "am", "zum", "zur", "vom", "beim", "ins", "das", "ein", "kein", "mein", "dein", "sein", "ihr", "unser", "euer"].contains(&v) || ["e", "en", "em", "er", "es"].iter().any(|k| v.ends_with(k)) && !["und", "aber", "oder", "wie", "wenn", "neben", "gegen", "zwischen", "hatte", "habe", "sagte", "fragte", "rief"].contains(&v) && !v.ends_with("te") && !v.ends_with("ten"))) as usize;
                            }
                            davor = w.to_string();
                        }
                    }
                    l.iter_mut().for_each(|x| x.name |= n.get(&x.word).is_some_and(|e| e.0 > 0 && e.1 * 3 < e.0));
                }
                Ok(json!(l))
            }
            // Remove color of a revision run, the text remains
            "pass.clear" => self.with(|p| {
                let lv = a.i("level", 0);
                let mut v = vec![];
                for (_, m) in p.manuscript(false)? {
                    let id = m["id"].as_str().unwrap_or("").to_string();
                    let mut n = p.scene_node(&id)?;
                    let mut hit = false;
                    n.walk_mut(&mut |x| {
                        let k = x.marks.len();
                        x.marks.retain(|m| !(m.kind == "revision" && (lv == 0 || m.attrs.get("level").and_then(|l| l.as_i64()) == Some(lv))));
                        hit |= x.marks.len() != k;
                    });
                    if hit {
                        n.normalize();
                        v.push((id, n));
                    }
                }
                let c: Vec<String> = v.iter().map(|x| x.0.clone()).collect();
                p.set_scenes("Durchgang abschließen", v)?;
                Ok(json!(c))
            }),
            // Places of all passages, per scene
            "pass.list" => self.with(|p| {
                let mut o = vec![];
                for (_, m) in p.manuscript(false)? {
                    let id = m["id"].as_str().unwrap_or("").to_string();
                    let l = suite_core::revise::passes(&p.scene_node(&id)?);
                    if !l.is_empty() {
                        o.push(json!({"id": id, "spots": l}));
                    }
                }
                Ok(json!(o))
            }),
            // Accept to clear color or reject to delete text. spots identifies positions in a scene, otherwise process entire passes.
            "pass.resolve" => self.with(|p| {
                let (lv, acc) = (a.i("level", 0), a.b("accept"));
                let only: Option<Vec<(usize, String)>> = a.0["spots"].as_array().map(|v| v.iter().map(|x| (x["index"].as_u64().unwrap_or(u64::MAX) as usize, x["text"].as_str().unwrap_or("").to_string())).collect());
                let mut v = vec![];
                for i in a.ids("ids") {
                    let n = p.scene_node(&i)?;
                    let r = suite_core::revise::resolve_passes(&n, &|k, s| match &only {
                        // The text must still be the same, otherwise the scene has changed by now
                        Some(o) => o.iter().any(|x| x.0 == k && x.1 == s.text).then_some(acc),
                        None => (lv == 0 || s.level == lv).then_some(acc),
                    });
                    if r != n {
                        v.push((i, r));
                    }
                }
                let c = v.iter().map(|x| x.0.clone()).collect::<Vec<_>>();
                p.set_scenes(if acc { "Durchgang annehmen" } else { "Durchgang verwerfen" }, v)?;
                Ok(json!(c))
            }),
            "style.grammar" => Ok(suite_english::check(a.s("text")?, a.b("us"))),
            "style.categories" => Ok(json!(suite_style::CATEGORIES)),
            _ => {
                if let Some(c) = cmd.strip_prefix("import.") {
                    return self.import(c, &a);
                }
                if let Some(c) = cmd.strip_prefix("netz.") {
                    return self.netz(c, &a);
                }
                if let Some(c) = cmd.strip_prefix("werkbank.") {
                    return self.werkbank(c, &a);
                }
                if let Some(c) = cmd.strip_prefix("einstellungen.") {
                    return self.einstellungen(c, &a);
                }
                if let Some(c) = cmd.strip_prefix("schriften.") {
                    return self.schriften(c, &a);
                }
                if let Some(c) = cmd.strip_prefix("buecher.") {
                    return self.buecher(c, &a);
                }
                if let Some(c) = cmd.strip_prefix("vergleich.") {
                    return self.vergleich(c, &a);
                }
                if let Some(c) = cmd.strip_prefix("export.") {
                    return self.export(c, &a);
                }
                if let Some(c) = cmd.strip_prefix("conflict.") {
                    return self.conflict(c, &a);
                }
                if let Some(c) = cmd.strip_prefix("meta.") {
                    return self.meldung(c, &a);
                }
                if let Some(c) = cmd.strip_prefix("phone.") {
                    return self.phone(c, &a);
                }
                if let Some(c) = cmd.strip_prefix("log.") {
                    return self.protokoll(c, &a);
                }
                if let Some(c) = cmd.strip_prefix("katalog.") {
                    return self.katalog(c, &a);
                }
                if let Some(c) = cmd.strip_prefix("preview.") {
                    return self.preview(c, &a);
                }
                if let Some(c) = cmd.strip_prefix("recover.") {
                    return self.recover(c, &a);
                }
                if let Some(c) = cmd.strip_prefix("layout.") {
                    return self.layout(c, &a);
                }
                if let Some(c) = cmd.strip_prefix("web.") {
                    return self.web(c, &a);
                }
                if let Some(c) = cmd.strip_prefix("series.") {
                    return self.series(c, &a);
                }
                if let Some(c) = cmd.strip_prefix("reader.") {
                    return self.reader(c, &a);
                }
                if let Some(c) = cmd.strip_prefix("bridge.") {
                    return self.bridge(c, &a);
                }
                if let Some(c) = cmd.strip_prefix("grammar.") {
                    return self.grammar(c, &a);
                }
                if let Some(c) = cmd.strip_prefix("voice.") {
                    return self.voice(c, &a);
                }
                if let Some(c) = cmd.strip_prefix("spell.") {
                    return self.spell(c, &a);
                }
                if let Some(c) = cmd.strip_prefix("update.") {
                    return self.update(c, &a);
                }
                if let Some(c) = cmd.strip_prefix("license.") {
                    return self.license(c, &a);
                }
                if let Some(c) = cmd.strip_prefix("sync.") {
                    return self.sync(c, &a);
                }
                bail!("Unbekannter Befehl: {cmd}")
            }
        }
    }
    fn open_set(&self, p: Project) -> Result<Value> {
        let t = p.collection_get("settings", "project")["title"].as_str().unwrap_or("Ohne Titel").to_string();
        self.remember(&p.dir, &t)?;
        self.hold(&p.dir, p.read_only);
        p.track_day().ok();
        let v = self.state(&p)?;
        let mut g = self.lock();
        g.word = None;
        g.p = Some(p);
        Ok(v)
    }
}
fn home() -> String {
    let h = std::env::var("USERPROFILE").or(std::env::var("HOME")).unwrap_or_default();
    for d in ["Documents", "Dokumente"] {
        if Path::new(&h).join(d).is_dir() {
            return Path::new(&h).join(d).to_string_lossy().into_owned();
        }
    }
    h
}
fn free_dir(parent: &Path, title: &str) -> PathBuf {
    let safe: String = title.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { '_' }).take(80).collect();
    let safe = safe.trim().trim_end_matches('.').to_string();
    let mut d = parent.join(&safe);
    let mut i = 2;
    while d.exists() {
        d = parent.join(format!("{safe} {i}"));
        i += 1;
    }
    d
}
