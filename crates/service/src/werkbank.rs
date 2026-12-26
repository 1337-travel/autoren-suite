//! Werkbank beim Schreiben: was in einer Szene steckt, offene Stellen, Widersprüche, Stände mischen, Gegenteile und Wortzählung.
use crate::{App, A};
use anyhow::{bail, Context, Result};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::OnceLock;
use suite_core::{codex::Matcher, diff, Node, Project};
use suite_style::{profil, sentences, sprache};

fn re(c: &'static OnceLock<Regex>, s: &str) -> &'static Regex { c.get_or_init(|| Regex::new(s).unwrap()) }
macro_rules! muster { ($s:expr) => {{ static R: OnceLock<Regex> = OnceLock::new(); re(&R, $s) }}; }
fn u16s(t: &str, byte: usize) -> usize { t[..byte].encode_utf16().count() }

struct Sz { id: String, titel: String, date: String, time: String, place: String, pov: String, t: Vec<String> }
fn szenen(p: &mut Project) -> Result<Vec<Sz>> {
    let mut o = vec![];
    for (_, s) in p.manuscript(false)? {
        let g = |k: &str| s.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        if g("kind") != "scene" { continue; }
        let t = p.scene_node(&g("id"))?.textblocks().iter().map(|b| b.plain_masked()).collect();
        o.push(Sz { id: g("id"), titel: g("title"), date: g("date"), time: g("time"), place: g("place"), pov: g("pov"), t });
    }
    Ok(o)
}
/// Eine Fundstelle: Szene, Absatz, Bereich in UTF-16 und der Satz darum.
fn stelle(s: &Sz, b: usize, satz: (usize, usize), a: usize, e: usize) -> Value {
    let t = &s.t[b];
    json!({"scene": s.id, "titel": s.titel, "block": b, "from": u16s(t, a), "to": u16s(t, e), "satz": t[satz.0..satz.1].trim(), "wort": &t[a..e]})
}
const FARBEN: [(&str, &str); 22] = [
    ("blau", "blau"), ("grün", "grün"), ("braun", "braun"), ("grau", "grau"), ("schwarz", "schwarz"), ("bernstein", "braun"), ("haselnuss", "braun"), ("blond", "blond"), ("rot", "rot"), ("weiß", "weiß"), ("brünett", "braun"),
    ("blue", "blau"), ("green", "grün"), ("brown", "braun"), ("hazel", "braun"), ("amber", "braun"), ("grey", "grau"), ("gray", "grau"), ("black", "schwarz"), ("red", "rot"), ("auburn", "rot"), ("white", "weiß"),
];
fn farben(w: &str) -> HashSet<&'static str> { let w = w.to_lowercase(); FARBEN.iter().filter(|f| w.contains(f.0) && !(f.0 == "rot" && w.contains("brot"))).map(|f| f.1).collect() }
/// (Körperteil, Farbwort, Anfang, Ende) je Fund in einem Satz.
fn aussehen(s: &str) -> Vec<(&'static str, String, usize, usize)> {
    const F: &str = r"(?i:\p{L}*(?:blau|grün|braun|grau|schwarz|blond|weiß|rot|brünett)(?:e[nmrs]?|en)?|bernsteinfarben\p{L}*|haselnuss\p{L}*|blue|green|brown|hazel|amber|gr[ea]y|black|red|auburn|blonde?|white)";
    let mut o = vec![];
    let vor = muster!(&format!(r"\b({F})(?:,? (?:und|and) {F})?,? (?:\p{{L}}+ )?(Augen|Haare?n?|Locken|Zopf|Mähne|eyes?|hair|curls)\b"));
    let nach = muster!(&format!(r"\b(Augen|Haare?n?|Locken|eyes|hair) (?:waren|war|sind|ist|was|were|is|are) (?:\p{{L}}+ ){{0,2}}?({F})\b"));
    let teil = |w: &str| if w.starts_with("Aug") || w.starts_with("eye") { "augen" } else { "haare" };
    for c in vor.captures_iter(s) { let (f, t) = (c.get(1).unwrap(), c.get(2).unwrap()); o.push((teil(t.as_str()), f.as_str().to_string(), f.start(), t.end())); }
    for c in nach.captures_iter(s) { let (t, f) = (c.get(1).unwrap(), c.get(2).unwrap()); o.push((teil(t.as_str()), f.as_str().to_string(), t.start(), f.end())); }
    // „rote Augen“ sind verweint, nicht die Farbe
    o.retain(|x| !(x.0 == "augen" && farben(&x.1).iter().all(|f| ["rot", "weiß", "blond"].contains(f))));
    o
}
fn zahl(w: &str) -> Option<i64> {
    if let Ok(n) = w.parse::<i64>() { return (1..120).contains(&n).then_some(n); }
    let w = w.to_lowercase();
    const E: [&str; 20] = ["null", "ein", "zwei", "drei", "vier", "fünf", "sechs", "sieben", "acht", "neun", "zehn", "elf", "zwölf", "dreizehn", "vierzehn", "fünfzehn", "sechzehn", "siebzehn", "achtzehn", "neunzehn"];
    const Z: [&str; 8] = ["zwanzig", "dreißig", "vierzig", "fünfzig", "sechzig", "siebzig", "achtzig", "neunzig"];
    const EE: [&str; 20] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen"];
    const ZE: [&str; 8] = ["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
    if w == "sieben" { return Some(7); }
    for l in [&E, &EE] { if let Some(i) = l.iter().position(|x| *x == w) { return (i > 0).then_some(i as i64); } }
    for (i, z) in Z.iter().enumerate() { if let Some(r) = w.strip_suffix(z) { let e = if r.is_empty() { 0 } else { E.iter().position(|x| Some(*x) == r.strip_suffix("und"))? as i64 }; return Some((i as i64 + 2) * 10 + e); } }
    for (i, z) in ZE.iter().enumerate() { if let Some(r) = w.strip_prefix(z) { let r = r.trim_start_matches('-'); let e = if r.is_empty() { 0 } else { EE.iter().position(|x| *x == r)? as i64 }; return Some((i as i64 + 2) * 10 + e); } }
    None
}
fn tag(d: &str) -> Option<chrono::NaiveDate> { chrono::NaiveDate::parse_from_str(d.get(..10)?, "%Y-%m-%d").ok() }
/// Ein Tippfehler Abstand: ein Zeichen anders, dazu, weg oder zwei vertauscht.
fn fast_gleich(a: &[char], b: &[char]) -> bool {
    if a == b || a.len().abs_diff(b.len()) > 1 { return false; }
    let i = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let (ra, rb) = (&a[i..], &b[i..]);
    if a.len() == b.len() { ra[1..] == rb[1..] || ra.len() > 1 && ra[0] == rb[1] && ra[1] == rb[0] && ra[2..] == rb[2..] } else if a.len() > b.len() { ra[1..] == *rb } else { *ra == rb[1..] }
}

impl App {
    pub(crate) fn werkbank(&self, cmd: &str, a: &A) -> Result<Value> {
        match cmd {
            // Wer und was kommt in dieser Szene vor, und wann zuletzt?
            "szene" => self.with(|p| {
                let id = a.s("scene")?;
                let codex = p.collection("codex");
                let m = Matcher::new(&codex);
                let mut n: BTreeMap<String, i64> = BTreeMap::new();
                for b in p.scene_node(id)?.textblocks() { for (e, _, _) in m.find(&b.plain_masked()) { *n.entry(e).or_default() += 1; } }
                let l: Vec<String> = p.manuscript(false)?.into_iter().filter(|(_, s)| s["kind"] == "scene").filter_map(|(_, s)| s["id"].as_str().map(String::from)).collect();
                let at = l.iter().position(|x| x == id).unwrap_or(0);
                let mut offen: HashSet<String> = n.keys().cloned().collect();
                let mut zuletzt = Map::new();
                for (ago, s) in l[..at].iter().rev().enumerate().take(600) {
                    if offen.is_empty() { break; }
                    for b in p.scene_node(s)?.textblocks() { for (e, _, _) in m.find(&b.plain_masked()) { if offen.remove(&e) { zuletzt.insert(e, json!({"scene": s, "ago": ago + 1})); } } }
                }
                Ok(json!({"n": n, "zuletzt": zuletzt, "vor": at.checked_sub(1).map(|i| l[i].clone()), "nach": l.get(at + 1)}))
            }),
            // Markierte Stellen und übliche Merkzeichen im Text, in der Reihenfolge des Buchs
            "offen" => self.with(|p| {
                let k = p.collection("comments");
                let r = muster!(r"\b(?:TODO|XXX|FIXME|TK)\b:?|\?\?\?+|\[(?:\.\.\.|…)\]");
                let mut o: Vec<Value> = vec![];
                for (_, s) in p.manuscript(false)? {
                    let id = s["id"].as_str().unwrap_or("").to_string();
                    for (i, b) in p.scene_node(&id)?.textblocks().iter().enumerate() {
                        let t = b.plain_masked();
                        let u: Vec<u16> = t.encode_utf16().collect();
                        let um = |x: usize, y: usize| String::from_utf16_lossy(&u[x.saturating_sub(40)..(y + 60).min(u.len())]).trim().to_string();
                        for c in r.find_iter(&t) { let (x, y) = (u16s(&t, c.start()), u16s(&t, c.end())); o.push(json!({"scene": id, "block": i, "from": x, "to": y, "text": c.as_str(), "um": um(x, y)})); }
                        let mut q = 0;
                        for c in &b.content {
                            let l = if c.kind == "text" { c.text.as_deref().unwrap_or("").encode_utf16().count() } else { 1 };
                            for mk in c.marks.iter().filter(|m| m.kind == "comment") {
                                let i2 = mk.attr("id");
                                if k[i2]["offen"] != true { continue; }
                                let schon = o.iter().any(|x| x["id"] == i2);
                                match o.iter_mut().find(|x| x["id"] == i2 && x["block"] == i && x["scene"] == json!(id)) {
                                    Some(x) => { x["to"] = json!(q + l); let (f, z) = (x["from"].as_u64().unwrap_or(0) as usize, q + l); x["text"] = json!(String::from_utf16_lossy(&u[f.min(u.len())..z.min(u.len())])); }
                                    None if !schon => o.push(json!({"id": i2, "scene": id, "block": i, "from": q, "to": q + l, "text": c.text.clone().unwrap_or_default(), "um": um(q, q + l)})),
                                    None => {}
                                }
                            }
                            q += l;
                        }
                    }
                }
                Ok(json!(o))
            }),
            "widerspruch" => self.widerspruch(),
            // Wie oft stehen diese Wörter im Buch, in jeder Form?
            "zaehlen" => self.with(|p| {
                let de = !a.so("lang").unwrap_or("de").starts_with("en");
                let d = sprache::get(de);
                let grund = |w: &str| d.and_then(|d| d.lemma(w).or_else(|| d.lemma(&w.to_lowercase()))).unwrap_or_else(|| w.to_string()).to_lowercase();
                let mut c: HashMap<String, i64> = HashMap::new();
                for (_, s) in p.manuscript(false)? { for b in p.scene_node(s["id"].as_str().unwrap_or(""))?.textblocks() { for w in muster!(r"[\p{L}\p{M}]+(?:-\p{L}+)*").find_iter(&b.plain_masked()) { *c.entry(w.as_str().to_string()).or_default() += 1; } } }
                let mut g: HashMap<String, i64> = HashMap::new();
                for (w, n) in c { *g.entry(grund(&w)).or_default() += n; }
                Ok(Value::Object(a.ids("words").into_iter().map(|w| { let n = g.get(&grund(&w)).copied().unwrap_or(0); (w, json!(n)) }).collect()))
            }),
            // Zwei Fassungen nebeneinander, Absatz für Absatz
            "zeilen" => self.with(|p| { let (x, y) = zwei(p, a)?; Ok(json!(zeilen(&x, &y).into_iter().map(|(i, j)| {
                let t = |n: &Node, i: Option<usize>| i.map(|i| n.content[i].plain_all());
                let (l, r) = (t(&x, i), t(&y, j));
                let gleich = l == r;
                let p = if gleich || l.is_none() || r.is_none() { vec![] } else { diff::words(l.as_deref().unwrap_or(""), r.as_deref().unwrap_or("")) };
                json!({"a": l, "b": r, "gleich": gleich, "teile": p})
            }).collect::<Vec<_>>())) }),
            // Eine neue Fassung daraus zusammensetzen. `wahl`: je Zeile a, b, beide oder keins
            "mischen" => {
                let scene = a.s("scene")?.to_string();
                let wahl = a.ids("wahl");
                self.with(|p| {
                    let (x, y) = zwei(p, a)?;
                    let z = zeilen(&x, &y);
                    if z.len() != wahl.len() { bail!("Der Text hat sich inzwischen geändert. Öffne den Vergleich noch einmal."); }
                    let mut o = vec![];
                    for ((i, j), w) in z.into_iter().zip(&wahl) {
                        if matches!(w.as_str(), "a" | "beide") { if let Some(i) = i { o.push(x.content[i].clone()); } }
                        if matches!(w.as_str(), "b" | "beide") { if let Some(j) = j { o.push(y.content[j].clone()); } }
                    }
                    if o.is_empty() { o.push(Node::para("")); }
                    p.snapshot_create(Some(&scene), a.so("name").unwrap_or("Vor dem Zusammenstellen"), "refactor")?;
                    p.set_scenes("Fassung zusammenstellen", vec![(scene.clone(), Node::doc(o))])
                })?;
                Ok(json!(true))
            }
            _ => bail!("Unbekannter Befehl: werkbank.{cmd}"),
        }
    }
    fn widerspruch(&self) -> Result<Value> {
        let (sz, codex, kal, lang) = self.with(|p| { let s = p.collection("settings"); Ok((szenen(p)?, p.collection("codex"), s["kalender"]["on"] == true, s["project"]["lang"].as_str().unwrap_or("de").to_string())) })?;
        let m = Matcher::new(&codex);
        let figur = |id: &str| codex[id]["kind"].as_str().unwrap_or("figur") == "figur";
        let name = |id: &str| codex[id]["name"].as_str().unwrap_or("").to_string();
        let mut o: Vec<Value> = vec![];
        // Merkmale: (Figur, Teil) zu Farben mit Stellen
        let mut merkmal: BTreeMap<(String, &'static str), Vec<(HashSet<&'static str>, String, Value)>> = BTreeMap::new();
        let mut alter: BTreeMap<String, Vec<(i64, Option<chrono::NaiveDate>, Value)>> = BTreeMap::new();
        for (id, e) in codex.as_object().into_iter().flatten().filter(|(i, _)| figur(i)) {
            let t = ["look", "summary"].iter().filter_map(|k| e[*k].as_str()).collect::<Vec<_>>().join(". ");
            for (teil, f, x, y) in aussehen(&t) { merkmal.entry((id.clone(), teil)).or_default().push((farben(&f), f.clone(), json!({"codex": id, "wort": &t[x..y]}))); }
            // „Augen: grün“ im Codex
            for c in muster!(r"(?i)\b(Augen|Haare?|eyes|hair)\s*[:=]\s*(\p{L}+)").captures_iter(&t) { let f = c[2].to_string(); if !farben(&f).is_empty() { let teil = if c[1].to_lowercase().starts_with(['a', 'e']) { "augen" } else { "haare" }; merkmal.entry((id.clone(), teil)).or_default().push((farben(&f), f.clone(), json!({"codex": id, "wort": f}))); } }
        }
        let mut da: Vec<BTreeMap<String, usize>> = vec![];
        for s in &sz {
            let mut n: BTreeMap<String, usize> = BTreeMap::new();
            for (b, t) in s.t.iter().enumerate() {
                let alle: Vec<(String, usize, usize)> = m.find(t).into_iter().filter(|h| figur(&h.0)).collect();
                for h in &alle { *n.entry(h.0.clone()).or_default() += 1; }
                let absatz: HashSet<&String> = alle.iter().map(|h| &h.0).collect();
                let braucht = t.contains("Augen") || t.contains("Haar") || t.contains("Locken") || t.contains("eyes") || t.contains("hair") || t.contains(" alt") || t.contains(" old") || t.contains("tag") || t.contains("day") || t.contains("Mittwoch");
                if !braucht { continue; }
                for (x, y) in sentences(t) {
                    let st = &t[x..y];
                    let (ux, uy) = (u16s(t, x), u16s(t, y));
                    let hier: HashSet<&String> = alle.iter().filter(|h| h.1 >= ux && h.2 <= uy).map(|h| &h.0).collect();
                    let wer = if hier.len() == 1 { hier.iter().next().copied() } else if hier.is_empty() && absatz.len() == 1 { absatz.iter().next().copied() } else { None };
                    if let Some(w) = wer {
                        for (teil, f, c, d) in aussehen(st) { let fs = farben(&f); if !fs.is_empty() { merkmal.entry((w.clone(), teil)).or_default().push((fs, f, stelle(s, b, (x, y), x + c, x + d))); } }
                        if !muster!(r"(?i)\b(als|damals|wäre|würde|wenn|vor|when|would|if|ago)\b").is_match(st) {
                            for c in muster!(r"\b(\p{L}+|\d{1,3}) (?:Jahre alt|years old)\b").captures_iter(st) { if let Some(n) = zahl(&c[1]) { let g = c.get(0).unwrap(); alter.entry(w.clone()).or_default().push((n, tag(&s.date).filter(|_| !kal), stelle(s, b, (x, y), x + g.start(), x + g.end()))); } }
                        }
                    }
                    // Wochentag gegen das Datum der Szene
                    if let (false, Some(d)) = (kal, tag(&s.date)) {
                        if let Some(c) = muster!(r"(?i)\b(?:heute (?:ist|war)(?: ein)?|es (?:ist|war)(?: ein)?|an diesem|it (?:is|was)(?: a)?|today (?:is|was)(?: a)?|this) (Montag|Dienstag|Mittwoch|Donnerstag|Freitag|Samstag|Sonnabend|Sonntag|Monday|Tuesday|Wednesday|Thursday|Friday|Saturday|Sunday)(?:morgen|abend|nachmittag|mittag|vormittag|nacht)?\b").captures(st) {
                            use chrono::Datelike;
                            const T: [[&str; 3]; 7] = [["montag", "monday", ""], ["dienstag", "tuesday", ""], ["mittwoch", "wednesday", ""], ["donnerstag", "thursday", ""], ["freitag", "friday", ""], ["samstag", "saturday", "sonnabend"], ["sonntag", "sunday", ""]];
                            let w = c[1].to_lowercase();
                            let soll = d.weekday().num_days_from_monday() as usize;
                            if !T[soll].contains(&w.as_str()) { let g = c.get(1).unwrap(); o.push(json!({"art": "wochentag", "k": format!("tag:{}:{w}", s.id), "wert": [&c[1], soll.to_string(), s.date], "stellen": [stelle(s, b, (x, y), x + g.start(), x + g.end())]})); }
                        }
                    }
                }
            }
            da.push(n);
        }
        for ((w, teil), l) in merkmal {
            // Größte Gruppe zählt als richtig, alles ohne gemeinsame Farbe fällt auf
            let best = l.iter().max_by_key(|x| l.iter().filter(|y| !x.0.is_disjoint(&y.0)).count() * 2 + x.2["codex"].is_string() as usize).map(|x| x.0.clone()).unwrap_or_default();
            let (gut, schlecht): (Vec<_>, Vec<_>) = l.into_iter().partition(|x| !x.0.is_disjoint(&best));
            if schlecht.is_empty() { continue; }
            let mut st: Vec<Value> = gut.iter().take(2).map(|x| x.2.clone()).collect();
            st.extend(schlecht.iter().take(4).map(|x| x.2.clone()));
            o.push(json!({"art": teil, "k": format!("{teil}:{w}:{}", schlecht.iter().map(|x| x.1.to_lowercase()).collect::<Vec<_>>().join(",")), "figur": w, "wert": [gut[0].1, schlecht[0].1], "stellen": st}));
        }
        for (w, l) in alter {
            let born = codex[&w]["born"].as_str().and_then(tag).filter(|_| !kal);
            for (n, d, s) in &l {
                if let (Some(b), Some(d)) = (born, d) { let soll = d.years_since(b).unwrap_or(0) as i64; if (soll - n).abs() > 0 { o.push(json!({"art": "alter", "k": format!("alter:{w}:{n}:{soll}"), "figur": w, "wert": [n.to_string(), soll.to_string()], "stellen": [s]})); } }
            }
            if born.is_none() {
                if let Some((x, y)) = l.iter().enumerate().flat_map(|(i, x)| l[i + 1..].iter().map(move |y| (x, y))).find(|(x, y)| { let j = match (x.1, y.1) { (Some(a), Some(b)) => (b - a).num_days() as f64 / 365.25, _ => 0.0 }; ((y.0 - x.0) as f64 - j).abs() > 1.01 }) {
                    o.push(json!({"art": "alter2", "k": format!("alter2:{w}:{}:{}", x.0, y.0), "figur": w, "wert": [x.0.to_string(), y.0.to_string()], "stellen": [x.2, y.2]}));
                }
            }
        }
        // Zur selben Zeit an zwei Orten
        for i in 0..sz.len() {
            if sz[i].date.is_empty() || sz[i].time.is_empty() || sz[i].place.is_empty() { continue; }
            for j in i + 1..sz.len() {
                if sz[j].date != sz[i].date || sz[j].time != sz[i].time || sz[j].place.is_empty() || sz[j].place == sz[i].place { continue; }
                let dabei = |k: usize, w: &str| sz[k].pov == w || da[k].get(w).copied().unwrap_or(0) >= 2;
                let beide: Vec<&String> = da[i].keys().chain(da[j].keys()).collect::<HashSet<_>>().into_iter().filter(|w| dabei(i, w) && dabei(j, w)).collect();
                for w in beide { o.push(json!({"art": "zweiorte", "k": format!("ort:{w}:{}:{}", sz[i].id, sz[j].id), "figur": w, "wert": [name(&sz[i].place), name(&sz[j].place), sz[i].date, sz[i].time], "stellen": [json!({"scene": sz[i].id, "titel": sz[i].titel}), json!({"scene": sz[j].id, "titel": sz[j].titel})]})); }
            }
        }
        // Spricht oder erzählt nach dem eingetragenen Ende
        for (id, e) in codex.as_object().into_iter().flatten().filter(|(i, _)| figur(i)) {
            let ende = e["states"].as_array().into_iter().flatten().filter(|s| s["end"] == true).filter_map(|s| sz.iter().position(|x| Some(x.id.as_str()) == s["from"].as_str())).max();
            let Some(ende) = ende else { continue };
            for s in &sz[ende + 1..] {
                if s.pov == *id { o.push(json!({"art": "tot", "k": format!("tot:{id}:{}", s.id), "figur": id, "wert": [sz[ende].titel], "stellen": [json!({"scene": s.id, "titel": s.titel})]})); continue; }
                'b: for (b, t) in s.t.iter().enumerate() {
                    for (h, x, y) in m.find(t) {
                        if h != *id { continue; }
                        let u: Vec<u16> = t.encode_utf16().collect();
                        let vor = String::from_utf16_lossy(&u[..x]);
                        let nach = String::from_utf16_lossy(&u[y..]);
                        const SAGT: &str = r"(?:sagte|fragte|antwortete|rief|flüsterte|meinte|erwiderte|murmelte|said|asked|answered|replied|whispered|shouted)";
                        if muster!(&format!(r"(?:“|«|”|,) ?{SAGT} $")).is_match(&vor) || muster!(&format!(r"^ {SAGT}\b")).is_match(&nach) {
                            o.push(json!({"art": "tot", "k": format!("tot:{id}:{}", s.id), "figur": id, "wert": [sz[ende].titel], "stellen": [json!({"scene": s.id, "titel": s.titel, "block": b, "from": x, "to": y, "satz": t.chars().take(160).collect::<String>(), "wort": ""})]}));
                            break 'b;
                        }
                    }
                }
            }
        }
        // Namen, die fast so heißen wie jemand im Codex
        let d = sprache::get(!lang.starts_with("en"));
        let mut namen: HashMap<String, (usize, Value)> = HashMap::new();
        let mut kennt: Vec<(Vec<char>, String)> = vec![];
        let mut fest: HashSet<String> = HashSet::new();
        for (id, e) in codex.as_object().into_iter().flatten() { for q in [e["name"].as_str().unwrap_or("").to_string(), match &e["aliases"] { Value::String(s) => s.clone(), Value::Array(l) => l.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(" "), _ => String::new() }] { for w in q.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()) { fest.insert(w.to_string()); if w.chars().count() >= 5 && w.starts_with(char::is_uppercase) { kennt.push((w.chars().collect(), id.clone())); } } } }
        for s in &sz { for (b, t) in s.t.iter().enumerate() { for w in muster!(r"\p{Lu}\p{Ll}{3,}").find_iter(t) { let e = namen.entry(w.as_str().to_string()).or_insert_with(|| (0, stelle(s, b, (t[..w.start()].char_indices().rev().nth(50).map_or(0, |x| x.0), t[w.end()..].char_indices().nth(50).map_or(t.len(), |x| w.end() + x.0)), w.start(), w.end()))); e.0 += 1; } } }
        for (k, id) in &kennt {
            let n0 = namen.get(&k.iter().collect::<String>()).map_or(0, |x| x.0);
            for (w, (n, st)) in &namen {
                let c: Vec<char> = w.chars().collect();
                if fest.contains(w) || c[0] != k[0] || *n > n0.max(3) / 2 || !fast_gleich(&c, k) { continue; }
                // Gebeugt („Gretas“) oder ein gewöhnliches Wort
                if c.len() == k.len() + 1 && c.starts_with(k) && matches!(c[c.len() - 1], 's' | 'n' | 'e') || d.is_some_and(|d| d.lemma(w).is_some() || d.lemma(&w.to_lowercase()).is_some()) { continue; }
                o.push(json!({"art": "name", "k": format!("name:{w}"), "figur": id, "wert": [w, k.iter().collect::<String>(), n.to_string()], "stellen": [st]}));
            }
        }
        // Erzählzeit und Erzählperspektive je Szene gegen den Rest
        let z: Vec<(usize, f64, f64)> = sz.iter().enumerate().filter_map(|(i, s)| { let t = profil::teil("", &s.t, &lang, false); if t.w < 150 { return None; } let p = profil::profil(&[t], &lang).z; Some((i, *p.get("praesens")?, *p.get("ich")?)) }).collect();
        if z.len() >= 5 {
            for (art, f) in [("zeit", 0usize), ("ich", 1)] {
                let v = |x: &(usize, f64, f64)| if f == 0 { x.1 } else { x.2 };
                let (tief, hoch) = (z.iter().filter(|x| v(x) < 30.0).count(), z.iter().filter(|x| v(x) > 70.0).count());
                let (viele, falsch): (usize, Vec<_>) = if tief >= hoch { (tief, z.iter().filter(|x| v(x) > 70.0).collect()) } else { (hoch, z.iter().filter(|x| v(x) < 30.0).collect()) };
                // Nur Ausreißer. Wechselt das Buch regelmäßig, ist es Absicht
                if viele * 10 < z.len() * 7 || falsch.len() * 5 > z.len() { continue; }
                for x in falsch { let s = &sz[x.0]; o.push(json!({"art": art, "k": format!("{art}:{}", s.id), "wert": [if (tief >= hoch) == (f == 0) { "praesens" } else { "praeteritum" }, if tief >= hoch { "ich" } else { "er" }], "stellen": [beleg(s, art, tief >= hoch)]})); }
            }
        }
        for x in &mut o { if let Some(f) = x["figur"].as_str() { x["name"] = json!(name(f)); } }
        Ok(json!(o))
    }
}
/// Ein Satz aus der Erzählung, an dem man es sieht: ein „ich“ oder ein Verb in der anderen Zeit.
fn beleg(s: &Sz, art: &str, selten_hoch: bool) -> Value {
    let reden = suite_style::dialogue_blocks(&s.t);
    let m = match (art, selten_hoch) {
        ("ich", true) => muster!(r"\b(?:[Ii]ch|I)\b"),
        ("ich", false) => muster!(r"\b(?:[Ee]r|[Ss]ie|[Hh]e|[Ss]he)\b"),
        (_, true) => muster!(r"\b(?:ist|sind|hat|haben|geht|kommt|sieht|sagt|steht|liegt|sitzt|macht|is|are|has|goes|comes|says|stands|sits)\b"),
        _ => muster!(r"\b(?:war|waren|hatte|hatten|ging|kam|sah|sagte|stand|lag|saß|machte|was|were|had|went|came|said|stood|sat)\b"),
    };
    for (b, t) in s.t.iter().enumerate() {
        for satz in sentences(t) {
            if let Some(w) = m.find_iter(&t[satz.0..satz.1]).find(|w| !reden[b].iter().any(|d| satz.0 + w.start() >= d.0 && satz.0 + w.start() < d.1)) { return stelle(s, b, satz, satz.0 + w.start(), satz.0 + w.end()); }
        }
    }
    json!({"scene": s.id, "titel": s.titel})
}
fn zwei(p: &mut Project, a: &A) -> Result<(Node, Node)> {
    let scene = a.s("scene")?;
    let get = |p: &mut Project, k: &str| -> Result<Node> {
        match a.so(k).filter(|s| !s.is_empty()) {
            Some(id) => { let v = p.snapshot_data(id)?; serde_json::from_value(if v.get("type").is_some() { v } else { v[scene]["doc"].clone() }).context("Dieser Stand kann nicht gelesen werden.") }
            None => p.scene_node(scene),
        }
    };
    Ok((get(p, "a")?, get(p, "b")?))
}
/// Absätze beider Fassungen einander zuordnen. Geänderte stehen in derselben Zeile.
fn zeilen(x: &Node, y: &Node) -> Vec<(Option<usize>, Option<usize>)> {
    let (la, lb): (Vec<String>, Vec<String>) = (x.content.iter().map(|n| format!("{}\u{1}{}", n.kind, n.plain_all())).collect(), y.content.iter().map(|n| format!("{}\u{1}{}", n.kind, n.plain_all())).collect());
    let mut o = vec![];
    for op in similar::capture_diff_slices(similar::Algorithm::Myers, &la, &lb) {
        let (a, b) = (op.old_range(), op.new_range());
        for i in 0..a.len().max(b.len()) { o.push((a.clone().nth(i), b.clone().nth(i))); }
    }
    o
}
/// Gegenteile aus einer eigenen Liste, je Wort mit Leerzeichen getrennt.
pub(crate) fn gegenteil(de: bool, w: &str) -> Vec<String> {
    static L: [OnceLock<HashMap<String, Vec<String>>>; 2] = [OnceLock::new(), OnceLock::new()];
    let l = L[de as usize].get_or_init(|| {
        let mut m: HashMap<String, Vec<String>> = HashMap::new();
        for z in (if de { include_str!("../daten/de.gegenteil") } else { include_str!("../daten/en.gegenteil") }).split([';', '\n']) {
            let Some((k, v)) = z.split_once('|') else { continue };
            // Mehrere Wörter hintereinander sind nur bei festen Wendungen eine Einheit
            let v: Vec<String> = if v.contains("Wahrheit sagen") || v.contains("be silent") || v.contains("old age") { vec![v.trim().into()] } else { v.split_whitespace().map(String::from).collect() };
            m.entry(k.trim().to_lowercase()).or_default().extend(v);
        }
        m
    });
    let mut o = l.get(&w.to_lowercase()).cloned().unwrap_or_default();
    let mut da = HashSet::new();
    o.retain(|x| da.insert(x.clone()));
    o
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn merkmale() {
        assert_eq!(aussehen("Greta hatte strahlend blaue Augen.")[0].1, "blaue");
        assert_eq!(aussehen("Ihre Augen waren sehr dunkelgrün.")[0].0, "augen");
        assert!(aussehen("Mit roten Augen sah sie auf.").is_empty());
        assert_eq!(aussehen("Seine langen, schwarzen, zerzausten Haare fielen.")[0].0, "haare");
        assert_eq!(aussehen("Her blue eyes widened.")[0].1, "blue");
        assert_eq!(aussehen("Grüne Augen, graue Strähne")[0].1, "Grüne");
        assert!(farben("blaugrau").len() == 2);
        assert_eq!((zahl("siebenunddreißig"), zahl("einundzwanzig"), zahl("42"), zahl("thirty-four"), zahl("sechzehn"), zahl("viele")), (Some(37), Some(21), Some(42), Some(34), Some(16), None));
        let c = |s: &str| s.chars().collect::<Vec<_>>();
        assert!(fast_gleich(&c("Katarina"), &c("Katharina")) && fast_gleich(&c("Gerta"), &c("Greta")) && !fast_gleich(&c("Greta"), &c("Greta")) && !fast_gleich(&c("Karin"), &c("Greta")));
        assert_eq!(gegenteil(true, "laut"), ["leise"]);
        assert_eq!(gegenteil(false, "Loud"), ["quiet"]);
    }
    #[test]
    fn mischen() {
        let d = |l: &[&str]| Node::doc(l.iter().map(|t| Node::para(t)).collect());
        let (a, b) = (d(&["Eins", "Zwei", "Drei"]), d(&["Eins", "Zwo", "Drei", "Vier"]));
        assert_eq!(zeilen(&a, &b), [(Some(0), Some(0)), (Some(1), Some(1)), (Some(2), Some(2)), (None, Some(3))]);
    }
}
