//! Rule-based style analysis. Recalculates each paragraph, separates narrative text and literal speech, rewrites nothing.
mod lists;
#[path = "profile.rs"]
pub mod profil;
#[path = "language.rs"]
pub mod sprache;
use lists::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Opts {
    pub lang: String,
    /// 1 loose, 2 normal, 3 strict
    pub level: u8,
    pub skip_dialogue: bool,
    pub off: Vec<String>,
    pub whitelist: Vec<String>,
    pub blacklist: Vec<String>,
    pub min_len: usize,
    pub window: usize,
    pub long_sentence: usize,
    /// Language of the notes: "de" or "en" empty as the book
    pub ui: String,
}
impl Default for Opts {
    fn default() -> Self {
        Opts { lang: "de".into(), level: 2, skip_dialogue: true, off: vec![], whitelist: vec![], blacklist: vec![], min_len: 4, window: 250, long_sentence: 0, ui: String::new() }
    }
}
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Finding {
    pub cat: &'static str,
    pub block: usize,
    /// UTF-16 positions in paragraph, matching the editor
    pub from: usize,
    pub to: usize,
    pub sev: u8,
    pub hint: String,
    /// Shared key for matching results.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub group: String,
    /// In the case of repetitions, the place before: paragraph, from, until
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vor: Option<(usize, usize, usize)>,
}
#[derive(Debug, Clone, Serialize, Default)]
pub struct Metrics {
    pub words: usize,
    pub sentences: usize,
    pub avg_sentence: f64,
    pub sentence_lengths: Vec<usize>,
    pub variance: f64,
    pub dialogue: f64,
    pub adjectives: f64,
    pub adverbs: f64,
    pub flesch: f64,
    pub fkgl: Option<f64>,
    pub fog: Option<f64>,
    pub wstf1: Option<f64>,
    pub wstf4: Option<f64>,
    pub lix: f64,
    pub counts: HashMap<String, usize>,
}
#[derive(Debug, Serialize, Default)]
pub struct Analysis {
    pub findings: Vec<Finding>,
    pub metrics: Metrics,
    /// Test density per paragraph (0 to 1) for the heatmap
    pub heat: Vec<f32>,
}

/// The 16 tests.
pub const CATEGORIES: [&str; 16] = ["fuellwort", "phrase", "wiederholung", "passiv", "partizip", "adjektiv", "adverb", "filterwort", "nominalstil", "gleichzeitigkeit", "satzlaenge", "rhythmus", "dialoganteil", "sprechverb", "haeufigkeit", "lesbarkeit"];

/// A word that was already there
#[derive(Clone)]
struct Frueher { st: String, wort: String, g: usize, n: usize, block: usize, from: usize, to: usize, noun: bool, teile: Vec<String>, satz: usize, kopf: (String, String), davor: String }
#[derive(Clone, Debug)]
struct Tok<'a> {
    t: &'a str,
    low: String,
    b: usize,
    from: usize,
    to: usize,
    dlg: bool,
    first: bool,
    /// Part of speech according to sprache::TAGS. A value of 255 indicates missing language data.
    tag: u8,
}

fn set(s: &str) -> HashSet<&str> {
    s.split_whitespace().collect()
}

/// A name or term in quotation marks ("Zum grünen Baum"), in the middle of the sentence: no speech.
fn nur_genannt(t: &str, s: usize, innen_bis: usize, e: usize) -> bool {
    let a = t[s..].chars().next().map_or(1, |c| c.len_utf8());
    let innen = &t[s + a..innen_bis];
    if innen.ends_with(['.', '!', '?', ',', '…', '–', ':', ';']) || innen.unicode_words().count() > 5 { return false; }
    let vor = t[..s].trim_end();
    let nach = t[e..].trim_start_matches(['“', '«', '”', '"']);
    // Before that the sentence must run, without a colon or comma, and then continue without a comma
    let Some(v) = vor.split_whitespace().last() else { return false };
    if vor.ends_with(['.', '!', '?', ':', ',', ';', '–', '—', '…', '“', '«', '”', '"', '»', '„']) { return false; }
    // "He said, "Yes, and he went, and there remains talk.
    let _ = v;
    if vor.split_whitespace().rev().take(4).any(|v| ["sagte", "sagt", "sage", "rief", "ruft", "rufen", "riefen", "fragte", "antwortete", "flüsterte", "murmelte", "schrie", "said", "says", "say", "asked", "cried", "whispered", "shouted", "yelled", "answered", "replied", "muttered"].contains(&v.to_lowercase().as_str())) { return false; }
    let n = nach.trim_start();
    let fertig = n.is_empty() || n.starts_with(['.', ',', ';', ':', ')', '!', '?']);
    fertig || nach.starts_with(' ') && n.starts_with(|c: char| c.is_alphabetic()) || nach.starts_with(['-', '’', '\''])
}

/// Literally speaking for many paragraphs. A speech that remains open at the end of the paragraph ("I went.¶Then I saw him.), continues in the next.
pub fn dialogue_blocks(b: &[String]) -> Vec<Vec<(usize, usize)>> {
    let mut o = Vec::with_capacity(b.len());
    let mut offen: Option<&'static [char]> = None;
    let auf = |c: char| matches!(c, '„' | '»' | '«' | '‚' | '›');
    for (i, t) in b.iter().enumerate() {
        let Some(zu) = offen.take() else { let (v, z) = reden(t); offen = z; o.push(v); continue };
        let erstes = |t: &str| t.char_indices().find(|(_, c)| zu.contains(c) || auf(*c));
        match erstes(t) {
            // Here it ends: Read the rest of the paragraph normally
            Some((p, c)) if zu.contains(&c) => {
                let e = p + c.len_utf8();
                let (v, z) = reden(&t[e..]);
                offen = z;
                o.push(std::iter::once((0, e)).chain(v.into_iter().map(|x| (x.0 + e, x.1 + e))).collect());
            }
            // No sign in this paragraph: Only if it really ends soon. Otherwise, only one closing sign is missing
            None if b[i + 1..].iter().take(12).find_map(|t| erstes(t)).is_some_and(|x| zu.contains(&x.1)) => { offen = Some(zu); o.push(vec![(0, t.len())]); }
            _ => { let (v, z) = reden(t); offen = z; o.push(v); }
        }
    }
    o
}
/// Literal speech per byte position: returns areas.
pub fn dialogue_ranges(t: &str) -> Vec<(usize, usize)> { reden(t).0 }
fn reden(t: &str) -> (Vec<(usize, usize)>, Option<&'static [char]>) {
    let mut v = vec![];
    let mut st: Option<(usize, &'static [char])> = None;
    let cs: Vec<(usize, char)> = t.char_indices().collect();
    for (i, (p, c)) in cs.iter().enumerate() {
        match st {
            None => {
                let prev = if i > 0 { cs[i - 1].1 } else { ' ' };
                let next = cs.get(i + 1).map(|x| x.1).unwrap_or(' ');
                let opening = !prev.is_alphanumeric() && !next.is_whitespace();
                st = match c {
                    '„' => Some((*p, &['“', '”', '"'])),
                    '»' if opening => Some((*p, &['«'])),
                    '«' if opening => Some((*p, &['»'])),
                    '“' if opening => Some((*p, &['”'])),
                    '"' if opening => Some((*p, &['"'])),
                    '‘' if opening => Some((*p, &['’'])),
                    _ => None,
                };
            }
            Some((s, close)) => {
                if close.contains(c) {
                    // Apostrophe in word is no end
                    if *c == '’' && cs.get(i + 1).is_some_and(|x| x.1.is_alphanumeric()) {
                        continue;
                    }
                    if !nur_genannt(t, s, *p, p + c.len_utf8()) {
                        v.push((s, p + c.len_utf8()));
                    }
                    st = None;
                }
            }
        }
    }
    if let Some((s, close)) = st {
        // Speech on several paragraphs: counts until end of paragraph
        if close != ['’'] {
            v.push((s, t.len()));
            // Just signs look the same in front and back, nothing can be continued
            return (v, (close != ['"']).then_some(close));
        }
    }
    (v, None)
}

pub fn sentences(t: &str) -> Vec<(usize, usize)> {
    let mut v = vec![];
    let mut s = 0;
    let cs: Vec<(usize, char)> = t.char_indices().collect();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i].1;
        if matches!(c, '.' | '!' | '?' | '…') {
            let mut j = i + 1;
            while j < cs.len() && matches!(cs[j].1, '.' | '!' | '?' | '…' | '“' | '”' | '«' | '»' | '"' | '’' | ')' | '‘' | '‹' | '›') {
                j += 1;
            }
            let end = cs.get(j).map(|x| x.0).unwrap_or(t.len());
            let after = t[end..].trim_start();
            let next = after.chars().next();
            let space = end == t.len() || t[end..].starts_with(char::is_whitespace);
            let word = t[s..cs[i].0 + c.len_utf8()].rsplit(|c: char| c.is_whitespace() || "(„»\"“".contains(c)).next().unwrap_or("").to_lowercase();
            let abbr = c == '.' && (ABBR.contains(&word.as_str()) || word.trim_end_matches('.').chars().all(|c| c.is_ascii_digit()) && !word.trim_end_matches('.').is_empty() && next.is_some_and(|n| !n.is_uppercase() || true) && word.len() <= 3 && next.is_some());
            let low = next.is_some_and(|n| n.is_lowercase());
            if space && !abbr && !low {
                v.push((s, end));
                s = end + (t[end..].len() - after.len());
                i = j;
                continue;
            }
            i = j;
            continue;
        }
        i += 1;
    }
    if !t[s.min(t.len())..].trim().is_empty() {
        v.push((s, t.len()));
    }
    v
}

/// Syllables about vowel groups, with rules for both languages.
pub fn syllables(w: &str, de: bool) -> usize {
    let w: Vec<char> = w.to_lowercase().chars().filter(|c| c.is_alphabetic()).collect();
    if w.is_empty() {
        return 0;
    }
    let v = |c: char| "aeiouyäöüáàâéèêëíìîïóòôúùû".contains(c);
    let mut n = 0;
    let mut i = 0;
    while i < w.len() {
        if v(w[i]) {
            n += 1;
            if de {
                // Twilight and stretching together, other vowel pairs separated (the-a-ter)
                let two: String = w[i..(i + 2).min(w.len())].iter().collect();
                if ["ei", "ai", "ey", "ay", "au", "eu", "äu", "ie", "aa", "ee", "oo", "ui", "ou"].contains(&two.as_str()) {
                    // -ie-n/-ie at the end after emphasis remains monosyllable (during)
                    i += 1;
                }
                if i > 0 && w[i] == 'u' && w[i - 1] == 'q' {
                    n -= 1;
                }
            } else {
                while i + 1 < w.len() && v(w[i + 1]) {
                    i += 1;
                }
            }
        }
        i += 1;
    }
    if !de {
        let s: String = w.iter().collect();
        if s.ends_with('e') && !s.ends_with("le") && n > 1 {
            n -= 1;
        }
        if s.ends_with("ed") && !s.ends_with("ted") && !s.ends_with("ded") && n > 1 {
            n -= 1;
        }
        if s.ends_with("es") && n > 1 && !["ses", "zes", "ches", "shes", "xes", "ges", "ces"].iter().any(|x| s.ends_with(x)) {
            n -= 1;
        }
    }
    n.max(1)
}

struct Lang {
    de: bool,
    stem: rust_stemmers::Stemmer,
    fill: HashMap<&'static str, u8>,
    filter: HashSet<&'static str>,
    sinne: HashSet<&'static str>,
    stark: HashSet<&'static str>,
    stumm: HashSet<&'static str>,
    laut: HashSet<&'static str>,
    simul: HashSet<&'static str>,
    said: HashSet<&'static str>,
    stop: HashSet<&'static str>,
    part: HashSet<&'static str>,
    sein: HashSet<&'static str>,
    adj: HashSet<&'static str>,
    adj_no: HashSet<&'static str>,
    adv: HashSet<&'static str>,
    weak: HashSet<&'static str>,
}
fn lang(de: bool) -> &'static Lang {
    use std::sync::OnceLock;
    static D: OnceLock<Lang> = OnceLock::new();
    static E: OnceLock<Lang> = OnceLock::new();
    let mk = || {
        let mut fill = HashMap::new();
        for (l, w) in (if de { FILL_DE } else { FILL_EN }).iter().rev() {
            for x in w.split_whitespace() {
                fill.insert(x, l.parse().unwrap());
            }
        }
        if de {
            for x in ["ein", "wenig"] {
                fill.remove(x);
            }
        }
        Lang {
            de,
            stem: rust_stemmers::Stemmer::create(if de { rust_stemmers::Algorithm::German } else { rust_stemmers::Algorithm::English }),
            fill,
            filter: set(if de { FILTER_DE } else { FILTER_EN }),
            sinne: set(if de { SINNE_DE } else { SINNE_EN }),
            stark: set(if de { FILL_STARK_DE } else { FILL_STARK_EN }),
            stumm: set(if de { STUMM_DE } else { STUMM_EN }),
            laut: set(if de { LAUT_DE } else { LAUT_EN }),
            simul: set(if de { SIMUL_DE } else { SIMUL_EN }),
            said: set(if de { SAID_DE } else { SAID_EN }),
            stop: set(if de { STOP_DE } else { STOP_EN }),
            part: set(if de { PART_IRR_DE } else { PART_IRR_EN }),
            sein: set(if de { SEIN_VERBS_DE } else { "" }),
            adj: set(if de { ADJ_DE } else { ADJ_EN }),
            adj_no: set(if de { ADJ_NO_DE } else { "only family early daily likely ugly lonely lovely friendly holy silly reply fly belly bully jelly ally rely apply supply july italy" }),
            adv: set(if de { MODAL_ADV_DE } else { "" }),
            weak: set(if de { WEAK_DE } else { "very extremely incredibly terribly awfully really" }),
        }
    };
    if de { D.get_or_init(mk) } else { E.get_or_init(mk) }
}
impl Lang {
    fn part_tok(&self, t: &Tok) -> bool {
        match t.tag {
            255 => self.is_part(&t.low),
            sprache::PART if self.de => self.is_part(&t.low) || t.low.ends_with('t') || t.low.ends_with("en") || t.low.ends_with("an"),
            sprache::PART => !t.low.ends_with("ing") && (self.is_part(&t.low) || sprache::get(false).and_then(|d| d.lemma(&t.low)).is_some_and(|x| x != t.low)),
            5 | 6 if self.de => self.is_part(&t.low),
            5 => self.is_part(&t.low) && !t.low.ends_with("ing"),
            // "Was closed, "what broken: often read as a quality that decides form
            sprache::ADJD | sprache::ADJ => self.is_part(&t.low),
            9 | 10 => false,
            _ => self.part.contains(t.low.as_str()) && t.tag != sprache::NOUN && t.tag != sprache::PROPN,
        }
    }
    fn is_part(&self, w: &str) -> bool {
        if self.part.contains(w) {
            return true;
        }
        if self.de {
            // tossed, signed: prefix before an irregular participle
            const SEP: [&str; 26] = ["zurück", "zusammen", "weiter", "herunter", "hinunter", "heraus", "hinaus", "herein", "hinein", "vorbei", "nach", "auf", "aus", "ein", "mit", "vor", "weg", "hin", "her", "los", "fest", "ab", "an", "zu", "um", "bei"];
            if SEP.iter().any(|p| w.strip_prefix(p).is_some_and(|r| r.starts_with("ge") && self.part.contains(r))) {
                return true;
            }
            if INSEP.iter().any(|p| w.strip_prefix(p).is_some_and(|r| self.part.contains(format!("ge{r}").as_str()))) {
                return true;
            }
            let n = w.chars().count();
            if n < 6 || self.sein.contains(w) {
                return self.sein.contains(w);
            }
            // ge...t, ...ge...t (picked), be/ver//er/zer-...t, ...iert
            (w.ends_with('t') && (w.starts_with("ge") || ["ab", "an", "auf", "aus", "bei", "ein", "mit", "nach", "vor", "weg", "zu", "um", "hin", "her", "los", "fest", "zurück", "zusammen"].iter().any(|p| w.starts_with(p) && w[p.len()..].starts_with("ge")))
                || w.ends_with("iert")
                || w.ends_with('t') && ["be", "ver", "er", "ent", "zer", "miss", "über", "unter"].iter().any(|p| w.starts_with(p) && w.len() > p.len() + 3))
                && !["gewalt", "gestalt", "gesicht", "gericht", "gewicht", "geschäft", "gebiet", "gebet", "bericht", "verlust", "gemacht", "geduldet"].contains(&w)
                || w == "gemacht"
                || (w.starts_with("ge") && w.ends_with("en") && ["gessen", "gegessen", "gebogen", "gehoben", "geboren", "gefangen", "gebaut", "gewaschen", "gesunken", "geschaffen", "gestorben", "geworden", "geraten", "gerufen"].contains(&w))
        } else {
            w.len() > 3 && w.ends_with("ed") && !["need", "seed", "speed", "bleed", "breed", "hundred", "indeed", "naked", "wicked", "sacred", "exceed", "feed"].contains(&w)
        }
    }
    /// The same is true of participle and basic form: "will be forgotten" can also be future.
    fn like_infinitive(&self, w: &str) -> bool {
        INSEP.iter().filter_map(|p| w.strip_prefix(p)).any(|r| ["gessen", "fallen", "halten", "lassen", "raten", "schlafen", "laufen", "fahren", "tragen", "schlagen", "fangen", "pfangen", "rufen", "stoßen", "geben", "lesen", "sehen", "treten", "messen", "fressen", "kommen", "laden", "waschen", "wachsen", "graben"].contains(&r))
    }
    fn is_adj(&self, t: &Tok) -> bool {
        let w = t.low.as_str();
        if t.tag != 255 {
            if !self.de && t.tag == sprache::ADJ && w.ends_with("ly") { return !self.fill.contains_key(w); }
            let known = (!self.de || !matches!(t.tag, sprache::NOUN | sprache::PROPN)) && self.adj.contains(w);
            return (known || matches!(t.tag, sprache::ADJ | sprache::ADJD)) && !self.adj_no.contains(w) && !self.stop.contains(w) && !self.fill.contains_key(w) && !w.chars().any(|c| c.is_numeric());
        }
        if self.de {
            if t.t.chars().next().is_some_and(|c| c.is_uppercase()) && !t.first {
                return false;
            }
            if self.adj_no.contains(w) || self.stop.contains(w) || self.fill.get(w).is_some() {
                return false;
            }
            for e in ["", "e", "en", "er", "es", "em"] {
                if let Some(b) = w.strip_suffix(e) {
                    if b.is_empty() {
                        continue;
                    }
                    if self.adj.contains(b) || b.chars().count() >= 5 && !self.adj_no.contains(b) && ["ig", "lich", "isch", "bar", "sam", "haft", "los", "voll", "reich"].iter().any(|s| b.ends_with(s)) {
                        return true;
                    }
                }
            }
            false
        } else {
            self.adj.contains(w) || w.len() > 4 && !self.adj_no.contains(w) && ["ful", "ous", "ish", "less", "ive", "able", "ible", "ical"].iter().any(|s| w.ends_with(s))
        }
    }
    fn is_adv(&self, t: &Tok) -> bool {
        let w = t.low.as_str();
        if t.tag != 255 && self.de && t.tag == sprache::ADJD && !self.stop.contains(w) {
            return true;
        }
        if t.tag == sprache::NOUN || t.tag == sprache::PROPN || !self.de && t.tag == sprache::ADJ {
            return false;
        }
        if self.de {
            self.adv.contains(w) || w.ends_with("weise") && w.len() > 8 && !t.t.starts_with(char::is_uppercase)
        } else {
            w.len() > 4 && w.ends_with("ly") && !self.adj_no.contains(w)
        }
    }
}

/// Look at one thing: only dialog, only verbs, set lengths in color. Delivered (paragraph, from, to, level) in UTF-16.
pub fn focus(blocks: &[String], code: &str, kind: &str) -> Vec<(usize, usize, usize, u8)> {
    let de = !code.starts_with("en");
    let l = lang(de);
    let data = sprache::get(de).filter(|_| code.is_empty() || code.starts_with("de") || !de);
    let mut out = vec![];
    let reden = dialogue_blocks(blocks);
    for (bi, text) in blocks.iter().enumerate() {
        let u = |b: usize| text[..b].encode_utf16().count();
        let mut put = |s: usize, e: usize, lv: u8| {
            if e > s {
                out.push((bi, u(s), u(e), lv));
            }
        };
        let dl = &reden[bi];
        match kind {
            "dialog" => dl.iter().for_each(|d| put(d.0, d.1, 0)),
            "erzaehlung" => {
                let mut p = 0;
                for d in dl {
                    put(p, d.0, 0);
                    p = d.1;
                }
                put(p, text.len(), 0);
            }
            _ => {
                for (s, e) in sentences(text) {
                    let sent = &text[s..e];
                    let mut toks: Vec<Tok> = sent.unicode_word_indices().enumerate().map(|(i, (p, w))| Tok { t: w, low: w.to_lowercase(), b: s + p, from: 0, to: 0, dlg: false, first: i == 0, tag: 255 }).collect();
                    if kind == "satzlaenge" {
                        let n = toks.len();
                        let lv = [8, 14, 20, 28, 36].iter().filter(|x| n > **x).count() as u8;
                        put(s, s + sent.trim_end().len(), lv);
                        continue;
                    }
                    if let Some(d) = data {
                        tag_all(d, sent, s, &mut toks);
                    }
                    for t in &toks {
                        if kind == "sinne" {
                            if let Some(q) = profil::sinn(t.t, de) {
                                put(t.b, t.b + t.t.len(), q);
                            }
                            continue;
                        }
                        let hit = match kind {
                            "verb" => matches!(t.tag, 5..=10),
                            "nomen" => matches!(t.tag, sprache::NOUN | sprache::PROPN),
                            "adjektiv" => l.is_adj(t),
                            "adverb" => l.is_adv(t) || t.tag == sprache::ADV,
                            _ => false,
                        };
                        if hit {
                            put(t.b, t.b + t.t.len(), 0);
                        }
                    }
                }
            }
        }
    }
    out
}

pub fn analyze(blocks: &[String], o: &Opts) -> Analysis {
    let de = !o.lang.starts_with("en");
    let l = lang(de);
    // Notes in the language of the program, not the book
    let hd = if o.ui.is_empty() { de } else { o.ui == "de" };
    let data = sprache::get(de);
    // Other languages: only what is true without word lists
    let known = o.lang.is_empty() || o.lang.starts_with("de") || !de;
    let data = data.filter(|_| known);
    let on = |c: &str| !o.off.iter().any(|x| x == c) && (known || matches!(c, "satzlaenge" | "rhythmus"));
    let white: HashSet<String> = o.whitelist.iter().map(|w| w.to_lowercase()).collect();
    let black: HashSet<String> = o.blacklist.iter().map(|w| w.to_lowercase()).collect();
    let long = if o.long_sentence > 0 { o.long_sentence } else { [40, 32, 25][(o.level.clamp(1, 3) - 1) as usize] };
    let mut a = Analysis { heat: vec![0.0; blocks.len()], ..Default::default() };
    let mut f: Vec<Finding> = vec![];
    // Repetitions: Tribe → last position (global character position, index)
    let mut recent: Vec<Frueher> = vec![];
    let mut nwort = 0usize;
    let mut split_cache: HashMap<String, Vec<String>> = HashMap::new();
    let mut gpos = 0usize;
    let (mut nsyl, mut nlong6, mut n3, mut n1, mut nchars_d, mut nchars) = (0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
    let (mut nadj, mut nadv) = (0usize, 0usize);
    let reden = dialogue_blocks(blocks);
    for (bi, text) in blocks.iter().enumerate() {
        let dl = &reden[bi];
        nchars += text.chars().filter(|c| !c.is_whitespace()).count();
        nchars_d += dl.iter().map(|(x, y)| text[*x..*y].chars().filter(|c| !c.is_whitespace()).count()).sum::<usize>();
        let ss = sentences(text);
        // UTF-16 table
        let mut u16pos: Vec<usize> = vec![0; text.len() + 1];
        let mut p = 0;
        for (i, c) in text.char_indices() {
            for x in &mut u16pos[i..i + c.len_utf8()] {
                *x = p;
            }
            p += c.len_utf16();
        }
        u16pos[text.len()] = p;
        let before = f.len();
        let mut lens = vec![];
        for (s, e) in &ss {
            let sent = &text[*s..*e];
            let mut toks: Vec<Tok> = sent
                .unicode_word_indices()
                .enumerate()
                .map(|(i, (p, w))| {
                    let b = s + p;
                    Tok { t: w, low: w.to_lowercase(), b, from: u16pos[b], to: u16pos[b + w.len()], dlg: dl.iter().any(|d| b >= d.0 && b < d.1), first: i == 0, tag: 255 }
                })
                .collect();
            if let Some(d) = data {
                tag_all(d, sent, *s, &mut toks);
            }
            if toks.is_empty() {
                continue;
            }
            a.metrics.words += toks.len();
            a.metrics.sentences += 1;
            lens.push(toks.len());
            let mostly_dlg = toks.iter().filter(|t| t.dlg).count() * 2 > toks.len();
            for t in &toks {
                let sy = syllables(t.t, de);
                nsyl += sy;
                if t.t.chars().count() > 6 {
                    nlong6 += 1;
                }
                if sy >= 3 {
                    n3 += 1;
                }
                if sy == 1 {
                    n1 += 1;
                }
            }
            let mut add = |cat: &'static str, x: &Tok, y: &Tok, sev: u8, hint: String, group: String| {
                if on(cat) && !(o.skip_dialogue && x.dlg && !matches!(cat, "satzlaenge" | "sprechverb")) && !white.contains(&x.low) {
                    f.push(Finding { cat, block: bi, from: x.from, to: y.to, sev, hint, group, vor: None });
                }
            };
            if toks.len() > long && !(o.skip_dialogue && mostly_dlg) {
                add("satzlaenge", &toks[0], toks.last().unwrap(), if toks.len() > long * 3 / 2 { 1 } else { 2 }, if hd { format!("{} Wörter in einem Satz. Kommt man beim lauten Lesen ohne Luftholen durch?", toks.len()) } else { format!("{} words in one sentence. Can you read it aloud in one breath?", toks.len()) }, String::new());
            }
            // Phrases
            let low = sent.to_lowercase();
            let same = low.len() == sent.len();
            for (sev, ph, hint) in if de { PHRASE_DE } else { PHRASE_EN } {
                if *sev > o.level || !same {
                    continue;
                }
                for (p, _) in low.match_indices(ph) {
                    let (x, y) = (s + p, s + p + ph.len());
                    let (Some(t1), Some(t2)) = (toks.iter().find(|t| t.b == x), toks.iter().rev().find(|t| t.b < y)) else { continue };
                    if t2.b + t2.t.len() != y {
                        continue;
                    }
                    add("phrase", t1, t2, *sev, phrase_rat(ph, hint, hd), String::new());
                }
            }
            for (i, t) in toks.iter().enumerate() {
                let w = t.low.as_str();
                let next = toks.get(i + 1);
                if black.contains(w) {
                    add("fuellwort", t, t, 1, if hd { "Eigene Liste".into() } else { "Your list".into() }, String::new());
                } else if let Some(sv) = l.fill.get(w) {
                    // "The Stop, the Eben: a Main Word
                    let noun = de && t.t.starts_with(char::is_uppercase) && !t.first;
                    let klar = *sv == 1 && !harmlos(&toks, i, sent, *s);
                    if *sv <= o.level && !noun && (o.level == 3 || klar || l.stark.contains(w) && o.level == 2 && !harmlos(&toks, i, sent, *s) && !(l.weak.contains(w) && next.is_some_and(|n| l.is_adj(n)))) {
                        add("fuellwort", t, t, if klar { 1 } else { *sv }, if hd { format!("„{}“ kannst du meist streichen. Lies den Satz einmal ohne.", t.t) } else { format!("You can usually cut “{}”. Read the sentence without it.", t.t) }, String::new());
                    } else if let Some(e) = (o.level == 2 && !noun).then(|| gehaeuft(&toks, i, l, text)).flatten() {
                        let l: Vec<&str> = toks[i..=e].iter().filter(|x| l.fill.contains_key(x.low.as_str())).map(|x| x.t).collect();
                        add("fuellwort", t, &toks[e], 2, if hd { format!("Drei Füllwörter dicht beieinander: {}. Eins davon reicht.", l.join(", ")) } else { format!("Three fillers close together: {}. One is enough.", l.join(", ")) }, String::new());
                    }
                }
                if l.filter.contains(w) && (o.level == 3 || filtert(&toks, i, sent, *s, l)) {
                    let h = if l.sinne.contains(w) {
                        if hd { "Du erzählst, dass jemand etwas wahrnimmt. Zeig es direkt: statt „Sie sah, wie der Bus hielt“ besser „Der Bus hielt“." } else { "You tell us that someone perceives something. Show it directly: “The bus stopped” instead of “She saw the bus stop”." }
                    } else if hd { "Ein Gedanke mit Rahmen davor. Oft reicht der Gedanke selbst: statt „Sie wusste, dass er log“ besser „Er log“." } else { "A thought with a frame around it. The thought itself is often enough: “He was lying” instead of “She knew that he was lying”." };
                    add("filterwort", t, t, 2, h.into(), String::new());
                }
                // "During the war there is no secondary sentence: he would have a comma
                let prep = w == "während" && (!sent.contains(',') || next.is_some_and(|n| ["des", "eines", "dieses", "jenes", "meines", "deines", "seines", "ihres", "unseres"].contains(&n.low.as_str())));
                let prep = prep || w == "while" && i > 0 && ["a", "the", "little", "long", "short"].contains(&toks[i - 1].low.as_str());
                if o.level == 3 && l.simul.contains(w) && !prep && (de || w != "as" || t.first) {
                    add("gleichzeitigkeit", t, t, 3, if hd { "Kann beides wirklich zur selben Zeit passieren?".into() } else { "Can both really happen at the same time?".into() }, String::new());
                }
                let stumm = l.stumm.contains(w);
                if (stumm || l.laut.contains(w) || o.level == 3 && l.said.contains(w)) && !t.dlg && !dl.is_empty() {
                    // Accompanied by speech, she smiled. A separate sentence after that ("..." she smiled. ") is fine.
                    let davor = dl.iter().any(|d| t.b >= d.1 && t.b - d.1 < 5 && text[d.1..t.b].starts_with(','))|| !de && dl.iter().any(|d| t.b >= d.1 && t.b - d.1 < 16 && !text[d.1..t.b].contains('.') && text[..d.1].trim_end_matches(['”', '"', '’']).ends_with(','));
                    let danach = !stumm && dl.iter().any(|d| d.0 > t.b && d.0 - t.b < 40 && text[t.b..d.0].trim_end().ends_with(':'));
                    if davor || danach {
                        let h = match (stumm, hd) {
                            (true, true) => "Damit kann man keinen Satz sprechen. Mach einen eigenen Satz daraus: „Ja.“ Sie lächelte.",
                            (true, false) => "You cannot speak a sentence that way. Make it its own sentence: “Yes.” She smiled.",
                            (_, true) => "Dieses Verb drängt sich vor das Gesagte. „sagte“ überliest man, das ist meist besser.",
                            _ => "This verb draws attention away from the line. “Said” disappears, which is usually better.",
                        };
                        add("sprechverb", t, t, 2, h.into(), String::new());
                    }
                }
                if l.is_adj(t) {
                    nadj += 1;
                    // Three or more adjectives in front of one main word: "The old, tired, gray man
                    let mut e = i;
                    while toks.get(e + 1).is_some_and(|n| l.is_adj(n) && (n.tag != sprache::ADJD || !de)) && text[toks[e].b + toks[e].t.len()..toks[e + 1].b].chars().all(|c| c == ' ' || c == ',') && toks[e].low != "paar" { e += 1; }
                    let anfang = i == 0 || !l.is_adj(&toks[i - 1]);
                    if anfang && e - i >= 2 && toks.get(e + 1).is_some_and(|n| matches!(n.tag, sprache::NOUN | sprache::PROPN | 255) || de && n.t.starts_with(char::is_uppercase)) || o.level == 3 && e > i {
                        add("adjektiv", t, &toks[e], if e - i >= 2 { 1 } else { 2 }, if hd { format!("{} Adjektive vor einem Hauptwort. Das stärkste reicht meist.", ["Zwei", "Drei", "Vier", "Viele"][(e - i - 1).min(3)]) } else { format!("{} adjectives before one noun. The strongest is usually enough.", ["Two", "Three", "Four", "Many"][(e - i - 1).min(3)]) }, String::new());
                    }
                }
                if l.weak.contains(w) && next.is_some_and(|n| l.is_adj(n)) {
                    add("adverb", t, next.unwrap(), 1, if hd { format!("Statt „{} {}“: Gibt es ein Wort, das schon stark genug ist?", t.t, next.unwrap().t) } else { format!("Instead of “{} {}”: is there one word that is strong enough?", t.t, next.unwrap().t) }, String::new());
                } else if l.is_adv(t) {
                    nadv += 1;
                    let after_said = i > 0 && (l.said.contains(toks[i - 1].low.as_str()) || ["sagte", "fragte", "ging", "said", "asked", "went", "walked"].contains(&toks[i - 1].low.as_str())) || i > 1 && ["sagte", "fragte", "said", "asked", "ging"].contains(&toks[i - 2].low.as_str());
                    // "Faster than she wanted" is a comparison, "was early" says when
                    let vergleich = toks.get(i + 1).is_some_and(|n| ["als", "wie", "than", "as"].contains(&n.low.as_str())) || i > 0 && ["so", "zu", "as", "too", "nicht", "not"].contains(&toks[i - 1].low.as_str());
                    if after_said && !vergleich && (!de || l.adv.contains(w) && w != "plötzlich") || o.level == 3 {
                        add("adverb", t, t, 2, if hd { format!("„{}“ stützt ein schwaches Verb. Oft gibt es ein Verb, das beides sagt: „ging leise“ wird „schlich“.", t.t) } else { format!("“{}” props up a weak verb. Often one verb says both: “walked quietly” becomes “crept”.", t.t) }, String::new());
                    }
                }
                // Nominal style
                if de && !plain_noun(w) && t.t.starts_with(char::is_uppercase) && t.t.chars().count() > 6 && ["ung", "ungen", "heit", "heiten", "keit", "keiten", "ität", "itäten", "ierung"].iter().any(|s| w.ends_with(s)) {
                    let cnt = toks.iter().filter(|x| !plain_noun(&x.low) && x.t.starts_with(char::is_uppercase) && ["ung", "ungen", "heit", "keit", "ität", "keiten"].iter().any(|s| x.low.ends_with(s)) && x.low.len() > 6).count();
                    if cnt >= 3 && cnt * 9 >= toks.len() || o.level == 3 {
                        add("nominalstil", t, t, if cnt >= 3 { 1 } else { 2 }, if !hd { format!("{cnt} abstract nouns in one sentence. There is a verb hiding in “{}”.", t.t) } else if cnt < 2 { format!("Klingt steif. In „{}“ steckt ein Verb.", t.t) } else { format!("{cnt} steif klingende Hauptwörter in einem Satz. In „{}“ steckt ein Verb.", t.t) }, String::new());
                    }
                } else if !de && w.len() > 7 && ["tion", "ment", "ness", "ance", "ence"].iter().any(|s| w.ends_with(s)) {
                    let cnt = toks.iter().filter(|x| x.low.len() > 7 && ["tion", "ment", "ness", "ance", "ence"].iter().any(|s| x.low.ends_with(s))).count();
                    if o.level == 3 && cnt >= 3 || cnt >= 4 && cnt * 8 >= toks.len() {
                        add("nominalstil", t, t, 2, if hd { format!("{cnt} steif klingende Hauptwörter in einem Satz. In „{}“ steckt ein Verb.", t.t) } else { format!("{cnt} abstract nouns in one sentence. There is a verb hiding in “{}”.", t.t) }, String::new());
                    }
                }
                // Participal style
                if de && (t.first || !t.t.starts_with(char::is_uppercase)) && w.len() > 6 && ["end", "elnd", "ernd", "elnde", "ernde", "elnden", "ernden", "ende", "enden", "ender", "endes", "endem"].iter().any(|s| w.ends_with(s)) && !["dutzende", "während", "abend", "tausend", "irgend", "elend", "jugend", "gegend", "dutzend", "umgehend", "ausreichend", "entsprechend", "anschließend", "hervorragend", "wütend", "tugend", "legende", "wochenende", "blende", "spende", "tausende", "folgend", "folgende", "folgenden"].contains(&w) && !["wenden", "senden", "enden", "beenden", "spenden", "blenden", "verwenden"].iter().any(|x| w.ends_with(x)) {
                    // "Laughing she ran, "the head shook he went: front in the sentence, just before the verb
                    let vorn = (w.ends_with("nd")) && next.is_some_and(|n| matches!(n.tag, 5 | 8) && !["war", "waren", "ist", "sind", "wurde", "blieb"].contains(&n.low.as_str()) && !text[t.b..n.b].contains(['»', '„', '"'])) && i < 5;
                    if vorn || o.level == 3 {
                        add("partizip", t, t, 2, if hd { format!("„{}“ vorn im Satz wirkt schnell gestelzt. Ein eigenes Verb ist lebendiger: „Sie lachte und lief los.“", t.t) } else { format!("“{}” at the start of a sentence can sound stilted. Try its own verb: “She laughed and ran off.”", t.t) }, String::new());
                    }
                } else if !de && t.first && (matches!(t.tag, sprache::PART | 5 | 255) || sent[t.b - *s + t.t.len()..].starts_with(',')) && w.len() > 5 && w.ends_with("ing") && !["during", "nothing", "something", "everything", "anything", "morning", "evening"].contains(&w)  && (o.level == 3 || sent[t.b - *s + t.t.len()..].starts_with(',')) {
                    add("partizip", t, t, 2, if hd { format!("„{}“ vorn im Satz wirkt schnell gestelzt. Ein eigenes Verb ist lebendiger: „Sie lachte und lief los.“", t.t) } else { format!("“{}” at the start of a sentence can sound stilted. Try its own verb: “She laughed and ran off.”", t.t) }, String::new());
                }
            }
            // Liabilities
            passive(&toks, sent, *s, l, data, o.level == 3, &mut |x, y, _z| {
                add("passiv", x, y, 2, if hd { "Passiv: Man erfährt nicht, wer handelt, oder erst spät. Ist das Absicht?".into() } else { "Passive: we do not learn who acts, or only late. Is that intended?".into() }, String::new())
            });
            // Repetitions
            let kopf = (toks[0].low.clone(), toks.get(1).map(|x| x.low.clone()).unwrap_or_default());
            for (ti, t) in toks.iter().enumerate() {
                nwort += 1;
                let n = t.t.chars().count();
                // Short main words only count as part of a compound word (door, door)
                let short = n < o.min_len;
                let upper = de && t.t.starts_with(char::is_uppercase) && !t.first;
                if short && !(upper && n == 3 && data.is_some()) || l.stop.contains(t.low.as_str()) || white.contains(&t.low) || o.skip_dialogue && t.dlg || !t.t.chars().all(|c| c.is_alphabetic() || c == '-') {
                    continue;
                }
                let st = base_form(l, data, t.t);
                let g = gpos + t.b;
                recent.retain(|r| g - r.g <= o.window * [6, 10, 16][(o.level.clamp(1, 3) - 1) as usize] / 10);
                let noun = de && t.t.starts_with(char::is_uppercase) && !t.first;
                let parts = match data {
                    Some(d) if noun => split_cache.entry(st.clone()).or_insert_with(|| { let mut v = d.split(&st); if v.is_empty() { v.push(st.clone()); } v }).clone(),
                    _ => vec![],
                };
                let davor = if ti > 0 { toks[ti - 1].low.clone() } else { String::new() };
                // How far a word sounds: a rare long, an all-world word not at all
                let verb = matches!(t.tag, 5 | 8);
                let weit = |st: &str| match data.and_then(|d| d.zipf(st).or_else(|| d.zipf(t.t))) {
                    _ if o.level == 3 => 400,
                    Some(z) if z >= 5.4 => if noun || t.tag == sprache::NOUN { 6 } else { 0 },
                    Some(z) if z >= 5.0 => if verb { 0 } else { 9 },
                    Some(z) if z >= 4.4 => 14,
                    Some(_) => 22,
                    // No known word and great written: a name
                    None if t.t.starts_with(char::is_uppercase) => 0,
                    None => 18,
                };
                let hit = recent.iter().rposition(|r| {
                    let d = nwort - r.n - 1;
                    let gleich = !short && r.st == st;
                    let zusammen = de && noun && r.noun && data.is_some() && !(short && r.teile.len() < 2) && {
                        // Decomposed: Door door and door lock share "door"
                        let (a, b) = (&r.teile, &parts);
                        a.iter().any(|x| b.contains(x) && x.chars().count() >= 3)
                    } || de && noun && r.noun && data.is_none() && {
                        // Compositum: house / front door / town hall
                        let (a, b) = if r.st.len() < st.len() { (&r.st, &st) } else { (&st, &r.st) };
                        a.chars().count() >= 4 && b.len() >= a.len() + 3 && (b.starts_with(a.as_str()) || b.ends_with(a.as_str()))
                    };
                    if !(gleich || zusammen) || o.level < 3 && t.tag == sprache::PROPN { return false; }
                    if o.level == 3 { return true; }
                    // Wounded: "Hands. Groovy hands", "Eighten twelve o'clock, Eighteen eleven o'clock, two sets with the same construction
                    let echo = gleich && (d <= 1 || d <= 3 && !(noun && ["der", "die", "das", "den", "dem", "des"].contains(&davor.as_str())) && (de || davor != "the"));
                    let muster = r.satz + 1 == a.metrics.sentences && r.kopf == kopf || gleich && !davor.is_empty() && r.davor == davor && !["der", "die", "das", "den", "dem", "des", "ein", "eine", "einen", "einem", "einer", "the", "a", "an", "und", "and", "in", "im", "zu", "zur", "zum", "of", "to", "er", "sie", "es", "ich", "wir", "he", "she", "it", "i", "we", "they"].contains(&davor.as_str()) || gleich && davor.is_empty() && r.davor.is_empty();
                    !echo && !muster && d <= if gleich { weit(&st) } else { 9 } && (gleich || d > 2)
                });
                if let Some(h) = hit {
                    let r = recent[h].clone();
                    let d = nwort - r.n - 1;
                    let hint = if hd { format!("„{}“ steht schon {} davor{}.", r.wort, if d == 1 { "ein Wort".into() } else { format!("{d} Wörter") }, if r.st == st { "" } else { " und klingt hier nach" }) } else { format!("“{}” already appears {} earlier{}.", r.wort, if d == 1 { "one word".into() } else { format!("{d} words") }, if r.st == st { "" } else { " and echoes here" }) };
                    if on("wiederholung") {
                        f.push(Finding { cat: "wiederholung", block: bi, from: t.from, to: t.to, sev: 2, hint, group: r.st.clone(), vor: Some((r.block, r.from, r.to)) });
                    }
                }
                recent.push(Frueher { st, wort: t.t.to_string(), g, n: nwort, block: bi, from: t.from, to: t.to, noun, teile: parts, satz: a.metrics.sentences, kopf: kopf.clone(), davor });
            }
        }
        gpos += text.len() + 1;
        // Rhythm: four almost equal sentences one after the other
        if on("rhythmus") && lens.len() >= 4 && !(o.skip_dialogue && nchars_d > 0 && dl.len() > 1) {
            for w in lens.windows(4).enumerate() {
                let (mn, mx) = (w.1.iter().min().unwrap(), w.1.iter().max().unwrap());
                if *mn >= 4 && mx - mn <= 2 {
                    let (x, y) = (ss[w.0].0, ss[(w.0 + 3).min(ss.len() - 1)].1);
                    f.push(Finding { cat: "rhythmus", block: bi, from: u16pos[x], to: u16pos[y], sev: 3, hint: if hd { "Vier fast gleich lange Sätze nacheinander. Ein kurzer dazwischen weckt auf.".into() } else { "Four sentences of almost equal length in a row. A short one in between wakes the reader up.".into() }, group: String::new(), vor: None });
                    break;
                }
            }
        }
        let words = lens.iter().sum::<usize>().max(1);
        a.heat[bi] = ((f.len() - before) as f32 / words as f32 * 5.0).min(1.0);
        a.metrics.sentence_lengths.extend(lens);
    }
    f.sort_by_key(|x| (x.block, x.from, x.to));
    f.dedup_by(|x, y| x.cat == y.cat && x.block == y.block && x.from == y.from);
    let m = &mut a.metrics;
    let (w, s) = (m.words.max(1) as f64, m.sentences.max(1) as f64);
    let asl = w / s;
    let asw = nsyl as f64 / w;
    m.avg_sentence = asl;
    m.variance = m.sentence_lengths.iter().map(|x| (*x as f64 - asl).powi(2)).sum::<f64>() / s;
    m.dialogue = nchars_d as f64 / nchars.max(1) as f64;
    m.adjectives = nadj as f64 / w;
    m.adverbs = nadv as f64 / w;
    let ms = n3 as f64 / w * 100.0;
    let iw = nlong6 as f64 / w * 100.0;
    let es = n1 as f64 / w * 100.0;
    m.lix = asl + iw;
    if de {
        m.flesch = 180.0 - asl - 58.5 * asw;
        m.wstf1 = Some(0.1935 * ms + 0.1672 * asl + 0.1297 * iw - 0.0327 * es - 0.875);
        m.wstf4 = Some(0.2744 * ms + 0.2656 * asl - 1.693);
    } else {
        m.flesch = 206.835 - 1.015 * asl - 84.6 * asw;
        m.fkgl = Some(0.39 * asl + 11.8 * asw - 15.59);
        m.fog = Some(0.4 * (asl + ms));
    }
    if m.words == 0 {
        *m = Metrics::default();
    }
    for x in &f {
        *m.counts.entry(x.cat.to_string()).or_default() += 1;
    }
    a.findings = f;
    a
}

const INSEP: [&str; 10] = ["be", "ver", "er", "ent", "emp", "zer", "miss", "über", "unter", "wider"];
/// Main words on -ung, -ness, -ness that name things or everyday things and hide no verb.
fn tag_all<'a>(d: &sprache::Sprache, sent: &'a str, base: usize, toks: &mut [Tok<'a>]) {
    // Sentence marks belong to the context, i.e. with
    let mut raw: Vec<&str> = vec![];
    let mut at = vec![];
    let mut p = 0;
    fn gap<'a>(raw: &mut Vec<&'a str>, sent: &'a str, a: usize, b: usize) {
        for (i, c) in sent[a..b].char_indices() {
            if !c.is_whitespace() {
                raw.push(match c {
                    '„' | '“' | '”' | '»' | '«' | '‚' | '‘' | '›' | '‹' => "\"",
                    '’' => "'",
                    '–' | '—' => "-",
                    _ => &sent[a + i..a + i + c.len_utf8()],
                });
            }
        }
    }
    for t in toks.iter() {
        gap(&mut raw, sent, p, t.b - base);
        at.push(raw.len());
        raw.push(t.t);
        p = t.b - base + t.t.len();
    }
    gap(&mut raw, sent, p, sent.len());
    let tags = d.tag(&raw);
    for (t, i) in toks.iter_mut().zip(at) {
        t.tag = tags[i];
    }
}
/// Basic form in small letters, otherwise the word trunk.
fn base_form(l: &Lang, d: Option<&sprache::Sprache>, w: &str) -> String {
    d.and_then(|d| d.lemma(w)).map(|x| x.to_lowercase()).unwrap_or_else(|| l.stem.stem(&w.to_lowercase()).into_owned())
}
fn plain_noun(w: &str) -> bool {
    ["zeitung", "heizung", "wohnung", "kleidung", "rechnung", "kreuzung", "lichtung", "siedlung", "festung", "böschung", "brandung", "dämmerung", "mündung", "leitung", "quittung", "packung", "sitzung", "regierung", "umgebung", "richtung", "stimmung", "ahnung", "hoffnung", "meinung", "ordnung", "erinnerung", "erfahrung", "beziehung", "werbung", "kindheit", "wahrheit", "dunkelheit", "freiheit", "vergangenheit", "krankheit", "schönheit", "einheit", "mehrheit", "kleinigkeit", "gelegenheit", "möglichkeit", "einsamkeit", "universität", "abteilung", "ausstellung", "vorstellung", "verabredung", "versammlung", "zeichnung", "mischung", "nahrung", "währung", "satzung"]
        .iter()
        .any(|n| w.strip_suffix("en").unwrap_or(w).ends_with(n))
}
/// Treat und and oder like commas before a new clause with its own finite verb.
fn split_at(t: &[Tok], st: usize, i: usize) -> bool {
    let fin = |x: &Tok| matches!(x.tag, 5 | 8);
    t.get(i + 1).is_some_and(|x| matches!(x.low.as_str(), "und" | "oder" | "aber")) && t[st..=i].iter().any(fin) && t[i + 2..].iter().take(4).any(fin)
}
fn passive<'a>(t: &[Tok<'a>], sent: &str, base: usize, l: &Lang, d: Option<&sprache::Sprache>, strict: bool, out: &mut dyn FnMut(&Tok<'a>, &Tok<'a>, bool)) {
    if l.de {
        const W: [&str; 12] = ["werde", "wirst", "wird", "werden", "werdet", "wurde", "wurdest", "wurden", "wurdet", "würde", "würden", "worden"];
        const S: [&str; 7] = ["ist", "sind", "war", "waren", "bin", "bist", "sei"];
        // Separating subsets to commas, keeping the sentence clip
        let mut st = 0;
        let mut parts = vec![];
        for i in 0..t.len() {
            let end = t[i].b - base + t[i].t.len();
            let nx = t.get(i + 1).map(|n| n.b - base).unwrap_or(sent.len());
            if sent[end..nx].contains([',', ';', ':', '–', '„', '“', '»', '«']) || i + 1 == t.len() || split_at(t, st, i) {
                parts.push(&t[st..=i]);
                st = i + 1;
            }
        }
        for p in parts {
            if let Some(i) = p.iter().position(|x| x.low == "worden") {
                if i > 0 && l.part_tok(&p[i - 1]) {
                    out(&p[i - 1], &p[i], false);
                    continue;
                }
            }
            let Some(v) = p.iter().position(|x| W.contains(&x.low.as_str())) else {
                if let Some(v) = p.iter().position(|x| S.contains(&x.low.as_str())) {
                    // Condition Passive: be + participle, no perfect with movement verb
                    if let Some(k) = p.iter().rposition(|x| l.part_tok(x) && !l.sein.contains(x.low.as_str())) {
                        if !p.iter().any(|x| x.low == "gewesen" || x.low == "geworden") && (k == p.len() - 1 || v == p.len() - 1 && k + 1 == v) && k != v {
                            // Without named perpetrators, it is usually a characteristic ("was enthused")
                            if strict || p.iter().any(|x| x.low == "von" || x.low == "vom" || x.low == "durch") {
                                let (a, b) = (v.min(k), v.max(k));
                                out(&p[a], &p[b], true);
                            }
                        }
                    }
                }
                continue;
            };
            let now = ["werde", "wirst", "wird", "werden", "werdet"].contains(&p[v].low.as_str());
            if let Some(k) = p.iter().rposition(|x| l.part_tok(x) && x.low != "geworden") {
                let same = p[k].low.ends_with("en") && d.and_then(|d| d.lemma(&p[k].low)).is_some_and(|x| x == p[k].low);
                if now && (l.like_infinitive(&p[k].low) || same) {
                    continue;
                }
                // "will have slept": future, no passive
                if p.get(k + 1).is_some_and(|x| x.low == "haben" || x.low == "sein") && !p.iter().any(|x| x.low == "worden") {
                    continue;
                }
                // Participle at the end of the subset or directly before the auxiliary verb
                let last = p.len() - 1;
                if k > v && k >= last.saturating_sub(1) || k < v && v - k <= 2 && !p[k..v].iter().any(|x| x.tag == 14 || x.low == "und") {
                    let (a, b) = (v.min(k), v.max(k));
                    out(&p[a], &p[b], false);
                }
            }
        }
    } else {
        const B: [&str; 12] = ["am", "is", "are", "was", "were", "be", "been", "being", "get", "got", "gets", "getting"];
        const ADJ_ED: [&str; 40] = ["tired", "married", "excited", "bored", "interested", "worried", "scared", "pleased", "surprised", "used", "supposed", "dressed", "ashamed", "amused", "annoyed", "confused", "convinced", "determined", "disappointed", "embarrassed", "exhausted", "frightened", "gone", "lost", "relaxed", "relieved", "satisfied", "shocked", "terrified", "concerned", "crowded", "drunk", "done", "engaged", "experienced", "finished", "limited", "retired", "talented", "prepared"];
        for i in 0..t.len() {
            if !B.contains(&t[i].low.as_str()) {
                continue;
            }
            for j in i + 1..(i + 4).min(t.len()) {
                if l.part_tok(&t[j]) {
                    // "is gone ing...", "got married to": If there's another word, it wasn't a participle," "what tired" is a state, "what surprised by" a passive
                    if ADJ_ED.contains(&t[j].low.as_str()) && t.get(j + 1).is_none_or(|n| n.low != "by") {
                        break;
                    }
                    out(&t[i], &t[j], false);
                    break;
                }
                if !(t[j].low.ends_with("ly") || ["not", "never", "also", "been", "being", "always", "often"].contains(&t[j].low.as_str()) || t[j].tag == sprache::ADV) {
                    break;
                }
            }
        }
    }
}

/// Filling words that mean something here: "as naturally as, "honored," "really?", "the really good."
fn harmlos(t: &[Tok], i: usize, sent: &str, base: usize) -> bool {
    let w = t[i].low.as_str();
    let (p, n) = (if i > 0 { t[i - 1].low.as_str() } else { "" }, t.get(i + 1).map(|x| x.low.as_str()).unwrap_or(""));
    let nach = sent[t[i].b - base + t[i].t.len()..].trim_start();
    // Negated or compared: "Not really, "so much, "too suddenly, "not only seemingly,"
    if ["nicht", "so", "zu", "wie", "allzu", "ebenso", "genauso", "not", "so", "too", "as", "how"].contains(&p) || ["wie", "dass", "daß", "that", "as"].contains(&n) { return true; }
    match w {
        "sehr" => ["geehrte", "geehrter", "geehrten", "wohl"].contains(&n),
        "eben" => ["noch", "erst", "so", "dieser", "diese", "dieses", "jene", "jener"].contains(&n) || p == "so" || p == "gerade",
        "halt" => nach.starts_with(['!', ',']) || i == 0,
        // "Property: It was natural / "very natural
        "natürlich" | "schlicht" => nach.starts_with(['.', ',', ';']) && t[i].tag == sprache::ADJD && ["war", "ist", "waren", "ganz"].contains(&p),
        "total" | "absolut" | "relativ" | "very" | "pretty" => t[i].tag == sprache::ADJ,
        "nämlich" => false,
        _ => false,
    }
}
fn phrase_rat(ph: &str, h: &str, de: bool) -> String {
    match h {
        "streichen" | "cut" => if de { format!("„{ph}“ sagt nichts Neues. Meist kann es weg.") } else { format!("“{ph}” adds nothing. You can usually cut it.") },
        "genauer" | "rephrase" => if de { format!("„{ph}“ ist ungenau oder steif. Sag es einfacher.") } else { format!("“{ph}” is vague or stiff. Say it more simply.") },
        "direkt erzählen" | "tell it directly" => if de { "Lass es gleich geschehen: statt „Es begann zu regnen“ besser „Es regnete“.".into() } else { "Let it happen: “It rained” instead of “It began to rain”.".into() },
        "aktiver formulieren" | "more active" => if de { "Sag, wer oder was etwas tut: statt „Es gibt einen Weg“ besser „Ein Weg führt …“.".into() } else { "Say who or what acts: “A path leads …” instead of “There was a path”.".into() },
        "Klischee" | "cliché" => if de { format!("„{ph}“ hat man schon oft gelesen. Finde ein eigenes Bild.") } else { format!("“{ph}” has been read many times. Find your own image.") },
        _ => if de { format!("Kürzer: „{}“ statt „{ph}“.", h.replace(", oder streichen", "").replace("streichen oder ", "")) } else { format!("Shorter: “{}” instead of “{ph}”.", h.replace(", or cut", "")) },
    }
}
/// Three fill words in a maximum of five words without punctuation characters in between, from the first one. Delivers the last one.
fn gehaeuft(t: &[Tok], i: usize, l: &Lang, text: &str) -> Option<usize> {
    let f = |x: &Tok| l.fill.get(x.low.as_str()).is_some_and(|s| *s <= 2) && !(l.de && x.t.starts_with(char::is_uppercase) && !x.first);
    let e = (i + 5).min(t.len());
    let k: Vec<usize> = (i..e).filter(|x| f(&t[*x])).collect();
    // Already part of the group before that?
    if k.len() < 3 || (i.saturating_sub(4)..i).any(|x| f(&t[x])) { return None; }
    let z = *k.last().unwrap();
    (!text[t[i].b..t[z].b].contains([',', ';', ':', '–', '.'])).then_some(z)
}
/// Is anyone really aware of anything here? "She saw, like, "He heard steps, but not "He looked at them," "The church smelled of wax."
fn filtert(t: &[Tok], i: usize, sent: &str, base: usize, l: &Lang) -> bool {
    let x = &t[i];
    // Who? Foreword or name right before or behind
    let wer = |k: &Tok| ["er", "sie", "ich", "wir", "du", "he", "she", "i", "we", "they", "you"].contains(&k.low.as_str()) || k.tag == sprache::PROPN;
    let subj = i > 0 && wer(&t[i - 1]) || t.get(i + 1).is_some_and(wer) || i > 1 && t[i - 1].tag == sprache::ADV && wer(&t[i - 2]);
    if !subj { return false; }
    let rest = &sent[x.b - base + x.t.len()..];
    // In addition, he said: ", such as, "that
    if let Some(k) = rest.find(',') {
        if rest[..k].unicode_words().count() <= 3 {
            let n = rest[k + 1..].trim_start().unicode_words().next().unwrap_or("").to_lowercase();
            if ["wie", "dass", "daß", "that", "how"].contains(&n.as_str()) { return true; }
        }
    }
    if l.de && t.get(i + 1).is_some_and(|k| ["an", "auf", "in", "aus", "zu", "zur", "zum", "nach", "durch", "über", "unter", "hinter", "vor", "neben", "von", "vom", "ins", "im", "am", "ans", "um", "gegen", "zwischen", "aus", "hinaus", "hinunter", "hinüber", "hinauf", "hoch", "weg", "sich"].contains(&k.low.as_str())) { return false; }
    let mut j = i + 1;
    while t.get(j).is_some_and(|k| wer(k) && k.tag != sprache::PROPN || k.tag == sprache::ADV) { j += 1; }
    let Some(n) = t.get(j) else { return false };
    if !l.de && ["that", "how"].contains(&n.low.as_str()) { return true; }
    if !l.sinne.contains(x.low.as_str()) { return false; }
    // Prefix at the end: "Looked at ...," stopped ...
    let ende = rest.find([',', ';', '.', '!', '?', ':', '–']).map_or(rest, |k| &rest[..k]);
    let letzt = ende.unicode_words().last().unwrap_or("").to_lowercase();
    if l.de && ["an", "auf", "aus", "zu", "weg", "hin", "her", "nach", "um", "vorbei", "entgegen", "ähnlich", "vor", "ab", "zurück", "hinüber", "hinunter", "hinauf", "hinaus", "herüber", "durch"].contains(&letzt.as_str()) { return false; }
    // "Saw him waving, "heard someone"
    if n.tag == sprache::INF && ende.unicode_words().count() <= 4 || ["jemand", "jemanden", "someone", "somebody"].contains(&n.low.as_str()) || !l.de && matches!(n.tag, 5 | 6) && j > i + 1 { return true; }
    // One thing behind it: "Heard steps, "he felt the wind,
    let artikel = ["den", "das", "die", "einen", "eine", "ein", "seinen", "ihren", "seine", "ihre", "sein", "ihr", "the", "a", "an", "his", "her", "their", "etwas", "something"].contains(&n.low.as_str());
    let ding = |k: &Tok| k.tag == sprache::NOUN;
    // "I felt, "felt tired" are no perception from outside
    ding(n) || artikel && t[j + 1..(j + 5).min(t.len())].iter().any(ding)
}

/// Common words in the whole book, without stop words, summarized by basic form.
#[derive(Debug, Clone, Serialize)]
pub struct Frequent {
    pub word: String,
    pub count: usize,
    pub per10k: f64,
    /// So much more often than in ordinary texts; missing with names and rare words
    pub ratio: Option<f64>,
    /// Unusual (log-likelihood versus the comparative value)
    pub score: f64,
    /// Character or location name.
    pub name: bool,
}
/// Old writing for the comparison: "Knowed" is "knew", "that" is that.
fn heutig(w: &str) -> String {
    let v: Vec<char> = w.chars().collect();
    let mut o = String::new();
    for (i, c) in v.iter().enumerate() {
        // After a short vowel at the end of syllables today is ss
        let kurz = *c == 'ß' && i > 0 && "iuüeä".contains(v[i - 1]) && !(i > 1 && "eiaä".contains(v[i - 2])) && v.get(i + 1).is_none_or(|n| "tl".contains(*n));
        let ganz = matches!(w, "daß" | "muß" | "naß" | "blaß" | "haß" | "schloß" | "roß" | "faß" | "paßte" | "mußte" | "mußten" | "ließ" | "hieß" | "stieß" | "fließt" | "grüßte" | "süß" | "büßte");
        if *c == 'ß' && (if ganz { !matches!(w, "ließ" | "hieß" | "stieß" | "fließt" | "grüßte" | "süß" | "büßte") } else { kurz }) { o.push_str("ss"); } else { o.push(*c); }
    }
    o
}
/// Basic forms of all words with number, without Allerweltsworten.
pub fn grundformen(texts: &[String], lang_code: &str) -> HashMap<String, usize> {
    let de = !lang_code.starts_with("en");
    let (l, d) = (lang(de), sprache::get(de));
    let mut keys: HashMap<String, String> = HashMap::new();
    let mut m: HashMap<String, usize> = HashMap::new();
    for t in texts { for w in t.unicode_words() {
        let low = w.to_lowercase();
        if l.stop.contains(low.as_str()) || low.chars().count() < 3 || low.chars().any(|c| c.is_numeric()) { continue; }
        *m.entry(keys.entry(w.to_string()).or_insert_with(|| base_form(l, d, &heutig(w))).to_lowercase()).or_default() += 1;
    } }
    m
}
/// Frequency in novels, where it lies above the one in ordinary texts: "Hand--" door--" smile.
fn roman(de: bool) -> &'static HashMap<&'static str, f64> {
    static L: [std::sync::OnceLock<HashMap<&'static str, f64>>; 2] = [std::sync::OnceLock::new(), std::sync::OnceLock::new()];
    L[de as usize].get_or_init(|| (if de { include_str!("../data/de.fiction") } else { include_str!("../data/en.fiction") }).lines().filter_map(|l| { let (w, z) = l.split_once('\t')?; Some((w, z.parse::<f64>().ok()? / 100.0)) }).collect())
}
pub fn frequencies(texts: &[String], lang_code: &str, top: usize) -> Vec<Frequent> {
    let de = !lang_code.starts_with("en");
    // There are no comparative values for other languages
    let (l, d) = (lang(de), sprache::get(de).filter(|_| !de || lang_code.starts_with("de")));
    let mut keys: HashMap<String, String> = HashMap::new();
    let mut m: HashMap<String, (usize, HashMap<String, usize>)> = HashMap::new();
    let mut n = 0usize;
    for t in texts {
        for w in t.unicode_words() {
            n += 1;
            let low = w.to_lowercase();
            if l.stop.contains(low.as_str()) || low.chars().count() < 3 || low.chars().any(|c| c.is_numeric()) {
                continue;
            }
            let key = keys.entry(w.to_string()).or_insert_with(|| base_form(l, d, &heutig(w))).clone();
            if l.stop.contains(key.as_str()) && d.is_some() {
                continue;
            }
            let e = m.entry(key).or_default();
            e.0 += 1;
            *e.1.entry(w.to_string()).or_default() += 1;
        }
    }
    let total = n.max(1) as f64;
    let mut v: Vec<Frequent> = m
        .into_iter()
        .filter(|x| x.1 .0 > 2)
        .map(|(k, (c, f))| {
            let mut x: Vec<_> = f.into_iter().collect();
            x.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            // Names do not know the dictionary as a word or only rarely; comparison applies to what is common in novels
            let z0 = d.and_then(|d| d.zipf(&k));
            let p = d.and(z0.into_iter().chain(roman(de).get(k.to_lowercase().as_str()).copied()).reduce(f64::max)).map(|z| 10f64.powf(z - 9.0));
            let rel = c as f64 / total;
            let score = p.filter(|p| rel > *p).map(|p| 2.0 * c as f64 * (rel / p).ln() - 2.0 * (c as f64 - p * total)).unwrap_or(0.0);
            Frequent { word: x[0].0.clone(), count: c, per10k: rel * 10_000.0, ratio: p.map(|p| rel / p), score, name: false }
        })
        .collect();
    v.sort_by(|a, b| b.count.cmp(&a.count).then(a.word.cmp(&b.word)));
    // Names: If they usually stand in the sentence as their own name, they are not among the favorite words
    if let Some(d) = d {
        let mut art: HashMap<&str, (usize, usize)> = v.iter().filter(|x| x.word.starts_with(char::is_uppercase)).map(|x| (x.word.as_str(), (0, 0))).collect();
        for t in texts {
            let r: Vec<&str> = t.split_word_bounds().filter(|x| !x.trim().is_empty()).collect();
            for i in 0..r.len() {
                let Some(e) = art.get_mut(r[i]).filter(|e| e.0 < 12) else { continue };
                let (a, z) = (i.saturating_sub(8), (i + 5).min(r.len()));
                e.0 += 1;
                e.1 += (d.tag(&r[a..z])[i - a] == sprache::PROPN) as usize;
            }
        }
        let namen: HashSet<String> = art.into_iter().filter(|(_, (n, p))| p * 2 > *n).map(|(w, _)| w.to_string()).collect();
        v.iter_mut().for_each(|x| x.name = namen.contains(&x.word));
    }
    let mut odd: Vec<Frequent> = v.iter().filter(|x| x.score > 11.0).cloned().collect();
    odd.sort_by(|a, b| b.score.total_cmp(&a.score));
    v.truncate(top);
    // Distinctive words come along, even if they are not among the most common
    for x in odd.into_iter().take(top / 2) {
        if !v.iter().any(|y| y.word == x.word) {
            v.push(x);
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cats(t: &str, o: &Opts) -> Vec<(&'static str, String)> {
        let u: Vec<u16> = t.encode_utf16().collect();
        analyze(&[t.to_string()], o).findings.iter().map(|f| (f.cat, String::from_utf16_lossy(&u[f.from..f.to]))).collect()
    }
    fn has(t: &str, c: &str, w: &str) -> bool {
        cats(t, &Opts::default()).iter().any(|x| x.0 == c && x.1 == w)
    }
    #[test]
    fn silben() {
        for (w, n) in [("Abend", 2), ("Ofen", 2), ("Haus", 1), ("Theater", 3), ("Quelle", 2), ("Bäume", 2), ("Freiheit", 2), ("Straßenbahn", 3)] {
            assert_eq!(syllables(w, true), n, "{w}");
        }
        for (w, n) in [("house", 1), ("table", 2), ("walked", 1), ("wanted", 2), ("beautiful", 3)] {
            assert_eq!(syllables(w, false), n, "{w}");
        }
    }
    #[test]
    fn passiv() {
        assert!(has("Der Brief wurde gestern von niemandem gelesen.", "passiv", "wurde gestern von niemandem gelesen"));
        assert!(has("Er wusste, dass das Haus verkauft wurde.", "passiv", "verkauft wurde"));
        assert!(has("Die Tür ist geschlossen worden.", "passiv", "geschlossen worden"));
        assert!(!cats("Sie ist nach Hause gegangen.", &Opts::default()).iter().any(|x| x.0 == "passiv"));
        assert!(!cats("Er wurde müde und alt.", &Opts::default()).iter().any(|x| x.0 == "passiv"));
        assert!(!cats("Sie wird morgen kommen.", &Opts::default()).iter().any(|x| x.0 == "passiv"));
        assert!(!cats("Er hat das Buch gelesen.", &Opts::default()).iter().any(|x| x.0 == "passiv"));
        let en = Opts { lang: "en".into(), ..Default::default() };
        assert!(cats("The door was quickly opened.", &en).iter().any(|x| x.0 == "passiv"));
    }
    #[test]
    fn dialog_bleibt_verschont() {
        assert!(!has("„Das ist eigentlich egal“, sagte er.", "fuellwort", "eigentlich"));
        assert!(has("Das war eigentlich egal.", "fuellwort", "eigentlich"));
        let m = analyze(&["»Ja«, sagte er.".to_string()], &Opts::default()).metrics;
        assert!(m.dialogue > 0.2 && m.dialogue < 0.5, "{}", m.dialogue);
        assert_eq!(dialogue_ranges("Er sagte: “Don’t go” und ging.").len(), 1);
    }
    #[test]
    fn rede_ueber_absaetze() {
        let b: Vec<String> = ["„Ich ging hin. Es war dunkel.", "Ich hatte Angst.", "Dann kam er.“ Sie schwieg.", "Ich stand auf."].iter().map(|x| x.to_string()).collect();
        let d = dialogue_blocks(&b);
        assert_eq!((d[0].len(), d[1].clone(), d[2].len(), d[3].len()), (1, vec![(0, b[1].len())], 1, 0));
        // If only one closing sign is missing, the rest of the story remains
        let b: Vec<String> = ["„Komm her.", "Sie ging.", "„Warum?“, fragte er."].iter().map(|x| x.to_string()).collect();
        assert!(dialogue_blocks(&b)[1].is_empty());
        assert!(dialogue_ranges("Er kam aus dem Gasthof „Zum grünen Baum“ und lief.").is_empty());
        assert_eq!(dialogue_ranges("Da rief er laut „Halt“ und lief.").len(), 1);
    }
    #[test]
    fn wiederholung_mit_kompositum() {
        assert!(has("Das alte Haus stand leer. Vor der Haustür lag Laub.", "wiederholung", "Haustür"));
        assert!(!has("Das alte Haus stand leer. Im Garten lag Laub.", "wiederholung", "Garten"));
    }
    #[test]
    fn saetze() {
        assert_eq!(sentences("Er kam z. B. am 3. Mai. Dr. Weiß wartete! „Wirklich?“, fragte er.").len(), 3);
        assert_eq!(sentences("Es war 1999. Danach kam nichts.").len(), 2);
    }
    #[test]
    fn schnell() {
        let t: Vec<String> = (0..40).map(|i| format!("Der alte Müller ging am Abend Nummer {i} langsam über die Brücke, während der Regen auf das Dach der Mühle fiel und niemand ihn hörte. Er dachte an seine Tochter. Die Lampe wurde vom Wind gelöscht, und das Haus lag im Dunkeln.")).collect();
        analyze(&t, &Opts::default());
        let s = std::time::Instant::now();
        let a = analyze(&t, &Opts::default());
        println!("{} Wörter in {:?}", a.metrics.words, s.elapsed());
        assert!(a.metrics.words > 1500);
    }
}
#[cfg(test)]
mod sprachtests {
    use super::*;
    #[test]
    fn zerlegen() {
        let d = sprache::get(true).expect("Sprachdaten fehlen");
        for (w, p) in [("Haustürschlüssel", "haus tür schlüssel"), ("Arbeitszimmer", "arbeit zimmer"), ("Kinderwagen", "kind wagen"), ("Donaudampfschifffahrt", "donau dampf schiff fahrt"), ("Freiheit", ""), ("Lehrerin", ""), ("Regenschirm", "regen schirm"), ("Straßenbahn", "straße bahn"), ("Universität", ""), ("Bahnhofsvorsteher", "bahn hof vorsteher"), ("Wohnung", ""), ("Geschichte", ""), ("Erinnerung", ""), ("Küchentisch", "küche tisch"), ("Sonnenuntergang", "sonne untergang"), ("Mitternacht", ""), ("Nachbarin", ""), ("Schriftsteller", "")] {
            assert_eq!(d.split(w).join(" "), p, "{w}");
        }
        for (w, g) in [("ging", "gehen"), ("Häusern", "Haus"), ("schönen", "schön"), ("abgeholt", "abholen"), ("Türen", "Tür"), ("nickte", "nicken"), ("Ging", "gehen"), ("großen", "groß")] {
            assert_eq!(d.lemma(w).as_deref(), Some(g));
        }
        assert!(d.zipf("groß").unwrap() > 5.0 && d.zipf("Straße").unwrap() > 4.5);
        let t = "Plötzlich stand sie auf. Er nickte. Plötzlich war es still. Sie nickte. Er lief plötzlich los und nickte ihr zu. Das Haus lag still.";
        let f = frequencies(&[t.repeat(3)], "de", 50);
        assert!(f.iter().find(|x| x.word.to_lowercase() == "plötzlich").unwrap().ratio.unwrap() > 100.0);
    }
}

#[cfg(test)]
mod blick {
    use super::*;
    #[test]
    fn blick_auf_eines() {
        let b = vec!["Sie lief. „Komm schnell“, rief er.".to_string(), "Der alte Hund 🐕 schlief unter dem großen Tisch, während draußen langsam der Regen auf die Straße fiel und niemand ihn bemerkte.".to_string()];
        let w = |k: &str| focus(&b, "de", k).into_iter().map(|(i, s, e, l)| (String::from_utf16_lossy(&b[i].encode_utf16().skip(s).take(e - s).collect::<Vec<_>>()), l)).collect::<Vec<_>>();
        assert_eq!(w("dialog"), [("„Komm schnell“".to_string(), 0)]);
        assert_eq!(w("erzaehlung").len(), 3);
        let s = w("satzlaenge");
        assert_eq!((s[0].1, s.last().unwrap().1), (0, 3), "{s:?}");
        assert!(w("adjektiv").iter().any(|x| x.0 == "alte") && w("adjektiv").iter().any(|x| x.0 == "großen"), "{:?}", w("adjektiv"));
    }
}
