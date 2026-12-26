//! Fremde Bücher lesen: jedes gängige Format wird zu Kapiteln mit reinem Text. Kopierschutz wird erkannt, nie umgangen.
use crate::{import::text_of, umzug};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use suite_core::Node;
use suite_docx::xml::{El, Package, X};
pub use suite_style::profil::SZENE;

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Kap {
    pub t: String,
    pub b: Vec<String>,
    /// Zählt nicht mit: Impressum, Verzeichnisse, Werbung
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub aus: bool,
}
impl Kap {
    pub fn worte(&self) -> usize {
        self.b.iter().map(|x| x.split_whitespace().filter(|w| w.chars().any(|c| c.is_alphanumeric())).count()).sum()
    }
}
#[derive(Debug, Default, Clone)]
pub struct Buch {
    pub titel: String,
    pub autor: String,
    pub sprache: String,
    pub jahr: Option<i64>,
    pub kap: Vec<Kap>,
    pub genre: String,
}
const SCHUTZ: &str = "Dieses E-Book hat einen Kopierschutz und kann nicht gelesen werden. Viele Händler verkaufen E-Books auch ohne, oft steht „Wasserzeichen“ dabei.";

/// Ist die Datei verschlüsselt? Verschleierte Schriften allein zählen nicht, das ist kein Kopierschutz.
fn geschuetzt(z: &mut Package) -> bool {
    if z.names().iter().any(|n| matches!(n.as_str(), "META-INF/license.lcpl" | "META-INF/sinf.xml" | "META-INF/rights.xml")) {
        return true;
    }
    let Some(b) = z.bytes("META-INF/encryption.xml") else { return false };
    let s = String::from_utf8_lossy(&b).to_string();
    s.split("EncryptionMethod").skip(1).step_by(1).filter_map(|x| x.split("Algorithm=").nth(1)).map(|x| x.trim_start_matches(['"', '\'']).split(['"', '\'']).next().unwrap_or("").to_string()).any(|a| !a.is_empty() && !a.contains("idpf.org/2008/embedding") && !a.contains("ns.adobe.com/pdf/enc#RC"))
}
struct Bau {
    k: Vec<Kap>,
}
impl Bau {
    fn kopf(&mut self, t: &str) {
        let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
        if t.is_empty() { return; }
        match self.k.last_mut() {
            // Zwei Überschriften hintereinander gehören zusammen
            Some(l) if l.b.is_empty() && l.t.chars().count() + t.chars().count() < 120 => {
                if !l.t.is_empty() { l.t.push_str(if l.t.ends_with(['.', ':', '!', '?']) { " " } else { ". " }); }
                l.t.push_str(&t);
            }
            _ => self.k.push(Kap { t, ..Default::default() }),
        }
    }
    fn text(&mut self, t: &str) {
        let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
        if t.is_empty() { return; }
        if self.k.is_empty() { self.k.push(Kap::default()); }
        self.k.last_mut().unwrap().b.push(t);
    }
    fn szene(&mut self) {
        if let Some(k) = self.k.last_mut() { if k.b.last().is_some_and(|x| x != SZENE) { k.b.push(SZENE.into()); } }
    }
    fn knoten(&mut self, v: &[Node]) {
        for n in v {
            match n.kind.as_str() {
                "heading" => self.kopf(&n.plain_all()),
                "scene_break" => self.szene(),
                _ if n.is_textblock() => self.text(&n.plain_all()),
                _ => self.knoten(&n.content),
            }
        }
    }
}
fn epub(d: &[u8]) -> Result<Buch> {
    let mut z = Package::open(d).context("Das ist kein gültiges E-Book.")?;
    if geschuetzt(&mut z) { bail!(SCHUTZ); }
    let c = z.xml("META-INF/container.xml")?.context("Das ist kein gültiges E-Book.")?;
    let op = c.deep("rootfile").and_then(|r| r.attr("full-path")).context("Das ist kein gültiges E-Book.")?.to_string();
    let opf = z.xml(&op)?.context("Das ist kein gültiges E-Book.")?;
    let base = op.rsplit_once('/').map(|x| format!("{}/", x.0)).unwrap_or_default();
    let mut o = Buch { titel: opf.deep("dc:title").map(|e| e.text()).unwrap_or_default().trim().into(), autor: opf.deep("dc:creator").map(|e| e.text()).unwrap_or_default().trim().into(), sprache: opf.deep("dc:language").map(|e| e.text()).unwrap_or_default().trim().to_lowercase(), ..Default::default() };
    o.jahr = opf.deep("dc:date").and_then(|e| e.text().trim().get(..4).and_then(|x| x.parse().ok()));
    let mut man: HashMap<String, (String, String, String)> = HashMap::new();
    for i in opf.deep("manifest").iter().flat_map(|m| m.els()) {
        man.insert(i.attr("id").unwrap_or("").into(), (i.attr("href").unwrap_or("").replace("%20", " "), i.attr("properties").unwrap_or("").into(), i.attr("media-type").unwrap_or("").into()));
    }
    // Kapitelnamen aus dem Inhaltsverzeichnis, für Bücher ohne echte Überschriften
    let mut toc: HashMap<String, String> = HashMap::new();
    let last = |h: &str| h.split('#').next().unwrap_or("").rsplit('/').next().unwrap_or("").replace("%20", " ");
    let mut put = |h: &str, t: String| { let t = t.split_whitespace().collect::<Vec<_>>().join(" "); if !t.is_empty() { toc.entry(last(h)).or_insert(t); } };
    for (h, p, m) in man.values() {
        if p.contains("nav") {
            if let Some(b) = z.bytes(&format!("{base}{h}")) {
                let s = String::from_utf8_lossy(&b).to_string();
                let q = dom_query::Document::from(s.as_str());
                for a in q.select("nav a").iter() { put(a.attr("href").as_deref().unwrap_or(""), a.text().to_string()); }
            }
        } else if m.contains("ncx") {
            fn geh(e: &El, put: &mut dyn FnMut(&str, String)) {
                for p in e.els() {
                    if p.name.ends_with("navPoint") {
                        if let (Some(t), Some(c)) = (p.deep("text"), p.deep("content").and_then(|c| c.attr("src"))) { put(c, t.text()); }
                    }
                    geh(p, put);
                }
            }
            if let Ok(Some(x)) = z.xml(&format!("{base}{h}")) { geh(&x, &mut put); }
        }
    }
    let mut b = Bau { k: vec![] };
    for i in opf.deep("spine").iter().flat_map(|m| m.els()).take(5000) {
        let Some((h, p, _)) = i.attr("idref").and_then(|x| man.get(x)) else { continue };
        if p.contains("nav") { continue; }
        let Some(d) = z.bytes(&format!("{base}{}", h.split('#').next().unwrap_or(""))) else { continue };
        let v = umzug::html(&String::from_utf8_lossy(&d));
        let mut kopf = false;
        v.iter().for_each(|n| n.walk(&mut |x| kopf |= x.kind == "heading"));
        if !kopf { if let Some(t) = toc.get(&last(h)) { b.k.push(Kap { t: t.clone(), ..Default::default() }); } }
        b.knoten(&v);
    }
    o.kap = b.k;
    Ok(o)
}
/// TEI: ELTeC-Romane und DraCor-Dramen.
fn tei(s: &str) -> Result<Buch> {
    let x = suite_docx::xml::parse(s)?;
    let h = x.deep("teiHeader").context("Das ist keine TEI-Datei.")?;
    let ts = h.deep("titleStmt");
    let mut autor = ts.and_then(|t| t.deep("author")).map(|e| { let v: Vec<String> = ["forename", "nameLink", "surname"].iter().filter_map(|k| e.deep(k)).map(|e| e.text()).collect(); if v.is_empty() { e.deep("persName").map(|p| p.text()).unwrap_or_else(|| e.kids.iter().map(|k| match k { X::T(t) => t.clone(), X::E(x) if x.name != "idno" => x.text(), _ => String::new() }).collect()) } else { v.join(" ") } }).unwrap_or_default();
    autor = autor.split(" (").next().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
    let mut o = Buch { titel: ts.and_then(|t| t.deep("title")).map(|e| e.text()).unwrap_or_default().split(" : ELTeC").next().unwrap_or("").split(": ELTeC").next().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" "), autor, sprache: x.attr("xml:lang").unwrap_or("").into(), ..Default::default() };
    fn drama(e: &El) -> bool { e.els().any(|k| k.name == "sp" || drama(k)) }
    fn ohne(e: &El) -> String {
        let mut s = String::new();
        for k in &e.kids {
            match k {
                X::T(t) => s.push_str(t),
                X::E(x) if matches!(x.name.as_str(), "note" | "fw" | "figure" | "speaker") => {}
                X::E(x) if matches!(x.name.as_str(), "lb" | "pb") => s.push(' '),
                X::E(x) => s.push_str(&ohne(x)),
            }
        }
        s
    }
    fn go(e: &El, b: &mut Bau) {
        for k in e.els() {
            match k.name.as_str() {
                "head" => b.kopf(&ohne(k)),
                "p" | "l" | "ab" => { let t = ohne(k); if umzug::is_break(&t) { b.szene() } else { b.text(&t) } }
                "milestone" => b.szene(),
                "stage" => { let t = ohne(k); if !t.trim().is_empty() { b.text(&t) } }
                "sp" => {
                    let wer = k.find("speaker").map(|s| s.text().trim().trim_end_matches(['.', ':']).to_string()).unwrap_or_default();
                    let mut rede = vec![];
                    fn teile(e: &El, v: &mut Vec<String>) { for k in e.els() { match k.name.as_str() { "p" | "l" => v.push(ohne(k)), "speaker" | "stage" | "note" => {} , _ => teile(k, v) } } }
                    teile(k, &mut rede);
                    let r = rede.join(" ").split_whitespace().collect::<Vec<_>>().join(" ").replace(['„', '“', '”', '"'], "");
                    if !r.is_empty() { b.text(&format!("{wer}: „{r}“")); }
                }
                "front" | "back" | "teiHeader" | "titlePage" | "castList" | "note" => {}
                "div" | "lg" | "group" | "body" | "text" | "quote" | "floatingText" => { if k.name == "div" && b.k.last().is_some_and(|x| !x.b.is_empty()) && k.find("head").is_none() && k.els().any(|x| matches!(x.name.as_str(), "p" | "sp")) { b.k.push(Kap::default()); } go(k, b) }
                _ => {}
            }
        }
    }
    let mut b = Bau { k: vec![] };
    let t = x.els().find(|e| e.name == "text").context("Die Datei enthält keinen Text.")?;
    if drama(t) { o.genre = "drama".into(); }
    go(t, &mut b);
    o.kap = b.k;
    Ok(o)
}
fn fb2(s: &str) -> Result<Buch> {
    let x = suite_docx::xml::parse(s)?;
    let i = x.deep("title-info");
    let name = |e: &El| ["first-name", "last-name"].iter().filter_map(|k| e.deep(k)).map(|e| e.text()).collect::<Vec<_>>().join(" ");
    let mut o = Buch { titel: i.and_then(|i| i.deep("book-title")).map(|e| e.text()).unwrap_or_default(), autor: i.and_then(|i| i.deep("author")).map(name).unwrap_or_default(), sprache: i.and_then(|i| i.deep("lang")).map(|e| e.text()).unwrap_or_default(), ..Default::default() };
    fn go(e: &El, b: &mut Bau) {
        for k in e.els() {
            match k.name.as_str() {
                "title" => b.kopf(&k.els().map(|p| p.text()).collect::<Vec<_>>().join(" ")),
                "p" | "v" | "subtitle" => { let t = k.text(); if umzug::is_break(&t) { b.szene() } else { b.text(&t) } }
                "empty-line" => {}
                "binary" => {}
                _ => go(k, b),
            }
        }
    }
    let mut b = Bau { k: vec![] };
    for e in x.els().filter(|e| e.name == "body" && e.attr("name").is_none()) { go(e, &mut b); }
    o.kap = b.k;
    Ok(o)
}
fn mobi(d: &[u8]) -> Result<Buch> {
    if d.starts_with(b"\xEADRMION\xEE") || d.starts_with(b"CONT") {
        bail!("Das Kindle-Format KFX kann nicht gelesen werden. Lade das Buch als EPUB, wenn der Händler es ohne Kopierschutz anbietet.");
    }
    let m = mobi::Mobi::new(d.to_vec()).map_err(|_| anyhow::anyhow!("Das ist keine lesbare Kindle-Datei."))?;
    if !matches!(m.encryption(), mobi::headers::Encryption::No) { bail!(SCHUTZ); }
    let mut b = Bau { k: vec![] };
    b.knoten(&umzug::html(&m.content_as_string_lossy()));
    Ok(Buch { titel: m.title(), autor: m.author().unwrap_or_default(), jahr: m.publish_date().and_then(|x| x.get(..4).and_then(|y| y.parse().ok())), kap: b.k, ..Default::default() })
}
/// Reiner Text: Absätze an Leerzeilen, Kapitel an kurzen Zeilen, die so aussehen.
pub fn klartext(t: &str) -> Vec<Kap> {
    let t = t.replace("\r\n", "\n").replace('\u{c}', "\n\n");
    let leer = t.matches("\n\n").count() > 5 || t.matches('\n').count() < 3;
    let mut b = Bau { k: vec![] };
    for p in t.split(if leer { "\n\n" } else { "\n" }) {
        // Trennungen am Zeilenende zurücknehmen
        let mut s = String::new();
        for z in p.lines().map(str::trim).filter(|z| !z.is_empty()) {
            if s.ends_with('-') && z.chars().next().is_some_and(char::is_lowercase) && s.chars().rev().nth(1).is_some_and(char::is_alphabetic) { s.pop(); } else if !s.is_empty() { s.push(' '); }
            s.push_str(z);
        }
        let s = s.trim().trim_matches('_').to_string();
        if s.is_empty() { continue; }
        if umzug::is_break(&s) { b.szene(); } else if ist_kopf(&s) { b.kopf(&s); } else { b.text(&s); }
    }
    b.k
}
fn ist_kopf(s: &str) -> bool {
    if s.chars().count() > 70 || s.split_whitespace().count() > 9 || s.ends_with([',', ';']) { return false; }
    let l = s.to_lowercase();
    let mut w = l.split(|c: char| !c.is_alphanumeric()).filter(|x| !x.is_empty());
    let (a, z) = (w.next().unwrap_or(""), w.next().unwrap_or(""));
    let zahl = |x: &str| !x.is_empty() && (x.chars().all(|c| c.is_ascii_digit()) && x.len() < 4 || x.chars().all(|c| "ivxlc".contains(c)));
    const K: [&str; 14] = ["kapitel", "chapter", "teil", "part", "book", "buch", "prolog", "prologue", "epilog", "epilogue", "vorwort", "nachwort", "akt", "act"];
    const O: [&str; 12] = ["erstes", "zweites", "drittes", "viertes", "fünftes", "sechstes", "siebentes", "siebtes", "achtes", "neuntes", "zehntes", "letztes"];
    K.contains(&a) && !s.ends_with('.') || K.contains(&a) && (zahl(z) || z.is_empty() || s.split_whitespace().count() <= 4) || (O.contains(&a) || a.ends_with("tes")) && K.contains(&z) || zahl(a) && z.is_empty() || zahl(z) && K.contains(&a)
}
const BEIWERK: [&str; 40] = ["inhalt", "impressum", "copyright", "contents", "table of contents", "über den autor", "über die autorin", "about the author", "also by", "weitere bücher", "von derselben", "danksagung", "acknowledg", "anmerkungen", "fußnoten", "footnotes", "notes", "transcriber", "leseprobe", "widmung", "dedication", "register", "index", "literatur", "bibliograph", "newsletter", "werbung", "glossar", "glossary", "illustrations", "list of illus", "verlag", "hinweis", "das buch", "der autor", "die autorin", "titel", "title", "cover", "nachbemerkung"];
/// Vorspann, Lizenztext und Anhänge abtrennen. Die Kapitel bleiben da, zählen aber nicht.
pub fn putzen(k: &mut Vec<Kap>) {
    let marke = |s: &str, w: &str| { let u = s.to_uppercase(); u.contains("PROJECT GUTENBERG") && u.contains(w) && (u.contains("***") || u.contains("EBOOK")) };
    if let Some((i, j)) = k.iter().enumerate().take(40).find_map(|(i, c)| c.b.iter().position(|x| marke(x, "START OF TH")).map(|j| (i, j))) {
        k.drain(..i);
        k[0].b.drain(..=j);
        if k[0].b.is_empty() { k.remove(0); }
    }
    if let Some((i, j)) = k.iter().enumerate().rev().find_map(|(i, c)| c.b.iter().position(|x| marke(x, "END OF TH")).map(|j| (i, j))) {
        k.truncate(i + 1);
        k[i].b.truncate(j);
    }
    k.retain(|c| !c.b.is_empty());
    let viel = k.iter().filter(|c| c.worte() >= 200).count();
    let n = k.len();
    for (i, c) in k.iter_mut().enumerate() {
        let t = c.t.to_lowercase();
        let w = c.worte();
        let rand = i < 6 || i + 8 > n;
        c.aus = viel >= 2 && (rand && w < 4000 && BEIWERK.iter().any(|x| t.starts_with(x)) || rand && w < 60 || w < 15 || t.contains("project gutenberg") || rand && c.b.first().is_some_and(|x| { let l = x.to_lowercase(); w < 600 && (l.contains("isbn") || l.contains("all rights reserved") || l.contains("alle rechte vorbehalten") || l.contains("©")) }));
    }
    if k.iter().all(|c| c.aus) { k.iter_mut().for_each(|c| c.aus = false); }
}
/// Deutsch, Englisch oder etwas anderes? Die häufigsten kleinen Wörter verraten es.
pub fn sprache(k: &[Kap]) -> String {
    let (mut d, mut e, mut n) = (0, 0, 0);
    for w in k.iter().flat_map(|c| &c.b).flat_map(|b| b.split_whitespace()).take(6000) {
        n += 1;
        match w.to_lowercase().as_str() { "der" | "die" | "und" | "das" | "ist" | "nicht" | "ein" | "sie" | "er" | "den" | "zu" | "mit" => d += 1, "the" | "and" | "of" | "to" | "he" | "she" | "it" | "was" | "that" | "with" | "not" | "his" => e += 1, _ => {} }
    }
    if n == 0 || d.max(e) * 25 < n { String::new() } else if d > e { "de".into() } else { "en".into() }
}
pub fn lesen(name: &str, d: &[u8]) -> Result<Buch> {
    let low = name.to_lowercase();
    let ext = low.rsplit('.').next().unwrap_or("");
    let von = |v: Vec<Node>| { let mut b = Bau { k: vec![] }; b.knoten(&v); Buch { kap: b.k, ..Default::default() } };
    let mut o = match ext {
        "acsm" => bail!("Das ist nur ein Abholschein von Adobe, nicht das Buch selbst. Solche Bücher haben einen Kopierschutz und können nicht gelesen werden."),
        "kfx" | "azw8" => return mobi(b"CONT"),
        "epub" | "kepub" => epub(d)?,
        "mobi" | "azw" | "azw3" | "prc" => mobi(d)?,
        "fb2" => fb2(&text_of(d))?,
        "xml" | "tei" => tei(&text_of(d))?,
        "html" | "htm" | "xhtml" => von(umzug::html(&text_of(d))),
        "docx" | "docm" => von(suite_docx::read(d)?.blocks.into_iter().map(|b| b.node).collect()),
        "odt" | "ott" => von(umzug::odt(d)?),
        "rtf" => von(suite_formats::rtf::read(d).content),
        "txt" | "text" | "md" => Buch { kap: klartext(&text_of(d)), ..Default::default() },
        "zip" => {
            // Manche Seiten verpacken das Buch noch einmal
            let mut z = Package::open(d)?;
            let n = z.names().into_iter().find(|n| { let l = n.to_lowercase(); [".epub", ".fb2", ".txt", ".html", ".htm"].iter().any(|e| l.ends_with(e)) }).context("In diesem ZIP liegt kein Buch, das gelesen werden kann.")?;
            let b = z.bytes(&n).context("Datei kann nicht gelesen werden")?;
            return lesen(&n, &b);
        }
        _ => bail!("Dieses Dateiformat wird nicht eingelesen: .{ext}"),
    };
    // Hat das Dokument keine Überschriften, helfen die Zeilen selbst
    if o.kap.len() < 3 && !matches!(ext, "txt" | "text" | "md") {
        let v = klartext(&o.kap.iter().flat_map(|k| k.b.iter().cloned()).collect::<Vec<_>>().join("\n\n"));
        if v.len() > o.kap.len() + 1 { o.kap = v; }
    }
    putzen(&mut o.kap);
    if o.kap.iter().map(Kap::worte).sum::<usize>() < 100 { bail!("In dieser Datei wurde kaum Text gefunden. Vielleicht enthält sie nur Bilder."); }
    let s = sprache(&o.kap);
    if !s.is_empty() || !matches!(o.sprache.get(..2), Some("de" | "en")) { if !s.is_empty() { o.sprache = s; } } else { o.sprache = o.sprache[..2].into(); }
    if o.titel.trim().is_empty() { o.titel = name.rsplit_once('.').map(|x| x.0).unwrap_or(name).replace('_', " "); }
    Ok(o)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    pub fn epub_mit(extra: &[(&str, &str)]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
        let o = zip::write::SimpleFileOptions::default();
        let lang = "Der Regen fiel auf die Stadt und sie ging mit dem Hund nach Hause. ".repeat(60);
        let t = |k: &str, h: &str| format!("<html><body>{h}<p>{k} {lang}</p><p>* * *</p><p>Ein Satz danach.</p></body></html>");
        for (n, d) in [("META-INF/container.xml", r#"<container><rootfiles><rootfile full-path="O/c.opf"/></rootfiles></container>"#.to_string()),
            ("O/c.opf", r#"<package xmlns:dc="d"><metadata><dc:title>Probe</dc:title><dc:creator>A. Autorin</dc:creator><dc:language>de-DE</dc:language></metadata><manifest><item id="n" href="t.ncx" media-type="application/x-dtbncx+xml"/><item id="i" href="i.xhtml"/><item id="a" href="a.xhtml"/><item id="b" href="b.xhtml"/><item id="c" href="c.xhtml"/></manifest><spine><itemref idref="i"/><itemref idref="a"/><itemref idref="b"/><itemref idref="c"/></spine></package>"#.into()),
            ("O/t.ncx", r#"<ncx><navMap><navPoint><navLabel><text>Impressum</text></navLabel><content src="i.xhtml"/></navPoint><navPoint><navLabel><text>Ankunft</text></navLabel><content src="b.xhtml#x"/></navPoint></navMap></ncx>"#.into()),
            ("O/i.xhtml", "<html><body><p>ISBN 978-3 alle Rechte vorbehalten</p></body></html>".into()), ("O/a.xhtml", t("Eins", "<h1>Erster Teil</h1><h2>Kapitel 1</h2>")), ("O/b.xhtml", t("Zwei", "")), ("O/c.xhtml", format!("<html><body><p>Drei {lang}</p></body></html>"))] {
            z.start_file(n, o).unwrap();
            z.write_all(d.as_bytes()).unwrap();
        }
        for (n, d) in extra { z.start_file(*n, o).unwrap(); z.write_all(d.as_bytes()).unwrap(); }
        z.finish().unwrap().into_inner()
    }
    #[test]
    fn epub_kapitel_und_schutz() {
        let b = lesen("x.epub", &epub_mit(&[])).unwrap();
        assert_eq!((b.titel.as_str(), b.autor.as_str(), b.sprache.as_str()), ("Probe", "A. Autorin", "de"));
        let n: Vec<_> = b.kap.iter().map(|k| (k.t.as_str(), k.aus)).collect();
        assert_eq!(n, [("Impressum", true), ("Erster Teil. Kapitel 1", false), ("Ankunft", false)]);
        assert!(b.kap[1].b.contains(&SZENE.to_string()) && b.kap[2].b.last().unwrap().starts_with("Drei"));
        let font = r#"<encryption><EncryptedData><EncryptionMethod Algorithm="http://www.idpf.org/2008/embedding"/></EncryptedData></encryption>"#;
        assert!(lesen("x.epub", &epub_mit(&[("META-INF/encryption.xml", font)])).is_ok());
        let adept = r#"<encryption><EncryptedData><EncryptionMethod Algorithm="http://www.w3.org/2001/04/xmlenc#aes128-cbc"/></EncryptedData></encryption>"#;
        for x in [("META-INF/encryption.xml", adept), ("META-INF/license.lcpl", "{}"), ("META-INF/sinf.xml", "<x/>")] {
            assert!(lesen("x.epub", &epub_mit(&[x])).unwrap_err().to_string().contains("Kopierschutz"));
        }
        assert!(lesen("x.acsm", b"").unwrap_err().to_string().contains("Abholschein"));
    }
    #[test]
    fn klartext_mit_gutenberg() {
        let l = "It was the best of times and he knew that she was not there with the others.\nIt went on and on.\n\n".repeat(40);
        let t = format!("The Project Gutenberg eBook of X\n\nLicence text here\n\n*** START OF THE PROJECT GUTENBERG EBOOK X ***\n\nCHAPTER I\n\n{l}\n\nCHAPTER II.\n\n{l}\n\n* * *\n\n{l}*** END OF THE PROJECT GUTENBERG EBOOK X ***\n\nSection 1. General Terms");
        let b = lesen("x.txt", t.as_bytes()).unwrap();
        assert_eq!(b.kap.iter().map(|k| k.t.as_str()).collect::<Vec<_>>(), ["CHAPTER I", "CHAPTER II."]);
        assert_eq!(b.sprache, "en");
        assert!(!b.kap[1].b.iter().any(|x| x.contains("General") || x.contains("END OF")));
        assert!(ist_kopf("Erstes Kapitel") && ist_kopf("XIV.") && ist_kopf("12") && !ist_kopf("Er ging nach Hause.") && !ist_kopf("Teil des Plans war es, zu gehen."));
    }
    #[test]
    fn tei_roman_und_drama() {
        let l = "Der alte Mann ging in das Haus und sah die Frau nicht. ".repeat(40);
        let r = tei(&format!(r#"<TEI xml:lang="de"><teiHeader><titleStmt><title>Roman : ELTeC ausgabe</title><author>Ott, Ida (1850-1900)</author></titleStmt></teiHeader><text><front><p>weg</p></front><body><div><head>I.</head><head>Am See</head><p>{l}<note>Fußnote</note></p></div><div><p>{l}</p></div></body></text></TEI>"#)).unwrap();
        assert_eq!((r.titel.as_str(), r.autor.as_str(), r.kap.len(), r.kap[0].t.as_str()), ("Roman", "Ott, Ida", 2, "I. Am See"));
        assert!(!r.kap[0].b[0].contains("Fußnote"));
        let d = tei(r#"<TEI xml:lang="de"><teiHeader><titleStmt><title>Stück</title><author>X</author></titleStmt></teiHeader><text><body><div type="scene"><head>Erste Szene</head><stage>Nacht.</stage><sp><speaker>FAUST.</speaker><p>Habe nun, ach!</p></sp></div></body></text></TEI>"#).unwrap();
        assert_eq!(d.genre, "drama");
        assert_eq!(d.kap[0].b, ["Nacht.", "FAUST: „Habe nun, ach!“"]);
    }
}
