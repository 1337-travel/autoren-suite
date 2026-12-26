//! DOCX lesen: Text, Formatierung, Änderungen, Verschiebungen, Kommentare, Notizen, Tabellen, Bilder, Anker.
use crate::xml::{El, Package, X};
use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use suite_core::markdown;
use suite_core::{Mark, Node};

#[derive(Debug, Clone, PartialEq)]
pub enum Role {
    Text,
    Title(String),
    Separator,
}
#[derive(Debug, Clone)]
pub struct IBlock {
    pub node: Node,
    pub scene: Option<String>,
    pub role: Role,
}
#[derive(Debug, Clone, Default)]
pub struct IComment {
    pub num: String,
    pub author: String,
    pub date: String,
    pub text: String,
    pub parent: Option<String>,
    pub done: bool,
}
#[derive(Default)]
pub struct Imported {
    pub blocks: Vec<IBlock>,
    pub comments: Vec<IComment>,
    pub manifest: Option<Value>,
    pub media: BTreeMap<String, (String, String, Vec<u8>)>,
    pub warnings: Vec<String>,
    pub title: String,
    pub author: String,
    pub changes: usize,
}

#[derive(Default, Clone)]
struct Style {
    name: String,
    based: String,
    heading: Option<i64>,
    b: Option<bool>,
    i: Option<bool>,
    jc: String,
    num: bool,
}
struct R<'a> {
    styles: HashMap<String, Style>,
    nums: HashMap<(String, i64), bool>,
    rels: HashMap<String, String>,
    pkg: &'a mut Package,
    /// Text und, wenn das Lektorat ihn geändert hat, neuer Text mit Angaben zur Änderung
    notes: HashMap<(bool, String), (String, Option<(String, Mark)>)>,
    out: Imported,
    open: Vec<(String, String)>,
    comments: Vec<String>,
    unknown: BTreeSet<String>,
    pending: Vec<(Node, Option<(i64, bool)>, String, Option<String>, Role)>,
}

fn on(e: Option<&El>) -> Option<bool> {
    e.map(|x| !matches!(x.attr("val"), Some("0" | "false" | "none" | "off")))
}
fn rev(e: &El, extra: &str) -> Value {
    let id = format!("{}{}{}{}", e.name, e.attr("id").unwrap_or(""), e.attr("author").unwrap_or(""), e.attr("date").unwrap_or(""));
    let h: String = hex::encode(Sha256::digest(id.as_bytes()))[..10].into();
    let mut v = json!({"id": h, "author": e.attr("author").unwrap_or("Unbekannt"), "date": e.attr("date").unwrap_or("")});
    if !extra.is_empty() {
        v["move"] = json!(true);
    }
    v
}
fn mark_of(kind: &str, v: Value) -> Mark {
    Mark { kind: kind.into(), attrs: v.as_object().unwrap().clone() }
}

pub fn read(bytes: &[u8]) -> Result<Imported> {
    let mut pkg = Package::open(bytes)?;
    let rels_root = pkg.xml("_rels/.rels")?;
    let main = rels_root
        .iter()
        .flat_map(|r| r.els())
        .find(|r| r.attr("Type").is_some_and(|t| t.ends_with("/officeDocument")))
        .and_then(|r| r.attr("Target"))
        .unwrap_or("word/document.xml")
        .trim_start_matches('/')
        .to_string();
    let dir = main.rsplit_once('/').map(|x| x.0.to_string()).unwrap_or_default();
    let doc = pkg.xml(&main)?.ok_or_else(|| anyhow!("Das ist kein Word-Dokument (.docx)."))?;
    let j = |n: &str| if dir.is_empty() { n.to_string() } else { format!("{dir}/{n}") };
    let mut rels = HashMap::new();
    let fname = main.rsplit('/').next().unwrap_or("document.xml");
    if let Some(r) = pkg.xml(&j(&format!("_rels/{fname}.rels")))? {
        for e in r.els() {
            rels.insert(e.attr("Id").unwrap_or("").to_string(), e.attr("Target").unwrap_or("").to_string());
        }
    }
    let mut styles: HashMap<String, Style> = HashMap::new();
    if let Some(s) = pkg.xml(&j("styles.xml"))? {
        for e in s.els().filter(|e| e.name == "w:style") {
            let name = e.find("w:name").and_then(|n| n.attr("val")).unwrap_or("").to_string();
            let low = name.to_lowercase();
            let ppr = e.find("w:pPr");
            let heading = low
                .strip_prefix("heading ")
                .or(low.strip_prefix("überschrift "))
                .and_then(|x| x.trim().parse().ok())
                .or_else(|| if low == "title" || low == "titel" { Some(1) } else { None })
                .or_else(|| ppr.and_then(|p| p.find("w:outlineLvl")).and_then(|o| o.attr("val")).and_then(|v| v.parse::<i64>().ok()).filter(|v| *v < 6).map(|v| v + 1));
            styles.insert(
                e.attr("styleId").unwrap_or("").into(),
                Style {
                    name,
                    based: e.find("w:basedOn").and_then(|n| n.attr("val")).unwrap_or("").into(),
                    heading,
                    b: on(e.path(&["w:rPr", "w:b"])),
                    i: on(e.path(&["w:rPr", "w:i"])),
                    jc: ppr.and_then(|p| p.find("w:jc")).and_then(|v| v.attr("val")).unwrap_or("").into(),
                    num: ppr.and_then(|p| p.find("w:numPr")).is_some(),
                },
            );
        }
        let ids: Vec<String> = styles.keys().cloned().collect();
        for id in ids {
            let mut b = styles[&id].based.clone();
            for _ in 0..10 {
                let Some(p) = styles.get(&b).cloned() else { break };
                let s = styles.get_mut(&id).unwrap();
                s.heading = s.heading.or(p.heading);
                s.b = s.b.or(p.b);
                s.i = s.i.or(p.i);
                if s.jc.is_empty() {
                    s.jc = p.jc.clone();
                }
                b = p.based;
            }
        }
    }
    let mut nums = HashMap::new();
    if let Some(n) = pkg.xml(&j("numbering.xml"))? {
        let mut abs: HashMap<String, Vec<(i64, bool)>> = HashMap::new();
        for a in n.els().filter(|e| e.name == "w:abstractNum") {
            let v = a.els().filter(|e| e.name == "w:lvl").map(|l| (l.attr("ilvl").and_then(|x| x.parse().ok()).unwrap_or(0), !matches!(l.find("w:numFmt").and_then(|f| f.attr("val")), Some("bullet" | "none")))).collect();
            abs.insert(a.attr("abstractNumId").unwrap_or("").into(), v);
        }
        for m in n.els().filter(|e| e.name == "w:num") {
            let id = m.attr("numId").unwrap_or("").to_string();
            if let Some(v) = m.find("w:abstractNumId").and_then(|a| a.attr("val")).and_then(|a| abs.get(a)) {
                for (l, o) in v {
                    nums.insert((id.clone(), *l), *o);
                }
            }
        }
    }
    let (foot, end, com, comx) = (pkg.xml(&j("footnotes.xml"))?, pkg.xml(&j("endnotes.xml"))?, pkg.xml(&j("comments.xml"))?, pkg.xml(&j("commentsExtended.xml"))?);
    let core = pkg.xml("docProps/core.xml")?;
    let mut manifest = None;
    for n in pkg.names() {
        if n.starts_with("customXml/item") && !n.contains("Props") && n.ends_with(".xml") {
            if let Ok(Some(e)) = pkg.xml(&n) {
                if e.name.ends_with("manifest") && e.attrs.iter().any(|a| a.1.starts_with("urn:autoren-suite:manifest")) {
                    manifest = serde_json::from_str(&e.text()).ok();
                }
            }
        }
    }
    let mut r = R { styles, nums, rels, pkg: &mut pkg, notes: HashMap::new(), out: Imported { manifest, ..Default::default() }, open: vec![], comments: vec![], unknown: BTreeSet::new(), pending: vec![] };
    if let Some(c) = &core {
        r.out.title = c.find("dc:title").map(|t| t.text()).unwrap_or_default();
        r.out.author = c.find("dc:creator").map(|t| t.text()).unwrap_or_default();
    }
    for (is_end, x, tag) in [(false, &foot, "w:footnote"), (true, &end, "w:endnote")] {
        for f in x.iter().flat_map(|x| x.els()).filter(|e| e.name == tag && e.attr("type").is_none()) {
            let (mut v, mut new, mut who) = (vec![], vec![], None);
            for p in f.els().filter(|e| e.name == "w:p") {
                let mut c = vec![];
                r.runs(p, &[], &mut c, &mut Fld::default());
                c.iter().for_each(|n| {
                    if who.is_none() {
                        who = n.marks.iter().find(|m| m.kind == "ins" || m.kind == "del").cloned();
                    }
                });
                let whole = Node::doc(vec![Node::new("paragraph").children(c)]);
                for (accept, o) in [(false, &mut v), (true, &mut new)] {
                    let d = suite_core::revise::resolve(&whole, accept, None);
                    if let Some(p) = d.content.first() {
                        o.push(markdown::inline(&p.content, &mut vec![]).trim().to_string());
                    }
                }
            }
            let id = f.attr("id").unwrap_or("").to_string();
            let (v, new) = (v.join(" "), new.join(" "));
            let change = who.filter(|_| v != new).map(|m| (new, m));
            r.notes.insert((is_end, id), (v, change));
        }
    }
    r.comments.clear();
    // Kommentare
    let mut ex: HashMap<String, (Option<String>, bool)> = HashMap::new();
    for e in comx.iter().flat_map(|c| c.els()) {
        ex.insert(e.attr("paraId").unwrap_or("").into(), (e.attr("paraIdParent").map(String::from), matches!(e.attr("done"), Some("1" | "true"))));
    }
    let mut by_para: HashMap<String, String> = HashMap::new();
    let mut raw = vec![];
    for c in com.iter().flat_map(|c| c.els()).filter(|e| e.name == "w:comment") {
        let num = c.attr("id").unwrap_or("").to_string();
        let ps: Vec<&El> = c.els().filter(|e| e.name == "w:p").collect();
        let text = ps
            .iter()
            .map(|p| {
                let mut v = vec![];
                r.runs(p, &[], &mut v, &mut Fld::default());
                Node::new("paragraph").children(v).plain()
            })
            .collect::<Vec<_>>()
            .join("\n");
        for p in &ps {
            if let Some(i) = p.attr("paraId") {
                by_para.insert(i.into(), num.clone());
            }
        }
        let last = ps.last().and_then(|p| p.attr("paraId")).unwrap_or("").to_string();
        raw.push((IComment { num, author: c.attr("author").unwrap_or("").into(), date: c.attr("date").unwrap_or("").into(), text: text.trim().into(), ..Default::default() }, last));
    }
    for (mut c, last) in raw {
        if let Some((p, d)) = ex.get(&last) {
            c.done = *d;
            c.parent = p.as_ref().and_then(|p| by_para.get(p)).cloned();
        }
        r.out.comments.push(c);
    }
    r.comments.clear();
    let body = doc.find("w:body").ok_or_else(|| anyhow!("Das Dokument hat keinen Text."))?;
    r.body(body);
    r.flush();
    let unk: Vec<String> = r.unknown.iter().cloned().collect();
    for u in unk {
        r.out.warnings.push(u);
    }
    let mut out = r.out;
    let mut n = 0;
    for b in &mut out.blocks {
        let mut d = Node::doc(vec![std::mem::take(&mut b.node)]);
        d.normalize();
        n += suite_core::revise::count_changes(&d);
        b.node = d.content.pop().unwrap_or_else(|| Node::para(""));
    }
    out.changes = n;
    if out.blocks.len() > 500_000 {
        bail!("Das Dokument ist zu groß.");
    }
    Ok(out)
}

#[derive(Default)]
struct Fld {
    depth: usize,
    in_instr: bool,
    instr: String,
}

impl R<'_> {
    fn scene(&self) -> Option<String> {
        self.open.iter().rev().find_map(|(_, n)| n.strip_prefix("_scn_").map(String::from))
    }
    fn bookmark(&mut self, e: &El) {
        if e.name == "w:bookmarkStart" {
            self.open.push((e.attr("id").unwrap_or("").into(), e.attr("name").unwrap_or("").into()));
        } else {
            let id = e.attr("id").unwrap_or("");
            self.open.retain(|o| o.0 != id);
        }
    }
    fn body(&mut self, b: &El) {
        for e in b.els() {
            match e.name.as_str() {
                "w:p" => self.para(e),
                "w:tbl" => {
                    let s = self.scene();
                    let t = self.table(e);
                    self.pending.push((t, None, String::new(), s.or(self.scene()), Role::Text));
                }
                "w:sdt" => {
                    if let Some(c) = e.find("w:sdtContent") {
                        self.body(c);
                    }
                }
                "w:bookmarkStart" | "w:bookmarkEnd" => self.bookmark(e),
                "w:commentRangeStart" => self.comments.push(e.attr("id").unwrap_or("").into()),
                "w:commentRangeEnd" => {
                    let i = e.attr("id").unwrap_or("").to_string();
                    self.comments.retain(|c| *c != i);
                }
                "w:ins" | "w:del" | "w:moveFrom" | "w:moveTo" | "w:customXml" | "w:smartTag" => self.body(e),
                "w:tcPr" | "w:sectPr" | "w:proofErr" | "w:moveFromRangeStart" | "w:moveFromRangeEnd" | "w:moveToRangeStart" | "w:moveToRangeEnd" | "w:permStart" | "w:permEnd" => {}
                "mc:AlternateContent" => {
                    if let Some(c) = e.find("mc:Fallback").or(e.find("mc:Choice")) {
                        self.body(c);
                    }
                }
                x => {
                    self.unknown.insert(format!("Nicht unterstütztes Element: {x}"));
                }
            }
        }
    }

    fn para(&mut self, p: &El) {
        let ppr = p.find("w:pPr");
        let style = ppr.and_then(|x| x.find("w:pStyle")).and_then(|s| s.attr("val")).unwrap_or("").to_string();
        let st = self.styles.get(&style).cloned().unwrap_or_default();
        let before = self.scene();
        let names: Vec<String> = p.els().filter(|e| e.name == "w:bookmarkStart").filter_map(|e| e.attr("name")).map(String::from).collect();
        let mut first_end_before_text = false;
        for e in p.els() {
            if e.name == "w:bookmarkEnd" {
                first_end_before_text = true;
                break;
            }
            if matches!(e.name.as_str(), "w:r" | "w:ins" | "w:del" | "w:hyperlink") {
                break;
            }
        }
        let mut c = vec![];
        let mut f = Fld::default();
        self.runs(p, &[], &mut c, &mut f);
        let mut scene = names.iter().find_map(|n| n.strip_prefix("_scn_").map(String::from)).or(before.clone());
        if first_end_before_text && !names.iter().any(|n| n.starts_with("_scn_")) {
            scene = self.scene();
        }
        let role = if let Some(t) = names.iter().find_map(|n| n.strip_prefix("_ttl_")) {
            Role::Title(t.into())
        } else if names.iter().any(|n| n.starts_with("_sep_")) {
            Role::Separator
        } else {
            Role::Text
        };
        // Bilder stehen als eigene Blöcke
        let mut imgs = vec![];
        c.retain(|n| {
            if n.kind == "image" || n.kind == "page_break" {
                imgs.push(n.clone());
                false
            } else {
                true
            }
        });
        let low = st.name.to_lowercase();
        let lvl = ppr.and_then(|x| x.find("w:outlineLvl")).and_then(|o| o.attr("val")).and_then(|v| v.parse::<i64>().ok()).filter(|v| *v < 6).map(|v| v + 1).or(st.heading);
        let mut n = match lvl {
            Some(l) => Node::new("heading").with("level", l.clamp(1, 6)),
            None => Node::new("paragraph"),
        };
        if low == "code" {
            n.kind = "code_block".into();
        }
        if low == "vers" {
            n.kind = "verse".into();
        }
        if let Some(k) = style.strip_prefix("SP") {
            if ["scene", "action", "character", "dialogue", "paren", "transition"].contains(&k) {
                n = Node::new("screenplay").with("kind", k);
            }
        }
        if let Some(side) = low.strip_prefix("nachricht ").filter(|s| matches!(*s, "links" | "rechts")) {
            n = Node::new("message").with("side", if side == "rechts" { "r" } else { "l" });
            let named = p.els().find(|e| e.name == "w:r").and_then(|r| r.find("w:rPr")).and_then(|r| r.find("w:rStyle")).and_then(|s| s.attr("val")).is_some_and(|v| v.replace(['_', ' '], "").starts_with("NachrichtName"));
            if named && c.len() > 1 && c[1].kind == "hard_break" {
                n.attrs.insert("name".into(), json!(c[0].plain()));
                c.drain(..2);
            }
        }
        // Marken, die nur aus der Formatvorlage der Überschrift stammen, nicht übernehmen
        let jc = ppr.and_then(|x| x.find("w:jc")).and_then(|v| v.attr("val")).unwrap_or("");
        let align = match jc {
            "center" => "center",
            "right" | "end" => "right",
            "both" => "justify",
            _ => "",
        };
        if !align.is_empty() {
            n.attrs.insert("align".into(), json!(align));
        }
        n.content = c;
        if let Some(rp) = ppr.and_then(|x| x.find("w:rPr")) {
            for (a, b, m) in [("w:ins", "mark_ins", ""), ("w:moveTo", "mark_ins", "m"), ("w:del", "mark_del", ""), ("w:moveFrom", "mark_del", "m")] {
                if let Some(e) = rp.find(a) {
                    n.attrs.insert(b.into(), rev(e, m));
                }
            }
        }
        if let Some(ch) = ppr.and_then(|x| x.find("w:pPrChange")) {
            let old = ch.find("w:pPr");
            let ost = old.and_then(|x| x.find("w:pStyle")).and_then(|s| s.attr("val")).unwrap_or("");
            let oh = self.styles.get(ost).and_then(|s| s.heading);
            let ojc = match old.and_then(|x| x.find("w:jc")).and_then(|v| v.attr("val")).unwrap_or("") {
                "center" => "center",
                "right" | "end" => "right",
                "both" => "justify",
                _ => "",
            };
            let mut o = serde_json::Map::new();
            if let Some(h) = oh {
                o.insert("level".into(), json!(h.clamp(1, 6)));
            }
            if !ojc.is_empty() {
                o.insert("align".into(), json!(ojc));
            }
            if oh != lvl || ojc != align {
                let mut v = rev(ch, "");
                v["kind"] = json!(if oh.is_some() { "heading" } else { "paragraph" });
                v["old"] = Value::Object(o);
                n.attrs.insert("fmt_change".into(), v);
            }
        }
        // Liste?
        let np = ppr.and_then(|x| x.find("w:numPr"));
        let num = np.and_then(|x| {
            let id = x.find("w:numId").and_then(|v| v.attr("val")).unwrap_or("0").to_string();
            if id == "0" {
                return None;
            }
            let l = x.find("w:ilvl").and_then(|v| v.attr("val")).and_then(|v| v.parse().ok()).unwrap_or(0);
            Some((l, *self.nums.get(&(id, l)).unwrap_or(&false)))
        });
        let num = if n.kind == "heading" { None } else { num.or(if st.num && np.is_none() { Some((0, false)) } else { None }) };
        let wrap = if low.contains("quote") || low.contains("zitat") {
            "blockquote"
        } else if low == "kasten" || low == "kasten titel" {
            if low == "kasten titel" { "callout_title" } else { "callout" }
        } else if low == "list paragraph" && num.is_none() && ppr.and_then(|x| x.find("w:ind")).is_some() {
            "list_cont"
        } else if low == "caption" || low == "beschriftung" {
            "caption"
        } else {
            ""
        };
        let empty = n.content.is_empty();
        let t = n.plain_all();
        let compact: String = t.chars().filter(|c| !c.is_whitespace()).collect();
        if num.is_none() && !suite_core::revise::has_changes(&n) && (matches!(compact.as_str(), "***" | "#" | "*" | "⁂" | "—" | "~" | "###") || (low == "szenentrenner" && !compact.is_empty())) {
            n = Node::new("scene_break");
        }
        for i in imgs.iter().filter(|i| i.kind == "page_break") {
            if !empty {
                continue;
            }
            self.pending.push((i.clone(), None, String::new(), scene.clone(), Role::Text));
        }
        let has_img = !imgs.is_empty();
        if !(has_img && empty) {
            self.pending.push((n, num, wrap.into(), scene.clone(), role));
        }
        for i in imgs.into_iter().filter(|i| i.kind == "image") {
            self.pending.push((i, None, String::new(), scene.clone(), Role::Text));
        }
    }

    /// Absätze zu Listen, Zitaten und Kästen zusammenfassen.
    fn flush(&mut self) {
        let v = std::mem::take(&mut self.pending);
        let mut i = 0;
        while i < v.len() {
            let (n, num, wrap, scene, role) = &v[i];
            if num.is_some() {
                let mut j = i;
                while j < v.len() && (v[j].1.is_some() || v[j].2 == "list_cont") && v[j].3 == *scene {
                    j += 1;
                }
                let items: Vec<(i64, bool, Node, bool)> = v[i..j].iter().map(|x| (x.1.map(|n| n.0).unwrap_or(0), x.1.map(|n| n.1).unwrap_or(false), x.0.clone(), x.1.is_none())).collect();
                for l in build_list(&items, 0) {
                    self.out.blocks.push(IBlock { node: l, scene: scene.clone(), role: Role::Text });
                }
                i = j;
                continue;
            }
            if wrap == "blockquote" || wrap.starts_with("callout") {
                let base = if wrap == "blockquote" { "blockquote" } else { "callout" };
                let mut b = Node::new(base);
                let mut j = i;
                while j < v.len() && v[j].1.is_none() && v[j].2.starts_with(base) && v[j].3 == *scene {
                    if v[j].2 == "callout_title" {
                        if j > i {
                            break;
                        }
                        b.attrs.insert("title".into(), json!(v[j].0.plain()));
                    } else {
                        b.content.push(v[j].0.clone());
                    }
                    j += 1;
                }
                if b.content.is_empty() {
                    b.content.push(Node::para(""));
                }
                self.out.blocks.push(IBlock { node: b, scene: scene.clone(), role: Role::Text });
                i = j;
                continue;
            }
            if wrap == "caption" {
                if let Some(l) = self.out.blocks.last_mut() {
                    if l.node.kind == "image" && !l.node.attrs.contains_key("caption") {
                        l.node.attrs.insert("caption".into(), json!(n.plain()));
                        i += 1;
                        continue;
                    }
                }
            }
            self.out.blocks.push(IBlock { node: n.clone(), scene: scene.clone(), role: role.clone() });
            i += 1;
        }
    }

    fn table(&mut self, t: &El) -> Node {
        let mut rows: Vec<Node> = vec![];
        let mut open: HashMap<i64, (usize, usize)> = HashMap::new();
        let trs: Vec<&El> = t.els().flat_map(|e| if e.name == "w:sdt" { e.find("w:sdtContent").map(|c| c.els().collect()).unwrap_or_default() } else { vec![e] }).filter(|e| e.name == "w:tr").collect();
        for tr in trs {
            let mut row = Node::new("table_row");
            let pr = tr.find("w:trPr");
            let head = on(pr.and_then(|p| p.find("w:tblHeader"))).unwrap_or(false);
            if let Some(e) = pr.and_then(|p| p.find("w:ins")) {
                row.attrs.insert("row_ins".into(), rev(e, ""));
            }
            if let Some(e) = pr.and_then(|p| p.find("w:del")) {
                row.attrs.insert("row_del".into(), rev(e, ""));
            }
            let mut col = pr.and_then(|p| p.find("w:gridBefore")).and_then(|g| g.attr("val")).and_then(|v| v.parse().ok()).unwrap_or(0i64);
            for tc in tr.els().filter(|e| e.name == "w:tc") {
                let tp = tc.find("w:tcPr");
                let span: i64 = tp.and_then(|p| p.find("w:gridSpan")).and_then(|g| g.attr("val")).and_then(|v| v.parse().ok()).unwrap_or(1);
                let vm = tp.and_then(|p| p.find("w:vMerge"));
                if vm.is_some_and(|v| v.attr("val") != Some("restart")) {
                    if let Some((r, c)) = open.get(&col) {
                        let cell = &mut rows[*r].content[*c];
                        let n = cell.attr_i("rowspan", 1) + 1;
                        cell.attrs.insert("rowspan".into(), json!(n));
                    }
                    col += span;
                    continue;
                }
                let keep = std::mem::take(&mut self.pending);
                let blocks = std::mem::take(&mut self.out.blocks);
                self.body(tc);
                self.flush();
                let inner = std::mem::replace(&mut self.out.blocks, blocks);
                self.pending = keep;
                let mut cell = Node::new(if head { "table_header" } else { "table_cell" });
                if span > 1 {
                    cell.attrs.insert("colspan".into(), json!(span));
                }
                cell.content = inner.into_iter().map(|b| b.node).collect();
                if cell.content.is_empty() {
                    cell.content.push(Node::para(""));
                }
                if vm.is_some() {
                    open.insert(col, (rows.len(), row.content.len()));
                } else {
                    open.remove(&col);
                }
                row.content.push(cell);
                col += span;
            }
            if !row.content.is_empty() {
                rows.push(row);
            }
        }
        Node::new("table").children(rows)
    }

    fn marks(&self, rpr: Option<&El>, ctx: &[Mark], skip_change: bool) -> Vec<Mark> {
        let mut m: Vec<Mark> = vec![];
        if let Some(r) = rpr {
            let st = r.find("w:rStyle").and_then(|s| s.attr("val")).and_then(|s| self.styles.get(s));
            if on(r.find("w:b")).or(st.and_then(|s| s.b)).unwrap_or(false) {
                m.push(Mark::new("strong"));
            }
            if on(r.find("w:i")).or(st.and_then(|s| s.i)).unwrap_or(false) {
                m.push(Mark::new("em"));
            }
            let link = st.is_some_and(|s| s.name.to_lowercase() == "hyperlink");
            if on(r.find("w:u")).unwrap_or(false) && !link {
                m.push(Mark::new("underline"));
            }
            if on(r.find("w:strike")).unwrap_or(false) || on(r.find("w:dstrike")).unwrap_or(false) {
                m.push(Mark::new("strike"));
            }
            match r.find("w:vertAlign").and_then(|v| v.attr("val")) {
                Some("superscript") => m.push(Mark::new("sup")),
                Some("subscript") => m.push(Mark::new("sub")),
                _ => {}
            }
            if on(r.find("w:smallCaps")).unwrap_or(false) {
                m.push(Mark::new("smallcaps"));
            }
            if r.find("w:rFonts").and_then(|f| f.attr("ascii")).is_some_and(|f| f == "Courier New") && !skip_change {
                m.push(Mark::new("code"));
            }
            if r.find("w:highlight").is_some_and(|h| h.attr("val") != Some("none")) {
                m.push(Mark::new("highlight"));
            }
            if !skip_change {
                if let Some(c) = r.find("w:rPrChange") {
                    let old = self.marks(c.find("w:rPr"), &[], true);
                    let cmp = |v: &[Mark]| {
                        let mut k: Vec<String> = v.iter().map(|x| x.kind.clone()).filter(|k| k != "code").collect();
                        k.sort();
                        k
                    };
                    if cmp(&old) != cmp(&m) {
                        let mut v = rev(c, "");
                        v["old"] = json!(old);
                        m.push(mark_of("fmt", v));
                    }
                }
            }
        }
        m.extend(ctx.iter().cloned());
        m.sort_by_key(|x| suite_core::ydoc::MARK_ORDER.iter().position(|o| *o == x.kind).unwrap_or(99));
        m
    }

    fn runs(&mut self, p: &El, ctx: &[Mark], out: &mut Vec<Node>, f: &mut Fld) {
        for e in p.els() {
            match e.name.as_str() {
                "w:r" => self.run(e, ctx, out, f),
                "w:ins" | "w:moveTo" | "w:del" | "w:moveFrom" => {
                    let k = if e.name == "w:ins" || e.name == "w:moveTo" { "ins" } else { "del" };
                    let mut c = ctx.to_vec();
                    c.retain(|m| m.kind != k);
                    c.push(mark_of(k, rev(e, if e.name.contains("move") { "m" } else { "" })));
                    self.runs(e, &c, out, f);
                }
                "w:hyperlink" => {
                    let href = e.attrs.iter().find(|a| a.0 == "r:id").and_then(|a| self.rels.get(&a.1)).cloned().unwrap_or_default();
                    let mut c = ctx.to_vec();
                    if !href.is_empty() {
                        c.push(Mark::new("link").with("href", href));
                    }
                    self.runs(e, &c, out, f);
                }
                "w:sdt" => {
                    if let Some(c) = e.find("w:sdtContent") {
                        let tag = e.path(&["w:sdtPr", "w:tag"]).and_then(|t| t.attr("val")).unwrap_or("").to_string();
                        if tag.starts_with("zit_") {
                            let mut n = Node::new("citation").with("tag", tag).with("text", c.text());
                            n.marks = ctx.to_vec();
                            out.push(n);
                        } else {
                            self.runs(c, ctx, out, f);
                        }
                    }
                }
                "w:smartTag" | "w:fldSimple" | "w:customXml" | "w:dir" | "w:bdo" => self.runs(e, ctx, out, f),
                "w:bookmarkStart" | "w:bookmarkEnd" => self.bookmark(e),
                "w:commentRangeStart" => self.comments.push(e.attr("id").unwrap_or("").into()),
                "w:commentRangeEnd" => {
                    let i = e.attr("id").unwrap_or("").to_string();
                    self.comments.retain(|c| *c != i);
                }
                "m:oMath" | "m:oMathPara" => {
                    self.unknown.insert("Formeln (nur als Text übernommen)".into());
                    out.push(Node::text(&e.text()));
                }
                _ => {}
            }
        }
    }

    fn run(&mut self, r: &El, ctx: &[Mark], out: &mut Vec<Node>, f: &mut Fld) {
        let mut marks = self.marks(r.find("w:rPr"), ctx, false);
        for c in &self.comments {
            marks.push(Mark::new("comment").with("id", c.as_str()));
        }
        let push = |t: &str, out: &mut Vec<Node>| {
            if !t.is_empty() {
                let mut n = Node::text(t);
                n.marks = marks.clone();
                out.push(n);
            }
        };
        for k in &r.kids {
            let X::E(e) = k else { continue };
            match e.name.as_str() {
                "w:fldChar" => match e.attr("fldCharType") {
                    Some("begin") => {
                        f.depth += 1;
                        f.in_instr = true;
                        f.instr.clear();
                    }
                    Some("separate") => f.in_instr = false,
                    Some("end") => {
                        f.depth = f.depth.saturating_sub(1);
                        let i = f.instr.trim().to_string();
                        if let Some(x) = i.strip_prefix("XE ") {
                            let x = x.trim().trim_matches('"');
                            let (t, s) = x.split_once(':').unwrap_or((x, ""));
                            let mut n = Node::new("index_mark").with("term", t);
                            if !s.is_empty() {
                                n.attrs.insert("sub".into(), json!(s));
                            }
                            out.push(n);
                        }
                        f.instr.clear();
                        f.in_instr = false;
                    }
                    _ => {}
                },
                "w:instrText" | "w:delInstrText" => f.instr.push_str(&e.text()),
                _ if f.in_instr && f.depth > 0 => {}
                "w:t" | "w:delText" => push(&e.text(), out),
                "w:tab" => push("\t", out),
                "w:noBreakHyphen" => push("\u{2011}", out),
                "w:softHyphen" => push("\u{AD}", out),
                "w:sym" => {
                    if let Some(c) = e.attr("char").and_then(|c| u32::from_str_radix(c, 16).ok()).and_then(char::from_u32) {
                        push(&c.to_string(), out)
                    }
                }
                "w:br" | "w:cr" => {
                    let mut n = Node::new(if e.attr("type") == Some("page") { "page_break" } else { "hard_break" });
                    if n.kind == "hard_break" {
                        n.marks = ctx.to_vec();
                    }
                    out.push(n);
                }
                "w:footnoteReference" | "w:endnoteReference" => {
                    let en = e.name.starts_with("w:end");
                    let (t, change) = self.notes.get(&(en, e.attr("id").unwrap_or("").to_string())).cloned().unwrap_or_default();
                    let mk = |t: &str| {
                        let mut n = Node::new("footnote").with("text", t);
                        if en {
                            n.attrs.insert("kind".into(), json!("end"));
                        }
                        n.marks = ctx.iter().filter(|m| m.kind == "ins" || m.kind == "del").cloned().collect();
                        n
                    };
                    let mut n = mk(&t);
                    // Im Lektorat geänderte Notiz: alte gestrichen, neue eingefügt, beides einzeln entscheidbar
                    if let Some((new, who)) = change.filter(|_| n.marks.is_empty()) {
                        let as_kind = |k: &str| Mark { kind: k.into(), attrs: who.attrs.clone() };
                        n.marks.push(as_kind("del"));
                        out.push(n);
                        if !new.trim().is_empty() {
                            let mut m = mk(&new);
                            m.marks.push(as_kind("ins"));
                            out.push(m);
                        }
                    } else {
                        out.push(n);
                    }
                }
                "w:drawing" | "w:pict" | "w:object" | "mc:AlternateContent" => {
                    let id = e.deep("a:blip").and_then(|b| b.attr("embed")).or_else(|| e.deep("v:imagedata").and_then(|b| b.attr("id"))).map(String::from);
                    let alt = e.deep("wp:docPr").and_then(|d| d.attr("descr")).unwrap_or("").to_string();
                    let Some(target) = id.and_then(|i| self.rels.get(&i).cloned()) else {
                        self.unknown.insert("Zeichnungen oder Textfelder ohne Bild (nicht übernommen)".into());
                        continue;
                    };
                    let path = if let Some(t) = target.strip_prefix('/') { t.to_string() } else { format!("word/{target}") };
                    if let Some(b) = self.pkg.bytes(&path) {
                        let mime = match path.rsplit('.').next().unwrap_or("").to_lowercase().as_str() {
                            "png" => "image/png",
                            "jpg" | "jpeg" => "image/jpeg",
                            "gif" => "image/gif",
                            _ => {
                                self.unknown.insert(format!("Bildformat nicht unterstützt: {}", path.rsplit('/').next().unwrap_or("")));
                                continue;
                            }
                        };
                        let sha = hex::encode(Sha256::digest(&b));
                        self.out.media.insert(sha.clone(), (path.rsplit('/').next().unwrap_or("bild").into(), mime.into(), b));
                        let mut n = Node::new("image").with("src", sha);
                        if !alt.is_empty() {
                            n.attrs.insert("alt".into(), json!(alt));
                        }
                        out.push(n);
                    }
                }
                _ => {}
            }
        }
    }
}

fn build_list(items: &[(i64, bool, Node, bool)], lvl: i64) -> Vec<Node> {
    let mut out: Vec<Node> = vec![];
    let mut i = 0;
    while i < items.len() {
        let (l, ord, n, cont) = &items[i];
        if *cont {
            if let Some(it) = out.last_mut().and_then(|x| x.content.last_mut()) {
                it.content.push(n.clone());
            } else {
                out.push(n.clone());
            }
            i += 1;
        } else if *l > lvl {
            let mut j = i;
            while j < items.len() && (items[j].0 > lvl || items[j].3) {
                j += 1;
            }
            let sub = build_list(&items[i..j], lvl + 1);
            if let Some(it) = out.last_mut().and_then(|x| x.content.last_mut()) {
                it.content.extend(sub);
            } else {
                out.extend(sub);
            }
            i = j;
        } else {
            let k = if *ord { "ordered_list" } else { "bullet_list" };
            if out.last().map(|x| x.kind.as_str()) != Some(k) {
                out.push(Node::new(k));
            }
            out.last_mut().unwrap().content.push(Node::new("list_item").children(vec![n.clone()]));
            i += 1;
        }
    }
    out
}
