//! Übungsbuch mit rund 600 Seiten und Anbindung eigener Prüfprogramme (EPUBCheck, Ace).
use crate::{free_dir, App, A};
use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use suite_core::{doc::Node, sample::Item, Project};

/// Goethe, Wilhelm Meisters Lehrjahre: gemeinfrei, 194.000 Wörter. Gebaut von `demobuch.py`.
const BOOK: &[u8] = include_bytes!("../demobuch.zip");
pub(crate) const DEMO_TITLE: &str = "Wilhelm Meisters Lehrjahre";

fn demo_items() -> Result<Vec<Item>> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(BOOK))?;
    let mut s = String::new();
    z.by_name("buch.json")?.take(20_000_000).read_to_string(&mut s)?;
    let v: Value = serde_json::from_str(&s)?;
    let mut o: Vec<Item> = vec![];
    for b in v["buch"].as_array().into_iter().flatten() {
        let part = o.len();
        o.push((None, "part".into(), b["t"].as_str().unwrap_or("").into(), json!({}), None));
        for k in b["k"].as_array().into_iter().flatten() {
            let ch = o.len();
            let title = k["t"].as_str().unwrap_or("");
            // „Erstes Kapitel“ steht schon im Titel, eine Nummer davor wäre doppelt
            o.push((Some(part), "chapter".into(), title.into(), json!({"numbered": false}), None));
            let mut c = vec![];
            for p in k["p"].as_array().into_iter().flatten() {
                if let Some(t) = p.as_str() {
                    c.push(Node::para(t));
                } else {
                    let mut l = vec![];
                    for (i, x) in p["v"].as_array().into_iter().flatten().enumerate() {
                        if i > 0 {
                            l.push(Node::new("hard_break"));
                        }
                        l.push(Node::text(x.as_str().unwrap_or("")));
                    }
                    c.push(Node::new("verse").children(l));
                }
            }
            let first: String = c.iter().find(|n| n.kind == "paragraph").map(|n| n.plain()).unwrap_or_default();
            // Bis zum ersten Satzzeichen, wenn davor mindestens drei Wörter stehen
            let first = first.trim_matches(['„', '“', '»', '«', '–', '—', ' ']);
            let ende = first.match_indices([',', '.', ';', '!', '?', ':', '“', '«']).map(|x| x.0).find(|p| first[..*p].split_whitespace().count() >= 3).unwrap_or(first.len());
            let name = first[..ende].trim().to_string();
            // An einer Wortgrenze kürzen, nie mitten im Wort
            let w: Vec<&str> = name.split_whitespace().collect();
            let name = if w.len() > 6 { format!("{} …", w[..5].join(" ")) } else { name };
            o.push((Some(ch), "scene".into(), if name.is_empty() { title.into() } else { name }, json!({}), Some(Node::doc(c))));
        }
    }
    Ok(o)
}
impl App {
    pub(crate) fn demo(&self, a: &A) -> Result<Value> {
        let dir = free_dir(&PathBuf::from(a.s("parent")?), DEMO_TITLE);
        let mut p = Project::create(&dir, DEMO_TITLE, "roman", "de")?;
        let root = p.linear(false)?.first().and_then(|x| x.1["id"].as_str().map(String::from)).ok_or_else(|| anyhow!("Projekt ohne Manuskript"))?;
        let empty: Vec<String> = p.manuscript(false)?.iter().filter(|x| x.0 == 0).filter_map(|x| x.1["id"].as_str().map(String::from)).collect();
        let empty = [empty, p.linear(false)?.iter().filter(|x| x.1["kind"] == "chapter").filter_map(|x| x.1["id"].as_str().map(String::from)).collect()].concat();
        p.import_nodes(Some(&root), demo_items()?)?;
        p.node_trash(&empty, true)?;
        p.purge_trash(0)?;
        p.collection_put("settings", "project", &json!({"author": "Johann Wolfgang von Goethe", "copyright": "Gemeinfreier Text, erschienen 1795/96. Übungsbuch der Autoren-Suite."}), false)?;
        self.open_set(p)
    }
    /// Eigene Prüfprogramme: EPUBCheck (W3C) und Ace (DAISY). Beide laufen auf diesem Rechner.
    pub(crate) fn check_epub(&self, a: &A) -> Result<Value> {
        let prefs = self.prefs();
        let file = a.s("path")?;
        if !Path::new(file).is_file() {
            bail!("Datei kann nicht gelesen werden");
        }
        let ace = a.so("with") == Some("ace");
        let prog = prefs[if ace { "ace" } else { "epubcheck" }].as_str().filter(|s| !s.is_empty()).ok_or_else(|| anyhow!("Es ist kein Prüfprogramm eingerichtet."))?;
        if !Path::new(prog).is_file() {
            bail!("Das Prüfprogramm wurde nicht gefunden: {prog}");
        }
        let tmp = std::env::temp_dir().join(format!("epub-pruefung-{}", suite_core::project::new_id()));
        std::fs::create_dir_all(&tmp)?;
        let r = (|| {
            let out = tmp.join("bericht.json");
            let mut c = if prog.to_lowercase().ends_with(".jar") {
                let mut c = Command::new(prefs["java"].as_str().filter(|s| !s.is_empty()).unwrap_or("java"));
                c.arg("-jar").arg(prog);
                c
            } else {
                Command::new(prog)
            };
            if ace {
                c.arg("--force").arg("--silent").arg("--outdir").arg(&tmp).arg(file);
            } else {
                c.arg(file).arg("--json").arg(&out);
            }
            wait(c, if ace { "Ace" } else { "EPUBCheck" })?;
            let f = if ace { tmp.join("report.json") } else { out };
            let v: Value = serde_json::from_slice(&std::fs::read(&f).context("Das Prüfprogramm hat keinen Bericht geschrieben")?).context("Der Bericht des Prüfprogramms ist nicht lesbar")?;
            Ok(if ace { ace_report(&v) } else { epubcheck_report(&v) })
        })();
        std::fs::remove_dir_all(&tmp).ok();
        r
    }
}
fn wait(mut c: Command, name: &str) -> Result<()> {
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let mut k = c.spawn().map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { anyhow!("Für EPUBCheck muss Java installiert sein.") } else { anyhow!("{name} lässt sich nicht starten: {e}") })?;
    let t = Instant::now();
    // Fehler im E-Book beenden das Programm mit einem Fehlercode. Es zählt der Bericht.
    while k.try_wait()?.is_none() {
        if t.elapsed() > Duration::from_secs(180) {
            k.kill().ok();
            k.wait().ok();
            bail!("{name} antwortet nicht.");
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    Ok(())
}
fn epubcheck_report(v: &Value) -> Value {
    let m: Vec<Value> = v["messages"].as_array().into_iter().flatten().filter(|m| !matches!(m["severity"].as_str(), Some("INFO" | "USAGE" | "SUPPRESSED"))).map(|m| {
        let l = &m["locations"][0];
        let p = l["path"].as_str().unwrap_or("");
        json!({"level": if m["severity"] == "WARNING" { "warnung" } else { "fehler" }, "id": m["ID"], "text": m["message"], "where": if p.is_empty() { String::new() } else { format!("{p}:{}", l["line"].as_i64().unwrap_or(0).max(0)) }})
    }).collect();
    json!({"tool": format!("EPUBCheck {}", v["checker"]["checkerVersion"].as_str().unwrap_or("")).trim_end(), "messages": m, "errors": m.iter().filter(|x| x["level"] == "fehler").count()})
}
fn ace_report(v: &Value) -> Value {
    let mut m = vec![];
    for d in v["assertions"].as_array().into_iter().flatten() {
        let w = d["earl:testSubject"]["url"].as_str().unwrap_or("");
        for x in d["assertions"].as_array().into_iter().flatten() {
            let t = &x["earl:test"];
            let hard = matches!(t["earl:impact"].as_str(), Some("critical" | "serious"));
            m.push(json!({"level": if hard { "fehler" } else { "warnung" }, "id": t["dct:title"], "text": t["dct:description"], "where": w}));
        }
    }
    let e = m.iter().filter(|x| x["level"] == "fehler").count();
    json!({"tool": format!("Ace {}", v["earl:assertedBy"]["doap:release"]["doap:revision"].as_str().unwrap_or("")).trim_end(), "messages": m, "errors": e})
}
/// Lese-Schnittstelle für andere Programme (siehe LESEN.md): das ganze Projekt als JSON.
/// Gelesen wird eine Kopie der Projektdatei. Das Original bleibt unberührt, auch wenn es gerade geöffnet ist.
pub fn read_project(dir: &Path) -> Result<Value> {
    if !dir.join("projekt.db").is_file() {
        bail!("In diesem Ordner liegt kein Projekt.");
    }
    let tmp = std::env::temp_dir().join(format!("projekt-lesen-{}", suite_core::project::new_id()));
    std::fs::create_dir_all(&tmp)?;
    let r = (|| {
        suite_core::project::read_snapshot(dir, &tmp)?;
        let mut p = Project::open(&tmp)?;
        let mut scenes = vec![];
        for (depth, mut m) in p.linear(false)? {
            let id = m["id"].as_str().unwrap_or("").to_string();
            if matches!(m["kind"].as_str(), Some("scene" | "front" | "back" | "note")) {
                let d = p.scene_node(&id)?;
                m.insert("text".into(), json!(d.plain()));
                m.insert("markdown".into(), json!(suite_core::markdown::to_markdown(&d)));
            }
            m.insert("depth".into(), json!(depth));
            scenes.push(Value::Object(m));
        }
        let c = |n: &str| p.collection(n);
        Ok(json!({"format": "autoren-suite-lesen", "version": 1, "project": c("settings")["project"], "items": scenes, "codex": c("codex"), "relations": c("relations"), "plot": c("plot"), "sources": c("sources")}))
    })();
    std::fs::remove_dir_all(&tmp).ok();
    r
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lesen() {
        let t = std::env::temp_dir().join(format!("lesen-{}", suite_core::project::new_id()));
        let mut p = Project::create(&t.join("P"), "Probe", "roman", "de").unwrap();
        let r = p.linear(false).unwrap()[0].1["id"].as_str().unwrap().to_string();
        p.import_nodes(Some(&r), vec![(None, "scene".into(), "Eins".into(), json!({"synopsis": "Kurz"}), Some(Node::para("Hallo Welt.")))]).unwrap();
        p.collection_put("codex", "", &json!({"name": "Greta"}), false).unwrap();
        // Das Original bleibt dabei geöffnet
        let v = read_project(&t.join("P")).unwrap();
        let s = v["items"].as_array().unwrap().iter().find(|x| x["title"] == "Eins").unwrap().clone();
        assert_eq!((s["text"].as_str(), s["synopsis"].as_str()), (Some("Hallo Welt."), Some("Kurz")));
        assert_eq!(v["codex"].as_object().unwrap().len(), 1);
        std::fs::remove_dir_all(&t).ok();
    }
    #[test]
    fn uebungsbuch() {
        let i = demo_items().unwrap();
        assert_eq!(i.iter().filter(|x| x.1 == "part").count(), 8);
        assert!(i.iter().filter_map(|x| x.4.as_ref()).map(|n| n.plain().split_whitespace().count()).sum::<usize>() > 190_000);
        assert!(!i.iter().filter_map(|x| x.4.as_ref()).any(|n| n.plain().contains("Gutenberg")));
    }
}
