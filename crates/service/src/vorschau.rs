//! Vorschau: Gestaltungen mit eigenem Text und das E-Book, wie es ein Gerät zeigt.
use crate::{App, A};
use anyhow::{anyhow, bail, Context, Result};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde_json::{json, Value};
use std::io::Read;
use suite_core::{book::Book, doc::Node};
use suite_typeset::pdf;

const PROBE: [&str; 6] = [
    "Der Bus hielt an der letzten Haltestelle, und sie war die Einzige, die ausstieg. Der Fahrer sah ihr im Spiegel nach, als wollte er fragen, ob sie sich nicht verfahren habe.",
    "„Sie wollen zum Haus am Fluss?“, fragte jemand hinter ihr. Der Mann trug Gummistiefel und eine Jacke, die ihm zu groß war. Er hatte einen Eimer bei sich, in dem etwas lebte.",
    "Sie nickte. Der Weg führte zwischen zwei Mauern hindurch, dann über eine Brücke, deren Geländer jemand mit Draht geflickt hatte. Unter ihr zog das Wasser schnell und dunkel vorbei.",
    "Das Haus sah aus, als hätte es auf niemanden mehr gewartet. An der Tür hing ein Zettel, vom Regen gewellt, auf dem nur noch das Datum zu lesen war.",
    "Sie drehte den Schlüssel, und das Schloss gab sofort nach. Drinnen roch es nach kaltem Rauch und nach Äpfeln, die jemand vor langer Zeit auf den Schrank gelegt und vergessen hatte.",
    "Auf dem Tisch stand eine Tasse. Sie war noch warm.",
];
impl App {
    /// Anfang des ersten Kapitels mit genug Text, sonst ein Beispiel.
    fn sample(&self, a: &A) -> Result<Book> {
        let (id, title) = self.with(|p| {
            let l = p.manuscript(true)?;
            let mut hit = None;
            let mut cur: Option<(String, String)> = None;
            for (_, m) in l {
                let g = |k: &str| m.get(k).and_then(Value::as_str).unwrap_or("").to_string();
                match g("kind").as_str() {
                    "chapter" => cur = Some((g("id"), g("title"))),
                    "scene" if m.get("words").and_then(Value::as_i64).unwrap_or(0) > 60 && cur.is_some() => {
                        hit = cur.clone();
                        break;
                    }
                    _ => {}
                }
            }
            Ok(hit.unwrap_or_default())
        })?;
        let ids = [id.clone()];
        let mut b = if id.is_empty() { self.with(|p| Book::compile(p, None, true)).unwrap_or_default() } else { self.with(|p| Book::compile(p, Some(&ids), true))? };
        if b.title.is_empty() {
            b.title = "Dein Buch".into();
        }
        // Rund zwei Seiten genügen
        let mut left = 900i64;
        for u in &mut b.units {
            let mut keep = vec![];
            for n in std::mem::take(&mut u.node.content) {
                if left <= 0 {
                    break;
                }
                left -= Node::doc(vec![n.clone()]).textblocks().iter().map(|x| x.plain_all().split_whitespace().count() as i64).sum::<i64>().max(8);
                keep.push(n);
            }
            u.node.content = keep;
        }
        b.units.retain(|u| u.kind == "chapter" || !u.node.content.is_empty());
        if left > 750 {
            let ps: Vec<Value> = PROBE.iter().cycle().take(18).map(|t| json!({"type": "paragraph", "content": [{"type": "text", "text": t}]})).collect();
            let mk = |kind: &str, t: &str, doc: Value| -> Result<suite_core::book::Unit> {
                Ok(suite_core::book::Unit { id: format!("probe-{kind}"), kind: kind.into(), title: t.into(), synopsis: String::new(), depth: usize::from(kind == "scene"), number: usize::from(kind == "chapter"), node: serde_json::from_value(doc)?, meta: Default::default() })
            };
            b.units = vec![mk("chapter", if title.is_empty() { "Die letzte Haltestelle" } else { &title }, json!({"type": "doc", "content": []}))?, mk("scene", "", json!({"type": "doc", "content": ps}))?];
        }
        let _ = a;
        Ok(b)
    }
    pub(crate) fn preview(&self, cmd: &str, a: &A) -> Result<Value> {
        match cmd {
            // Kapitelanfang und nächste Seite in einer Gestaltung
            "layout" => {
                let mut l = self.layout_of(a)?;
                (l.title_page, l.copyright_page, l.toc, l.index, l.figures_list) = (false, false, false, false, false);
                l.dedication = String::new();
                l.bands = vec![];
                l.chapter_start = "neue".into();
                let b = self.sample(a)?;
                let s = pdf::typeset(&b, &l, false)?;
                let v: Vec<String> = (0..s.pages().min(6)).filter_map(|i| pdf::svg_page(&s, i)).filter(|x| x.len() > 900).take(2).collect();
                Ok(json!({"pages": v, "width": l.width, "height": l.height}))
            }
            // Schriftprobe als Bild, damit die Oberfläche die Schriften nicht selbst braucht
            "font" => {
                let f = a.s("family")?;
                let q = suite_typeset::markup::q;
                let mut own: Vec<_> = self.sample(a).map(|b| b.fonts).unwrap_or_default();
                own.extend(self.schrift_familie(f));
                let src = format!("#set page(width: 150mm, height: auto, margin: 2mm, fill: none)\n#set text(font: {}, size: 15pt, lang: \"de\")\n#text(23pt, {})\n\n#par(leading: .6em, text({}))", q(f), q(f), q(a.so("text").unwrap_or("Der Bus hielt an der letzten Haltestelle, und sie war die Einzige, die ausstieg.")));
                let d = suite_typeset::world::W::with_fonts(src, vec![], &own)?.compile()?;
                Ok(json!({"svg": pdf::svg_of(&d)}))
            }
            "themes" => Ok(json!(suite_epub::themes::THEMES.iter().map(|t| t.0).collect::<Vec<_>>())),
            // Leseproben aller E-Book-Gestaltungen als fertige Seiten
            "theme" => {
                let b = self.sample(a)?;
                let mut o: suite_epub::Opts = serde_json::from_value(a.v("opts").clone()).unwrap_or_default();
                o.cover = String::new();
                o.toc_page = false;
                o.identifier = "probe".into();
                let (d, _) = suite_epub::build(&b, &o)?;
                let l = list(&d)?;
                let i = l.iter().position(|x| x["kind"] == "kapitel").unwrap_or(0);
                Ok(json!({"html": page(&d, l[i]["href"].as_str().unwrap_or(""))?}))
            }
            // Inhalt des zuletzt gebauten E-Books
            "spine" => list(&self.ebook.lock().unwrap_or_else(|e| e.into_inner())).map(|v| json!(v)),
            "page" => page(&self.ebook.lock().unwrap_or_else(|e| e.into_inner()), a.s("href")?).map(|h| json!(h)),
            _ => bail!("Unbekannter Befehl: preview.{cmd}"),
        }
    }
}
fn read(z: &mut zip::ZipArchive<std::io::Cursor<&[u8]>>, n: &str) -> Result<Vec<u8>> {
    let mut v = vec![];
    z.by_name(n).with_context(|| format!("Fehlt im E-Book: {n}"))?.take(60_000_000).read_to_end(&mut v)?;
    Ok(v)
}
fn open(d: &[u8]) -> Result<zip::ZipArchive<std::io::Cursor<&[u8]>>> {
    if d.is_empty() {
        bail!("Es gibt noch keine Vorschau.");
    }
    Ok(zip::ZipArchive::new(std::io::Cursor::new(d))?)
}
fn between<'a>(s: &'a str, a: &str, b: &str) -> Option<&'a str> {
    let i = s.find(a)? + a.len();
    s[i..].find(b).map(|j| &s[i..i + j])
}
/// Seiten in Lesereihenfolge
fn list(d: &[u8]) -> Result<Vec<Value>> {
    let mut z = open(d)?;
    let opf = String::from_utf8_lossy(&read(&mut z, "OEBPS/inhalt.opf")?).to_string();
    let mut href = std::collections::HashMap::new();
    for it in opf.split("<item ").skip(1) {
        if let (Some(i), Some(h)) = (between(it, "id=\"", "\""), between(it, "href=\"", "\"")) {
            href.insert(i.to_string(), h.to_string());
        }
    }
    let mut o = vec![];
    for it in opf.split("<itemref ").skip(1) {
        let Some(h) = between(it, "idref=\"", "\"").and_then(|i| href.get(i)) else { continue };
        let x = String::from_utf8_lossy(&read(&mut z, &format!("OEBPS/{h}"))?).to_string();
        let title = between(&x, "<title>", "</title>").unwrap_or("").replace("&amp;", "&").replace("&lt;", "<").replace("&quot;", "\"").replace("&#39;", "'");
        o.push(json!({"href": h, "title": title, "kind": if h.starts_with("kap") || h.starts_with("k0") || x.contains("epub:type=\"chapter\"") { "kapitel" } else { "" }}));
    }
    Ok(o)
}
/// Eine Seite des E-Books mit eingesetztem Stil und Bildern, ohne Verweise nach außen.
fn page(d: &[u8], href: &str) -> Result<String> {
    if href.contains("..") || href.contains('\\') || href.starts_with('/') {
        bail!("Ungültige Seite.");
    }
    let mut z = open(d)?;
    let mut h = String::from_utf8_lossy(&read(&mut z, &format!("OEBPS/{href}"))?).to_string();
    let data = |z: &mut zip::ZipArchive<std::io::Cursor<&[u8]>>, n: &str| -> Option<String> {
        let mime = match n.rsplit('.').next().unwrap_or("") { "png" => "image/png", "jpg" | "jpeg" => "image/jpeg", "gif" => "image/gif", "webp" => "image/webp", "svg" => "image/svg+xml", "ttf" => "font/ttf", _ => return None };
        Some(format!("data:{mime};base64,{}", B64.encode(read(z, &format!("OEBPS/{n}")).ok()?)))
    };
    // Bilder
    let mut from = 0;
    while let Some(i) = h[from..].find("src=\"").map(|i| from + i + 5) {
        let j = h[i..].find('"').map(|j| i + j).ok_or_else(|| anyhow!("Seite unvollständig"))?;
        let n = h[i..j].to_string();
        let u = data(&mut z, &n).unwrap_or_default();
        h.replace_range(i..j, &u);
        from = i + u.len();
    }
    let mut css = String::new();
    for n in ["stil.css", "fest.css"] {
        if h.contains(&format!("href=\"{n}\"")) {
            css.push_str(&String::from_utf8_lossy(&read(&mut z, &format!("OEBPS/{n}"))?));
        }
    }
    let mut from = 0;
    while let Some(i) = css[from..].find("url(schrift/").map(|i| from + i + 4) {
        let j = css[i..].find(')').map(|j| i + j).ok_or_else(|| anyhow!("Stil unvollständig"))?;
        let n = css[i..j].to_string();
        let u = data(&mut z, &n).unwrap_or_default();
        css.replace_range(i..j, &u);
        from = i + u.len();
    }
    let css = css.replace("</", "<\\/");
    // Stilverweise raus, Stil hinein
    while let Some(i) = h.find("<link ") {
        let j = h[i..].find('>').map(|j| i + j + 1).unwrap_or(h.len());
        h.replace_range(i..j, "");
    }
    Ok(h.replacen("</head>", &format!("<style>{css}</style></head>"), 1))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gestaltungen_und_ebook() {
        let t = tempfile::tempdir().unwrap();
        let app = App::new(&t.path().join("cfg"));
        app.call("project.create", &json!({"title": "Suppe", "parent": t.path(), "archetype": "roman", "lang": "de", "template": []})).unwrap();
        // Leeres Buch: Beispieltext
        let tpl = app.call("layout.templates", &json!({})).unwrap();
        for x in tpl["templates"].as_array().unwrap().iter().filter(|x| x["layout"]["template"] != "drehbuch") {
            let r = app.call("preview.layout", &json!({"layout": x["layout"]})).unwrap();
            assert_eq!(r["pages"].as_array().unwrap().len(), 2, "{}", x["id"]);
        }
        for n in app.call("preview.themes", &json!({})).unwrap().as_array().unwrap() {
            let h = app.call("preview.theme", &json!({"opts": {"theme": n}})).unwrap()["html"].as_str().unwrap().to_string();
            assert!(h.contains("<style>") && h.contains("letzten Haltestelle") && !h.contains("<link"), "{n}");
        }
        let m = app.call("project.state", &json!({})).unwrap()["binder"].as_array().unwrap().iter().find(|n| n["kind"] == "manuscript").unwrap()["id"].clone();
        let ch = app.call("node.create", &json!({"kind": "chapter", "title": "Ankunft", "parent": m})).unwrap();
        let sc = app.call("node.create", &json!({"kind": "scene", "title": "Eins", "parent": ch})).unwrap();
        app.call("scene.set", &json!({"id": sc, "label": "x", "doc": {"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "Mein eigener Text."}]}]}})).unwrap();
        app.call("export.epub", &json!({"opts": {}, "keep": true})).unwrap();
        let s = app.call("preview.spine", &json!({})).unwrap();
        let k = s.as_array().unwrap().iter().find(|x| x["title"].as_str().unwrap().contains("Ankunft")).unwrap_or_else(|| panic!("{s}"));
        assert!(app.call("preview.page", &json!({"href": k["href"]})).unwrap().as_str().unwrap().contains("Mein eigener"));
        assert!(app.call("preview.page", &json!({"href": "../x"})).is_err());
    }
}
