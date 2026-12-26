//! Steckbrief eines Buchs: Zahlen, die sich zwischen Büchern vergleichen lassen. Alles je Stück addierbar, damit nur Geändertes neu gerechnet wird.
use crate::{analyze, dialogue_blocks, dialogue_ranges, sentences, set, sprache, syllables, Opts};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
use unicode_segmentation::UnicodeSegmentation;

/// Trennt Szenen innerhalb eines Kapitels.
pub const SZENE: &str = "***";
/// So viele Punkte hat jede Kurve über das ganze Buch.
pub const PUNKTE: usize = 40;

const SEHEN_DE: &str = "sehen schauen blicken gucken starren spähen blinzeln leuchten glänzen glitzern funkeln schimmern flackern strahlen scheinen Farbe farbig bunt rot blau grün gelb schwarz weiß grau braun rosa violett golden silbern hell dunkel finster Licht Schatten Schein Glanz blass bleich grell matt durchsichtig Dämmerung";
const HOEREN_DE: &str = "hören lauschen horchen klingen tönen schallen dröhnen donnern krachen knallen klopfen pochen rascheln rauschen knistern knarren quietschen summen brummen zischen flüstern murmeln schreien rufen pfeifen läuten klirren poltern Geräusch Lärm Klang Ton Stille Stimme laut leise still Echo Schrei Knall Schuss";
const RIECHEN_DE: &str = "riechen duften stinken schnuppern Geruch Duft Gestank Parfüm Aroma modrig muffig rauchig würzig Rauch Moder Schweiß";
const SCHMECKEN_DE: &str = "schmecken kosten lecken kauen schlucken süß sauer salzig bitter scharf Geschmack Zunge köstlich fade herb Honig Salz Zucker";
const FUEHLEN_DE: &str = "fühlen spüren tasten berühren streicheln frieren schwitzen zittern brennen stechen jucken kribbeln warm kalt heiß kühl eisig nass feucht trocken weich hart rau glatt spitz stumpf klebrig samtig Haut Kälte Wärme Hitze Schmerz Gänsehaut";
const SEHEN_EN: &str = "see look watch stare glance gaze peer glimpse shine gleam glitter glow flicker sparkle color colour bright dark red blue green yellow black white grey gray brown pink purple golden silver light shadow pale dim glare dusk";
const HOEREN_EN: &str = "hear listen sound ring thunder crash bang knock rustle rattle creak squeak hum buzz hiss whisper murmur shout scream whistle noise silence voice loud quiet silent echo cry roar click thud clatter";
const RIECHEN_EN: &str = "smell sniff stink reek scent odor odour perfume aroma stench musty smoky fragrant fragrance smoke whiff";
const SCHMECKEN_EN: &str = "taste lick chew swallow sip sweet sour salty bitter spicy flavor flavour tongue delicious bland honey salt sugar";
const FUEHLEN_EN: &str = "feel touch stroke freeze sweat shiver tremble burn sting itch tingle warm cold hot cool icy wet damp dry soft hard rough smooth sharp sticky skin chill heat pain ache goosebumps";
const DENKEN_DE: &str = "denken glauben wissen meinen verstehen begreifen erkennen merken überlegen vermuten ahnen fragen zweifeln entscheiden erinnern vergessen hoffen fürchten wollen müssen Grund Ursache Frage Gedanke Idee Wahrheit Geheimnis Zweifel Erinnerung vielleicht weil warum weshalb deshalb darum obwohl wenn falls";
const DENKEN_EN: &str = "think believe know mean understand realize realise recognize notice consider suppose guess wonder doubt decide remember forget hope fear want must reason cause question thought idea truth secret memory maybe perhaps because why therefore although if whether";
const ZEIT_DE: &str = "Weihnachten Weihnacht Ostern Pfingsten Silvester Neujahr Heiligabend Frühjahr Morgen Vormittag Mittag Nachmittag Abend Nacht Mitternacht Uhr Tag Tage Woche Wochen Monat Monate Jahr Jahre Jahren Stunde Stunden Minute Minuten Montag Dienstag Mittwoch Donnerstag Freitag Samstag Sonnabend Sonntag Frühling Sommer Herbst Winter Januar Februar März April Mai Juni Juli August September Oktober November Dezember gestern heute damals einst";
const ZEIT_EN: &str = "morning noon afternoon evening night midnight o'clock day days week weeks month months year years hour hours minute minutes Monday Tuesday Wednesday Thursday Friday Saturday Sunday spring summer autumn fall winter January February March April May June July August September October November December yesterday today once";
const SAGEN_DE: &str = "sagte sagten sagt sage fragte fragten fragt antwortete antworteten antwortet meinte meinten meint";
const SAGEN_EN: &str = "said says say asked asks answered answers";
const PRAET_DE: &str = "war waren warst hatte hatten hattest wurde wurden konnte konnten musste mussten sollte sollten wollte wollten durfte durften mochte mochten wusste wussten ging gingen kam kamen sah sahen gab gaben nahm nahmen lag lagen stand standen saß saßen fand fanden hielt hielten ließ ließen blieb blieben rief riefen trat traten schien schienen zog zogen sprach sprachen lief liefen fuhr fuhren trug trugen fiel fielen schlug schlugen schrieb schrieben begann begannen hing hingen verlor schwieg schwiegen griff griffen warf warfen brachte dachte kannte nannte rannte";
const PRAES_DE: &str = "ist sind bin bist seid hat haben habe hast wird werden werde kann können kannst muss müssen musst soll sollen will wollen willst darf dürfen mag mögen weiß wissen geht kommt sieht gibt nimmt liegt steht sitzt findet hält lässt bleibt";
const PRAET_EN: &str = "was were had did said went came saw took got made knew thought felt found left stood sat told gave kept held heard began ran brought became spoke fell led wrote lost met sent spent grew drew threw rose lay broke drove wore won caught could would";
const PRAES_EN: &str = "is are am has have do does says goes comes sees takes gets makes knows thinks feels finds stands sits tells gives keeps holds hears can will";

struct Listen {
    sinne: [HashSet<String>; 5],
    denken: HashSet<String>,
    zeit: HashSet<&'static str>,
    sagen: HashSet<&'static str>,
    sprechen: HashSet<&'static str>,
    praet: HashSet<&'static str>,
    praes: HashSet<&'static str>,
    wert: HashMap<String, f32>,
}
fn listen(de: bool) -> &'static Listen {
    static L: [OnceLock<Listen>; 2] = [OnceLock::new(), OnceLock::new()];
    L[de as usize].get_or_init(|| {
        let low = |s: &str| s.split_whitespace().map(|w| w.to_lowercase()).collect::<HashSet<_>>();
        let wert = sprache::read(if de { "de.wertung" } else { "en.wertung" }).map(|b| String::from_utf8_lossy(&b).lines().filter_map(|l| l.split_once('\t')).filter_map(|(w, v)| Some((w.to_lowercase(), v.trim().parse().ok()?))).collect()).unwrap_or_default();
        Listen {
            sinne: if de { [low(SEHEN_DE), low(HOEREN_DE), low(RIECHEN_DE), low(SCHMECKEN_DE), low(FUEHLEN_DE)] } else { [low(SEHEN_EN), low(HOEREN_EN), low(RIECHEN_EN), low(SCHMECKEN_EN), low(FUEHLEN_EN)] },
            denken: low(if de { DENKEN_DE } else { DENKEN_EN }),
            zeit: set(if de { ZEIT_DE } else { ZEIT_EN }),
            sagen: set(if de { SAGEN_DE } else { SAGEN_EN }),
            sprechen: set(if de { crate::lists::SAID_DE } else { crate::lists::SAID_EN }),
            praet: set(if de { PRAET_DE } else { PRAET_EN }),
            praes: set(if de { PRAES_DE } else { PRAES_EN }),
            wert,
        }
    })
}

/// Ein Absatz auf dem Weg durch das Buch: Wörter, Sätze, Wörter in Rede, Stimmung, Bühne, Handlung, Denken.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default)]
pub struct Abs(pub u32, pub u32, pub u32, pub f32, pub u32, pub u32, pub u32);

/// Zahlen eines Kapitels oder einer Szene.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Teil {
    pub titel: String,
    pub w: u32,
    pub lens: Vec<u16>,
    pub abs: Vec<Abs>,
    pub szenen: Vec<u32>,
    /// Zähler, siehe `N`
    pub n: Vec<u32>,
    /// Alle Wörter als Prüfsumme, für Wortschatz und Tempo; Inhaltswörter tragen das oberste Bit
    pub tok: Vec<u32>,
    pub anfang: u8,
    pub ende: u8,
}
/// Platz der Zähler in `Teil::n`.
pub enum N { Frage, Ausruf, Adj, Adv, Verb, Nomen, Sehen, Hoeren, Riechen, Schmecken, Fuehlen, Ich, Er, Praet, Praes, Sagen, Sprechen, Silben, Lang, Zeichen, Passiv, Filter, Fuell, Nominal, Phrase, Wieder, Erzaehlt, Ende }
/// Womit ein Kapitel anfängt oder aufhört.
/// Nur, was sich sicher erkennen lässt. Ob ein Satz mit einer Figur oder einem Bild beginnt, liest ein Mensch besser.
pub const ARTEN: [&str; 6] = ["leer", "rede", "frage", "kurz", "zeit", "erzaehlt"];
/// Zählt hoch, wenn sich die Messung ändert: Ältere Steckbriefe werden dann neu gerechnet.
pub const MASS: u32 = 3;

fn praeterit(de: bool, l: &Listen, d: &sprache::Sprache, low: &str) -> Option<bool> {
    if l.praet.contains(low) { return Some(true); }
    if l.praes.contains(low) { return Some(false); }
    let lem = d.lemma(low)?.to_lowercase();
    if de {
        if low == lem { return Some(false); }
        let st = lem.strip_suffix("en").or(lem.strip_suffix('n')).unwrap_or(&lem);
        for e in ["te", "ten", "test", "tet", "ete", "eten", "etest", "etet"] {
            if low.strip_suffix(e) == Some(st) { return Some(true); }
        }
        for e in ["e", "st", "t", "et", "est"] {
            if low.strip_suffix(e) == Some(st) { return Some(false); }
        }
        // starkes Verb: Stamm verändert, ohne Gegenwartsendung
        if !low.ends_with('t') && !low.ends_with('e') { return Some(true); }
        None
    } else if low == lem || low.ends_with('s') { Some(false) } else { Some(true) }
}
fn art(s: &str, l: &Listen, d: Option<&sprache::Sprache>, dlg: bool) -> u8 {
    let w: Vec<&str> = s.unicode_words().collect();
    if w.is_empty() { return 0; }
    if dlg { return 1; }
    if s.trim_end_matches(['“', '”', '"', '«', '»', '’', ' ']).ends_with('?') { return 2; }
    // Die Zeit steht vorn: „Am nächsten Morgen“, „Eine Stunde später“, „Es war Freitag“
    let _ = d;
    if w.iter().take(5).any(|x| l.zeit.contains(x)) { return 4; }
    if w.len() <= 6 { return 3; }
    5
}
/// Zu welchem Sinn gehört das Wort? 0 Sehen, 1 Hören, 2 Riechen, 3 Schmecken, 4 Fühlen.
pub fn sinn(w: &str, de: bool) -> Option<u8> {
    let low = w.to_lowercase();
    let lem = sprache::get(de).and_then(|d| d.lemma(w)).map(|x| x.to_lowercase());
    listen(de).sinne.iter().position(|m| m.contains(&low) || lem.as_ref().is_some_and(|l| m.contains(l))).map(|x| x as u8)
}
fn hash(w: &str) -> u32 { sprache::hash(9, w, "") & 0x7fff_ffff }

/// `genau`: auch die Stilprüfung zählen (dauert länger).
pub fn teil(titel: &str, blocks: &[String], lang: &str, genau: bool) -> Teil {
    let de = !lang.starts_with("en");
    let l = listen(de);
    let data = sprache::get(de).filter(|_| lang.is_empty() || lang.starts_with("de") || !de);
    let mut o = Teil { titel: titel.into(), n: vec![0; N::Ende as usize], ..Default::default() };
    let mut sz = 0u32;
    let text: Vec<String> = blocks.iter().filter(|b| b.as_str() != SZENE && !b.trim().is_empty()).cloned().collect();
    let reden = dialogue_blocks(blocks);
    for (bi, b) in blocks.iter().enumerate() {
        if b == SZENE {
            if sz > 0 { o.szenen.push(sz); }
            sz = 0;
            continue;
        }
        if b.trim().is_empty() { continue; }
        let dl = &reden[bi];
        let mut a = Abs::default();
        for (s, e) in sentences(b) {
            let sent = &b[s..e];
            let ws: Vec<(usize, &str)> = sent.unicode_word_indices().collect();
            if ws.is_empty() { continue; }
            // Satzzeichen gehen mit, der Wortartenleser braucht die Kommas
            let mut raw: Vec<&str> = vec![];
            let mut at: Vec<usize> = vec![];
            let mut p = 0;
            for (i, w) in &ws {
                if sent[p..*i].contains([',', ';', ':']) { raw.push(","); }
                at.push(raw.len());
                raw.push(w);
                p = i + w.len();
            }
            let tags = data.map(|d| d.tag(&raw));
            a.1 += 1;
            o.lens.push(ws.len().min(u16::MAX as usize) as u16);
            // Auch die Frage in der Rede zählt: „Wer ist da?“, fragte er.
            o.n[N::Frage as usize] += sent.contains('?') as u32;
            o.n[N::Ausruf as usize] += sent.contains('!') as u32;
            let mut neg = 0;
            for (k, (i, w)) in ws.iter().enumerate() {
                let dlg = dl.iter().any(|d| s + i >= d.0 && s + i < d.1);
                let low = w.to_lowercase();
                let tag = tags.as_ref().map(|t| t[at[k]]).unwrap_or(255);
                a.0 += 1;
                let zeichen = w.chars().count() as u32;
                o.n[N::Zeichen as usize] += zeichen;
                if zeichen > 6 { o.n[N::Lang as usize] += 1; }
                o.n[N::Silben as usize] += syllables(w, de) as u32;
                let lem = if matches!(tag, 0 | 2..=7) { data.and_then(|d| d.lemma(w)).unwrap_or_else(|| low.clone()).to_lowercase() } else { low.clone() };
                let inhalt = matches!(tag, 0 | 2 | 3 | 5 | 6 | 7);
                o.tok.push(hash(if inhalt { &lem } else { &low }) | if inhalt { 1 << 31 } else { 0 });
                if dlg { a.2 += 1; } else { o.n[N::Erzaehlt as usize] += 1; }
                match tag {
                    0 => o.n[N::Nomen as usize] += 1,
                    2 | 3 => o.n[N::Adj as usize] += 1,
                    4 => o.n[N::Adv as usize] += 1,
                    5..=7 => o.n[N::Verb as usize] += 1,
                    _ => {}
                }
                if matches!(tag, 11 | 13) { a.4 += 1; }
                if matches!(tag, 12 | 8..=10 | 14 | 15) || matches!(low.as_str(), "nicht" | "kein" | "keine" | "nie" | "not" | "never" | "no") { a.5 += 1; }
                if l.denken.contains(&lem) || l.denken.contains(&low) { a.6 += 1; }
                for (q, m) in l.sinne.iter().enumerate() {
                    if m.contains(&lem) || m.contains(&low) { o.n[N::Sehen as usize + q] += 1; }
                }
                if !dlg {
                    if de && matches!(low.as_str(), "ich" | "mich" | "mir" | "mein" | "meine" | "meinen" | "meinem" | "meiner") || !de && matches!(low.as_str(), "i" | "me" | "my" | "mine" | "myself") { o.n[N::Ich as usize] += 1; }
                    if de && matches!(low.as_str(), "er" | "sie" | "ihn" | "ihm" | "sein" | "seine" | "seinen" | "seinem" | "seiner" | "ihr" | "ihre" | "ihren" | "ihrem" | "ihrer") || !de && matches!(low.as_str(), "he" | "she" | "him" | "her" | "his" | "hers") { o.n[N::Er as usize] += 1; }
                    if matches!(tag, 5 | 8) || tag == 255 {
                        match data.and_then(|d| praeterit(de, l, d, &low)) { Some(true) => o.n[N::Praet as usize] += 1, Some(false) => o.n[N::Praes as usize] += 1, None => {} }
                    }
                    if l.sagen.contains(low.as_str()) { o.n[N::Sagen as usize] += 1; } else if l.sprechen.contains(low.as_str()) { o.n[N::Sprechen as usize] += 1; }
                }
                // Stimmung: ein „nicht“ kurz davor dreht das Vorzeichen, aber schwächer
                if matches!(low.as_str(), "nicht" | "kein" | "keine" | "keinen" | "keiner" | "nie" | "niemals" | "ohne" | "not" | "never" | "no" | "without" | "n't") || low.ends_with("n't") || low.ends_with("n’t") { neg = 4; }
                if let Some(v) = l.wert.get(&lem).or_else(|| l.wert.get(&low)) { a.3 += if neg > 0 { -0.6 * v } else { *v }; }
                neg -= (neg > 0) as i32;
            }
        }
        if a.0 == 0 { continue; }
        o.w += a.0;
        sz += a.0;
        o.abs.push(a);
    }
    if sz > 0 { o.szenen.push(sz); }
    let r = if genau { analyze(&text, &Opts { lang: lang.into(), level: 2, ..Default::default() }).findings } else { vec![] };
    for f in &r {
        let k = match f.cat { "passiv" => N::Passiv, "filterwort" => N::Filter, "fuellwort" => N::Fuell, "nominalstil" => N::Nominal, "phrase" => N::Phrase, "wiederholung" => N::Wieder, _ => continue };
        o.n[k as usize] += 1;
    }
    let rede = |b: &str, last: bool| { let d = dialogue_ranges(b); if last { d.last().is_some_and(|x| b.len() - x.1 < 40) } else { d.first().is_some_and(|x| x.0 < 2) } };
    if let Some(b) = text.first() { let s = sentences(b); o.anfang = s.first().map_or(0, |x| art(&b[x.0..x.1], l, data, rede(b, false))); }
    if let Some(b) = text.last() { let s = sentences(b); o.ende = s.last().map_or(0, |x| art(&b[x.0..x.1], l, data, rede(b, true))); }
    o
}

impl Teil {
    /// Szenen zu einem Kapitel zusammenlegen.
    pub fn plus(&mut self, o: &Teil) {
        if o.w == 0 { return; }
        if self.w == 0 { let t = std::mem::take(&mut self.titel); *self = o.clone(); self.titel = t; return; }
        self.w += o.w;
        self.lens.extend(&o.lens);
        self.abs.extend(&o.abs);
        self.szenen.extend(&o.szenen);
        self.tok.extend(&o.tok);
        self.n.iter_mut().zip(&o.n).for_each(|(a, b)| *a += b);
        self.ende = o.ende;
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Profil {
    /// Kennzahlen mit Namen, siehe `app/src/lernen.ts`
    pub z: HashMap<String, f64>,
    /// Kurven über das ganze Buch, je 40 Punkte
    pub rede: Vec<f32>,
    pub satz: Vec<f32>,
    pub stimmung: Vec<f32>,
    pub tempo: Vec<f32>,
    /// Stellen (0 bis 1), an denen die Stimmung kippt
    pub wenden: Vec<f32>,
    /// Bühne, Handlung und Denken in fünf Fünfteln, in Prozent
    pub bogen: [Vec<f32>; 3],
    /// Länge der Kapitel in Wörtern
    pub kapitel: Vec<u32>,
    /// Verteilung der Satzlängen: 1–5, 6–10, … 46–50, mehr
    pub saetze: Vec<f32>,
    pub anfaenge: Vec<u32>,
    pub enden: Vec<u32>,
}
fn median(v: &mut [u32]) -> f64 {
    if v.is_empty() { return 0.0; }
    v.sort_unstable();
    if v.len() % 2 == 1 { v[v.len() / 2] as f64 } else { (v[v.len() / 2 - 1] + v[v.len() / 2]) as f64 / 2.0 }
}
fn glatt(v: &[f32], r: usize) -> Vec<f32> {
    (0..v.len()).map(|i| { let s = &v[i.saturating_sub(r)..(i + r + 1).min(v.len())]; s.iter().sum::<f32>() / s.len() as f32 }).collect()
}
/// Wendepunkte: Spitzen und Täler, die deutlich aus der Kurve ragen.
fn wenden(v: &[f32]) -> Vec<f32> {
    if v.len() < 8 { return vec![]; }
    let m = v.iter().sum::<f32>() / v.len() as f32;
    let sd = (v.iter().map(|x| (x - m).powi(2)).sum::<f32>() / v.len() as f32).sqrt();
    if sd < 1e-6 { return vec![]; }
    let mut o = vec![];
    let (mut hi, mut lo, mut up) = ((0, v[0]), (0, v[0]), None::<bool>);
    for (i, x) in v.iter().enumerate() {
        if *x > hi.1 { hi = (i, *x); }
        if *x < lo.1 { lo = (i, *x); }
        if up != Some(false) && hi.1 - x > 1.1 * sd {
            if hi.0 > 0 { o.push(hi.0); }
            up = Some(false);
            lo = (i, *x);
        } else if up != Some(true) && x - lo.1 > 1.1 * sd {
            if lo.0 > 0 { o.push(lo.0); }
            up = Some(true);
            hi = (i, *x);
        }
    }
    o.dedup();
    o.into_iter().map(|i| (i as f32 + 0.5) / v.len() as f32).collect()
}
/// Aus den Stücken das ganze Buch.
pub fn profil(t: &[Teil], lang: &str) -> Profil {
    let de = !lang.starts_with("en");
    let mut o = Profil::default();
    let w: f64 = t.iter().map(|x| x.w as f64).sum();
    if w < 1.0 { return o; }
    let sum = |k: N| { let k = k as usize; t.iter().map(|x| x.n.get(k).copied().unwrap_or(0) as f64).sum::<f64>() };
    let lens: Vec<u16> = t.iter().flat_map(|x| x.lens.iter().copied()).collect();
    let ns = lens.len().max(1) as f64;
    let abs: Vec<Abs> = t.iter().flat_map(|x| x.abs.iter().copied()).collect();
    let tok: Vec<u32> = t.iter().flat_map(|x| x.tok.iter().copied()).collect();
    let erz = sum(N::Erzaehlt).max(1.0);
    let mut z = |k: &str, v: f64| { o.z.insert(k.into(), (v * 100.0).round() / 100.0); };
    z("laenge", w);
    let voll: Vec<&Teil> = t.iter().filter(|x| x.w >= 60).collect();
    z("kapitel", voll.len() as f64);
    // Ein einziges Kapitel heißt meist nur: Die Datei kennt keine
    if voll.len() >= 3 { z("kapitel_laenge", median(&mut voll.iter().map(|x| x.w).collect::<Vec<_>>())); }
    let mut sz: Vec<u32> = t.iter().flat_map(|x| x.szenen.iter().copied()).filter(|x| *x >= 60).collect();
    if sz.len() >= 3 { z("szene_laenge", median(&mut sz)); }
    z("absatz", w / abs.len().max(1) as f64);
    let ms = w / ns;
    z("satz", ms);
    z("satz_kurz", lens.iter().filter(|x| **x <= 5).count() as f64 / ns * 100.0);
    z("satz_lang", lens.iter().filter(|x| **x >= 30).count() as f64 / ns * 100.0);
    z("rhythmus", lens.windows(2).map(|x| (x[0] as f64 - x[1] as f64).abs()).sum::<f64>() / (ns - 1.0).max(1.0) / ms * 100.0);
    let rede = abs.iter().map(|x| x.2 as f64).sum::<f64>();
    z("rede", rede / w * 100.0);
    z("frage", sum(N::Frage) / ns * 100.0);
    z("ausruf", sum(N::Ausruf) / ns * 100.0);
    for (k, n) in [("adjektive", N::Adj), ("adverbien", N::Adv), ("verben", N::Verb), ("nomen", N::Nomen), ("sehen", N::Sehen), ("hoeren", N::Hoeren), ("riechen", N::Riechen), ("schmecken", N::Schmecken), ("fuehlen", N::Fuehlen)] { z(k, sum(n) / w * 1000.0); }
    z("sinne", (sum(N::Sehen) + sum(N::Hoeren) + sum(N::Riechen) + sum(N::Schmecken) + sum(N::Fuehlen)) / w * 1000.0);
    for (k, n) in [("passiv", N::Passiv), ("filter", N::Filter), ("fuell", N::Fuell), ("nominal", N::Nominal), ("phrase", N::Phrase), ("wieder", N::Wieder)] { z(k, sum(n) / erz * 1000.0); }
    let (ich, er) = (sum(N::Ich), sum(N::Er));
    z("ich", ich / (ich + er).max(1.0) * 100.0);
    let (pt, ps) = (sum(N::Praet), sum(N::Praes));
    z("praesens", ps / (pt + ps).max(1.0) * 100.0);
    let (sg, sp) = (sum(N::Sagen), sum(N::Sprechen));
    z("sagte", sg / (sg + sp).max(1.0) * 100.0);
    z("wortlaenge", sum(N::Zeichen) / w);
    let sy = sum(N::Silben) / w;
    z("lesbar", if de { 180.0 - ms - 58.5 * sy } else { 206.835 - 1.015 * ms - 84.6 * sy });
    z("lix", ms + sum(N::Lang) / w * 100.0);
    // Wortschatz: verschiedene Wörter in einem Fenster von 500, damit lange Bücher nicht schlechter abschneiden
    const F: usize = 500;
    if tok.len() >= F {
        let mut c: HashMap<u32, u32> = HashMap::new();
        let (mut su, mut k) = (0.0, 0.0);
        for (i, x) in tok.iter().enumerate() {
            *c.entry(*x).or_default() += 1;
            if i >= F { let y = tok[i - F]; let e = c.get_mut(&y).unwrap(); *e -= 1; if *e == 0 { c.remove(&y); } }
            if i + 1 >= F && (i + 1 - F) % 50 == 0 { su += c.len() as f64 / F as f64; k += 1.0; }
        }
        z("wortschatz", su / k * 100.0);
    }
    // Kurven
    let mut b = vec![Abs::default(); PUNKTE];
    let mut pos = 0.0;
    for a in &abs {
        let i = (((pos + a.0 as f64 / 2.0) / w * PUNKTE as f64) as usize).min(PUNKTE - 1);
        let x = &mut b[i];
        *x = Abs(x.0 + a.0, x.1 + a.1, x.2 + a.2, x.3 + a.3, x.4 + a.4, x.5 + a.5, x.6 + a.6);
        pos += a.0 as f64;
    }
    let lauf = |f: &dyn Fn(&Abs) -> f32| { let mut v: Vec<f32> = vec![]; for x in &b { v.push(if x.0 == 0 { v.last().copied().unwrap_or(0.0) } else { f(x) }); } v };
    let rund = |v: Vec<f32>| v.into_iter().map(|x| (x * 100.0).round() / 100.0).collect::<Vec<f32>>();
    let st = glatt(&lauf(&|x| x.3 / x.0 as f32 * 100.0), 2);
    z("stimmung", abs.iter().map(|x| x.3 as f64).sum::<f64>() / w * 100.0);
    if w >= 5000.0 { o.wenden = wenden(&st); o.z.insert("wenden".into(), o.wenden.len() as f64); }
    o.stimmung = rund(st);
    o.rede = rund(glatt(&lauf(&|x| x.2 as f32 / x.0 as f32 * 100.0), 1));
    o.satz = rund(glatt(&lauf(&|x| x.0 as f32 / x.1.max(1) as f32), 1));
    for q in 0..5 {
        let mut x = Abs::default();
        for a in &b[q * PUNKTE / 5..(q + 1) * PUNKTE / 5] { x = Abs(x.0 + a.0, 0, 0, 0.0, x.4 + a.4, x.5 + a.5, x.6 + a.6); }
        let n = x.0.max(1) as f32 / 100.0;
        o.bogen[0].push((x.4 as f32 / n * 100.0).round() / 100.0);
        o.bogen[1].push((x.5 as f32 / n * 100.0).round() / 100.0);
        o.bogen[2].push((x.6 as f32 / n * 100.0).round() / 100.0);
    }
    // Tempo: wie stark sich die Inhaltswörter von einem Stück zum nächsten ändern
    let inh: Vec<u32> = tok.iter().copied().filter(|x| x >> 31 == 1).collect();
    let st: Vec<HashMap<u32, f32>> = inh.chunks(150).filter(|c| c.len() >= 100).map(|c| { let mut m = HashMap::new(); for x in c { *m.entry(*x).or_insert(0.0) += 1.0; } m }).collect();
    if st.len() >= 6 {
        let mut df: HashMap<u32, f32> = HashMap::new();
        for m in &st { for k in m.keys() { *df.entry(*k).or_default() += 1.0; } }
        let idf = |k: &u32| (st.len() as f32 / df[k]).ln();
        let norm: Vec<f32> = st.iter().map(|m| m.iter().map(|(k, v)| (v * idf(k)).powi(2)).sum::<f32>().sqrt().max(1e-6)).collect();
        let d: Vec<f32> = (1..st.len()).map(|i| 100.0 * (1.0 - st[i].iter().map(|(k, v)| st[i - 1].get(k).map_or(0.0, |x| x * v * idf(k).powi(2))).sum::<f32>() / norm[i] / norm[i - 1])).collect();
        o.z.insert("tempo".into(), (d.iter().sum::<f32>() / d.len() as f32 * 10.0).round() as f64 / 10.0);
        let g = glatt(&d, (d.len() / 30).max(1));
        o.tempo = rund((0..PUNKTE).map(|i| g[(i * g.len() / PUNKTE).min(g.len() - 1)]).collect());
    }
    o.kapitel = voll.iter().map(|x| x.w).collect();
    let mut h = vec![0f32; 11];
    for x in &lens { h[((*x as usize).saturating_sub(1) / 5).min(10)] += 1.0; }
    o.saetze = h.into_iter().map(|x| (x as f64 / ns * 1000.0).round() as f32 / 10.0).collect();
    o.anfaenge = (0..ARTEN.len()).map(|k| voll.iter().filter(|x| x.anfang as usize == k).count() as u32).collect();
    o.enden = (0..ARTEN.len()).map(|k| voll.iter().filter(|x| x.ende as usize == k).count() as u32).collect();
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    fn v(s: &[&str]) -> Vec<String> { s.iter().map(|x| x.to_string()).collect() }
    #[test]
    fn zaehlt_richtig() {
        let t = teil("Eins", &v(&["„Wer ist da?“, fragte er leise.", "Es roch nach Rauch. Ich ging zur Tür und hörte die Schritte.", SZENE, "Am Abend war das Haus still. Sie lachte glücklich."]), "de", true);
        assert_eq!(t.szenen.len(), 2);
        assert_eq!(ARTEN[t.anfang as usize], "rede");
        assert_eq!(t.n[N::Frage as usize], 1, "{:?}", t.lens);
        assert!(t.n[N::Riechen as usize] >= 1 && t.n[N::Hoeren as usize] >= 2, "{:?}", t.n);
        assert!(t.n[N::Praet as usize] >= 4 && t.n[N::Praes as usize] <= 1, "{:?}", t.n);
        assert!(t.abs.last().unwrap().3 > 1.0);
        let e = teil("One", &v(&["She walks to the door and opens it. It is not good.", "Why?"]), "en", true);
        assert!(e.n[N::Praes as usize] >= 3 && e.n[N::Praet as usize] == 0, "{:?}", e.n);
        assert!(e.abs[0].3 < 0.0);
        assert_eq!(ARTEN[e.ende as usize], "frage");
    }
    #[test]
    fn stuecke_ergeben_das_ganze() {
        let a: Vec<String> = (0..60).map(|i| format!("Der Müller ging am Tag {i} über die Brücke. Er sah das Wasser und dachte an seine Tochter. „Komm“, sagte sie.")).collect();
        let p = profil(&[teil("a", &a[..30], "de", true), teil("b", &a[30..], "de", true)], "de");
        assert_eq!(p.kapitel.len(), 2);
        assert!((p.z["satz"] - 7.0).abs() < 1.5, "{:?}", p.z);
        assert!(p.z["sagte"] == 100.0 && p.z["rede"] > 2.0 && p.rede.len() == PUNKTE);
        assert!((p.saetze.iter().sum::<f32>() - 100.0).abs() < 1.0);
    }
    #[test]
    fn kippen() {
        let v: Vec<f32> = (0..40).map(|i| (i as f32 / 40.0 * std::f32::consts::TAU * 2.0).sin()).collect();
        assert_eq!(wenden(&v).len(), 3, "{:?}", wenden(&v));
        assert!(wenden(&[1.0; 40]).is_empty());
    }
}
