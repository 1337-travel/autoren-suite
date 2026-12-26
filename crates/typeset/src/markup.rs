//! Buch → Typst-Quelltext.
use std::collections::BTreeMap;
use crate::layout::Layout;
use suite_core::book::Book;
use suite_core::markdown::parse_inline;
use suite_core::Node;

pub fn q(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '\\' => o.push_str("\\\\"),
            '"' => o.push_str("\\\""),
            '\n' => o.push_str("\\n"),
            '\t' => o.push_str("\\t"),
            '\r' => {}
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// Sortierschlüssel nach DIN 5007 (1: Lexikon ä=a, 2: Telefonbuch ä=ae).
pub fn sort_key(s: &str, variant: &str) -> String {
    let two = variant.ends_with('2');
    let mut o = String::new();
    for c in s.to_lowercase().chars() {
        match c {
            'ä' => o.push_str(if two { "ae" } else { "a" }),
            'ö' => o.push_str(if two { "oe" } else { "o" }),
            'ü' => o.push_str(if two { "ue" } else { "u" }),
            'ß' => o.push_str("ss"),
            'é' | 'è' | 'ê' | 'ë' => o.push('e'),
            'á' | 'à' | 'â' | 'å' | 'ã' => o.push('a'),
            'í' | 'ì' | 'î' | 'ï' => o.push('i'),
            'ó' | 'ò' | 'ô' | 'õ' | 'ø' => o.push('o'),
            'ú' | 'ù' | 'û' => o.push('u'),
            'ç' => o.push('c'),
            'ñ' => o.push('n'),
            c if c.is_alphanumeric() || c == ' ' => o.push(c),
            _ => {}
        }
    }
    // Bei Gleichstand entscheidet das Original (ä nach a)
    format!("{}\u{1}{}", o.trim(), s)
}

struct G<'a> {
    b: &'a Book,
    l: &'a Layout,
    out: String,
    endnotes: Vec<(String, String)>,
    end_kind: bool,
    cites: suite_cite::Cited,
    in_note: bool,
    cited: bool,
    indexed: bool,
    figs: usize,
    /// letzte Überschriftenebene und Ebene des Kapitels
    hl: i64,
    sp: bool,
    speech: Option<(String, String)>,
    /// Seitensperre: Block → Seitennummern, die dort beginnen
    locks: std::collections::HashMap<usize, Vec<String>>,
    /// Drehbuch: Kennung der laufenden Szene für die Blockanker
    unit: String,
    top: i64,
    de: bool,
    pub warn: Vec<String>,
    /// Satz in Stücken: Verzeichnisse werden selbst geführt
    seg: bool,
    print: bool,
    verse: usize,
    notes: usize,
    caps: usize,
    refs: Vec<String>,
    heads: Vec<Head>,
    pics: Vec<Head>,
}
/// Eintrag für Inhalts- und Abbildungsverzeichnis: Ebene, Text, Marke
#[derive(Debug, Clone, PartialEq)]
pub struct Head {
    pub level: i64,
    pub text: String,
    pub mark: String,
}
/// Eintrag aus dem Register eines anderen Stücks oder Bands
#[derive(Debug, Clone, PartialEq)]
pub struct Reg {
    pub t: String,
    pub s: String,
    pub k: String,
    pub sk: String,
    pub m: bool,
    pub see: String,
    pub r: String,
    /// Band und Seite
    pub p: (u32, u32),
}
/// Was beim Satz eines Stücks über den Rest des Werks bekannt ist.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Known {
    /// Marke → (Band, Seite)
    pub pages: std::collections::HashMap<String, (u32, u32)>,
    pub regs: Vec<Reg>,
}
/// Angaben zum Band
#[derive(Debug, Clone, Default)]
pub struct BandInfo {
    pub nr: u32,
    pub of: u32,
    pub title: String,
    /// Fremde Register aufnehmen
    pub index_all: bool,
    pub index_own: bool,
    /// Register, die es im ganzen Werk gibt
    pub regs: Vec<String>,
    /// Bände mit Titel und Kapiteln für den Überblick
    pub overview: Vec<(u32, String, Vec<Head>)>,
}
pub struct Part {
    pub src: String,
    /// Marken, auf die dieses Stück verweist
    pub refs: Vec<String>,
    /// Fußnoten und Abbildungen davor
    pub notes: usize,
    pub caps: usize,
    pub index: bool,
}
pub fn roman(n: u32) -> String {
    let mut n = n;
    let mut o = String::new();
    for (v, s) in [(100, "C"), (90, "XC"), (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")] {
        while n >= v {
            o.push_str(s);
            n -= v;
        }
    }
    o
}

fn words_de(n: usize) -> String {
    const E: [&str; 20] = ["Null", "Eins", "Zwei", "Drei", "Vier", "Fünf", "Sechs", "Sieben", "Acht", "Neun", "Zehn", "Elf", "Zwölf", "Dreizehn", "Vierzehn", "Fünfzehn", "Sechzehn", "Siebzehn", "Achtzehn", "Neunzehn"];
    const Z: [&str; 10] = ["", "", "zwanzig", "dreißig", "vierzig", "fünfzig", "sechzig", "siebzig", "achtzig", "neunzig"];
    let s = if n < 20 {
        E[n].to_string()
    } else if n < 100 {
        let e = match n % 10 { 0 => String::new(), 1 => "einund".into(), k => format!("{}und", E[k].to_lowercase()) };
        format!("{e}{}", Z[n / 10])
    } else {
        n.to_string()
    };
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}
fn words_en(n: usize) -> String {
    const E: [&str; 20] = ["Zero", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten", "Eleven", "Twelve", "Thirteen", "Fourteen", "Fifteen", "Sixteen", "Seventeen", "Eighteen", "Nineteen"];
    const Z: [&str; 10] = ["", "", "Twenty", "Thirty", "Forty", "Fifty", "Sixty", "Seventy", "Eighty", "Ninety"];
    if n < 20 { E[n].into() } else if n < 100 { if n % 10 == 0 { Z[n / 10].into() } else { format!("{}-{}", Z[n / 10], E[n % 10]) } } else { n.to_string() }
}

impl G<'_> {
    fn inline(&mut self, v: &[Node]) -> String {
        let mut s = String::new();
        for n in v {
            if n.has_mark("del") {
                continue;
            }
            let mut t = match n.kind.as_str() {
                "text" => format!("#{}", q(n.text.as_deref().unwrap_or(""))),
                "hard_break" => "#linebreak()".into(),
                "footnote" => {
                    let was = std::mem::replace(&mut self.in_note, true);
                    let c = self.inline(&parse_inline(n.attr("text")));
                    self.in_note = was;
                    if self.end_kind || n.attr("kind").starts_with("end") {
                        self.endnotes.push((String::new(), c));
                        format!("#super[#{}]", q(&self.endnotes.len().to_string()))
                    } else {
                        self.notes += 1;
                        format!("#footnote[{c}]")
                    }
                }
                "citation" => match self.cites.take(n) {
                    Some(t) => {
                        self.cited = true;
                        let foot = self.cites.note && !self.in_note;
                        if foot && self.end_kind {
                            let c = self.inline(&t);
                            self.endnotes.push((String::new(), c));
                            format!("#super[#{}]", q(&self.endnotes.len().to_string()))
                        } else if foot {
                            self.notes += 1;
                            format!("#footnote[{}]", self.inline(&t))
                        } else {
                            self.inline(&t)
                        }
                    }
                    None => {
                        self.warn.push(format!("Quelle fehlt im Verzeichnis: {}", n.attr("keys")));
                        format!("#{}", q(&format!("[{}?]", n.attr("keys"))))
                    }
                },
                "xref" => {
                    let k = format!("u-{}", n.attr("target"));
                    self.refs.push(k.clone());
                    format!("#verweis({}, {}, [#{}])", q(&k), q(if self.de { "S.\u{202F}" } else { "p.\u{202F}" }), q(n.attr("text")))
                }
                "index_mark" => {
                    self.indexed = true;
                    let reg = if n.attr("register").is_empty() { "sach" } else { n.attr("register") };
                    format!(
                        "#[#metadata((t: {}, s: {}, k: {}, sk: {}, m: {}, see: {}, r: {})) <reg>]",
                        q(n.attr("term")),
                        q(n.attr("sub")),
                        q(&sort_key(n.attr("term"), &self.l.index_sort)),
                        q(&sort_key(n.attr("sub"), &self.l.index_sort)),
                        n.attr_b("main"),
                        q(n.attr("see")),
                        q(reg)
                    )
                }
                _ => continue,
            };
            for m in n.marks.iter().rev() {
                t = match m.kind.as_str() {
                    "strong" => format!("#strong[{t}]"),
                    "em" => format!("#emph[{t}]"),
                    "underline" => format!("#underline[{t}]"),
                    "strike" => format!("#strike[{t}]"),
                    "sup" => format!("#super[{t}]"),
                    "sub" => format!("#sub[{t}]"),
                    "smallcaps" => format!("#kapitaelchen[{t}]"),
                    "code" => format!("#text(font: \"Courier Prime\", size: 0.92em)[{t}]"),
                    "lang" => format!("#text(lang: {})[{t}]", q(&m.attr("lang").chars().take(2).collect::<String>())),
                    _ => t,
                };
            }
            s.push_str(&t);
        }
        s
    }
    /// Überschrift für das Inhaltsverzeichnis vormerken; gibt die Marke im Text zurück.
    fn head(&mut self, level: i64, text: String) -> String {
        let mark = format!("h-{}", self.heads.len());
        self.heads.push(Head { level, text, mark: mark.clone() });
        format!("#[#metadata(\"\") #label({})]", q(&mark))
    }
    fn blocks(&mut self, v: &[Node], first: bool) {
        for (i, n) in v.iter().enumerate() {
            if self.sp && !self.unit.is_empty() && anchors(n) {
                self.close_speech();
                if let Some(l) = self.locks.get(&i) {
                    self.out.push_str(&format!("#pagebreak(weak: true)\n#[#metadata(({},)) <gs>]\n", l.iter().map(|x| q(x)).collect::<Vec<_>>().join(", ")));
                }
                self.out.push_str(&format!("#[#metadata(\"\") <b-{}-{i}>]\n", self.unit));
            }
            self.block(n, first && i == 0);
        }
        self.close_speech();
    }
    fn wrap_align(&self, n: &Node, s: String) -> String {
        match n.attr("align") {
            "center" => format!("#align(center)[#set par(first-line-indent: 0pt, justify: false)\n{s}]"),
            "right" => format!("#align(right)[#set par(first-line-indent: 0pt, justify: false)\n{s}]"),
            "left" => format!("#[#set par(justify: false)\n{s}]"),
            _ => s,
        }
    }
    fn block(&mut self, n: &Node, first: bool) {
        if !(n.kind == "screenplay" && matches!(n.attr("kind"), "character" | "dialogue" | "paren")) {
            self.close_speech();
        }
        match n.kind.as_str() {
            "paragraph" => {
                if n.content.is_empty() {
                    self.out.push_str("#leerzeile\n\n");
                    return;
                }
                let s = if first && (self.l.drop_cap || self.l.first_caps) { self.opening(n) } else { self.inline(&n.content) };
                let s = self.wrap_align(n, s);
                self.out.push_str(&s);
                self.out.push_str("\n\n");
            }
            "heading" => {
                let s = self.inline(&n.content);
                // Ebenen für Lesezeichen und Tags ohne Lücke zählen, Aussehen nach der Ebene im Text
                let style = n.attr_i("level", 2).clamp(2, 5);
                let lv = (style - 1 + self.top).min(self.hl + 1);
                self.hl = lv;
                let m = if self.seg && lv <= 2 { self.head(lv, n.plain()) } else { String::new() };
                self.out.push_str(&format!("#zwischen({style}, {lv})[{m}{s}]\n\n"));
            }
            "verse" => {
                let s = if self.l.verse_numbers > 0 {
                    let mut o = String::new();
                    for (i, z) in n.content.split(|x| x.kind == "hard_break").enumerate() {
                        self.verse += 1;
                        if i > 0 {
                            o.push_str("#linebreak()");
                        }
                        if self.verse.is_multiple_of(self.l.verse_numbers as usize) {
                            o.push_str(&format!("#verszahl({})", self.verse));
                        }
                        o.push_str(&self.inline(z));
                    }
                    o
                } else {
                    self.inline(&n.content)
                };
                self.out.push_str(&format!("#vers[{s}]\n\n"));
            }
            "message" => {
                let s = self.inline(&n.content);
                self.out.push_str(&format!("#nachricht({}, {}, [{s}])\n\n", if n.attr("side") == "r" { "right" } else { "left" }, if n.attr("name").is_empty() { "none".into() } else { q(n.attr("name")) }));
            }
            "code_block" => {
                let t = n.plain();
                self.out.push_str(&format!("#block(inset: (left: 1em), text(font: \"Courier Prime\", raw(block: true, {})))\n\n", q(&t)));
            }
            "scene_break" => self.out.push_str("#trenner\n\n"),
            "page_break" => self.out.push_str("#pagebreak(weak: true)\n\n"),
            "blockquote" => {
                self.out.push_str("#zitat[\n");
                self.blocks(&n.content, false);
                self.out.push_str("]\n\n");
            }
            "callout" => {
                self.out.push_str(&format!("#kasten({}, {})[\n", q(n.attr("title")), q(n.attr("art"))));
                self.blocks(&n.content, false);
                self.out.push_str("]\n\n");
            }
            "bullet_list" | "ordered_list" => {
                let k = if n.kind == "ordered_list" { format!("enum(start: {}, ", n.attr_i("start", 1)) } else { "list(".into() };
                self.out.push_str(&format!("#{k}"));
                for it in &n.content {
                    self.out.push('[');
                    self.blocks(&it.content, false);
                    self.out.push_str("],");
                }
                self.out.push_str(")\n\n");
            }
            "table" => self.table(n),
            "image" => {
                let src = n.attr("src").to_string();
                if !self.b.media.contains_key(&src) {
                    self.warn.push("Ein Bild fehlt im Projekt.".into());
                    return;
                }
                self.figs += 1;
                let alt = if n.attr("alt").is_empty() { String::new() } else { format!(", alt: {}", q(n.attr("alt"))) };
                let p = q(&format!("m/{src}"));
                let a = if n.attr("alt").is_empty() { "none".to_string() } else { q(n.attr("alt")) };
                if n.attr_b("spread") {
                    self.out.push_str(&format!("#doppelbild({p}, {a})\n\n"));
                    return;
                }
                if n.attr_b("full") {
                    let t = if n.attr("overlay").trim().is_empty() {
                        "none".into()
                    } else {
                        let c: Vec<String> = n.attr("overlay").split('\n').map(|x| self.inline(&parse_inline(x))).collect();
                        format!("bildtext({}, {}, [{}])", match n.attr("pos") { "oben" => "top + center", "mitte" => "horizon + center", _ => "bottom + center" }, if n.attr("ink") == "hell" { if self.print { "cmyk(0%, 0%, 0%, 0%)" } else { "white" } } else { "schwarz" }, c.join("#linebreak()"))
                    };
                    self.out.push_str(&format!("#vollbild({p}, {a}, {t})\n\n"));
                    return;
                }
                let img = format!("image({}, width: {}%{alt})", q(&format!("m/{src}")), n.attr_i("width", 100).clamp(5, 100));
                if n.attr("caption").is_empty() {
                    self.out.push_str(&format!("#block(width: 100%, above: 1.2em, below: 1.2em, align(center, {img}))\n\n"));
                } else {
                    let mut c = self.inline(&parse_inline(n.attr("caption")));
                    self.caps += 1;
                    if self.seg {
                        let mark = format!("a-{}", self.caps);
                        self.pics.push(Head { level: 1, text: format!("{} {}: {}", if self.de { "Abbildung" } else { "Figure" }, self.caps, parse_inline(n.attr("caption")).iter().map(|x| x.plain()).collect::<String>()), mark: mark.clone() });
                        c = format!("#[#metadata(\"\") #label({})]{c}", q(&mark));
                    }
                    self.out.push_str(&format!("#figure({img}, caption: [{c}], kind: image, supplement: [{}])\n\n", if self.de { "Abbildung" } else { "Figure" }));
                }
            }
            "screenplay" => {
                // Überarbeitete Zeilen: Sternchen am rechten Rand wie im Produktionsdrehbuch
                let mut s = self.inline(&n.content);
                if self.sp && n.content.iter().any(|c| c.has_mark("revision")) {
                    s.push_str("#sternchen");
                }
                if self.sp && matches!(n.attr("kind"), "character" | "dialogue" | "paren") {
                    let k = n.attr("kind");
                    if k == "character" {
                        self.close_speech();
                        self.speech = Some((s, String::new()));
                    } else if let Some((_, b)) = &mut self.speech {
                        b.push_str(&format!("#sp-{}[{s}]\n", if k == "paren" { "klammer" } else { "dialog" }));
                    } else {
                        self.out.push_str(&format!("#sp-{}[{s}]\n\n", if k == "paren" { "klammer" } else { "dialog" }));
                    }
                    return;
                }
                self.out.push_str(&format!("#sp-{}[{s}]\n\n", match n.attr("kind") { "scene" => "szene", "character" => "figur", "dialogue" => "dialog", "paren" => "klammer", "transition" => "uebergang", _ => "handlung" }));
            }
            _ => self.blocks(&n.content, false),
        }
    }
    /// Rede einer Figur als Einheit: Bei Seitenwechsel stehen (MEHR) und der Name mit (FORTS.).
    fn close_speech(&mut self) {
        if let Some((n, b)) = self.speech.take() {
            self.out.push_str(&if b.is_empty() { format!("#sp-figur[{n}]\n\n") } else { format!("#sp-rede([{n}], [{b}])\n\n") });
        }
    }
    /// Kapitelanfang mit Initiale oder Kapitälchen.
    fn opening(&mut self, n: &Node) -> String {
        let mut c = n.content.clone();
        let Some(f) = c.first_mut().filter(|f| f.kind == "text" && f.marks.is_empty()) else { return self.inline(&n.content) };
        let t = f.text.clone().unwrap_or_default();
        if self.l.drop_cap {
            let mut e = 0;
            for ch in t.chars() {
                e += ch.len_utf8();
                if ch.is_alphanumeric() {
                    break;
                }
            }
            // Der erste Textlauf muss zwei Zeilen neben der Initiale füllen können
            if t.chars().count() > 230 {
                let cap = t[..e].to_string();
                let w: Vec<String> = t[e..].split(' ').map(q).collect();
                c.remove(0);
                let rest = self.inline(&c);
                return format!("#initiale({}, ({},), [{rest}])", q(&cap), w.join(", "));
            }
            return self.inline(&n.content);
        }
        let e = t.match_indices(' ').nth(2).map(|x| x.0).unwrap_or(t.len());
        let caps = t[..e].to_string();
        f.text = Some(t[e..].to_string());
        format!("#kapitaelchen[#{}]{}", q(&caps), self.inline(&c))
    }
    fn table(&mut self, n: &Node) {
        let cols: i64 = n.content.iter().map(|r| r.content.iter().map(|c| c.attr_i("colspan", 1)).sum()).max().unwrap_or(1);
        if n.attr_b("parallel") {
            self.out.push_str(&format!("#nebeneinander({cols}, "));
            for c in n.content.iter().flat_map(|r| &r.content) {
                self.out.push('[');
                self.blocks(&c.content, false);
                self.out.push_str("], ");
            }
            self.out.push_str(")\n\n");
            return;
        }
        self.out.push_str(&format!("#tabelle({cols}, "));
        let mut head = true;
        for r in &n.content {
            let is_head = head && !r.content.is_empty() && r.content.iter().all(|c| c.kind == "table_header");
            if is_head {
                self.out.push_str("table.header(");
            }
            for c in &r.content {
                self.out.push_str(&format!("table.cell(colspan: {}, rowspan: {})[", c.attr_i("colspan", 1).max(1), c.attr_i("rowspan", 1).max(1)));
                if c.kind == "table_header" {
                    self.out.push_str("#set text(weight: \"bold\")\n");
                }
                self.blocks(&c.content, false);
                self.out.push_str("], ");
            }
            if is_head {
                self.out.push_str("), ");
            }
            head = false;
        }
        self.out.push_str(")\n\n");
    }
}

pub struct Out {
    /// Vorspann mit allen Festlegungen, gilt für jedes Stück
    pub head: String,
    pub parts: Vec<Part>,
    pub heads: Vec<Head>,
    pub pics: Vec<Head>,
    pub files: Vec<(String, Vec<u8>)>,
    pub warnings: Vec<String>,
}

pub struct Geo {
    pub inner: f64,
    pub outer: f64,
    pub top: f64,
    pub bottom: f64,
    pub bleed: f64,
    pub print: bool,
    /// Leere Seiten am Ende
    pub fill: u32,
    /// Seiten im Ganzen, für ein Bild über den Farbschnitt
    pub total: u32,
    /// Seiten in den Bänden davor
    pub start: u32,
}
/// Farbe für Typst: im Druck CMYK, sonst wie angegeben.
fn color(hex: &str, print: bool) -> Option<String> {
    let v = u32::from_str_radix(hex.strip_prefix('#')?, 16).ok().filter(|_| hex.len() == 7)?;
    if !print {
        return Some(format!("rgb({})", q(hex)));
    }
    let c = [v >> 16 & 255, v >> 8 & 255, v & 255].map(|x| x as f64 / 255.0);
    let k = 1.0 - c.iter().cloned().fold(0.0, f64::max);
    let f = |x: f64| if k >= 1.0 { 0.0 } else { (1.0 - x - k) / (1.0 - k) * 100.0 };
    Some(format!("cmyk({:.0}%, {:.0}%, {:.0}%, {:.0}%)", f(c[0]), f(c[1]), f(c[2]), k * 100.0))
}
/// Hilfen für Verweise und Verzeichnisse. Stehen hinter `fern`, `regfern` und `band`, weil sie diese Werte festhalten.
const TAIL: &str = r##"#let zahl(p) = if p == 0 { "000" } else { str(p) }
#let verweis(z, v, t) = context {
  let a = query(label(z))
  if a.len() > 0 { [#v#str(counter(page).at(a.first().location()).first())] } else if z in fern {
    let (b, s) = fern.at(z)
    if b != band { [#bandwort#bandname(b), ] }
    [#v#zahl(s)]
  } else { t }
}
#let verz(e, t, s) = block(width: 100%, above: if e == 1 { 1.1em } else { 0.62em }, below: 0pt, inset: (left: 1.2em * (e - 1)), [#t #box(width: 1fr, repeat(gap: 0.15em)[.]) #s])
"##;
pub(crate) fn prelude(p: &Part, band: u32, known: &Known, regs: &[Reg], skip: bool, offset: u32) -> String {
    let mut o = String::from("#let fern = (:");
    let mut any = false;
    let mut seen = std::collections::BTreeSet::new();
    for r in &p.refs {
        if seen.insert(r) {
            let (b, s) = known.pages.get(r).copied().unwrap_or((band, 0));
            o.push_str(&format!("{}{}: ({b}, {s})", if any { ", " } else { "" }, q(r)));
            any = true;
        }
    }
    if any {
        o = o.replacen("(:", "(", 1);
    }
    o.push_str(")\n#let regfern = (");
    if p.index {
        for r in regs {
            o.push_str(&format!("(t: {}, s: {}, k: {}, sk: {}, m: {}, see: {}, r: {}, p: {}),", q(&r.t), q(&r.s), q(&r.k), q(&r.sk), r.m, q(&r.see), q(&r.r), r.p.0 as u64 * 100_000 + r.p.1 as u64));
        }
    }
    o.push_str(&format!(")\n#let band = {band}\n"));
    o.push_str(TAIL);
    if skip {
        o.push_str("#page(header: none, footer: none)[]\n");
    }
    if offset > 0 {
        o.push_str(&format!("#counter(page).update({})\n", offset + 1));
    }
    if p.notes > 0 {
        o.push_str(&format!("#counter(footnote).update({})\n", p.notes));
    }
    if p.caps > 0 {
        o.push_str(&format!("#counter(figure.where(kind: image)).update({})\n", p.caps));
    }
    o
}
impl Out {
    /// Alles in einem Dokument
    pub fn main(&self) -> String {
        let mut o = self.head.clone();
        o.push_str("#let fern = (:)\n#let regfern = ()\n#let band = 0\n");
        o.push_str(TAIL);
        for p in &self.parts {
            o.push_str(&p.src);
        }
        o
    }
}

/// Vor diesen Blöcken kann im Drehbuch eine Seite beginnen (nicht mitten in einer Rede).
pub(crate) fn anchors(n: &Node) -> bool {
    !(n.kind == "screenplay" && matches!(n.attr("kind"), "dialogue" | "paren"))
}
fn script_head(l: &Layout) -> String {
    let rev = q(&l.revision);
    if l.locked.is_empty() {
        return format!("context {{ if counter(page).get().first() > 1 {{ [#{rev} #h(1fr) #counter(page).display().] }} }}");
    }
    // Seitennummern der gesperrten Fassung: Überhang wird 12A, 12B; Weggefallenes 12-13. Zwischen 12 und 12A liegt A12A. I und O bleiben aus.
    format!(
        r##"context {{
  let m = query(<gs>)
  let p = here().page()
  let i = m.filter(x => x.location().page() <= p).len() - 1
  if i >= 0 {{
    let von = m.at(i).location().page()
    let ende = if i + 1 < m.len() {{ m.at(i + 1).location().page() }} else {{ query(<se>).last().location().page() + 1 }}
    let l = m.at(i).value
    let o = p - von
    let alle = m.map(x => x.value).flatten()
    let z = "ABCDEFGHJKLMNPQRSTUVWXYZ".clusters()
    let nr = if o < l.len() {{
      if o == ende - von - 1 and l.len() > o + 1 {{ l.at(o) + "-" + l.last() }} else {{ l.at(o) }}
    }} else {{
      let k = o - l.len()
      let b = l.last()
      let e = b.clusters().last()
      let a = z.position(x => x == e)
      let f(n) = if n < z.len() {{ z.at(n) }} else {{ z.at(calc.quo(n, z.len()) - 1) + z.at(calc.rem(n, z.len())) }}
      if a != none and not alle.contains(b.slice(0, b.len() - 1) + f(a + 1)) {{ b.slice(0, b.len() - 1) + f(a + 1 + k) }} else if alle.contains(b + f(0)) and i + 1 < m.len() {{ f(k) + m.at(i + 1).value.first() }} else {{ b + f(k) }}
    }}
    [#metadata(nr) <sl>]
    if nr != "1" [#{rev} #h(1fr) #nr.]
  }}
}}"##
    )
}
/// Prüfsumme eines Blocks (FNV-1a über Art und Text).
pub(crate) fn mark_of(n: &Node) -> u32 {
    let mut h = 0x811c9dc5u32;
    for b in n.attr("kind").bytes().chain([0]).chain(n.plain().trim().bytes()) {
        h = (h ^ b as u32).wrapping_mul(0x01000193);
    }
    h
}
/// Gesperrte Seitenanfänge im heutigen Text wiederfinden. Weggefallene Seiten gehen an die Stelle davor.
///
/// Überschriften und Namen wiederholen sich im Drehbuch ständig. Deshalb zählt nicht die Zeile allein, sondern was danach kommt.
fn find_locks(b: &Book, l: &Layout) -> BTreeMap<String, std::collections::HashMap<usize, Vec<String>>> {
    let mut o: BTreeMap<String, std::collections::HashMap<usize, Vec<String>>> = BTreeMap::new();
    let mut known: std::collections::HashMap<u32, u32> = Default::default();
    for h in l.locked.iter().flat_map(|k| k.blocks.iter()) {
        *known.entry(*h).or_default() += 1;
    }
    // Als Beleg zählt nur Text, der in der gesperrten Fassung genau einmal steht („ANNA“ beweist nichts)
    let once = |h: &u32| known.get(h) == Some(&1);
    let now: BTreeMap<&str, (usize, Vec<u32>)> = b.units.iter().enumerate().map(|(i, u)| (u.id.as_str(), (i, u.node.content.iter().map(mark_of).collect()))).collect();
    let words = |s: &str| s.split_whitespace().map(|w| w.to_lowercase()).collect::<Vec<_>>();
    let mut last: Option<(String, usize)> = None;
    // Verschiebung durch Einschübe davor, je Szene: (nächster freier Block, alter Index, neuer Index)
    let mut run: BTreeMap<&str, (usize, usize, usize)> = BTreeMap::new();
    let mut at_unit = 0;
    for k in &l.locked {
        let hit = now.get(k.unit.as_str()).filter(|(i, _)| *i >= at_unit).and_then(|(ui, m)| {
            let c = &b.units[*ui].node.content;
            let (from, old, new) = run.get(k.unit.as_str()).copied().unwrap_or((0, 0, 0));
            let want_at = (k.index + new).saturating_sub(old) as f64;
            let far = |i: usize| (i as f64 - want_at).abs() * 0.001;
            // Wie viele der nächsten alten Blöcke stehen noch hinter dieser Stelle?
            let follow = |i: usize, skip: usize| k.blocks.iter().skip(skip).filter(|h| once(h)).take(4).filter(|h| m[i.min(m.len())..].iter().take(12).any(|x| x == *h)).count();
            let pick = |v: Vec<(f64, usize)>| v.into_iter().fold(None, |a: Option<(f64, usize)>, x| if a.is_none_or(|a| x.0 > a.0) { Some(x) } else { a }).map(|x| x.1);
            let free = || c.iter().enumerate().skip(from).filter(|(_, n)| anchors(n));
            // 1. Derselbe Block, gefolgt vom selben Text
            let need = (k.blocks.iter().skip(1).any(once) && !k.blocks.first().is_some_and(once)) as usize;
            let same = pick(free().filter(|(i, _)| Some(&m[*i]) == k.blocks.first()).filter(|(i, _)| follow(*i + 1, 1) >= need).map(|(i, _)| (follow(i + 1, 1) as f64 - far(i), i)).collect());
            // 2. Der Block wurde umgeschrieben: neuer Text, ähnlich, mit dem alten Text dahinter
            let want = words(&k.text);
            let edited = || {
                pick(free().filter(|(i, _)| !known.contains_key(&m[*i])).filter_map(|(i, n)| {
                    let have = words(&n.plain());
                    let like = 2.0 * want.iter().filter(|w| have.contains(w)).count() as f64 / (want.len() + have.len()).max(1) as f64;
                    let f = follow(i + 1, 1);
                    (like > 0.45 && (f > 0 || !k.blocks.iter().skip(1).any(once))).then_some((like + f as f64 - far(i), i))
                }).collect())
            };
            // 3. Der Anfang ist weg: beim ersten übrig gebliebenen Block dieser Seite weitermachen
            let rest = || k.blocks.iter().enumerate().skip(1).find_map(|(q, h)| pick(free().filter(|(i, _)| m[*i] == *h && (once(h) || follow(*i + 1, q + 1) > 0)).map(|(i, _)| (-far(i), i)).collect()).map(|mut i| {
                // Ersetzte Blöcke direkt davor gehören zu dieser Seite, höchstens so viele, wie fehlen
                for _ in 0..q {
                    if i > from && !known.contains_key(&m[i - 1]) && anchors(&c[i - 1]) {
                        i -= 1;
                    } else {
                        break;
                    }
                }
                i
            }));
            same.or_else(edited).or_else(rest).map(|i| (*ui, i))
        });
        match (hit, &last) {
            (Some((ui, i)), _) => {
                at_unit = ui;
                run.insert(b.units[ui].id.as_str(), (i + 1, k.index, i));
                o.entry(k.unit.clone()).or_default().insert(i, k.labels.clone());
                last = Some((k.unit.clone(), i));
            }
            (None, Some((u, i))) => o.get_mut(u).and_then(|m| m.get_mut(i)).map(|v| v.extend(k.labels.iter().cloned())).unwrap_or(()),
            (None, None) => {
                // Der Anfang wurde ersetzt: Seite 1 bleibt am ersten Block
                if let Some((u, i)) = b.units.iter().find_map(|u| u.node.content.iter().position(anchors).map(|i| (u, i))) {
                    o.entry(u.id.clone()).or_default().insert(i, k.labels.clone());
                    run.insert(u.id.as_str(), (i + 1, k.index, i));
                    last = Some((u.id.clone(), i));
                }
            }
        }
    }
    o
}
pub fn build(b: &Book, l: &Layout, g: &Geo) -> Out {
    build_parts(b, l, g, 0, None)
}
/// `words`: Stücke mit ungefähr so vielen Wörtern, geteilt wird nur vor Kapiteln und Teilen. 0 = ein Stück.
pub fn build_parts(b: &Book, l: &Layout, g: &Geo, words: usize, band: Option<&BandInfo>) -> Out {
    let seg = words > 0;
    let de = b.lang.starts_with("de");
    let (cites, trouble) = match suite_cite::format(b, if b.cite_style.is_empty() { &l.cite_style } else { &b.cite_style }, b.csl.as_deref()) {
        Ok(c) => (c, None),
        Err(e) => (Default::default(), Some(format!("Belege können nicht gesetzt werden: {e}"))),
    };
    let mut s = G { b, l, out: String::new(), endnotes: vec![], end_kind: l.notes == "end", cites, in_note: false, cited: false, indexed: false, figs: 0, hl: 1, sp: l.template == "drehbuch", speech: None, locks: Default::default(), unit: String::new(), top: 1, de, warn: vec![], seg, print: g.print, verse: 0, notes: 0, caps: 0, refs: vec![], heads: vec![], pics: vec![] };
    let sp = l.template == "drehbuch";
    let mut locks = if sp { find_locks(b, l) } else { Default::default() };
    let hf = if l.heading_font.is_empty() { &l.font } else { &l.heading_font };
    let black = if g.print { "cmyk(0%, 0%, 0%, 100%)" } else { "luma(0)" };
    let grey = if g.print { "cmyk(0%, 0%, 0%, 55%)" } else { "luma(115)" };
    let light = if g.print { "cmyk(0%, 0%, 0%, 6%)" } else { "luma(243)" };
    let lead = (l.leading - l.size * 0.7).max(1.0);
    let sep_img = b.media.contains_key(&l.sep_image).then(|| format!("#block(width: 100%, height: 2 * zeile, breakable: false, align(center + horizon, image({}, height: 1.5 * zeile)))", q(&format!("m/{}", l.sep_image))));
    let sep = match l.scene_sep.as_str() {
        _ if sep_img.is_some() => sep_img.unwrap_or_default(),
        "leer" | "" => "#v(zeile, weak: false)".to_string(),
        "***" => "#block(width: 100%, height: 2 * zeile, breakable: false, align(center + horizon, text(tracking: 0.6em, \"***\")))".into(),
        x => format!("#block(width: 100%, height: 2 * zeile, breakable: false, align(center + horizon, {}))", q(x)),
    };
    let mut p = String::new();
    p.push_str(&format!(
        r##"#let zeile = {leading}pt
#let beschnitt = {bleed}mm
#let schwarz = {black}
#let grau = {grey}
#let hell = {light}
#set document(title: {title}, author: {author})
#set page(width: {w}mm, height: {h}mm, margin: (inside: {inner}mm, outside: {outer}mm, top: {top}mm, bottom: {bottom}mm), bleed: {bleed}mm{bind})
#set text(font: ({font}, "EB Garamond", "Source Sans 3", "Noto Naskh Arabic", "Noto Serif Hebrew"), size: {size}pt, lang: {lang}, fill: schwarz, hyphenate: {hyph}, top-edge: 0.7em, bottom-edge: 0pt, costs: (widow: 200%, orphan: 200%, hyphenation: 120%))
#set par(leading: {lead}pt, spacing: {spacing}pt, first-line-indent: {indent}mm, justify: {just}, linebreaks: "optimized")
#set smartquote(enabled: false)
#set footnote.entry(separator: line(length: 25%, stroke: 0.4pt + schwarz), gap: 0.4em)
#show footnote.entry: set text(size: 0.82em)
#show footnote.entry: set par(leading: 0.42em, first-line-indent: 0pt)
#show link: it => it.body
#show raw: set text(font: "Courier Prime", size: 1.15em)
#set list(marker: ([•], [–]), indent: 0.6em, spacing: auto)
#set enum(indent: 0.6em, spacing: auto)
#show list: set block(above: 0.6 * zeile, below: 0.9 * zeile)
#show enum: set block(above: 0.6 * zeile, below: 0.9 * zeile)
#show list: set par(first-line-indent: 0pt)
#show enum: set par(first-line-indent: 0pt)
#show figure: set block(above: 1.2em, below: 1.2em, breakable: false)
#show figure.caption: set text(size: 0.86em)
#let kapitaelchen(x) = text(tracking: 0.06em, size: 0.84em, upper(x))
#let leerzeile = v(zeile, weak: false)
#let trenner = [{sep}]
#let zitat(x) = block(above: 0.7 * zeile + {lead}pt, below: 0.7 * zeile + {lead}pt, inset: (left: 1.6em, right: 1.6em), [#set par(first-line-indent: 0pt)
#set text(size: 0.94em)
#x])
#let vers(x) = block(above: 0.7 * zeile + {lead}pt, below: 0.7 * zeile + {lead}pt, inset: (left: 1.6em), [#set par(first-line-indent: 0pt, justify: false)
#x])
#let kasten(t, art, x) = block(width: 100%, above: 1.2em, below: 1.2em, inset: if art == "beispiel" {{ (x: 0pt, y: 0.9em) }} else {{ 0.9em }}, radius: if art == "tipp" {{ 4pt }} else {{ 0pt }}, breakable: art != "achtung", fill: if art in ("achtung", "beispiel", "uebung") {{ none }} else {{ hell }}, stroke: if art == "achtung" {{ 1.4pt + schwarz }} else if art == "beispiel" {{ (top: 0.5pt + grau, bottom: 0.5pt + grau) }} else if art == "uebung" {{ (paint: grau, thickness: 0.7pt, dash: "dashed") }} else if art == "fazit" {{ (top: 2pt + schwarz) }} else if art == "tipp" {{ none }} else {{ (left: 2pt + grau) }}, [#set par(first-line-indent: 0pt)
#if t != "" [#text(font: ({hf}, "EB Garamond"), weight: "bold", t)#parbreak()]
#x])
#let tabelle(n, ..z) = block(width: 100%, above: 1.2em, below: 1.2em, [#set text(size: 0.88em, hyphenate: true)
#set par(first-line-indent: 0pt, justify: false, leading: 0.5em)
#table(columns: (1fr,) * n, stroke: (x, y) => (top: if y == 0 {{ 0.8pt + schwarz }} else {{ 0.3pt + grau }}, bottom: 0.8pt + schwarz), inset: (x: 0.4em, y: 0.5em), ..z)])
#let bandwort = {bandwort}
#let bandname(n) = {{ let o = ""; let r = n; for (v, z) in ((100, "C"), (90, "XC"), (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")) {{ while r >= v {{ o += z; r -= v }} }}; o }}
#let vollbild(p, a, t) = page(margin: 0pt, header: none, footer: none, background: none, {{
  place(top + left, dx: -beschnitt, dy: -beschnitt, image(p, width: 100% + 2 * beschnitt, height: 100% + 2 * beschnitt, fit: "cover", alt: a))
  t
}})
#let halb(p, a, links) = page(margin: 0pt, header: none, footer: none, background: none, place(top + left, dx: if links {{ -beschnitt }} else {{ 0pt }}, dy: -beschnitt, box(width: 100% + beschnitt, height: 100% + 2 * beschnitt, clip: true, place(top + left, dx: if links {{ 0pt }} else {{ -{w}mm - beschnitt }}, image(p, width: 2 * ({w}mm + beschnitt), height: 100%, fit: "cover", alt: a)))))
#let doppelbild(p, a) = [#pagebreak(to: "even", weak: true)#halb(p, a, true)#halb(p, none, false)]
#let bildtext(o, f, x) = place(o, block(width: 100%, inset: (x: 9%, y: 7%), align(o.x, [#set par(first-line-indent: 0pt, justify: false)
#set text(size: 1.35em, fill: f, hyphenate: false)
#x])))
#let nachricht(s, n, x) = block(width: 100%, above: 0.55em, below: 0.55em, breakable: false, align(s, block(width: 74%, align(s, {{
  if n != none {{ block(below: 0.3em, text(size: 0.74em, fill: grau, n)) }}
  block(inset: (x: 0.8em, y: 0.6em), radius: 0.7em, fill: if s == right {{ hell }} else {{ none }}, stroke: 0.6pt + grau, align(left, [#set par(first-line-indent: 0pt, justify: false, leading: 0.5em)
#x]))
}}))))
#let nebeneinander(n, ..z) = block(width: 100%, above: 1em, below: 1em, [#set par(first-line-indent: 0pt, justify: false)
#set text(size: 0.94em)
#grid(columns: (1fr,) * n, column-gutter: 1.5em, row-gutter: 0.7em, ..z)])
#let verszahl(n) = box(width: 0pt, place(bottom + left, dx: -2.4em, text(size: 0.68em, str(n))))
#let initiale(c, w, rest) = context {{
  let hoch = zeile + 0.7 * {size}pt
  let i = text(font: ({hf}, "EB Garamond"), size: hoch / 0.68, top-edge: "cap-height", bottom-edge: "baseline", c)
  let b = measure(i).width + 0.3em.to-absolute()
  let breite = page.width - {inner}mm - {outer}mm - b
  let passt(k) = measure(block(width: breite, par(first-line-indent: 0pt, w.slice(0, k).join(" ")))).height <= hoch + 1pt
  let k = 1
  while k < w.len() and passt(k + 1) {{ k += 1 }}
  block(width: 100%, below: {lead}pt, breakable: false, grid(columns: (b, 1fr), i, par(first-line-indent: 0pt, [#w.slice(0, k).join(" ")#linebreak(justify: true)])))
  par(first-line-indent: 0pt, [#w.slice(k).join(" ")#rest])
}}
"##,
        bind = if crate::layout::rtl(&b.lang) { ", binding: right" } else { "" },
        bandwort = q(if de { "Bd.\u{202F}" } else { "vol.\u{202F}" }),
        leading = l.leading, title = q(&b.title), author = q(&b.author), w = l.width, h = l.height, inner = g.inner, outer = g.outer, top = g.top, bottom = g.bottom, bleed = g.bleed,
        font = q(&l.font), hf = q(hf), size = l.size, lang = q(&b.lang.chars().take(2).collect::<String>()), hyph = l.hyphenate, lead = lead, spacing = if l.indent == 0.0 { lead + l.leading * 0.5 } else { lead }, indent = l.indent, just = l.justify,
    ));
    // Kapitelköpfe
    p.push_str(&format!("#show heading: set text(font: ({}, \"EB Garamond\", \"Source Sans 3\", \"Noto Naskh Arabic\", \"Noto Serif Hebrew\"), hyphenate: false)\n#show heading: set par(first-line-indent: 0pt, justify: false, leading: 0.5em)\n", q(hf)));
    p.push_str(&format!(r##"#let zwischen(stil, ebene, b) = {{
  show heading: it => block(above: {}pt, below: {}pt, sticky: true, text(size: (1.22em, 1.08em, 1em, 1em).at(stil - 2), weight: if stil < 4 {{ "bold" }} else {{ "regular" }}, style: if stil >= 4 {{ "italic" }} else {{ "normal" }}, it.body))
  heading(level: ebene, b)
}}
"##, l.leading * 1.6, l.leading * 0.6 + lead));
    let (al, body) = match l.chapter_style.as_str() {
        "links" => ("left", "#if n != none [#text(size: 0.95em, tracking: 0.08em, fill: grau, n)#v(0.5em)]\n#if t != none [#text(size: 1.7em, weight: \"semibold\", t)]"),
        "gross" => ("left", "#if n != none [#text(size: 5.2em, weight: \"bold\", n)#v(0.15em)]\n#if t != none [#text(size: 1.5em, weight: \"semibold\", t)]"),
        "schlicht" => ("left", "#if n != none [#text(size: 1.1em, n)#v(0.4em)]\n#if t != none [#text(size: 1.25em, style: \"italic\", weight: \"regular\", t)]"),
        "linie" => ("center", "#if n != none [#text(size: 1.05em, style: \"italic\", weight: \"regular\", n)#v(0.5em)]\n#line(length: 22%, stroke: 0.5pt + schwarz)\n#v(0.2em)\n#if t != none [#text(size: 2em, weight: \"semibold\", t)]\n#v(0.2em)\n#line(length: 22%, stroke: 0.5pt + schwarz)"),
        "nummer" => ("left", "#block(width: 100%, stroke: (bottom: 0.6pt + schwarz), inset: (bottom: 0.7em), text(size: 1.9em, weight: \"bold\", [#if n != none [#n#h(0.7em)]#if t != none { t }]))"),
        _ => ("center", "#if n != none [#text(size: 1em, tracking: 0.12em, weight: \"regular\", n)#v(0.6em)]\n#if t != none [#text(size: 1.55em, weight: \"regular\", t)]"),
    };
    p.push_str(&format!(
        r##"#let kapitelbild(p, ganz) = if ganz {{ context {{
  let innen = {inner}mm
  let links = if calc.odd(here().page()) == {ltr} {{ innen }} else {{ {outer}mm }}
  place(top + left, dx: -links - beschnitt, dy: -{top}mm - beschnitt, image(p, width: {w}mm + 2 * beschnitt, height: {h}mm + 2 * beschnitt, fit: "cover"))
}} }} else {{ block(width: 100%, below: 1.2em, align(center, image(p, width: 100%, height: {bh}mm, fit: "contain"))) }}
"##,
        inner = g.inner, outer = g.outer, top = g.top, w = l.width, h = l.height, bh = l.height * 0.26, ltr = !crate::layout::rtl(&b.lang)
    ));
    p.push_str(&format!("#let kapitelkopf(n, t, sink: {}mm) = {{ v(sink, weak: false); block(width: 100%, below: {}pt, align({al}, [#set text(font: ({}, \"EB Garamond\", \"Source Sans 3\", \"Noto Naskh Arabic\", \"Noto Serif Hebrew\"), hyphenate: false)\n#set par(first-line-indent: 0pt, justify: false, leading: 0.45em)\n{body}])) }}\n", l.sink,  l.leading * 2.0 + lead, q(hf)));
    p.push_str("#show heading.where(level: 1): none\n#show heading.where(level: 2): none\n");
    // Kopf- und Fußzeilen
    let running = match band {
        Some(v) if v.nr > 0 => format!("{}, {} {}", b.title, if de { "Band" } else { "Volume" }, roman(v.nr)),
        _ => b.title.clone(),
    };
    p.push_str(&format!(
        r##"#let frei() = {{ let s = here().page(); query(<frei>).any(m => m.location().page() == s) }}
#let voll() = {{ let s = here().page(); let a = query(<anfang>); a.len() > 0 and s >= a.first().location().page() and not (query(<leer>).any(m => m.location().page() == s)) and not (query(<frei>).any(m => m.location().page() == s + 1) and query(<ende>).any(m => m.location().page() == s - 1)) }}
#let kopf() = context {{
  let s = here().page()
  if not voll() or frei() {{ return }}
  let k = query(selector(<kopftitel>).before(here()))
  let r = if k.len() > 0 {{ k.last().value }} else {{ "" }}
  set text(size: 0.8em)
  let nr = counter(page).display()
  {}
}}
#let fuss() = context {{
  if not voll() {{ return }}
  let s = here().page()
  set text(size: 0.86em)
  let nr = counter(page).display()
  {}
}}
HINTERGRUND#set page(header: kopf(), footer: fuss(), background: hintergrund(), header-ascent: 35%, footer-descent: 35%)
"##,
        match (l.header.as_str(), l.folio.as_str()) {
            ("keine", "oben") => "if calc.even(s) { align(left, nr) } else { align(right, nr) }".to_string(),
            ("keine", _) => String::new(),
            ("mitte", "oben") => format!("if calc.even(s) [#nr #h(1fr) #emph({}) #h(1fr)] else [#h(1fr) #emph(r) #h(1fr) #nr]", q(&b.author)),
            ("mitte", _) => format!("align(center, emph(if calc.even(s) {{ {} }} else {{ r }}))", q(if b.author.is_empty() || band.is_some_and(|v| v.nr > 0) { &running } else { &b.author })),
            (_, "oben") => format!("if calc.even(s) [#nr #h(1fr) #emph({})] else [#emph(r) #h(1fr) #nr]", q(&running)),
            _ => format!("if calc.even(s) {{ align(left, emph({})) }} else {{ align(right, emph(r)) }}", q(&running)),
        },
        match l.folio.as_str() {
            "unten" => "align(center, nr)",
            "aussen" => "if calc.even(s) { align(left, nr) } else { align(right, nr) }",
            _ => "if frei() { align(center, nr) }",
        }
    ));
    let edge = if b.media.contains_key(&l.edge_image) {
        let n = g.total.max(2).div_ceil(2);
        Some(format!("let i = calc.min({n} - 1, calc.max(0, calc.quo(counter(page).get().first() - {} - 1, 2)))\n  let muster(b, h) = box(width: b, height: h, clip: true, place(top + left, dx: -i * b, image({}, width: {n} * b, height: h, fit: \"stretch\")))", g.start, q(&format!("m/{}", l.edge_image))))
    } else {
        color(&l.edge_color, g.print).map(|c| format!("let muster(b, h) = rect(width: b, height: h, fill: {c}, stroke: none)"))
    };
    let back = format!(
        r##"#let hintergrund() = context {{
  let s = here().page()
  let rechts = calc.odd(s) == {ltr}
  {edge}
  {frame}
}}
"##,
        ltr = !crate::layout::rtl(&b.lang),
        edge = edge.map(|e| format!("{e}\n  let k = 3mm + beschnitt\n  let h = {}mm + 2 * beschnitt\n  place(top + if rechts {{ right }} else {{ left }}, muster(k, h)){}", l.height, if l.edge_all { format!("\n  for o in (top, bottom) {{ place(o + left, muster({}mm + 2 * beschnitt, k)) }}", l.width) } else { String::new() })).unwrap_or_default(),
        frame = match l.frame.as_str() {
            "linie" | "doppelt" | "ecken" => {
                let (a, z) = (g.outer * 0.55, g.top * 0.34);
                let r = |d: f64, st: &str| format!("place(top + left, dx: (if rechts {{ {i}mm }} else {{ {o}mm }}) + {d}mm + beschnitt, dy: {z}mm + {d}mm + beschnitt, rect(width: {w}mm - 2 * {d}mm, height: {h}mm - 2 * {d}mm, stroke: {st}))", i = g.inner * 0.6, o = a, w = l.width - g.inner * 0.6 - a, h = l.height - z - g.bottom * 0.42);
                let inner = match l.frame.as_str() {
                    "linie" => r(0.0, "0.6pt + schwarz"),
                    "doppelt" => format!("{}\n    {}", r(0.0, "0.9pt + schwarz"), r(1.1, "0.35pt + schwarz")),
                    _ => format!("let e = 9mm\n    let x = if rechts {{ {}mm }} else {{ {}mm }}\n    let b = {}mm\n    let u = {}mm\n    for (ax, ay) in ((0, 0), (1, 0), (0, 1), (1, 1)) {{\n      let px = x + ax * b + beschnitt\n      let py = {z}mm + ay * u + beschnitt\n      place(top + left, dx: px - ax * e, dy: py, line(length: e, stroke: 0.7pt + schwarz))\n      place(top + left, dx: px, dy: py - ay * e, line(length: e, angle: 90deg, stroke: 0.7pt + schwarz))\n    }}", g.inner * 0.6, a, l.width - g.inner * 0.6 - a, l.height - z - g.bottom * 0.42),
                };
                format!("if voll() {{\n    {inner}\n  }}")
            }
            _ => String::new(),
        }
    );
    p = p.replace("HINTERGRUND", if sp { "#let hintergrund() = none\n" } else { &back });
    if sp {
        p.push_str(
            r##"#set page(margin: (left: 38mm, right: 25mm, top: 25mm, bottom: 25mm), header: KOPFDREH, footer: none)
#set par(leading: 12pt - 0.7em, spacing: 24pt - 0.7em, first-line-indent: 0pt, justify: false)
#let sp-szene(x) = block(above: 36pt - 0.7em, sticky: true, upper(x))
#let sp-handlung(x) = block(x)
#let sp-figur(x) = block(sticky: true, below: 12pt - 0.7em, inset: (left: 56mm), upper(x))
#let sp-dialog(x) = block(below: 24pt - 0.7em, inset: (left: 25.4mm, right: 38mm), x)
#let sp-klammer(x) = block(sticky: true, below: 12pt - 0.7em, inset: (left: 40mm, right: 45mm), x)
#let sp-uebergang(x) = block(width: 100%, align(right, upper(x)))
#let sternchen = context place(right, dx: 12mm)[\*]
#let redezahl = counter("rede")
#let sp-rede(name, inhalt) = {
  redezahl.step()
  context {
    let nr = redezahl.get().first()
    let anfang = label("ra-" + str(nr))
    let ende = label("re-" + str(nr))
    grid(columns: 1fr, inset: 0pt,
      grid.header(repeat: true, context {
        let a = query(anfang)
        let weiter = a.len() > 0 and a.first().location().page() < here().page()
        block(below: 12pt - 0.7em, inset: (left: 56mm), upper(name) + if weiter [ (MEHRWORT2)])
      }),
      [#metadata(0)#anfang#inhalt#metadata(0)#ende],
      grid.footer(repeat: true, context {
        let e = query(ende)
        if e.len() > 0 and e.last().location().page() > here().page() { place(dy: -6pt, box(inset: (left: 56mm), [(MEHRWORT1)])) }
      }),
    )
  }
}
"##.replace("KOPFDREH", &script_head(l)).replace("MEHRWORT1", if de { "MEHR" } else { "MORE" }).replace("MEHRWORT2", if de { "FORTS." } else { "CONT’D" }).as_str(),
        );
    } else {
        p.push_str("#let sp-szene(x) = block(above: 1.4em, sticky: true, strong(upper(x)))\n#let sp-handlung(x) = block(x)\n#let sp-figur(x) = block(sticky: true, below: 0.4em, inset: (left: 30%), upper(x))\n#let sp-dialog(x) = block(inset: (left: 12%, right: 12%), x)\n#let sp-klammer(x) = block(sticky: true, below: 0.4em, inset: (left: 20%, right: 20%), x)\n#let sp-uebergang(x) = block(width: 100%, align(right, upper(x)))\n");
    }

    // Titelei
    let mut t = String::new();
    if sp {
        t.push_str(&format!("#page(header: none)[#v(1fr) #align(center)[#upper({}) \\ \\ {} \\ #{}] #v(2fr) #{}]\n#counter(page).update(1)\n", q(&b.title), if de { "von" } else { "by" }, q(&b.author), q(&b.contact)));
    } else {
        if l.title_page {
            t.push_str(&format!("#page[#v(26%) #align(center)[#text(font: ({0}, \"EB Garamond\"), size: 1.1em, {1})]]\n", q(hf), q(&running)));
            t.push_str("#page[]\n");
            t.push_str(&format!(
                "#page[#v(20%) #align(center)[#set par(first-line-indent: 0pt, justify: false, leading: 0.5em)\n#text(size: 1.15em, {a})\n#v(2.2em)\n#text(font: ({f}, \"EB Garamond\"), size: 2.3em, {t})\n{s}] #v(1fr) #align(center, text(size: 0.9em, {p}))]\n",
                a = q(&b.author), f = q(hf), t = q(&b.title), s = if b.subtitle.is_empty() { String::new() } else { format!("#v(0.8em)\n#text(size: 1.15em, style: \"italic\", {})", q(&b.subtitle)) } + &band.filter(|v| v.nr > 0).map(|v| format!("\n#v(1.6em)\n#text(size: 1.2em, {}){}", q(&format!("{} {}", if de { "Band" } else { "Volume" }, roman(v.nr))), if v.title.is_empty() { String::new() } else { format!("\n#v(0.5em)\n#text(size: 1.3em, {})", q(&v.title)) })).unwrap_or_default(), p = q(&b.publisher)
            ));
        }
        if l.copyright_page {
            let mut c = if b.copyright.is_empty() { format!("© {} {}", chrono::Datelike::year(&chrono::Local::now()), b.author) } else { b.copyright.clone() };
            if !b.isbn.is_empty() {
                c.push_str(&format!("\n\nISBN {}", b.isbn));
            }
            let ps: Vec<String> = c.split("\n\n").map(|x| format!("#{}", q(x))).collect();
            t.push_str(&format!("#page[#v(1fr) #[#set text(size: 0.8em, hyphenate: false)\n#set par(first-line-indent: 0pt, justify: false, spacing: 1em)\n{}]]\n", ps.join("\n\n")));
        }
        if !l.dedication.is_empty() {
            t.push_str(&format!("#pagebreak(to: \"odd\", weak: true)\n#page[#v(30%) #align(center, emph({}))]\n", q(&l.dedication)));
        }
        if l.toc && !seg {
            t.push_str(&format!("#pagebreak(to: \"odd\", weak: true)\n#kapitelkopf(none, [{}], sink: 0mm)\n#[#set par(first-line-indent: 0pt, justify: false)\n#show outline.entry.where(level: 1): set block(above: 1.1em)\n#outline(title: none, depth: 2, indent: 1.2em)]\n", if de { "Inhalt" } else { "Contents" }));
        }
    }
    // Text
    let brk = if l.chapter_start == "rechts" { "#[#metadata(0) <ende>]\n#pagebreak(to: \"odd\", weak: true)\n" } else { "#pagebreak(weak: true)\n" };
    let parts = b.units.iter().any(|u| u.kind == "part");
    let mut started = false;
    let mut fresh = true;
    let mut prev_scene = false;
    let mut done: Vec<Part> = vec![];
    let (mut since, mut notes0, mut caps0) = (0, 0, 0);
    for u in &b.units {
        let lbl = format!("#[#metadata(\"\") #label({})]", q(&format!("u-{}", u.id)));
        if u.kind != "scene" {
            let cut = seg && !sp && started && since >= words;
            if cut {
                done.push(Part { src: std::mem::take(&mut s.out), refs: std::mem::take(&mut s.refs), notes: notes0, caps: caps0, index: false });
                (since, notes0, caps0) = (0, s.notes, s.caps);
                s.out.push_str("#[#metadata(\"\") <anfang>]\n");
            } else if !sp {
                s.out.push_str(brk);
            } else {
                s.out.push_str("#pagebreak(weak: true)\n");
            }
            if !started && u.kind != "front" {
                s.out.push_str("#[#metadata(\"\") <anfang>]\n");
                started = true;
            }
            s.out.push_str("#[#metadata(\"\") <frei>]\n");
            s.out.push_str(&lbl);
            s.out.push_str(&format!("#[#metadata({}) <kopftitel>]\n", q(if u.title.is_empty() { &b.title } else { &u.title })));
            let n = match (u.kind.as_str(), l.chapter_number.as_str(), u.number) {
                (_, _, 0) => None,
                ("part", _, n) => Some(format!("{} {}", if de { "Teil" } else { "Part" }, if de { words_de(n) } else { words_en(n) })),
                ("chapter", "nummer", n) => Some(n.to_string()),
                ("chapter", "kapitel", n) => Some(format!("{} {n}", if de { "Kapitel" } else { "Chapter" })),
                ("chapter", "wort", n) => Some(format!("{} {}", if de { "Kapitel" } else { "Chapter" }, if de { words_de(n).to_string() } else { words_en(n) })),
                _ => None,
            };
            // „Kapitel 3“ nicht doppelt setzen
            let auto = {
                let t = u.title.trim().to_lowercase();
                t.strip_prefix("kapitel ").or(t.strip_prefix("chapter ")).is_some_and(|x| x.chars().all(|c| c.is_ascii_digit()))
            };
            let auto = auto || n.as_ref().is_some_and(|n| n.eq_ignore_ascii_case(u.title.trim()));
            let title = if auto && n.is_some() { String::new() } else { u.title.clone() };
            let hide = u.meta.get("hide_title") == Some(&serde_json::Value::Bool(true));
            let lvl = if u.kind == "part" || !parts { 1 } else { 2 };
            let shown = [n.clone().unwrap_or_default(), title.clone()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(if l.chapter_style == "nummer" { "  " } else { ": " });
            s.hl = lvl as i64;
            s.top = lvl as i64;
            if seg {
                s.heads.push(Head { level: lvl as i64, text: if shown.is_empty() { b.title.clone() } else { shown.clone() }, mark: format!("u-{}", u.id) });
            }
            s.out.push_str(&format!("#heading(level: {lvl})[#{}]\n", q(if shown.is_empty() { &b.title } else { &shown })));
            if !hide && !sp {
                let nn = n.map(|x| format!("[#{}]", q(&x))).unwrap_or("none".into());
                let tt = if title.is_empty() { "none".into() } else { format!("[#{}]", q(&title)) };
                if u.kind == "part" {
                    s.out.push_str(&format!("#align(center)[#v(28%) #text(size: 1.1em, tracking: 0.1em, {nn}) #v(0.8em) #text(font: ({}, \"EB Garamond\"), size: 2em, {tt})]\n", q(hf)));
                    s.out.push_str("#[#metadata(\"\") <leer>]\n");
                } else {
                    let img = if l.chapter_image == "karte" { u.meta.get("image").and_then(|x| x.as_str()).unwrap_or("") } else { l.chapter_image.as_str() };
                    let img = (u.kind == "chapter" && b.media.contains_key(img)).then(|| q(&format!("m/{img}")));
                    let whole = l.chapter_image_place == "seite";
                    if let Some(i) = &img {
                        s.out.push_str(&format!("#kapitelbild({i}, {whole})\n"));
                    }
                    s.out.push_str(&format!("#kapitelkopf({nn}, {tt}{})\n", if img.is_some() && !whole { ", sink: 0mm" } else { "" }));
                }
            }
            fresh = true;
            prev_scene = false;
        } else {
            if !started {
                s.out.push_str(brk);
                s.out.push_str("#[#metadata(\"\") <anfang>]\n#[#metadata(\"\") <frei>]\n");
                s.out.push_str(&format!("#[#metadata({}) <kopftitel>]\n", q(&b.title)));
                started = true;
            }
            if prev_scene && !sp {
                s.out.push_str("#trenner\n\n");
            }
            s.out.push_str(&lbl);
            s.out.push('\n');
        }
        let empty = u.node.content.iter().all(|b| b.is_textblock() && b.content.is_empty());
        if !empty {
            if sp {
                s.unit = u.id.clone();
                s.locks = locks.remove(&u.id).unwrap_or_default();
            }
            s.verse = 0;
            since += u.node.plain().split_whitespace().count();
            s.blocks(&u.node.content, fresh);
            s.unit.clear();
            fresh = false;
            prev_scene = true;
        }
    }
    if sp {
        s.out.push_str("#[#metadata(\"\") <se>]\n");
    }
    if let Some(v) = band.filter(|v| l.band_end && v.nr > 0 && v.nr < v.of) {
        s.out.push_str(&format!("#v(2 * zeile)\n#align(center, emph({}))\n\n", q(&if de { format!("Ende von Band {}", roman(v.nr)) } else { format!("End of Volume {}", roman(v.nr)) })));
    }
    // Anhang
    let head = |t: &str| format!("{brk}#[#metadata(\"\") <frei>]\n#[#metadata({0}) <kopftitel>]\n#heading(level: 1)[#{0}]\n#kapitelkopf(none, [#{0}])\n", q(t));
    // Im Satz aus Stücken kommt der Eintrag für das Inhaltsverzeichnis dazu
    let note = |s: &mut G, t: &str| {
        if seg {
            let m = s.head(1, t.to_string());
            s.out.push_str(&m);
            s.out.push('\n');
        }
    };
    if !s.endnotes.is_empty() {
        let h = if de { "Anmerkungen" } else { "Notes" };
        s.out.push_str(&head(h));
        note(&mut s, h);
        s.out.push_str("#[#set par(first-line-indent: 0pt)\n#set text(size: 0.9em)\n#set enum(numbering: \"1\")\n");
        let e: Vec<String> = s.endnotes.iter().map(|x| format!("[{}]", x.1)).collect();
        s.out.push_str(&format!("#enum({})]\n", e.join(", ")));
    }
    let mut files: Vec<(String, Vec<u8>)> = vec![];
    s.warn.extend(trouble);
    if s.cited && !s.cites.entries.is_empty() {
        let h = if de { "Literatur" } else { "Bibliography" };
        s.out.push_str(&head(h));
        note(&mut s, h);
        s.out.push_str("#[#set par(first-line-indent: 0pt, justify: false, hanging-indent: 1.4em)\n");
        for (_, t) in std::mem::take(&mut s.cites.entries) {
            let t = s.inline(&t);
            s.out.push_str(&format!("#block(above: 0.7em, below: 0.7em)[#par[{t}]]\n"));
        }
        s.out.push_str("]\n");
    }
    if l.figures_list && b.units.iter().any(|u| { let mut f = false; u.node.walk(&mut |n| f |= n.kind == "image" && !n.attr("caption").is_empty()); f }) {
        let h = if de { "Abbildungen" } else { "Figures" };
        s.out.push_str(&head(h));
        note(&mut s, h);
        if seg {
            let v = std::mem::take(&mut s.pics);
            s.out.push_str("#[#set par(first-line-indent: 0pt, justify: false)\n");
            for x in &v {
                s.refs.push(x.mark.clone());
                s.out.push_str(&format!("#verz(2, {}, verweis({}, \"\", none))\n", q(&x.text), q(&x.mark)));
            }
            s.out.push_str("]\n");
            s.pics = v;
        } else {
            s.out.push_str("#outline(title: none, target: figure.where(kind: image))\n");
        }
    }
    let foreign = band.filter(|v| v.index_all).map(|v| v.regs.clone()).unwrap_or_default();
    let mut index = false;
    if l.index && band.is_none_or(|v| v.index_own || v.index_all) && (s.indexed || !foreign.is_empty()) {
        for (r, dn, en) in [("personen", "Personenregister", "Index of Names"), ("sach", "Stichwortverzeichnis", "Index")] {
            let mut any = false;
            for u in &b.units {
                u.node.walk(&mut |n| any |= n.kind == "index_mark" && (if n.attr("register").is_empty() { "sach" } else { n.attr("register") }) == r);
            }
            if !any && !foreign.iter().any(|x| x == r) {
                continue;
            }
            index = true;
            let h = if de { dn } else { en };
            s.out.push_str(&head(h));
            note(&mut s, h);
            s.out.push_str(&format!(
                r##"#context {{
  let alle = query(<reg>).filter(m => m.value.r == {r}).map(m => (..m.value, p: band * 100000 + counter(page).at(m.location()).first())) + regfern.filter(m => m.r == {r})
  let e = (:)
  for m in alle {{
    let v = m
    let k = v.k + "\u{{2}}" + v.sk
    let s = v.p
    let c = e.at(k, default: (t: v.t, s: v.s, p: (), h: (), see: ()))
    if v.see != "" {{ if v.see not in c.see {{ c.see.push(v.see) }} }} else {{
      if s not in c.p {{ c.p.push(s) }}
      if v.m and s not in c.h {{ c.h.push(s) }}
    }}
    e.insert(k, c)
  }}
  set text(size: 0.86em)
  set par(first-line-indent: 0pt, hanging-indent: 1.2em, justify: false, leading: 0.45em, spacing: 0.5em)
  let baende = band > 0 and alle.any(x => calc.quo(x.p, 100000) != band)
  let z(p) = str(calc.rem(p, 100000))
  let seiten(c) = {{
    let p = c.p.sorted()
    let vor = none
    let i = 0
    while i < p.len() {{
      let j = i
      while j + 1 < p.len() and p.at(j + 1) == p.at(j) + 1 and p.at(j) not in c.h and p.at(j + 1) not in c.h {{ j += 1 }}
      let x = if j - i >= 2 [#z(p.at(i))–#z(p.at(j))] else if j > i [#z(p.at(i)), #z(p.at(j))] else [#z(p.at(i))]
      let b = calc.quo(p.at(i), 100000)
      if vor != none {{ if baende and b != vor [; ] else [, ] }}
      if baende and b != vor [#bandname(b): ]
      if p.at(i) in c.h {{ strong(x) }} else {{ x }}
      vor = b
      i = j + 1
    }}
  }}
  let siehe(c) = if c.see.len() > 0 [#if c.p.len() > 0 [; {sa} ] else [ {si} ]#emph(c.see.join(", "))]
  columns(2, gutter: 6mm, {{
    let alt = ""
    let letzt = ""
    for k in e.keys().sorted() {{
      let c = e.at(k)
      let b = upper(k.first())
      if b != alt {{ if alt != "" {{ v(0.7em) }}; block(below: 0.5em, sticky: true, strong(b)); alt = b }}
      if c.s == "" {{ par([#c.t#if c.p.len() > 0 [, #seiten(c)]#siehe(c)]) }} else {{
        if letzt != c.t {{ if (k.split("\u{{2}}").first() + "\u{{2}}\u{{1}}") not in e {{ par(c.t) }} }}
        pad(left: 0.9em, par([#c.s, #seiten(c)#siehe(c)]))
      }}
      letzt = c.t
    }}
  }})
}}
"##,
                r = q(r), sa = if de { "siehe auch" } else { "see also" }, si = if de { "siehe" } else { "see" }
            ));
        }
    }
    for _ in 0..g.fill {
        s.out.push_str("#page(header: none, footer: none)[#metadata(\"\") <leer>]\n");
    }
    for (sha, (_, d)) in &b.media {
        files.push((format!("m/{sha}"), d.clone()));
    }
    done.push(Part { src: std::mem::take(&mut s.out), refs: std::mem::take(&mut s.refs), notes: notes0, caps: caps0, index });
    // Titelei mit eigenen Verzeichnissen vor das erste Stück
    if seg && !sp {
        let lines = |v: &[Head], refs: &mut Vec<String>, t: &mut String| {
            t.push_str("#[#set par(first-line-indent: 0pt, justify: false)\n");
            for x in v.iter().filter(|x| x.level <= 2) {
                refs.push(x.mark.clone());
                t.push_str(&format!("#verz({}, {}, verweis({}, \"\", none))\n", x.level, q(&x.text), q(&x.mark)));
            }
            t.push_str("]\n");
        };
        let mut refs = vec![];
        if l.toc && !s.heads.is_empty() {
            t.push_str(&format!("#pagebreak(to: \"odd\", weak: true)\n#kapitelkopf(none, [{}], sink: 0mm)\n", if de { "Inhalt" } else { "Contents" }));
            lines(&s.heads, &mut refs, &mut t);
        }
        if let Some(v) = band.filter(|v| l.band_toc && v.overview.len() > 1) {
            t.push_str(&format!("#pagebreak(to: \"odd\", weak: true)\n#kapitelkopf(none, [{}], sink: 0mm)\n#[#set par(first-line-indent: 0pt, justify: false)\n", if de { "Alle Bände" } else { "All Volumes" }));
            for (nr, title, heads) in &v.overview {
                t.push_str(&format!("#block(above: 1.6em, below: 0.4em, sticky: true, strong({}))\n", q(&format!("{} {}{}", if de { "Band" } else { "Volume" }, roman(*nr), if title.is_empty() { String::new() } else { format!(": {title}") }))));
                for x in heads {
                    refs.push(x.mark.clone());
                    // Der Band steht schon in der Überschrift
                    t.push_str(&format!("#verz(2, {}, if {1} in fern {{ zahl(fern.at({1}).at(1)) }})\n", q(&x.text), q(&x.mark)));
                }
            }
            t.push_str("]\n");
        }
        done[0].refs.extend(refs);
    }
    done[0].src.insert_str(0, &t);
    let mut w = s.warn;
    w.sort();
    w.dedup();
    Out { head: p, parts: done, heads: s.heads, pics: s.pics, files, warnings: w }
}

