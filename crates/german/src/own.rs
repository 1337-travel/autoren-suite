//! Eigene Regeln. Lieber einen Fehler übersehen als einen richtigen Satz anstreichen.
use crate::W;
use regex::Regex;
use std::sync::LazyLock;

type Raw = Vec<(usize, usize, String, Vec<String>, String)>;
const PRON: &[&str] = &["ich", "du", "er", "es", "man", "wir"];
const NEBENSATZ: &[&str] = &["dass", "weil", "obwohl", "sodass", "obgleich", "wohingegen"];
/// Vor „das ich …“ steht hier zu Recht ein Relativsatz: „alles, das er hatte“
const BEZUG: &[&str] = &["alles", "etwas", "nichts", "vieles", "manches", "jenes", "dasselbe", "dasjenige", "einziges", "das", "eines", "eins", "keines", "keins", "jedes", "dieses", "welches", "weniges", "anderes", "so", "solches", "beides"];
const DOPPELT_GUT: &[&str] = &["der", "die", "das", "den", "dem", "sie", "ihr", "ihnen", "sich", "sehr", "viel", "viele", "nie", "ja", "nein", "nun", "na", "ganz", "lange", "so", "hin", "her", "ha", "he", "ho", "tief", "immer", "weiter", "wieder", "was", "dass", "nur", "mehr", "weit", "leise", "langsam", "schnell", "doch", "komm", "geh", "lauf", "bla", "tick", "tack", "klopf", "bitte", "danke", "schon", "zu", "ein", "eine", "einen", "in", "an", "auf", "aus", "um", "vor", "ab", "nach", "mit", "über", "unter", "durch", "bei", "zurück"];
/// Hier heißt doppelt immer: vertippt
const DOPPELT_NIE: &[&str] = &["ich", "du", "er", "es", "wir", "man", "und", "oder", "nicht", "ist", "war", "hat", "hatte", "wird", "wurde", "sein", "seine", "ihre", "dieser", "diese", "wenn", "als", "wie", "von", "im", "am", "zum", "zur", "vom", "für", "gegen", "ohne", "auch", "noch", "aber", "eines", "einer", "einem", "mein", "meine", "dein", "deine", "uns", "mir", "mich", "dir", "dich", "ihn", "ihm", "habe", "haben", "sind", "waren", "werden", "kann", "konnte", "muss", "musste", "will", "wollte", "soll", "sollte"];

fn finite(t: &str) -> bool {
    t.starts_with("VER:") && !t.contains("INF") && !t.contains("PA1") && !t.contains("PA2") && !t.contains("IMP") && !t.contains("EIZ")
}
/// Person und Zahl einer gebeugten Form: „VER:3:SIN:PRÄ“ und „VER:AUX:3:SIN:PRÄ“.
fn person(t: &str) -> Option<(char, &str)> {
    let mut p = t.split(':').skip(1).skip_while(|x| !["1", "2", "3"].contains(x));
    Some((p.next()?.chars().next()?, p.next()?))
}
fn nominal(t: &str, art: &str) -> Option<(String, String, String)> {
    // Fall, Zahl, Geschlecht
    let r = t.strip_prefix(art)?;
    let v: Vec<&str> = r.split(':').collect();
    let k = v.iter().find(|x| ["NOM", "GEN", "DAT", "AKK"].contains(x))?;
    let n = v.iter().find(|x| ["SIN", "PLU"].contains(x))?;
    let g = v.iter().find(|x| ["MAS", "FEM", "NEU", "ALG", "NOG"].contains(x)).copied().unwrap_or("NOG");
    Some((k.to_string(), n.to_string(), g.to_string()))
}
fn same(a: &(String, String, String), b: &(String, String, String)) -> bool {
    a.0 == b.0 && a.1 == b.1 && (a.1 == "PLU" || a.2 == b.2 || ["ALG", "NOG"].contains(&a.2.as_str()) || ["ALG", "NOG"].contains(&b.2.as_str()))
}
fn forms(w: &W, k: &str) -> Vec<(String, String, String)> {
    w.tags.iter().filter_map(|t| nominal(t, k)).collect()
}
pub(crate) fn check(t: &[W], out: &mut Raw) {
    let mut add = |a: usize, b: usize, m: &str, r: Vec<String>, id: &str| out.push((a, b, m.to_string(), r, id.to_string()));
    let hat = |w: &W, k: &str| w.any(|x| x.starts_with(k));
    for i in 0..t.len() {
        let w = &t[i];
        let v = i.checked_sub(1).map(|j| &t[j]);
        let n = t.get(i + 1);
        // Doppeltes Wort
        if let Some(v) = v {
            if w.word() && w.space && v.low == w.low && w.w.chars().count() > 1 && !DOPPELT_GUT.contains(&w.low.as_str()) && (DOPPELT_NIE.contains(&w.low.as_str())) {
                add(v.a, w.b, "Dieses Wort steht doppelt.", vec![v.w.to_string()], "DOPPELT");
            }
        }
        // das / dass vor „er“, „ich“, „man“ …
        if w.low == "das" && w.w != "DAS" {
            if n.is_some_and(|n| n.space && n.is(PRON) && !n.upper()) {
                let komma = v.is_some_and(|x| x.w == ",");
                let davor = if komma { i.checked_sub(2).map(|j| &t[j]) } else { v };
                // Es muss ein Nebensatz folgen: Am Ende steht das gebeugte Verb
                let ende = (i + 2..t.len()).take_while(|j| t[*j].word()).last();
                let verb_letzt = ende.is_some_and(|j| t[j].any(finite)) && !t.get(i + 2).is_some_and(|x| x.any(finite) && ende != Some(i + 2));
                let verb = (i + 2..t.len()).take_while(|j| t[*j].word()).any(|j| t[j].any(finite));
                if let Some(d) = davor.filter(|d| d.word() && verb && !BEZUG.contains(&d.low.as_str())) {
                    // Substantiviertes wie „das Beste, das er kannte“ kennt das Wörterbuch nur als Adjektiv
                    let nomen = hat(d, "SUB") || hat(d, "EIG") || d.upper() && d.all(|x| x.starts_with("ADJ")) || d.tags.is_empty();
                    // Steht davor ein sächliches Wort, kann „das“ sich darauf beziehen: „gab ihm das Buch zurück, das er …“
                    let bezug = komma && t[..i].iter().any(|x| BEZUG.contains(&x.low.as_str()) && x.low != "das" && x.low != "so" || x.any(|y| y.contains("NEU") && y.contains("SIN") && y.starts_with("SUB")) || x.upper() && x.tags.is_empty());
                    if !nomen && !bezug && verb_letzt && !d.any(|x| x.starts_with("PRP")) && d.any(|x| x.starts_with("VER") || x.starts_with("NEG") || x.starts_with("PA") || x.starts_with("ADV") || x.starts_with("ADJ:PRD") || x.starts_with("ZUS")) {
                        let (a, r) = if komma { (w.a, "dass".into()) } else { (d.b, ", dass".to_string()) };
                        add(a, w.b, "Hier leitet das Wort einen Nebensatz ein, dann heißt es „dass“ mit zwei s. Probe: „dieses“ oder „welches“ passt nicht.", vec![r], "DAS_DASS");
                    } else if nomen && !komma && d.any(|x| x.starts_with("SUB") && x.contains("NEU") && x.contains("SIN")) && !d.any(|x| x.starts_with("VER")) {
                        add(d.b, w.b, "Vor dem Relativsatz fehlt ein Komma.", vec![format!(", {}", w.w)], "KOMMA_RELATIV");
                    }
                }
            }
        }
        // Komma vor Relativsätzen mit der, die, den, dem, deren …
        if w.is(&["der", "die", "den", "dem", "dessen", "deren", "denen", "welcher", "welche", "welches", "welchen", "welchem"]) && !w.upper() {
            if let (Some(d), Some(n)) = (v, n) {
                let ende = (i + 2..t.len()).take_while(|j| t[*j].word()).last();
                let nomen = d.upper() && d.any(|x| x.starts_with("SUB")) && !d.any(|x| x.starts_with("VER"));
                if nomen && n.is(PRON) && !n.upper() && ende.is_some_and(|e| (i + 2..=e).any(|j| t[j].any(finite))) {
                    add(d.b, w.b, "Vor dem Relativsatz fehlt ein Komma.", vec![format!(", {}", w.w)], "KOMMA_RELATIV");
                }
            }
        }
        // Komma vor dass, weil, obwohl
        if NEBENSATZ.contains(&w.low.as_str()) && !w.upper() {
            if let Some(d) = v.filter(|d| d.word() && w.space) {
                let sicher = d.any(|x| x.starts_with("VER") || x.starts_with("SUB") || x.starts_with("PA2") || x.starts_with("ZUS") || x.starts_with("PRO:PER"));
                let gut = d.is(&["und", "oder", "aber", "sondern", "als", "auch", "nur", "nicht", "selbst", "besonders", "genau", "ohne", "statt", "anstatt", "außer", "so", "bis", "kaum", "vielleicht", "gerade", "eben", "schon", "wohl", "denn", "doch", "vorausgesetzt", "angenommen", "zumal", "insofern", "umso", "desto", "dadurch", "vor", "etwa", "sowie", "bzw", "beziehungsweise", "allein", "einfach", "möglich", "je", "für", "fall", "falle"]);
                if sicher && !gut && i > 1 {
                    add(d.b, w.b, &format!("Vor „{}“ steht ein Komma.", w.low), vec![format!(", {}", w.w)], "KOMMA_NEBENSATZ");
                }
            }
        }
        // ich gehst, du geht, wir geht
        if w.is(&["ich", "du", "er", "man", "wir"]) {
            if let Some(n) = n.filter(|n| n.space && n.word() && !n.upper() && n.all(|x| x.starts_with("VER"))) {
                let (p, z) = match w.low.as_str() { "ich" => ('1', "SIN"), "du" => ('2', "SIN"), "wir" => ('1', "PLU"), _ => ('3', "SIN") };
                let passt = n.any(|x| !finite(x) && !x.contains("IMP") || x.contains("IMP") && p == '1' && z == "SIN" || person(x).is_some_and(|y| y == (p, z)));
                // „mehr als er wissen“, „wie ich sagte er“
                let frei = v.is_none_or(|d| !d.is(&["als", "wie", "und", "oder", "sondern", "nur", "auch", "nicht"]));
                // „sagte er lächelt“ ist kaputt, „meinte ich seid“ auch, aber hinter dem Verb gehört das Fürwort schon zum Satz davor
                let vorher = v.is_some_and(|d| d.any(finite));
                if !passt && frei && !vorher {
                    add(w.a, n.b, &format!("Die Verbform passt nicht zu „{}“.", w.low), vec![], "VERBFORM");
                }
            }
        }
        // Artikel, Adjektiv und Hauptwort passen nicht zusammen
        artikel(t, i, &mut add);
        subjekt(t, i, &mut add);
    }
}
/// Älterer Wemfall mit e: „dem Manne“, „einem Geschöpfe“
fn alt_dativ(w: &W, n: &W) -> bool {
    w.is(&["dem", "einem", "keinem"]) && n.low.ends_with('e')
}
/// „ein neue Auto“, „der schöner Mann“, „mit dem alten Frau“
fn artikel(t: &[W], i: usize, add: &mut impl FnMut(usize, usize, &str, Vec<String>, &str)) {
    let w = &t[i];
    let ind = ["ein", "eine", "einen", "einem", "einer", "eines", "kein", "keine", "keinen", "keinem", "keiner", "keines"].contains(&w.low.as_str());
    let def = ["der", "die", "das", "den", "dem", "des"].contains(&w.low.as_str());
    if !ind && !def {
        return;
    }
    let v = i.checked_sub(1).map(|j| &t[j]);
    // Nach Komma oder Verhältniswort hinter Komma steht oft ein Relativpronomen: „die Frau, der Hunde gehorchen“
    if def && (v.is_some_and(|x| !x.word()) || i >= 2 && !t[i - 2].word() || v.is_some_and(|x| x.any(|y| y.starts_with("KON") || y.starts_with("SUB"))) || i == 0 && w.low == "das") {
        return;
    }
    let (Some(x), y) = (t.get(i + 1), t.get(i + 2)) else { return };
    if !x.space || !x.word() || x.low.starts_with("solch") || t[i + 1..].iter().take(4).any(|z| z.w == "-" || z.w == "–" && !z.space) {
        return;
    }
    let k = forms(w, "ART:");
    if k.is_empty() {
        return;
    }
    // Artikel + Adjektiv + Hauptwort
    if let Some(y) = y.filter(|y| y.upper() && y.space && y.all(|z| z.starts_with("SUB"))) {
        if x.upper() || !x.all(|z| z.starts_with("ADJ") || z.starts_with("PA")) || x.any(|z| z.contains("PRD")) {
            return;
        }
        let art = if ind { "IND" } else { "DEF" };
        let adj: Vec<_> = x.tags.iter().filter(|z| z.contains(art)).filter_map(|z| nominal(z, "ADJ:").or_else(|| nominal(z, "PA1:")).or_else(|| nominal(z, "PA2:"))).collect();
        // Nur wenn das Wörterbuch die Form überhaupt gebeugt kennt
        if !x.tags.iter().any(|z| z.contains("DEF") || z.contains("IND") || z.contains("SOL")) {
            return;
        }
        let nomen = forms(y, "SUB:");
        if y.any(|z| z.contains(":ADJ")) || alt_dativ(w, y) || v.is_some_and(|x| x.any(|z| z.starts_with("ART") || z.starts_with("PRO:DEM") || z.starts_with("PRO:POS"))) {
            return;
        }
        let ok = k.iter().any(|a| adj.iter().any(|b| same(a, b) && nomen.iter().any(|c| same(a, c) && same(b, c))));
        if !ok && !nomen.is_empty() {
            add(w.a, y.b, "Artikel, Adjektiv und Hauptwort passen nicht zusammen.", beugen(w, x, &k, &nomen), "KONGRUENZ");
        }
        return;
    }
    // Artikel + Hauptwort
    if x.upper() && x.all(|z| z.starts_with("SUB") && !z.contains(":ADJ")) && !alt_dativ(w, x) && !v.is_some_and(|x| x.any(|z| z.starts_with("ART") || z.starts_with("PRO:DEM") || z.starts_with("PRO:POS"))) && !y.is_some_and(|y| y.upper() || y.w == "-") {
        let nomen = forms(x, "SUB:");
        if !nomen.is_empty() && !k.iter().any(|a| nomen.iter().any(|c| same(a, c))) {
            add(w.a, x.b, "Artikel und Hauptwort passen nicht zusammen.", vec![], "KONGRUENZ");
        }
    }
}
/// Richtige Endung des Adjektivs zu Artikel und Hauptwort.
fn beugen(w: &W, x: &W, k: &[(String, String, String)], nomen: &[(String, String, String)]) -> Vec<String> {
    let Some(stamm) = ["en", "em", "er", "es", "e"].iter().find_map(|e| x.w.strip_suffix(e)) else { return vec![] };
    let mut v: Vec<String> = vec![];
    for a in k {
        for c in nomen.iter().filter(|c| same(a, c)) {
            let e = match (w.low.as_str(), a.0.as_str(), a.1.as_str(), c.2.as_str()) {
                ("ein" | "kein", _, _, "NEU") => "es",
                ("ein" | "kein", _, _, _) => "er",
                ("der" | "die" | "das" | "eine", "NOM" | "AKK", "SIN", _) => "e",
                ("keine", "NOM" | "AKK", "SIN", _) => "e",
                _ => "en",
            };
            let s = format!("{} {stamm}{e} ", w.w);
            if !v.contains(&s) {
                v.push(s);
            }
        }
    }
    v.truncate(3);
    v
}
/// „Die Kinder spielt im Garten.“ Nur am Satzanfang und nur, wenn kein anderes Wort das Subjekt sein kann.
fn subjekt(t: &[W], i: usize, add: &mut impl FnMut(usize, usize, &str, Vec<String>, &str)) {
    if i != 0 || t.len() < 4 {
        return;
    }
    let mut j = 0;
    while !t[j].word() && j + 1 < t.len() {
        j += 1;
    }
    let s = j;
    if !t[s].is(&["der", "die", "das", "ein", "eine", "mein", "meine", "sein", "seine", "ihr", "ihre", "unser", "unsere", "dein", "deine", "alle", "viele", "beide", "diese", "dieser", "dieses"]) {
        return;
    }
    j += 1;
    while j < t.len() && !t[j].upper() && t[j].all(|x| x.starts_with("ADJ") || x.starts_with("PA")) {
        j += 1;
    }
    let (Some(n), Some(v)) = (t.get(j), t.get(j + 1)) else { return };
    if !n.upper() || !n.all(|x| x.starts_with("SUB")) || !v.word() || v.upper() || !v.all(|x| finite(x) || x.contains("IMP")) {
        return;
    }
    let zahl: Vec<_> = forms(n, "SUB:").into_iter().filter(|x| x.0 == "NOM").map(|x| x.1).collect();
    let verb: Vec<_> = v.tags.iter().filter(|x| finite(x)).filter_map(|x| person(x)).filter(|x| x.0 == '3').map(|x| x.1.to_string()).collect();
    if zahl.is_empty() || verb.is_empty() || zahl.iter().any(|z| verb.contains(z)) {
        return;
    }
    // Kann danach noch ein Subjekt kommen? „Die Kinder sieht er selten.“
    let mut pp = false;
    for x in &t[j + 2..] {
        if [".", ",", ";", ":", "!", "?"].contains(&x.w) {
            break;
        }
        if x.any(|y| y.starts_with("PRP")) {
            pp = true;
            continue;
        }
        let kann = x.any(|y| (y.starts_with("SUB") || y.starts_with("ART") || y.starts_with("PRO") || y.starts_with("EIG")) && y.contains("NOM"));
        if kann && !pp || x.tags.is_empty() && x.upper() {
            return;
        }
        if x.any(|y| y.starts_with("SUB")) {
            pp = false;
        }
    }
    add(n.a, v.b, "Subjekt und Verb passen nicht zusammen: Einzahl oder Mehrzahl?", vec![], "SUBJEKT_VERB");
}
const SAGEN: &str = "sagt|fragt|rief|ruft|antwortet|meint|flüstert|schrie|schreit|erwidert|erklärt|murmelt|brummt|entgegnet|zischt|knurrt|seufzt|lacht|stammelt|bat|bittet|befahl|befiehlt|dacht|denkt|wiederholt|sprach|spricht|begann|beginnt|fügt|fuhr|stellt|unterbrach|unterbricht|gab|gibt|warf|wirft|keucht|brüllt|kreischt|hauchte?|wispert|raunt|stöhnt|jubelt|schimpft|fluchte?|kicherte?|grinst|ergänzt|bestätigt|versprach|gestand|schlug|wollte";
static OHNE: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r#"([“«"])\s+((?:{SAGEN})\p{{Ll}}*)\s+(ich|du|er|sie|es|wir|man|der|die|das|sein|seine|ihr|ihre|mein|meine|ein|eine|\p{{Lu}}\p{{Ll}}+)\b"#)).unwrap());
static PUNKT: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r#"\.([“«"]),?\s+((?:{SAGEN})\p{{Ll}}*)\s+(ich|du|er|sie|es|wir|man|der|die|das|sein|seine|ihr|ihre|mein|meine|ein|eine|\p{{Lu}}\p{{Ll}}+)\b"#)).unwrap());
static KOMMA_INNEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r#",([“«"])\s+((?:{SAGEN})\p{{Ll}}*)\s"#)).unwrap());
/// Zeichen bei wörtlicher Rede: „Komm“, sagte er. „Komm!“, rief sie.
pub(crate) fn speech(text: &str, out: &mut Raw) {
    let pos = |b: usize| text[..b].chars().count();
    let mut belegt: Vec<usize> = vec![];
    for (r, id, msg) in [(&*PUNKT, "REDE_PUNKT", "Folgt auf die wörtliche Rede „sagte er“, fällt ihr Punkt weg. Nach dem Schlusszeichen steht ein Komma."), (&*KOMMA_INNEN, "REDE_KOMMA", "Das Komma gehört hinter das Schlusszeichen."), (&*OHNE, "REDE_KOMMA", "Nach der wörtlichen Rede steht vor dem Begleitsatz ein Komma.")] {
        for c in r.captures_iter(text) {
            let q = c.get(1).unwrap();
            if belegt.contains(&q.start()) {
                continue;
            }
            // Gerade Anführungszeichen können auch eine Rede öffnen
            if &c[1] == "\"" && text[..q.start()].matches('"').count() % 2 == 0 {
                continue;
            }
            let vor = text[..q.start()].chars().next_back().unwrap_or(' ');
            // Kein Satz, nur ein Wort in Anführungszeichen: „das Wort „Haus“ sagt er oft“
            let auf = text[..q.start()].rfind(['„', '»', '"']).unwrap_or(0);
            let davor = text[..auf].trim_end();
            let satz = davor.is_empty() || davor.ends_with([':', '.', '!', '?', '…', ',', '“', '«', '–']);
            if !satz || vor == ' ' {
                continue;
            }
            belegt.push(q.start());
            let a = c.get(0).unwrap().start();
            let e = q.end() + if text[q.end()..].starts_with(',') { 1 } else { 0 };
            out.push((pos(a), pos(e), msg.into(), vec![format!("{},", &c[1])], id.into()));
        }
    }
}
