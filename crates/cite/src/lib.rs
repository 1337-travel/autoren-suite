//! Belege und Literaturverzeichnis nach CSL. Der Druck setzt sie mit Typst, Word und E-Book bekommen hier denselben Stil.
use anyhow::{anyhow, bail, Result};
use hayagriva::archive::{locales, ArchivedStyle};
use hayagriva::citationberg::{taxonomy::Locator, FontStyle, FontVariant, FontWeight, IndependentStyle, LocaleCode, Style, StyleClass, TextDecoration, VerticalAlign};
use hayagriva::{BibliographyDriver, BibliographyRequest, CitationItem, CitationRequest, ElemChild, ElemChildren, Entry, Formatted, Library, LocatorPayload, SpecificLocator};
use std::collections::{HashMap, VecDeque};
use suite_core::book::Book;
use suite_core::markdown::parse_inline;
use suite_core::{Mark, Node};

pub fn bibtex(b: &Book) -> (String, Vec<String>) {
    let mut o = String::new();
    let mut keys = vec![];
    for s in b.sources.values() {
        let g = |k: &str| s.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let key: String = g("key").chars().filter(|c| c.is_alphanumeric() || "-_:.".contains(*c)).collect();
        if key.is_empty() || keys.contains(&key) {
            continue;
        }
        let kind = if g("type").is_empty() { "book".into() } else { g("type") };
        o.push_str(&format!("@{kind}{{{key},\n"));
        for (f, t) in [("author", "author"), ("editor", "editor"), ("title", "title"), ("subtitle", "subtitle"), ("year", "year"), ("publisher", "publisher"), ("place", "address"), ("journal", "journal"), ("booktitle", "booktitle"), ("volume", "volume"), ("number", "number"), ("pages", "pages"), ("edition", "edition"), ("doi", "doi"), ("url", "url"), ("accessed", "urldate"), ("isbn", "isbn"), ("translator", "translator")] {
            let v = g(f);
            if !v.is_empty() {
                let v = if f == "author" || f == "editor" || f == "translator" { v.split(';').map(|x| x.trim()).collect::<Vec<_>>().join(" and ") } else { v };
                let v: String = v.chars().flat_map(|c| match c { '{' | '}' | '\\' => vec![], '&' | '%' | '#' | '_' | '$' if f != "url" && f != "doi" => vec!['\\', c], c => vec![c] }).collect();
                o.push_str(&format!("  {t} = {{{v}}},\n"));
            }
        }
        o.push_str("}\n");
        keys.push(key);
    }
    (o, keys)
}

/// Mitgelieferter Stil über den Namen oder eine eigene .csl-Datei.
pub fn style(name: &str, csl: Option<&str>) -> Result<IndependentStyle> {
    if let Some(x) = csl {
        if x.len() > 2_000_000 {
            bail!("Die Stildatei ist zu groß.");
        }
        return match Style::from_xml(x).map_err(|e| anyhow!("Das ist keine gültige CSL-Datei: {e}"))? {
            Style::Independent(s) if s.bibliography.is_some() || s.settings.class == StyleClass::Note || !s.citation.layout.elements.is_empty() => Ok(s),
            Style::Independent(_) => bail!("Der Stil enthält keine Angaben für Belege."),
            Style::Dependent(d) => bail!("Dieser Stil verweist nur auf einen anderen. Lade stattdessen: {}", d.parent_link.href),
        };
    }
    match ArchivedStyle::by_name(name).unwrap_or(ArchivedStyle::by_name("chicago-author-date").ok_or_else(|| anyhow!("Zitierstil fehlt"))?).get() {
        Style::Independent(s) => Ok(s),
        Style::Dependent(_) => bail!("Zitierstil fehlt: {name}"),
    }
}
pub fn style_title(csl: &str) -> Result<String> {
    Ok(style("", Some(csl))?.info.title.value)
}

#[derive(Default, Debug)]
pub struct Cited {
    /// Belege gehören bei diesem Stil in Fußnoten
    pub note: bool,
    /// Verzeichnis in der Reihenfolge des Stils: Kürzel und Text
    pub entries: Vec<(String, Vec<Node>)>,
    waiting: HashMap<String, VecDeque<Vec<Node>>>,
    last: HashMap<String, Vec<Node>>,
}
fn sign(n: &Node) -> String {
    [n.attr("keys"), n.attr("locator"), n.attr("prefix")].join("\u{1}")
}
impl Cited {
    /// Text für die nächste Stelle mit diesem Beleg. Gleiche Belege können je nach Stelle verschieden lauten (ebd., Nummern).
    pub fn take(&mut self, n: &Node) -> Option<Vec<Node>> {
        let k = sign(n);
        if let Some(v) = self.waiting.get_mut(&k).and_then(|q| q.pop_front()) {
            self.last.insert(k, v.clone());
            return Some(v);
        }
        self.last.get(&k).cloned()
    }
}

fn text(f: &Formatted, link: Option<&str>, o: &mut Vec<Node>) {
    if f.text.is_empty() {
        return;
    }
    let mut n = Node::text(&f.text);
    let x = f.formatting;
    if x.font_style == FontStyle::Italic {
        n = n.mark(Mark::new("em"));
    }
    if x.font_weight == FontWeight::Bold {
        n = n.mark(Mark::new("strong"));
    }
    if x.font_variant == FontVariant::SmallCaps {
        n = n.mark(Mark::new("smallcaps"));
    }
    if x.text_decoration == TextDecoration::Underline {
        n = n.mark(Mark::new("underline"));
    }
    match x.vertical_align {
        VerticalAlign::Sup => n = n.mark(Mark::new("sup")),
        VerticalAlign::Sub => n = n.mark(Mark::new("sub")),
        _ => {}
    }
    if let Some(l) = link.filter(|l| l.starts_with("http")) {
        n = n.mark(Mark::new("link").with("href", l));
    }
    // Gleich formatierte Stücke zusammenlegen
    match o.last_mut() {
        Some(p) if p.marks == n.marks => p.text = Some(p.text.take().unwrap_or_default() + n.text.as_deref().unwrap_or("")),
        _ => o.push(n),
    }
}
fn flat(c: &ElemChild, o: &mut Vec<Node>) {
    match c {
        ElemChild::Text(f) => text(f, None, o),
        ElemChild::Elem(e) => {
            if e.display.is_some() && !o.is_empty() {
                text(&Formatted { text: " ".into(), formatting: Default::default() }, None, o);
            }
            e.children.0.iter().for_each(|c| flat(c, o))
        }
        ElemChild::Markup(m) => text(&Formatted { text: m.clone(), formatting: Default::default() }, None, o),
        ElemChild::Link { text: f, url } => text(f, Some(url), o),
        ElemChild::Transparent { .. } => {}
    }
}
fn all(c: &ElemChildren) -> Vec<Node> {
    let mut o = vec![];
    c.0.iter().for_each(|c| flat(c, &mut o));
    o
}

fn walk(n: &Node, o: &mut Vec<Node>) {
    match n.kind.as_str() {
        "citation" => o.push(n.clone()),
        "footnote" => parse_inline(n.attr("text")).iter().for_each(|x| walk(x, o)),
        _ => n.content.iter().for_each(|x| walk(x, o)),
    }
}
/// Alle Belege des Buchs in Lesereihenfolge setzen.
pub fn format(b: &Book, name: &str, csl: Option<&str>) -> Result<Cited> {
    let mut l = vec![];
    b.units.iter().for_each(|u| walk(&u.node, &mut l));
    if l.is_empty() {
        return Ok(Cited::default());
    }
    let st = style(name, csl)?;
    let (bib, _) = bibtex(b);
    let lib: Library = hayagriva::io::from_biblatex_str(&bib).map_err(|e| anyhow!("Quellenangaben: {}", e.first().map(|x| x.to_string()).unwrap_or_default()))?;
    let loc = locales();
    let code = LocaleCode(match b.lang.as_str() { "de" => "de-DE", "en" => "en-US", x => x }.into());
    let clean = |k: &str| k.trim().chars().filter(|c| c.is_alphanumeric() || "-_:.".contains(*c)).collect::<String>();
    let mut out = Cited { note: st.settings.class == StyleClass::Note, ..Default::default() };
    let mut dr = BibliographyDriver::new();
    let mut who = vec![];
    for (i, n) in l.iter().enumerate() {
        let found: Vec<&Entry> = n.attr("keys").split(',').filter_map(|k| lib.get(&clean(k))).collect();
        if found.is_empty() {
            continue;
        }
        let end = found.len() - 1;
        let lt = n.attr("locator").trim();
        // „S. 12“ → Seitenangabe des Stils, anderes wörtlich
        let (kind, val) = match ["S. ", "S.", "p. ", "pp. ", "p."].iter().find_map(|p| lt.strip_prefix(p)).or(Some(lt).filter(|x| x.starts_with(|c: char| c.is_ascii_digit()))) {
            Some(v) => (Locator::Page, v.trim()),
            None => (Locator::Custom, lt),
        };
        let items = found.iter().enumerate().map(|(j, e)| CitationItem::with_locator(*e, (j == end && !val.is_empty()).then_some(SpecificLocator(kind, LocatorPayload::Str(val))))).collect();
        dr.citation(CitationRequest::new(items, &st, Some(code.clone()), &loc, Some(i + 1)));
        who.push(n);
    }
    let r = dr.finish(BibliographyRequest { style: &st, locale: Some(code), locale_files: &loc });
    for (n, c) in who.iter().zip(&r.citations) {
        let mut t = all(&c.citation);
        let pre = n.attr("prefix").trim();
        if !pre.is_empty() {
            // „vgl.“ in die Klammer hinein, sonst davor
            let first = t.iter_mut().find(|x| x.text.is_some());
            if let Some(x) = first {
                let s = x.text.take().unwrap_or_default();
                x.text = Some(match s.strip_prefix(['(', '[']) {
                    Some(rest) => format!("{}{pre} {rest}", &s[..1]),
                    None => format!("{pre} {s}"),
                });
            }
        }
        out.waiting.entry(sign(n)).or_default().push_back(t);
    }
    if let Some(bi) = r.bibliography {
        for i in bi.items {
            let mut t = vec![];
            if let Some(f) = &i.first_field {
                flat(f, &mut t);
                text(&Formatted { text: " ".into(), formatting: Default::default() }, None, &mut t);
            }
            t.extend(all(&i.content));
            out.entries.push((i.key, t));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn book() -> Book {
        let mut b = Book { lang: "de".into(), ..Default::default() };
        b.sources.insert("1".into(), json!({"key": "kant1781", "type": "book", "author": "Kant, Immanuel", "title": "Kritik der reinen Vernunft", "year": "1781", "place": "Riga", "publisher": "Hartknoch"}));
        b.sources.insert("2".into(), json!({"key": "arendt", "type": "article", "author": "Arendt, Hannah; Blücher, Heinrich", "title": "Über Mühlen & Macht", "journal": "Merkur", "volume": "3", "pages": "12--19", "year": "1951"}));
        let c = |k: &str, l: &str, p: &str| Node::new("citation").with("keys", k).with("locator", l).with("prefix", p);
        let n = Node::doc(vec![Node::new("paragraph").children(vec![c("kant1781", "S. 12", "vgl."), Node::text("x"), c("arendt,kant1781", "", ""), Node::new("footnote").with("text", "Siehe [@kant1781, S. 12]"), c("fehlt", "", "")])]);
        b.units = vec![suite_core::book::Unit { id: "a".into(), kind: "scene".into(), title: "".into(), synopsis: "".into(), depth: 1, number: 0, node: n, meta: Default::default() }];
        b
    }
    fn plain(v: &[Node]) -> String {
        v.iter().filter_map(|n| n.text.clone()).collect()
    }
    #[test]
    fn stile() {
        let b = book();
        let n = &b.units[0].node.content[0].content;
        for (s, note) in [("chicago-author-date", false), ("apa", false), ("ieee", false), ("chicago-notes", true), ("iso-690-author-date", false)] {
            let mut c = format(&b, s, None).unwrap();
            let t: Vec<String> = [&n[0], &n[2], &n[4]].iter().map(|x| c.take(x).map(|v| plain(&v)).unwrap_or_default()).collect();
            println!("{s}: {t:?}");
            for e in &c.entries {
                println!("   {} {}", e.0, plain(&e.1));
            }
            assert_eq!((c.note, c.entries.len()), (note, 2), "{s}");
            assert!(t[0].contains("vgl.") && t[2].is_empty() && !t[1].is_empty(), "{t:?}");
            assert!(c.entries.iter().any(|e| e.1.iter().any(|x| x.has_mark("em"))), "Titel kursiv");
        }
        assert!(style("", Some("<style>")).is_err());
    }
}
