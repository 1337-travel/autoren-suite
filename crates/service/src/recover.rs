//! Einzelne Szenen aus einer Sicherung ansehen und zurückholen, ohne das Projekt zu wechseln.
use crate::{App, A};
use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use suite_core::{diff, doc::Node, project, Project};

fn words(n: &Node) -> usize {
    n.textblocks().iter().map(|b| b.plain_all().split_whitespace().count()).sum()
}
impl App {
    /// Sicherung in einen eigenen Ordner auspacken und nur zum Lesen öffnen. Die letzte bleibt liegen, damit Blättern schnell ist.
    fn peek_backup<T>(&self, file: &Path, f: impl FnOnce(&mut Project) -> Result<T>) -> Result<T> {
        let m = std::fs::metadata(file).map_err(|_| anyhow!("Die Sicherung wurde nicht gefunden."))?;
        let ts = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis());
        let root = self.cfg.join("blick");
        let key: String = format!("{}-{ts}-{}", file.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(), m.len()).chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect();
        let dir = root.join(key.chars().take(120).collect::<String>());
        if !dir.is_dir() {
            std::fs::remove_dir_all(&root).ok();
            std::fs::create_dir_all(&root)?;
            project::verify_backup(file)?;
            let part = root.join("teil");
            project::restore_backup(file, &part)?;
            std::fs::rename(&part, &dir)?;
        }
        let mut p = Project::open(&dir)?;
        p.view_only();
        f(&mut p)
    }
    pub(crate) fn recover(&self, cmd: &str, a: &A) -> Result<Value> {
        let file = PathBuf::from(a.s("file")?);
        match cmd {
            // Was in der Sicherung steht, in Lesereihenfolge
            "look" => self.peek_backup(&file, |p| {
                let l: Vec<Value> = p.linear(false)?.into_iter().filter(|(_, m)| !matches!(m.get("kind").and_then(Value::as_str), Some("manuscript" | "file" | "web"))).map(|(d, m)| json!({"id": m.get("id"), "title": m.get("title"), "kind": m.get("kind"), "words": m.get("words"), "depth": d})).collect();
                Ok(json!({"scenes": l, "words": p.total_words()?}))
            }),
            // Unterschied einer Szene zwischen Sicherung und heute
            "scene" => {
                let id = a.s("scene")?;
                let old = self.peek_backup(&file, |p| p.scene_node(id)).ok();
                let now = self.with(|p| p.scene_node(id)).unwrap_or(Node::doc(vec![]));
                match old {
                    Some(o) => Ok(json!({"words": words(&o), "diff": diff::docs(&o, &now)})),
                    None => Ok(json!({"missing": true})),
                }
            }
            // Szene zurückholen: Der jetzige Text bleibt als Stand erhalten. Gibt es die Szene nicht mehr, wird sie neu angelegt.
            "take" => {
                self.guest("scene.set", a)?;
                let id = a.s("scene")?;
                let (doc, title) = self.peek_backup(&file, |p| {
                    let t = p.linear(false)?.into_iter().find(|(_, m)| m.get("id").and_then(Value::as_str) == Some(id)).and_then(|(_, m)| m.get("title").and_then(Value::as_str).map(String::from)).unwrap_or_default();
                    Ok((p.scene_node(id)?, t))
                })?;
                self.with(|p| {
                    if p.read_only {
                        bail!("Das Projekt ist nur zum Lesen geöffnet.");
                    }
                    if p.scene_ids().iter().any(|x| x == id) {
                        p.snapshot_create(Some(id), "Vor dem Zurückholen", "auto")?;
                        p.node_trash(&[id.to_string()], false).ok();
                        p.set_scenes("Zurückgeholt", vec![(id.to_string(), doc)])?;
                        return Ok(json!({"id": id}));
                    }
                    let par = p.linear(false)?.into_iter().find(|(_, m)| m.get("kind").and_then(Value::as_str) == Some("manuscript")).and_then(|(_, m)| m.get("id").and_then(Value::as_str).map(String::from));
                    let n = p.node_create(par.as_deref(), None, "scene", &title, &json!({}))?;
                    p.set_scenes("Zurückgeholt", vec![(n.clone(), doc)])?;
                    Ok(json!({"id": n, "new": true}))
                })
            }
            _ => bail!("Unbekannter Befehl: recover.{cmd}"),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn szene_aus_sicherung() {
        let t = tempfile::tempdir().unwrap();
        let app = App::new(&t.path().join("cfg"));
        let doc = |s: &str| json!({"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": s}]}]});
        app.call("project.create", &json!({"title": "Suppe", "parent": t.path(), "archetype": "roman", "lang": "de", "template": []})).unwrap();
        let id = app.call("node.create", &json!({"kind": "scene", "title": "Eins"})).unwrap();
        app.call("scene.set", &json!({"id": id, "doc": doc("Der alte Text steht hier."), "label": "x"})).unwrap();
        let f = app.call("backup.now", &json!({})).unwrap()["path"].clone();
        app.call("scene.set", &json!({"id": id, "doc": doc("Alles neu."), "label": "x"})).unwrap();
        let l = app.call("recover.look", &json!({"file": f})).unwrap();
        assert!(l["scenes"].as_array().unwrap().iter().any(|s| s["id"] == id && s["title"] == json!("Eins")), "{l}");
        let s = app.call("recover.scene", &json!({"file": f, "scene": id})).unwrap();
        assert_eq!(s["words"], json!(5));
        app.call("recover.take", &json!({"file": f, "scene": id})).unwrap();
        assert!(app.call("scene.node", &json!({"id": id})).unwrap().to_string().contains("alte Text"));
        // Der überschriebene Text ist als Stand da
        let sn = app.call("snap.list", &json!({"scene": id})).unwrap();
        assert_eq!(sn.as_array().unwrap().len(), 1, "{sn}");
        // Endgültig gelöscht und trotzdem zurück
        app.call("node.trash", &json!({"ids": [id]})).unwrap();
        app.call("node.purge", &json!({"days": 0})).unwrap();
        let r = app.call("recover.take", &json!({"file": f, "scene": id})).unwrap();
        assert!(app.call("scene.node", &json!({"id": r["id"]})).unwrap().to_string().contains("alte Text"));
    }
}
