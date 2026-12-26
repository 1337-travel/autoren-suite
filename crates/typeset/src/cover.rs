//! Umschlag (U4, Rücken, U1) und EAN-13-Barcode.
use crate::layout::{printer, rules, spine, spine_estimated, Layout};
use crate::markup::q;
use crate::pdf::{to_pdfx, Report};
use crate::world::W;
use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};

/// 95 Module: true = Strich.
pub fn ean13(code: &str) -> Result<(String, Vec<bool>)> {
    let d: Vec<u8> = code.chars().filter(|c| c.is_ascii_digit()).map(|c| c as u8 - b'0').collect();
    if d.len() != 12 && d.len() != 13 {
        bail!("Eine ISBN-13 hat 13 Ziffern.");
    }
    let sum: u32 = d[..12].iter().enumerate().map(|(i, x)| *x as u32 * if i % 2 == 0 { 1 } else { 3 }).sum();
    let c = ((10 - sum % 10) % 10) as u8;
    if d.len() == 13 && d[12] != c {
        bail!("Die Prüfziffer der ISBN stimmt nicht: {} statt {c}.", d[12]);
    }
    let mut d = d[..12].to_vec();
    d.push(c);
    const L: [&str; 10] = ["0001101", "0011001", "0010011", "0111101", "0100011", "0110001", "0101111", "0111011", "0110111", "0001011"];
    const P: [&str; 10] = ["LLLLLL", "LLGLGG", "LLGGLG", "LLGGGL", "LGLLGG", "LGGLLG", "LGGGLL", "LGLGLG", "LGLGGL", "LGGLGL"];
    let inv = |s: &str| s.chars().map(|c| if c == '0' { '1' } else { '0' }).collect::<String>();
    let mut s = String::from("101");
    for (i, p) in P[d[0] as usize].chars().enumerate() {
        let l = L[d[i + 1] as usize];
        s.push_str(&if p == 'L' { l.to_string() } else { inv(l).chars().rev().collect() });
    }
    s.push_str("01010");
    for x in &d[7..] {
        s.push_str(&inv(L[*x as usize]));
    }
    s.push_str("101");
    Ok((d.iter().map(|x| (x + b'0') as char).collect(), s.chars().map(|c| c == '1').collect()))
}
/// Fünfstelliges Zusatzfeld (Preis oder 90000).
pub fn ean5(code: &str) -> Result<Vec<bool>> {
    let d: Vec<usize> = code.chars().filter_map(|c| c.to_digit(10)).map(|x| x as usize).collect();
    if d.len() != 5 {
        bail!("Das Zusatzfeld hat fünf Ziffern.");
    }
    const L: [&str; 10] = ["0001101", "0011001", "0010011", "0111101", "0100011", "0110001", "0101111", "0111011", "0110111", "0001011"];
    const P: [&str; 10] = ["GGLLL", "GLGLL", "GLLGL", "GLLLG", "LGGLL", "LLGGL", "LLLGG", "LGLGL", "LGLLG", "LLGLG"];
    let c = (3 * (d[0] + d[2] + d[4]) + 9 * (d[1] + d[3])) % 10;
    let mut s = String::from("01011");
    for (i, p) in P[c].chars().enumerate() {
        if i > 0 {
            s.push_str("01");
        }
        let l = L[d[i]];
        s.push_str(&if p == 'L' { l.to_string() } else { l.chars().map(|c| if c == '0' { '1' } else { '0' }).rev().collect() });
    }
    Ok(s.chars().map(|c| c == '1').collect())
}
/// Typst-Quelltext des Barcodes: reines Schwarz auf Weiß, Breite 0,33 mm je Modul (100 %).
fn barcode_typ(isbn: &str, addon: &str, scale: f64) -> Result<(String, f64, f64)> {
    let (digits, m) = ean13(isbn)?;
    let x = 0.33 * scale;
    let h = 22.85 * scale;
    let mut s = String::new();
    let mut bar = |a: usize, n: usize, off: f64, top: f64, hh: f64| s.push_str(&format!("#place(top + left, dx: {}mm, dy: {}mm, rect(width: {}mm, height: {}mm, fill: k, stroke: none))\n", off + a as f64 * x, top, n as f64 * x, hh));
    let runs = |m: &[bool]| {
        let mut v = vec![];
        let mut i = 0;
        while i < m.len() {
            if m[i] {
                let a = i;
                while i < m.len() && m[i] {
                    i += 1;
                }
                v.push((a, i - a));
            } else {
                i += 1;
            }
        }
        v
    };
    let left = 11.0 * x + 2.0;
    let top = 5.0 * scale;
    for (a, n) in runs(&m) {
        let g = a < 3 || (45..50).contains(&a) || a >= 92;
        bar(a, n, left, top, if g { h + 1.65 * scale } else { h });
    }
    let mut w = left + 95.0 * x + 7.0 * x + 2.0;
    if !addon.is_empty() {
        let a5 = ean5(addon)?;
        let off = left + 95.0 * x + 9.0 * x;
        for (a, n) in runs(&a5) {
            bar(a, n, off, top + 3.0 * scale, h - 3.0 * scale);
        }
        s.push_str(&format!("#place(top + left, dx: {}mm, dy: {}mm, text(size: {}pt, fill: k, tracking: 0.12em, {}))\n", off + 1.0, top, 8.5 * scale, q(addon)));
        w = off + 47.0 * x + 5.0 * x + 2.0;
    }
    let y = top + h + 0.5 * scale;
    let sz = 9.0 * scale;
    s.push_str(&format!("#place(top + left, dx: {}mm, dy: {y}mm, text(size: {sz}pt, fill: k, {}))\n", left - 8.0 * x, q(&digits[..1])));
    for (i, part) in [(3.0, &digits[1..7]), (50.0, &digits[7..])] {
        s.push_str(&format!("#place(top + left, dx: {}mm, dy: {y}mm, box(width: {}mm, text(size: {sz}pt, fill: k, {{ let z = {}.clusters(); z.join(h(1fr)) }})))\n", left + (i + 0.8) * x, 40.4 * x, q(part)));
    }
    let hh = y + 4.0 * scale;
    let typed = isbn.trim().replace([' ', '–'], "-");
    let isbn_h = if typed.matches('-').count() == 4 { typed } else { hyphenate(&digits) };
    s.push_str(&format!("#place(top + left, dx: {left}mm, dy: {}mm, text(size: {}pt, fill: k, {}))\n", 1.3 * scale, 7.5 * scale, q(&format!("ISBN {isbn_h}"))));
    Ok((format!("#box(width: {w}mm, height: {hh}mm, fill: weiss)[#set text(font: \"Source Sans 3\")\n{s}]"), w, hh))
}
fn hyphenate(d: &str) -> String {
    // Ohne Verlagsnummernverzeichnis: nur Präfix und Gruppe sicher trennbar
    format!("{}-{}-{}-{}", &d[..3], &d[3..4], &d[4..12], &d[12..])
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Cover {
    pub title: String,
    pub subtitle: String,
    pub author: String,
    pub blurb: String,
    pub isbn: String,
    pub addon: String,
    pub spine_text: String,
    /// CMYK in Prozent
    pub background: [f64; 4],
    pub ink: [f64; 4],
    pub font: String,
    /// Bild (Medien-Kennung) für die Vorderseite oder den ganzen Umschlag
    pub image: String,
    pub image_wrap: bool,
    pub guides: bool,
    pub barcode: bool,
    pub title_size: f64,
    pub entwurf: Option<Entwurf>,
}
/// Frei gestaltete Vorderseite. Maße in Prozent der Vorderseite, Schriftgrößen in Punkt für 135 mm Breite.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Entwurf {
    pub motiv: String,
    pub saat: u64,
    /// Motiv über Rückseite, Rücken und Vorderseite
    pub ganz: bool,
    /// Hintergrund, Haupt-, Neben-, Akzent- und Schriftfarbe in CMYK
    pub farben: Vec<[f64; 4]>,
    pub zeilen: Vec<Zeile>,
    /// Bild nur in diesem Ausschnitt: x, y, Breite, Höhe
    pub bild: Option<[f64; 4]>,
    pub rund: bool,
    /// Bild abdunkeln, damit Schrift lesbar bleibt: oben, unten, beide, ganz
    pub schatten: String,
    /// Eigene Farbe für Rückseite und Rücken
    pub hinten: Option<usize>,
    pub hintenschrift: Option<usize>,
}
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Zeile {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub schrift: String,
    pub groesse: f64,
    pub fett: bool,
    pub kursiv: bool,
    pub gross: bool,
    pub sperr: f64,
    pub lage: String,
    pub hoehe: String,
    pub farbe: usize,
    pub flaeche: Option<usize>,
    pub dreh: f64,
    pub enge: f64,
}
/// Bricht um und verkleinert, bis Breite und Höhe passen. Kein Wort wird getrennt.
const PASST: &str = "#let passt(w, h, gr, txt, st) = context { let g = gr; let zu(g) = txt.split(regex(\"[ \\n]\")).map(x => measure(st(g, x)).width).fold(0pt, calc.max) > w or measure(st(g, txt), width: w).height > h; while g > 5pt and zu(g) { g = g * 0.95 }; st(g, txt) }\n";
fn farbe(c: [f64; 4]) -> String { format!("cmyk({}%, {}%, {}%, {}%)", c[0], c[1], c[2], c[3]) }
impl Entwurf {
    fn f(&self, i: usize) -> [f64; 4] { self.farben.get(i).copied().unwrap_or(if i == 0 { [0.0; 4] } else { [0.0, 0.0, 0.0, 100.0] }) }
    /// Motiv, auf `x, y, w, h` beschnitten. Die Mitte der Vorderseite liegt bei `cx`.
    fn motiv_typ(&self, x: f64, y: f64, w: f64, h: f64, cx: f64, fw: f64) -> String {
        if self.motiv.is_empty() { return String::new(); }
        format!("#place(top + left, dx: {x}mm, dy: {y}mm, box(width: {w}mm, height: {h}mm, clip: true)[\n{}])\n", crate::motiv::zeichnen(&self.motiv, self.saat, [self.f(0), self.f(1), self.f(2), self.f(3)], w, h, cx - x, fw))
    }
    fn zeilen_typ(&self, x: f64, y: f64, fw: f64, fh: f64) -> String {
        let mut s = String::new();
        for z in self.zeilen.iter().filter(|z| !z.text.trim().is_empty()) {
            let t = if z.gross { z.text.to_uppercase().replace("ẞ", "SS") } else { z.text.clone() };
            let (w, h) = (fw * z.w / 100.0, fh * z.h / 100.0);
            let r = if z.flaeche.is_some() { 2.5 } else { 0.0 };
            let lage = match z.lage.as_str() { "links" => "left", "rechts" => "right", _ => "center" };
            let hoehe = match z.hoehe.as_str() { "oben" => "top", "unten" => "bottom", _ => "horizon" };
            s.push_str(&format!(
                "#place(top + left, dx: {}mm, dy: {}mm, rotate({}deg, box(width: {w}mm, height: {h}mm{}, align({lage} + {hoehe}, passt({}mm, {}mm, {}pt, {}, (g, x) => {{ set par(leading: {}em, justify: false); set align({lage}); text(font: ({}, \"EB Garamond\", \"Source Sans 3\"), size: g, weight: {}, style: \"{}\", tracking: {}em, fill: {}, hyphenate: false, x) }})))))\n",
                x + fw * z.x / 100.0, y + fh * z.y / 100.0, z.dreh, z.flaeche.map(|f| format!(", fill: {}, inset: 2.5mm", farbe(self.f(f)))).unwrap_or_default(), w - 2.0 * r, h - 2.0 * r, z.groesse.clamp(5.0, 200.0) * fw / 135.0, q(&t),
                if z.enge > 0.0 { z.enge } else { 0.42 }, q(&z.schrift), if z.fett { "700" } else { "400" }, if z.kursiv { "italic" } else { "normal" }, z.sperr, farbe(self.f(z.farbe))
            ));
        }
        s
    }
}
/// Nur die Vorderseite, ohne Beschnitt: für Entwürfe, das kleine Shop-Bild und das E-Book.
pub fn front(c: &Cover, l: &Layout, image: Option<&[u8]>, own: &[(String, String, bool, Vec<u8>)]) -> Result<(String, f64, f64)> {
    let (fw, fh) = (l.width, l.height);
    let e = c.entwurf.clone().unwrap_or_default();
    let mut files = vec![];
    let mut s = format!("#set page(width: {fw}mm, height: {fh}mm, margin: 0mm, fill: {})\n{PASST}", farbe(if c.entwurf.is_some() { e.f(0) } else { c.background }));
    if let Some(i) = image {
        files.push(("bild.png".to_string(), flach(&image::load_from_memory(i)?, &e.schatten)?));
        s.push_str(&bild_typ(&e, 0.0, 0.0, fw, fh, 0.0));
    }
    if c.entwurf.is_some() { s.push_str(&e.motiv_typ(0.0, 0.0, fw, fh, fw / 2.0, fw)); s.push_str(&e.zeilen_typ(0.0, 0.0, fw, fh)); } else { s.push_str(&schlicht(c, l, 0.0, 0.0, fw, fh)); }
    let d = W::with_fonts(s, files, own)?.compile()?;
    Ok((crate::pdf::svg_of(&d).ok_or_else(|| anyhow!("Umschlag ist leer"))?, fw, fh))
}
/// Bild auf der Vorderseite: ganz oder in seinem Ausschnitt. `r`: Beschnitt rechts, oben und unten.
fn bild_typ(e: &Entwurf, x: f64, y: f64, fw: f64, fh: f64, r: f64) -> String {
    match e.bild {
        Some(b) => { let (w, h) = (fw * b[2] / 100.0, fh * b[3] / 100.0); format!("#place(top + left, dx: {}mm, dy: {}mm, box(width: {w}mm, height: {h}mm, clip: true{}, image(\"bild.png\", width: {w}mm, height: {h}mm, fit: \"cover\")))\n", x + fw * b[0] / 100.0, y + fh * b[1] / 100.0, if e.rund { ", radius: 50%" } else { "" }) }
        None => format!("#place(top + left, dx: {x}mm, dy: {}mm, image(\"bild.png\", width: {}mm, height: {}mm, fit: \"cover\"))\n", y - r, fw + r, fh + 2.0 * r),
    }
}
/// Durchsicht entfernen und auf Wunsch abdunkeln.
fn flach(i: &image::DynamicImage, schatten: &str) -> Result<Vec<u8>> {
    let rgba = i.to_rgba8();
    let h = rgba.height() as f64;
    let mut o = image::RgbImage::new(rgba.width(), rgba.height());
    for (x, y, p) in rgba.enumerate_pixels() {
        let t = y as f64 / h;
        let k = match schatten { "oben" => 1.0 - 0.72 * (1.0 - t / 0.5).max(0.0), "unten" => 1.0 - 0.72 * ((t - 0.5) / 0.5).max(0.0), "beide" => 1.0 - 0.72 * ((t - 0.5).abs() / 0.5 - 0.15).max(0.0) / 0.85, "ganz" => 0.55, _ => 1.0 };
        o.put_pixel(x, y, image::Rgb(std::array::from_fn(|n| (((p[n] as u32 * p[3] as u32 + 255 * (255 - p[3] as u32)) / 255) as f64 * k) as u8)));
    }
    let mut b = std::io::Cursor::new(vec![]);
    image::DynamicImage::ImageRgb8(o).write_to(&mut b, image::ImageFormat::Png)?;
    Ok(b.into_inner())
}
fn schlicht(c: &Cover, l: &Layout, fx: f64, fy: f64, fw: f64, fh: f64) -> String {
    let safe = 12.0;
    let ts = if c.title_size > 0.0 { c.title_size } else { (l.width / 4.6).clamp(18.0, 46.0) };
    let font = if c.font.is_empty() { "Cormorant Garamond" } else { &c.font };
    format!(
        "#[#set text(font: ({}, \"EB Garamond\", \"Source Sans 3\"), fill: {})\n#set par(justify: false, leading: 0.5em)\n#place(top + left, dx: {}mm, dy: {}mm, block(width: {}mm, height: {}mm)[#set align(center)\n#v(1fr)\n#text(size: {}pt, tracking: 0.04em, {})\n#v(1.2fr)\n#text(size: {ts}pt, weight: \"semibold\", {})\n#if {} != \"\" [#v(4mm)#text(size: {}pt, style: \"italic\", {})]\n#v(4fr)])]\n",
        q(font), farbe(c.ink), fx + safe, fy + safe, fw - 2.0 * safe, fh - 2.0 * safe, ts * 0.5, q(&c.author), q(&c.title), q(&c.subtitle), ts * 0.42, q(&c.subtitle)
    )
}

pub struct CoverOut {
    pub pdf: Vec<u8>,
    pub svg: String,
    pub report: Report,
    pub spine: f64,
    pub width: f64,
    pub height: f64,
}

pub fn cover(c: &Cover, l: &Layout, pages: u32, image: Option<Vec<u8>>, x3: bool, own: &[(String, String, bool, Vec<u8>)]) -> Result<CoverOut> {
    let ru = rules(l);
    let mut rep = Report::default();
    let hc = l.binding == "hardcover";
    let sp = spine(l, pages).unwrap_or(pages as f64 * 0.0572);
    // Hardcover: Decke größer als der Block, dazu Einschlag
    let pr = printer(l);
    let (bw, bh, wrap) = if hc { (pr.decke.breiter, pr.decke.hoeher, pr.decke.einschlag) } else { (0.0, 0.0, ru.bleed) };
    let (fw, fh) = (l.width + bw, l.height + bh);
    let w = fw * 2.0 + sp + wrap * 2.0;
    let h = fh + wrap * 2.0;
    let col = farbe;
    let ent = c.entwurf.as_ref();
    let grund = ent.map_or(c.background, |e| e.f(0));
    let tinte = ent.map_or(c.ink, |e| e.f(e.hintenschrift.unwrap_or(4)));
    let font = if c.font.is_empty() { "Cormorant Garamond" } else { &c.font };
    let mut files = vec![];
    let mut s = format!(
        "#let k = cmyk(0%, 0%, 0%, 100%)\n#let weiss = cmyk(0%, 0%, 0%, 0%)\n#set document(title: {}, author: {})\n#set page(width: {w}mm, height: {h}mm, margin: 0mm, fill: {})\n#set text(font: ({}, \"EB Garamond\", \"Source Sans 3\"), fill: {}, size: 11pt, lang: \"de\")\n#set par(justify: false, leading: 0.5em)\n{PASST}",
        q(&c.title), q(&c.author), col(grund), q(font), col(tinte)
    );
    if let Some(img) = image {
        let i = image::load_from_memory(&img)?;
        let iw = if c.image_wrap { w } else { fw + wrap };
        let dpi = i.width() as f64 / (iw / 25.4);
        if dpi < 200.0 {
            rep.checks.push(("fehler".into(), format!("Das Umschlagbild hat nur {dpi:.0} dpi. Nötig sind 300 dpi.")));
        } else if dpi < 295.0 {
            rep.checks.push(("warnung".into(), format!("Das Umschlagbild hat {dpi:.0} dpi. Empfohlen sind 300 dpi.")));
        }
        files.push(("bild.png".to_string(), flach(&i, ent.map_or("", |e| &e.schatten))?));
        let fx = wrap + fw + sp;
        s.push_str(&match ent {
            Some(e) if !c.image_wrap => bild_typ(e, fx, wrap, fw, fh, wrap),
            _ => { let x = if c.image_wrap { 0.0 } else { fx }; format!("#place(top + left, dx: {x}mm, dy: 0mm, image(\"bild.png\", width: {iw}mm, height: {h}mm, fit: \"cover\"))\n") }
        });
    }
    // Vorderseite
    let safe = 12.0;
    let fx = wrap + fw + sp;
    if let Some(e) = ent {
        if e.ganz { s.push_str(&e.motiv_typ(0.0, 0.0, w, h, fx + fw / 2.0, fw)); }
        if let Some(b) = e.hinten { s.push_str(&format!("#place(top + left, rect(width: {}mm, height: {h}mm, fill: {}))\n", wrap + fw + sp, col(e.f(b)))); }
        if !e.ganz { s.push_str(&e.motiv_typ(fx, 0.0, fw + wrap, h, fx + fw / 2.0, fw)); }
        s.push_str(&e.zeilen_typ(fx, wrap, fw, fh));
        for f in &e.farben { let t: f64 = f.iter().sum(); if t > ru.ink as f64 { rep.checks.push(("fehler".into(), format!("Eine Farbe des Umschlags hat {t:.0} % Farbauftrag, erlaubt sind {} %.", ru.ink))); } }
    } else {
        s.push_str(&schlicht(c, l, fx, wrap, fw, fh));
    }
    // Rücken: erst ab ausreichender Breite
    let min_pages = pr.ruecktext_ab;
    if pages >= min_pages && sp >= 5.0 {
        let t = if c.spine_text.is_empty() { format!("{}   ·   {}", c.author, c.title) } else { c.spine_text.clone() };
        let fs = ((sp - 3.2) / 0.3528 * 0.62).clamp(6.0, 20.0);
        s.push_str(&format!(
            "#place(top + left, dx: {}mm, dy: {}mm, box(width: {sp}mm, height: {}mm, align(center + horizon, rotate({}deg, reflow: true, box(text(size: {fs}pt, {})))) ))\n",
            wrap + fw, wrap, fh, if l.printer == "ingram" || l.printer == "kdp" && c.spine_text.starts_with('>') { 90 } else { -90 }, q(t.trim_start_matches('>'))
        ));
    } else {
        rep.checks.push(("warnung".into(), format!("Kein Rückentext: {pages} Seiten ergeben nur {sp:.1} mm Rücken (Text ab {min_pages} Seiten).")));
    }
    // Rückseite
    if ent.is_some_and(|e| e.ganz && e.hinten.is_none() && !e.motiv.is_empty()) && !c.blurb.is_empty() {
        s.push_str(&format!("#place(top + left, dx: {}mm, dy: {}mm, rect(width: {}mm, height: {}mm, fill: {}))\n", wrap + safe - 2.0, wrap + safe, fw - 2.0 * safe + 4.0, fh - 2.0 * safe - 34.0, col(grund)));
    }
    let ps: Vec<String> = c.blurb.split("\n\n").map(|p| format!("#{}", q(&p.replace('\n', " ")))).collect();
    s.push_str(&format!("#place(top + left, dx: {}mm, dy: {}mm, block(width: {}mm, height: {}mm)[#set par(leading: 0.62em, spacing: 1em)\n#text(size: 11.5pt)[{}]])\n", wrap + safe + 3.0, wrap + safe + 6.0, fw - 2.0 * safe - 6.0, fh - 2.0 * safe - 45.0, ps.join("\n\n")));
    if c.barcode && !c.isbn.is_empty() {
        let (b, bw2, bh2) = barcode_typ(&c.isbn, &c.addon, 1.0)?;
        s.push_str(&format!("#place(top + left, dx: {}mm, dy: {}mm)[{b}]\n", wrap + fw - safe - bw2, wrap + fh - safe - bh2));
        rep.checks.push(("ok".into(), format!("Barcode {bw2:.0} × {bh2:.0} mm, reines Schwarz auf Weiß.")));
    }
    let mut show = s.clone();
    {
        let line = |x: f64, y: f64, dx: f64, dy: f64, c: &str| format!("#place(top + left, dx: {x}mm, dy: {y}mm, line(end: ({dx}mm, {dy}mm), stroke: (paint: {c}, thickness: 0.35pt, dash: \"dashed\")))\n");
        let (cut, fold) = ("cmyk(0%,100%,0%,0%)", "cmyk(100%,0%,0%,0%)");
        for x in [wrap, w - wrap] {
            show.push_str(&line(x, 0.0, 0.0, h, cut));
        }
        for y in [wrap, h - wrap] {
            show.push_str(&line(0.0, y, w, 0.0, cut));
        }
        for x in [wrap + fw, wrap + fw + sp] {
            show.push_str(&line(x, 0.0, 0.0, h, fold));
        }
    }
    let shown = W::with_fonts(show, files.clone(), own)?.compile()?;
    let svg = crate::pdf::svg_of(&shown).ok_or_else(|| anyhow!("Umschlag ist leer"))?;
    let doc = W::with_fonts(s, files, own)?.compile()?;
    let st = typst_pdf::PdfStandards::new(&[typst_pdf::PdfStandard::V_1_4]).map_err(|e| anyhow!("{}", e.message()))?;
    let raw = typst_pdf::pdf(&doc, &typst_pdf::PdfOptions { standards: st, tagged: false, ..Default::default() }).map_err(|e| anyhow!("PDF: {}", e.iter().map(|x| x.message.to_string()).collect::<Vec<_>>().join("; ")))?;
    let mm = 72.0 / 25.4;
    let total: f64 = c.background.iter().sum();
    if ent.is_none() && total > ru.ink as f64 {
        rep.checks.push(("fehler".into(), format!("Die Hintergrundfarbe hat {total:.0} % Farbauftrag, erlaubt sind {} %.", ru.ink)));
    }
    let pdf = to_pdfx(&raw, &c.title, x3, ru.ink, l.icc_data.as_deref(), Some(((w - 2.0 * wrap) * mm, (h - 2.0 * wrap) * mm, wrap * mm)), l.marks, &mut rep)?;
    rep.pages = pages;
    rep.spine = Some(sp);
    rep.spine_estimated = spine_estimated(l);
    rep.cover_width = Some(w);
    rep.cover_height = Some(h);
    Ok(CoverOut { pdf, svg, report: rep, spine: sp, width: w, height: h })
}
