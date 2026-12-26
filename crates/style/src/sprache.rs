//! Sprachdaten: Wortarten (gemitteltes Perzeptron), Grundformen und Worthäufigkeiten.
//! Die Daten sind eigene Dateien neben dem Programm (CC BY-SA, siehe `daten/LIESMICH.md`). Fehlen sie, gelten die einfachen Regeln.
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::OnceLock;

pub const TAGS: [&str; 24] = ["NOUN", "PROPN", "ADJ", "ADJD", "ADV", "VERB.Fin", "VERB.Inf", "VERB.Part", "AUX.Fin", "AUX.Inf", "AUX.Part", "DET", "PRON", "ADP", "CCONJ", "SCONJ", "PART", "NUM", "INTJ", "PUNCT", "SYM", "X", "VZ", "?"];
pub const PART: u8 = 7;
pub const INF: u8 = 6;
pub const NOUN: u8 = 0;
pub const PROPN: u8 = 1;
pub const ADJ: u8 = 2;
pub const ADJD: u8 = 3;
pub const ADV: u8 = 4;

pub struct Sprache {
    weights: HashMap<u32, Vec<(u8, i8)>>,
    /// Eindeutige, häufige Wörter: spart Rechenzeit
    fixed: HashMap<String, u8>,
    lemma: fst::Map<Vec<u8>>,
    suffix: Vec<String>,
    freq: fst::Map<Vec<u8>>,
}

pub fn hash(kind: u8, a: &str, b: &str) -> u32 {
    let mut h = 0x811c_9dc5u32 ^ kind as u32;
    for x in a.bytes().chain([0xff]).chain(b.bytes()) {
        h = (h ^ x as u32).wrapping_mul(0x0100_0193);
    }
    h ^ (h >> 15)
}
fn tail(w: &str, n: usize) -> &str {
    let mut it = w.char_indices().rev();
    let p = (0..n).filter_map(|_| it.next()).last().map(|x| x.0).unwrap_or(0);
    &w[p..]
}
fn shape(w: &str) -> &'static str {
    let mut c = w.chars();
    let f = c.next().unwrap_or(' ');
    if f.is_numeric() {
        "0"
    } else if !f.is_alphabetic() {
        "."
    } else if f.is_uppercase() {
        if c.next().is_some_and(|x| x.is_uppercase()) { "XX" } else { "Xx" }
    } else {
        "x"
    }
}
/// Merkmale eines Worts. Training und Programm benutzen dieselbe Funktion.
pub fn features(low: &[String], raw: &[&str], i: usize, p1: u8, p2: u8, out: &mut Vec<u32>) {
    out.clear();
    let g = |k: isize| -> &str {
        let j = i as isize + k;
        if j < 0 { "^" } else { low.get(j as usize).map(|s| s.as_str()).unwrap_or("$") }
    };
    let (t1, t2) = (TAGS[p1 as usize], TAGS[p2 as usize]);
    let w = g(0);
    let first = if i == 0 || raw[i - 1].chars().all(|c| !c.is_alphanumeric() && c != ',') { "S" } else { "" };
    out.extend([
        hash(0, "", ""),
        hash(1, w, ""),
        hash(2, tail(w, 1), ""),
        hash(3, tail(w, 2), ""),
        hash(4, tail(w, 3), ""),
        hash(5, tail(w, 4), ""),
        hash(6, &w.chars().take(2).collect::<String>(), ""),
        hash(7, shape(raw[i]), first),
        hash(8, t1, ""),
        hash(9, t1, t2),
        hash(10, t1, w),
        hash(11, g(-1), ""),
        hash(12, g(1), ""),
        hash(13, g(-2), ""),
        hash(14, g(2), ""),
        hash(15, tail(g(-1), 3), ""),
        hash(16, tail(g(1), 3), ""),
        hash(17, raw.get(i + 1).map(|r| shape(r)).unwrap_or("$"), shape(raw[i])),
        hash(18, tail(w, 3), t1),
        hash(19, tail(w, 2), raw.get(i + 1).map(|r| shape(r)).unwrap_or("$")),
        hash(20, g(1), w),
    ]);
}

static DIR: OnceLock<PathBuf> = OnceLock::new();
/// Ordner mit den Sprachdaten festlegen (vor der ersten Prüfung).
pub fn set_dir(p: PathBuf) {
    let _ = DIR.set(p);
}
/// Eine Datei aus den mitgelieferten Sprachdaten.
pub fn read(n: &str) -> Option<Vec<u8>> {
    let dirs = [DIR.get().cloned(), std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("Sprachdaten"))), Some(PathBuf::from("/usr/share/autoren-suite/Sprachdaten")), Some(PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/daten")))];
    dirs.into_iter().flatten().find_map(|d| std::fs::read(d.join(n)).ok())
}
pub fn get(de: bool) -> Option<&'static Sprache> {
    static D: OnceLock<Option<Sprache>> = OnceLock::new();
    static E: OnceLock<Option<Sprache>> = OnceLock::new();
    let load = |n: &str| read(n).and_then(|b| Sprache::parse(&b));
    if de { D.get_or_init(|| load("de.sprache")).as_ref() } else { E.get_or_init(|| load("en.sprache")).as_ref() }
}

struct Rd<'a>(&'a [u8]);
impl<'a> Rd<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.0.len() < n {
            return None;
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Some(a)
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn text(&mut self) -> Option<String> {
        let n = self.u8()? as usize;
        String::from_utf8(self.take(n)?.to_vec()).ok()
    }
}
impl Sprache {
    pub fn parse(b: &[u8]) -> Option<Sprache> {
        let mut r = Rd(b);
        if r.take(8)? != b"SPRACHE1" {
            return None;
        }
        let n = r.u32()?;
        let mut weights = HashMap::with_capacity(n as usize);
        for _ in 0..n {
            let h = r.u32()?;
            let k = r.u8()?;
            let v = (0..k).map(|_| Some((r.u8()?, r.u8()? as i8))).collect::<Option<Vec<_>>>()?;
            if v.iter().any(|x| x.0 as usize >= TAGS.len()) {
                return None;
            }
            weights.insert(h, v);
        }
        let fixed = (0..r.u32()?).map(|_| Some((r.text()?, r.u8()?.min(TAGS.len() as u8 - 1)))).collect::<Option<_>>()?;
        let suffix = (0..r.u32()?).map(|_| r.text()).collect::<Option<_>>()?;
        let n = r.u32()? as usize;
        let lemma = fst::Map::new(r.take(n)?.to_vec()).ok()?;
        let n = r.u32()? as usize;
        let freq = fst::Map::new(r.take(n)?.to_vec()).ok()?;
        Some(Sprache { weights, fixed, lemma, suffix, freq })
    }
    /// Wortarten eines Satzes. `raw` enthält auch die Satzzeichen.
    pub fn tag(&self, raw: &[&str]) -> Vec<u8> {
        let low: Vec<String> = raw.iter().map(|w| w.to_lowercase()).collect();
        let mut out = Vec::with_capacity(raw.len());
        let (mut p1, mut p2) = (23u8, 23u8);
        let mut f = Vec::with_capacity(24);
        for i in 0..raw.len() {
            let t = self.fixed.get(raw[i]).copied().unwrap_or_else(|| {
                features(&low, raw, i, p1, p2, &mut f);
                let mut s = [0i32; TAGS.len()];
                for h in &f {
                    if let Some(w) = self.weights.get(h) {
                        for (t, v) in w {
                            s[*t as usize] += *v as i32;
                        }
                    }
                }
                (0..TAGS.len() - 1).max_by_key(|t| (s[*t], usize::MAX - t)).unwrap() as u8
            });
            out.push(t);
            p2 = p1;
            p1 = t;
        }
        out
    }
    /// Grundform, falls bekannt: „ging“ → „gehen“.
    pub fn lemma(&self, w: &str) -> Option<String> {
        let try1 = |w: &str| {
            let v = self.lemma.get(w)?;
            let (cut, s) = ((v & 63) as usize, (v >> 6) as usize);
            let keep: String = w.chars().take(w.chars().count().checked_sub(cut)?).collect();
            Some(keep + self.suffix.get(s)?)
        };
        try1(w).or_else(|| if w.starts_with(char::is_uppercase) { try1(&w.to_lowercase()) } else { None })
    }
    /// Häufigkeit in gewöhnlichen Texten als Zehnerlogarithmus je Milliarde Wörter („plötzlich“ etwa 4,9). None = selten oder unbekannt.
    pub fn zipf(&self, lemma: &str) -> Option<f64> {
        self.freq.get(lemma.to_lowercase()).map(|x| x as f64 / 100.0)
    }
    /// Zusammengesetztes Hauptwort zerlegen: „Haustürschlüssel“ → haus, tür, schlüssel. Nur Teile, die selbst Hauptwörter sind.
    pub fn split(&self, w: &str) -> Vec<String> {
        let low: Vec<char> = w.to_lowercase().chars().collect();
        if low.len() < 7 {
            return vec![];
        }
        // „Schriftsteller“ ist kein Teller aus Schrift
        if ["schriftsteller", "schauspieler", "mitternacht", "augenblick", "urlaub", "gegenwart"].iter().any(|x| w.to_lowercase().starts_with(x)) {
            return vec![];
        }
        let v = self.cut(&low, 0).filter(|v| v.len() > 1).unwrap_or_default();
        v.into_iter().flat_map(|p| { let x = if p.chars().count() < low.len() { self.split(&p) } else { vec![] }; if x.is_empty() { vec![p] } else { x } }).collect()
    }
    fn is_noun(&self, w: &[char]) -> Option<String> {
        if w.len() < 3 {
            return None;
        }
        let up: String = w[0].to_uppercase().chain(w[1..].iter().copied()).collect();
        let v = self.lemma.get(&up)?;
        let _ = v;
        let l = self.lemma(&up)?;
        // Seltene Abkürzungen und Namen sind keine Bausteine
        let z = self.zipf(&l)?;
        (l.starts_with(char::is_uppercase) && z >= if w.len() == 3 { 4.2 } else { 3.2 }).then(|| l.to_lowercase())
    }
    fn cut(&self, w: &[char], depth: u8) -> Option<Vec<String>> {
        if depth > 0 {
            if let Some(l) = self.is_noun(w) {
                return Some(vec![l]);
            }
        }
        if depth > 3 {
            return None;
        }
        // Längsten hinteren Teil zuerst: das Grundwort steht rechts
        for p in 3..w.len().saturating_sub(2) {
            let Some(right) = self.is_noun(&w[p..]) else { continue };
            let left = &w[..p];
            for fuge in ["", "s", "es", "n", "en", "er", "e"] {
                let fl = fuge.chars().count();
                if left.len() < fl + 3 || !left.iter().collect::<String>().ends_with(fuge) {
                    continue;
                }
                let stem = &left[..left.len() - fl];
                if let Some(l) = self.is_noun(stem) {
                    return Some(vec![l, right]);
                }
                if let Some(mut v) = self.cut(stem, depth + 1) {
                    v.push(right);
                    return Some(v);
                }
            }
        }
        None
    }
}
