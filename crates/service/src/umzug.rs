//! Umzug aus anderen Programmen: OpenDocument, HTML, E-Book, Plottr, yWriter, Ordner mit Markdown (Obsidian, Ulysses, Longform) und Projekt-ZIPs (Novelcrafter, TextBundle).
use anyhow::{bail, Context, Result};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use suite_core::doc::Mark;
use suite_core::markdown::from_markdown;
use suite_core::Node;
use suite_docx::xml::{parse, El, Package, X};

pub type Item = (Option<usize>, String, String, Value, Option<Node>);
#[derive(Default)]
pub struct Moved {
    pub items: Vec<Item>,
    /// Art, Name, Felder
    pub codex: Vec<(String, String, Value)>,
    /// Notizen außerhalb des Manuskripts
    pub notes: Vec<Item>,
    /// Plotstränge: Name, Farbe. Szenen verweisen über „lines“ auf den Platz in dieser Liste.
    pub lines: Vec<(String, String)>,
    pub warn: Vec<String>,
    pub author: String,
}
const MAX_FILES: usize = 6000;
const MAX_TEXT: u64 = 40 << 20;

// ---------- HTML ----------
fn squeeze(s: &str) -> String {
    let mut o = String::new();
    let mut sp = false;
    for c in s.chars() {
        if c.is_whitespace() && c != '\u{A0}' && c != '\u{202F}' {
            sp = true;
        } else {
            if sp {
                o.push(' ');
            }
            sp = false;
            o.push(c);
        }
    }
    if sp {
        o.push(' ');
    }
    o
}
fn trim(mut v: Vec<Node>) -> Vec<Node> {
    if let Some(t) = v.first_mut().and_then(|n| n.text.as_mut()) {
        *t = t.trim_start().to_string();
    }
    if let Some(t) = v.last_mut().and_then(|n| n.text.as_mut()) {
        *t = t.trim_end().to_string();
    }
    v.retain(|n| n.text.as_ref().is_none_or(|t| !t.is_empty()));
    v
}
struct Html {
    out: Vec<Node>,
    run: Vec<Node>,
}
impl Html {
    fn flush(&mut self, wrap: impl Fn(Vec<Node>) -> Node) {
        let v = trim(std::mem::take(&mut self.run));
        if !v.is_empty() {
            self.out.push(wrap(v));
        }
    }
    fn para(&mut self) {
        self.flush(|v| Node::new("paragraph").children(v));
    }
    fn go(&mut self, n: &dom_query::NodeRef, marks: &[Mark], depth: usize) {
        if depth > 200 {
            return;
        }
        for k in n.children() {
            if k.is_text() {
                let s = squeeze(&k.text());
                let open = self.run.last().and_then(|x| x.text.as_deref()).is_none_or(|t| t.ends_with(' '));
                let s = if open { s.trim_start().to_string() } else { s };
                if !s.is_empty() {
                    let mut t = Node::text(&s);
                    t.marks = marks.to_vec();
                    self.run.push(t);
                }
                continue;
            }
            let Some(name) = k.node_name() else { continue };
            let name = name.to_lowercase();
            let class = k.attr("class").map(|c| c.to_lowercase()).unwrap_or_default();
            let style = k.attr("style").map(|c| c.to_lowercase().replace(' ', "")).unwrap_or_default();
            let with = |m: &str| -> Vec<Mark> { let mut v = marks.to_vec(); if !v.iter().any(|x| x.kind == m) { v.push(Mark::new(m)); } v };
            match name.as_str() {
                "script" | "style" | "head" | "nav" | "template" | "svg" | "noscript" | "button" | "form" => {}
                "br" => {
                    if !self.run.is_empty() {
                        self.run.push(Node::new("hard_break"));
                    }
                }
                "hr" => {
                    self.para();
                    self.out.push(Node::new("scene_break"));
                }
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                    self.para();
                    self.go(&k, marks, depth + 1);
                    let l = name[1..].parse::<i64>().unwrap_or(1);
                    self.flush(|v| Node::new("heading").with("level", l).children(v));
                }
                "b" | "strong" => self.go(&k, &with("strong"), depth + 1),
                "i" | "em" | "cite" => self.go(&k, &with("em"), depth + 1),
                "u" => self.go(&k, &with("underline"), depth + 1),
                "s" | "del" | "strike" => self.go(&k, &with("strike"), depth + 1),
                "sup" => self.go(&k, &with("sup"), depth + 1),
                "sub" => self.go(&k, &with("sub"), depth + 1),
                "span" | "font" | "a" | "small" | "abbr" | "time" | "label" | "code" | "q" => {
                    let m = if style.contains("font-style:italic") || class.contains("italic") { with("em") } else if style.contains("font-weight:bold") || style.contains("font-weight:7") || class.contains("bold") { with("strong") } else if style.contains("small-caps") { with("smallcaps") } else { marks.to_vec() };
                    self.go(&k, &m, depth + 1);
                }
                "ul" | "ol" => {
                    self.para();
                    let mut items = vec![];
                    for li in k.children().iter().filter(|x| x.node_name().is_some_and(|n| n.eq_ignore_ascii_case("li"))) {
                        let mut h = Html { out: vec![], run: vec![] };
                        h.go(li, &[], depth + 1);
                        h.para();
                        if !h.out.is_empty() {
                            items.push(Node::new("list_item").children(h.out));
                        }
                    }
                    if !items.is_empty() {
                        self.out.push(Node::new(if name == "ul" { "bullet_list" } else { "ordered_list" }).children(items));
                    }
                }
                "blockquote" => {
                    self.para();
                    let mut h = Html { out: vec![], run: vec![] };
                    h.go(&k, &[], depth + 1);
                    h.para();
                    if !h.out.is_empty() {
                        self.out.push(Node::new("blockquote").children(h.out));
                    }
                }
                "p" | "div" | "section" | "article" | "main" | "header" | "footer" | "body" | "td" | "th" | "tr" | "li" | "pre" | "figcaption" | "dt" | "dd" | "center" => {
                    self.para();
                    self.go(&k, marks, depth + 1);
                    let brk = self.run.iter().map(|n| n.text.as_deref().unwrap_or("")).collect::<String>();
                    if is_break(&brk) {
                        self.run.clear();
                        self.out.push(Node::new("scene_break"));
                    } else {
                        self.para();
                    }
                }
                _ => self.go(&k, marks, depth + 1),
            }
        }
    }
}
/// „* * *“, „***“, „#“, „❦“ und Verwandte
pub(crate) fn is_break(s: &str) -> bool {
    let t: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    !t.is_empty() && t.chars().count() <= 7 && t.chars().all(|c| "*#~•·–—-❦❧✽⁂†◆◇".contains(c))
}
pub fn html(s: &str) -> Vec<Node> {
    let d = dom_query::Document::from(s);
    let mut h = Html { out: vec![], run: vec![] };
    let b = d.select("body");
    match b.nodes().first() {
        Some(n) => h.go(n, &[], 0),
        None => h.go(&d.root(), &[], 0),
    }
    h.para();
    h.out
}

// ---------- OpenDocument ----------
pub fn odt(d: &[u8]) -> Result<Vec<Node>> {
    let mut z = Package::open(d)?;
    let mut st: HashMap<String, Vec<&'static str>> = HashMap::new();
    let mut par: HashMap<String, String> = HashMap::new();
    let c = z.xml("content.xml")?.context("In der OpenDocument-Datei fehlt der Text.")?;
    let s = z.xml("styles.xml")?;
    fn styles(e: &El, st: &mut HashMap<String, Vec<&'static str>>, par: &mut HashMap<String, String>) {
        for k in e.els() {
            if k.name.ends_with("style") && k.attr("name").is_some() && k.name.starts_with("style") {
                let n = k.attr("name").unwrap().to_string();
                if let Some(p) = k.attr("parent-style-name") {
                    par.insert(n.clone(), p.into());
                }
                let mut m = vec![];
                for t in k.els().filter(|t| t.name.ends_with("text-properties")) {
                    let a = |x: &str| t.attr(x).unwrap_or("");
                    if a("font-style") == "italic" { m.push("em"); }
                    if a("font-weight") == "bold" { m.push("strong"); }
                    if a("font-variant") == "small-caps" { m.push("smallcaps"); }
                    if !matches!(a("text-underline-style"), "" | "none") { m.push("underline"); }
                    if !matches!(a("text-line-through-style"), "" | "none") { m.push("strike"); }
                }
                st.insert(n, m);
            }
            styles(k, st, par);
        }
    }
    styles(&c, &mut st, &mut par);
    if let Some(s) = &s {
        styles(s, &mut st, &mut par);
    }
    struct O<'a> { st: &'a HashMap<String, Vec<&'static str>> }
    impl O<'_> {
        fn inline(&self, e: &El, marks: &[Mark], out: &mut Vec<Node>) {
            for k in &e.kids {
                match k {
                    X::T(t) => {
                        let mut n = Node::text(&t.replace(['\n', '\t'], " "));
                        n.marks = marks.to_vec();
                        if n.text.as_ref().is_some_and(|t| !t.is_empty()) { out.push(n); }
                    }
                    X::E(k) => match k.name.rsplit(':').next().unwrap_or("") {
                        "span" => {
                            let mut m = marks.to_vec();
                            for x in k.attr("style-name").and_then(|n| self.st.get(n)).into_iter().flatten() {
                                if !m.iter().any(|y| y.kind == *x) { m.push(Mark::new(x)); }
                            }
                            self.inline(k, &m, out);
                        }
                        "s" => out.push(Node::text(&" ".repeat(k.attr("c").and_then(|c| c.parse().ok()).unwrap_or(1usize).min(20)))),
                        "tab" => out.push(Node::text(" ")),
                        "line-break" => out.push(Node::new("hard_break")),
                        "note" => {
                            let mut v = vec![];
                            if let Some(b) = k.deep("text:note-body").or_else(|| k.deep("note-body")) {
                                for p in b.els() { self.inline(p, &[], &mut v); }
                            }
                            if !v.is_empty() { out.push(Node::new("footnote").children(v)); }
                        }
                        "annotation" | "annotation-end" | "tracked-changes" | "change" | "change-start" | "change-end" | "bookmark" | "bookmark-start" | "bookmark-end" | "soft-page-break" => {}
                        _ => self.inline(k, marks, out),
                    },
                }
            }
        }
        fn block(&self, e: &El, out: &mut Vec<Node>) {
            for k in e.els() {
                match k.name.rsplit(':').next().unwrap_or("") {
                    "h" => {
                        let mut v = vec![];
                        self.inline(k, &[], &mut v);
                        let v = trim(v);
                        if !v.is_empty() { out.push(Node::new("heading").with("level", k.attr("outline-level").and_then(|l| l.parse::<i64>().ok()).unwrap_or(1).clamp(1, 6)).children(v)); }
                    }
                    "p" => {
                        let base = k.attr("style-name").and_then(|n| self.st.get(n)).cloned().unwrap_or_default();
                        let m: Vec<Mark> = base.iter().map(|x| Mark::new(x)).collect();
                        let mut v = vec![];
                        self.inline(k, &m, &mut v);
                        let v = trim(v);
                        let t: String = v.iter().map(|n| n.text.as_deref().unwrap_or("")).collect();
                        if is_break(&t) { out.push(Node::new("scene_break")); } else if !v.is_empty() { out.push(Node::new("paragraph").children(v)); }
                    }
                    "list" => {
                        let mut items = vec![];
                        for li in k.els() { let mut v = vec![]; self.block(li, &mut v); if !v.is_empty() { items.push(Node::new("list_item").children(v)); } }
                        if !items.is_empty() { out.push(Node::new("bullet_list").children(items)); }
                    }
                    "tracked-changes" | "sequence-decls" | "forms" | "table" => {}
                    _ => self.block(k, out),
                }
            }
        }
    }
    let mut v = vec![];
    let body = c.deep("office:text").or_else(|| c.deep("text")).unwrap_or(&c);
    O { st: &st }.block(body, &mut v);
    // Formatvorlagen mit Namen „Überschrift 1“ zählen auch ohne Gliederungsebene, das erledigen Office-Programme selbst
    Ok(v)
}

// ---------- E-Book ----------
pub fn epub(d: &[u8]) -> Result<(Vec<Node>, String, Vec<String>)> {
    let mut z = Package::open(d)?;
    if z.bytes("META-INF/encryption.xml").is_some_and(|b| String::from_utf8_lossy(&b).contains("adept")) {
        bail!("Dieses E-Book ist kopiergeschützt und kann nicht eingelesen werden.");
    }
    let c = z.xml("META-INF/container.xml")?.context("Das ist kein gültiges E-Book.")?;
    let opf_path = c.deep("rootfile").and_then(|r| r.attr("full-path")).context("Das ist kein gültiges E-Book.")?.to_string();
    let opf = z.xml(&opf_path)?.context("Das ist kein gültiges E-Book.")?;
    let base = opf_path.rsplit_once('/').map(|x| format!("{}/", x.0)).unwrap_or_default();
    let author = opf.deep("dc:creator").map(|e| e.text()).unwrap_or_default();
    let mut href: HashMap<String, (String, String)> = HashMap::new();
    for i in opf.deep("manifest").iter().flat_map(|m| m.els()) {
        href.insert(i.attr("id").unwrap_or("").into(), (i.attr("href").unwrap_or("").into(), i.attr("properties").unwrap_or("").into()));
    }
    let mut out = vec![];
    let mut img = 0;
    for i in opf.deep("spine").iter().flat_map(|m| m.els()).take(MAX_FILES) {
        let Some((h, p)) = i.attr("idref").and_then(|x| href.get(x)) else { continue };
        if p.contains("nav") {
            continue;
        }
        let f = format!("{base}{}", h.split('#').next().unwrap_or("").replace("%20", " "));
        let Some(b) = z.bytes(&f) else { continue };
        let t = String::from_utf8_lossy(&b).to_string();
        img += t.matches("<img").count();
        let v = html(&t);
        // Jede Datei ohne Überschrift hängt am Kapitel davor
        out.extend(v);
    }
    let mut w = vec!["Ein E-Book ist eine fertige Ausgabe. Kapitel und Text kommen mit, Formate nur grob.".to_string()];
    if img > 0 {
        w.push(format!("Bilder kommen nicht mit: {img}"));
    }
    Ok((out, author, w))
}

// ---------- Ordner und ZIP mit Markdown ----------
fn front(t: &str) -> (Map<String, Value>, &str) {
    let mut m = Map::new();
    let t = t.trim_start_matches('\u{FEFF}');
    let Some(r) = t.strip_prefix("---\n").or_else(|| t.strip_prefix("---\r\n")) else { return (m, t) };
    let Some(e) = r.find("\n---") else { return (m, t) };
    let mut key = String::new();
    for l in r[..e].lines() {
        if let Some(x) = l.trim_start().strip_prefix("- ") {
            if !key.is_empty() {
                let e = m.entry(key.clone()).or_insert_with(|| json!([]));
                if !e.is_array() { *e = json!([]); }
                e.as_array_mut().unwrap().push(json!(x.trim().trim_matches(['"', '\'']).to_string()));
            }
        } else if let Some((k, v)) = l.split_once(':') {
            key = k.trim().to_lowercase();
            let v = v.trim();
            let val = if v.starts_with('[') { json!(v.trim_matches(['[', ']']).split(',').map(|x| x.trim().trim_matches(['"', '\'']).to_string()).filter(|x| !x.is_empty()).collect::<Vec<_>>()) } else { json!(v.trim_matches(['"', '\''])) };
            m.insert(key.clone(), val);
        }
    }
    let rest = &r[e + 4..];
    (m, rest.trim_start_matches(['-', '\r', '\n']))
}
/// [[Seite|Text]] wird Text, #Schlagwörter am Rand und Obsidian-Kommentare fallen weg.
fn wiki(t: &str) -> String {
    let mut o = String::with_capacity(t.len());
    let mut r = t;
    while let Some(i) = r.find("[[") {
        o.push_str(&r[..i]);
        let Some(j) = r[i..].find("]]") else { o.push_str(&r[i..]); return o };
        let x = &r[i + 2..i + j];
        if o.ends_with('!') {
            o.pop();
        } else {
            o.push_str(x.rsplit('|').next().unwrap_or(x).split('#').next().unwrap_or(x));
        }
        r = &r[i + j + 2..];
    }
    o.push_str(r);
    while let Some(i) = o.find("%%") {
        match o[i + 2..].find("%%") { Some(j) => o.replace_range(i..i + j + 4, ""), None => break }
    }
    o
}
fn list(v: Option<&Value>) -> String {
    match v {
        Some(Value::Array(a)) => a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", "),
        Some(Value::String(s)) => s.clone(),
        _ => String::new(),
    }
}
/// Welche Art Eintrag ein Ordner enthält, nach seinem Namen
fn kind_of(dir: &str) -> Option<&'static str> {
    let d = dir.to_lowercase();
    let has = |l: &[&str]| l.iter().any(|x| d.contains(x));
    if has(&["character", "figur", "person", "charakter", "people"]) { Some("figur") }
    else if has(&["location", "place", "orte", "ort ", "schauplä", "setting"]) || d == "ort" { Some("ort") }
    else if has(&["object", "item", "gegenst"]) { Some("gegenstand") }
    else if has(&["faction", "group", "gruppe", "organi"]) { Some("gruppe") }
    else if has(&["lore", "concept", "begriff", "glossar", "welt", "world", "magic", "magie", "codex"]) { Some("begriff") }
    else { None }
}
/// Dateien als (Pfad mit „/“, Inhalt), schon in Reihenfolge.
fn markdown_tree(files: Vec<(String, String)>, name: &str) -> Moved {
    let mut m = Moved::default();
    let mut dirs: BTreeMap<String, usize> = BTreeMap::new();
    let stem = |p: &str| p.rsplit('/').next().unwrap_or(p).trim_end_matches(".md").trim_end_matches(".markdown").trim_end_matches(".txt").to_string();
    // Longform: index.md nennt die Szenen in ihrer Reihenfolge
    let longform: Option<(String, Vec<String>)> = files.iter().find_map(|(p, t)| {
        t.contains("longform:").then(|| {
            let mut on = false;
            let l: Vec<String> = t.lines().filter_map(|l| { if l.trim_start().starts_with("scenes:") { on = true; return None; } let x = l.trim_start().strip_prefix("- ")?; on.then(|| x.trim().trim_matches(['"', '\'']).trim_start_matches("- ").to_string()) }).collect();
            (p.rsplit_once('/').map(|x| x.0.to_string()).unwrap_or_default(), l)
        }).filter(|x| !x.1.is_empty())
    });
    // Ordner einer Novelcrafter-Ausgabe: novel.md ist das Buch, der Rest der Codex
    let main = files.iter().position(|(p, _)| p.rsplit('/').next() == Some("novel.md"));
    let mut order: Vec<usize> = (0..files.len()).collect();
    if let Some((dir, l)) = &longform {
        order.sort_by_key(|i| { let p = &files[*i].0; if p.starts_with(dir.as_str()) { l.iter().position(|x| *x == stem(p)).unwrap_or(usize::MAX) } else { usize::MAX } });
    }
    for i in order {
        let (p, t) = &files[i];
        let (meta, body) = front(t);
        let body = wiki(body);
        let dir = p.rsplit_once('/').map(|x| x.0).unwrap_or("");
        let ty = list(meta.get("type"));
        let k = dir.split('/').rev().find_map(kind_of).or_else(|| kind_of(&ty));
        let title = Some(list(meta.get("title").or(meta.get("name")))).filter(|s| !s.is_empty()).unwrap_or_else(|| if matches!(stem(p).as_str(), "entry" | "index") { dir.rsplit('/').next().unwrap_or("").to_string() } else { stem(p) });
        if let Some(k) = k.filter(|_| main != Some(i)) {
            let mut lines = body.trim().splitn(2, "\n\n");
            let first = lines.next().unwrap_or("").trim_start_matches('#').trim().to_string();
            let aliases = list(meta.get("aliases").or(meta.get("alias")));
            let rest = lines.next().unwrap_or("").trim().to_string();
            m.codex.push((k.into(), title, json!({"aliases": aliases, "summary": first.chars().take(600).collect::<String>(), "notes": rest})));
            continue;
        }
        if body.trim().is_empty() || longform.as_ref().is_some_and(|(d, l)| p.starts_with(d.as_str()) && !l.contains(&stem(p))) {
            continue;
        }
        let n = from_markdown(&body);
        let heads = n.content.iter().filter(|b| b.kind == "heading").count();
        if main == Some(i) || (files.len() == 1 && heads > 1) {
            m.items.extend(crate::import::items(crate::import::wrap(n), 2, true, name));
            continue;
        }
        // Jeder Ordner wird ein Kapitel, jede Datei eine Szene
        let par = if dir.is_empty() { None } else {
            let key = dir.to_string();
            Some(*dirs.entry(key).or_insert_with(|| { m.items.push((None, "chapter".into(), dir.rsplit('/').next().unwrap_or(dir).to_string(), json!({}), None)); m.items.len() - 1 }))
        };
        let mut n = n;
        if n.content.first().is_some_and(|h| h.kind == "heading" && h.plain().trim() == title.trim()) {
            n.content.remove(0);
        }
        let syn = list(meta.get("synopsis").or(meta.get("summary")).or(meta.get("description")));
        let extra = if syn.is_empty() { json!({}) } else { json!({"synopsis": syn}) };
        match par {
            Some(x) => m.items.push((Some(x), "scene".into(), title, extra, Some(n))),
            None => {
                m.items.push((None, "chapter".into(), title.clone(), json!({}), None));
                let c = m.items.len() - 1;
                m.items.push((Some(c), "scene".into(), title, extra, Some(n)));
            }
        }
    }
    m
}
/// „2 Zwei“ vor „10 Zehn“
fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    let key = |s: &str| -> Vec<(u64, String)> {
        let mut o = vec![];
        let mut num = String::new();
        let mut txt = String::new();
        for c in s.to_lowercase().chars() {
            if c.is_ascii_digit() { if !txt.is_empty() { o.push((0, std::mem::take(&mut txt))); } num.push(c); } else { if !num.is_empty() { o.push((num.parse().unwrap_or(u64::MAX), String::new())); num.clear(); } txt.push(c); }
        }
        if !num.is_empty() { o.push((num.parse().unwrap_or(u64::MAX), String::new())); }
        if !txt.is_empty() { o.push((0, txt)); }
        o
    };
    key(a).cmp(&key(b))
}
fn is_text(p: &str) -> bool {
    let l = p.to_lowercase();
    (l.ends_with(".md") || l.ends_with(".markdown") || l.ends_with(".txt")) && !l.split('/').any(|x| x.starts_with('.') || x == "__macosx")
}
pub fn folder(dir: &Path) -> Result<Moved> {
    let mut files = vec![];
    fn walk(d: &Path, root: &Path, o: &mut Vec<(String, std::path::PathBuf)>, depth: usize) {
        if depth > 12 || o.len() > MAX_FILES { return; }
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            let Ok(t) = e.file_type() else { continue };
            if t.is_dir() { walk(&p, root, o, depth + 1); } else if t.is_file() {
                let r = p.strip_prefix(root).unwrap_or(&p).to_string_lossy().replace('\\', "/");
                if is_text(&r) { o.push((r, p)); }
            }
        }
    }
    let mut l = vec![];
    walk(dir, dir, &mut l, 0);
    l.sort_by(|a, b| natural(&a.0, &b.0));
    let mut sum = 0;
    for (r, p) in l.into_iter().take(MAX_FILES) {
        let b = std::fs::read(&p)?;
        sum += b.len() as u64;
        if sum > MAX_TEXT * 4 { bail!("In diesem Ordner liegt zu viel Text für einen Durchgang. Wähle einen Unterordner."); }
        files.push((r, crate::import::text_of(&b).replace("\r\n", "\n")));
    }
    if files.is_empty() {
        bail!("In diesem Ordner liegen keine Markdown- oder Textdateien.");
    }
    Ok(markdown_tree(files, &dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()))
}
pub fn archive(d: &[u8], name: &str) -> Result<Moved> {
    use std::io::Read;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(d)).context("Die ZIP-Datei ist beschädigt.")?;
    if z.len() > MAX_FILES * 4 { bail!("Das Archiv enthält zu viele Dateien."); }
    let mut l = vec![];
    let mut sum = 0;
    for i in 0..z.len() {
        let f = z.by_index(i)?;
        let n = f.name()?.replace('\\', "/");
        if !f.is_file() || !is_text(&n) { continue; }
        let mut b = vec![];
        f.take(MAX_TEXT).read_to_end(&mut b)?;
        sum += b.len() as u64;
        if sum > MAX_TEXT * 4 { bail!("Das Archiv enthält zu viel Text."); }
        l.push((n, crate::import::text_of(&b).replace("\r\n", "\n")));
    }
    if l.is_empty() { bail!("In der ZIP-Datei liegen keine Markdown- oder Textdateien."); }
    // Gemeinsamen Oberordner weglassen
    if let Some(top) = l[0].0.split_once('/').map(|x| format!("{}/", x.0)) {
        if l.iter().all(|x| x.0.starts_with(&top)) { for x in &mut l { x.0 = x.0[top.len()..].to_string(); } }
    }
    l.sort_by(|a, b| natural(&a.0, &b.0));
    Ok(markdown_tree(l, name))
}

// ---------- Plottr ----------
fn slate(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().map(slate).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n"),
        Value::Object(o) => o.get("text").and_then(|t| t.as_str()).map(String::from).unwrap_or_else(|| o.get("children").and_then(|c| c.as_array()).map(|c| c.iter().map(slate).collect::<Vec<_>>().join("")).unwrap_or_default()),
        _ => String::new(),
    }
}
pub fn plottr(t: &str) -> Result<Moved> {
    let v: Value = serde_json::from_str(t.trim_start_matches('\u{FEFF}')).context("Die Plottr-Datei ist beschädigt.")?;
    let mut m = Moved::default();
    let s = |x: &Value, k: &str| x[k].as_str().unwrap_or("").to_string();
    // Neuere Dateien: beats je Buch als Baum mit „index“, ältere: Liste „chapters“ oder „beats“
    let mut beats: Vec<(Value, f64, Value, String)> = vec![];
    fn collect(v: &Value, book: &Value, o: &mut Vec<(Value, f64, Value, String)>) {
        match v {
            Value::Array(a) => a.iter().for_each(|x| collect(x, book, o)),
            Value::Object(x) if x.contains_key("position") && x.contains_key("id") => o.push((x["id"].clone(), x["position"].as_f64().unwrap_or(0.0), x.get("bookId").cloned().unwrap_or(book.clone()), x.get("title").and_then(|t| t.as_str()).unwrap_or("").to_string())),
            Value::Object(x) => x.iter().for_each(|(k, y)| if k != "children" && k != "heap" { collect(y, if k == "index" { book } else { &Value::Null }, o) }),
            _ => {}
        }
    }
    if let Some(o) = v["beats"].as_object() {
        for (b, x) in o { collect(&x["index"], &json!(b), &mut beats); }
    } else {
        collect(if v["beats"].is_array() { &v["beats"] } else { &v["chapters"] }, &json!("1"), &mut beats);
    }
    let bk = |x: &Value| x.as_str().map(String::from).unwrap_or_else(|| x.to_string());
    beats.sort_by(|a, b| bk(&a.2).cmp(&bk(&b.2)).then(a.1.total_cmp(&b.1)));
    let arr = |k: &str| -> Vec<Value> { v[k].as_array().cloned().or_else(|| v[k].as_object().map(|o| o.values().cloned().collect())).unwrap_or_default() };
    let lines = arr("lines");
    for l in &lines { m.lines.push((s(l, "title"), s(l, "color"))); }
    let mut cards = arr("cards");
    cards.sort_by(|a, b| a["positionWithinLine"].as_f64().unwrap_or(0.0).total_cmp(&b["positionWithinLine"].as_f64().unwrap_or(0.0)));
    let many = beats.iter().map(|b| bk(&b.2)).collect::<std::collections::BTreeSet<_>>().len() > 1;
    let mut last = String::new();
    let mut part = None;
    for (n, (id, _, book, title)) in beats.iter().enumerate() {
        if many && bk(book) != last {
            last = bk(book);
            let t = v["books"][&last]["title"].as_str().filter(|t| !t.is_empty()).map(String::from).unwrap_or_else(|| format!("Buch {last}"));
            m.items.push((None, "part".into(), t, json!({}), None));
            part = Some(m.items.len() - 1);
        }
        let t = if title.is_empty() || title == "auto" { format!("Kapitel {}", n + 1) } else { title.clone() };
        m.items.push((part, "chapter".into(), t, json!({}), None));
        let c = m.items.len() - 1;
        for x in cards.iter().filter(|x| x["beatId"] == *id || x["chapterId"] == *id) {
            let line = lines.iter().position(|l| l["id"] == x["lineId"]);
            m.items.push((Some(c), "scene".into(), s(x, "title"), json!({"synopsis": slate(&x["description"]), "lines": line.map(|l| vec![l]).unwrap_or_default()}), None));
        }
    }
    let attrs = |x: &Value| -> Value {
        let own: Vec<Value> = x.as_object().into_iter().flatten().filter(|(k, v)| !["id", "name", "description", "notes", "color", "cards", "noteIds", "templates", "tags", "categoryId", "imageId", "bookIds", "position"].contains(&k.as_str()) && !slate(v).trim().is_empty() && !v.is_number()).map(|(k, v)| json!({"k": k, "v": slate(v)})).collect();
        json!({"summary": slate(&x["description"]), "notes": slate(&x["notes"]), "own": own})
    };
    for (k, kind) in [("characters", "figur"), ("places", "ort")] {
        for x in arr(k) { if !s(&x, "name").is_empty() { m.codex.push((kind.into(), s(&x, "name"), attrs(&x))); } }
    }
    for x in arr("notes") {
        let b = slate(&x["content"]);
        if !b.trim().is_empty() { m.notes.push((None, "note".into(), Some(s(&x, "title")).filter(|t| !t.is_empty()).unwrap_or("Notiz".into()), json!({}), Some(Node::doc(b.lines().map(Node::para).collect())))); }
    }
    if m.items.is_empty() && m.codex.is_empty() { bail!("In dieser Plottr-Datei steht nichts, was sich einlesen lässt."); }
    Ok(m)
}

// ---------- yWriter ----------
pub fn ywriter(t: &str) -> Result<Moved> {
    let x = parse(t.trim_start_matches('\u{FEFF}')).context("Die yWriter-Datei ist beschädigt.")?;
    let r = if x.name.starts_with("YWRITER") { &x } else { x.els().next().context("Die yWriter-Datei ist leer.")? };
    let mut m = Moved::default();
    let g = |e: &El, k: &str| e.find(k).map(|x| x.text().trim().to_string()).unwrap_or_default();
    m.author = r.find("PROJECT").map(|p| g(p, "AuthorName")).unwrap_or_default();
    // [i]…[/i] und [b]…[/b]
    let text = |s: &str| -> Node {
        let md: String = s.replace("[i]", "*").replace("[/i]", "*").replace("[b]", "**").replace("[/b]", "**").replace("[u]", "").replace("[/u]", "").replace("[s]", "").replace("[/s]", "");
        from_markdown(&md.replace("\r\n", "\n").split('\n').map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n\n"))
    };
    let sc: HashMap<String, &El> = r.find("SCENES").into_iter().flat_map(|s| s.els()).map(|s| (g(s, "ID"), s)).collect();
    let who: HashMap<String, String> = r.find("CHARACTERS").into_iter().flat_map(|s| s.els()).map(|s| (g(s, "ID"), g(s, "Title"))).collect();
    for c in r.find("CHAPTERS").into_iter().flat_map(|c| c.els()) {
        if c.find("Unused").is_some() { continue; }
        m.items.push((None, if g(c, "SectionStart") == "-1" { "part" } else { "chapter" }.into(), g(c, "Title"), json!({"synopsis": g(c, "Desc")}), None));
        let i = m.items.len() - 1;
        for id in c.find("Scenes").into_iter().flat_map(|s| s.els()) {
            let Some(s) = sc.get(id.text().trim()) else { continue };
            let mut e = json!({"synopsis": g(s, "Desc"), "notes": g(s, "Notes")});
            for (a, b) in [("ziel", "Goal"), ("konflikt", "Conflict"), ("wandel", "Outcome")] { let v = g(s, b); if !v.is_empty() { e[a] = json!(v); } }
            if let Some(v) = s.find("Characters").and_then(|c| c.els().next()).and_then(|c| who.get(c.text().trim())) { e["pov_name"] = json!(v); }
            m.items.push((Some(i), "scene".into(), g(s, "Title"), e, Some(text(&g(s, "SceneContent")))));
        }
    }
    for (a, k) in [("CHARACTERS", "figur"), ("LOCATIONS", "ort"), ("ITEMS", "gegenstand")] {
        for c in r.find(a).into_iter().flat_map(|c| c.els()) {
            let mut e = json!({"aliases": g(c, "AKA"), "summary": g(c, "Desc"), "notes": g(c, "Notes")});
            if !g(c, "Bio").is_empty() { e["past"] = json!(g(c, "Bio")); }
            if !g(c, "Goals").is_empty() { e["want"] = json!(g(c, "Goals")); }
            if !g(c, "Title").is_empty() { m.codex.push((k.into(), g(c, "Title"), e)); }
        }
    }
    Ok(m)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn show(m: &Moved) -> Vec<String> {
        m.items.iter().map(|i| format!("{}{}:{}", if i.0.is_some() { "  " } else { "" }, i.1, i.2)).collect()
    }
    #[test]
    fn webseite() {
        let v = html("<html><body><h1>Eins</h1><p>Ein <b>fetter</b> und <span style=\"font-style: italic\">schräger</span>\n Satz.</p><p>* * *</p><p>Zwei<br>Zeilen</p><ul><li>a</li></ul><script>x</script></body></html>");
        let k: Vec<&str> = v.iter().map(|n| n.kind.as_str()).collect();
        assert_eq!(k, ["heading", "paragraph", "scene_break", "paragraph", "bullet_list"]);
        assert_eq!(v[1].plain(), "Ein fetter und schräger Satz.");
        assert_eq!(v[1].content[3].marks[0].kind, "em");
    }
    #[test]
    fn obsidian_und_novelcrafter() {
        let t = tempfile::tempdir().unwrap();
        for (p, s) in [("1 Anfang/2 Zug.md", "# 2 Zug\n\nDer Zug kam mit [[Anna Berg|Anna]]."), ("1 Anfang/10 Ende.md", "Schluss."), ("Figuren/Anna Berg.md", "---\naliases: [Anna, Anni]\n---\nTochter des Müllers.\n\nMehr dazu."), (".obsidian/x.md", "nein")] {
            std::fs::create_dir_all(t.path().join(p).parent().unwrap()).unwrap();
            std::fs::write(t.path().join(p), s).unwrap();
        }
        let m = folder(t.path()).unwrap();
        assert_eq!(show(&m), ["chapter:1 Anfang", "  scene:2 Zug", "  scene:10 Ende"]);
        assert_eq!(m.items[1].4.as_ref().unwrap().plain().trim(), "Der Zug kam mit Anna.");
        assert_eq!((m.codex[0].1.as_str(), m.codex[0].2["aliases"].as_str().unwrap(), m.codex[0].2["summary"].as_str().unwrap()), ("Anna Berg", "Anna, Anni", "Tochter des Müllers."));
        let m = markdown_tree(vec![("novel.md".into(), "# Buch\n\n## Kapitel 1\n\nText eins.\n\n***\n\nText zwei.\n\n## Kapitel 2\n\nText drei.".into()), ("characters/bob/entry.md".into(), "---\ntype: character\nname: Bob\n---\nEin Mann.".into())], "Buch");
        assert_eq!(m.codex[0].1, "Bob");
        assert_eq!(m.items.iter().filter(|i| i.1 == "scene").count(), 3, "{:?}", show(&m));
    }
    #[test]
    fn plottr_und_ywriter() {
        let m = plottr(r##"{"books":{"1":{"title":"A"}},"beats":{"1":{"children":{},"index":{"2":{"id":2,"bookId":1,"position":1,"title":"Mitte"},"1":{"id":1,"bookId":1,"position":0,"title":"auto"}}}},"lines":[{"id":7,"title":"Liebe","color":"#f00"}],"cards":[{"id":1,"beatId":2,"lineId":7,"title":"Kuss","description":[{"children":[{"text":"Am Fluss"}]}]}],"characters":[{"id":1,"name":"Anna","description":"Kurz","notes":[],"Beruf":"Müllerin"}],"places":[],"notes":[]}"##).unwrap();
        assert_eq!(show(&m), ["chapter:Kapitel 1", "chapter:Mitte", "  scene:Kuss"]);
        assert_eq!(m.items[2].3["synopsis"], json!("Am Fluss"));
        assert_eq!(m.codex[0].2["own"][0], json!({"k": "Beruf", "v": "Müllerin"}));
        let m = ywriter("<YWRITER7><PROJECT><AuthorName>Ben</AuthorName></PROJECT><CHAPTERS><CHAPTER><ID>1</ID><Title>Eins</Title><Scenes><ScID>4</ScID></Scenes></CHAPTER></CHAPTERS><SCENES><SCENE><ID>4</ID><Title>Ankunft</Title><Desc>Sie kommt</Desc><Goal>Rein</Goal><SceneContent>Ein [i]langer[/i] Weg.\nNoch einer.</SceneContent></SCENE></SCENES><CHARACTERS><CHARACTER><ID>1</ID><Title>Anna</Title><AKA>Anni</AKA></CHARACTER></CHARACTERS></YWRITER7>").unwrap();
        assert_eq!(show(&m), ["chapter:Eins", "  scene:Ankunft"]);
        assert_eq!(m.items[1].4.as_ref().unwrap().content.len(), 2);
        assert_eq!((m.items[1].3["ziel"].as_str(), m.author.as_str(), m.codex[0].1.as_str()), (Some("Rein"), "Ben", "Anna"));
    }
}
