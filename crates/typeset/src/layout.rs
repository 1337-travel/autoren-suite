//! Einstellungen, Vorlagen und Druckdienstleister.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub template: String,
    /// Endformat in mm
    pub width: f64,
    pub height: f64,
    pub printer: String,
    /// taschenbuch, hardcover
    pub binding: String,
    /// weiss, creme
    pub paper: String,
    pub color: bool,
    /// Ränder in mm; 0 = automatisch
    pub inner: f64,
    pub outer: f64,
    pub top: f64,
    pub bottom: f64,
    pub bleed: bool,
    pub font: String,
    pub heading_font: String,
    pub size: f64,
    pub leading: f64,
    pub indent: f64,
    pub justify: bool,
    pub hyphenate: bool,
    /// zentriert, links, gross, schlicht, linie, nummer
    pub chapter_style: String,
    /// nummer, wort, keine
    pub chapter_number: String,
    pub chapter_start: String,
    pub sink: f64,
    pub drop_cap: bool,
    pub first_caps: bool,
    pub scene_sep: String,
    /// aussen, mitte, keine
    pub header: String,
    /// unten, oben, keine
    pub folio: String,
    pub toc: bool,
    pub title_page: bool,
    pub copyright_page: bool,
    pub dedication: String,
    pub notes: String,
    pub cite_style: String,
    /// Eigenes CMYK-Profil (Medien-Kennung), leer = FOGRA39
    pub icc: String,
    #[serde(skip)]
    pub icc_data: Option<Vec<u8>>,
    pub index: bool,
    /// din5007-1, din5007-2
    pub index_sort: String,
    pub figures_list: bool,
    /// Bild am Kapitelanfang: Medien-Kennung oder „karte“ für das Bild der Karteikarte
    pub chapter_image: String,
    /// kopf = über dem Titel, seite = hinter der ganzen ersten Seite
    pub chapter_image_place: String,
    /// Bild statt Zeichen zwischen zwei Szenen
    pub sep_image: String,
    /// keine, linie, doppelt, ecken
    pub frame: String,
    /// Farbschnitt: Farbe (#rrggbb) oder Bild, das über alle Blätter läuft
    pub edge_color: String,
    pub edge_image: String,
    pub edge_all: bool,
    /// Schnittmarken außerhalb des Endformats
    pub marks: bool,
    /// Jede wievielte Verszeile gezählt wird, 0 = keine
    pub verse_numbers: u32,
    /// Vorgaben einer selbst eingetragenen Druckerei (`printer` = „eigen“)
    pub own_print: OwnPrint,
    /// Aufteilung in Bände, leer = ein Band
    pub bands: Vec<Band>,
    /// weiter = Seitenzahlen laufen durch, neu = jeder Band beginnt bei 1
    pub band_pages: String,
    /// letzter = Gesamtregister im letzten Band, alle = in jedem, jeder = jeder Band nur seine Einträge
    pub band_index: String,
    /// Schlusszeile „Ende von Band I“
    pub band_end: bool,
    /// Überblick über den Inhalt aller Bände
    pub band_toc: bool,
    /// Drehbuch: gesperrte Seiten der ausgegebenen Fassung, leer = frei
    pub locked: Vec<Lock>,
    /// Drehbuch: Name der Fassung in der Kopfzeile, zum Beispiel „Blau, 24.12.2026“
    pub revision: String,
}
/// Ein Band: beginnt mit diesem Teil oder Kapitel (der erste immer am Anfang).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Band {
    pub start: String,
    pub title: String,
    pub isbn: String,
}
/// Eine Stelle, an der in der gesperrten Fassung eine Seite begann.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lock {
    pub unit: String,
    pub index: usize,
    pub text: String,
    /// Prüfsummen aller Blöcke bis zur nächsten Stelle, damit alte Absätze von neuen zu unterscheiden sind
    pub blocks: Vec<u32>,
    /// Seitennummern bis zur nächsten Stelle, meist nur eine
    pub labels: Vec<String>,
}
impl Default for Layout {
    fn default() -> Self {
        Layout {
            template: "klassik".into(),
            width: 135.0,
            height: 215.0,
            printer: "kdp".into(),
            binding: "taschenbuch".into(),
            paper: "creme".into(),
            color: false,
            inner: 0.0,
            outer: 0.0,
            top: 0.0,
            bottom: 0.0,
            bleed: false,
            font: "EB Garamond".into(),
            heading_font: String::new(),
            size: 11.0,
            leading: 14.0,
            indent: 4.5,
            justify: true,
            hyphenate: true,
            chapter_style: "zentriert".into(),
            chapter_number: "keine".into(),
            chapter_start: "rechts".into(),
            sink: 22.0,
            drop_cap: false,
            first_caps: false,
            scene_sep: "***".into(),
            header: "aussen".into(),
            folio: "unten".into(),
            toc: false,
            title_page: true,
            copyright_page: true,
            dedication: String::new(),
            notes: "fuss".into(),
            cite_style: "chicago-author-date".into(),
            icc: String::new(),
            icc_data: None,
            index: true,
            index_sort: "din5007-1".into(),
            figures_list: false,
            chapter_image: String::new(),
            chapter_image_place: "kopf".into(),
            sep_image: String::new(),
            frame: "keine".into(),
            edge_color: String::new(),
            edge_image: String::new(),
            edge_all: false,
            marks: false,
            verse_numbers: 0,
            own_print: OwnPrint::default(),
            bands: vec![],
            band_pages: "weiter".into(),
            band_index: "letzter".into(),
            band_end: false,
            band_toc: false,
            locked: vec![],
            revision: String::new(),
        }
    }
}

pub fn templates() -> Vec<(&'static str, &'static str, Layout)> {
    let d = Layout::default;
    vec![
        ("klassik", "Klassik", d()),
        ("roman", "Roman", Layout { font: "Vollkorn".into(), size: 10.0, leading: 13.6, chapter_style: "links".into(), scene_sep: "leer".into(), ..d() }),
        ("krimi", "Krimi", Layout { font: "Source Serif 4".into(), heading_font: "Source Sans 3".into(), size: 9.8, leading: 13.6, chapter_style: "gross".into(), chapter_number: "nummer".into(), sink: 14.0, scene_sep: "leer".into(), header: "mitte".into(), ..d() }),
        ("fantasy", "Fantasy", Layout { font: "Alegreya".into(), heading_font: "Cormorant Garamond".into(), size: 10.8, leading: 13.8, chapter_style: "linie".into(), chapter_number: "wort".into(), drop_cap: true, scene_sep: "❦".into(), ..d() }),
        ("romance", "Liebesroman", Layout { font: "Crimson Pro".into(), heading_font: "Cormorant Garamond".into(), size: 11.0, leading: 14.2, chapter_style: "zentriert".into(), sink: 30.0, scene_sep: "~".into(), first_caps: true, ..d() }),
        ("literarisch", "Literarisch", Layout { font: "Cormorant Garamond".into(), size: 12.2, leading: 15.4, chapter_style: "schlicht".into(), sink: 34.0, header: "keine".into(), scene_sep: "leer".into(), ..d() }),
        ("modern", "Modern", Layout { font: "Literata".into(), heading_font: "Source Sans 3".into(), size: 9.4, leading: 14.0, chapter_style: "links".into(), justify: false, hyphenate: false, scene_sep: "—".into(), ..d() }),
        ("jugendbuch", "Jugendbuch", Layout { font: "Literata".into(), size: 10.2, leading: 15.6, chapter_style: "gross".into(), chapter_number: "nummer".into(), sink: 10.0, scene_sep: "* * *".into(), ..d() }),
        ("thriller", "Thriller", Layout { font: "Crimson Pro".into(), heading_font: "Source Sans 3".into(), size: 10.8, leading: 13.8, chapter_style: "linie".into(), chapter_number: "nummer".into(), sink: 8.0, scene_sep: "leer".into(), first_caps: true, ..d() }),
        ("historisch", "Historischer Roman", Layout { font: "EB Garamond".into(), heading_font: "Cormorant Garamond".into(), size: 11.4, leading: 14.2, chapter_style: "zentriert".into(), chapter_number: "wort".into(), drop_cap: true, sink: 26.0, scene_sep: "❦".into(), ..d() }),
        ("scifi", "Science-Fiction", Layout { font: "Source Serif 4".into(), heading_font: "Atkinson Hyperlegible".into(), size: 9.6, leading: 13.6, chapter_style: "links".into(), chapter_number: "nummer".into(), sink: 18.0, scene_sep: "—".into(), header: "aussen".into(), ..d() }),
        ("maerchen", "Märchen", Layout { font: "Alegreya".into(), heading_font: "Vollkorn".into(), size: 12.0, leading: 17.0, chapter_style: "zentriert".into(), drop_cap: true, sink: 22.0, scene_sep: "❦".into(), header: "keine".into(), ..d() }),
        ("biografie", "Biografie", Layout { font: "Spectral".into(), size: 10.0, leading: 14.6, width: 140.0, height: 215.0, chapter_style: "links".into(), chapter_number: "nummer".into(), sink: 24.0, first_caps: true, scene_sep: "leer".into(), ..d() }),
        ("reise", "Reisebuch", Layout { font: "Literata".into(), heading_font: "Vollkorn".into(), size: 9.4, leading: 14.4, width: 148.0, height: 210.0, chapter_style: "links".into(), sink: 12.0, scene_sep: "~".into(), folio: "aussen".into(), ..d() }),
        ("grossdruck", "Großdruck", Layout { font: "Atkinson Hyperlegible".into(), size: 16.0, leading: 23.0, width: 170.0, height: 240.0, justify: false, hyphenate: false, indent: 0.0, chapter_style: "links".into(), header: "keine".into(), ..d() }),
        ("taschenbuch", "Kompaktes Taschenbuch", Layout { font: "Crimson Pro".into(), size: 9.8, leading: 12.2, width: 125.0, height: 190.0, sink: 14.0, ..d() }),
        ("us_trade", "US Trade 6 × 9", Layout { font: "Libre Baskerville".into(), size: 9.2, leading: 14.4, width: 152.4, height: 228.6, chapter_number: "wort".into(), ..d() }),
        ("us_digest", "US Digest 5,5 × 8,5", Layout { font: "EB Garamond".into(), size: 11.0, leading: 14.0, width: 139.7, height: 215.9, first_caps: true, ..d() }),
        ("sachbuch", "Sachbuch", Layout { font: "Source Serif 4".into(), heading_font: "Source Sans 3".into(), size: 9.6, leading: 13.8, width: 155.0, height: 230.0, chapter_style: "nummer".into(), chapter_number: "nummer".into(), toc: true, sink: 6.0, header: "aussen".into(), ..d() }),
        ("wissenschaft", "Wissenschaft", Layout { font: "Spectral".into(), size: 9.8, leading: 14.0, width: 170.0, height: 240.0, chapter_style: "nummer".into(), chapter_number: "nummer".into(), toc: true, sink: 4.0, cite_style: "deutsche-gesellschaft-für-psychologie".into(), figures_list: true, ..d() }),
        ("ratgeber", "Ratgeber", Layout { font: "Literata".into(), heading_font: "Source Sans 3".into(), size: 9.4, leading: 14.2, width: 148.0, height: 210.0, chapter_style: "nummer".into(), chapter_number: "nummer".into(), toc: true, indent: 0.0, sink: 6.0, ..d() }),
        ("gedichte", "Gedichte", Layout { font: "Cormorant Garamond".into(), size: 12.5, leading: 17.0, width: 120.0, height: 190.0, justify: false, hyphenate: false, indent: 0.0, chapter_style: "schlicht".into(), sink: 0.0, header: "keine".into(), ..d() }),
        ("drehbuch", "Drehbuch A4", Layout { template: "drehbuch".into(), printer: "pdf".into(), font: "Courier Prime".into(), size: 12.0, leading: 12.0, width: 210.0, height: 297.0, justify: false, hyphenate: false, indent: 0.0, ..d() }),
        ("screenplay", "Screenplay US Letter", Layout { template: "drehbuch".into(), printer: "pdf".into(), font: "Courier Prime".into(), size: 12.0, leading: 12.0, width: 215.9, height: 279.4, justify: false, hyphenate: false, indent: 0.0, ..d() }),
    ]
    .into_iter()
    .map(|(a, b, mut l)| {
        if l.template != "drehbuch" {
            l.template = a.into();
        }
        (a, b, l)
    })
    .collect()
}

// ---------- Druckdaten ----------
/// Vorgaben der Druckereien als Daten mit Quelle und Prüfdatum. Eine neuere, signierte Fassung kann mit den Updates kommen.
#[derive(Debug, Clone, Deserialize)]
pub struct PrintData {
    pub stand: String,
    pub anbieter: std::collections::BTreeMap<String, Printer>,
}
#[derive(Debug, Clone, Deserialize)]
pub struct Printer {
    pub name: String,
    pub quelle: String,
    pub geprueft: String,
    pub hinweis: String,
    /// Die erste passende Zeile gilt
    pub seiten: Vec<PageRule>,
    pub teiler: u32,
    pub farbauftrag: u32,
    pub beschnitt: f64,
    pub bund: Vec<(u32, f64)>,
    pub rand: f64,
    pub rand_beschnitt: f64,
    #[serde(default)]
    pub ruecken: Option<Spine>,
    pub ruecktext_ab: u32,
    pub decke: Case,
}
#[derive(Debug, Clone, Deserialize)]
pub struct PageRule {
    #[serde(default)]
    pub einband: String,
    #[serde(default)]
    pub papier: String,
    #[serde(default)]
    pub farbe: Option<bool>,
    #[serde(default)]
    pub breite_ab: f64,
    #[serde(default)]
    pub hoehe_ab: f64,
    pub min: u32,
    pub max: u32,
}
/// Millimeter je Seite und Zuschlag für den Einband.
#[derive(Debug, Clone, Deserialize)]
pub struct Spine {
    pub weiss: f64,
    pub creme: f64,
    pub farbe: f64,
    pub paperback: f64,
    pub hardcover: f64,
    pub geschaetzt: bool,
}
/// Hardcover-Decke gegenüber dem Buchblock.
#[derive(Debug, Clone, Deserialize)]
pub struct Case {
    pub breiter: f64,
    pub hoeher: f64,
    pub einschlag: f64,
}
static DATA: std::sync::RwLock<Option<std::sync::Arc<PrintData>>> = std::sync::RwLock::new(None);
fn parse(s: &str) -> Option<PrintData> {
    let d: PrintData = serde_json::from_str(s).ok()?;
    let ok = |p: &Printer| !p.seiten.is_empty() && p.seiten.iter().all(|r| r.min <= r.max && r.max > 0) && p.teiler > 0 && !p.bund.is_empty() && p.beschnitt >= 0.0 && p.beschnitt < 30.0;
    (["kdp", "ingram", "bod", "epubli", "tolino", "tredition", "pdf"].iter().all(|k| d.anbieter.contains_key(*k)) && d.anbieter.values().all(ok)).then_some(d)
}
pub fn print_data() -> std::sync::Arc<PrintData> {
    if let Some(d) = DATA.read().unwrap_or_else(|e| e.into_inner()).as_ref() {
        return d.clone();
    }
    let d = std::sync::Arc::new(parse(include_str!("druckdaten.json")).expect("mitgelieferte Druckdaten"));
    *DATA.write().unwrap_or_else(|e| e.into_inner()) = Some(d.clone());
    d
}
/// Neuere Daten übernehmen. Unvollständiges oder Älteres wird abgelehnt.
pub fn set_print_data(s: &str) -> bool {
    match parse(s) {
        Some(d) if d.stand > print_data().stand => {
            *DATA.write().unwrap_or_else(|e| e.into_inner()) = Some(std::sync::Arc::new(d));
            true
        }
        _ => false,
    }
}
/// Eigene Druckerei, etwa für Offset- oder Dünndruck: Angaben aus deren Angebot.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct OwnPrint {
    pub name: String,
    pub min: u32,
    pub max: u32,
    pub multiple: u32,
    pub bleed: f64,
    pub gutter: f64,
    pub outer: f64,
    pub ink: u32,
    /// Papier in g/m²
    pub gsm: f64,
    /// Volumen in cm³/g, bestimmt mit dem Gewicht die Dicke
    pub volume: f64,
    /// Zuschlag des Einbands auf den Rücken in mm
    pub board: f64,
}
impl Default for OwnPrint {
    fn default() -> Self {
        OwnPrint { name: String::new(), min: 1, max: 0, multiple: 4, bleed: 3.0, gutter: 13.0, outer: 10.0, ink: 300, gsm: 80.0, volume: 1.3, board: 0.5 }
    }
}
fn own_printer(o: &OwnPrint) -> Printer {
    // Ein Blatt hat zwei Seiten
    let page = (o.gsm * o.volume / 1000.0 / 2.0).clamp(0.005, 1.0);
    let max = if o.max == 0 { 100_000 } else { o.max };
    Printer {
        name: if o.name.is_empty() { "Eigene Druckerei".into() } else { o.name.clone() },
        quelle: String::new(),
        geprueft: String::new(),
        hinweis: String::new(),
        seiten: vec![PageRule { einband: String::new(), papier: String::new(), farbe: None, breite_ab: 0.0, hoehe_ab: 0.0, min: o.min.min(max), max }],
        teiler: o.multiple.max(1),
        farbauftrag: o.ink.clamp(150, 400),
        beschnitt: o.bleed.clamp(0.0, 20.0),
        bund: vec![(100_000, o.gutter.clamp(3.0, 60.0))],
        rand: o.outer.clamp(3.0, 60.0),
        rand_beschnitt: o.outer.clamp(3.0, 60.0),
        ruecken: Some(Spine { weiss: page, creme: page, farbe: page, paperback: o.board, hardcover: o.board, geschaetzt: true }),
        ruecktext_ab: 48,
        decke: Case { breiter: 3.0, hoeher: 6.0, einschlag: 16.0 },
    }
}
pub fn printer(l: &Layout) -> Printer {
    if l.printer == "eigen" {
        return own_printer(&l.own_print);
    }
    let d = print_data();
    d.anbieter.get(&l.printer).or_else(|| d.anbieter.get("kdp")).cloned().expect("kdp")
}

#[derive(Debug, Clone, Serialize)]
pub struct Rules {
    pub name: String,
    pub min: u32,
    pub max: u32,
    pub multiple: u32,
    pub ink: u32,
    pub bleed: f64,
    pub note: String,
}
pub fn rules(l: &Layout) -> Rules {
    let p = printer(l);
    let r = p.seiten.iter().find(|r| (r.einband.is_empty() || r.einband == l.binding) && (r.papier.is_empty() || r.papier == l.paper) && r.farbe.is_none_or(|f| f == l.color) && l.width >= r.breite_ab && l.height >= r.hoehe_ab).or(p.seiten.last()).cloned();
    let (min, max) = r.map(|r| (r.min, r.max)).unwrap_or((1, 100_000));
    Rules { name: p.name, min, max, multiple: p.teiler, ink: p.farbauftrag, bleed: p.beschnitt, note: p.hinweis }
}
/// Schreibrichtung von rechts nach links?
pub fn rtl(lang: &str) -> bool {
    matches!(lang.split('-').next().unwrap_or(""), "ar" | "he" | "fa" | "ur" | "yi" | "ps" | "ckb" | "sd" | "ug")
}
/// Mindestbundsteg in mm nach Seitenzahl.
pub fn min_gutter(l: &Layout, pages: u32) -> f64 {
    let p = printer(l);
    p.bund.iter().find(|b| pages <= b.0).or(p.bund.last()).map(|b| b.1).unwrap_or(13.0)
}
pub fn min_outer(l: &Layout) -> f64 {
    let p = printer(l);
    if l.bleed { p.rand_beschnitt } else { p.rand }
}
/// Rückenstärke in mm. `None`: ohne Dienstleister gibt es keine Vorgabe.
pub fn spine(l: &Layout, pages: u32) -> Option<f64> {
    let s = printer(l).ruecken?;
    Some(pages as f64 * if l.color { s.farbe } else if l.paper == "creme" { s.creme } else { s.weiss } + if l.binding == "hardcover" { s.hardcover } else { s.paperback })
}
pub fn spine_estimated(l: &Layout) -> bool {
    printer(l).ruecken.is_none_or(|s| s.geschaetzt)
}
