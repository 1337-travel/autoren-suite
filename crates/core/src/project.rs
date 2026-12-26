//! Ein Buchprojekt: Ordner mit `projekt.db` (SQLite, WAL) und `media/`.
//!
//! Regeln (siehe Masterplan 7.4):
//! 1. Loro bestimmt, welche Szenen es gibt. Text ohne Baumknoten wird wiederhergestellt, nie gelöscht.
//! 2. Jede Änderung wird vor der Rückmeldung in SQLite geschrieben.
//! 3. Aktionen über beide CRDTs laufen in einer Transaktion und sind als Ganzes rückgängig zu machen.
use crate::doc::{count, Node, Stats};
use crate::ydoc;
use anyhow::{anyhow, bail, Context, Result};
use loro::{ExportMode, LoroDoc, LoroMap, LoroTree, LoroValue, ToJson, TreeID, TreeParentId, UndoManager, VersionVector};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use yrs::{Doc, ReadTxn, StateVector, Transact};

pub const FORMAT_VERSION: i64 = 1;
const COMPACT_AFTER: i64 = 150;

pub fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
pub fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()[..16].to_string()
}

#[derive(Default)]
struct UndoStep {
    loro: bool,
    /// (Szene, Inhalt vorher, Inhalt nachher)
    scenes: Vec<(String, Node, Node)>,
    label: String,
}

pub struct Project {
    pub dir: PathBuf,
    db: Connection,
    loro: LoroDoc,
    undo: UndoManager,
    saved_vv: VersionVector,
    ids: HashMap<String, TreeID>,
    scenes: HashMap<String, Doc>,
    done: Vec<UndoStep>,
    undone: Vec<UndoStep>,
    pub read_only: bool,
    /// Auf eigenen Wunsch nur zum Lesen geöffnet
    viewing: bool,
    last_backup: i64,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS structure(id INTEGER PRIMARY KEY, kind TEXT NOT NULL, data BLOB NOT NULL, ts INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS scene_updates(id INTEGER PRIMARY KEY, scene TEXT NOT NULL, data BLOB NOT NULL, ts INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS scene_updates_scene ON scene_updates(scene, id);
CREATE TABLE IF NOT EXISTS scene_state(scene TEXT PRIMARY KEY, data BLOB, words INTEGER NOT NULL DEFAULT 0, chars INTEGER NOT NULL DEFAULT 0, chars_ns INTEGER NOT NULL DEFAULT 0, updated INTEGER NOT NULL DEFAULT 0);
CREATE VIRTUAL TABLE IF NOT EXISTS fts USING fts5(ref UNINDEXED, kind UNINDEXED, title, body, tokenize='unicode61 remove_diacritics 0');
CREATE TABLE IF NOT EXISTS snapshots(id TEXT PRIMARY KEY, scene TEXT, name TEXT NOT NULL, kind TEXT NOT NULL, ts INTEGER NOT NULL, words INTEGER NOT NULL DEFAULT 0, data BLOB NOT NULL);
CREATE INDEX IF NOT EXISTS snapshots_scene ON snapshots(scene, ts);
CREATE TABLE IF NOT EXISTS media(sha TEXT PRIMARY KEY, name TEXT NOT NULL, mime TEXT NOT NULL, size INTEGER NOT NULL, ts INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS exports(id TEXT PRIMARY KEY, kind TEXT NOT NULL, ts INTEGER NOT NULL, data BLOB NOT NULL);
CREATE TABLE IF NOT EXISTS day_words(day TEXT PRIMARY KEY, start INTEGER NOT NULL, last INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS log(id INTEGER PRIMARY KEY, ts INTEGER NOT NULL, action TEXT NOT NULL);
";

/// Erkennt Ordner bekannter Cloud-Dienste.
pub fn cloud_folder(p: &Path) -> Option<&'static str> {
    for c in p.components() {
        let s = c.as_os_str().to_string_lossy().to_lowercase();
        for (pat, name) in [
            ("onedrive", "OneDrive"),
            ("dropbox", "Dropbox"),
            ("iclouddrive", "iCloud"),
            ("icloud drive", "iCloud"),
            ("mobile documents", "iCloud"),
            ("google drive", "Google Drive"),
            ("googledrive", "Google Drive"),
            ("my drive", "Google Drive"),
            ("nextcloud", "Nextcloud"),
        ] {
            if s.starts_with(pat) {
                return Some(name);
            }
        }
    }
    None
}

fn compress(b: &[u8]) -> Result<Vec<u8>> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    z.start_file("d", zip::write::SimpleFileOptions::default())?;
    z.write_all(b)?;
    Ok(z.finish()?.into_inner())
}
fn decompress(b: &[u8]) -> Result<Vec<u8>> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(b))?;
    let mut v = Vec::new();
    z.by_index(0)?.read_to_end(&mut v)?;
    Ok(v)
}

fn json_to_loro(v: &Value) -> LoroValue {
    LoroValue::from(v.clone())
}

fn node_defaults(kind: &str, title: &str) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("id".into(), json!(new_id()));
    m.insert("kind".into(), json!(kind));
    m.insert("title".into(), json!(title));
    m.insert("compile".into(), json!(true));
    m.insert("created".into(), json!(now()));
    m
}

impl Project {
    pub fn create(dir: &Path, title: &str, archetype: &str, lang: &str) -> Result<Project> {
        if dir.join("projekt.db").exists() {
            bail!("In diesem Ordner liegt schon ein Projekt.");
        }
        std::fs::create_dir_all(dir.join("media")).context("Ordner konnte nicht angelegt werden")?;
        let mut p = Self::open_inner(dir, true)?;
        p.set_meta("created", &now().to_string())?;
        p.set_meta("project_id", &new_id())?;
        p.collection_put("settings", "project", &json!({"title": title, "archetype": archetype, "lang": lang, "author": "", "subtitle": ""}), false)?;
        let part = |k: &str| if lang == "de" { match k { "ch" => "Kapitel 1", "sc" => "Erste Szene", _ => "Manuskript" } } else { match k { "ch" => "Chapter 1", "sc" => "First scene", _ => "Manuscript" } };
        let root = p.node_create(None, None, "manuscript", part("ms"), &json!({}))?;
        let ch = p.node_create(Some(&root), None, "chapter", part("ch"), &json!({}))?;
        p.node_create(Some(&ch), None, "scene", part("sc"), &json!({}))?;
        p.done.clear();
        p.undo.clear();
        Ok(p)
    }

    /// Leeres Projekt für ein zweites Gerät; der Inhalt kommt aus dem Abgleich.
    pub fn create_blank(dir: &Path) -> Result<Project> {
        if dir.join("projekt.db").exists() {
            bail!("In diesem Ordner liegt schon ein Projekt.");
        }
        std::fs::create_dir_all(dir.join("media"))?;
        let p = Self::open_inner(dir, true)?;
        p.set_meta("created", &now().to_string())?;
        Ok(p)
    }

    pub fn open(dir: &Path) -> Result<Project> {
        if !dir.join("projekt.db").exists() {
            bail!("Hier liegt kein Projekt: {}", dir.display());
        }
        Self::open_inner(dir, false).map_err(|e| match e.downcast_ref::<rusqlite::Error>().and_then(|x| x.sqlite_error_code()) {
            Some(rusqlite::ErrorCode::DatabaseCorrupt | rusqlite::ErrorCode::NotADatabase) => anyhow!("Die Projektdatei ist beschädigt: {e}"),
            _ => e,
        })
    }

    fn open_inner(dir: &Path, fresh: bool) -> Result<Project> {
        let db = Connection::open(dir.join("projekt.db"))?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        let cloud = cloud_folder(dir).is_some();
        let mode = if cloud { "DELETE" } else { "WAL" };
        let _: String = db.query_row(&format!("PRAGMA journal_mode={mode}"), [], |r| r.get(0))?;
        db.execute_batch("PRAGMA synchronous=FULL; PRAGMA foreign_keys=ON; PRAGMA temp_store=MEMORY;")?;
        if !fresh {
            // Lieber gleich auf die Sicherung zeigen als mit halben Daten weiterarbeiten
            let ok: String = db.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
            if ok != "ok" {
                bail!("Die Projektdatei ist beschädigt: {ok}");
            }
        }
        let has_meta: bool = db.query_row("SELECT count(*) FROM sqlite_master WHERE name='meta'", [], |r| r.get::<_, i64>(0))? > 0;
        let version: Option<i64> = if has_meta {
            db.query_row("SELECT value FROM meta WHERE key='format'", [], |r| r.get::<_, String>(0)).optional()?.and_then(|v| v.parse().ok())
        } else {
            None
        };
        let read_only = version.is_some_and(|v| v > FORMAT_VERSION);
        if !fresh && version.is_none() {
            bail!("Die Projektdatei ist beschädigt: keine gültige Formatkennung");
        }
        if !read_only {
            db.execute_batch(SCHEMA)?;
            if version.is_none() {
                db.execute("INSERT INTO meta VALUES('format',?1)", [FORMAT_VERSION.to_string()])?;
            }
        }
        std::fs::create_dir_all(dir.join("media")).ok();

        let loro = LoroDoc::new();
        loro.get_tree("binder").enable_fractional_index(0);
        {
            let snap: Option<(i64, Vec<u8>)> =
                db.query_row("SELECT id,data FROM structure WHERE kind='snapshot' ORDER BY id DESC LIMIT 1", [], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
            let from = snap.as_ref().map(|s| s.0).unwrap_or(0);
            if let Some((_, d)) = &snap {
                loro.import(d).map_err(|e| anyhow!("Projektstruktur beschädigt: {e}"))?;
            }
            let mut st = db.prepare("SELECT data FROM structure WHERE kind='update' AND id>?1 ORDER BY id")?;
            for d in st.query_map([from], |r| r.get::<_, Vec<u8>>(0))? {
                loro.import(&d?).map_err(|e| anyhow!("Projektstruktur beschädigt: {e}"))?;
            }
        }
        let mut undo = UndoManager::new(&loro);
        undo.set_merge_interval(0);
        undo.set_max_undo_steps(300);
        let mut p = Project {
            dir: dir.to_path_buf(),
            saved_vv: loro.oplog_vv(),
            db,
            loro,
            undo,
            ids: HashMap::new(),
            scenes: HashMap::new(),
            done: vec![],
            undone: vec![],
            read_only,
            viewing: false,
            last_backup: 0,
        };
        p.reindex_ids();
        if !fresh && !read_only {
            p.recover_orphans()?;
        }
        Ok(p)
    }

    pub fn view_only(&mut self) {
        self.read_only = true;
        self.viewing = true;
    }
    fn writable(&self) -> Result<()> {
        if self.viewing {
            bail!("Das Projekt ist nur zum Lesen geöffnet.");
        }
        if self.read_only {
            bail!("Dieses Projekt stammt aus einer neueren Programmversion und ist nur lesbar.");
        }
        Ok(())
    }

    // ---------- Metadaten ----------
    pub fn meta(&self, k: &str) -> Option<String> {
        self.db.query_row("SELECT value FROM meta WHERE key=?1", [k], |r| r.get(0)).ok()
    }
    pub fn set_meta(&self, k: &str, v: &str) -> Result<()> {
        self.db.execute("INSERT INTO meta VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=?2", [k, v])?;
        Ok(())
    }

    // ---------- Struktur ----------
    fn tree(&self) -> LoroTree {
        self.loro.get_tree("binder")
    }
    fn node_meta(&self, t: TreeID) -> Map<String, Value> {
        self.tree().get_meta(t).ok().and_then(|m| m.get_deep_value().to_json_value().as_object().cloned()).unwrap_or_default()
    }
    fn reindex_ids(&mut self) {
        self.ids.clear();
        let tree = self.tree();
        for t in tree.nodes() {
            if tree.is_node_deleted(&t).unwrap_or(true) {
                continue;
            }
            if let Some(id) = self.node_meta(t).get("id").and_then(|v| v.as_str()) {
                self.ids.insert(id.to_string(), t);
            }
        }
    }
    fn tid(&self, id: &str) -> Result<TreeID> {
        self.ids.get(id).copied().ok_or_else(|| anyhow!("Element nicht gefunden: {id}"))
    }

    fn persist_loro(&mut self) -> Result<()> {
        self.loro.commit();
        let vv = self.loro.oplog_vv();
        if vv == self.saved_vv {
            return Ok(());
        }
        let d = self.loro.export(ExportMode::updates(&self.saved_vv)).map_err(|e| anyhow!("{e}"))?;
        self.db.execute("INSERT INTO structure(kind,data,ts) VALUES('update',?1,?2)", params![d, now()])?;
        self.saved_vv = vv;
        let n: i64 = self.db.query_row(
            "SELECT count(*) FROM structure WHERE kind='update' AND id>(SELECT coalesce(max(id),0) FROM structure WHERE kind='snapshot')",
            [],
            |r| r.get(0),
        )?;
        if n > COMPACT_AFTER {
            let s = self.loro.export(ExportMode::Snapshot).map_err(|e| anyhow!("{e}"))?;
            self.db.execute("INSERT INTO structure(kind,data,ts) VALUES('snapshot',?1,?2)", params![s, now()])?;
            self.db.execute("DELETE FROM structure WHERE id<(SELECT max(id) FROM structure WHERE kind='snapshot')", [])?;
        }
        Ok(())
    }

    /// Führt eine Änderung an der Struktur aus und speichert sie als einen Rückgängig-Schritt.
    fn change<T>(&mut self, label: &str, f: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        self.change_with(label, vec![], f)
    }
    fn change_with<T>(&mut self, label: &str, texts: Vec<(String, Node)>, f: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        self.writable()?;
        self.loro.commit();
        self.undo.record_new_checkpoint().ok();
        let before = self.loro.oplog_vv();
        self.db.execute_batch("SAVEPOINT aktion")?;
        let r = (|| {
            let mut steps = vec![];
            for (id, new) in texts {
                let old = self.scene_node(&id)?;
                self.write_scene_node(&id, &new)?;
                steps.push((id, old, new));
            }
            let r = f(self)?;
            self.persist_loro()?;
            Ok::<_, anyhow::Error>((r, steps))
        })();
        match r {
            Ok((r, scenes)) => {
                self.db.execute_batch("RELEASE aktion")?;
                let loro = self.loro.oplog_vv() != before;
                self.done.push(UndoStep { loro, scenes, label: label.into() });
                if self.done.len() > 300 {
                    self.done.remove(0);
                }
                self.undone.clear();
                self.reindex_ids();
                Ok(r)
            }
            Err(e) => {
                self.db.execute_batch("ROLLBACK TO aktion; RELEASE aktion").ok();
                self.scenes.clear();
                self.loro.commit();
                if self.loro.oplog_vv() != before {
                    self.reload_structure()?;
                }
                Err(e)
            }
        }
    }

    fn removed(&self) -> HashSet<String> {
        self.meta("entfernt").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    /// Nach einem Fehler mitten in einer Aktion: Struktur wieder so laden, wie sie gespeichert ist.
    fn reload_structure(&mut self) -> Result<()> {
        let loro = LoroDoc::new();
        loro.get_tree("binder").enable_fractional_index(0);
        let mut st = self.db.prepare("SELECT data FROM structure WHERE id>=(SELECT coalesce(max(id),0) FROM structure WHERE kind='snapshot') ORDER BY id")?;
        for d in st.query_map([], |r| r.get::<_, Vec<u8>>(0))? {
            loro.import(&d?).map_err(|e| anyhow!("{e}"))?;
        }
        drop(st);
        let mut undo = UndoManager::new(&loro);
        undo.set_merge_interval(0);
        undo.set_max_undo_steps(300);
        self.saved_vv = loro.oplog_vv();
        self.loro = loro;
        self.undo = undo;
        self.done.clear();
        self.undone.clear();
        self.scenes.clear();
        self.reindex_ids();
        Ok(())
    }

    pub fn undo(&mut self) -> Result<Option<Value>> {
        self.step(true)
    }
    pub fn redo(&mut self) -> Result<Option<Value>> {
        self.step(false)
    }
    fn step(&mut self, back: bool) -> Result<Option<Value>> {
        self.writable()?;
        let Some(s) = (if back { self.done.pop() } else { self.undone.pop() }) else { return Ok(None) };
        let had: HashSet<String> = self.ids.keys().cloned().collect();
        self.db.execute_batch("SAVEPOINT aktion")?;
        if s.loro {
            if back { self.undo.undo() } else { self.undo.redo() }.map_err(|e| anyhow!("{e}"))?;
        }
        let mut changed = vec![];
        for (id, old, new) in &s.scenes {
            self.write_scene_node(id, if back { old } else { new })?;
            changed.push(id.clone());
        }
        self.persist_loro()?;
        self.reindex_ids();
        // Bewusst Rückgängiggemachtes gilt beim nächsten Öffnen nicht als verlorene Szene
        let mut gone = self.removed();
        let n = gone.len();
        gone.extend(had.into_iter().filter(|i| !self.ids.contains_key(i)));
        gone.retain(|i| !self.ids.contains_key(i));
        if gone.len() != n || back {
            self.set_meta("entfernt", &serde_json::to_string(&gone)?)?;
        }
        self.db.execute_batch("RELEASE aktion")?;
        let label = s.label.clone();
        if back { self.undone.push(s) } else { self.done.push(s) }
        Ok(Some(json!({"label": label, "scenes": changed})))
    }

    fn put_meta(map: &LoroMap, patch: &Map<String, Value>) -> Result<()> {
        for (k, v) in patch {
            if v.is_null() {
                map.delete(k).ok();
            } else if map.get_deep_value().to_json_value().get(k) != Some(v) {
                map.insert(k, json_to_loro(v)).map_err(|e| anyhow!("{e}"))?;
            }
        }
        Ok(())
    }

    fn create_raw(&mut self, parent: Option<&str>, index: Option<usize>, kind: &str, title: &str, extra: &Value) -> Result<String> {
        let tree = self.tree();
        let par = match parent {
            Some(p) => TreeParentId::Node(self.tid(p)?),
            None => TreeParentId::Root,
        };
        let n = tree.children_num(par).unwrap_or(0);
        let t = match index {
            Some(i) if i < n => tree.create_at(par, i),
            _ => tree.create(par),
        }
        .map_err(|e| anyhow!("{e}"))?;
        let mut m = node_defaults(kind, title);
        if let Some(o) = extra.as_object() {
            for (k, v) in o {
                m.insert(k.clone(), v.clone());
            }
        }
        let id = m["id"].as_str().unwrap_or_default().to_string();
        Self::put_meta(&tree.get_meta(t).map_err(|e| anyhow!("{e}"))?, &m)?;
        self.ids.insert(id.clone(), t);
        Ok(id)
    }

    pub fn node_create(&mut self, parent: Option<&str>, index: Option<usize>, kind: &str, title: &str, extra: &Value) -> Result<String> {
        self.change("Anlegen", |p| p.create_raw(parent, index, kind, title, extra))
    }
    pub fn node_update(&mut self, ids: &[String], patch: &Value) -> Result<()> {
        let patch = patch.as_object().cloned().unwrap_or_default();
        if patch.contains_key("id") {
            bail!("Die Kennung kann nicht geändert werden.");
        }
        self.change("Eigenschaften", |p| {
            for id in ids {
                let t = p.tid(id)?;
                Self::put_meta(&p.tree().get_meta(t).map_err(|e| anyhow!("{e}"))?, &patch)?;
            }
            Ok(())
        })?;
        if patch.contains_key("title") || patch.contains_key("synopsis") {
            for id in ids {
                self.index_scene(id).ok();
            }
        }
        Ok(())
    }
    pub fn node_move(&mut self, ids: &[String], parent: Option<&str>, index: usize) -> Result<()> {
        self.change("Verschieben", |p| {
            let par = match parent {
                Some(x) => TreeParentId::Node(p.tid(x)?),
                None => TreeParentId::Root,
            };
            let tree = p.tree();
            let mut idx = index;
            for id in ids {
                let t = p.tid(id)?;
                let kids = tree.children(par).unwrap_or_default();
                let cur = kids.iter().position(|k| *k == t);
                // Index bezieht sich auf die Liste mit dem alten Eintrag
                let target = match cur {
                    Some(c) if c < idx => idx - 1,
                    _ => idx,
                };
                let max = if cur.is_some() { kids.len() - 1 } else { kids.len() };
                tree.mov_to(t, par, target.min(max)).map_err(|_| anyhow!("Ein Ordner kann nicht in sich selbst verschoben werden."))?;
                idx = target.min(max) + 1;
            }
            Ok(())
        })
    }
    /// In den Papierkorb: bleibt 30 Tage erhalten.
    pub fn node_trash(&mut self, ids: &[String], on: bool) -> Result<()> {
        let v = if on { json!(now()) } else { Value::Null };
        self.node_update(ids, &json!({ "trashed": v }))
    }
    /// Endgültig entfernen, nur aus dem Papierkorb. Der letzte Text bleibt als Snapshot erhalten.
    pub fn purge_trash(&mut self, older_than_days: i64) -> Result<usize> {
        let limit = now() - older_than_days * 86_400_000;
        let mut gone = vec![];
        for (id, t) in &self.ids {
            if self.node_meta(*t).get("trashed").and_then(|v| v.as_i64()).is_some_and(|x| x <= limit) {
                gone.push(id.clone());
            }
        }
        let mut all = vec![];
        for id in &gone {
            self.descendants(id, &mut all);
        }
        for s in &all {
            self.snapshot_create(Some(s), "Vor endgültigem Löschen", "auto").ok();
        }
        self.change("Papierkorb leeren", |p| {
            for id in &gone {
                if let Ok(t) = p.tid(id) {
                    p.tree().delete(t).ok();
                }
            }
            for s in &all {
                p.db.execute("DELETE FROM fts WHERE ref=?1", [s])?;
                p.db.execute("DELETE FROM scene_updates WHERE scene=?1", [s])?;
                p.db.execute("DELETE FROM scene_state WHERE scene=?1", [s])?;
                p.scenes.remove(s);
            }
            Ok(())
        })?;
        self.done.clear();
        self.undo.clear();
        Ok(gone.len())
    }
    fn descendants(&self, id: &str, out: &mut Vec<String>) {
        out.push(id.to_string());
        if let Ok(t) = self.tid(id) {
            for c in self.tree().children(TreeParentId::Node(t)).unwrap_or_default() {
                if let Some(cid) = self.node_meta(c).get("id").and_then(|v| v.as_str()) {
                    self.descendants(cid, out);
                }
            }
        }
    }

    /// Ganzer Binder als verschachteltes JSON mit Wortzahlen.
    pub fn binder(&self) -> Result<Value> {
        let mut stats: HashMap<String, (i64, i64, i64)> = HashMap::new();
        let mut st = self.db.prepare("SELECT scene,words,chars,updated FROM scene_state")?;
        for r in st.query_map([], |r| Ok((r.get::<_, String>(0)?, (r.get(1)?, r.get(2)?, r.get(3)?))))? {
            let (k, v) = r?;
            stats.insert(k, v);
        }
        fn go(p: &Project, par: TreeParentId, stats: &HashMap<String, (i64, i64, i64)>) -> Vec<Value> {
            p.tree()
                .children(par)
                .unwrap_or_default()
                .into_iter()
                .map(|t| {
                    let mut m = p.node_meta(t);
                    let s = stats.get(m.get("id").and_then(|v| v.as_str()).unwrap_or("")).copied().unwrap_or_default();
                    m.insert("words".into(), json!(s.0));
                    m.insert("chars".into(), json!(s.1));
                    m.insert("updated".into(), json!(s.2));
                    m.insert("children".into(), Value::Array(go(p, TreeParentId::Node(t), stats)));
                    Value::Object(m)
                })
                .collect()
        }
        Ok(Value::Array(go(self, TreeParentId::Root, &stats)))
    }

    /// Alle nicht gelöschten Knoten in Lesereihenfolge: (Tiefe, Metadaten).
    pub fn linear(&self, only_compile: bool) -> Result<Vec<(usize, Map<String, Value>)>> {
        fn go(v: &[Value], d: usize, only: bool, out: &mut Vec<(usize, Map<String, Value>)>) {
            for n in v {
                let m = n.as_object().unwrap();
                if m.get("trashed").is_some_and(|t| !t.is_null()) {
                    continue;
                }
                if only && m.get("compile") == Some(&json!(false)) {
                    continue;
                }
                let mut c = m.clone();
                let kids = c.remove("children").unwrap_or(json!([]));
                out.push((d, c));
                go(kids.as_array().unwrap(), d + 1, only, out);
            }
        }
        let mut out = vec![];
        go(self.binder()?.as_array().unwrap(), 0, only_compile, &mut out);
        Ok(out)
    }

    /// Knoten des Manuskripts (ohne Notizen/Recherche), in Lesereihenfolge.
    pub fn manuscript(&self, only_compile: bool) -> Result<Vec<(usize, Map<String, Value>)>> {
        let all = self.linear(only_compile)?;
        let mut out = vec![];
        let mut inside = false;
        for (d, m) in all {
            if d == 0 {
                inside = m.get("kind").and_then(|k| k.as_str()) == Some("manuscript");
                continue;
            }
            if inside {
                out.push((d - 1, m));
            }
        }
        Ok(out)
    }

    /// Text ohne Knoten bekommt einen neuen Platz unter „Wiederhergestellte Szenen“.
    fn recover_orphans(&mut self) -> Result<()> {
        let mut st = self.db.prepare("SELECT DISTINCT scene FROM scene_updates UNION SELECT scene FROM scene_state")?;
        let have: Vec<String> = st.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
        drop(st);
        let gone = self.removed();
        let lost: Vec<String> = have.into_iter().filter(|s| !self.ids.contains_key(s) && !gone.contains(s)).collect();
        let mut keep = vec![];
        for id in lost {
            let n = self.load_scene(&id)?;
            if !ydoc::to_node(&n).plain().trim().is_empty() {
                keep.push(id);
            }
        }
        if keep.is_empty() {
            return Ok(());
        }
        self.change("Wiederherstellung", |p| {
            let folder = p.create_raw(None, None, "folder", "Wiederhergestellte Szenen", &json!({}))?;
            for id in &keep {
                p.create_raw(Some(&folder), None, "scene", "Wiederhergestellt", &json!({ "id": id }))?;
            }
            Ok(())
        })?;
        self.done.clear();
        Ok(())
    }

    // ---------- Sammlungen (Codex, Plot, Quellen, Kommentare …) ----------
    pub fn collection(&self, name: &str) -> Value {
        self.loro.get_map(format!("c:{name}").as_str()).get_deep_value().to_json_value()
    }
    pub fn collection_get(&self, name: &str, id: &str) -> Value {
        self.collection(name).get(id).cloned().unwrap_or(Value::Null)
    }
    pub fn collection_put(&mut self, name: &str, id: &str, patch: &Value, replace: bool) -> Result<String> {
        let id = if id.is_empty() { new_id() } else { id.to_string() };
        let mut patch = patch.as_object().cloned().ok_or_else(|| anyhow!("Ungültige Daten"))?;
        patch.insert("id".into(), json!(id));
        self.change("Bearbeiten", |p| {
            let root = p.loro.get_map(format!("c:{name}").as_str());
            if replace {
                if let Some(o) = p.collection_get(name, &id).as_object() {
                    for k in o.keys() {
                        patch.entry(k.clone()).or_insert(Value::Null);
                    }
                }
            }
            let m = root.ensure_mergeable_map(&id).map_err(|e| anyhow!("{e}"))?;
            Self::put_meta(&m, &patch)
        })?;
        Ok(id)
    }
    pub fn collection_delete(&mut self, name: &str, ids: &[String]) -> Result<()> {
        self.change("Löschen", |p| {
            let root = p.loro.get_map(format!("c:{name}").as_str());
            for id in ids {
                root.delete(id).ok();
            }
            Ok(())
        })
    }

    // ---------- Szenentext ----------
    fn load_scene(&self, id: &str) -> Result<Doc> {
        let d = ydoc::new_doc();
        if let Some(Some(b)) = self.db.query_row("SELECT data FROM scene_state WHERE scene=?1", [id], |r| r.get::<_, Option<Vec<u8>>>(0)).optional()? {
            ydoc::apply(&d, &b)?;
        }
        let mut st = self.db.prepare_cached("SELECT data FROM scene_updates WHERE scene=?1 ORDER BY id")?;
        for u in st.query_map([id], |r| r.get::<_, Vec<u8>>(0))? {
            ydoc::apply(&d, &u?)?;
        }
        Ok(d)
    }
    fn scene(&mut self, id: &str) -> Result<&Doc> {
        if !self.scenes.contains_key(id) {
            if self.scenes.len() > 60 {
                self.scenes.clear();
            }
            let d = self.load_scene(id)?;
            self.scenes.insert(id.to_string(), d);
        }
        Ok(&self.scenes[id])
    }
    /// Vollständiger Zustand für den Editor. `sv`: bekannter Stand des Editors.
    pub fn scene_state(&mut self, id: &str, sv: Option<&[u8]>) -> Result<Vec<u8>> {
        use yrs::updates::decoder::Decode;
        let d = self.scene(id)?;
        let sv = match sv {
            Some(b) => StateVector::decode_v1(b).map_err(|e| anyhow!("{e}"))?,
            None => StateVector::default(),
        };
        let u = d.transact().encode_state_as_update_v1(&sv);
        Ok(u)
    }
    /// Änderung aus dem Editor: erst speichern, dann bestätigen.
    /// Wie die Szene nach dieser Änderung aussähe, ohne sie anzunehmen.
    pub fn scene_preview(&mut self, id: &str, update: &[u8]) -> Result<Node> {
        let d = ydoc::new_doc();
        ydoc::apply(&d, &ydoc::full_state(self.scene(id)?))?;
        ydoc::apply(&d, update)?;
        Ok(ydoc::to_node(&d))
    }
    pub fn scene_update(&mut self, id: &str, update: &[u8]) -> Result<Stats> {
        self.writable()?;
        if !self.ids.contains_key(id) {
            bail!("Szene nicht gefunden: {id}");
        }
        ydoc::apply(self.scene(id)?, update)?;
        self.store_update(id, update)?;
        self.index_scene(id)
    }
    fn store_update(&mut self, id: &str, update: &[u8]) -> Result<()> {
        self.db.prepare_cached("INSERT INTO scene_updates(scene,data,ts) VALUES(?1,?2,?3)")?.execute(params![id, update, now()])?;
        let n: i64 = self.db.prepare_cached("SELECT count(*) FROM scene_updates WHERE scene=?1")?.query_row([id], |r| r.get(0))?;
        if n > COMPACT_AFTER {
            let full = ydoc::full_state(self.scene(id)?);
            self.db.execute_batch("SAVEPOINT verdichten")?;
            self.db.execute("INSERT INTO scene_state(scene,data) VALUES(?1,?2) ON CONFLICT(scene) DO UPDATE SET data=?2", params![id, full])?;
            self.db.execute("DELETE FROM scene_updates WHERE scene=?1", [id])?;
            self.db.execute_batch("RELEASE verdichten")?;
        }
        Ok(())
    }
    fn index_scene(&mut self, id: &str) -> Result<Stats> {
        let Some(t) = self.ids.get(id).copied() else { return Ok(Stats::default()) };
        let node = ydoc::to_node(self.scene(id)?);
        let text = node.plain();
        let s = count(&text);
        let m = self.node_meta(t);
        let title = m.get("title").and_then(|v| v.as_str()).unwrap_or("");
        let syn = m.get("synopsis").and_then(|v| v.as_str()).unwrap_or("");
        self.db
            .prepare_cached(
                "INSERT INTO scene_state(scene,words,chars,chars_ns,updated) VALUES(?1,?2,?3,?4,?5)
             ON CONFLICT(scene) DO UPDATE SET words=?2,chars=?3,chars_ns=?4,updated=?5",
            )?
            .execute(params![id, s.words as i64, s.chars as i64, s.chars_no_space as i64, now()])?;
        self.db.prepare_cached("DELETE FROM fts WHERE ref=?1 AND kind='scene'")?.execute([id])?;
        self.db.prepare_cached("INSERT INTO fts(ref,kind,title,body) VALUES(?1,'scene',?2,?3)")?.execute(params![id, title, format!("{syn}\n{text}")])?;
        Ok(s)
    }
    pub fn scene_node(&mut self, id: &str) -> Result<Node> {
        Ok(ydoc::to_node(self.scene(id)?))
    }
    fn write_scene_node(&mut self, id: &str, n: &Node) -> Result<()> {
        let mut n = n.clone();
        n.normalize();
        let up = ydoc::set_content(self.scene(id)?, &n);
        self.store_update(id, &up)?;
        self.index_scene(id)?;
        Ok(())
    }
    /// Texte mehrerer Szenen ersetzen, als ein Rückgängig-Schritt.
    pub fn set_scenes(&mut self, label: &str, texts: Vec<(String, Node)>) -> Result<()> {
        for (id, _) in &texts {
            self.tid(id)?;
        }
        self.change_with(label, texts, |_| Ok(()))
    }

    /// Szene an einem Block teilen. Der Rest wandert in eine neue Szene direkt dahinter.
    pub fn scene_split(&mut self, id: &str, block: usize, title: &str) -> Result<String> {
        let n = self.scene_node(id)?;
        if block == 0 || block >= n.content.len() {
            bail!("An dieser Stelle lässt sich die Szene nicht teilen.");
        }
        self.snapshot_create(Some(id), "Vor dem Teilen", "auto")?;
        let (a, b) = n.content.split_at(block);
        let (a, b) = (Node::doc(a.to_vec()), Node::doc(b.to_vec()));
        let t = self.tid(id)?;
        let mut m = self.node_meta(t);
        for k in ["id", "title", "synopsis", "created", "trashed"] {
            m.remove(k);
        }
        self.change_with("Szene teilen", vec![(id.to_string(), a)], |p| {
            let tree = p.tree();
            let parent = tree.parent(t);
            let pid = match parent {
                Some(TreeParentId::Node(x)) => p.node_meta(x).get("id").and_then(|v| v.as_str()).map(String::from),
                _ => None,
            };
            let idx = tree.children(parent.unwrap_or(TreeParentId::Root)).unwrap_or_default().iter().position(|x| *x == t).unwrap_or(0);
            let nid = p.create_raw(pid.as_deref(), Some(idx + 1), "scene", title, &Value::Object(m))?;
            p.write_scene_node(&nid, &b)?;
            Ok(nid)
        })
    }
    /// Szenen zusammenführen: alles in die erste, die übrigen in den Papierkorb.
    pub fn scene_merge(&mut self, ids: &[String]) -> Result<()> {
        if ids.len() < 2 {
            bail!("Zum Zusammenführen braucht es mindestens zwei Szenen.");
        }
        let mut all = vec![];
        for id in ids {
            self.tid(id)?;
            self.snapshot_create(Some(id), "Vor dem Zusammenführen", "auto")?;
            all.extend(self.scene_node(id)?.content);
        }
        self.change_with("Zusammenführen", vec![(ids[0].clone(), Node::doc(all))], |p| {
            for id in &ids[1..] {
                let t = p.tid(id)?;
                let mut m = Map::new();
                m.insert("trashed".into(), json!(now()));
                Self::put_meta(&p.tree().get_meta(t).map_err(|e| anyhow!("{e}"))?, &m)?;
            }
            Ok(())
        })
    }
    /// Mehrere neue Knoten mit Text in einem Schritt (Import).
    /// Eintrag: (Elternindex in dieser Liste oder None, Art, Titel, Extra, Text)
    /// Eingelesener Text ist nicht heute geschrieben: Er zählt nicht zum Tagesziel.
    pub fn import_nodes(&mut self, parent: Option<&str>, items: Vec<(Option<usize>, String, String, Value, Option<Node>)>) -> Result<Vec<String>> {
        self.track_day().ok();
        let before = self.total_words()?;
        let r = self.import_inner(parent, items)?;
        let added = self.total_words()? - before;
        let day = chrono::Local::now().format("%Y-%m-%d").to_string();
        self.db.execute("UPDATE day_words SET start=start+?1, last=last+?1 WHERE day=?2", params![added, day])?;
        Ok(r)
    }
    fn import_inner(&mut self, parent: Option<&str>, items: Vec<(Option<usize>, String, String, Value, Option<Node>)>) -> Result<Vec<String>> {
        self.change("Import", |p| {
            let mut ids: Vec<String> = vec![];
            for (par, kind, title, extra, text) in items {
                let pid = match par {
                    Some(i) => Some(ids.get(i).cloned().ok_or_else(|| anyhow!("Import: ungültige Reihenfolge"))?),
                    None => parent.map(String::from),
                };
                let id = p.create_raw(pid.as_deref(), None, &kind, &title, &extra)?;
                if let Some(n) = text {
                    p.write_scene_node(&id, &n)?;
                }
                ids.push(id);
            }
            Ok(ids)
        })
    }

    // ---------- Snapshots ----------
    pub fn snapshot_create(&mut self, scene: Option<&str>, name: &str, kind: &str) -> Result<String> {
        self.writable()?;
        let id = new_id();
        let (data, words) = match scene {
            Some(s) => {
                let n = self.scene_node(s)?;
                (serde_json::to_vec(&n)?, count(&n.plain()).words)
            }
            None => {
                let mut v = Map::new();
                let mut w = 0;
                for (_, m) in self.linear(false)? {
                    let sid = m["id"].as_str().unwrap_or("").to_string();
                    let n = self.scene_node(&sid)?;
                    if !n.content.is_empty() {
                        w += count(&n.plain()).words;
                        v.insert(sid, json!({"title": m.get("title"), "doc": n}));
                    }
                }
                (serde_json::to_vec(&v)?, w)
            }
        };
        self.db.execute(
            "INSERT INTO snapshots(id,scene,name,kind,ts,words,data) VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![id, scene, name, kind, now(), words as i64, compress(&data)?],
        )?;
        if let (Some(s), "auto") = (scene, kind) {
            self.db.execute(
                "DELETE FROM snapshots WHERE scene=?1 AND kind='auto' AND id NOT IN (SELECT id FROM snapshots WHERE scene=?1 AND kind='auto' ORDER BY ts DESC LIMIT 50)",
                [s],
            )?;
        }
        Ok(id)
    }
    pub fn snapshots(&self, scene: Option<&str>) -> Result<Value> {
        let mut st = self.db.prepare("SELECT id,scene,name,kind,ts,words FROM snapshots WHERE scene IS ?1 ORDER BY ts DESC, rowid DESC")?;
        let v: Vec<Value> = st
            .query_map([scene], |r| {
                Ok(json!({"id": r.get::<_, String>(0)?, "scene": r.get::<_, Option<String>>(1)?, "name": r.get::<_, String>(2)?,
                    "kind": r.get::<_, String>(3)?, "ts": r.get::<_, i64>(4)?, "words": r.get::<_, i64>(5)?}))
            })?
            .collect::<Result<_, _>>()?;
        Ok(Value::Array(v))
    }
    pub fn snapshot_data(&self, id: &str) -> Result<Value> {
        let b: Vec<u8> = self.db.query_row("SELECT data FROM snapshots WHERE id=?1", [id], |r| r.get(0)).context("Snapshot nicht gefunden")?;
        Ok(serde_json::from_slice(&decompress(&b)?)?)
    }
    pub fn snapshot_restore(&mut self, id: &str, scene: &str) -> Result<()> {
        let v = self.snapshot_data(id)?;
        let n: Node = if v.get("type").is_some() { serde_json::from_value(v)? } else { serde_json::from_value(v[scene]["doc"].clone()).context("Szene ist nicht in diesem Stand")? };
        self.snapshot_create(Some(scene), "Vor dem Wiederherstellen", "auto")?;
        self.set_scenes("Stand wiederherstellen", vec![(scene.to_string(), n)])
    }

    // ---------- Suche ----------
    pub fn search(&self, q: &str, limit: usize) -> Result<Value> {
        let words: Vec<String> = q.split_whitespace().map(|w| format!("\"{}\"*", w.replace('"', "\"\""))).collect();
        if words.is_empty() {
            return Ok(json!([]));
        }
        let mut st = self.db.prepare_cached(
            "SELECT ref,kind,title,snippet(fts,3,char(1),char(2),'…',14) FROM fts WHERE fts MATCH ?1 ORDER BY bm25(fts,0,0,4.0,1.0) LIMIT ?2",
        )?;
        let v: Vec<Value> = st
            .query_map(params![words.join(" "), limit as i64], |r| {
                Ok(json!({"ref": r.get::<_, String>(0)?, "kind": r.get::<_, String>(1)?, "title": r.get::<_, String>(2)?, "snippet": r.get::<_, String>(3)?}))
            })?
            .collect::<Result<_, _>>()?;
        Ok(Value::Array(v))
    }
    pub fn index_text(&self, rf: &str, kind: &str, title: &str, body: &str) -> Result<()> {
        self.db.execute("DELETE FROM fts WHERE ref=?1 AND kind=?2", [rf, kind])?;
        self.db.execute("INSERT INTO fts(ref,kind,title,body) VALUES(?1,?2,?3,?4)", [rf, kind, title, body])?;
        Ok(())
    }

    // ---------- Medien ----------
    pub fn media_add(&self, name: &str, mime: &str, data: &[u8]) -> Result<String> {
        self.writable()?;
        let sha = hex::encode(Sha256::digest(data));
        let f = self.media_path(&sha);
        if !f.exists() {
            let tmp = f.with_extension("tmp");
            std::fs::write(&tmp, data)?;
            std::fs::rename(&tmp, &f)?;
        }
        self.db.execute("INSERT OR IGNORE INTO media VALUES(?1,?2,?3,?4,?5)", params![sha, name, mime, data.len() as i64, now()])?;
        Ok(sha)
    }
    pub fn media_path(&self, sha: &str) -> PathBuf {
        let clean: String = sha.chars().filter(|c| c.is_ascii_hexdigit()).collect();
        self.dir.join("media").join(clean)
    }
    pub fn media_get(&self, sha: &str) -> Result<(String, String, Vec<u8>)> {
        let (n, m): (String, String) = self.db.query_row("SELECT name,mime FROM media WHERE sha=?1", [sha], |r| Ok((r.get(0)?, r.get(1)?))).context("Datei nicht gefunden")?;
        Ok((n, m, std::fs::read(self.media_path(sha))?))
    }

    pub fn media_list(&self) -> Result<Vec<(String, String, String, i64)>> {
        let mut st = self.db.prepare("SELECT sha,name,mime,size FROM media ORDER BY rowid")?;
        let v = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
        Ok(v)
    }

    // ---------- Export-Basisstände ----------
    pub fn export_save(&self, kind: &str, data: &Value) -> Result<String> {
        let id = new_id();
        self.db.execute("INSERT INTO exports VALUES(?1,?2,?3,?4)", params![id, kind, now(), compress(&serde_json::to_vec(data)?)?])?;
        Ok(id)
    }
    pub fn export_load(&self, id: &str) -> Result<Value> {
        let b: Vec<u8> = self.db.query_row("SELECT data FROM exports WHERE id=?1", [id], |r| r.get(0)).context("Exportstand nicht gefunden")?;
        Ok(serde_json::from_slice(&decompress(&b)?)?)
    }
    pub fn export_latest(&self, kind: &str) -> Option<String> {
        self.db.query_row("SELECT id FROM exports WHERE kind=?1 ORDER BY ts DESC, rowid DESC LIMIT 1", [kind], |r| r.get(0)).ok()
    }

    // ---------- Schreibstatistik ----------
    pub fn total_words(&self) -> Result<i64> {
        Ok(self.manuscript(false)?.iter().map(|(_, m)| m.get("words").and_then(|w| w.as_i64()).unwrap_or(0)).sum())
    }
    pub fn track_day(&self) -> Result<Value> {
        let day = chrono::Local::now().format("%Y-%m-%d").to_string();
        let w = self.total_words()?;
        let prev: Option<i64> = self.db.query_row("SELECT last FROM day_words WHERE day<?1 ORDER BY day DESC LIMIT 1", [&day], |r| r.get(0)).optional()?;
        if !self.read_only {
        self.db.execute(
            "INSERT INTO day_words VALUES(?1,?2,?3) ON CONFLICT(day) DO UPDATE SET last=?3",
            params![day, prev.unwrap_or(if self.meta("tracked").is_some() { w } else { 0 }), w],
        )?;
        self.set_meta("tracked", "1")?;
        }
        let mut st = self.db.prepare("SELECT day,start,last FROM day_words ORDER BY day DESC LIMIT 400")?;
        let v: Vec<Value> = st
            .query_map([], |r| Ok(json!({"day": r.get::<_, String>(0)?, "words": r.get::<_, i64>(2)? - r.get::<_, i64>(1)?, "total": r.get::<_, i64>(2)?})))?
            .collect::<Result<_, _>>()?;
        Ok(json!({"total": w, "days": v}))
    }

    // ---------- Suchen und Ersetzen im ganzen Projekt ----------
    /// `apply=false` liefert nur die Vorschau.
    pub fn refactor(&mut self, find: &str, replace: &str, regex: bool, case: bool, whole: bool, with_meta: bool, scenes: Option<Vec<String>>, apply: bool) -> Result<Value> {
        if find.is_empty() {
            bail!("Der Suchtext ist leer.");
        }
        let mut pat = if regex { find.to_string() } else { fancy_regex::escape(find).to_string() };
        if whole {
            pat = format!(r"(?<!\w)(?:{pat})(?!\w)");
        }
        if !case {
            pat = format!("(?i){pat}");
        }
        let re = fancy_regex::Regex::new(&pat).map_err(|e| anyhow!("Ungültiger Suchausdruck: {e}"))?;
        let rep = if regex { replace.to_string() } else { replace.replace('$', "$$") };
        let only: Option<HashSet<String>> = scenes.map(|v| v.into_iter().collect());
        let mut hits = vec![];
        let mut total = 0usize;
        let mut texts = vec![];
        let mut metas: Vec<(String, Map<String, Value>)> = vec![];
        for (_, m) in self.linear(false)? {
            let id = m["id"].as_str().unwrap_or("").to_string();
            if only.as_ref().is_some_and(|o| !o.contains(&id)) {
                continue;
            }
            let title = m.get("title").and_then(|t| t.as_str()).unwrap_or("").to_string();
            let mut n = self.scene_node(&id)?;
            let mut cnt = 0;
            replace_in_blocks(&mut n, &re, &rep, &mut 0, &mut |before, hit, after, new, at| {
                cnt += 1;
                if hits.len() < 500 {
                    hits.push(json!({"scene": id, "title": title, "field": "text", "before": before, "hit": hit, "after": after, "new": new, "block": at.0, "from": at.1, "to": at.2}));
                }
            })?;
            if cnt > 0 {
                total += cnt;
                texts.push((id.clone(), n));
            }
            if with_meta {
                let mut patch = Map::new();
                for k in ["title", "synopsis", "notes"] {
                    if let Some(s) = m.get(k).and_then(|v| v.as_str()) {
                        let c = re.find_iter(s).filter_map(|x| x.ok()).count();
                        if c > 0 {
                            let new = re.try_replacen(s, 0, rep.as_str()).map_err(|e| anyhow!("{e}"))?.into_owned();
                            total += c;
                            hits.push(json!({"scene": id, "title": title, "field": k, "before": "", "hit": s, "after": "", "new": new}));
                            patch.insert(k.into(), json!(new));
                        }
                    }
                }
                if !patch.is_empty() {
                    metas.push((id.clone(), patch));
                }
            }
        }
        let mut codex: Vec<(String, Map<String, Value>)> = vec![];
        if with_meta && only.is_none() {
            if let Some(o) = self.collection("codex").as_object() {
                for (id, e) in o {
                    let mut patch = Map::new();
                    for (k, v) in e.as_object().into_iter().flatten() {
                        if k == "id" || k == "kind" || k == "image" {
                            continue;
                        }
                        if let Some(s) = v.as_str() {
                            let c = re.find_iter(s).filter_map(|x| x.ok()).count();
                            if c > 0 {
                                let new = re.try_replacen(s, 0, rep.as_str()).map_err(|e| anyhow!("{e}"))?.into_owned();
                                total += c;
                                hits.push(json!({"scene": id, "title": e.get("name"), "field": format!("codex.{k}"), "before": "", "hit": s, "after": "", "new": new}));
                                patch.insert(k.clone(), json!(new));
                            }
                        }
                    }
                    if !patch.is_empty() {
                        codex.push((id.clone(), patch));
                    }
                }
            }
        }
        if apply && total > 0 {
            self.snapshot_create(None, &format!("Vor Ersetzen: {find}"), "refactor")?;
            self.change_with("Projektweit ersetzen", texts, |p| {
                for (id, patch) in &metas {
                    let t = p.tid(id)?;
                    Self::put_meta(&p.tree().get_meta(t).map_err(|e| anyhow!("{e}"))?, patch)?;
                }
                for (id, patch) in &codex {
                    let m = p.loro.get_map("c:codex").ensure_mergeable_map(id).map_err(|e| anyhow!("{e}"))?;
                    Self::put_meta(&m, patch)?;
                }
                Ok(())
            })?;
        }
        Ok(json!({"count": total, "hits": hits, "applied": apply}))
    }

    // ---------- Sicherung ----------
    /// Vollständige, geprüfte Sicherung als ZIP. Räumt alte Sicherungen auf.
    pub fn backup(&mut self, target: &Path, keep_all: bool) -> Result<PathBuf> {
        std::fs::create_dir_all(target)?;
        let title = self.collection_get("settings", "project").get("title").and_then(|t| t.as_str()).unwrap_or("Projekt").to_string();
        let safe: String = title.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { '_' }).collect();
        let name = format!("{} {}.zip", safe.trim(), chrono::Local::now().format("%Y-%m-%d %H-%M-%S"));
        let tmpdb = target.join(format!(".{}.db", new_id()));
        {
            let mut dst = Connection::open(&tmpdb)?;
            let b = rusqlite::backup::Backup::new(&self.db, &mut dst)?;
            b.run_to_completion(500, std::time::Duration::from_millis(0), None)?;
            drop(b);
            let _: String = dst.query_row("PRAGMA journal_mode=DELETE", [], |r| r.get(0))?;
        }
        let out = target.join(&name);
        let part = target.join(format!("{name}.teil"));
        let r = (|| {
            let mut z = zip::ZipWriter::new(std::fs::File::create(&part)?);
            let o = zip::write::SimpleFileOptions::default().large_file(true);
            z.start_file("projekt.db", o)?;
            std::io::copy(&mut std::fs::File::open(&tmpdb)?, &mut z)?;
            for e in std::fs::read_dir(self.dir.join("media"))?.flatten() {
                if e.path().extension().is_none() && e.path().is_file() {
                    z.start_file(format!("media/{}", e.file_name().to_string_lossy()), o.compression_method(zip::CompressionMethod::Stored))?;
                    std::io::copy(&mut std::fs::File::open(e.path())?, &mut z)?;
                }
            }
            for (p, body) in self.mirror_files()? {
                z.start_file(format!("lesbar/{p}"), o)?;
                z.write_all(body.as_bytes())?;
            }
            z.finish()?.sync_all()?;
            verify_backup(&part)?;
            std::fs::rename(&part, &out)?;
            Ok::<_, anyhow::Error>(())
        })();
        std::fs::remove_file(&tmpdb).ok();
        if let Err(e) = r {
            std::fs::remove_file(&part).ok();
            return Err(e.context("Sicherung fehlgeschlagen"));
        }
        self.last_backup = now();
        if !keep_all {
            prune_backups(target, safe.trim())?;
        }
        Ok(out)
    }
    pub fn backup_due(&self, minutes: i64) -> bool {
        now() - self.last_backup > minutes * 60_000
    }

    // ---------- Lesbarer Spiegel ----------
    pub fn mirror_files(&mut self) -> Result<Vec<(String, String)>> {
        let mut out = vec![];
        let mut path: Vec<String> = vec![];
        let mut counters: Vec<usize> = vec![0];
        for (d, m) in self.linear(false)? {
            path.truncate(d);
            counters.truncate(d + 1);
            while counters.len() <= d {
                counters.push(0);
            }
            counters[d] += 1;
            let title = m.get("title").and_then(|t| t.as_str()).unwrap_or("Ohne Titel");
            let safe: String = title.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { '_' }).take(60).collect();
            let name = format!("{:03} {}", counters[d], safe.trim());
            let id = m["id"].as_str().unwrap_or("").to_string();
            let n = self.scene_node(&id)?;
            let mut yaml = String::from("---\n");
            for (k, v) in &m {
                if !matches!(k.as_str(), "words" | "chars" | "updated") {
                    yaml.push_str(&format!("{k}: {}\n", serde_json::to_string(v)?));
                }
            }
            yaml.push_str("---\n\n");
            let dir = path.join("/");
            let pre = if dir.is_empty() { String::new() } else { format!("{dir}/") };
            out.push((format!("{pre}{name}.md"), format!("{yaml}{}", crate::markdown::to_markdown(&n))));
            path.push(name);
        }
        let mut names: Vec<String> = vec![];
        if let Some(o) = self.loro.get_deep_value().to_json_value().as_object() {
            names.extend(o.keys().filter(|k| k.starts_with("c:")).cloned());
        }
        for c in names {
            let v = self.collection(&c[2..]);
            if v.as_object().is_some_and(|o| !o.is_empty()) {
                out.push((format!("_daten/{}.json", &c[2..]), serde_json::to_string_pretty(&v)?));
            }
        }
        Ok(out)
    }
    pub fn write_mirror(&mut self, target: &Path) -> Result<usize> {
        let files = self.mirror_files()?;
        for (p, body) in &files {
            let f = target.join(p);
            std::fs::create_dir_all(f.parent().unwrap())?;
            if std::fs::read_to_string(&f).ok().as_deref() != Some(body) {
                std::fs::write(f, body)?;
            }
        }
        Ok(files.len())
    }

    // ---------- Abgleich (Grundlage für Sync) ----------
    /// Fingerabdruck einer Szene: ändert sich nur, wenn der Text sich ändert.
    pub fn scene_mark(&mut self, id: &str) -> Result<Vec<u8>> {
        // Zustandsvektor allein genügt nicht: reine Löschungen ändern ihn nicht
        let n = self.scene_node(id)?;
        if n.content.is_empty() && self.scene(id)?.transact().state_vector() == StateVector::default() {
            return Ok(vec![]);
        }
        Ok(serde_json::to_vec(&n)?)
    }
    pub fn structure_mark(&self) -> Vec<u8> {
        self.loro.oplog_vv().encode()
    }
    pub fn structure_export(&self) -> Result<Vec<u8>> {
        self.loro.export(ExportMode::Snapshot).map_err(|e| anyhow!("{e}"))
    }
    /// Änderungen eines anderen Geräts übernehmen.
    pub fn merge_remote(&mut self, structure: &[u8], scenes: &[(String, Vec<u8>)]) -> Result<Vec<String>> {
        self.writable()?;
        self.db.execute_batch("SAVEPOINT aktion")?;
        self.loro.import(structure).map_err(|e| anyhow!("{e}"))?;
        self.persist_loro()?;
        self.reindex_ids();
        let mut changed = vec![];
        for (id, u) in scenes {
            let before = self.scene(id)?.transact().snapshot();
            ydoc::apply(self.scene(id)?, u)?;
            if self.scene(id)?.transact().snapshot() != before {
                // Schreiben gewinnt gegen Löschen: Szene kommt aus dem Papierkorb zurück
                if let Ok(t) = self.tid(id) {
                    if self.node_meta(t).get("trashed").is_some_and(|v| !v.is_null()) {
                        self.tree().get_meta(t).map_err(|e| anyhow!("{e}"))?.delete("trashed").ok();
                        self.tree().get_meta(t).map_err(|e| anyhow!("{e}"))?.insert("returned", true).map_err(|e| anyhow!("{e}"))?;
                    }
                }
                self.store_update(id, u)?;
                changed.push(id.clone());
            }
            self.index_scene(id)?;
        }
        self.persist_loro()?;
        self.db.execute_batch("RELEASE aktion")?;
        self.recover_orphans()?;
        self.reindex_ids();
        Ok(changed)
    }
    pub fn scene_ids(&self) -> Vec<String> {
        let mut v: Vec<String> = self.ids.keys().cloned().collect();
        v.sort();
        v
    }
}

/// Ersetzt innerhalb eines Textblocks auch über Auszeichnungsgrenzen hinweg.
fn replace_in_blocks(n: &mut Node, re: &fancy_regex::Regex, rep: &str, blk: &mut usize, on: &mut dyn FnMut(&str, &str, &str, &str, (usize, usize, usize))) -> Result<()> {
    if !n.is_textblock() {
        for c in &mut n.content {
            replace_in_blocks(c, re, rep, blk, on)?;
        }
        return Ok(());
    }
    let me = *blk;
    *blk += 1;
    // Inline-Atome (Fußnoten usw.) zählen als ein Platzhalterzeichen
    let mut s = String::new();
    let mut spans = vec![];
    for (i, c) in n.content.iter().enumerate() {
        let st = s.len();
        s.push_str(if c.kind == "text" { c.text.as_deref().unwrap_or("") } else { "\u{FFFC}" });
        spans.push((st, s.len(), i));
    }
    let mut edits: Vec<(usize, usize, String)> = vec![];
    for cap in re.captures_iter(&s) {
        let cap = cap.map_err(|e| anyhow!("{e}"))?;
        let m = cap.get(0).unwrap();
        if m.as_str().contains('\u{FFFC}') || m.start() == m.end() {
            continue;
        }
        let mut new = String::new();
        cap.expand(rep, &mut new);
        let b: String = s[..m.start()].chars().rev().take(40).collect::<Vec<_>>().into_iter().rev().collect();
        let a: String = s[m.end()..].chars().take(40).collect();
        // Position wie im Editor: UTF-16, Atome zählen nicht, Zeilenumbruch zählt eins
        let u = |to: usize| -> usize { spans.iter().filter(|x| x.0 < to).map(|(st, en, i)| match n.content[*i].kind.as_str() { "text" => s[*st..to.min(*en)].encode_utf16().count(), "hard_break" => 1, _ => 0 }).sum() };
        on(&b, m.as_str(), &a, &new, (me, u(m.start()), u(m.end())));
        edits.push((m.start(), m.end(), new));
    }
    if edits.is_empty() {
        return Ok(());
    }
    let mut out: Vec<Node> = vec![];
    for (st, en, i) in &spans {
        let c = &n.content[*i];
        if c.kind != "text" {
            out.push(c.clone());
            continue;
        }
        let mut t = String::new();
        let mut pos = *st;
        for (a, b, new) in &edits {
            if *b <= *st || *a >= *en {
                continue;
            }
            if *a >= pos {
                t.push_str(&s[pos..*a]);
            }
            // Neuer Text bekommt die Auszeichnung des ersten getroffenen Stücks
            if *a >= *st {
                t.push_str(new);
            }
            pos = (*b).min(*en);
        }
        t.push_str(&s[pos..*en]);
        if !t.is_empty() {
            let mut k = c.clone();
            k.text = Some(t);
            out.push(k);
        }
    }
    n.content = out;
    Ok(())
}

/// Öffnet die Sicherung testweise und prüft die Datenbank.
pub fn verify_backup(zipfile: &Path) -> Result<()> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(zipfile)?)?;
    let tmp = std::env::temp_dir().join(format!("pruefung-{}.db", new_id()));
    let r = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        std::io::copy(&mut z.by_name("projekt.db")?, &mut f)?;
        drop(f);
        let c = Connection::open(&tmp)?;
        let ok: String = c.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        if ok != "ok" {
            bail!("Die Sicherung ist beschädigt: {ok}");
        }
        if c.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='media')", [], |r| r.get::<_, bool>(0))? {
            let mut query = c.prepare("SELECT sha,size FROM media")?;
            let mut rows = query.query([])?;
            let mut buf = [0u8; 65536];
            while let Some(row) = rows.next()? {
                let sha: String = row.get(0)?;
                let size: i64 = row.get(1)?;
                let mut file = z.by_name(&format!("media/{sha}")).context("In der Sicherung fehlt eine Mediendatei.")?;
                let mut digest = Sha256::new();
                loop {
                    let n = file.read(&mut buf)?;
                    if n == 0 { break; }
                    digest.update(&buf[..n]);
                }
                if size < 0 || file.size() != size as u64 || hex::encode(digest.finalize()) != sha {
                    bail!("Eine Mediendatei in der Sicherung ist beschädigt.");
                }
            }
        }
        Ok(())
    })();
    std::fs::remove_file(&tmp).ok();
    r
}

pub fn restore_backup(zipfile: &Path, target: &Path) -> Result<()> {
    if target.join("projekt.db").exists() {
        bail!("Im Zielordner liegt schon ein Projekt.");
    }
    verify_backup(zipfile)?;
    let mut z = zip::ZipArchive::new(std::fs::File::open(zipfile)?)?;
    std::fs::create_dir_all(target.join("media"))?;
    for i in 0..z.len() {
        let mut e = z.by_index(i)?;
        let Some(n) = e.enclosed_name() else { continue };
        if n == Path::new("projekt.db") || (n.starts_with("media") && e.is_file()) {
            let mut f = std::fs::File::create(target.join(&n))?;
            std::io::copy(&mut e, &mut f)?;
        }
    }
    Ok(())
}

/// Behalten: alle vom letzten Tag je Stunde, dann täglich für 31 Tage, danach wöchentlich.
fn prune_backups(dir: &Path, prefix: &str) -> Result<()> {
    let mut v: Vec<(chrono::NaiveDateTime, PathBuf)> = vec![];
    for e in std::fs::read_dir(dir)?.flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if let Some(d) = n.strip_prefix(prefix).and_then(|x| x.strip_suffix(".zip")) {
            if let Ok(t) = chrono::NaiveDateTime::parse_from_str(d.trim(), "%Y-%m-%d %H-%M-%S") {
                v.push((t, e.path()));
            }
        }
    }
    v.sort_by(|a, b| b.0.cmp(&a.0));
    let nowt = chrono::Local::now().naive_local();
    let mut seen = HashSet::new();
    for (i, (t, p)) in v.iter().enumerate() {
        let age = nowt - *t;
        let key = if age.num_hours() < 24 {
            t.format("h%Y%m%d%H").to_string()
        } else if age.num_days() < 31 {
            t.format("d%Y%m%d").to_string()
        } else {
            t.format("w%G%V").to_string()
        };
        if !seen.insert(key) && i >= 3 {
            std::fs::remove_file(p).ok();
        }
    }
    Ok(())
}

/// One consistent view of a live project, including committed WAL pages.
pub fn read_snapshot(dir: &Path, dst: &Path) -> Result<()> {
    let source = Connection::open_with_flags(dir.join("projekt.db"), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut target = Connection::open(dst.join("projekt.db"))?;
    let backup = rusqlite::backup::Backup::new(&source, &mut target)?;
    backup.run_to_completion(500, std::time::Duration::from_millis(5), None)?;
    Ok(())
}
