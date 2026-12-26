//! Buchreihen: gemeinsamer Codex, Ersetzen in allen Bänden, Sammelband.
use crate::{App, A};
use anyhow::{bail, Context, Result};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use suite_core::book::{Book, Unit};
use suite_core::project::Project;
use suite_core::Node;

impl App {
    fn pid(&self) -> Result<String> {
        self.with(|p| Ok(p.meta("project_id").unwrap_or_default()))
    }
    /// Verbundene Bände ohne den geöffneten, in Reihenfolge. Der eigene Platz steht als `null`.
    fn books(&self) -> Result<Vec<Option<PathBuf>>> {
        let id = self.pid()?;
        let here = self.with(|p| Ok(p.dir.clone()))?;
        let mut v: Vec<Option<PathBuf>> = self.prefs()["reihen"][&id].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).map(|s| if Path::new(s) == here { None } else { Some(PathBuf::from(s)) }).collect()).unwrap_or_default();
        if !v.contains(&None) {
            v.insert(0, None);
        }
        Ok(v)
    }
    fn save_books(&self, v: &[Option<PathBuf>]) -> Result<()> {
        let here = self.with(|p| Ok(p.dir.clone()))?;
        let paths: Vec<String> = v.iter().map(|x| x.as_ref().unwrap_or(&here).to_string_lossy().into_owned()).collect();
        let mut r = self.prefs()["reihen"].clone();
        if !r.is_object() {
            r = json!({});
        }
        // Jeder Band kennt die ganze Reihe
        r[self.pid()?] = json!(paths);
        for p in v.iter().flatten() {
            if let Ok(q) = Project::open(p) {
                r[q.meta("project_id").unwrap_or_default()] = json!(paths);
            }
        }
        self.set_prefs(&json!({"reihen": r})).map(|_| ())
    }
    pub(crate) fn series(&self, cmd: &str, a: &A) -> Result<Value> {
        match cmd {
            "list" => {
                let mut o = vec![];
                for b in self.books()? {
                    let f = |p: &Project, me: bool| -> Result<Value> {
                        let s = p.collection_get("settings", "project");
                        Ok(json!({"path": p.dir.to_string_lossy(), "title": s["title"], "words": p.total_words()?, "here": me, "subtitle": s["subtitle"], "isbn": s["isbn"], "blurb": s["description"], "links": p.collection_get("settings", "mehr")["own"], "shared": p.collection("codex").as_object().map(|c| c.values().filter(|e| e["series"] == json!(true)).count()).unwrap_or(0)}))
                    };
                    o.push(match &b {
                        None => self.with(|p| f(p, true))?,
                        Some(d) => Project::open(d).and_then(|p| f(&p, false)).unwrap_or_else(|e| json!({"path": d.to_string_lossy(), "title": d.file_name().map(|n| n.to_string_lossy().into_owned()), "error": format!("{e:#}")})),
                    });
                }
                Ok(json!(o))
            }
            "add" => {
                let d = PathBuf::from(a.s("dir")?);
                Project::open(&d).context("In diesem Ordner liegt kein Projekt.")?;
                let here = self.with(|p| Ok(p.dir.clone()))?;
                let mut v = self.books()?;
                if d == here || v.contains(&Some(d.clone())) {
                    bail!("Dieser Band gehört schon zur Reihe.");
                }
                v.push(Some(d));
                self.save_books(&v)?;
                self.series("list", a)
            }
            "order" => {
                let here = self.with(|p| Ok(p.dir.clone()))?;
                let v: Vec<Option<PathBuf>> = a.ids("paths").into_iter().map(PathBuf::from).map(|p| if p == here { None } else { Some(p) }).collect();
                self.save_books(&v)?;
                self.series("list", a)
            }
            // Gemeinsame Einträge: je Feld gewinnt der zuletzt geänderte Eintrag
            "codex" => {
                let paths: Vec<PathBuf> = self.books()?.into_iter().flatten().collect();
                let mut others = vec![];
                for p in &paths {
                    others.push(Project::open(p).with_context(|| format!("Band nicht erreichbar: {}", p.display()))?);
                }
                self.with(|me| {
                    let mut all: Map<String, Value> = Map::new();
                    let ts = |v: &Value| v["changed"].as_i64().unwrap_or(0);
                    let mut take = |c: Value| {
                        for (id, e) in c.as_object().into_iter().flatten() {
                            if e["series"] == json!(true) && all.get(id).is_none_or(|o| ts(e) > ts(o)) {
                                all.insert(id.clone(), e.clone());
                            }
                        }
                    };
                    take(me.collection("codex"));
                    others.iter().for_each(|o| take(o.collection("codex")));
                    let mut n = 0;
                    let mut write = |p: &mut Project| -> Result<()> {
                        let have = p.collection("codex");
                        for (id, e) in &all {
                            // Bilder und Lage im Beziehungsnetz bleiben je Band eigen
                            let mut e = e.clone();
                            for k in ["image", "x", "y"] {
                                match have[id].get(k) {
                                    Some(v) => e[k] = v.clone(),
                                    None => { e.as_object_mut().unwrap().remove(k); }
                                }
                            }
                            if have[id] != e {
                                p.collection_put("codex", id, &e, true)?;
                                n += 1;
                            }
                        }
                        Ok(())
                    };
                    write(me)?;
                    for o in &mut others {
                        write(o)?;
                    }
                    Ok(json!({"entries": all.len(), "written": n}))
                })
            }
            "refactor" => {
                let mut o = vec![];
                let go = |p: &mut Project| p.refactor(a.s("find")?, a.so("replace").unwrap_or(""), a.b("regex"), a.b("case"), a.b("whole"), a.b("meta"), None, a.b("apply"));
                for b in self.books()? {
                    let (t, r) = match b {
                        None => self.with(|p| Ok((p.collection_get("settings", "project")["title"].clone(), go(p)?)))?,
                        Some(d) => {
                            let mut p = Project::open(&d).with_context(|| format!("Band nicht erreichbar: {}", d.display()))?;
                            (p.collection_get("settings", "project")["title"].clone(), go(&mut p)?)
                        }
                    };
                    o.push(json!({"title": t, "count": r["count"]}));
                }
                Ok(json!(o))
            }
            _ => bail!("Unbekannter Befehl: series.{cmd}"),
        }
    }
    /// Alle Bände in einem Buch.
    pub(crate) fn boxset(&self, title: &str) -> Result<Book> {
        let mut out: Option<Book> = None;
        let mut vols = vec![];
        for b in self.books()? {
            vols.push(match b {
                None => self.with(|p| Book::compile(p, None, true))?,
                Some(d) => Book::compile(&mut Project::open(&d).with_context(|| format!("Band nicht erreichbar: {}", d.display()))?, None, true)?,
            });
        }
        if vols.len() < 2 {
            bail!("Für einen Sammelband braucht die Reihe mindestens zwei Bände.");
        }
        for (i, v) in vols.into_iter().enumerate() {
            let mut units = vec![Unit { id: format!("band{i}"), kind: "part".into(), title: v.title.clone(), synopsis: String::new(), depth: 0, number: 0, node: Node::doc(vec![]), meta: Default::default() }];
            units.extend(v.units.iter().cloned().map(|mut u| {
                u.depth += 1;
                if u.kind == "part" {
                    u.number = 0;
                }
                if matches!(u.kind.as_str(), "front" | "back") {
                    u.kind = "chapter".into();
                    u.number = 0;
                }
                u
            }));
            match &mut out {
                None => {
                    let mut b = v.clone();
                    b.title = title.into();
                    b.subtitle = String::new();
                    b.isbn = String::new();
                    b.units = units;
                    out = Some(b);
                }
                Some(o) => {
                    o.units.extend(units);
                    o.media.extend(v.media);
                    o.sources.extend(v.sources);
                }
            }
        }
        Ok(out.unwrap())
    }
}
