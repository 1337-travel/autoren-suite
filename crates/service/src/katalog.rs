//! Mehrere Bücher in einem Rutsch ausgeben und die Seite „Weitere Bücher“ in alle Bände übernehmen.
//! Jedes Buch wird nur gelesen und mit seinen eigenen gespeicherten Einstellungen ausgegeben.
use crate::{App, A};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use suite_core::Project;
use suite_typeset::layout::{self, Layout};

/// Gewählte Vorlage samt eigenen Änderungen, wie sie die Oberfläche zusammensetzt.
fn saved_layout(p: &Project) -> Result<Value> {
    let s = p.collection_get("settings", "layout");
    let all = layout::templates();
    let want = s["vorlage"].as_str().unwrap_or(if p.collection_get("settings", "project")["archetype"] == json!("drehbuch") { "drehbuch" } else { "" });
    let l: &Layout = &all.iter().find(|x| x.0 == want).unwrap_or(&all[0]).2;
    let mut v = serde_json::to_value(l)?;
    for (k, x) in s["eigene"].as_object().into_iter().flatten() {
        v[k] = x.clone();
    }
    Ok(v)
}
fn saved_epub(p: &Project, store: &str) -> (Value, Value) {
    let e = p.collection_get("settings", "ebook");
    let pr = p.collection_get("settings", "project");
    let title = pr["title"].as_str().unwrap_or("");
    let s = |k: &str, d: &str| e[k].as_str().filter(|x| !x.is_empty()).unwrap_or(d).to_string();
    let l = saved_layout(p).unwrap_or(json!({}));
    let deco = e["schmuck"] != json!(false);
    let fixed = match e["fest"].as_str().unwrap_or("") { "quer" => json!([1024, 768]), "hoch" => json!([768, 1024]), "quadrat" => json!([1000, 1000]), _ => json!([0, 0]) };
    let o = json!({"store": store, "theme": s("theme", "klassik"), "cover": s("cover", ""), "cover_alt": s("cover_alt", &format!("Titelbild: {title}")), "scene_sep": s("scene_sep", "* * *"), "chapter_number": s("chapter_number", "keine"),
        "chapter_number": s("chapter_number", "keine"), "drop_cap": e["drop_cap"] == json!(true), "toc_page": e["toc_page"] == json!(true), "print_isbn": pr["isbn"].as_str().unwrap_or(""), "isbn": s("isbn", ""), "fixed": fixed,
        "chapter_image": if deco { l["chapter_image"].as_str().unwrap_or("") } else { "" }, "sep_image": if deco { l["sep_image"].as_str().unwrap_or("") } else { "" }});
    (o, e["font"].as_str().filter(|x| !x.is_empty()).map_or(Value::Null, |f| json!(f)))
}
impl App {
    /// Buch still in einem zweiten Programmkern öffnen. Das geöffnete Projekt merkt davon nichts.
    fn aside<T>(&self, dir: &Path, f: impl FnOnce(&App) -> Result<T>) -> Result<T> {
        let b = App::signed_by(&self.cfg.join("nebenbei"), &self.publisher);
        let mut p = Project::open(dir).with_context(|| format!("Kein Projekt in {}", dir.display()))?;
        p.view_only();
        b.lock().p = Some(p);
        let r = f(&b);
        b.lock().p = None;
        r
    }
    /// Ein Buch in einem Format ausgeben: epub, kindle, tolino, apple, kobo, pdf, lesen, docx, md.
    pub fn publish(&self, dir: &Path, kind: &str, to: &Path) -> Result<Value> {
        self.aside(dir, |b| {
            let path = to.to_string_lossy().to_string();
            match kind {
                "epub" | "kindle" | "tolino" | "apple" | "kobo" => {
                    let (opts, font) = b.with(|p| Ok(saved_epub(p, if kind == "epub" { "generisch" } else { kind })))?;
                    let mut a = json!({"path": path, "opts": opts});
                    if !font.is_null() {
                        a["font"] = font;
                    }
                    if opts["print_isbn"].as_str().is_some_and(|x| !x.is_empty()) {
                        a["layout"] = b.with(|p| saved_layout(p))?;
                    }
                    b.export("epub", &A(&a))
                }
                "pdf" | "lesen" => {
                    let l = b.with(|p| saved_layout(p))?;
                    b.export("pdf", &A(&json!({"path": path, "layout": l, "mode": if kind == "pdf" { "druck" } else { "schirm" }, "accessible": kind == "lesen"})))
                }
                "docx" => b.export("docx", &A(&json!({"path": path, "layout": "normseite"}))),
                "md" => b.export("text", &A(&json!({"path": path, "format": "md"}))),
                _ => bail!("Unbekanntes Format: {kind}"),
            }
        })
    }
    pub(crate) fn katalog(&self, cmd: &str, a: &A) -> Result<Value> {
        match cmd {
            // Ein Buch, ein Format. Die Oberfläche ruft es nacheinander auf und zeigt den Fortschritt.
            "one" => {
                let dir = PathBuf::from(a.s("dir")?);
                let kind = a.s("kind")?;
                let name = self.aside(&dir, |b| b.export("name", &A(&json!({}))))?.as_str().unwrap_or("Buch").to_string();
                let tail = match kind { "kindle" => " Amazon.epub", "tolino" => " tolino.epub", "apple" => " Apple.epub", "kobo" => " Kobo.epub", "epub" => ".epub", "pdf" => " Druck.pdf", "lesen" => ".pdf", "docx" => ".docx", _ => ".md" };
                let to = Path::new(a.s("to")?).join(format!("{name}{tail}"));
                let r = self.publish(&dir, kind, &to)?;
                Ok(json!({"path": to.to_string_lossy(), "errors": r["errors"].as_u64().unwrap_or(0)}))
            }
            // „Weitere Bücher“ dieses Buchs in alle Bände der Reihe, jeder Band lässt sich selbst weg
            "more" => {
                self.guest("coll.put", a)?;
                let (here, src, me) = self.with(|p| Ok((p.dir.clone(), p.collection_get("settings", "mehr"), p.collection_get("settings", "project"))))?;
                let t = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_string();
                let l = self.series("list", a)?;
                let mut own = json!({"title": t(&me, "title"), "subtitle": t(&me, "subtitle"), "series": src["series"], "blurb": t(&me, "description"), "isbn": t(&me, "isbn"), "links": src["own"]});
                let (mut n, mut open) = (0, vec![]);
                for (i, b) in l.as_array().into_iter().flatten().enumerate() {
                    if b["here"] == json!(true) {
                        own["nr"] = json!((i + 1).to_string());
                    }
                }
                for b in l.as_array().into_iter().flatten() {
                    let dir = PathBuf::from(t(b, "path"));
                    if dir == here || b["error"] != Value::Null {
                        continue;
                    }
                    let mut p = Project::open(&dir)?;
                    if p.read_only {
                        open.push(t(b, "title"));
                        continue;
                    }
                    let title = t(&p.collection_get("settings", "project"), "title");
                    let old = p.collection_get("settings", "mehr");
                    // Links, die nur dort eingetragen sind, bleiben erhalten
                    let mut books: Vec<Value> = src["books"].as_array().cloned().unwrap_or_default();
                    if !books.iter().any(|x| x["title"] == own["title"]) {
                        books.push(own.clone());
                    }
                    books.retain(|x| t(x, "title") != title);
                    for x in &mut books {
                        if let Some(o) = old["books"].as_array().into_iter().flatten().find(|o| o["title"] == x["title"]) {
                            for (k, v) in o["links"].as_object().into_iter().flatten() {
                                if x["links"][k].as_str().unwrap_or("").is_empty() {
                                    x["links"][k] = v.clone();
                                }
                            }
                        }
                    }
                    books.sort_by_key(|x| t(x, "nr").parse::<i64>().unwrap_or(999));
                    let mut patch = src.clone();
                    if let Some(o) = patch.as_object_mut() {
                        o.remove("own");
                    }
                    patch["books"] = json!(books);
                    p.collection_put("settings", "mehr", &patch, false)?;
                    n += 1;
                }
                Ok(json!({"written": n, "open": open}))
            }
            _ => bail!("Unbekannter Befehl: katalog.{cmd}"),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reihe_in_einem_rutsch() {
        let t = tempfile::tempdir().unwrap();
        let app = App::new(&t.path().join("cfg"));
        let make = |title: &str| {
            app.call("project.create", &json!({"title": title, "author": "Ben", "parent": t.path(), "archetype": "roman", "lang": "de", "template": [{"kind": "chapter", "title": "Eins", "children": [{"kind": "scene", "title": "A", "text": "Der Text dieses Bandes ist kurz."}]}]})).unwrap()["path"].as_str().unwrap().to_string()
        };
        let (a, b) = (make("Band Eins"), make("Band Zwei"));
        app.call("series.add", &json!({"dir": a})).unwrap();
        app.call("coll.put", &json!({"name": "settings", "id": "mehr", "patch": {"place": "hinten", "series": "Suppe", "books": [{"title": "Band Eins", "links": {"kindle": "B00X"}}]}})).unwrap();
        assert_eq!(app.call("katalog.more", &json!({})).unwrap()["written"], json!(1));
        let m = Project::open(Path::new(&a)).unwrap().collection_get("settings", "mehr");
        assert_eq!(m["books"].as_array().unwrap().iter().map(|x| x["title"].as_str().unwrap()).collect::<Vec<_>>(), ["Band Zwei"], "{m}");
        for (d, k) in [(&a, "epub"), (&b, "kindle"), (&a, "pdf"), (&a, "lesen"), (&b, "docx"), (&b, "md")] {
            let r = app.call("katalog.one", &json!({"dir": d, "kind": k, "to": t.path()})).unwrap_or_else(|e| panic!("{k}: {e:#}"));
            assert!(std::fs::metadata(r["path"].as_str().unwrap()).unwrap().len() > 20, "{k}");
        }
        // Das offene Buch ist noch das offene
        assert_eq!(app.call("project.state", &json!({})).unwrap()["path"], json!(b));
    }
}
