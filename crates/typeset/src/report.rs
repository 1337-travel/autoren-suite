//! Berichte als PDF: Fortschritt, Szenenanalyse, Figurenblätter, Schreibnachweis.
//! Die Oberfläche schickt einfache Bausteine, hier entsteht daraus eine gesetzte A4-Seite.
use crate::markup::q;
use crate::world::W;
use anyhow::{anyhow, Result};
use serde_json::Value;

fn txt(v: &Value) -> String {
    let s = v.as_str().map(String::from).unwrap_or_else(|| if v.is_null() { String::new() } else { v.to_string() });
    format!("#text({})", q(&s))
}
/// `{title, sub, lang, foot, blocks: [{h}|{p}|{note}|{facts: [[k, v]]}|{table: {head, rows, cols}}|{bars: [[name, wert, text]]}|{line: [werte], goal}|{break: true}]}`
pub fn report_source(d: &Value) -> String {
    let lang = d["lang"].as_str().unwrap_or("de").chars().take(2).filter(|c| c.is_ascii_lowercase()).collect::<String>();
    let mut o = format!(
        "#set document(title: {})\n#set page(paper: \"a4\", margin: (x: 22mm, top: 22mm, bottom: 20mm), footer: context [#set text(8.5pt, fill: luma(90)); {} #h(1fr) #counter(page).display()])\n#set text(font: \"Source Sans 3\", size: 10.5pt, lang: {}, fill: rgb(\"#151b2d\"))\n#set par(leading: .62em, spacing: .9em)\n#show heading: set text(font: \"Literata\", weight: 600)\n#show heading.where(level: 1): set text(21pt)\n#show heading.where(level: 2): it => block(above: 1.7em, below: .7em, text(13.5pt, it.body))\n#let tinte = rgb(\"#2b42ae\")\n",
        q(d["title"].as_str().unwrap_or("")),
        txt(&d["foot"]),
        q(if lang.len() == 2 { &lang } else { "de" })
    );
    o.push_str(&format!("= {}\n", txt(&d["title"])));
    if d["sub"].as_str().is_some_and(|s| !s.is_empty()) {
        o.push_str(&format!("#text(11.5pt, fill: luma(80), {})\n\n#v(3mm)\n", q(d["sub"].as_str().unwrap())));
    }
    for b in d["blocks"].as_array().into_iter().flatten() {
        if b["h"].is_string() {
            o.push_str(&format!("== {}\n", txt(&b["h"])));
        } else if b["p"].is_string() {
            for l in b["p"].as_str().unwrap().split('\n').filter(|l| !l.trim().is_empty()) {
                o.push_str(&format!("#par({})\n", q(l)));
            }
        } else if b["note"].is_string() {
            o.push_str(&format!("#par(text(9pt, fill: luma(90), {}))\n", q(b["note"].as_str().unwrap())));
        } else if let Some(f) = b["facts"].as_array() {
            o.push_str("#table(columns: (auto, 1fr), stroke: none, inset: (x: 0pt, y: 3pt), column-gutter: 14pt,");
            for r in f {
                o.push_str(&format!("[#text(fill: luma(85), {})], [{}],", q(r[0].as_str().unwrap_or("")), txt(&r[1])));
            }
            o.push_str(")\n");
        } else if let Some(rows) = b["table"]["rows"].as_array() {
            let head = b["table"]["head"].as_array().cloned().unwrap_or_default();
            let n = head.len().max(rows.first().and_then(|r| r.as_array()).map_or(1, |r| r.len())).max(1);
            let num: Vec<bool> = (0..n).map(|i| rows.iter().all(|r| r[i].is_number() || r[i].as_str().is_some_and(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit() || ".,%+−- \u{a0}".contains(c))))).collect();
            let cols: Vec<String> = (0..n).map(|i| b["table"]["cols"][i].as_f64().map(|x| format!("{x}fr")).unwrap_or_else(|| if num[i] { "auto".into() } else { "1fr".into() })).collect();
            o.push_str(&format!("#set text(9.5pt)\n#table(columns: ({},), align: ({},), stroke: none, inset: (x: 5pt, y: 4.5pt), table.header(", cols.join(","), num.iter().map(|x| if *x { "right" } else { "left" }).collect::<Vec<_>>().join(",")));
            for i in 0..n {
                o.push_str(&format!("[*{}*],", txt(head.get(i).unwrap_or(&Value::Null))));
            }
            o.push_str("table.hline(stroke: .8pt + tinte)),");
            for r in rows {
                for i in 0..n {
                    o.push_str(&format!("[{}],", txt(&r[i])));
                }
                o.push_str("table.hline(stroke: .3pt + luma(200)),");
            }
            o.push_str(")\n#set text(10.5pt)\n");
        } else if let Some(l) = b["bars"].as_array() {
            let max = l.iter().filter_map(|r| r[1].as_f64()).fold(0.0001, f64::max);
            o.push_str("#table(columns: (34%, 1fr, auto), stroke: none, inset: (x: 3pt, y: 3pt), align: horizon,");
            for r in l {
                let w = (r[1].as_f64().unwrap_or(0.0).max(0.0) / max * 100.0).clamp(0.0, 100.0);
                o.push_str(&format!("[{}], rect(width: {w:.2}%, height: 7pt, radius: 2pt, fill: tinte), [{}],", txt(&r[0]), txt(&r[2])));
            }
            o.push_str(")\n");
        } else if let Some(l) = b["line"].as_array() {
            let v: Vec<f64> = l.iter().map(|x| x.as_f64().unwrap_or(0.0)).collect();
            if v.len() > 1 {
                let goal = b["goal"].as_f64().unwrap_or(0.0);
                let max = v.iter().copied().fold(goal.max(1.0), f64::max);
                let (w, h) = (166.0, 48.0);
                let p = |i: usize, y: f64| format!("({:.2}mm, {:.2}mm)", i as f64 / (v.len() - 1) as f64 * w, h - y / max * h);
                let pts: Vec<String> = v.iter().enumerate().map(|(i, y)| p(i, *y)).collect();
                o.push_str(&format!("#block(width: {w}mm, height: {}mm, {{\n place(line(start: (0mm, {h}mm), end: ({w}mm, {h}mm), stroke: .5pt + luma(150)))\n", h + 2.0));
                if goal > 0.0 {
                    let y = h - goal / max * h;
                    o.push_str(&format!(" place(line(start: (0mm, {y:.2}mm), end: ({w}mm, {y:.2}mm), stroke: (paint: luma(120), thickness: .6pt, dash: \"dashed\")))\n"));
                }
                o.push_str(&format!(" place(polygon(fill: tinte.transparentize(86%), stroke: none, (0mm, {h}mm), {}, ({w}mm, {h}mm)))\n place(curve(stroke: 1.4pt + tinte, curve.move({}), {}))\n}})\n", pts.join(", "), pts[0], pts[1..].iter().map(|x| format!("curve.line({x})")).collect::<Vec<_>>().join(", ")));
            }
        } else if b["break"] == Value::Bool(true) {
            o.push_str("#pagebreak()\n");
        }
    }
    o
}
pub fn report(d: &Value) -> Result<Vec<u8>> {
    let doc = W::new(report_source(d), vec![])?.compile()?;
    typst_pdf::pdf(&doc, &typst_pdf::PdfOptions::default()).map_err(|e| anyhow!("PDF: {}", e.iter().map(|x| x.message.to_string()).collect::<Vec<_>>().join(", ")))
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn alle_bausteine() {
        let d = json!({"title": "Fortschritt „Suppe“ \"#x\"", "sub": "Stand $heute$", "lang": "de", "foot": "Autoren-Suite", "blocks": [
            {"h": "Zahlen"}, {"p": "Ein *Absatz*\nund #noch einer"}, {"facts": [["Wörter", "1.200"], ["Ziel", 90000]]},
            {"table": {"head": ["Kapitel", "Wörter"], "rows": [["Ankunft [1]", "1.240"], ["Haus", "2.910"]]}},
            {"bars": [["Ankunft", 12.0, "12 %"], ["Leer", 0, "0 %"]]}, {"line": [1, 5, 3, 9], "goal": 12}, {"line": [1]}, {"note": "klein"}, {"break": true}, {"p": "Ende"}]});
        let p = report(&d).unwrap();
        assert!(p.starts_with(b"%PDF"));
        assert_eq!(lopdf::Document::load_mem(&p).unwrap().get_pages().len(), 2);
    }
}
