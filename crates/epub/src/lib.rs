//! EPUB 3 mit EPUB Accessibility 1.1 und WCAG 2.1 AA als Ziel (BFSG).
pub mod themes;
use sha2::{Digest, Sha256};
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use suite_core::book::Book;
use suite_core::markdown::parse_inline;
use suite_core::Node;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Opts {
    /// generisch, kindle, apple, kobo, tolino
    pub store: String,
    /// klassik, modern, schlicht
    pub theme: String,
    pub cover: String,
    pub cover_alt: String,
    pub scene_sep: String,
    pub chapter_number: String,
    pub drop_cap: bool,
    pub toc_page: bool,
    /// Seitenzahlen der Druckausgabe je Einheit
    pub page_list: BTreeMap<String, u32>,
    pub print_isbn: String,
    pub isbn: String,
    pub identifier: String,
    /// Schmuckbild am Kapitelanfang (Medien-Kennung oder „karte“) und zwischen Szenen
    pub chapter_image: String,
    pub sep_image: String,
    /// Bilderbuch mit festen Seiten: Breite und Höhe in Bildpunkten, 0 = fließender Text
    pub fixed: (u32, u32),
    #[serde(skip)]
    pub fonts: Vec<(String, String, bool, Vec<u8>)>,
}
impl Default for Opts {
    fn default() -> Self {
        Opts { store: "generisch".into(), theme: "klassik".into(), cover: String::new(), cover_alt: String::new(), scene_sep: "* * *".into(), chapter_number: "keine".into(), drop_cap: false, toc_page: false, page_list: BTreeMap::new(), print_isbn: String::new(), isbn: String::new(), identifier: String::new(), chapter_image: String::new(), sep_image: String::new(), fixed: (0, 0), fonts: vec![] }
    }
}
#[derive(Debug, Default, Serialize, Clone)]
pub struct Report {
    pub checks: Vec<(String, String)>,
}
impl Report {
    fn add(&mut self, l: &str, t: impl Into<String>) {
        let x = (l.to_string(), t.into());
        if !self.checks.contains(&x) {
            self.checks.push(x);
        }
    }
    pub fn errors(&self) -> usize {
        self.checks.iter().filter(|c| c.0 == "fehler").count()
    }
}

pub fn rtl(lang: &str) -> bool {
    matches!(lang.split('-').next().unwrap_or(""), "ar" | "he" | "fa" | "ur" | "yi" | "ps" | "ckb" | "sd" | "ug")
}
fn e(s: &str) -> String {
    s.chars()
        .filter(|c| *c as u32 >= 0x20 || matches!(c, '\n' | '\t'))
        .map(|c| match c {
            '&' => "&amp;".into(),
            '<' => "&lt;".into(),
            '>' => "&gt;".into(),
            '"' => "&quot;".into(),
            c => c.to_string(),
        })
        .collect()
}

struct G<'a> {
    b: &'a Book,
    o: &'a Opts,
    notes: Vec<(usize, String)>,
    note_no: usize,
    cur: usize,
    where_is: BTreeMap<String, usize>,
    index: Vec<(String, String, String, String, bool, String)>,
    ix: usize,
    cites: suite_cite::Cited,
    in_note: bool,
    cited: bool,
    r: Report,
    de: bool,
    base: i64,
}
fn file(i: usize) -> String {
    format!("t{i:03}.xhtml")
}

/// Ältere Lesegeräte brechen bei Kapiteldateien über 300 KB ab, viele werden schon darunter zäh.
const FILE_SOFT: usize = 170_000;
const FILE_HARD: usize = 235_000;
/// Grenzen der Händler: Name, Dateigröße in MB, Bildpunkte je Bild in Millionen, Mindestmaße des Umschlags (Höhe, Breite). Stand Dezember 2026.
fn shop(store: &str) -> Option<(&'static str, u64, f64, (u32, u32))> {
    Some(match store {
        "kindle" => ("Amazon KDP", 650, 0.0, (1000, 625)),
        "tolino" => ("tolino media", 100, 4.0, (1000, 625)),
        "kobo" => ("Kobo", 100, 0.0, (1000, 625)),
        "apple" => ("Apple Books", 2000, 5.6, (1400, 1400)),
        "generisch" => ("tolino media", 100, 4.0, (1000, 625)),
        _ => return None,
    })
}
/// Größe, Bilder und Umschlag gegen die Vorgaben der Händler halten.
fn shop_check(b: &Book, o: &Opts, size: usize, used: &[&String], r: &mut Report) {
    let Some((name, max, mp, (ch, cw))) = shop(&o.store) else { return };
    let mb = size as f64 / 1e6;
    if mb > max as f64 {
        r.add("fehler", format!("Die Datei hat {mb:.0} MB, {name} nimmt höchstens {max} MB."));
    }
    let mut big = 0;
    for k in used {
        let Some((_, d)) = b.media.get(*k) else { continue };
        let Some((w, h)) = suite_core::media_size(d) else { continue };
        if **k == o.cover {
            if h < ch || w < cw {
                r.add("fehler", format!("Das Titelbild hat {w} × {h} Bildpunkte. {name} verlangt mindestens {cw} × {ch}."));
            } else if h < 2500 {
                r.add("warnung", format!("Das Titelbild hat {w} × {h} Bildpunkte. Empfohlen sind 1600 × 2560."));
            }
        }
        if mp > 0.0 && w as f64 * h as f64 > mp * 1e6 {
            big += 1;
        }
    }
    if big > 0 {
        r.add("warnung", format!("Bilder mit mehr als {mp} Millionen Bildpunkten: {big}. {name} kann das E-Book deshalb ablehnen."));
    }
    if matches!(o.store.as_str(), "kindle" | "generisch") {
        // Amazon rundet auf ganze KB auf und zieht mindestens einen Cent ab
        let fee = ((size as f64 / 1024.0).ceil() / 1024.0 * 0.12 * 100.0).round().max(1.0) / 100.0;
        r.add(if fee > 0.6 { "warnung" } else { "ok" }, format!("Amazon zieht bei 70 % Tantieme rund {} € Übertragungskosten je Verkauf ab (0,12 € je MB).", format!("{fee:.2}").replace('.', ",")));
    }
}

/// Kauflinks: `{shop}` oder shop-spezifische Adressen je Händler.
pub fn store_link(href: &str, store: &str, sources: &Value) -> Option<String> {
    if let Some(id) = href.strip_prefix("buch:") {
        let l = sources.get(id)?.get("links")?;
        return l.get(store).or(l.get("generisch")).and_then(|x| x.as_str()).filter(|x| !x.is_empty()).map(String::from);
    }
    Some(href.to_string())
}
fn foreign_store(href: &str, store: &str) -> bool {
    let h = href.to_lowercase();
    let hosts: [(&str, &[&str]); 4] = [("kindle", &["amazon.", "amzn."]), ("apple", &["books.apple.", "itunes.apple."]), ("kobo", &["kobo.com"]), ("tolino", &["thalia.", "hugendubel.", "weltbild."])];
    hosts.iter().any(|(s, v)| *s != store && store != "generisch" && v.iter().any(|x| h.contains(x)))
        || store == "generisch" && hosts.iter().any(|(_, v)| v.iter().any(|x| h.contains(x)))
}

impl G<'_> {
    fn inline(&mut self, v: &[Node]) -> String {
        let mut s = String::new();
        for n in v {
            if n.has_mark("del") {
                continue;
            }
            let mut t = match n.kind.as_str() {
                "text" => e(n.text.as_deref().unwrap_or("")),
                "hard_break" => "<br/>".into(),
                "footnote" => {
                    self.note_no += 1;
                    let k = self.note_no;
                    let was = std::mem::replace(&mut self.in_note, true);
                    let c = self.inline(&parse_inline(n.attr("text")));
                    self.in_note = was;
                    self.notes.push((k, c));
                    format!("<a class=\"fn\" epub:type=\"noteref\" role=\"doc-noteref\" id=\"r{k}\" href=\"#n{k}\">{k}</a>")
                }
                "citation" => match self.cites.take(n) {
                    Some(mut t) => {
                        t.iter_mut().for_each(|x| x.marks.retain(|m| m.kind != "link"));
                        self.cited = true;
                        let c = self.inline(&t);
                        let key = n.attr("keys").split(',').map(|k| k.trim()).find(|k| self.cites.entries.iter().any(|e| e.0 == *k)).map(slug);
                        let c = match key {
                            Some(k) => format!("<a href=\"literatur.xhtml#q-{k}\" role=\"doc-biblioref\">{c}</a>"),
                            None => c,
                        };
                        if self.cites.note && !self.in_note {
                            self.note_no += 1;
                            let k = self.note_no;
                            self.notes.push((k, c));
                            format!("<a class=\"fn\" epub:type=\"noteref\" role=\"doc-noteref\" id=\"r{k}\" href=\"#n{k}\">{k}</a>")
                        } else {
                            c
                        }
                    }
                    None => {
                        self.r.add("warnung", format!("Quelle fehlt im Verzeichnis: {}", n.attr("keys")));
                        e(&format!("[{}?]", n.attr("keys")))
                    }
                },
                "xref" => {
                    let l = e(if n.attr("text").is_empty() { if self.de { "siehe dort" } else { "see there" } } else { n.attr("text") });
                    match self.where_is.get(n.attr("target")) {
                        Some(i) => format!("<a href=\"{}#u-{}\">{l}</a>", file(*i), e(n.attr("target"))),
                        None => l,
                    }
                }
                "index_mark" => {
                    self.ix += 1;
                    let id = format!("x{}", self.ix);
                    self.index.push((n.attr("term").into(), n.attr("sub").into(), format!("{}#{id}", file(self.cur)), n.attr("see").into(), n.attr_b("main"), if n.attr("register").is_empty() { "sach".into() } else { n.attr("register").into() }));
                    format!("<span id=\"{id}\"></span>")
                }
                _ => continue,
            };
            for m in n.marks.iter().rev() {
                t = match m.kind.as_str() {
                    "strong" => format!("<strong>{t}</strong>"),
                    "em" => format!("<em>{t}</em>"),
                    "underline" => format!("<span class=\"u\">{t}</span>"),
                    "strike" => format!("<s>{t}</s>"),
                    "sup" => format!("<sup>{t}</sup>"),
                    "sub" => format!("<sub>{t}</sub>"),
                    "smallcaps" => format!("<span class=\"sc\">{t}</span>"),
                    "code" => format!("<code>{t}</code>"),
                    "lang" => format!("<span xml:lang=\"{0}\" lang=\"{0}\"{1}>{t}</span>", e(m.attr("lang")), if rtl(m.attr("lang")) { " dir=\"rtl\"" } else if rtl(&self.b.lang) { " dir=\"ltr\"" } else { "" }),
                    "link" => match store_link(m.attr("href"), &self.o.store, &Value::Null) {
                        Some(h) => {
                            if foreign_store(&h, &self.o.store) {
                                self.r.add("warnung", format!("Link zu einem anderen Händler, das führt oft zur Ablehnung: {h}"));
                            }
                            format!("<a href=\"{}\">{t}</a>", e(&h))
                        }
                        None => t,
                    },
                    _ => t,
                };
            }
            s.push_str(&t);
        }
        s
    }
    fn blocks(&mut self, v: &[Node], first: bool) -> String {
        let mut s = String::new();
        let mut flush = first;
        for n in v {
            s.push_str(&self.block(n, flush));
            flush = matches!(n.kind.as_str(), "heading" | "scene_break");
        }
        s
    }
    fn block(&mut self, n: &Node, first: bool) -> String {
        let al = match n.attr("align") {
            "center" => " ac",
            "right" => " ar",
            _ => "",
        };
        match n.kind.as_str() {
            "paragraph" => {
                if n.content.is_empty() {
                    return "<p class=\"leer\">\u{A0}</p>\n".into();
                }
                format!("<p class=\"{}{al}\">{}</p>\n", if first { "f" } else { "p" }, self.inline(&n.content))
            }
            "heading" => {
                let l = (n.attr_i("level", 2).max(1) - 1 + self.base + 1).clamp(2, 6);
                format!("<h{l}>{}</h{l}>\n", self.inline(&n.content))
            }
            "verse" => format!("<p class=\"vers\">{}</p>\n", self.inline(&n.content)),
            "message" => format!("<p class=\"msg {}\">{}{}</p>\n", if n.attr("side") == "r" { "mr" } else { "ml" }, if n.attr("name").is_empty() { String::new() } else { format!("<span class=\"mn\">{}:</span><br/>", e(n.attr("name"))) }, self.inline(&n.content)),
            "code_block" => format!("<pre><code>{}</code></pre>\n", e(&n.plain())),
            "scene_break" => self.sep(),
            "page_break" => "<div class=\"umbruch\"></div>\n".into(),
            "blockquote" => format!("<blockquote>\n{}</blockquote>\n", self.blocks(&n.content, true)),
            "callout" => {
                let t = n.attr("title");
                format!("<aside class=\"kasten{}\"{}>\n{}{}</aside>\n", if ["tipp", "achtung", "beispiel", "uebung", "fazit"].contains(&n.attr("art")) { format!(" k-{}", n.attr("art")) } else { String::new() }, if t.is_empty() { String::new() } else { format!(" aria-label=\"{}\"", e(t)) }, if t.is_empty() { String::new() } else { format!("<p class=\"kt\"><strong>{}</strong></p>\n", e(t)) }, self.blocks(&n.content, true))
            }
            "bullet_list" | "ordered_list" => {
                let ord = n.kind == "ordered_list";
                let st = n.attr_i("start", 1);
                let mut s = if ord { if st != 1 { format!("<ol start=\"{st}\">\n") } else { "<ol>\n".into() } } else { "<ul>\n".to_string() };
                for it in &n.content {
                    let inner = if it.content.len() == 1 && it.content[0].is_textblock() { self.inline(&it.content[0].content) } else { self.blocks(&it.content, true) };
                    s.push_str(&format!("<li>{inner}</li>\n"));
                }
                s + if ord { "</ol>\n" } else { "</ul>\n" }
            }
            "table" => {
                let par = n.attr_b("parallel");
                let mut s = String::from(if par { "<table class=\"par\" role=\"presentation\">\n" } else { "<table>\n" });
                let head = !par && n.content.first().is_some_and(|r| r.content.iter().all(|c| c.kind == "table_header"));
                if !head && !par {
                    self.r.add("warnung", "Eine Tabelle hat keine Kopfzeile. Screenreader brauchen sie.");
                }
                for (i, r) in n.content.iter().enumerate() {
                    if head && i == 0 {
                        s.push_str("<thead>\n");
                    } else if i == head as usize {
                        s.push_str("<tbody>\n");
                    }
                    s.push_str("<tr>");
                    for c in &r.content {
                        let t = if c.kind == "table_header" && !par { "th" } else { "td" };
                        let mut a = String::new();
                        if t == "th" {
                            a.push_str(if i == 0 { " scope=\"col\"" } else { " scope=\"row\"" });
                        }
                        for k in ["colspan", "rowspan"] {
                            let v = c.attr_i(k, 1);
                            if v > 1 {
                                a.push_str(&format!(" {k}=\"{v}\""));
                            }
                        }
                        let inner = if c.content.len() == 1 && c.content[0].is_textblock() { self.inline(&c.content[0].content) } else { self.blocks(&c.content, true) };
                        s.push_str(&format!("<{t}{a}>{inner}</{t}>"));
                    }
                    s.push_str("</tr>\n");
                    if head && i == 0 {
                        s.push_str("</thead>\n");
                    }
                }
                if n.content.len() > head as usize {
                    s.push_str("</tbody>\n");
                }
                s + "</table>\n"
            }
            "image" => {
                let Some((mime, _)) = self.b.media.get(n.attr("src")) else {
                    self.r.add("fehler", "Ein Bild fehlt im Projekt.");
                    return String::new();
                };
                let deco = n.attr_b("decorative");
                let alt = n.attr("alt").trim().to_string();
                if !deco {
                    let low = alt.to_lowercase();
                    if alt.is_empty() {
                        self.r.add("fehler", "Ein Bild hat keinen Alternativtext. Beschreibung ergänzen oder als dekorativ markieren.");
                    } else if low.ends_with(".png") || low.ends_with(".jpg") || low.ends_with(".jpeg") || low.trim_end_matches(|c: char| c.is_ascii_digit() || " _-".contains(c)).len() < 5 && ["bild", "img", "foto", "image", "pic"].iter().any(|x| low.starts_with(x)) {
                        self.r.add("warnung", format!("Alternativtext wirkt wie ein Platzhalter: „{alt}“"));
                    }
                }
                let text = if n.attr_b("full") && !n.attr("overlay").trim().is_empty() { format!("<p class=\"bt\">{}</p>\n", n.attr("overlay").split('\n').map(|x| self.inline(&parse_inline(x))).collect::<Vec<_>>().join("<br/>")) } else { String::new() };
                let img = format!("<img src=\"bilder/{}.{}\" alt=\"{}\"{} style=\"width:{}%\"/>", e(n.attr("src")), ext(mime), if deco { String::new() } else { e(&alt) }, if deco { " role=\"presentation\"" } else { "" }, n.attr_i("width", 100).clamp(5, 100));
                if n.attr("caption").is_empty() {
                    format!("<div class=\"bild\">{img}</div>\n{text}")
                } else {
                    let c = self.inline(&parse_inline(n.attr("caption")));
                    format!("<figure>{img}<figcaption>{c}</figcaption></figure>\n")
                }
            }
            "screenplay" => format!("<p class=\"sp-{}\">{}</p>\n", e(n.attr("kind")), self.inline(&n.content)),
            _ => self.blocks(&n.content, first),
        }
    }
    /// Schmuckbild ohne Aussage, für Vorleseprogramme unsichtbar
    fn ornament(&self, sha: &str, class: &str) -> Option<String> {
        let (m, _) = self.b.media.get(sha)?;
        Some(format!("<div class=\"{class}\"><img src=\"bilder/{sha}.{}\" alt=\"\" role=\"presentation\"/></div>\n", ext(m)))
    }
    fn sep(&self) -> String {
        if let Some(x) = self.ornament(&self.o.sep_image, "sepbild") {
            return format!("{x}<hr class=\"leer still\"/>\n");
        }
        if self.o.scene_sep.is_empty() || self.o.scene_sep == "leer" {
            "<hr class=\"leer\"/>\n".into()
        } else {
            format!("<div class=\"sep\" role=\"separator\"><span aria-hidden=\"true\">{}</span></div>\n", e(&self.o.scene_sep))
        }
    }
}
/// Aus der Projektkennung immer dieselbe gültige UUID (Version 8).
fn uuid_of(s: &str) -> String {
    if s.len() == 36 && s.bytes().enumerate().all(|(i, c)| if [8, 13, 18, 23].contains(&i) { c == b'-' } else { c.is_ascii_hexdigit() }) {
        return s.to_lowercase();
    }
    let mut h = [0u8; 16];
    h.copy_from_slice(&Sha256::digest(s.as_bytes())[..16]);
    h[6] = h[6] & 0x0f | 0x80;
    h[8] = h[8] & 0x3f | 0x80;
    let x: String = h.iter().map(|b| format!("{b:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &x[..8], &x[8..12], &x[12..16], &x[16..20], &x[20..])
}
fn slug(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect()
}
fn ext(m: &str) -> &'static str {
    match m {
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        _ => "png",
    }
}
fn num(n: usize, de: bool, style: &str, part: bool) -> Option<String> {
    if n == 0 {
        return None;
    }
    if part {
        return Some(format!("{} {n}", if de { "Teil" } else { "Part" }));
    }
    match style {
        "nummer" => Some(n.to_string()),
        "wort" => Some(format!("{} {n}", if de { "Kapitel" } else { "Chapter" })),
        _ => None,
    }
}

const CSS: &str = r#"@charset "utf-8";
body { margin: 0; padding: 0 4%; line-height: 1.45; widows: 2; orphans: 2; }
p { margin: 0; text-indent: 1.3em; text-align: justify; -webkit-hyphens: auto; hyphens: auto; }
p.f, li p, blockquote p.f, td p, th p, .kasten p { text-indent: 0; }
p.ac { text-align: center; text-indent: 0; }
p.ar { text-align: right; text-indent: 0; }
p.vers { margin: 0.8em 0 0.8em 1.5em; text-indent: 0; text-align: left; -webkit-hyphens: none; hyphens: none; }
h1, h2, h3, h4, h5, h6 { line-height: 1.2; text-align: left; -webkit-hyphens: none; hyphens: none; page-break-after: avoid; break-after: avoid; margin: 1.6em 0 0.6em; }
h1 { font-size: 1.6em; margin: 2.6em 0 1.8em; }
h1 .nr { display: block; font-size: 0.6em; font-weight: normal; letter-spacing: 0.08em; margin-bottom: 0.5em; }
h2 { font-size: 1.25em; } h3 { font-size: 1.1em; } h4, h5, h6 { font-size: 1em; }
.sep { margin: 1.2em 0; text-align: center; }
hr.leer { border: none; margin: 1.3em 0; height: 0; }
blockquote { margin: 1em 1.6em; }
.kasten { margin: 1.2em 0; padding: 0.7em 1em; border-left: 0.25em solid #595959; background-color: #f2f2f2; color: #1a1a1a; }
.k-tipp { border-left: none; border-radius: 0.6em; } .k-achtung { border: 0.13em solid currentColor; background: none; color: inherit; } .k-beispiel { border: solid #767676; border-width: 1px 0; background: none; color: inherit; padding-left: 0; padding-right: 0; } .k-uebung { border: 1px dashed #595959; background: none; color: inherit; } .k-fazit { border-left: none; border-top: 0.2em solid #1a1a1a; }
a.fn { font-size: 0.75em; vertical-align: super; line-height: 0; text-decoration: none; }
.noten { margin-top: 2.5em; border-top: 1px solid #767676; padding-top: 0.8em; font-size: 0.9em; }
.noten aside { margin: 0 0 0.5em; } .noten p { text-indent: 0; text-align: left; }
table { border-collapse: collapse; margin: 1em 0; width: 100%; font-size: 0.92em; }
th, td { border-top: 1px solid #767676; border-bottom: 1px solid #767676; padding: 0.35em 0.5em; text-align: left; vertical-align: top; }
.bild, figure { margin: 1.2em 0; text-align: center; page-break-inside: avoid; break-inside: avoid; }
img { max-width: 100%; height: auto; } figcaption { font-size: 0.88em; margin-top: 0.4em; }
.msg { text-indent: 0; text-align: left; margin: 0.45em 0; padding: 0.5em 0.8em; border: 1px solid #767676; border-radius: 0.8em; max-width: 72%; }
.mr { margin-left: 24%; background-color: #ececec; color: #1a1a1a; } .ml { margin-right: 24%; } .mn { font-size: 0.8em; }
table.par td { border: none; padding: 0.3em 1em 0.3em 0; width: 50%; }
.bt { text-align: center; text-indent: 0; font-size: 1.15em; margin: 0.8em 5%; }
.sepbild { text-align: center; margin: 1.2em 0; } .sepbild img { height: 1.6em; width: auto; } .kapbild { text-align: center; margin: 1em 0; } hr.still { margin: 0; }
.sc { font-variant: small-caps; } .u { text-decoration: underline; }
.umbruch { page-break-after: always; break-after: page; }
pre { white-space: pre-wrap; font-size: 0.85em; }
.titel { text-align: center; margin-top: 22%; } .titel p { text-align: center; text-indent: 0; } .titel h1 { text-align: center; font-size: 2em; margin: 0.8em 0 0.4em; }
.impressum { margin-top: 30%; font-size: 0.85em; } .impressum p { text-indent: 0; text-align: left; margin-bottom: 0.8em; }
.ix p { text-indent: -1em; padding-left: 1em; text-align: left; } .ix p.unter { padding-left: 2em; }
.sp-scene { font-weight: bold; text-indent: 0; margin-top: 1.4em; text-transform: uppercase; } .sp-action { text-indent: 0; margin: 0.8em 0; }
.sp-character { text-indent: 0; margin: 0.8em 0 0 35%; text-transform: uppercase; } .sp-dialogue { text-indent: 0; margin: 0 15%; } .sp-paren { text-indent: 0; margin: 0 25%; } .sp-transition { text-align: right; text-transform: uppercase; }
"#;

pub fn build(b: &Book, o: &Opts) -> Result<(Vec<u8>, Report)> {
    b.require_images()?;
    let de = b.lang.starts_with("de");
    let lang = if b.lang.is_empty() { "de" } else { &b.lang };
    let mut g = G { b, o, notes: vec![], note_no: 0, cur: 0, where_is: BTreeMap::new(), index: vec![], ix: 0, cites: Default::default(), in_note: false, cited: false, r: Report::default(), de, base: 1 };
    match suite_cite::format(b, &b.cite_style, b.csl.as_deref()) {
        Ok(c) => g.cites = c,
        Err(x) => g.r.add("fehler", format!("Belege können nicht gesetzt werden: {x}")),
    }
    // Einheiten auf Dateien verteilen: jede Nicht-Szene beginnt eine Datei
    let mut files: Vec<Vec<usize>> = vec![];
    for (i, u) in b.units.iter().enumerate() {
        if u.kind != "scene" || files.is_empty() {
            files.push(vec![]);
        }
        files.last_mut().unwrap().push(i);
        g.where_is.insert(u.id.clone(), files.len());
    }
    let dir = if rtl(lang) { " dir=\"rtl\"" } else { "" };
    let page = |title: &str, ty: &str, role: &str, body: &str| {
        format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\" xml:lang=\"{lang}\" lang=\"{lang}\"{dir}>\n<head><title>{}</title><link rel=\"stylesheet\" type=\"text/css\" href=\"stil.css\"/></head>\n<body>\n<section epub:type=\"{ty}\"{}>\n{body}</section>\n</body>\n</html>\n",
            e(if title.is_empty() { &b.title } else { title }),
            if role.is_empty() { String::new() } else { format!(" role=\"{role}\"") }
        )
    };
    let mut docs: Vec<(String, String, String)> = vec![]; // Datei, Titel, Inhalt
    let mut toc: Vec<(usize, String, String)> = vec![];
    let mut pages: Vec<(u32, String)> = vec![];
    if !o.cover.is_empty() && b.media.contains_key(&o.cover) {
        let m = &b.media[&o.cover].0;
        let alt = if o.cover_alt.is_empty() { format!("{} {}, {}", if de { "Umschlag:" } else { "Cover:" }, b.title, b.author) } else { o.cover_alt.clone() };
        docs.push(("umschlag.xhtml".into(), if de { "Umschlag".into() } else { "Cover".into() }, page("", "cover", "", &format!("<div class=\"bild\"><img src=\"bilder/{}.{}\" alt=\"{}\" role=\"doc-cover\"/></div>\n", o.cover, ext(m), e(&alt)))));
    } else {
        g.r.add("warnung", "Kein Umschlagbild gewählt. Die meisten Händler verlangen eins.");
    }
    docs.push((
        "titel.xhtml".into(),
        b.title.clone(),
        page("", "titlepage", "", &format!("<div class=\"titel\"><p>{}</p><h1>{}</h1>{}<p>{}</p></div>\n", e(&b.author), e(&b.title), if b.subtitle.is_empty() { String::new() } else { format!("<p><em>{}</em></p>", e(&b.subtitle)) }, e(&b.publisher))),
    ));
    let cr = if b.copyright.is_empty() { format!("© {} {}", chrono::Datelike::year(&chrono::Local::now()), b.author) } else { b.copyright.clone() };
    let isbn = if o.isbn.is_empty() { String::new() } else { format!("<p>ISBN {}</p>\n", e(&o.isbn)) };
    docs.push(("impressum.xhtml".into(), if de { "Impressum".into() } else { "Copyright".into() }, page(if de { "Impressum" } else { "Copyright" }, "copyright-page", "", &format!("<div class=\"impressum\">{}{isbn}</div>\n", cr.split("\n\n").map(|p| format!("<p>{}</p>\n", e(p).replace('\n', "<br/>"))).collect::<String>()))));
    let fixed = o.fixed.0 > 0 && o.fixed.1 > 0;
    // Bilderbuch: ganze Seiten ersetzen Umschlag, Titel und Impressum als fließenden Text
    let mut spreads: BTreeMap<String, &str> = BTreeMap::new();
    if fixed {
        docs.clear();
        let (w, h) = o.fixed;
        let px = |body: &str, title: &str| {
            format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\" xml:lang=\"{lang}\" lang=\"{lang}\"{dir}>\n<head><title>{}</title><meta name=\"viewport\" content=\"width={w}, height={h}\"/><link rel=\"stylesheet\" type=\"text/css\" href=\"stil.css\"/><link rel=\"stylesheet\" type=\"text/css\" href=\"fest.css\"/></head>\n<body class=\"fest\">\n{body}</body>\n</html>\n", e(title))
        };
        if let Some((m, _)) = b.media.get(&o.cover) {
            docs.push(("umschlag.xhtml".into(), "".into(), px(&format!("<img class=\"voll\" src=\"bilder/{}.{}\" alt=\"{}\" role=\"doc-cover\"/>\n", o.cover, ext(m), e(if o.cover_alt.is_empty() { &b.title } else { &o.cover_alt })), &b.title)));
        }
        let cr = if b.copyright.is_empty() { format!("© {} {}", chrono::Datelike::year(&chrono::Local::now()), b.author) } else { b.copyright.clone() };
        docs.push(("titel.xhtml".into(), b.title.clone(), px(&format!("<div class=\"mitte\"><p>{}</p><h1>{}</h1><p class=\"kl\">{}</p></div>\n", e(&b.author), e(&b.title), e(&cr)), &b.title)));
        let mut nr = 0;
        for f in &files {
            let mut head: Option<(String, String)> = None;
            let mut text = String::new();
            let mut chars = 0;
            for ui in f {
                let u = &b.units[*ui];
                if u.kind != "scene" && !u.title.is_empty() && u.meta.get("hide_title") != Some(&Value::Bool(true)) {
                    head = Some((u.id.clone(), u.title.clone()));
                }
                let mut nodes: Vec<&Node> = u.node.content.iter().collect();
                let end = Node::new("page_break");
                if Some(ui) == f.last() {
                    nodes.push(&end);
                }
                for n in nodes {
                    let whole = n.kind == "image" && (n.attr_b("full") || n.attr_b("spread"));
                    if (whole || n.kind == "page_break") && (!text.is_empty() || head.is_some()) {
                        nr += 1;
                        let name = file(nr);
                        let title = head.as_ref().map(|x| x.1.clone()).unwrap_or(b.title.clone());
                        let mut body = String::new();
                        if let Some((id, t)) = head.take() {
                            body.push_str(&format!("<h1 id=\"u-{}\">{}</h1>\n", e(&id), e(&t)));
                            toc.push((0, t, name.clone()));
                        }
                        body.push_str(&text);
                        if chars > 900 {
                            g.r.add("warnung", format!("Auf einer festen Seite stehen {chars} Zeichen. Der Text kann unten abgeschnitten werden, teile ihn mit einem Seitenumbruch."));
                        }
                        docs.push((name, title.clone(), px(&format!("<div class=\"text\">{body}</div>\n"), &title)));
                        text.clear();
                        chars = 0;
                    }
                    if whole {
                        let Some((m, _)) = b.media.get(n.attr("src")) else { continue };
                        if n.attr("alt").trim().is_empty() && !n.attr_b("decorative") {
                            g.r.add("fehler", "Ein Bild hat keinen Alternativtext. Beschreibung ergänzen oder als dekorativ markieren.");
                        }
                        let halves: &[&str] = if n.attr_b("spread") { &["links", "rechts"] } else { &[""] };
                        for (i, half) in halves.iter().enumerate() {
                            nr += 1;
                            let name = file(nr);
                            let alt = if i == 0 { e(n.attr("alt")) } else { String::new() };
                            let mut body = format!("<div class=\"rahmen\"><img class=\"voll {half}\" src=\"bilder/{}.{}\" alt=\"{alt}\"{}/></div>\n", n.attr("src"), ext(m), if alt.is_empty() { " role=\"presentation\"" } else { "" });
                            if i == 0 && !n.attr("overlay").trim().is_empty() {
                                let t = n.attr("overlay").split('\n').map(|x| g.inline(&parse_inline(x))).collect::<Vec<_>>().join("<br/>");
                                body.push_str(&format!("<div class=\"ueber {} {}\"><p>{t}</p></div>\n", match n.attr("pos") { "oben" => "oben", "mitte" => "mittig", _ => "unten" }, if n.attr("ink") == "hell" { "hell" } else { "dunkel" }));
                            }
                            if !half.is_empty() {
                                spreads.insert(name.clone(), if *half == "links" { "page-spread-left" } else { "page-spread-right" });
                            }
                            docs.push((name, b.title.clone(), px(&body, &b.title)));
                        }
                    } else if n.kind != "page_break" && !(n.is_textblock() && n.content.is_empty()) {
                        chars += n.plain().chars().count();
                        text.push_str(&g.block(n, true));
                    }
                }
            }
            if !g.notes.is_empty() {
                g.r.add("warnung", "Fußnoten gibt es im Bilderbuch mit festen Seiten nicht. Sie fehlen in dieser Ausgabe.");
                g.notes.clear();
            }
        }
        files.clear();
    }
    let parts = b.units.iter().any(|u| u.kind == "part");
    let mut moved: std::collections::HashMap<String, String> = Default::default();
    for (fi, f) in files.iter().enumerate() {
        g.cur = fi + 1;
        let name = file(fi + 1);
        let head = &b.units[f[0]];
        let mut body = String::new();
        let mut title = String::new();
        if head.kind != "scene" {
            let auto = { let t = head.title.trim().to_lowercase(); t.strip_prefix("kapitel ").or(t.strip_prefix("chapter ")).is_some_and(|x| x.chars().all(|c| c.is_ascii_digit())) };
            let n = num(head.number, de, &o.chapter_number, head.kind == "part");
            let t = if auto && n.is_some() { String::new() } else { head.title.clone() };
            title = [n.clone().unwrap_or_default(), t.clone()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(": ");
            if title.is_empty() {
                title = b.title.clone();
                g.r.add("warnung", "Ein Kapitel hat keinen Titel. Im Inhaltsverzeichnis steht dort der Buchtitel.");
            }
            let inner = match (n, t.is_empty()) {
                (Some(n), false) => format!("<span class=\"nr\">{}</span> {}", e(&n), e(&t)),
                (Some(n), true) => e(&n),
                (None, _) => e(&t),
            };
            if head.kind == "chapter" {
                let sha = if o.chapter_image == "karte" { head.meta.get("image").and_then(|x| x.as_str()).unwrap_or("") } else { o.chapter_image.as_str() };
                if let Some(x) = g.ornament(sha, "kapbild") {
                    body.push_str(&x);
                }
            }
            body.push_str(&format!("<h1 id=\"u-{}\">{}</h1>\n", e(&head.id), if inner.is_empty() { e(&title) } else { inner }));
            toc.push((if parts && head.kind != "part" { 1 } else { 0 }, title.clone(), name.clone()));
        }
        let mut prev = false;
        // Lange Kapitel auf mehrere Dateien verteilen, am liebsten zwischen zwei Szenen
        let mut done: Vec<(String, Vec<(usize, String)>)> = vec![];
        for ui in f {
            let u = &b.units[*ui];
            if let Some(p) = o.page_list.get(&u.id) {
                pages.push((*p, format!("{name}#p{p}-{ui}")));
                body.push_str(&format!("<span epub:type=\"pagebreak\" role=\"doc-pagebreak\" id=\"p{p}-{ui}\" aria-label=\"{p}\"></span>\n"));
            }
            if u.kind == "scene" {
                if body.len() > FILE_SOFT {
                    done.push((std::mem::take(&mut body), std::mem::take(&mut g.notes)));
                }
                if prev {
                    let s = g.sep();
                    body.push_str(&s);
                }
                body.push_str(&format!("<span id=\"u-{}\"></span>\n", e(&u.id)));
            }
            // Zwischentitel folgen lückenlos auf h1
            let mut min = 9;
            u.node.walk(&mut |n| if n.kind == "heading" { min = min.min(n.attr_i("level", 2)) });
            g.base = 2 - min.min(6) + 0;
            let empty = u.node.content.iter().all(|b| b.is_textblock() && b.content.is_empty());
            if !empty {
                let mut flush = true;
                for n in &u.node.content {
                    let x = g.block(n, flush);
                    if !body.is_empty() && body.len() + x.len() > FILE_HARD {
                        done.push((std::mem::take(&mut body), std::mem::take(&mut g.notes)));
                    }
                    body.push_str(&x);
                    flush = matches!(n.kind.as_str(), "heading" | "scene_break");
                }
                prev = true;
            }
        }
        done.push((body, std::mem::take(&mut g.notes)));
        // Leere span-Blöcke dürfen nicht direkt im section stehen bleiben
        let (ty, role) = match head.kind.as_str() {
            "part" => ("part", "doc-part"),
            "front" => ("preface", "doc-preface"),
            "back" => ("appendix", "doc-appendix"),
            _ => ("chapter", "doc-chapter"),
        };
        for (i, (mut body, ns)) in done.into_iter().enumerate() {
            if !ns.is_empty() {
                body.push_str(&format!("<section class=\"noten\" epub:type=\"footnotes\" aria-label=\"{}\">\n", if de { "Fußnoten" } else { "Footnotes" }));
                for (k, t) in ns {
                    body.push_str(&format!("<aside epub:type=\"footnote\" role=\"doc-footnote\" id=\"n{k}\"><p><a href=\"#r{k}\" aria-label=\"{} {k}\">{k}</a> {t}</p></aside>\n", if de { "Zurück zu Anmerkung" } else { "Back to note" }));
                }
                body.push_str("</section>\n");
            }
            let n = if i == 0 { name.clone() } else { name.replace(".xhtml", &format!("-{}.xhtml", i + 1)) };
            if i > 0 {
                for x in body.split(" id=\"").skip(1) {
                    if let Some((id, _)) = x.split_once('"') {
                        moved.insert(format!("{name}#{id}"), format!("{n}#{id}"));
                    }
                }
            }
            docs.push((n, title.clone(), page(&title, ty, if i == 0 { role } else { "" }, &body)));
        }
    }
    // Verweise auf Stellen, die in eine Folgedatei gerutscht sind
    if !moved.is_empty() {
        let fix = |s: &str| -> String {
            let mut o = String::with_capacity(s.len());
            let mut it = s.split("href=\"");
            o.push_str(it.next().unwrap_or(""));
            for x in it {
                o.push_str("href=\"");
                match x.split_once('"').and_then(|(h, r)| moved.get(h).map(|n| (n, r))) {
                    Some((n, r)) => {
                        o.push_str(n);
                        o.push('"');
                        o.push_str(r);
                    }
                    None => o.push_str(x),
                }
            }
            o
        };
        for d in docs.iter_mut() {
            d.2 = fix(&d.2);
        }
        for p in pages.iter_mut() {
            if let Some(n) = moved.get(&p.1) {
                p.1 = n.clone();
            }
        }
        for x in g.index.iter_mut() {
            if let Some(n) = moved.get(&x.2) {
                x.2 = n.clone();
            }
        }
    }
    if g.cited && !g.cites.entries.is_empty() {
        let mut v = String::new();
        for (k, t) in std::mem::take(&mut g.cites.entries) {
            v.push_str(&format!("<p class=\"f\" id=\"q-{}\">{}</p>\n", slug(&k), g.inline(&t)));
        }
        let t = if de { "Literatur" } else { "Bibliography" };
        docs.push(("literatur.xhtml".into(), t.into(), page(t, "bibliography", "doc-bibliography", &format!("<h1>{t}</h1>\n{v}"))));
        toc.push((0, t.into(), "literatur.xhtml".into()));
    }
    let ix = std::mem::take(&mut g.index);
    for (r, d, en) in [("personen", "Personenregister", "Index of Names"), ("sach", "Stichwortverzeichnis", "Index")] {
        type Entry = (Vec<(String, bool)>, Vec<String>, String, String);
        let mut m: BTreeMap<(String, String), Entry> = BTreeMap::new();
        for (t, s, h, see, main, reg) in ix.iter().filter(|x| x.5 == r) {
            let _ = reg;
            let k = |x: &str| x.to_lowercase().replace('ä', "a").replace('ö', "o").replace('ü', "u").replace('ß', "ss") + "\u{1}" + x;
            let en = m.entry((k(t), k(s))).or_insert((vec![], vec![], t.clone(), s.clone()));
            if see.is_empty() { en.0.push((h.clone(), *main)) } else if !en.1.contains(see) { en.1.push(see.clone()) }
        }
        if m.is_empty() {
            continue;
        }
        let t = if de { d } else { en };
        let mut s = format!("<h1>{t}</h1>\n<div class=\"ix\">\n");
        let mut last = String::new();
        for (h, see, t, sub) in m.values() {
            let l = h.iter().enumerate().map(|(i, x)| { let a = format!("<a href=\"{}\" aria-label=\"{} {}\">{}</a>", x.0, e(t), i + 1, i + 1); if x.1 { format!("<strong>{a}</strong>") } else { a } }).collect::<Vec<_>>().join(", ");
            let v = if see.is_empty() { String::new() } else { format!(" <em>{} {}</em>", if de { "siehe" } else { "see" }, e(&see.join(", "))) };
            if sub.is_empty() {
                s.push_str(&format!("<p>{} {l}{v}</p>\n", e(t)));
            } else {
                if last != *t {
                    s.push_str(&format!("<p>{}</p>\n", e(t)));
                }
                s.push_str(&format!("<p class=\"unter\">{} {l}{v}</p>\n", e(sub)));
            }
            last = t.clone();
        }
        s.push_str("</div>\n");
        let f = format!("register-{r}.xhtml");
        docs.push((f.clone(), t.into(), page(t, "index", "doc-index", &s)));
        toc.push((0, t.into(), f));
    }

    // Navigation
    let mut nav = String::from("<ol>\n");
    let mut open = false;
    for (i, (d, t, f)) in toc.iter().enumerate() {
        let next = toc.get(i + 1).map(|x| x.0).unwrap_or(0);
        if *d == 1 && !open {
            // Kapitel vor dem ersten Teil
            nav.push_str(&format!("<li><a href=\"{f}\">{}</a></li>\n", e(t)));
            continue;
        }
        if *d == 0 && next == 1 {
            nav.push_str(&format!("<li><a href=\"{f}\">{}</a>\n<ol>\n", e(t)));
            open = true;
        } else {
            nav.push_str(&format!("<li><a href=\"{f}\">{}</a></li>\n", e(t)));
            if *d == 1 && next == 0 && open {
                nav.push_str("</ol></li>\n");
                open = false;
            }
        }
    }
    if toc.is_empty() {
        nav.push_str(&format!("<li><a href=\"{}\">{}</a></li>\n", if files.is_empty() { "titel.xhtml".into() } else { file(1) }, e(&b.title)));
    }
    nav.push_str("</ol>\n");
    let ct = if de { "Inhalt" } else { "Contents" };
    if fixed && toc.is_empty() {
        toc.push((0, b.title.clone(), docs.iter().find(|d| d.0.starts_with("t0")).map(|d| d.0.clone()).unwrap_or("titel.xhtml".into())));
    }
    let start = docs.iter().find(|d| d.0.starts_with("t0")).map(|d| d.0.clone()).unwrap_or("titel.xhtml".into());
    let mut navdoc = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\" xml:lang=\"{lang}\" lang=\"{lang}\"{dir}>\n<head><title>{ct}</title><link rel=\"stylesheet\" type=\"text/css\" href=\"stil.css\"/></head>\n<body>\n<nav epub:type=\"toc\" role=\"doc-toc\" id=\"toc\"><h1>{ct}</h1>\n{nav}</nav>\n<nav epub:type=\"landmarks\" hidden=\"\"><h2>{}</h2><ol>{}<li><a epub:type=\"bodymatter\" href=\"{start}\">{}</a></li></ol></nav>\n",
        if de { "Orientierung" } else { "Landmarks" },
        if o.toc_page { format!("<li><a epub:type=\"toc\" href=\"#toc\">{ct}</a></li>") } else { String::new() },
        if de { "Textbeginn" } else { "Start of content" }
    );
    if !pages.is_empty() {
        navdoc.push_str(&format!("<nav epub:type=\"page-list\" role=\"doc-pagelist\" hidden=\"\"><h2>{}</h2><ol>{}</ol></nav>\n", if de { "Seiten der Druckausgabe" } else { "Print pages" }, pages.iter().map(|(p, h)| format!("<li><a href=\"{h}\">{p}</a></li>")).collect::<String>()));
    }
    navdoc.push_str("</body>\n</html>\n");

    // Paketdatei
    let id = if !o.isbn.is_empty() { format!("urn:isbn:{}", o.isbn.replace(['-', ' '], "")) } else if !o.identifier.is_empty() { format!("urn:uuid:{}", uuid_of(o.identifier.trim_start_matches("urn:uuid:"))) } else { bail!("Dem Buch fehlt eine Kennung.") };
    let mut used: Vec<&String> = b.media.keys().collect();
    used.retain(|k| **k == o.cover || docs.iter().any(|d| d.2.contains(k.as_str())));
    let has_img = b.units.iter().any(|u| { let mut f = false; u.node.walk(&mut |n| f |= n.kind == "image"); f });
    let mut feats = vec!["structuralNavigation", "tableOfContents", "readingOrder"];
    if !fixed {
        feats.push("displayTransformability");
    }
    if has_img {
        feats.push("alternativeText");
    }
    if !pages.is_empty() {
        feats.extend(["pageBreakMarkers", "pageNavigation"]);
    }
    if !ix.is_empty() {
        feats.push("index");
    }
    let summary = if de {
        "Diese Publikation bietet Navigation über Überschriften und Inhaltsverzeichnis, eine logische Lesereihenfolge und anpassbare Darstellung. Bilder haben Alternativtexte."
    } else {
        "This publication offers navigation by headings and table of contents, a logical reading order and adjustable display. Images have alternative text."
    };
    let mut meta = format!(
        "<dc:identifier id=\"bookid\">{}</dc:identifier>\n<dc:title id=\"t\">{}</dc:title>\n<dc:language>{lang}</dc:language>\n<dc:creator id=\"a\">{}</dc:creator>\n<meta refines=\"#a\" property=\"role\" scheme=\"marc:relators\">aut</meta>\n<meta property=\"dcterms:modified\">{}</meta>\n",
        e(&id), e(&b.title), e(if b.author.is_empty() { "Unbekannt" } else { &b.author }), chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ")
    );
    if !b.publisher.is_empty() {
        meta.push_str(&format!("<dc:publisher>{}</dc:publisher>\n", e(&b.publisher)));
    }
    if !b.description.is_empty() {
        meta.push_str(&format!("<dc:description>{}</dc:description>\n", e(&b.description)));
    }
    if !o.print_isbn.is_empty() && !pages.is_empty() {
        meta.push_str(&format!("<dc:source>urn:isbn:{0}</dc:source>\n<meta property=\"pageBreakSource\">urn:isbn:{0}</meta>\n", e(&o.print_isbn.replace(['-', ' '], ""))));
    } else if !pages.is_empty() {
        meta.push_str("<meta property=\"pageBreakSource\">none</meta>\n");
    }
    if fixed {
        let (w, h) = o.fixed;
        meta.push_str("<meta property=\"rendition:layout\">pre-paginated</meta>\n<meta property=\"rendition:orientation\">auto</meta>\n<meta property=\"rendition:spread\">landscape</meta>\n");
        // Diese Angaben liest Amazon
        meta.push_str(&format!("<meta name=\"fixed-layout\" content=\"true\"/>\n<meta name=\"original-resolution\" content=\"{w}x{h}\"/>\n<meta name=\"book-type\" content=\"children\"/>\n"));
    }
    for m in if has_img { vec!["textual", "visual"] } else { vec!["textual"] } {
        meta.push_str(&format!("<meta property=\"schema:accessMode\">{m}</meta>\n"));
    }
    meta.push_str("<meta property=\"schema:accessModeSufficient\">textual</meta>\n");
    for f in feats {
        meta.push_str(&format!("<meta property=\"schema:accessibilityFeature\">{f}</meta>\n"));
    }
    meta.push_str(&format!("<meta property=\"schema:accessibilityHazard\">none</meta>\n<meta property=\"schema:accessibilitySummary\">{}</meta>\n", e(summary)));
    // Eine automatische Prüfung darf niemanden als Zertifizierer eintragen.
    let mut man = String::from("<item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/>\n<item id=\"css\" href=\"stil.css\" media-type=\"text/css\"/>\n<item id=\"ncx\" href=\"toc.ncx\" media-type=\"application/x-dtbncx+xml\"/>\n");
    let mut spine = String::new();
    for (i, d) in docs.iter().enumerate() {
        man.push_str(&format!("<item id=\"d{i}\" href=\"{}\" media-type=\"application/xhtml+xml\"/>\n", d.0));
        spine.push_str(&match spreads.get(&d.0) {
            Some(p) => format!("<itemref idref=\"d{i}\" properties=\"{p}\"/>\n"),
            None => format!("<itemref idref=\"d{i}\"/>\n"),
        });
        if d.0 == "impressum.xhtml" && o.toc_page {
            spine.push_str("<itemref idref=\"nav\"/>\n");
        }
    }
    for k in &used {
        let m = &b.media[*k].0;
        man.push_str(&format!("<item id=\"b{0}\" href=\"bilder/{k}.{1}\" media-type=\"{m}\"{2}/>\n", &k[..k.len().min(16)], ext(m), if **k == o.cover { " properties=\"cover-image\"" } else { "" }));
    }
    let fest = format!("html, body.fest {{ width: {0}px; height: {1}px; margin: 0; padding: 0; overflow: hidden; background: #fff; color: #111; }}\n.fest .rahmen {{ position: absolute; left: 0; top: 0; width: {0}px; height: {1}px; overflow: hidden; }}\n.fest img.voll {{ position: absolute; left: 0; top: 0; width: {0}px; height: {1}px; max-width: none; object-fit: cover; }}\n.fest img.links {{ width: {2}px; }} .fest img.rechts {{ width: {2}px; left: -{0}px; }}\n.fest .ueber {{ position: absolute; left: 8%; width: 84%; text-align: center; }} .fest .ueber p {{ text-align: center; text-indent: 0; font-size: {3}px; line-height: 1.35; margin: 0; }}\n.fest .oben {{ top: 6%; }} .fest .mittig {{ top: 42%; }} .fest .unten {{ bottom: 6%; }} .fest .hell {{ color: #fff; }} .fest .dunkel {{ color: #111; }}\n.fest .text {{ position: absolute; left: 10%; top: 9%; width: 80%; font-size: {3}px; line-height: 1.45; }} .fest .text h1 {{ margin: 0 0 0.8em; font-size: 1.4em; }}\n.fest .mitte {{ position: absolute; left: 8%; top: 30%; width: 84%; text-align: center; font-size: {3}px; }} .fest .mitte p {{ text-align: center; text-indent: 0; }} .fest .mitte h1 {{ text-align: center; font-size: 2em; margin: 0.6em 0; }} .fest .kl {{ font-size: 0.6em; margin-top: 3em; }}\n", o.fixed.0, o.fixed.1, o.fixed.0 * 2, (o.fixed.1 as f64 * 0.032).round());
    if fixed {
        man.push_str("<item id=\"fest\" href=\"fest.css\" media-type=\"text/css\"/>\n");
    }
    let mut css = CSS.to_string();
    css.push_str(themes::css(&o.theme));
    css.push('\n');
    for (i, (fam, w, it, _)) in o.fonts.iter().enumerate() {
        man.push_str(&format!("<item id=\"f{i}\" href=\"schrift/{i}.ttf\" media-type=\"font/ttf\"/>\n"));
        css.push_str(&format!("@font-face {{ font-family: \"{fam}\"; font-weight: {w}; font-style: {}; src: url(schrift/{i}.ttf); }}\n", if *it { "italic" } else { "normal" }));
    }
    if let Some(f) = o.fonts.first() {
        css.push_str(&format!("body {{ font-family: \"{}\", serif; }}\n", f.0));
    }
    if !o.cover.is_empty() && used.contains(&&o.cover) {
        meta.push_str(&format!("<meta name=\"cover\" content=\"b{}\"/>\n", &o.cover[..o.cover.len().min(16)]));
    }
    let ppd = if rtl(lang) { " page-progression-direction=\"rtl\"" } else { "" };
    let opf = format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"bookid\" xml:lang=\"{lang}\" prefix=\"a11y: http://www.idpf.org/epub/vocab/package/a11y/#\">\n<metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n{meta}</metadata>\n<manifest>\n{man}</manifest>\n<spine toc=\"ncx\"{ppd}>\n{spine}</spine>\n</package>\n");
    let ncx = format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<ncx xmlns=\"http://www.daisy.org/z3986/2005/ncx/\" version=\"2005-1\"><head><meta name=\"dtb:uid\" content=\"{}\"/></head><docTitle><text>{}</text></docTitle><navMap>{}</navMap></ncx>\n",
        e(&id), e(&b.title),
        if toc.is_empty() { format!("<navPoint id=\"n0\" playOrder=\"1\"><navLabel><text>{}</text></navLabel><content src=\"{start}\"/></navPoint>", e(&b.title)) } else { toc.iter().enumerate().map(|(i, t)| format!("<navPoint id=\"n{i}\" playOrder=\"{}\"><navLabel><text>{}</text></navLabel><content src=\"{}\"/></navPoint>", i + 1, e(&t.1), t.2)).collect::<String>() });

    let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    let st = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let df = zip::write::SimpleFileOptions::default();
    let mut put = |n: &str, d: &[u8], s: bool| -> Result<()> {
        z.start_file(n, if s { st } else { df })?;
        z.write_all(d)?;
        Ok(())
    };
    put("mimetype", b"application/epub+zip", true)?;
    put("META-INF/container.xml", b"<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\"><rootfiles><rootfile full-path=\"OEBPS/inhalt.opf\" media-type=\"application/oebps-package+xml\"/></rootfiles></container>\n", false)?;
    put("OEBPS/inhalt.opf", opf.as_bytes(), false)?;
    put("OEBPS/nav.xhtml", navdoc.as_bytes(), false)?;
    put("OEBPS/toc.ncx", ncx.as_bytes(), false)?;
    put("OEBPS/stil.css", css.as_bytes(), false)?;
    if fixed {
        put("OEBPS/fest.css", fest.as_bytes(), false)?;
    }
    for d in &docs {
        put(&format!("OEBPS/{}", d.0), d.2.as_bytes(), false)?;
    }
    for k in &used {
        let (m, d) = &b.media[*k];
        put(&format!("OEBPS/bilder/{k}.{}", ext(m)), d, true)?;
    }
    for (i, f) in o.fonts.iter().enumerate() {
        put(&format!("OEBPS/schrift/{i}.ttf"), &f.3, false)?;
    }
    let out = z.finish()?.into_inner();
    let mut r = g.r;
    shop_check(b, o, out.len(), &used, &mut r);
    check(&out, &mut r)?;
    Ok((out, r))
}

/// Schnellprüfung: ZIP-Aufbau, Wohlgeformtheit, tote Verweise, doppelte Kennungen, Überschriftenfolge.
pub fn check(epub: &[u8], r: &mut Report) -> Result<()> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(epub))?;
    {
        let f = z.by_index(0)?;
        if f.name()? != "mimetype" || f.compression() != zip::CompressionMethod::Stored {
            r.add("fehler", "Der erste Eintrag muss unkomprimiert „mimetype“ sein.");
        }
    }
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for i in 0..z.len() {
        let mut f = z.by_index(i)?;
        let mut v = vec![];
        f.read_to_end(&mut v)?;
        files.insert(f.name()?.into_owned(), v);
    }
    let mut ids: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut links: Vec<(String, String)> = vec![];
    for (n, d) in &files {
        if !(n.ends_with(".xhtml") || n.ends_with(".opf") || n.ends_with(".ncx")) {
            continue;
        }
        let s = String::from_utf8_lossy(d);
        let mut rd = quick_xml::Reader::from_str(&s);
        rd.config_mut().check_end_names = true;
        let mut last_h = 0;
        loop {
            match rd.read_event() {
                Ok(quick_xml::events::Event::Eof) => break,
                Ok(quick_xml::events::Event::Start(x)) | Ok(quick_xml::events::Event::Empty(x)) => {
                    let tag = x.name().as_ref().to_string();
                    if n.ends_with(".xhtml") && tag.len() == 2 && tag.starts_with('h') && tag != "hr" {
                        let l: i32 = tag[1..].parse().unwrap_or(1);
                        if l > last_h + 1 && last_h > 0 {
                            r.add("warnung", format!("Überschriften springen von Ebene {last_h} auf {l} ({n})."));
                        }
                        last_h = l;
                    }
                    for a in x.attributes().flatten() {
                        let v = a.normalized_value(quick_xml::XmlVersion::Implicit1_0).unwrap_or_default().into_owned();
                        match a.key.as_ref() {
                            "id" => {
                                let e = ids.entry(n.clone()).or_default();
                                if e.contains(&v) {
                                    r.add("fehler", format!("Doppelte Kennung {v} in {n}"));
                                }
                                e.push(v);
                            }
                            "href" | "src" if !v.contains(':') => links.push((n.clone(), v)),
                            _ => {}
                        }
                    }
                }
                Err(x) => {
                    r.add("fehler", format!("{n} ist kein gültiges XML: {x}"));
                    break;
                }
                _ => {}
            }
        }
    }
    for (n, l) in links {
        let dir = n.rsplit_once('/').map(|x| x.0).unwrap_or("");
        let (f, a) = l.split_once('#').unwrap_or((&l, ""));
        let t = if f.is_empty() { n.clone() } else { format!("{dir}/{f}") };
        if !files.contains_key(&t) {
            r.add("fehler", format!("Toter Verweis in {n}: {l}"));
        } else if !a.is_empty() && !ids.get(&t).is_some_and(|v| v.iter().any(|x| x == a)) {
            r.add("fehler", format!("Totes Sprungziel in {n}: {l}"));
        }
    }
    if r.errors() == 0 {
        r.add("ok", "Aufbau, Verweise und Barrierefreiheits-Angaben sind in Ordnung.");
    }
    Ok(())
}
