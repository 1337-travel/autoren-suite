use crate::{umzug, App, A};
use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;
use suite_core::markdown::from_markdown;
use suite_core::project::Project;
use suite_core::Node;
use suite_docx::merge::{merge, sections, Input, Merged};
use suite_docx::read::{IBlock, Imported, Role};

pub struct Pending {
    project: std::path::PathBuf,
    before: BTreeMap<String, Node>,
    outline: Vec<(usize, String, String)>,
    comments_before: BTreeMap<String, Value>,
    pub m: Merged,
    pub media: BTreeMap<String, (String, String, Vec<u8>)>,
}
type Item = (Option<usize>, String, String, Value, Option<Node>);

pub fn root(p: &Project) -> Result<String> {
    p.linear(false)?.iter().find(|x| x.1["kind"] == "manuscript").and_then(|x| x.1["id"].as_str().map(String::from)).ok_or_else(|| anyhow!("Das Projekt hat kein Manuskript."))
}
/// Gliederung aus einer Vorlage: [{kind,title,extra,children}]. Ersetzt die leere Startszene.
pub fn template(p: &mut Project, t: &[Value]) -> Result<()> {
    let r = root(p)?;
    fn go(v: &[Value], par: Option<usize>, o: &mut Vec<Item>) {
        for n in v {
            let i = o.len();
            o.push((par, n["kind"].as_str().unwrap_or("scene").into(), n["title"].as_str().unwrap_or("").into(), n.get("extra").cloned().unwrap_or(json!({})), n["text"].as_str().map(from_markdown)));
            go(n["children"].as_array().map(|a| a.as_slice()).unwrap_or(&[]), Some(i), o);
        }
    }
    let mut o = vec![];
    go(t, None, &mut o);
    if o.is_empty() {
        return Ok(());
    }
    let old: Vec<String> = p.manuscript(false)?.iter().filter(|x| x.0 == 0).filter_map(|x| x.1["id"].as_str().map(String::from)).collect();
    p.import_nodes(Some(&r), o)?;
    p.node_trash(&old, true)?;
    p.purge_trash(0)?;
    Ok(())
}
pub fn duplicate(p: &mut Project, id: &str) -> Result<String> {
    let l = p.linear(false)?;
    let at = l.iter().position(|x| x.1["id"] == json!(id)).context("Eintrag nicht gefunden")?;
    let d = l[at].0;
    let mut stack: Vec<(usize, usize)> = vec![];
    let mut o: Vec<Item> = vec![];
    for (depth, m) in l[at..].iter().enumerate().take_while(|(i, x)| *i == 0 || x.0 > d).map(|x| x.1) {
        while stack.last().is_some_and(|s| s.0 >= *depth) {
            stack.pop();
        }
        let mut e = m.clone();
        let sid = e.remove("id").and_then(|x| x.as_str().map(String::from)).unwrap_or_default();
        for k in ["words", "chars", "updated", "created", "kind", "title"] {
            e.remove(k);
        }
        let t = m.get("title").and_then(|t| t.as_str()).unwrap_or("");
        let n = p.scene_node(&sid)?;
        let par = stack.last().map(|s| s.1);
        stack.push((*depth, o.len()));
        o.push((par, m["kind"].as_str().unwrap_or("scene").into(), if par.is_none() { format!("{t} (Kopie)") } else { t.into() }, Value::Object(e), Some(n).filter(|n| !n.content.is_empty())));
    }
    let parent = l[..at].iter().rev().find(|x| x.0 + 1 == d).and_then(|x| x.1["id"].as_str().map(String::from));
    let ids = p.import_nodes(parent.as_deref(), o)?;
    // direkt hinter das Original stellen
    let sibs = l.iter().take(at).rev().take_while(|x| x.0 >= d).filter(|x| x.0 == d).count();
    p.node_move(&ids[..1], parent.as_deref(), sibs + 1)?;
    Ok(ids[0].clone())
}

/// Text in Kapitel und Szenen aufteilen.
pub(crate) fn items(blocks: Vec<IBlock>, level: i64, scenes: bool, name: &str) -> Vec<Item> {
    let secs = sections(blocks, level, scenes);
    let parts = secs.iter().any(|s| s.level == 1) && secs.iter().any(|s| s.level == 2);
    let mut o: Vec<Item> = vec![];
    let mut part: Option<usize> = None;
    let mut sn = 0;
    for s in secs {
        let is_part = parts && s.level == 1 && s.scenes.iter().all(|x| x.is_empty());
        let t = if s.title.is_empty() { name.to_string() } else { s.title.clone() };
        let i = o.len();
        if is_part {
            part = Some(i);
            o.push((None, "part".into(), t, json!({}), None));
            continue;
        }
        o.push((if s.level > 1 { part } else { None }, "chapter".into(), t, json!({}), None));
        for sc in s.scenes {
            sn += 1;
            let first: String = sc.iter().map(|b| b.plain()).find(|x| !x.trim().is_empty()).unwrap_or_default().split_whitespace().take(5).collect::<Vec<_>>().join(" ");
            o.push((Some(i), "scene".into(), if first.is_empty() { format!("Szene {sn}") } else { first }, json!({}), Some(Node::doc(sc))));
        }
    }
    o
}
pub(crate) fn wrap(n: Node) -> Vec<IBlock> {
    n.content.into_iter().map(|node| IBlock { node, scene: None, role: Role::Text }).collect()
}
pub(crate) fn text_of(b: &[u8]) -> String {
    match String::from_utf8(b.to_vec()) {
        Ok(s) => s.trim_start_matches('\u{FEFF}').to_string(),
        // Alte Windows-Dateien
        Err(_) => b.iter().map(|c| match c { 0x84 => '„', 0x93 => '“', 0x94 => '”', 0x96 => '–', 0x97 => '—', 0x85 => '…', 0x80 => '€', 0x91 => '‘', 0x92 => '’', c => *c as char }).collect(),
    }
}

impl App {
    pub(crate) fn import(&self, cmd: &str, a: &A) -> Result<Value> {
        match cmd {
            "file" => {
                let path = Path::new(a.s("path")?);
                let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                let ext = path.extension().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
                if ext == "scriv" || ext == "scrivx" {
                    return self.scriv(if ext == "scrivx" { path.parent().unwrap_or(path) } else { path });
                }
                // Umzug mit Figuren, Orten und Notizen
                let moved = if path.is_dir() {
                    Some(umzug::folder(path)?)
                } else if matches!(ext.as_str(), "zip" | "textpack" | "pltr" | "yw7" | "yw6") {
                    let d = std::fs::read(path).context("Datei kann nicht gelesen werden")?;
                    Some(match ext.as_str() {
                        "pltr" => umzug::plottr(&text_of(&d))?,
                        "yw7" | "yw6" => umzug::ywriter(&text_of(&d))?,
                        _ => umzug::archive(&d, &name)?,
                    })
                } else {
                    None
                };
                if let Some(m) = moved {
                    return self.moved(m, a);
                }
                let d = std::fs::read(path).context("Datei kann nicht gelesen werden")?;
                let level = a.i("level", 2);
                let split = a.0.get("scenes").and_then(|x| x.as_bool()).unwrap_or(true);
                let mut warn = vec![];
                let mut media = BTreeMap::new();
                let mut comments: Vec<(String, Value)> = vec![];
                let mut meta = json!({});
                let its = match ext.as_str() {
                    "docx" | "docm" | "dotx" => {
                        let i = suite_docx::read(&d)?;
                        if i.manifest.is_some() && !a.b("fresh") && self.with(|p| Ok(known(p, &i))).unwrap_or(false) {
                            return Ok(json!({"word_return": true}));
                        }
                        warn = i.warnings.clone();
                        let map: BTreeMap<String, String> = i.comments.iter().map(|c| (c.num.clone(), suite_core::project::new_id())).collect();
                        for c in &i.comments {
                            comments.push((map[&c.num].clone(), json!({"author": c.author, "date": c.date, "text": c.text, "parent": c.parent.as_ref().and_then(|p| map.get(p)), "resolved": c.done})));
                        }
                        media = i.media;
                        if !i.author.is_empty() {
                            meta["author"] = json!(i.author);
                        }
                        let mut b = i.blocks;
                        for x in &mut b {
                            suite_docx::merge::plain_notes(std::slice::from_mut(&mut x.node));
                            x.node.walk_mut(&mut |n| {
                                for m in &mut n.marks {
                                    if m.kind == "comment" {
                                        if let Some(id) = map.get(m.attr("id")) {
                                            m.attrs.insert("id".into(), json!(id));
                                        }
                                    }
                                }
                            });
                        }
                        items(b, level, split, &name)
                    }
                    "md" | "markdown" | "txt" => {
                        let t = text_of(&d);
                        let n = if ext == "txt" { Node::doc(t.replace("\r\n", "\n").split(if t.contains("\n\n") || t.contains("\r\n\r\n") { "\n\n" } else { "\n" }).map(|p| p.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|p| !p.is_empty()).map(|p| if matches!(p.as_str(), "***" | "* * *" | "#" | "---") { Node::new("scene_break") } else { Node::para(&p) }).collect()) } else { from_markdown(strip_yaml(&t)) };
                        items(wrap(n), level, split, &name)
                    }
                    "rtf" => items(wrap(suite_formats::rtf::read(&d)), level, split, &name),
                    "fountain" | "fdx" => {
                        let s = if ext == "fdx" { suite_formats::screenplay::read_fdx(&text_of(&d))? } else { suite_formats::screenplay::read_fountain(&text_of(&d)) };
                        screenplay(s.blocks, &name)
                    }
                    "odt" | "ott" => items(wrap(Node::doc(umzug::odt(&d)?)), level, split, &name),
                    "html" | "htm" | "xhtml" => items(wrap(Node::doc(umzug::html(&text_of(&d)))), level, split, &name),
                    "epub" => {
                        let (b, author, w) = umzug::epub(&d)?;
                        warn = w;
                        if !author.is_empty() {
                            meta["author"] = json!(author);
                        }
                        items(wrap(Node::doc(b)), level, split, &name)
                    }
                    _ => bail!("Dieses Dateiformat wird nicht eingelesen: .{ext}"),
                };
                let words: usize = its.iter().filter_map(|i| i.4.as_ref()).map(|n| suite_core::doc::count(&n.plain()).words).sum();
                let (ch, sc) = (its.iter().filter(|i| i.1 == "chapter").count(), its.iter().filter(|i| i.1 == "scene").count());
                if a.b("preview") {
                    return Ok(json!({"chapters": ch, "scenes": sc, "words": words, "warnings": warn, "comments": comments.len(), "outline": its.iter().take(400).map(|i| json!({"kind": i.1, "title": i.2})).collect::<Vec<_>>()}));
                }
                self.with(|p| {
                    let r = match a.so("parent") {
                        Some(x) => x.to_string(),
                        None => root(p)?,
                    };
                    for (n, m, b) in media.values() {
                        p.media_add(n, m, b)?;
                    }
                    for (id, c) in &comments {
                        p.collection_put("comments", id, c, true)?;
                    }
                    drop_empty(p)?;
                    let ids = p.import_nodes(Some(&r), its)?;
                    Ok(json!({"chapters": ch, "scenes": sc, "words": words, "warnings": warn, "comments": comments.len(), "first": ids.first()}))
                })
            }
            "word_check" => {
                let d = std::fs::read(a.s("path")?).context("Datei kann nicht gelesen werden")?;
                let imp = suite_docx::read(&d)?;
                let (r, pend) = self.with(|p| word_merge(p, &imp, a.b("format")))?;
                self.lock().word = Some(Pending { media: imp.media, ..pend });
                Ok(r)
            }
            "word_apply" => {
                let mut g = self.lock();
                let w = g.word.take().ok_or_else(|| anyhow!("Es wartet keine Word-Datei."))?;
                let p = g.p.as_mut().ok_or_else(|| anyhow!("Kein Projekt geöffnet."))?;
                let stale = "Das Buch wurde seit der Vorschau geändert. Bitte prüfe die Word-Datei erneut.";
                if w.project != p.dir || w.outline != word_outline(p)? ||
                    p.collection("comments").as_object().into_iter().flatten().map(|(k, v)| (k.clone(), v.clone())).collect::<BTreeMap<_, _>>() != w.comments_before {
                    bail!("{stale}");
                }
                for (id, before) in &w.before {
                    if &p.scene_node(id)? != before { bail!("{stale}"); }
                }
                let now = chrono::Local::now().format("%d.%m.%Y %H:%M").to_string();
                for (n, m, b) in w.media.values() {
                    p.media_add(n, m, b)?;
                }
                for id in w.m.scenes.keys() {
                    p.snapshot_create(Some(id), &format!("Vor Word-Import {now}"), "word")?;
                }
                for (id, c) in &w.m.comments {
                    p.collection_put("comments", id, c, false)?;
                }
                let mut ids: Vec<String> = w.m.scenes.keys().cloned().collect();
                p.set_scenes("Word-Datei übernehmen", w.m.scenes.into_iter().collect())?;
                for (id, t) in &w.m.titles {
                    p.node_update(&[id.clone()], &json!({"title": t}))?;
                }
                if !w.m.lost.is_empty() {
                    let n = p.import_nodes(None, vec![(None, "folder".into(), format!("Nicht zugeordnet aus Word {now}"), json!({}), None), (Some(0), "scene".into(), "Textstellen ohne Szene".into(), json!({}), Some(Node::doc(w.m.lost)))])?;
                    ids.extend(n.into_iter().skip(1));
                }
                Ok(json!({"scenes": ids}))
            }
            "word_cancel" => {
                self.lock().word = None;
                Ok(json!(true))
            }
            _ => bail!("Unbekannter Import: {cmd}"),
        }
    }
    /// Umzug aus einem Planungs- oder Schreibprogramm: Manuskript, Codex, Stränge und Notizen.
    fn moved(&self, mut m: umzug::Moved, a: &A) -> Result<Value> {
        let words: usize = m.items.iter().filter_map(|i| i.4.as_ref()).map(|n| suite_core::doc::count(&n.plain()).words).sum();
        let (ch, sc) = (m.items.iter().filter(|i| i.1 == "chapter").count(), m.items.iter().filter(|i| i.1 == "scene").count());
        let mut o = json!({"chapters": ch, "scenes": sc, "words": words, "warnings": m.warn, "comments": 0, "codex": m.codex.len(), "notes": m.notes.len()});
        if a.b("preview") {
            o["outline"] = json!(m.items.iter().take(400).map(|i| json!({"kind": i.1, "title": i.2})).collect::<Vec<_>>());
            o["moved"] = json!(true);
            return Ok(o);
        }
        self.with(|p| {
            let r = root(p)?;
            drop_empty(p)?;
            let have: BTreeMap<String, String> = p.collection("codex").as_object().into_iter().flatten().filter_map(|(i, e)| Some((e["name"].as_str()?.to_lowercase(), i.clone()))).collect();
            let mut ids = have.clone();
            for (k, n, e) in &m.codex {
                // Gibt es den Namen schon, bleibt der vorhandene Eintrag, wie er ist
                if have.contains_key(&n.to_lowercase()) {
                    continue;
                }
                let mut e = e.clone();
                e["kind"] = json!(k);
                e["name"] = json!(n);
                let id = p.collection_put("codex", "", &e, true)?;
                ids.insert(n.to_lowercase(), id);
            }
            let mut lines = vec![];
            for (i, (n, c)) in m.lines.iter().enumerate() {
                lines.push(p.collection_put("plot", "", &json!({"kind": "strang", "name": n, "color": if c.is_empty() { "#2b42ae" } else { c }, "order": i}), true)?);
            }
            for i in &mut m.items {
                if let Some(e) = i.3.as_object_mut() {
                    if let Some(l) = e.remove("lines") {
                        let v: Vec<&String> = l.as_array().into_iter().flatten().filter_map(|x| lines.get(x.as_u64()? as usize)).collect();
                        if !v.is_empty() {
                            e.insert("lines".into(), json!(v));
                        }
                    }
                    if let Some(id) = e.remove("pov_name").and_then(|n| ids.get(&n.as_str()?.to_lowercase()).cloned()) {
                        e.insert("pov".into(), json!(id));
                    }
                    e.retain(|_, v| v.as_str() != Some(""));
                }
            }
            let first = p.import_nodes(Some(&r), m.items)?;
            if !m.notes.is_empty() {
                p.import_nodes(None, m.notes)?;
            }
            o["first"] = json!(first.first());
            Ok(o)
        })
    }
    fn scriv(&self, dir: &Path) -> Result<Value> {
        let s = suite_formats::scriv::read(dir)?;
        let words: usize = s.draft.iter().filter_map(|i| i.text.as_ref()).map(|n| suite_core::doc::count(&n.plain()).words).sum();
        self.with(|p| {
            let r = root(p)?;
            drop_empty(p)?;
            // Wurzel des Manuskripts überspringen, Verweise um eins verschieben
            let own = s.draft[0].text.clone();
            let mut its: Vec<Item> = s.draft.into_iter().skip(1).map(|i| (i.parent.and_then(|x| x.checked_sub(1)), i.kind, i.title, i.meta, i.text)).collect();
            // Text an Kapiteln als eigene Szene führen
            let n = its.len();
            for k in 0..n {
                if its[k].1 != "scene" && its[k].4.is_some() {
                    let t = its[k].4.take();
                    its.push((Some(k), "scene".into(), its[k].2.clone(), json!({"front_of_chapter": true}), t));
                }
            }
            if let Some(t) = own {
                its.push((None, "scene".into(), "Manuskript".into(), json!({}), Some(t)));
            }
            let sc = its.iter().filter(|i| i.1 == "scene").count();
            let ids = p.import_nodes(Some(&r), its)?;
            for id in &ids {
                // Kapiteltext gehört vor die übrigen Szenen
                if p.linear(false)?.iter().any(|x| x.1["id"] == json!(id) && x.1.get("front_of_chapter").is_some()) {
                    let l = p.linear(false)?;
                    let at = l.iter().position(|x| x.1["id"] == json!(id)).unwrap();
                    let par = l[..at].iter().rev().find(|x| x.0 + 1 == l[at].0).and_then(|x| x.1["id"].as_str().map(String::from));
                    p.node_move(&[id.clone()], par.as_deref(), 0)?;
                    p.node_update(&[id.clone()], &json!({"front_of_chapter": null}))?;
                }
            }
            p.import_nodes(None, s.other.into_iter().map(|i| (i.parent, i.kind, i.title, i.meta, i.text)).collect())?;
            let mut files = 0;
            if !s.media.is_empty() {
                let f = p.node_create(None, None, "folder", "Recherche-Dateien", &json!({}))?;
                for (t, _, path) in &s.media {
                    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    let mime = crate::mime_of(&name);
                    let sha = p.media_add(&name, mime, &std::fs::read(path)?)?;
                    p.node_create(Some(&f), None, "file", t, &json!({"media": sha, "mime": mime}))?;
                    files += 1;
                }
            }
            if !s.labels.is_empty() {
                p.collection_put("settings", "labels", &json!({"list": s.labels.iter().map(|l| json!({"name": l.0, "color": l.1})).collect::<Vec<_>>()}), true)?;
            }
            if !s.statuses.is_empty() {
                p.collection_put("settings", "status", &json!({"list": s.statuses}), true)?;
            }
            Ok(json!({"title": s.title, "scenes": sc, "words": words, "files": files, "warnings": s.warnings, "first": ids.first()}))
        })
    }
}
fn strip_yaml(t: &str) -> &str {
    if let Some(r) = t.strip_prefix("---\n") {
        if let Some(e) = r.find("\n---\n") {
            return &r[e + 5..];
        }
    }
    t
}
fn screenplay(blocks: Vec<Node>, name: &str) -> Vec<Item> {
    let mut o: Vec<Item> = vec![(None, "chapter".into(), name.into(), json!({}), None)];
    let mut cur: Vec<Node> = vec![];
    let mut title = String::from("Anfang");
    let mut par = 0;
    let mut syn = String::new();
    let flush = |o: &mut Vec<Item>, cur: &mut Vec<Node>, t: &str, par: usize, syn: &mut String| {
        if !cur.is_empty() {
            o.push((Some(par), "scene".into(), t.into(), json!({"synopsis": std::mem::take(syn)}), Some(Node::doc(std::mem::take(cur)))));
        }
    };
    for b in blocks {
        if b.kind == "heading" {
            flush(&mut o, &mut cur, &title, par, &mut syn);
            par = o.len();
            o.push((None, "chapter".into(), b.plain(), json!({}), None));
            continue;
        }
        if b.attr("fountain") == "synopsis" {
            syn = b.plain();
            continue;
        }
        if b.attr("kind") == "scene" {
            flush(&mut o, &mut cur, &title, par, &mut syn);
            title = b.plain();
        }
        cur.push(b);
    }
    flush(&mut o, &mut cur, &title, par, &mut syn);
    // Kapitel ohne Inhalt weglassen
    if o.len() > 1 && !o.iter().any(|i| i.0 == Some(0)) {
        o.remove(0);
        for i in &mut o {
            i.0 = i.0.map(|x| x - 1);
        }
    }
    o
}
/// Leere Startkapitel eines neuen Projekts vor dem Import entfernen.
fn drop_empty(p: &mut Project) -> Result<()> {
    if p.total_words()? == 0 {
        let v = p.manuscript(false)?;
        if v.len() <= 2 && v.iter().all(|x| x.1.get("synopsis").and_then(|s| s.as_str()).unwrap_or("").is_empty()) {
            let ids: Vec<String> = v.iter().filter(|x| x.0 == 0).filter_map(|x| x.1["id"].as_str().map(String::from)).collect();
            p.node_trash(&ids, true)?;
        }
    }
    Ok(())
}
fn known(p: &Project, i: &Imported) -> bool {
    i.manifest.as_ref().and_then(|m| m["export"].as_str()).is_some_and(|e| p.export_load(e).is_ok())
}
fn word_outline(p: &Project) -> Result<Vec<(usize, String, String)>> {
    Ok(p.linear(false)?.into_iter().map(|(depth, m)| {
        (depth, m["id"].as_str().unwrap_or_default().into(), m.get("title").and_then(Value::as_str).unwrap_or_default().into())
    }).collect())
}
fn word_merge(p: &mut Project, imp: &Imported, format: bool) -> Result<(Value, Pending)> {
    let m = imp.manifest.as_ref().ok_or_else(|| anyhow!("Diese Word-Datei stammt nicht aus diesem Programm. Bitte über „Datei einlesen“ öffnen."))?;
    let ex = p.export_load(m["export"].as_str().unwrap_or("")).map_err(|_| anyhow!("Zu dieser Word-Datei gibt es in diesem Projekt keinen passenden Export."))?;
    let base: BTreeMap<String, Node> = serde_json::from_value(ex["scenes"].clone())?;
    let order: Vec<String> = serde_json::from_value(ex["order"].clone())?;
    let titles: BTreeMap<String, String> = serde_json::from_value(ex["titles"].clone())?;
    let mut ours = BTreeMap::new();
    let mut gone = vec![];
    let have = p.scene_ids();
    for id in base.keys() {
        if have.contains(id) {
            ours.insert(id.clone(), p.scene_node(id)?);
        } else {
            gone.push(titles.get(id).cloned().unwrap_or_default());
        }
    }
    let comments: BTreeMap<String, Value> = p.collection("comments").as_object().cloned().unwrap_or_default().into_iter().collect();
    let s = p.collection_get("settings", "project");
    let g = |k: &str| s[k].as_str().unwrap_or("").to_string();
    let r = merge(imp, &Input { base: &base, ours: &ours, order: &order, titles: &titles, comments: &comments, check_format: format, now: chrono::Utc::now().to_rfc3339(), ignore: vec![g("title"), g("subtitle"), g("author")] });
    let mut r = r;
    let mut warn = r.warnings.clone();
    warn.extend(imp.warnings.iter().cloned());
    for t in gone {
        warn.push(format!("Szene wurde inzwischen endgültig gelöscht: {t}"));
    }
    r.scenes.retain(|k, _| ours.contains_key(k));
    let mut rows = vec![];
    for x in &r.reports {
        let n = x.insertions + x.deletions + x.formats + x.comments + x.untracked + x.conflicts.len();
        if n > 0 {
            let mut v = serde_json::to_value(x)?;
            v["title"] = json!(titles.get(&x.id));
            rows.push(v);
        }
    }
    // Unveränderte Szenen gar nicht erst anfassen
    let changed: Vec<String> = r.scenes.iter().filter(|(k, n)| ours.get(*k) != Some(n)).map(|x| x.0.clone()).collect();
    r.scenes.retain(|k, _| changed.contains(k));
    let moved = moved_between(&r.scenes, &titles);
    let v = json!({"moved": moved, "reports": rows, "warnings": warn, "lost": r.lost.len(), "titles": r.titles, "scenes": changed, "comments": r.comments.len(), "date": ex["date"]});
    Ok((v, Pending { project: p.dir.clone(), before: ours, outline: word_outline(p)?, comments_before: comments, m: r, media: BTreeMap::new() }))
}

/// Absätze, die im Lektorat aus einer Szene in eine andere gewandert sind: dort gelöscht, hier eingefügt.
fn moved_between(scenes: &BTreeMap<String, Node>, titles: &BTreeMap<String, String>) -> Vec<Value> {
    let runs = |n: &Node, k: &str| -> Vec<String> {
        let whole = if k == "ins" { "mark_ins" } else { "mark_del" };
        n.textblocks().iter().map(|b| b.content.iter().filter(|c| c.has_mark(k) || b.attrs.get(whole).is_some_and(|v| v.is_object()) && !c.has_mark(if k == "ins" { "del" } else { "ins" })).filter_map(|c| c.text.as_deref()).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")).filter(|t| t.chars().count() >= 40).collect()
    };
    let del: Vec<(&String, String)> = scenes.iter().flat_map(|(i, n)| runs(n, "del").into_iter().map(move |t| (i, t))).collect();
    let mut o = vec![];
    for (to, n) in scenes {
        for t in runs(n, "ins") {
            if let Some((from, _)) = del.iter().find(|(i, d)| *i != to && *d == t) {
                o.push(json!({"text": t.chars().take(120).collect::<String>(), "from": titles.get(*from), "to": titles.get(to)}));
            }
        }
    }
    o
}
#[cfg(test)]
mod tests {
    use super::*;
    use suite_core::doc::Mark;
    #[test]
    fn verschoben() {
        let t = "Der Fährmann schob das Boot ins Wasser und wartete auf den Morgen.";
        let p = |k: &str| Node::doc(vec![Node::new("paragraph").children(vec![Node::text(t).mark(Mark::new(k))])]);
        let s = BTreeMap::from([("a".to_string(), p("del")), ("b".to_string(), p("ins"))]);
        let n = BTreeMap::from([("a".to_string(), "Eins".to_string()), ("b".to_string(), "Zwei".to_string())]);
        let v = moved_between(&s, &n);
        assert_eq!((v.len(), v[0]["from"].as_str(), v[0]["to"].as_str()), (1, Some("Eins"), Some("Zwei")));
        assert!(moved_between(&BTreeMap::from([("a".to_string(), p("del"))]), &n).is_empty());
    }
}
