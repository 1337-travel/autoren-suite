//! DOCX schreiben: Szenen-Anker, Manifest, Änderungen, Kommentare, Fuß- und Endnoten.
use crate::xml::esc;
use anyhow::Result;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::Write;
use suite_core::book::Book;
use suite_core::markdown::parse_inline;
use suite_core::{Mark, Node};

#[derive(Debug, Clone)]
pub struct Opts {
    /// lektorat, normseite, shunn_modern, shunn_classic
    pub layout: String,
    /// Änderungsverfolgung in Word sofort einschalten
    pub track: bool,
    /// Anker und Manifest für den Rückweg
    pub anchors: bool,
    pub export_id: String,
    pub scene_sep: String,
    pub chapter_titles: bool,
    /// Belege als aktive Zotero-Felder (nur ohne Rückweg)
    pub zotero: bool,
}
impl Default for Opts {
    fn default() -> Self {
        Opts { layout: "lektorat".into(), track: true, anchors: true, export_id: String::new(), scene_sep: "* * *".into(), chapter_titles: true, zotero: false }
    }
}

pub fn block_hash(n: &Node) -> String {
    hex::encode(&Sha256::digest(n.plain_all().as_bytes())[..6])
}

struct W<'a> {
    book: &'a Book,
    opt: &'a Opts,
    out: String,
    next: i64,
    rels: Vec<(String, String, String, bool)>,
    foot: Vec<String>,
    end: Vec<String>,
    media: BTreeMap<String, String>,
    comments: Vec<(i64, String, Value)>,
    comment_ids: BTreeMap<String, i64>,
    nums: Vec<bool>,
    cites: suite_cite::Cited,
    cited: bool,
    in_note: bool,
}

const NS: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture" xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" xmlns:w15="http://schemas.microsoft.com/office/word/2012/wordml" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" mc:Ignorable="w14 w15""#;
const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

/// Word kennt nur ganze Sekunden.
pub fn norm_date(d: &str) -> String {
    let b = d.trim_end_matches('Z').split('.').next().unwrap_or("");
    if b.len() >= 19 && b.is_ascii() { format!("{}Z", &b[..19]) } else { "2000-01-01T00:00:00Z".into() }
}
pub fn atom_tag(n: &Node) -> String {
    let mut a: Vec<_> = n.attrs.iter().collect();
    a.sort_by(|x, y| x.0.cmp(y.0));
    hex::encode(Sha256::digest(serde_json::to_string(&(n.kind.as_str(), a)).unwrap_or_default().as_bytes()))[..12].into()
}

impl<'a> W<'a> {
    fn id(&mut self) -> i64 {
        self.next += 1;
        self.next
    }
    fn who(&mut self, m: &serde_json::Map<String, Value>) -> String {
        let g = |k: &str| m.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let mut d = g("date");
        if d.is_empty() {
            d = "2000-01-01T00:00:00Z".into();
        }
        let d = norm_date(&d);
        let a = if g("author").is_empty() { "Unbekannt".into() } else { g("author") };
        format!("w:id=\"{}\" w:author=\"{}\" w:date=\"{}\"", self.id(), esc(&a), esc(&d))
    }
    fn rel(&mut self, kind: &str, target: &str, ext: bool) -> String {
        if let Some(r) = self.rels.iter().find(|r| r.1 == kind && r.2 == target) {
            return r.0.clone();
        }
        let id = format!("rId{}", 100 + self.rels.len());
        self.rels.push((id.clone(), kind.into(), target.into(), ext));
        id
    }

    fn rpr(&mut self, marks: &[Mark], extra: &str) -> String {
        let mut s = String::from(extra);
        let has = |k: &str| marks.iter().any(|m| m.kind == k);
        // Reihenfolge nach Schema: rStyle, rFonts, b, i, caps, smallCaps, strike, color, sz, highlight, u, vertAlign, lang
        if has("link") {
            s.push_str("<w:rStyle w:val=\"Hyperlink\"/>");
        }
        if has("code") {
            s.push_str("<w:rFonts w:ascii=\"Courier New\" w:hAnsi=\"Courier New\" w:cs=\"Courier New\"/>");
        }
        if has("strong") {
            s.push_str("<w:b/>");
        }
        let classic = self.opt.layout == "shunn_classic";
        if has("em") && !classic {
            s.push_str("<w:i/>");
        }
        if has("smallcaps") {
            s.push_str("<w:smallCaps/>");
        }
        if has("strike") {
            s.push_str("<w:strike/>");
        }
        if has("highlight") {
            s.push_str("<w:highlight w:val=\"yellow\"/>");
        }
        if has("underline") || (has("em") && classic) {
            s.push_str("<w:u w:val=\"single\"/>");
        }
        if has("sup") {
            s.push_str("<w:vertAlign w:val=\"superscript\"/>");
        } else if has("sub") {
            s.push_str("<w:vertAlign w:val=\"subscript\"/>");
        }
        if let Some(l) = marks.iter().find(|m| m.kind == "lang") {
            s.push_str(&format!("<w:lang w:val=\"{}\"/>", esc(l.attr("lang"))));
        }
        if let Some(f) = marks.iter().find(|m| m.kind == "fmt") {
            let old: Vec<Mark> = f.attrs.get("old").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
            let who = self.who(&f.attrs);
            let o = self.rpr(&old, "");
            s.push_str(&format!("<w:rPrChange {who}>{}</w:rPrChange>", if o.is_empty() { "<w:rPr/>".into() } else { o }));
        }
        if s.is_empty() {
            s
        } else {
            format!("<w:rPr>{s}</w:rPr>")
        }
    }

    fn run_text(t: &str, del: bool) -> String {
        let tag = if del { "w:delText" } else { "w:t" };
        let mut s = String::new();
        let mut buf = String::new();
        let flush = |b: &mut String, s: &mut String| {
            if !b.is_empty() {
                s.push_str(&format!("<{tag} xml:space=\"preserve\">{}</{tag}>", esc(b)));
                b.clear();
            }
        };
        for c in t.chars() {
            match c {
                '\t' => {
                    flush(&mut buf, &mut s);
                    s.push_str("<w:tab/>");
                }
                '\u{2011}' => {
                    flush(&mut buf, &mut s);
                    s.push_str("<w:noBreakHyphen/>");
                }
                '\u{AD}' => {
                    flush(&mut buf, &mut s);
                    s.push_str("<w:softHyphen/>");
                }
                '\n' => {
                    flush(&mut buf, &mut s);
                    s.push_str("<w:br/>");
                }
                c => buf.push(c),
            }
        }
        flush(&mut buf, &mut s);
        s
    }

    fn inline(&mut self, v: &[Node]) -> String {
        let mut s = String::new();
        let mut open: Vec<String> = vec![];
        for n in v {
            let cs: Vec<String> = n.marks.iter().filter(|m| self.opt.layout == "lektorat" && m.kind == "comment").map(|m| m.attr("id").to_string()).filter(|i| self.book.comments.contains_key(i)).collect();
            // Kommentarbereiche schließen und öffnen
            let close: Vec<String> = open.iter().filter(|o| !cs.contains(o)).cloned().collect();
            for c in close {
                s.push_str(&self.comment_end(&c));
                open.retain(|o| *o != c);
            }
            for c in cs {
                if !open.contains(&c) {
                    let i = self.comment_num(&c);
                    if !self.comments.iter().any(|x| x.0 == i) {
                        s.push_str(&format!("<w:commentRangeStart w:id=\"{i}\"/>"));
                        let v = self.book.comments[&c].clone();
                        self.comments.push((i, c.clone(), v));
                        open.push(c);
                    }
                }
            }
            let del = n.has_mark("del");
            let body = match n.kind.as_str() {
                "text" => {
                    let p = self.rpr(&n.marks, "");
                    format!("<w:r>{p}{}</w:r>", Self::run_text(n.text.as_deref().unwrap_or(""), del))
                }
                "hard_break" => "<w:r><w:br/></w:r>".into(),
                "footnote" => {
                    let endn = n.attr("kind").starts_with("end");
                    let txt = parse_inline(n.attr("text"));
                    let was = std::mem::replace(&mut self.in_note, true);
                    let inner = self.inline(&txt);
                    self.in_note = was;
                    let (list, tag, st) = if endn { (&mut self.end, "endnote", "EndnoteReference") } else { (&mut self.foot, "footnote", "FootnoteReference") };
                    let i = list.len() + 1;
                    list.push(format!(
                        "<w:{tag} w:id=\"{i}\"><w:p><w:pPr><w:pStyle w:val=\"FootnoteText\"/></w:pPr><w:r><w:rPr><w:rStyle w:val=\"{st}\"/></w:rPr><w:{tag}Ref/></w:r><w:r><w:t xml:space=\"preserve\"> </w:t></w:r>{inner}</w:p></w:{tag}>"
                    ));
                    format!("<w:r><w:rPr><w:rStyle w:val=\"{st}\"/></w:rPr><w:{tag}Reference w:id=\"{i}\"/></w:r>")
                }
                // Ohne Rückweg: Beleg im gewählten Stil, bei Fußnotenstilen als Fußnote
                "citation" if !self.opt.anchors => match self.cites.take(n) {
                    Some(t) => {
                        self.cited = true;
                        let mut inner = self.inline(&t);
                        if self.opt.zotero {
                            inner = zotero_field(n, &t, self.book, self.id(), &inner);
                        }
                        if self.cites.note && !self.in_note {
                            let i = self.foot.len() + 1;
                            self.foot.push(format!("<w:footnote w:id=\"{i}\"><w:p><w:pPr><w:pStyle w:val=\"FootnoteText\"/></w:pPr><w:r><w:rPr><w:rStyle w:val=\"FootnoteReference\"/></w:rPr><w:footnoteRef/></w:r><w:r><w:t xml:space=\"preserve\"> </w:t></w:r>{inner}</w:p></w:footnote>"));
                            format!("<w:r><w:rPr><w:rStyle w:val=\"FootnoteReference\"/></w:rPr><w:footnoteReference w:id=\"{i}\"/></w:r>")
                        } else {
                            inner
                        }
                    }
                    None => format!("<w:r><w:t xml:space=\"preserve\">{}</w:t></w:r>", esc(&cite_text(n, self.book))),
                },
                "citation" | "xref" => {
                    // Als geschützter, verankerter Text. Aktive Zotero-Felder machen Word mit Änderungsverfolgung instabil.
                    let i = self.id();
                    let t = if n.kind == "xref" { n.attr("text").to_string() } else { self.cites.take(n).filter(|_| !self.cites.note).map(|t| t.iter().filter_map(|x| x.text.clone()).collect()).unwrap_or_else(|| cite_text(n, self.book)) };
                    format!(
                        "<w:sdt><w:sdtPr><w:alias w:val=\"{}\"/><w:tag w:val=\"zit_{}\"/><w:id w:val=\"{i}\"/><w:lock w:val=\"sdtContentLocked\"/></w:sdtPr><w:sdtContent><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:sdtContent></w:sdt>",
                        if n.kind == "xref" { "Verweis" } else { "Zitat" }, atom_tag(n), esc(&t)
                    )
                }
                "index_mark" => {
                    let sub = n.attr("sub");
                    let t = if sub.is_empty() { n.attr("term").to_string() } else { format!("{}:{}", n.attr("term"), sub) };
                    format!(
                        "<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> XE \"{}\" </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r>",
                        esc(&t)
                    )
                }
                _ => continue,
            };
            let mut body = body;
            if let Some(l) = n.get_mark("link") {
                let r = self.rel("hyperlink", l.attr("href"), true);
                body = format!("<w:hyperlink r:id=\"{r}\">{body}</w:hyperlink>");
            }
            if let Some(m) = n.get_mark("del") {
                let w = self.who(&m.attrs);
                body = format!("<w:del {w}>{body}</w:del>");
            }
            if let Some(m) = n.get_mark("ins") {
                let w = self.who(&m.attrs);
                body = format!("<w:ins {w}>{body}</w:ins>");
            }
            s.push_str(&body);
        }
        for c in open {
            s.push_str(&self.comment_end(&c));
        }
        s
    }
    fn comment_num(&mut self, c: &str) -> i64 {
        let n = self.comment_ids.len() as i64;
        *self.comment_ids.entry(c.into()).or_insert(n)
    }
    fn comment_end(&mut self, c: &str) -> String {
        let i = self.comment_num(c);
        let mut s = format!("<w:commentRangeEnd w:id=\"{i}\"/><w:r><w:commentReference w:id=\"{i}\"/></w:r>");
        let replies: Vec<(String, Value)> = self.book.comments.iter().filter(|(_, v)| v.get("parent").and_then(|p| p.as_str()) == Some(c)).map(|(k, v)| (k.clone(), v.clone())).collect();
        for (k, v) in replies {
            let j = self.comment_num(&k);
            if !self.comments.iter().any(|x| x.0 == j) {
                self.comments.push((j, k, v));
                s = format!("{s}<w:r><w:commentReference w:id=\"{j}\"/></w:r>");
            }
        }
        s
    }

    fn ppr(&mut self, n: &Node, style: &str, extra: &str) -> String {
        let mut s = String::new();
        if !style.is_empty() {
            s.push_str(&format!("<w:pStyle w:val=\"{style}\"/>"));
        }
        s.push_str(extra);
        let jc = match n.attr("align") {
            "center" => "center",
            "right" => "right",
            "justify" => "both",
            "left" => "left",
            _ => "",
        };
        if !jc.is_empty() {
            s.push_str(&format!("<w:jc w:val=\"{jc}\"/>"));
        }
        let mut r = String::new();
        if let Some(m) = n.attrs.get("mark_ins").and_then(|m| m.as_object()).cloned() {
            r.push_str(&format!("<w:ins {}/>", self.who(&m)));
        }
        if let Some(m) = n.attrs.get("mark_del").and_then(|m| m.as_object()).cloned() {
            r.push_str(&format!("<w:del {}/>", self.who(&m)));
        }
        if !r.is_empty() {
            s.push_str(&format!("<w:rPr>{r}</w:rPr>"));
        }
        if let Some(m) = n.attrs.get("fmt_change").and_then(|m| m.as_object()).cloned() {
            let w = self.who(&m);
            let old = Node { kind: m.get("kind").and_then(|k| k.as_str()).unwrap_or("paragraph").into(), attrs: m.get("old").and_then(|o| o.as_object()).cloned().unwrap_or_default(), ..Default::default() };
            let st = if old.kind == "heading" { format!("Heading{}", old.attr_i("level", 2)) } else { String::new() };
            let o = self.ppr(&old, &st, "");
            s.push_str(&format!("<w:pPrChange {w}>{}</w:pPrChange>", if o.is_empty() { "<w:pPr/>".into() } else { o }));
        }
        if s.is_empty() {
            s
        } else {
            format!("<w:pPr>{s}</w:pPr>")
        }
    }

    fn block(&mut self, n: &Node, style: &str, extra: &str) {
        match n.kind.as_str() {
            "heading" => {
                let st = format!("Heading{}", n.attr_i("level", 2).clamp(1, 6));
                let p = self.ppr(n, &st, extra);
                let i = self.inline(&n.content);
                self.out.push_str(&format!("<w:p>{p}{i}</w:p>"));
            }
            "scene_break" => {
                let t = esc(&self.opt.scene_sep.clone());
                self.out.push_str(&format!("<w:p><w:pPr><w:pStyle w:val=\"Trenner\"/></w:pPr><w:r><w:t xml:space=\"preserve\">{t}</w:t></w:r></w:p>"));
            }
            "page_break" => self.out.push_str("<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>"),
            "blockquote" => {
                for c in &n.content {
                    self.block(c, "Quote", extra);
                }
            }
            "callout" => {
                if !n.attr("title").is_empty() {
                    self.out.push_str(&format!("<w:p><w:pPr><w:pStyle w:val=\"KastenTitel\"/></w:pPr><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>", esc(n.attr("title"))));
                }
                for c in &n.content {
                    self.block(c, "Kasten", extra);
                }
            }
            "bullet_list" | "ordered_list" => {
                self.nums.push(n.kind == "ordered_list");
                let num = self.nums.len();
                self.list(n, num, 0);
            }
            "table" => self.table(n),
            "image" => {
                if let Some((mime, data)) = self.book.media.get(n.attr("src")) {
                    let ext = match mime.as_str() {
                        "image/jpeg" => "jpeg",
                        "image/gif" => "gif",
                        _ => "png",
                    };
                    let f = format!("media/{}.{ext}", n.attr("src"));
                    self.media.insert(f.clone(), n.attr("src").into());
                    let r = self.rel("image", &f, false);
                    let (w, h) = image_size(data).unwrap_or((800, 600));
                    let cx = 5_400_000.0 * (n.attr_i("width", 100).clamp(5, 100) as f64) / 100.0;
                    let cy = cx * h as f64 / w.max(1) as f64;
                    let i = self.id();
                    self.out.push_str(&format!(
                        "<w:p><w:pPr><w:jc w:val=\"center\"/></w:pPr><w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{0}\" cy=\"{1}\"/><wp:docPr id=\"{i}\" name=\"Bild {i}\" descr=\"{2}\"/><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic><pic:nvPicPr><pic:cNvPr id=\"{i}\" name=\"Bild {i}\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"{r}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{0}\" cy=\"{1}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>",
                        cx as i64, cy as i64, esc(n.attr("alt"))
                    ));
                }
                if !n.attr("caption").is_empty() {
                    let i = self.inline(&parse_inline(n.attr("caption")));
                    self.out.push_str(&format!("<w:p><w:pPr><w:pStyle w:val=\"Caption\"/></w:pPr>{i}</w:p>"));
                }
            }
            "screenplay" => {
                let st = format!("SP{}", n.attr("kind"));
                let p = self.ppr(n, &st, extra);
                let i = self.inline(&n.content);
                self.out.push_str(&format!("<w:p>{p}{i}</w:p>"));
            }
            "message" => {
                let p = self.ppr(n, if n.attr("side") == "r" { "NachrichtRechts" } else { "NachrichtLinks" }, extra);
                // Der Name steht als eigener Lauf davor und kommt beim Einlesen zurück ins Feld
                let name = if n.attr("name").is_empty() { String::new() } else { format!("<w:r><w:rPr><w:rStyle w:val=\"NachrichtName\"/></w:rPr><w:t xml:space=\"preserve\">{}</w:t></w:r><w:r><w:rPr><w:rStyle w:val=\"NachrichtName\"/></w:rPr><w:br/></w:r>", esc(n.attr("name"))) };
                let i = self.inline(&n.content);
                self.out.push_str(&format!("<w:p>{p}{name}{i}</w:p>"));
            }
            _ if n.is_textblock() => {
                let st = if style.is_empty() { match n.kind.as_str() { "code_block" => "Code", "verse" => "Vers", _ => "" } } else { style };
                let p = self.ppr(n, st, extra);
                let i = self.inline(&n.content);
                self.out.push_str(&format!("<w:p>{p}{i}</w:p>"));
            }
            _ => {
                for c in &n.content {
                    self.block(c, style, extra);
                }
            }
        }
    }
    fn list(&mut self, n: &Node, num: usize, lvl: usize) {
        for it in &n.content {
            for (k, c) in it.content.iter().enumerate() {
                if matches!(c.kind.as_str(), "bullet_list" | "ordered_list") {
                    if (c.kind == "ordered_list") == (n.kind == "ordered_list") {
                        self.list(c, num, lvl + 1);
                    } else {
                        self.nums.push(c.kind == "ordered_list");
                        let nn = self.nums.len();
                        self.list(c, nn, lvl + 1);
                    }
                } else if k == 0 {
                    self.block(c, "ListParagraph", &format!("<w:numPr><w:ilvl w:val=\"{lvl}\"/><w:numId w:val=\"{num}\"/></w:numPr>"));
                } else {
                    self.block(c, "ListParagraph", &format!("<w:ind w:left=\"{}\" w:firstLine=\"0\"/>", 720 * (lvl + 1)));
                }
            }
        }
    }
    fn table(&mut self, n: &Node) {
        let cols: i64 = n.content.iter().map(|r| r.content.iter().map(|c| c.attr_i("colspan", 1)).sum()).max().unwrap_or(1);
        let w = 9000 / cols.max(1);
        self.out.push_str("<w:tbl><w:tblPr><w:tblStyle w:val=\"TableGrid\"/><w:tblW w:w=\"5000\" w:type=\"pct\"/></w:tblPr><w:tblGrid>");
        for _ in 0..cols {
            self.out.push_str(&format!("<w:gridCol w:w=\"{w}\"/>"));
        }
        self.out.push_str("</w:tblGrid>");
        let mut span: BTreeMap<i64, (i64, i64)> = BTreeMap::new();
        for r in &n.content {
            self.out.push_str("<w:tr>");
            let mut pr = String::new();
            if r.content.iter().all(|c| c.kind == "table_header") && !r.content.is_empty() {
                pr.push_str("<w:tblHeader/>");
            }
            for (k, t) in [("row_ins", "ins"), ("row_del", "del")] {
                if let Some(m) = r.attrs.get(k).and_then(|m| m.as_object()).cloned() {
                    pr.push_str(&format!("<w:{t} {}/>", self.who(&m)));
                }
            }
            if !pr.is_empty() {
                self.out.push_str(&format!("<w:trPr>{pr}</w:trPr>"));
            }
            let mut col = 0;
            let cont = |s: &mut Self, col: &mut i64, span: &mut BTreeMap<i64, (i64, i64)>| {
                while let Some((left, cs)) = span.get(col).copied() {
                    if left == 0 {
                        break;
                    }
                    s.out.push_str(&format!("<w:tc><w:tcPr><w:tcW w:w=\"{}\" w:type=\"dxa\"/><w:gridSpan w:val=\"{cs}\"/><w:vMerge/></w:tcPr><w:p/></w:tc>", w * cs));
                    span.insert(*col, (left - 1, cs));
                    *col += cs;
                }
            };
            for c in &r.content {
                cont(self, &mut col, &mut span);
                let (cs, rs) = (c.attr_i("colspan", 1).max(1), c.attr_i("rowspan", 1).max(1));
                self.out.push_str(&format!("<w:tc><w:tcPr><w:tcW w:w=\"{}\" w:type=\"dxa\"/>", w * cs));
                if cs > 1 {
                    self.out.push_str(&format!("<w:gridSpan w:val=\"{cs}\"/>"));
                }
                if rs > 1 {
                    self.out.push_str("<w:vMerge w:val=\"restart\"/>");
                }
                self.out.push_str("</w:tcPr>");
                span.insert(col, (rs - 1, cs));
                for b in &c.content {
                    self.block(b, "Tabelle", "");
                }
                if !matches!(c.content.last().map(|b| b.kind.as_str()), Some("paragraph" | "heading")) {
                    self.out.push_str("<w:p/>");
                }
                self.out.push_str("</w:tc>");
                col += cs;
            }
            cont(self, &mut col, &mut span);
            self.out.push_str("</w:tr>");
        }
        self.out.push_str("</w:tbl>");
    }
}

fn field_open(code: &str) -> String {
    format!("<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> {} </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r>", esc(code))
}
/// Beleg als Feld, wie es das Zotero-Zusatzprogramm in Word anlegt. Die Angaben zur Quelle liegen im Feld selbst.
fn zotero_field(n: &Node, t: &[Node], b: &Book, id: i64, shown: &str) -> String {
    let plain: String = t.iter().filter_map(|x| x.text.clone()).collect();
    let keys: Vec<&str> = n.attr("keys").split(',').map(|k| k.trim()).filter(|k| !k.is_empty()).collect();
    let items: Vec<Value> = keys.iter().enumerate().filter_map(|(i, k)| {
        let pos = b.sources.values().position(|s| s.get("key").and_then(|x| x.as_str()) == Some(k))?;
        let s = b.sources.values().nth(pos)?;
        let g = |f: &str| s.get(f).and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
        let names = |f: &str| -> Vec<Value> { g(f).split(';').map(|x| x.trim()).filter(|x| !x.is_empty()).map(|x| match x.split_once(',') { Some((a, c)) => json!({"family": a.trim(), "given": c.trim()}), None => json!({"literal": x}) }).collect() };
        let mut d = json!({"id": pos + 1, "type": match g("type").as_str() { "article" => "article-journal", "incollection" => "chapter", "online" => "webpage", "thesis" => "thesis", "misc" => "document", _ => "book" }});
        let title = [g("title"), g("subtitle")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(": ");
        let cont = if g("journal").is_empty() { g("booktitle") } else { g("journal") };
        for (f, v) in [("title", title), ("container-title", cont), ("publisher", g("publisher")), ("publisher-place", g("place")), ("volume", g("volume")), ("issue", g("number")), ("page", g("pages")), ("edition", g("edition")), ("DOI", g("doi")), ("URL", g("url")), ("ISBN", g("isbn"))] {
            if !v.is_empty() {
                d[f] = json!(v);
            }
        }
        for f in ["author", "editor", "translator"] {
            let v = names(f);
            if !v.is_empty() {
                d[f] = json!(v);
            }
        }
        if let Ok(y) = g("year").parse::<i64>() {
            d["issued"] = json!({"date-parts": [[y]]});
        }
        let mut it = json!({"id": pos + 1, "itemData": d});
        if i + 1 == keys.len() && !n.attr("locator").trim().is_empty() {
            it["locator"] = json!(n.attr("locator").trim().trim_start_matches("S.").trim_start_matches("p.").trim());
            it["label"] = json!("page");
        }
        if i == 0 && !n.attr("prefix").trim().is_empty() {
            it["prefix"] = json!(format!("{} ", n.attr("prefix").trim()));
        }
        Some(it)
    }).collect();
    let v = json!({"citationID": format!("as{id}"), "properties": {"formattedCitation": plain, "plainCitation": plain, "noteIndex": 0}, "citationItems": items, "schema": "https://github.com/citation-style-language/schema/raw/master/csl-citation.json"});
    format!("{}{shown}<w:r><w:fldChar w:fldCharType=\"end\"/></w:r>", field_open(&format!("ADDIN ZOTERO_ITEM CSL_CITATION {v}")))
}
pub fn cite_text(n: &Node, b: &Book) -> String {
    let mut v = vec![];
    for k in n.attr("keys").split(',').map(|k| k.trim()).filter(|k| !k.is_empty()) {
        let s = b.sources.values().find(|s| s.get("key").and_then(|x| x.as_str()) == Some(k));
        let g = |f: &str| s.and_then(|s| s.get(f)).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let a = g("author").split(';').next().unwrap_or("").split(',').next().unwrap_or("").trim().to_string();
        v.push(if s.is_some() { format!("{} {}", if a.is_empty() { g("title") } else { a }, g("year")).trim().to_string() } else { format!("@{k}") });
    }
    let l = n.attr("locator");
    format!("({}{}{})", if n.attr("prefix").is_empty() { String::new() } else { format!("{} ", n.attr("prefix")) }, v.join("; "), if l.is_empty() { String::new() } else { format!(", {l}") })
}

pub fn image_size(d: &[u8]) -> Option<(u32, u32)> {
    if d.starts_with(b"\x89PNG") && d.len() > 24 {
        return Some((u32::from_be_bytes(d[16..20].try_into().ok()?), u32::from_be_bytes(d[20..24].try_into().ok()?)));
    }
    if d.starts_with(b"GIF8") && d.len() > 10 {
        return Some((u16::from_le_bytes([d[6], d[7]]) as u32, u16::from_le_bytes([d[8], d[9]]) as u32));
    }
    if d.starts_with(&[0xFF, 0xD8]) {
        let mut i = 2;
        while i + 9 < d.len() {
            if d[i] != 0xFF {
                i += 1;
                continue;
            }
            let m = d[i + 1];
            if (0xC0..=0xCF).contains(&m) && ![0xC4, 0xC8, 0xCC].contains(&m) {
                return Some((u16::from_be_bytes([d[i + 7], d[i + 8]]) as u32, u16::from_be_bytes([d[i + 5], d[i + 6]]) as u32));
            }
            if (0xD0..=0xD9).contains(&m) || m == 0xFF {
                i += 1 + (m != 0xFF) as usize;
                continue;
            }
            i += 2 + u16::from_be_bytes([d[i + 2], d[i + 3]]) as usize;
        }
    }
    None
}

fn surname(a: &str) -> String {
    a.split_whitespace().last().unwrap_or("").to_string()
}

fn styles(o: &Opts, lang: &str) -> String {
    let (font, size, line, rule, ind, jc) = match o.layout.as_str() {
        "normseite" => ("Courier New", 24, 450, "exact", 0, "left"),
        "shunn_classic" => ("Courier New", 24, 480, "auto", 720, "left"),
        "shunn_modern" => ("Times New Roman", 24, 480, "auto", 720, "left"),
        _ => ("Times New Roman", 24, 360, "auto", 340, "left"),
    };
    let l = match lang { "de" => "de-DE", "en" => "en-US", x => x };
    let big = !matches!(o.layout.as_str(), "normseite" | "shunn_classic" | "shunn_modern");
    let mut s = format!(
        "{HEAD}<w:styles {NS}><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"{font}\" w:hAnsi=\"{font}\" w:eastAsia=\"{font}\" w:cs=\"{font}\"/><w:sz w:val=\"{size}\"/><w:szCs w:val=\"{size}\"/><w:lang w:val=\"{l}\"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:widowControl w:val=\"0\"/><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"{line}\" w:lineRule=\"{rule}\"/><w:jc w:val=\"{jc}\"/></w:pPr></w:pPrDefault></w:docDefaults>\
<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:qFormat/><w:pPr><w:ind w:firstLine=\"{ind}\"/></w:pPr></w:style>\
<w:style w:type=\"character\" w:styleId=\"Hyperlink\"><w:name w:val=\"Hyperlink\"/><w:rPr><w:u w:val=\"single\"/></w:rPr></w:style>\
<w:style w:type=\"character\" w:styleId=\"FootnoteReference\"><w:name w:val=\"footnote reference\"/><w:rPr><w:vertAlign w:val=\"superscript\"/></w:rPr></w:style>\
<w:style w:type=\"character\" w:customStyle=\"1\" w:styleId=\"NachrichtName\"><w:name w:val=\"Nachricht Name\"/><w:rPr><w:color w:val=\"666666\"/><w:sz w:val=\"18\"/></w:rPr></w:style>\
<w:style w:type=\"character\" w:styleId=\"EndnoteReference\"><w:name w:val=\"endnote reference\"/><w:rPr><w:vertAlign w:val=\"superscript\"/></w:rPr></w:style>\
<w:style w:type=\"table\" w:styleId=\"TableGrid\"><w:name w:val=\"Table Grid\"/><w:tblPr><w:tblBorders><w:top w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"auto\"/><w:left w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"auto\"/><w:bottom w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"auto\"/><w:right w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"auto\"/><w:insideH w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"auto\"/><w:insideV w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"auto\"/></w:tblBorders></w:tblPr></w:style>"
    );
    for i in 1..=6 {
        let sz = if big { [36, 30, 26, 24, 24, 24][i - 1] } else { 24 };
        s.push_str(&format!("<w:style w:type=\"paragraph\" w:styleId=\"Heading{i}\"><w:name w:val=\"heading {i}\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:qFormat/><w:pPr><w:keepNext/>{}<w:ind w:firstLine=\"0\"/>{}<w:outlineLvl w:val=\"{}\"/></w:pPr><w:rPr>{}<w:sz w:val=\"{sz}\"/></w:rPr></w:style>",
            if big { "<w:spacing w:before=\"360\" w:after=\"180\"/>" } else { "" },
            if o.layout.starts_with("shunn") && i <= 2 { "<w:jc w:val=\"center\"/>" } else { "" },
            i - 1,
            if big || o.layout == "normseite" { "<w:b/>" } else { "" }));
    }
    for (id, name, ppr, rpr) in [
        ("Title", "Title", "<w:ind w:firstLine=\"0\"/><w:jc w:val=\"center\"/>", if big { "<w:b/><w:sz w:val=\"48\"/>" } else { "" }),
        ("Quote", "Quote", "<w:ind w:left=\"567\" w:right=\"567\" w:firstLine=\"0\"/>", ""),
        ("Trenner", "Szenentrenner", "<w:ind w:firstLine=\"0\"/><w:jc w:val=\"center\"/>", ""),
        ("ListParagraph", "List Paragraph", "<w:ind w:left=\"720\" w:firstLine=\"0\"/>", ""),
        ("FootnoteText", "footnote text", "<w:spacing w:line=\"240\" w:lineRule=\"auto\"/><w:ind w:firstLine=\"0\"/>", "<w:sz w:val=\"20\"/>"),
        ("CommentText", "annotation text", "<w:spacing w:line=\"240\" w:lineRule=\"auto\"/><w:ind w:firstLine=\"0\"/>", "<w:sz w:val=\"20\"/>"),
        ("Caption", "caption", "<w:ind w:firstLine=\"0\"/><w:jc w:val=\"center\"/>", "<w:i/>"),
        ("Kasten", "Kasten", "<w:pBdr><w:left w:val=\"single\" w:sz=\"18\" w:space=\"8\" w:color=\"808080\"/></w:pBdr><w:ind w:left=\"340\" w:firstLine=\"0\"/>", ""),
        ("KastenTitel", "Kasten Titel", "<w:pBdr><w:left w:val=\"single\" w:sz=\"18\" w:space=\"8\" w:color=\"808080\"/></w:pBdr><w:ind w:left=\"340\" w:firstLine=\"0\"/>", "<w:b/>"),
        ("Code", "Code", "<w:ind w:firstLine=\"0\"/>", "<w:rFonts w:ascii=\"Courier New\" w:hAnsi=\"Courier New\"/><w:sz w:val=\"20\"/>"),
        ("NachrichtLinks", "Nachricht links", "<w:spacing w:before=\"80\" w:after=\"80\"/><w:ind w:left=\"0\" w:right=\"2268\" w:firstLine=\"0\"/>", ""),
        ("NachrichtRechts", "Nachricht rechts", "<w:spacing w:before=\"80\" w:after=\"80\"/><w:ind w:left=\"2268\" w:right=\"0\" w:firstLine=\"0\"/><w:jc w:val=\"right\"/>", ""),
        ("Vers", "Vers", "<w:ind w:left=\"567\" w:firstLine=\"0\"/>", ""),
        ("Tabelle", "Tabelleninhalt", "<w:spacing w:line=\"240\" w:lineRule=\"auto\"/><w:ind w:firstLine=\"0\"/>", ""),
        ("Kopf", "Kopfdaten", "<w:spacing w:line=\"240\" w:lineRule=\"auto\"/><w:ind w:firstLine=\"0\"/>", ""),
        ("SPscene", "SP Szene", "<w:ind w:firstLine=\"0\"/>", "<w:b/><w:caps/>"),
        ("SPaction", "SP Handlung", "<w:ind w:firstLine=\"0\"/>", ""),
        ("SPcharacter", "SP Figur", "<w:ind w:left=\"3168\" w:firstLine=\"0\"/>", "<w:caps/>"),
        ("SPdialogue", "SP Dialog", "<w:ind w:left=\"1440\" w:right=\"1440\" w:firstLine=\"0\"/>", ""),
        ("SPparen", "SP Klammer", "<w:ind w:left=\"2304\" w:right=\"2016\" w:firstLine=\"0\"/>", ""),
        ("SPtransition", "SP Übergang", "<w:ind w:firstLine=\"0\"/><w:jc w:val=\"right\"/>", "<w:caps/>"),
    ] {
        s.push_str(&format!("<w:style w:type=\"paragraph\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/><w:basedOn w:val=\"Normal\"/><w:pPr>{ppr}</w:pPr>{}</w:style>", if rpr.is_empty() { String::new() } else { format!("<w:rPr>{rpr}</w:rPr>") }));
    }
    s + "</w:styles>"
}

pub fn write(book: &Book, opt: &Opts) -> Result<Vec<u8>> {
    book.require_images()?;
    let mut w = W { book, opt, out: String::new(), next: 1000, rels: vec![], foot: vec![], end: vec![], media: BTreeMap::new(), comments: vec![], comment_ids: BTreeMap::new(), nums: vec![], cites: suite_cite::format(book, &book.cite_style, book.csl.as_deref()).unwrap_or_default(), cited: false, in_note: false };
    let shunn = opt.layout.starts_with("shunn");
    let norm = opt.layout == "normseite";
    let words = book.words();
    let round = if words < 1000 { words.div_ceil(100) * 100 } else { ((words + 500) / 1000) * 1000 };
    let hd = "<w:bookmarkStart w:id=\"900\" w:name=\"_sep_titel\"/>";
    let k = |s: &str| format!("<w:p><w:pPr><w:pStyle w:val=\"Kopf\"/></w:pPr>{hd}<w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>", esc(s));
    // Titelseite
    if shunn {
        let mut first = true;
        for l in std::iter::once(book.author.as_str()).chain(book.contact.lines()) {
            if first {
                w.out.push_str(&format!("<w:p><w:pPr><w:pStyle w:val=\"Kopf\"/><w:tabs><w:tab w:val=\"right\" w:pos=\"9360\"/></w:tabs></w:pPr>{hd}<w:r><w:t xml:space=\"preserve\">{}</w:t></w:r><w:r><w:tab/><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>", esc(l),
                    esc(&if book.lang.starts_with("de") { format!("ca. {round} Wörter") } else { format!("about {} words", thousands(round)) })));
                first = false;
            } else {
                w.out.push_str(&k(l));
            }
        }
        w.out.push_str(&"<w:p/>".repeat(8));
        w.out.push_str(&format!("<w:p><w:pPr><w:pStyle w:val=\"Title\"/></w:pPr>{hd}<w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>", esc(&book.title)));
        w.out.push_str(&format!("<w:p><w:pPr><w:pStyle w:val=\"Trenner\"/></w:pPr>{hd}<w:r><w:t xml:space=\"preserve\">{} {}</w:t></w:r></w:p>", if book.lang.starts_with("de") { "von" } else { "by" }, esc(&book.author)));
    } else if !norm {
        w.out.push_str(&format!("<w:p><w:pPr><w:pStyle w:val=\"Title\"/></w:pPr>{hd}<w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>", esc(&book.title)));
        if !book.author.is_empty() {
            w.out.push_str(&format!("<w:p><w:pPr><w:pStyle w:val=\"Trenner\"/></w:pPr>{hd}<w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>", esc(&book.author)));
        }
    }
    let mut manifest = vec![];
    let mut prev_scene = false;
    let mut first_unit = true;
    for u in &book.units {
        let is_scene = u.kind == "scene";
        if !is_scene && opt.chapter_titles {
            let lvl = if u.kind == "part" { 1 } else { (u.depth + 1).clamp(1, 3) };
            let t = if shunn && !u.title.is_empty() { u.title.clone() } else { u.title.clone() };
            let br = if first_unit && norm { "" } else { "<w:pageBreakBefore/>" };
            let (a, b) = if opt.anchors {
                let i = w.id();
                (format!("<w:bookmarkStart w:id=\"{i}\" w:name=\"_ttl_{}\"/>", u.id), format!("<w:bookmarkEnd w:id=\"{i}\"/>"))
            } else {
                Default::default()
            };
            w.out.push_str(&format!("<w:p><w:pPr><w:pStyle w:val=\"Heading{lvl}\"/>{br}</w:pPr>{a}<w:r><w:t xml:space=\"preserve\">{}</w:t></w:r>{b}</w:p>", esc(&t)));
            prev_scene = false;
        }
        let empty = u.node.content.iter().all(|b| b.is_textblock() && b.content.is_empty());
        if is_scene && prev_scene && !opt.scene_sep.is_empty() {
            let t = if shunn { "#".into() } else { esc(&opt.scene_sep) };
            let i = w.id();
            w.out.push_str(&format!("<w:p><w:pPr><w:pStyle w:val=\"Trenner\"/></w:pPr><w:bookmarkStart w:id=\"{i}\" w:name=\"_sep_{}\"/><w:r><w:t xml:space=\"preserve\">{t}</w:t></w:r><w:bookmarkEnd w:id=\"{i}\"/></w:p>", u.id));
        }
        if !empty || is_scene {
            let i = w.id();
            if opt.anchors {
                w.out.push_str(&format!("<w:bookmarkStart w:id=\"{i}\" w:name=\"_scn_{}\"/>", u.id));
            }
            for b in &u.node.content {
                w.block(b, "", "");
            }
            if u.node.content.is_empty() {
                w.out.push_str("<w:p/>");
            }
            if opt.anchors {
                w.out.push_str(&format!("<w:bookmarkEnd w:id=\"{i}\"/>"));
            }
            manifest.push(json!({"id": u.id, "title": u.title, "blocks": u.node.content.iter().map(block_hash).collect::<Vec<_>>()}));
            prev_scene = true;
        }
        first_unit = false;
    }

    // Literaturverzeichnis. In der Fassung mit Rückweg bleibt es weg: Änderungen darin könnten nicht zurückkommen.
    if w.cited && !w.cites.entries.is_empty() {
        let t = if book.lang.starts_with("de") { "Literatur" } else { "Bibliography" };
        w.out.push_str(&format!("<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/><w:pageBreakBefore/></w:pPr><w:r><w:t>{t}</w:t></w:r></w:p>"));
        let l = std::mem::take(&mut w.cites.entries);
        let end = l.len() - 1;
        for (i, (_, t)) in l.iter().enumerate() {
            let x = w.inline(t);
            let (a, b) = if opt.zotero { (if i == 0 { field_open("ADDIN ZOTERO_BIBL {\"uncited\":[],\"omitted\":[],\"custom\":[]} CSL_BIBLIOGRAPHY") } else { String::new() }, if i == end { "<w:r><w:fldChar w:fldCharType=\"end\"/></w:r>" } else { "" }) } else { Default::default() };
            w.out.push_str(&format!("<w:p><w:pPr><w:spacing w:after=\"120\"/><w:ind w:left=\"567\" w:firstLine=\"0\" w:hanging=\"567\"/><w:jc w:val=\"left\"/></w:pPr>{a}{x}{b}</w:p>"));
        }
    }

    let (pw, ph) = if shunn && !book.lang.starts_with("de") { (12240, 15840) } else { (11906, 16838) };
    let mar = match opt.layout.as_str() {
        // 60 Anschläge × 7,2 pt = 432 pt = 8640 Twips; 30 Zeilen × 22,5 pt = 675 pt = 13500 Twips
        "normseite" => format!("w:top=\"1701\" w:bottom=\"{}\" w:left=\"1500\" w:right=\"{}\"", 16838 - 1701 - 13500 - 20, 11906 - 1500 - 8640 - 20),
        _ => "w:top=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:right=\"1440\"".into(),
    };
    let doc = format!(
        "{HEAD}<w:document {NS}><w:body>{}<w:sectPr><w:headerReference w:type=\"default\" r:id=\"rId10\"/><w:headerReference w:type=\"first\" r:id=\"rId11\"/><w:pgSz w:w=\"{pw}\" w:h=\"{ph}\"/><w:pgMar {mar} w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/>{}</w:sectPr></w:body></w:document>",
        w.out,
        if norm { "" } else { "<w:titlePg/>" }
    );
    let page = "<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> PAGE </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>1</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r>";
    let htxt = if shunn { format!("{} / {} / ", surname(&book.author).to_uppercase(), keyword(&book.title).to_uppercase()) } else { format!("{} / {} / ", surname(&book.author), book.title) };
    let header = |full: bool| format!("{HEAD}<w:hdr {NS}><w:p><w:pPr><w:spacing w:line=\"240\" w:lineRule=\"auto\"/><w:ind w:firstLine=\"0\"/><w:jc w:val=\"right\"/></w:pPr>{}</w:p></w:hdr>", if full { format!("<w:r><w:t xml:space=\"preserve\">{}</w:t></w:r>{page}", esc(&htxt)) } else { String::new() });
    let notes = |tag: &str, v: &[String]| {
        format!("{HEAD}<w:{tag}s {NS}><w:{tag} w:type=\"separator\" w:id=\"-1\"><w:p><w:r><w:separator/></w:r></w:p></w:{tag}><w:{tag} w:type=\"continuationSeparator\" w:id=\"0\"><w:p><w:r><w:continuationSeparator/></w:r></w:p></w:{tag}>{}</w:{tag}s>", v.concat())
    };
    // Kommentare
    let mut com = format!("{HEAD}<w:comments {NS}>");
    let mut comx = format!("{HEAD}<w15:commentsEx {NS}>");
    let list = w.comments.clone();
    let para = |i: i64| format!("{:08X}", 0x1000_0000 + i);
    for (i, key, v) in &list {
        let g = |f: &str| v.get(f).and_then(|x| x.as_str()).unwrap_or("");
        let ini: String = g("author").split_whitespace().filter_map(|x| x.chars().next()).collect();
        let ls: Vec<&str> = g("text").split('\n').collect();
        com.push_str(&format!("<w:comment w:id=\"{i}\" w:author=\"{}\" w:date=\"{}\" w:initials=\"{}\">", esc(if g("author").is_empty() { "Autor" } else { g("author") }), esc(if g("date").is_empty() { "2000-01-01T00:00:00Z" } else { g("date") }), esc(&ini)));
        for (n, l) in ls.iter().enumerate() {
            let id = if n + 1 == ls.len() { format!(" w14:paraId=\"{}\"", para(*i)) } else { String::new() };
            com.push_str(&format!("<w:p{id}><w:pPr><w:pStyle w:val=\"CommentText\"/></w:pPr><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>", esc(l)));
        }
        com.push_str("</w:comment>");
        let parent = v.get("parent").and_then(|p| p.as_str()).and_then(|p| list.iter().find(|x| x.1 == p)).map(|p| format!(" w15:paraIdParent=\"{}\"", para(p.0))).unwrap_or_default();
        comx.push_str(&format!("<w15:commentEx w15:paraId=\"{}\"{parent} w15:done=\"{}\"/>", para(*i), (v.get("resolved") == Some(&json!(true))) as u8));
        let _ = key;
    }
    com.push_str("</w:comments>");
    comx.push_str("</w15:commentsEx>");
    // Listen
    let mut num = format!("{HEAD}<w:numbering {NS}>");
    for (a, ord) in [(0, false), (1, true)] {
        num.push_str(&format!("<w:abstractNum w:abstractNumId=\"{a}\"><w:multiLevelType w:val=\"hybridMultilevel\"/>"));
        for l in 0..9 {
            let (f, t) = if ord { (["decimal", "lowerLetter", "lowerRoman"][l % 3], format!("%{}.", l + 1)) } else { ("bullet", ["•", "–", "▪"][l % 3].to_string()) };
            num.push_str(&format!("<w:lvl w:ilvl=\"{l}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{f}\"/><w:lvlText w:val=\"{t}\"/><w:lvlJc w:val=\"left\"/><w:pPr><w:ind w:left=\"{}\" w:hanging=\"360\"/></w:pPr></w:lvl>", 720 * (l + 1)));
        }
        num.push_str("</w:abstractNum>");
    }
    for (i, ord) in w.nums.iter().enumerate() {
        num.push_str(&format!("<w:num w:numId=\"{}\"><w:abstractNumId w:val=\"{}\"/>{}</w:num>", i + 1, *ord as u8, if *ord { "<w:lvlOverride w:ilvl=\"0\"><w:startOverride w:val=\"1\"/></w:lvlOverride>" } else { "" }));
    }
    num.push_str("</w:numbering>");

    const T: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/";
    let mut rels = format!("{HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">");
    for (id, k, t) in [("rId1", "styles", "styles.xml"), ("rId2", "settings", "settings.xml"), ("rId3", "footnotes", "footnotes.xml"), ("rId4", "endnotes", "endnotes.xml"), ("rId5", "comments", "comments.xml"), ("rId6", "numbering", "numbering.xml"), ("rId10", "header", "header1.xml"), ("rId11", "header", "header2.xml")] {
        rels.push_str(&format!("<Relationship Id=\"{id}\" Type=\"{T}{k}\" Target=\"{t}\"/>"));
    }
    rels.push_str("<Relationship Id=\"rId7\" Type=\"http://schemas.microsoft.com/office/2011/relationships/commentsExtended\" Target=\"commentsExtended.xml\"/>");
    if opt.anchors {
        rels.push_str(&format!("<Relationship Id=\"rId8\" Type=\"{T}customXml\" Target=\"../customXml/item1.xml\"/>"));
    }
    for (id, k, t, ext) in &w.rels {
        rels.push_str(&format!("<Relationship Id=\"{id}\" Type=\"{T}{k}\" Target=\"{}\"{}/>", esc(t), if *ext { " TargetMode=\"External\"" } else { "" }));
    }
    rels.push_str("</Relationships>");
    let ct = |p: &str, t: &str| format!("<Override PartName=\"/{p}\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.{t}+xml\"/>");
    let types = format!("{HEAD}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"png\" ContentType=\"image/png\"/><Default Extension=\"jpeg\" ContentType=\"image/jpeg\"/><Default Extension=\"gif\" ContentType=\"image/gif\"/>{}{}{}{}{}{}{}{}{}<Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/>{}</Types>",
        ct("word/document.xml", "document.main"), ct("word/styles.xml", "styles"), ct("word/settings.xml", "settings"), ct("word/footnotes.xml", "footnotes"), ct("word/endnotes.xml", "endnotes"), ct("word/comments.xml", "comments"), ct("word/numbering.xml", "numbering"), ct("word/header1.xml", "header"), ct("word/header2.xml", "header"),
        format!("<Override PartName=\"/word/commentsExtended.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.commentsExtended+xml\"/>{}", if opt.anchors { "<Override PartName=\"/customXml/itemProps1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.customXmlProperties+xml\"/>" } else { "" }));
    let settings = format!("{HEAD}<w:settings {NS}>{}<w:autoHyphenation w:val=\"false\"/><w:footnotePr><w:footnote w:id=\"-1\"/><w:footnote w:id=\"0\"/></w:footnotePr><w:endnotePr><w:endnote w:id=\"-1\"/><w:endnote w:id=\"0\"/></w:endnotePr><w:compat><w:compatSetting w:name=\"compatibilityMode\" w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"15\"/></w:compat></w:settings>", if opt.track { "<w:trackRevisions/>" } else { "" });
    let core = format!("{HEAD}<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>{}</dc:title><dc:creator>{}</dc:creator><dc:language>{}</dc:language></cp:coreProperties>", esc(&book.title), esc(&book.author), esc(&book.lang));

    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let o = zip::write::SimpleFileOptions::default();
    let mut put = |n: &str, d: &[u8]| -> Result<()> {
        z.start_file(n, o)?;
        z.write_all(d)?;
        Ok(())
    };
    put("[Content_Types].xml", types.as_bytes())?;
    put("_rels/.rels", format!("{HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{T}officeDocument\" Target=\"word/document.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/></Relationships>").as_bytes())?;
    put("docProps/core.xml", core.as_bytes())?;
    put("word/document.xml", doc.as_bytes())?;
    put("word/_rels/document.xml.rels", rels.as_bytes())?;
    put("word/styles.xml", styles(opt, &book.lang).as_bytes())?;
    put("word/settings.xml", settings.as_bytes())?;
    put("word/footnotes.xml", notes("footnote", &w.foot).as_bytes())?;
    put("word/endnotes.xml", notes("endnote", &w.end).as_bytes())?;
    put("word/comments.xml", com.as_bytes())?;
    put("word/commentsExtended.xml", comx.as_bytes())?;
    put("word/numbering.xml", num.as_bytes())?;
    put("word/header1.xml", header(true).as_bytes())?;
    put("word/header2.xml", header(false).as_bytes())?;
    if opt.anchors {
        let m = json!({"export": opt.export_id, "scenes": manifest, "comments": w.comment_ids});
        put("customXml/item1.xml", format!("{HEAD}<manifest xmlns=\"urn:autoren-suite:manifest:1\">{}</manifest>", esc(&m.to_string())).as_bytes())?;
        put("customXml/itemProps1.xml", format!("{HEAD}<ds:datastoreItem ds:itemID=\"{{6B1C1F0E-5D0B-4B51-9C6E-0A5E5C1D2A11}}\" xmlns:ds=\"http://schemas.openxmlformats.org/officeDocument/2006/customXml\"><ds:schemaRefs><ds:schemaRef ds:uri=\"urn:autoren-suite:manifest:1\"/></ds:schemaRefs></ds:datastoreItem>").as_bytes())?;
        put("customXml/_rels/item1.xml.rels", format!("{HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{T}customXmlProps\" Target=\"itemProps1.xml\"/></Relationships>").as_bytes())?;
    }
    for (f, sha) in &w.media {
        put(&format!("word/{f}"), &book.media[sha].1)?;
    }
    Ok(z.finish()?.into_inner())
}

fn thousands(n: usize) -> String {
    let s = n.to_string();
    let mut o = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            o.push(',');
        }
        o.push(c);
    }
    o
}
fn keyword(t: &str) -> String {
    let stop = ["the", "a", "an", "of", "der", "die", "das", "ein", "eine", "und", "and"];
    t.split_whitespace().filter(|w| !stop.contains(&w.to_lowercase().as_str())).max_by_key(|w| w.chars().count()).unwrap_or(t).to_string()
}
