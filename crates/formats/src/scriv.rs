//! Scrivener-Projekte (Version 2 und 3) einlesen: Ordner `Name.scriv`.
use anyhow::{anyhow, Result};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use suite_core::Node;
use suite_docx::xml::{parse, El};

pub struct Item {
    pub parent: Option<usize>,
    pub kind: String,
    pub title: String,
    pub meta: Value,
    pub text: Option<Node>,
}
pub struct Scriv {
    pub title: String,
    /// Manuskript: erster Eintrag ist die Wurzel
    pub draft: Vec<Item>,
    /// Alles außerhalb des Manuskripts
    pub other: Vec<Item>,
    /// Name, Typ, Datei
    pub media: Vec<(String, String, PathBuf)>,
    pub labels: Vec<(String, String)>,
    pub statuses: Vec<String>,
    pub warnings: Vec<String>,
}
fn t(e: &El, p: &[&str]) -> String {
    e.path(p).map(|x| x.text()).unwrap_or_default().trim().to_string()
}
fn attr<'a>(e: &'a El, k: &str) -> &'a str {
    e.attrs.iter().find(|a| a.0 == k).map(|a| a.1.as_str()).unwrap_or("")
}

pub fn read(dir: &Path) -> Result<Scriv> {
    let f = std::fs::read_dir(dir)?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "scrivx")).ok_or_else(|| anyhow!("Kein Scrivener-Projekt: Die .scrivx-Datei fehlt."))?;
    let title = f.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let x = parse(String::from_utf8_lossy(&std::fs::read(&f)?).trim_start_matches('\u{FEFF}'))?;
    let mut s = Scriv { title, draft: vec![], other: vec![], media: vec![], labels: vec![], statuses: vec![], warnings: vec![] };
    let hex = |c: &str| {
        let v: Vec<u8> = c.split_whitespace().filter_map(|x| x.parse::<f32>().ok()).map(|x| (x * 255.0) as u8).collect();
        if v.len() == 3 { format!("#{}", v.iter().map(|x| format!("{x:02x}")).collect::<String>()) } else { "#888888".into() }
    };
    let (mut lab, mut sta, mut kw): (HashMap<String, String>, HashMap<String, String>, HashMap<String, String>) = Default::default();
    for l in x.deep("LabelSettings").and_then(|l| l.deep("Labels")).iter().flat_map(|l| l.els()) {
        if attr(l, "ID") != "-1" {
            lab.insert(attr(l, "ID").into(), l.text());
            s.labels.push((l.text(), hex(attr(l, "Color"))));
        }
    }
    for l in x.deep("StatusSettings").and_then(|l| l.deep("StatusItems")).iter().flat_map(|l| l.els()) {
        if attr(l, "ID") != "-1" {
            sta.insert(attr(l, "ID").into(), l.text());
            s.statuses.push(l.text());
        }
    }
    fn kws(e: &El, m: &mut HashMap<String, String>) {
        for k in e.els().filter(|k| k.name == "Keyword") {
            m.insert(attr(k, "ID").into(), t(k, &["Title"]));
            if let Some(c) = k.find("Children") {
                kws(c, m);
            }
        }
    }
    if let Some(k) = x.find("Keywords") {
        kws(k, &mut kw);
    }
    let binder = x.find("Binder").ok_or_else(|| anyhow!("Das Scrivener-Projekt hat keinen Binder."))?;
    let c = C { dir, lab: &lab, sta: &sta, kw: &kw };
    for b in binder.els().filter(|b| b.name == "BinderItem") {
        let ty = attr(b, "Type");
        if ty == "DraftFolder" {
            let mut v = std::mem::take(&mut s.draft);
            c.item(b, None, 0, &mut v, &mut s, true);
            s.draft = v;
        } else if ty != "TrashFolder" {
            let mut v = std::mem::take(&mut s.other);
            c.item(b, None, 0, &mut v, &mut s, false);
            s.other = v;
        }
    }
    if s.draft.is_empty() {
        return Err(anyhow!("Im Scrivener-Projekt gibt es keinen Manuskript-Ordner."));
    }
    Ok(s)
}
struct C<'a> {
    dir: &'a Path,
    lab: &'a HashMap<String, String>,
    sta: &'a HashMap<String, String>,
    kw: &'a HashMap<String, String>,
}
impl C<'_> {
    fn item(&self, b: &El, parent: Option<usize>, depth: usize, out: &mut Vec<Item>, s: &mut Scriv, draft: bool) {
        // Kennungen stammen aus der Datei: nur harmlose Zeichen als Pfad zulassen
        let id: String = if attr(b, "UUID").is_empty() { attr(b, "ID") } else { attr(b, "UUID") }.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
        let ty = attr(b, "Type");
        let title = t(b, &["Title"]);
        let v3 = self.dir.join("Files/Data").join(&id);
        let v2 = self.dir.join("Files/Docs");
        let first = |v: &[PathBuf]| v.iter().find(|p| p.is_file()).cloned();
        let rtf = first(&[v3.join("content.rtf"), v2.join(format!("{id}.rtf"))]);
        let txt = first(&[v3.join("synopsis.txt"), v2.join(format!("{id}_synopsis.txt"))]);
        let nt = first(&[v3.join("notes.rtf"), v2.join(format!("{id}_notes.rtf"))]);
        let mut m = Map::new();
        if let Some(p) = txt {
            m.insert("synopsis".into(), json!(String::from_utf8_lossy(&std::fs::read(p).unwrap_or_default()).trim()));
        }
        if let Some(p) = nt {
            m.insert("notes".into(), json!(crate::rtf::read(&std::fs::read(p).unwrap_or_default()).plain()));
        }
        if t(b, &["MetaData", "IncludeInCompile"]) == "No" {
            m.insert("compile".into(), json!(false));
        }
        if let Some(l) = self.lab.get(&t(b, &["MetaData", "LabelID"])) {
            m.insert("label".into(), json!(l));
        }
        if let Some(l) = self.sta.get(&t(b, &["MetaData", "StatusID"])) {
            m.insert("status".into(), json!(l));
        }
        let ks: Vec<&String> = b.find("Keywords").iter().flat_map(|k| k.els()).filter_map(|k| self.kw.get(k.text().trim())).collect();
        if !ks.is_empty() {
            m.insert("keywords".into(), json!(ks));
        }
        if let Some(g) = b.path(&["Target"]).and_then(|t| t.text().trim().parse::<i64>().ok()).filter(|g| *g > 0) {
            m.insert("target".into(), json!(g));
        }
        let kids: Vec<&El> = b.find("Children").iter().flat_map(|c| c.els()).filter(|c| c.name == "BinderItem").collect();
        if !matches!(ty, "Text" | "Folder" | "DraftFolder" | "ResearchFolder" | "Root" | "") {
            // Bilder, PDFs und andere Dateien
            let d = if v3.is_dir() { std::fs::read_dir(&v3).ok().and_then(|r| r.flatten().map(|e| e.path()).find(|p| p.file_stem().is_some_and(|s| s == "content"))) } else { std::fs::read_dir(&v2).ok().and_then(|r| r.flatten().map(|e| e.path()).find(|p| p.file_stem().is_some_and(|s| s.to_string_lossy() == id))) };
            match d {
                Some(p) => s.media.push((title.clone(), ty.into(), p)),
                None => s.warnings.push(format!("Datei nicht gefunden: {title}")),
            }
            if kids.is_empty() {
                return;
            }
        }
        let kind = if !draft {
            if parent.is_none() || !kids.is_empty() { "folder" } else { "note" }
        } else if parent.is_none() {
            "manuscript"
        } else if !kids.is_empty() || ty == "Folder" {
            let deep = kids.iter().any(|k| k.find("Children").is_some_and(|c| c.els().next().is_some()) || attr(k, "Type") == "Folder");
            if deep && depth == 1 { "part" } else { "chapter" }
        } else {
            "scene"
        };
        let text = rtf.map(|p| crate::rtf::read(&std::fs::read(p).unwrap_or_default())).filter(|n| !n.content.is_empty());
        let me = out.len();
        out.push(Item { parent, kind: kind.into(), title: if title.is_empty() { "Ohne Titel".into() } else { title }, meta: Value::Object(m), text });
        for k in kids {
            self.item(k, Some(me), depth + 1, out, s, draft);
        }
    }
}
