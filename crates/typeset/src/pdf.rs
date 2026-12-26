//! Satzlauf mit Bundsteg-Schleife, Druck-PDF (PDF/X-1a:2001, PDF/X-3:2002) und Prüfung.
use crate::layout::{min_gutter, min_outer, rules, spine, spine_estimated, Layout};
use crate::markup::{build, build_parts, prelude, BandInfo, Geo, Head, Known, Out, Reg};
use crate::world::W;
use anyhow::{anyhow, bail, Result};
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream};
use serde::Serialize;
use std::collections::BTreeMap;
use std::io::Read;
use std::sync::Arc;
use suite_core::book::Book;
use typst_layout::PagedDocument;

#[derive(Debug, Clone, Serialize, Default)]
pub struct Report {
    pub pages: u32,
    pub passes: u32,
    pub gutter: f64,
    pub outer: f64,
    pub spine: Option<f64>,
    pub spine_estimated: bool,
    pub cover_width: Option<f64>,
    pub cover_height: Option<f64>,
    pub millis: u64,
    /// (Stufe: fehler, warnung, ok; Text)
    pub checks: Vec<(String, String)>,
}
impl Report {
    fn add(&mut self, l: &str, t: impl Into<String>) {
        self.checks.push((l.into(), t.into()));
    }
    pub fn errors(&self) -> usize {
        self.checks.iter().filter(|c| c.0 == "fehler").count()
    }
}

/// Ein gesetztes Stück. `skip`: Leerseite am Anfang, die nur die Seitenlage herstellt. `pad`: leere Seiten danach.
pub struct Seg {
    pub doc: Arc<PagedDocument>,
    pub skip: usize,
    pub pad: usize,
}
impl Seg {
    fn len(&self) -> usize {
        self.doc.pages().len() - self.skip + self.pad
    }
}
pub struct Set {
    pub segs: Vec<Seg>,
    pub report: Report,
    pub geo: Geo,
    /// Überschriften mit Seite ab 0, für Lesezeichen
    pub heads: Vec<(Head, usize)>,
    /// Marken und Registereinträge mit gedruckter Seitenzahl
    pub known: Known,
    /// Seiten davor, wenn die Zählung aus dem Band davor weiterläuft
    pub offset: u32,
}
impl Set {
    pub fn pages(&self) -> usize {
        self.segs.iter().map(Seg::len).sum()
    }
}
/// Zusätze für den Satz eines Bands.
#[derive(Default, Clone)]
pub struct Extra {
    pub offset: u32,
    pub band: Option<BandInfo>,
    /// Marken und Register aus den anderen Bänden
    pub known: Known,
    /// Wörter je Stück; 0 = selbst entscheiden
    pub words: usize,
    /// Alles in einem Dokument (nötig für ein barrierefreies PDF, braucht viel Speicher)
    pub whole: bool,
}
/// Fertig gesetzte Stücke. Unveränderte Kapitel müssen nach einer Änderung nicht neu gesetzt werden.
type Shelf = std::collections::HashMap<u128, (Arc<PagedDocument>, u64)>;
static SHELF: std::sync::LazyLock<std::sync::Mutex<(Shelf, u64)>> = std::sync::LazyLock::new(Default::default);
fn set_piece(src: String, files: &[(String, Vec<u8>)], fonts: &[(String, String, bool, Vec<u8>)], tag: &str) -> Result<Arc<PagedDocument>> {
    let used: Vec<&(String, Vec<u8>)> = files.iter().filter(|f| src.contains(&f.0)).collect();
    let key = u128::from_be_bytes(hash16(format!("{tag}\n{src}").as_bytes()).try_into().expect("16 Byte"));
    {
        let mut g = SHELF.lock().unwrap_or_else(|e| e.into_inner());
        let t = g.1;
        if let Some(d) = g.0.get_mut(&key) {
            d.1 = t;
            return Ok(d.0.clone());
        }
    }
    let d = Arc::new(W::with_fonts(src, used.into_iter().cloned().collect(), fonts)?.compile()?);
    // Ohne das wächst der Speicher mit jedem Stück weiter
    typst::comemo::evict(0);
    let mut g = SHELF.lock().unwrap_or_else(|e| e.into_inner());
    let t = g.1;
    g.0.insert(key, (d.clone(), t));
    Ok(d)
}
/// Stücke wegwerfen, die in den letzten `keep` Läufen niemand brauchte.
pub fn shelf_turn(keep: u64) {
    let mut g = SHELF.lock().unwrap_or_else(|e| e.into_inner());
    g.1 += 1;
    let t = g.1;
    g.0.retain(|_, v| v.1 + keep >= t);
}
/// Marken und Registereinträge eines Stücks mit gedruckter Seitenzahl.
fn scan(d: &PagedDocument, shift: i64, band: u32) -> Known {
    use typst::foundations::Value;
    use typst::introspection::{Introspector, MetadataElem};
    let i = d.introspector();
    let mut k = Known::default();
    for c in i.query_labelled() {
        let (Some(l), Some(p)) = (c.label(), c.location().and_then(|l| i.page(l))) else { continue };
        let l = l.resolve();
        let l = l.as_str();
        let page = (p.get() as i64 + shift).max(0) as u32;
        if l.starts_with("u-") || l.starts_with("h-") || l.starts_with("a-") {
            k.pages.entry(l.to_string()).or_insert((band, page));
        } else if l == "reg" {
            if let Some(Value::Dict(v)) = c.to_packed::<MetadataElem>().map(|m| m.value.clone()) {
                let g = |n: &str| match v.get(n) { Ok(Value::Str(s)) => s.to_string(), _ => String::new() };
                k.regs.push(Reg { t: g("t"), s: g("s"), k: g("k"), sk: g("sk"), m: matches!(v.get("m"), Ok(Value::Bool(true))), see: g("see"), r: g("r"), p: (band, page) });
            }
        }
    }
    k
}
/// Setzt die Stücke eines Buchs, bis alle Verweise stimmen.
fn set_parts(o: &Out, l: &Layout, x: &Extra, fonts: &[(String, String, bool, Vec<u8>)], tag: &str) -> Result<(Vec<Seg>, Known, u32)> {
    let band = x.band.as_ref().map(|b| b.nr).unwrap_or(0);
    let mut known = x.known.clone();
    let mut last: Option<(Vec<Seg>, Known)> = None;
    let mut rounds = 0;
    // Ändert sich durch die Verweise der Umbruch, folgt höchstens noch eine Handvoll Runden
    while rounds < 6 {
        rounds += 1;
        let mut segs: Vec<Seg> = vec![];
        let mut own = Known::default();
        let mut at = x.offset;
        let regs: Vec<Reg> = known.regs.clone();
        for (i, p) in o.parts.iter().enumerate() {
            let skip = (at % 2) as usize;
            // Eigene Einträge dieses Stücks liest das Register selbst
            let foreign: Vec<Reg> = if p.index { regs.iter().filter(|r| r.p.0 != band).cloned().chain(own.regs.iter().cloned()).collect() } else { vec![] };
            let src = format!("{}{}{}", o.head, prelude(p, band, &known, &foreign, skip == 1, at), p.src);
            let doc = set_piece(src, &o.files, fonts, tag)?;
            let shift = at as i64 - skip as i64;
            let k = scan(&doc, shift, band);
            own.pages.extend(k.pages);
            own.regs.extend(k.regs);
            let mut s = Seg { doc, skip, pad: 0 };
            let end = at + s.len() as u32;
            if i + 1 < o.parts.len() && l.chapter_start == "rechts" && end % 2 == 1 {
                s.pad = 1;
            }
            at += s.len() as u32;
            segs.push(s);
        }
        let mut all = x.known.clone();
        all.regs.retain(|r| r.p.0 != band);
        all.pages.extend(own.pages.clone());
        let stable = all.pages == known.pages;
        known.pages = all.pages;
        last = Some((segs, own));
        if stable {
            break;
        }
    }
    let (s, k) = last.expect("mindestens eine Runde");
    Ok((s, k, rounds))
}

/// Bilder auf Weiß legen, bei Schwarzweiß in Graustufen wandeln, Auflösung prüfen.
fn prepare_images(b: &Book, l: &Layout, print: bool, r: &mut Report) -> Result<Book> {
    let mut o = b.clone();
    if b.media.is_empty() {
        return Ok(o);
    }
    let mut widths: BTreeMap<String, f64> = BTreeMap::new();
    let mut names: BTreeMap<String, String> = BTreeMap::new();
    for u in &b.units {
        u.node.walk(&mut |n| {
            if n.kind == "image" {
                let w = if n.attr_b("spread") { l.width * 2.0 + 6.0 } else if n.attr_b("full") { l.width + 6.0 } else { (l.width - 34.0) * n.attr_i("width", 100).clamp(5, 100) as f64 / 100.0 };
                let e = widths.entry(n.attr("src").into()).or_insert(0.0);
                *e = e.max(w);
                let t = [n.attr("caption"), n.attr("alt")].into_iter().find(|t| !t.trim().is_empty()).unwrap_or("ohne Beschreibung").replace('*', "");
                names.insert(n.attr("src").into(), if t.chars().count() > 40 { t.chars().take(39).collect::<String>() + "…" } else { t });
            }
        });
    }
    for (k, w) in [(&l.chapter_image, l.width), (&l.sep_image, 25.0), (&l.edge_image, 1.0)] {
        if !k.is_empty() {
            widths.insert(k.clone(), w);
        }
    }
    let (mut low, mut mid) = (vec![], vec![]);
    for (sha, (mime, d)) in &b.media {
        let img = image::load_from_memory(d).map_err(|e| anyhow!("Bild „{}“ kann nicht gelesen werden: {e}", names.get(sha).map(String::as_str).unwrap_or("")))?;
        let mm = widths.get(sha).copied().unwrap_or(100.0);
        let dpi = img.width() as f64 / (mm / 25.4);
        let seen = widths.contains_key(sha);
        if print && seen && dpi < 200.0 {
            low.push((dpi, names.get(sha).cloned().unwrap_or_default()));
        } else if print && seen && dpi < 295.0 {
            mid.push((dpi, names.get(sha).cloned().unwrap_or_default()));
        }
        if !print {
            o.media.insert(sha.clone(), (mime.clone(), d.clone()));
            continue;
        }
        let rgba = img.to_rgba8();
        let mut flat = image::RgbImage::new(rgba.width(), rgba.height());
        for (p, q) in rgba.pixels().zip(flat.pixels_mut()) {
            let a = p[3] as u32;
            for i in 0..3 {
                q[i] = ((p[i] as u32 * a + 255 * (255 - a)) / 255) as u8;
            }
        }
        let mut buf = std::io::Cursor::new(vec![]);
        if l.color {
            image::DynamicImage::ImageRgb8(flat).write_to(&mut buf, image::ImageFormat::Png)?;
        } else {
            image::DynamicImage::ImageLuma8(image::imageops::grayscale(&flat)).write_to(&mut buf, image::ImageFormat::Png)?;
        }
        o.media.insert(sha.clone(), ("image/png".into(), buf.into_inner()));
    }
    // Viele Bilder ergeben eine Meldung, die schlechtesten zuerst
    let list = |v: &mut Vec<(f64, String)>| {
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v.iter().take(6).map(|(d, n)| format!("{n} ({d:.0} dpi)")).collect::<Vec<_>>().join(", ") + if v.len() > 6 { ", …" } else { "" }
    };
    if !low.is_empty() {
        r.add("fehler", format!("Zu grob für den Druck, nötig sind 300 dpi. Betroffene Bilder: {}. {}", low.len(), list(&mut low)));
    }
    if !mid.is_empty() {
        r.add("warnung", format!("Etwas grob, empfohlen sind 300 dpi. Betroffene Bilder: {}. {}", mid.len(), list(&mut mid)));
    }
    Ok(o)
}

/// Setzt das Buch. Der Bundsteg richtet sich nach der echten Seitenzahl.
pub fn typeset(book: &Book, l: &Layout, print: bool) -> Result<Set> {
    typeset_with(book, l, print, &Extra::default())
}
/// Ab dieser Länge wird in Stücken gesetzt: Der Speicherbedarf eines einzelnen Dokuments wächst schneller als seine Länge.
const PIECES_FROM: usize = 110_000;
const PIECE: usize = 40_000;
pub fn typeset_with(book: &Book, l: &Layout, print: bool, x: &Extra) -> Result<Set> {
    book.require_images()?;
    let t0 = std::time::Instant::now();
    let mut rep = Report::default();
    let b = prepare_images(book, l, print, &mut rep)?;
    let ru = rules(l);
    let sp = l.template == "drehbuch";
    let est = (book.words() as f64 / (l.width * l.height * 0.0098 * (11.0 / l.size).powi(2))).ceil().max(1.0) as u32;
    let fixed = l.inner > 0.0;
    let outer = if l.outer > 0.0 { l.outer } else { (l.width * 0.105).max(min_outer(l)) };
    let inner_for = |pages: u32| -> f64 { if fixed { l.inner } else { (l.width * 0.115).max(min_gutter(l, pages)).max(if l.printer == "pdf" { 12.0 } else { 0.0 }) } };
    let top = if l.top > 0.0 { l.top } else { (l.height * 0.085).max(if l.printer == "ingram" { 19.0 } else { 16.0 }) };
    let bottom = if l.bottom > 0.0 { l.bottom } else { (l.height * 0.105).max(if l.printer == "ingram" { 21.0 } else { 18.0 }) };
    let mut geo = Geo { inner: inner_for(est), outer, top, bottom, bleed: if print && l.bleed { ru.bleed } else { 0.0 }, print, fill: 0, total: est, start: x.offset };
    let words = if x.whole { if x.band.is_some() { usize::MAX } else { 0 } } else if x.words > 0 { x.words } else if x.band.is_some() || book.words() > PIECES_FROM { PIECE } else { 0 };
    if words > 0 && !sp {
        return set_long(&b, l, print, x, words, geo, rep, &inner_for, t0);
    }
    let o = build(&b, l, &geo);
    let mut w = W::with_fonts(o.main(), o.files, &b.fonts)?;
    let mut doc = w.compile()?;
    let mut n = doc.pages().len() as u32;
    let mut pass = 1;
    if !sp {
        // Fixpunkt: nur wachsen lassen, dann pendelt nichts (größerer Bundsteg gewinnt)
        for _ in 0..3 {
            let need = inner_for(n);
            if need <= geo.inner + 0.001 && !(pass == 1 && need < geo.inner - 0.001) {
                break;
            }
            geo.inner = need;
            w.set_main(build(&b, l, &geo).main());
            doc = w.compile()?;
            n = doc.pages().len() as u32;
            pass += 1;
        }
        let m = if print { ru.multiple } else { 1 };
        let fill = (m - n % m) % m;
        if fill > 0 || (!l.edge_image.is_empty() && geo.total != n) {
            geo.fill = fill;
            geo.total = n + fill;
            w.set_main(build(&b, l, &geo).main());
            doc = w.compile()?;
            n = doc.pages().len() as u32;
            pass += 1;
        }
    }
    for x in o.warnings {
        rep.add("warnung", x);
    }
    judge(&mut rep, l, print, &geo, &ru, n, pass);
    typst::comemo::evict(1);
    rep.millis = t0.elapsed().as_millis() as u64;
    let known = scan(&doc, 0, 0);
    Ok(Set { segs: vec![Seg { doc: Arc::new(doc), skip: 0, pad: 0 }], report: rep, geo, heads: vec![], known, offset: 0 })
}
#[allow(clippy::too_many_arguments)]
fn set_long(b: &Book, l: &Layout, print: bool, x: &Extra, words: usize, mut geo: Geo, mut rep: Report, inner_for: &dyn Fn(u32) -> f64, t0: std::time::Instant) -> Result<Set> {
    let ru = rules(l);
    // Bilder sind für den Druck umgerechnet, deshalb gehört die Art zur Kennung des Stücks
    let tag = format!("{print}{}{}", l.color, b.fonts.iter().map(|f| format!("{}{}{}{}", f.0, f.1, f.2, f.3.len())).collect::<String>());
    let mut pass = 0;
    let (o, mut segs, known) = loop {
        let o = build_parts(b, l, &geo, words, x.band.as_ref());
        let (segs, known, r) = set_parts(&o, l, x, &b.fonts, &tag)?;
        pass += r;
        let n: usize = segs.iter().map(Seg::len).sum();
        let need = inner_for(n as u32);
        let wide = !l.edge_image.is_empty() && geo.total != n as u32;
        if need <= geo.inner + 0.001 && !wide || pass > 12 {
            break (o, segs, known);
        }
        geo.inner = geo.inner.max(need);
        geo.total = n as u32;
    };
    let count = |s: &[Seg]| s.iter().map(Seg::len).sum::<usize>() as u32;
    // Läuft die Zählung im nächsten Band weiter, muss er rechts beginnen
    let m = if print { ru.multiple } else { 1 }.max(if x.band.is_some() { 2 } else { 1 });
    if let Some(s) = segs.last_mut() {
        s.pad = 0;
    }
    let n = count(&segs);
    if let Some(s) = segs.last_mut() {
        s.pad = ((m - n % m) % m) as usize;
    }
    for w in &o.warnings {
        rep.add("warnung", w.clone());
    }
    let heads = o.heads.iter().filter_map(|h| known.pages.get(&h.mark).map(|p| (h.clone(), (p.1.max(1) - 1).saturating_sub(x.offset) as usize))).collect();
    judge(&mut rep, l, print, &geo, &ru, count(&segs), pass);
    rep.millis = t0.elapsed().as_millis() as u64;
    Ok(Set { segs, report: rep, geo, heads, known, offset: x.offset })
}
/// Maße und Druckvorgaben in den Prüfbericht schreiben.
fn judge(rep: &mut Report, l: &Layout, print: bool, geo: &Geo, ru: &crate::layout::Rules, n: u32, pass: u32) {
    rep.pages = n;
    rep.passes = pass;
    rep.gutter = geo.inner;
    rep.outer = geo.outer;
    if print {
        let g = min_gutter(l, n);
        if geo.inner + 0.01 < g {
            rep.add("fehler", format!("Bundsteg {:.1} mm ist zu klein. {} verlangt bei {n} Seiten mindestens {g:.1} mm.", geo.inner, ru.name));
        } else {
            rep.add("ok", format!("Bundsteg {:.1} mm passt zu {n} Seiten (mindestens {g:.1} mm).", geo.inner));
        }
        if geo.outer + 0.01 < min_outer(l) {
            rep.add("fehler", format!("Außenrand {:.1} mm ist zu klein, nötig sind {:.1} mm.", geo.outer, min_outer(l)));
        }
        if n < ru.min || n > ru.max {
let tip = if n > ru.max { " Teile das Buch in Bände, oder nimm ein größeres Format oder eine kleinere Schrift." } else { "" };
            rep.add("fehler", format!("{n} Seiten. {} erlaubt hier {} bis {} Seiten.{tip}", ru.name, ru.min, ru.max));
        } else {
            rep.add("ok", format!("{n} Seiten, erlaubt sind {} bis {}.", ru.min, ru.max));
        }
        if n % ru.multiple == 0 {
            rep.add("ok", format!("Seitenzahl ist durch {} teilbar.", ru.multiple));
        } else {
            rep.add("fehler", format!("Seitenzahl muss durch {} teilbar sein.", ru.multiple));
        }
        if !l.edge_color.is_empty() || !l.edge_image.is_empty() {
            if !l.bleed {
                rep.add("fehler", "Der Farbschnitt braucht Anschnitt. Schalte „Bilder bis an den Rand“ ein.");
            } else if l.printer != "pdf" {
                rep.add("warnung", format!("Farbschnitt: {} druckt ihn als Teil jeder Seite. Beim Schneiden kann er um 1 bis 3 mm wandern, bestelle erst ein Probeexemplar.", ru.name));
            }
        }
        if l.marks && l.printer != "pdf" {
            rep.add("warnung", format!("{} verlangt Dateien ohne Schnittmarken.", ru.name));
        }
        if !ru.note.is_empty() {
            rep.add("ok", ru.note.clone());
        }
        if let Some(s) = spine(l, n) {
            rep.spine = Some(s);
            rep.spine_estimated = spine_estimated(l);
            let bl = ru.bleed;
            rep.cover_width = Some(l.width * 2.0 + s + bl * 2.0);
            rep.cover_height = Some(l.height + bl * 2.0);
        }
    }
}

/// Seite je Einheit (gedruckte Zählung) für die `page-list` im E-Book.
pub fn unit_pages(s: &Set) -> BTreeMap<String, u32> {
    s.known.pages.iter().filter_map(|(k, p)| k.strip_prefix("u-").map(|k| (k.to_string(), p.1))).collect()
}
/// Drehbuch: hält fest, mit welchem Block jede Seite beginnt, samt ihrer jetzigen Nummer.
pub fn lock_pages(s: &Set, b: &Book) -> Vec<crate::layout::Lock> {
    use typst::introspection::{Introspector, MetadataElem};
    let Some(doc) = s.segs.first().map(|x| x.doc.clone()) else { return vec![] };
    let i = doc.introspector();
    let mut names: BTreeMap<usize, String> = BTreeMap::new();
    let mut first: BTreeMap<usize, (String, usize)> = BTreeMap::new();
    let mut seen: Vec<(usize, String, usize)> = vec![];
    for c in i.query_labelled() {
        let (Some(l), Some(p)) = (c.label(), c.location().and_then(|l| i.page(l))) else { continue };
        let l = l.resolve();
        if l.as_str() == "sl" {
            if let Some(typst::foundations::Value::Str(v)) = c.to_packed::<MetadataElem>().map(|m| m.value.clone()) {
                names.insert(p.get(), v.to_string());
            }
        } else if let Some((u, n)) = l.as_str().strip_prefix("b-").and_then(|x| x.rsplit_once('-')) {
            seen.push((p.get(), u.to_string(), n.parse().unwrap_or(0)));
        }
    }
    let order: BTreeMap<&str, usize> = b.units.iter().enumerate().map(|(i, u)| (u.id.as_str(), i)).collect();
    seen.sort_by_key(|(_, u, n)| (order.get(u.as_str()).copied().unwrap_or(0), *n));
    for (p, u, n) in seen {
        first.entry(p).or_insert((u, n));
    }
    let Some(start) = first.keys().next().copied() else { return vec![] };
    let mut out: Vec<crate::layout::Lock> = vec![];
    for p in start..=doc.pages().len() {
        // Eine zusammengelegte Seite „12-13“ behält beide Nummern
        let name = names.get(&p).cloned().unwrap_or_else(|| (p - start + 1).to_string());
        if let Some((u, n)) = first.get(&p) {
            let text = b.units.iter().find(|x| &x.id == u).and_then(|x| x.node.content.get(*n)).map(|x| x.plain().chars().take(400).collect()).unwrap_or_default();
            out.push(crate::layout::Lock { unit: u.clone(), index: *n, text, blocks: vec![], labels: vec![name] });
        } else if let Some(l) = out.last_mut() {
            l.labels.push(name);
        }
    }
    // Zu jeder Stelle die Blöcke bis zur nächsten, höchstens bis zum Ende der Szene
    for q in 0..out.len() {
        let end = out.get(q + 1).filter(|n| n.unit == out[q].unit).map(|n| n.index);
        if let Some(u) = b.units.iter().find(|u| u.id == out[q].unit) {
            let c = &u.node.content;
            out[q].blocks = c[out[q].index.min(c.len())..end.unwrap_or(c.len()).min(c.len())].iter().take(120).map(crate::markup::mark_of).collect();
        }
    }
    out
}
/// Zitierstile, die Typst mitbringt: (Kürzel, Name)
pub fn cite_styles() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = hayagriva::archive::ArchivedStyle::all().iter().map(|s| (s.names()[0].to_string(), s.display_name().to_string())).collect();
    v.sort_by_key(|x| x.1.to_lowercase());
    v
}

pub fn svg_of(d: &PagedDocument) -> Option<String> {
    d.pages().first().map(|p| typst_svg::svg(p, &Default::default()))
}
/// Seite `i` als SVG. Eine Leerseite ist eine leere Zeichnung.
pub fn svg_page(s: &Set, mut i: usize) -> Option<String> {
    for g in &s.segs {
        if i < g.len() {
            return Some(match g.doc.pages().get(i + g.skip) {
                Some(p) => typst_svg::svg(p, &Default::default()),
                None => {
                    let z = g.doc.pages().first()?.frame.size();
                    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {0} {1}\" width=\"{0}pt\" height=\"{1}pt\"><rect width=\"100%\" height=\"100%\" fill=\"#fff\"/></svg>", z.x.to_pt(), z.y.to_pt())
                }
            });
        }
        i -= g.len();
    }
    None
}
fn pdf_err(e: impl IntoIterator<Item = typst::diag::SourceDiagnostic>) -> anyhow::Error {
    anyhow!("PDF: {}", e.into_iter().map(|x| x.message.to_string()).collect::<Vec<_>>().join("; "))
}
/// Rohes PDF, bei mehreren Stücken zu einer Datei verbunden.
fn raw_pdf(s: &Set, o: impl Fn() -> Result<typst_pdf::PdfOptions>, lines: bool) -> Result<Vec<u8>> {
    if let [g] = s.segs.as_slice() {
        if g.skip == 0 && (g.pad == 0 || lines) {
            return typst_pdf::pdf(&g.doc, &o()?).map_err(pdf_err);
        }
    }
    let mut out = Document::with_version("1.4");
    // PDF/X kennt nur die klassische Verweistabelle
    out.reference_table.cross_reference_type = lopdf::xref::XrefType::CrossReferenceTable;
    let root = out.new_object_id();
    let mut kids: Vec<Object> = vec![];
    for g in &s.segs {
        let raw = typst_pdf::pdf(&g.doc, &o()?).map_err(pdf_err)?;
        typst::comemo::evict(0);
        let mut d = Document::load_mem(&raw).map_err(|e| anyhow!("PDF verbinden: {e}"))?;
        d.renumber_objects_with(out.max_id + 1);
        out.max_id = d.max_id;
        let ids: Vec<ObjectId> = d.get_pages().into_values().collect();
        let mut size = Object::Null;
        for (i, id) in ids.iter().enumerate() {
            // Vom Seitenbaum geerbte Angaben an die Seite holen
            for k in [b"MediaBox".as_slice(), b"Resources"] {
                if !d.get_dictionary(*id).is_ok_and(|p| p.has(k)) {
                    let v = d.get_dictionary(*id).ok().and_then(|p| p.get(b"Parent").ok()).and_then(|r| r.as_reference().ok()).and_then(|r| d.get_dictionary(r).ok()).and_then(|p| p.get(k).ok()).cloned();
                    if let (Some(v), Ok(p)) = (v, d.get_dictionary_mut(*id)) {
                        p.set(k.to_vec(), v);
                    }
                }
            }
            let p = d.get_dictionary_mut(*id).map_err(|e| anyhow!("{e}"))?;
            p.set("Parent", root);
            for k in ["StructParents", "Annots", "Tabs"] {
                p.remove(k.as_bytes());
            }
            size = p.get(b"MediaBox").cloned().unwrap_or(Object::Null);
            if i >= g.skip {
                kids.push((*id).into());
            }
        }
        out.objects.append(&mut d.objects);
        for _ in 0..g.pad {
            let c = out.add_object(Stream::new(Dictionary::new(), vec![]));
            let e = out.add_object(dictionary! {"Type" => "Page", "Parent" => root, "MediaBox" => size.clone(), "Resources" => Dictionary::new(), "Contents" => c});
            kids.push(e.into());
        }
    }
    let pages = kids.clone();
    // Seitenbaum in Ästen, sonst werden Tausende Seiten in einem Feld langsam
    let count = kids.len() as i64;
    if kids.len() > 64 {
        let mut branches: Vec<Object> = vec![];
        for c in kids.chunks(64) {
            let b = out.add_object(dictionary! {"Type" => "Pages", "Parent" => root, "Count" => c.len() as i64, "Kids" => c.to_vec()});
            for k in c {
                if let Ok(p) = k.as_reference().and_then(|r| out.get_dictionary_mut(r)) {
                    p.set("Parent", b);
                }
            }
            branches.push(b.into());
        }
        kids = branches;
    }
    out.objects.insert(root, Object::Dictionary(dictionary! {"Type" => "Pages", "Count" => count, "Kids" => kids}));
    let mut cat = dictionary! {"Type" => "Catalog", "Pages" => root};
    if lines && !s.heads.is_empty() {
        let ol = outline(&mut out, &s.heads, &pages);
        cat.set("Outlines", ol);
        cat.set("PageMode", Object::Name(b"UseOutlines".to_vec()));
    }
    let cat = out.add_object(cat);
    out.trailer.set("Root", cat);
    out.prune_objects();
    out.renumber_objects();
    let mut v = vec![];
    out.save_to(&mut v).map_err(|e| anyhow!("PDF schreiben: {e}"))?;
    Ok(v)
}
fn pdf_text(s: &str) -> Object {
    let mut v = vec![0xFE, 0xFF];
    for u in s.encode_utf16() {
        v.extend(u.to_be_bytes());
    }
    Object::String(v, lopdf::StringFormat::Hexadecimal)
}
/// Lesezeichen in zwei Ebenen.
fn outline(d: &mut Document, heads: &[(Head, usize)], pages: &[Object]) -> ObjectId {
    let root = d.new_object_id();
    let mut tree: Vec<(ObjectId, &Head, usize, Vec<(ObjectId, &Head, usize)>)> = vec![];
    for (h, p) in heads {
        let id = d.new_object_id();
        match tree.last_mut().filter(|_| h.level > 1) {
            Some(t) => t.3.push((id, h, *p)),
            None => tree.push((id, h, *p, vec![])),
        }
    }
    let item = |h: &Head, p: usize, parent: ObjectId, prev: Option<ObjectId>, next: Option<ObjectId>| {
        let mut x = dictionary! {"Title" => pdf_text(&h.text), "Parent" => parent, "Dest" => vec![pages.get(p).cloned().unwrap_or(Object::Null), Object::Name(b"Fit".to_vec())]};
        if let Some(v) = prev {
            x.set("Prev", v);
        }
        if let Some(v) = next {
            x.set("Next", v);
        }
        x
    };
    for (i, (id, h, p, sub)) in tree.iter().enumerate() {
        let mut x = item(h, *p, root, i.checked_sub(1).map(|j| tree[j].0), tree.get(i + 1).map(|t| t.0));
        if let (Some(a), Some(z)) = (sub.first(), sub.last()) {
            x.set("First", a.0);
            x.set("Last", z.0);
            x.set("Count", -(sub.len() as i64));
        }
        d.objects.insert(*id, Object::Dictionary(x));
        for (j, (sid, h, p)) in sub.iter().enumerate() {
            let y = item(h, *p, *id, j.checked_sub(1).map(|k| sub[k].0), sub.get(j + 1).map(|t| t.0));
            d.objects.insert(*sid, Object::Dictionary(y));
        }
    }
    d.objects.insert(root, Object::Dictionary(dictionary! {"Type" => "Outlines", "First" => tree[0].0, "Last" => tree[tree.len() - 1].0, "Count" => tree.len() as i64}));
    root
}

/// Bildschirm-PDF mit Lesezeichen und Tags (PDF/UA-1, wenn möglich).
pub fn screen_pdf(s: &Set, ua: bool) -> Result<Vec<u8>> {
    let long = s.segs.len() > 1 || s.segs.iter().any(|g| g.skip > 0);
    raw_pdf(s, || {
        let st = if ua && !long { typst_pdf::PdfStandards::new(&[typst_pdf::PdfStandard::Ua_1]).map_err(|e| anyhow!("{}", e.message()))? } else { Default::default() };
        Ok(typst_pdf::PdfOptions { standards: st, tagged: !long, ..Default::default() })
    }, true)
}

/// Druck-PDF nach PDF/X-1a:2001 (oder X-3:2002). Schritt 3 bis 5 aus dem Masterplan.
pub fn print_pdf(s: &mut Set, b: &Book, l: &Layout, x3: bool) -> Result<Vec<u8>> {
    let raw = raw_pdf(s, || {
        let st = typst_pdf::PdfStandards::new(&[typst_pdf::PdfStandard::V_1_4]).map_err(|e| anyhow!("{}", e.message()))?;
        Ok(typst_pdf::PdfOptions { standards: st, tagged: false, ..Default::default() })
    }, false)?;
    let ru = rules(l);
    let mm = 72.0 / 25.4;
    let bl = s.geo.bleed * mm;
    let (tw, th) = (l.width * mm, l.height * mm);
    to_pdfx(&raw, &b.title, x3, ru.ink, l.icc_data.as_deref(), Some((tw, th, bl)), l.marks, &mut s.report)
}

const ICC_270: &[u8] = include_bytes!("../../../assets/icc/f270.icc");
const ICC_300: &[u8] = include_bytes!("../../../assets/icc/f300.icc");
const ICC_RGB: &[u8] = include_bytes!("../../../assets/icc/sRGB.icc");

/// Eigenes Druckprofil: CMYK-Ausgabeprofil nach ICC Version 2, mehr erlaubt PDF 1.3 nicht. Gibt den Namen zurück.
pub fn check_icc(d: &[u8]) -> Result<String> {
    if d.len() < 200 || d.len() > 20 << 20 || &d[36..40] != b"acsp" {
        anyhow::bail!("Das ist kein ICC-Profil.");
    }
    if &d[16..20] != b"CMYK" || &d[12..16] != b"prtr" {
        anyhow::bail!("Gebraucht wird ein CMYK-Druckprofil. Dieses ist für Bildschirme oder Graustufen.");
    }
    if d[8] > 2 {
        anyhow::bail!("Das Profil hat ICC-Version {}. PDF/X-1a verlangt Version 2.", d[8]);
    }
    moxcms::ColorProfile::new_from_slice(d).map_err(|e| anyhow!("Das Profil kann nicht gelesen werden: {e:?}"))?;
    // Name aus dem Eintrag „desc“
    let n = u32::from_be_bytes(d[128..132].try_into()?) as usize;
    for i in 0..n.min(100) {
        let Some(t) = d.get(132 + i * 12..144 + i * 12) else { break };
        if &t[..4] == b"desc" {
            let o = u32::from_be_bytes(t[4..8].try_into()?) as usize;
            let l = d.get(o + 8..o + 12).map(|x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]) as usize).unwrap_or(0);
            if let Some(x) = d.get(o + 12..o + 12 + l.min(200)) {
                return Ok(String::from_utf8_lossy(x).trim_end_matches('\0').trim().to_string());
            }
        }
    }
    Ok("Eigenes Profil".into())
}
/// sRGB → CMYK (FOGRA39), Rückgabe 4 Byte je Pixel.
pub fn rgb_to_cmyk(rgb: &[u8], ink: u32, own: Option<&[u8]>) -> Result<Vec<u8>> {
    use moxcms::{ColorProfile, Layout as L, RenderingIntent, TransformOptions};
    let src = ColorProfile::new_from_slice(ICC_RGB).map_err(|e| anyhow!("{e:?}"))?;
    let dst = ColorProfile::new_from_slice(own.unwrap_or(if ink <= 270 { ICC_270 } else { ICC_300 })).map_err(|e| anyhow!("{e:?}"))?;
    let t = src
        .create_transform_8bit(L::Rgb, &dst, L::Rgba, TransformOptions { rendering_intent: RenderingIntent::Perceptual, ..Default::default() })
        .map_err(|e| anyhow!("Farbumwandlung: {e:?}"))?;
    let mut out = vec![0u8; rgb.len() / 3 * 4];
    t.transform(rgb, &mut out).map_err(|e| anyhow!("Farbumwandlung: {e:?}"))?;
    // Farbauftrag hart begrenzen und Unbunt schwarz halten
    let max = ink as f32 * 2.55;
    for (p, q) in rgb.chunks_exact(3).zip(out.chunks_exact_mut(4)) {
        if p[0] == p[1] && p[1] == p[2] && p[0] < 12 {
            q.copy_from_slice(&[0, 0, 0, 255]);
        }
        let s: f32 = q.iter().map(|x| *x as f32).sum();
        if s > max {
            let k = q[3] as f32;
            let f = (max - k) / (s - k);
            for x in &mut q[..3] {
                *x = (*x as f32 * f) as u8;
            }
        }
    }
    Ok(out)
}
fn deflate(d: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut e = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::new(6));
    e.write_all(d).unwrap();
    e.finish().unwrap()
}

fn cs_name(d: &Document, o: &Object) -> String {
    let o = d.dereference(o).map(|x| x.1).unwrap_or(o);
    match o {
        Object::Name(n) => String::from_utf8_lossy(n).into_owned(),
        Object::Array(a) => {
            let n = a.first().and_then(|x| x.as_name().ok()).map(|x| String::from_utf8_lossy(x).into_owned()).unwrap_or_default();
            if n == "ICCBased" {
                let c = a.get(1).and_then(|x| d.dereference(x).ok()).and_then(|x| x.1.as_stream().ok()).and_then(|s| s.dict.get(b"N").ok()).and_then(|x| x.as_i64().ok()).unwrap_or(0);
                return match c {
                    1 => "DeviceGray",
                    3 => "DeviceRGB",
                    4 => "DeviceCMYK",
                    _ => "?",
                }
                .into();
            }
            n
        }
        _ => "?".into(),
    }
}

pub fn to_pdfx(raw: &[u8], title: &str, x3: bool, ink: u32, own: Option<&[u8]>, trim: Option<(f64, f64, f64)>, marks: bool, rep: &mut Report) -> Result<Vec<u8>> {
    let mut d = Document::load_mem(raw).map_err(|e| anyhow!("PDF lesen: {e}"))?;
    let ids: Vec<ObjectId> = d.objects.keys().copied().collect();
    // Katalog säubern: Tags, Metadaten, Aktionen, Links
    let cat = d.trailer.get(b"Root").and_then(|r| r.as_reference()).map_err(|_| anyhow!("PDF ohne Katalog"))?;
    {
        let c = d.get_dictionary_mut(cat).map_err(|e| anyhow!("{e}"))?;
        for k in ["StructTreeRoot", "MarkInfo", "Metadata", "Lang", "OutputIntents", "Names", "OpenAction", "AcroForm", "ViewerPreferences", "Extensions", "Version", "Outlines", "PageMode"] {
            c.remove(k.as_bytes());
        }
    }
    let (mut rgb_images, mut transparent) = (0, 0);
    for id in &ids {
        // Farbräume in Ressourcen auflösen
        let Ok(obj) = d.get_object(*id).cloned() else { continue };
        let dict = match &obj {
            Object::Dictionary(x) => x.clone(),
            Object::Stream(s) => s.dict.clone(),
            _ => continue,
        };
        let ty = dict.get(b"Type").and_then(|t| t.as_name()).map(|n| n.to_vec()).unwrap_or_default();
        let sub = dict.get(b"Subtype").and_then(|t| t.as_name()).map(|n| n.to_vec()).unwrap_or_default();
        if sub == b"Image" {
            let Object::Stream(st) = &obj else { continue };
            if dict.has(b"SMask") {
                transparent += 1;
            }
            let cs = dict.get(b"ColorSpace").map(|c| cs_name(&d, c)).unwrap_or_default();
            let mut nd = dict.clone();
            nd.remove(b"SMask");
            nd.remove(b"Interpolate");
            if cs == "DeviceRGB" {
                rgb_images += 1;
                let (w, h) = (dict.get(b"Width").and_then(|x| x.as_i64()).unwrap_or(0), dict.get(b"Height").and_then(|x| x.as_i64()).unwrap_or(0));
                let px = pixels(st)?;
                if px.len() != (w * h * 3) as usize {
                    bail!("Unerwartetes Bildformat im PDF ({} Byte statt {}).", px.len(), w * h * 3);
                }
                let c = rgb_to_cmyk(&px, ink, own)?;
                nd.remove(b"DecodeParms");
                nd.remove(b"Decode");
                nd.set("ColorSpace", Object::Name(b"DeviceCMYK".to_vec()));
                nd.set("BitsPerComponent", 8);
                nd.set("Filter", Object::Name(b"FlateDecode".to_vec()));
                d.objects.insert(*id, Object::Stream(Stream::new(nd, deflate(&c)).with_compression(false)));
            } else {
                nd.set("ColorSpace", Object::Name(cs.into_bytes()));
                d.objects.insert(*id, Object::Stream(Stream::new(nd, st.content.clone()).with_compression(false)));
            }
            continue;
        }
        if ty == b"Page" {
            let p = d.get_dictionary_mut(*id).map_err(|e| anyhow!("{e}"))?;
            for k in ["Annots", "StructParents", "Tabs", "Group", "AA", "UserUnit"] {
                p.remove(k.as_bytes());
            }
            if let Some((tw, th, bl)) = trim {
                let mb: Vec<f64> = p.get(b"MediaBox").and_then(|m| m.as_array()).map(|a| a.iter().filter_map(|x| x.as_float().ok().map(|f| f as f64)).collect()).unwrap_or(vec![0.0, 0.0, tw, th]);
                let (w, h) = (mb[2] - mb[0], mb[3] - mb[1]);
                let (x, y) = (mb[0] + (w - tw).max(0.0) / 2.0, mb[1] + (h - th).max(0.0) / 2.0);
                let r = |a: f64, b: f64, c: f64, e: f64| Object::Array([a, b, c, e].iter().map(|v| Object::Real((v * 1000.0).round() / 1000.0)).collect());
                p.set("TrimBox", r(x, y, x + tw.min(w), y + th.min(h)));
                p.set("BleedBox", r((x - bl).max(mb[0]), (y - bl).max(mb[1]), (x + tw + bl).min(mb[2]), (y + th + bl).min(mb[3])));
                p.remove(b"ArtBox");
                p.remove(b"CropBox");
                if marks {
                    let m = bl.max(8.5) + 20.0;
                    p.set("MediaBox", r(x - m, y - m, x + tw + m, y + th + m));
                    let mut c = String::from("Q q 1 1 1 1 K 0.25 w\n");
                    let (a, e) = (m - 1.0, bl.max(8.5) + 2.0);
                    for (px, s) in [(x, -1.0), (x + tw, 1.0)] {
                        for (py, t) in [(y, -1.0), (y + th, 1.0)] {
                            c.push_str(&format!("{:.3} {py:.3} m {:.3} {py:.3} l S\n{px:.3} {:.3} m {px:.3} {:.3} l S\n", px + s * e, px + s * a, py + t * e, py + t * a));
                        }
                    }
                    c.push_str("Q\n");
                    let old = match p.get(b"Contents") {
                        Ok(Object::Array(v)) => v.clone(),
                        Ok(o) => vec![o.clone()],
                        _ => vec![],
                    };
                    let pre = d.add_object(Stream::new(Dictionary::new(), b"q\n".to_vec()));
                    let post = d.add_object(Stream::new(Dictionary::new(), c.into_bytes()));
                    let mut v: Vec<Object> = vec![pre.into()];
                    v.extend(old);
                    v.push(post.into());
                    d.get_dictionary_mut(*id).map_err(|e| anyhow!("{e}"))?.set("Contents", v);
                }
            }
        }
        if sub == b"Form" {
            if let Ok(Object::Stream(s)) = d.get_object_mut(*id) {
                s.dict.remove(b"Group");
                s.dict.remove(b"StructParents");
            }
        }
        // Transparenz in ExtGState
        if dict.has(b"ca") || dict.has(b"CA") || dict.has(b"SMask") || dict.has(b"BM") {
            let one = |k: &[u8]| dict.get(k).ok().and_then(|x| x.as_float().ok()).unwrap_or(1.0) >= 0.999;
            let none = dict.get(b"SMask").map(|s| s.as_name().is_ok_and(|n| n == b"None")).unwrap_or(true);
            if !one(b"ca") || !one(b"CA") || !none {
                transparent += 1;
            }
            if let Ok(x) = d.get_dictionary_mut(*id) {
                for k in ["ca", "CA", "SMask", "BM", "AIS"] {
                    x.remove(k.as_bytes());
                }
            }
        }
        // Benannte Farbräume auf Gerätefarben umstellen
        for holder in [b"ColorSpace".as_slice(), b"Resources".as_slice()] {
            let _ = holder;
        }
    }
    // Farbraum-Ressourcen (auch verschachtelt) ersetzen
    let snapshot = d.clone();
    let mut rgb_vec = 0;
    for id in &ids {
        if let Some(o) = d.objects.get_mut(id) {
            let di = match o {
                Object::Dictionary(x) => x,
                Object::Stream(s) => &mut s.dict,
                _ => continue,
            };
            fix_cs(di, &snapshot, &mut rgb_vec);
        }
    }
    // Metadaten und Ausgabebedingung
    let now = chrono::Utc::now().format("D:%Y%m%d%H%M%S+00'00'").to_string();
    let lit = |s: &str| {
        if s.is_ascii() {
            Object::string_literal(s)
        } else {
            let mut v = vec![0xFE, 0xFF];
            for u in s.encode_utf16() {
                v.extend(u.to_be_bytes());
            }
            Object::String(v, lopdf::StringFormat::Hexadecimal)
        }
    };
    let mut info = Dictionary::new();
    info.set("Title", lit(if title.is_empty() { "Ohne Titel" } else { title }));
    info.set("Creator", lit("Autoren-Suite"));
    info.set("Producer", lit("Autoren-Suite"));
    info.set("CreationDate", lit(&now));
    info.set("ModDate", lit(&now));
    info.set("Trapped", Object::Name(b"False".to_vec()));
    info.set("GTS_PDFXVersion", lit(if x3 { "PDF/X-3:2002" } else { "PDF/X-1:2001" }));
    if !x3 {
        info.set("GTS_PDFXConformance", lit("PDF/X-1a:2001"));
    }
    let info = d.add_object(info);
    d.trailer.set("Info", info);
    let icc = d.add_object(Stream::new(dictionary! {"N" => 4, "Alternate" => "DeviceCMYK", "Filter" => "FlateDecode"}, deflate(own.unwrap_or(if ink <= 270 { ICC_270 } else { ICC_300 }))).with_compression(false));
    let oi = d.add_object(if let Some(p) = own {
        let name: String = check_icc(p)?.chars().filter(|c| c.is_ascii() && !c.is_control()).collect();
        dictionary! {"Type" => "OutputIntent", "S" => "GTS_PDFX", "OutputConditionIdentifier" => lit("Custom"), "OutputCondition" => lit(&name), "Info" => lit(&name), "DestOutputProfile" => icc}
    } else { dictionary! {
        "Type" => "OutputIntent", "S" => "GTS_PDFX",
        "OutputConditionIdentifier" => lit("FOGRA39"),
        "OutputCondition" => lit("Offset, ISO 12647-2:2004/Amd 1, OFCOM, paper type 1 or 2 = coated art, 115 g/m2"),
        "RegistryName" => lit("http://www.color.org"),
        "Info" => lit("Coated FOGRA39 (ISO 12647-2:2004)"),
        "DestOutputProfile" => icc
    } });
    d.get_dictionary_mut(cat).map_err(|e| anyhow!("{e}"))?.set("OutputIntents", vec![oi.into()]);
    let idv = Object::String(hash16(raw), lopdf::StringFormat::Hexadecimal);
    d.trailer.set("ID", vec![idv.clone(), idv]);
    d.version = "1.3".into();
    d.prune_objects();
    d.renumber_objects();
    let mut out = vec![];
    d.save_to(&mut out).map_err(|e| anyhow!("PDF schreiben: {e}"))?;
    if rgb_images > 0 {
        rep.add("ok", format!("{rgb_images} Farbbild(er) nach CMYK umgewandelt, höchstens {ink} % Farbauftrag."));
    }
    if transparent > 0 {
        rep.add("fehler", format!("{transparent} Stelle(n) mit Transparenz. PDF/X-1a erlaubt keine."));
    }
    check_pdfx(&out, x3, rep)?;
    Ok(out)
}
fn hash16(d: &[u8]) -> Vec<u8> {
    let mut h: u128 = 0x6c62272e07bb014262b821756295c58d;
    for b in d {
        h = (h ^ *b as u128).wrapping_mul(0x0000000001000000000000000000013B);
    }
    h.to_be_bytes().to_vec()
}
fn fix_cs(di: &mut Dictionary, s: &Document, rgb: &mut usize) {
    if let Ok(Object::Dictionary(m)) = di.get_mut(b"ColorSpace") {
        let names: Vec<Vec<u8>> = m.iter().map(|x| x.0.clone()).collect();
        for n in names {
            let c = cs_name(s, m.get(&n).unwrap());
            if c == "DeviceRGB" {
                *rgb += 1;
            }
            if c.starts_with("Device") {
                // Ressourcen dürfen Gerätefarbräume als Namen führen
                m.set(n, Object::Name(c.into_bytes()));
            }
        }
    }
    let keys: Vec<Vec<u8>> = di.iter().map(|x| x.0.clone()).collect();
    for k in keys {
        if let Ok(Object::Dictionary(x)) = di.get_mut(&k) {
            fix_cs(x, s, rgb);
        }
    }
}
fn pixels(s: &Stream) -> Result<Vec<u8>> {
    let f: Vec<Vec<u8>> = match s.dict.get(b"Filter") {
        Ok(Object::Name(n)) => vec![n.clone()],
        Ok(Object::Array(a)) => a.iter().filter_map(|x| x.as_name().ok().map(|n| n.to_vec())).collect(),
        _ => vec![],
    };
    let mut data = s.content.clone();
    for x in f {
        match x.as_slice() {
            b"FlateDecode" => {
                let mut v = vec![];
                flate2::read::ZlibDecoder::new(&data[..]).read_to_end(&mut v)?;
                data = v;
                let p = s.dict.get(b"DecodeParms").and_then(|p| p.as_dict()).ok();
                let pr = p.and_then(|p| p.get(b"Predictor").ok()).and_then(|x| x.as_i64().ok()).unwrap_or(1);
                if pr >= 10 {
                    let c = p.and_then(|p| p.get(b"Columns").ok()).and_then(|x| x.as_i64().ok()).unwrap_or(1) as usize * p.and_then(|p| p.get(b"Colors").ok()).and_then(|x| x.as_i64().ok()).unwrap_or(1) as usize;
                    data = unpredict(&data, c, 3);
                }
            }
            b"DCTDecode" => data = image::load_from_memory_with_format(&data, image::ImageFormat::Jpeg)?.to_rgb8().into_raw(),
            _ => bail!("Bildfilter nicht unterstützt."),
        }
    }
    Ok(data)
}
fn unpredict(d: &[u8], row: usize, bpp: usize) -> Vec<u8> {
    let mut out: Vec<u8> = vec![];
    let mut prev = vec![0u8; row];
    for r in d.chunks(row + 1) {
        let mut cur = r[1..].to_vec();
        for i in 0..cur.len() {
            let a = if i >= bpp { cur[i - bpp] } else { 0 } as i32;
            let b = prev[i] as i32;
            let c = if i >= bpp { prev[i - bpp] } else { 0 } as i32;
            let add = match r[0] {
                1 => a,
                2 => b,
                3 => (a + b) / 2,
                4 => {
                    let p = a + b - c;
                    let (x, y, z) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
                    if x <= y && x <= z { a } else if y <= z { b } else { c }
                }
                _ => 0,
            };
            cur[i] = (cur[i] as i32 + add) as u8;
        }
        out.extend(&cur);
        prev = cur;
    }
    out
}

/// Eigene Prüfung der fertigen Datei. Ersetzt keine unabhängige Prüfung durch Acrobat Preflight.
pub fn check_pdfx(pdf: &[u8], x3: bool, rep: &mut Report) -> Result<()> {
    let d = Document::load_mem(pdf).map_err(|e| anyhow!("{e}"))?;
    let mut bad: Vec<String> = vec![];
    if d.version != "1.3" || !pdf.starts_with(b"%PDF-1.3") {
        bad.push(format!("PDF-Version ist {}, nötig ist 1.3", d.version));
    }
    let (mut fonts, mut embedded) = (0, 0);
    for o in d.objects.values() {
        let di = match o {
            Object::Dictionary(x) => x,
            Object::Stream(s) => &s.dict,
            _ => continue,
        };
        let name = |k: &[u8]| di.get(k).ok().and_then(|x| x.as_name().ok()).map(|n| String::from_utf8_lossy(n).into_owned()).unwrap_or_default();
        if name(b"Type") == "FontDescriptor" {
            fonts += 1;
            if di.has(b"FontFile") || di.has(b"FontFile2") || di.has(b"FontFile3") {
                embedded += 1;
            }
        }
        if name(b"Subtype") == "OpenType" {
            bad.push("OpenType-Schriftcontainer ist erst ab PDF 1.6 erlaubt".into());
        }
        if name(b"Subtype") == "Image" {
            let c = di.get(b"ColorSpace").map(|c| cs_name(&d, c)).unwrap_or_default();
            if c != "DeviceGray" && c != "DeviceCMYK" && !(x3 && c == "DeviceRGB") {
                bad.push(format!("Bild im Farbraum {c}"));
            }
            if di.has(b"SMask") {
                bad.push("Bild mit Transparenzmaske".into());
            }
        }
        if di.has(b"Group") {
            bad.push("Transparenzgruppe".into());
        }
        if matches!(name(b"Type").as_str(), "ObjStm" | "XRef" | "Annot") {
            bad.push(format!("Nicht erlaubtes Element {}", name(b"Type")));
        }
        for k in ["JavaScript", "EF", "Encrypt"] {
            if di.has(k.as_bytes()) {
                bad.push(format!("Nicht erlaubtes Element {k}"));
            }
        }
    }
    for (_, id) in d.get_pages() {
        let p = d.get_dictionary(id).map_err(|e| anyhow!("{e}"))?;
        if !p.has(b"TrimBox") {
            bad.push("Seite ohne TrimBox".into());
        }
        let c = d.get_page_content(id);
        // RGB-Operatoren im Seiteninhalt
        if let Ok(ct) = lopdf::content::Content::decode(&c) {
            for op in ct.operations {
                if matches!(op.operator.as_str(), "rg" | "RG") {
                    bad.push("RGB-Farbe im Seiteninhalt".into());
                    break;
                }
                if matches!(op.operator.as_str(), "cs" | "CS") {
                    let n = op.operands.first().and_then(|x| x.as_name().ok()).map(|n| n.to_vec()).unwrap_or_default();
                    let res = page_cs(&d, id, &n);
                    if res == "DeviceRGB" {
                        bad.push("RGB-Farbe im Seiteninhalt".into());
                        break;
                    }
                }
            }
        }
    }
    if embedded < fonts {
        bad.push("Nicht alle Schriften sind eingebettet".into());
    }
    let cat = d.catalog().map_err(|e| anyhow!("{e}"))?;
    if !cat.has(b"OutputIntents") {
        bad.push("Ausgabebedingung fehlt".into());
    }
    if d.trailer.get(b"ID").is_err() {
        bad.push("Dateikennung fehlt".into());
    }
    bad.sort();
    bad.dedup();
    if bad.is_empty() {
        rep.add("ok", format!("{} erfüllt: PDF 1.3, {embedded} Schriften eingebettet, keine Transparenz, kein RGB.", if x3 { "PDF/X-3:2002" } else { "PDF/X-1a:2001" }));
    } else {
        for b in bad {
            rep.add("fehler", b);
        }
    }
    Ok(())
}
fn page_cs(d: &Document, page: ObjectId, n: &[u8]) -> String {
    let nm = String::from_utf8_lossy(n).into_owned();
    if nm.starts_with("Device") {
        return nm;
    }
    let p = d.get_dictionary(page).ok();
    let r = p.and_then(|p| p.get(b"Resources").ok()).and_then(|r| d.dereference(r).ok()).and_then(|r| r.1.as_dict().ok());
    let c = r.and_then(|r| r.get(b"ColorSpace").ok()).and_then(|r| d.dereference(r).ok()).and_then(|r| r.1.as_dict().ok());
    c.and_then(|c| c.get(n).ok()).map(|x| cs_name(d, x)).unwrap_or_default()
}
