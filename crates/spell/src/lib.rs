//! Rechtschreibung. Das Wörterbuch ist eine Datei des Nutzers und nie Teil des Programms.
use anyhow::{anyhow, Result};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

pub struct Speller {
    d: spellbook::Dictionary,
    /// Ergebnis je Wort: Ein Roman benutzt dieselben Wörter tausendfach
    seen: Mutex<HashMap<String, bool>>,
    german: bool,
    swiss: bool,
}
/// Fehler im Text: Lage in UTF-16-Einheiten, wie der Editor zählt.
#[derive(Debug, Clone, PartialEq)]
pub struct Miss {
    pub from: usize,
    pub to: usize,
    pub word: String,
}
/// Hunspell-Dateien nennen ihre Kodierung in der .aff-Datei selbst.
fn decode(b: &[u8], set: &str) -> String {
    let e = encoding_rs::Encoding::for_label(set.as_bytes()).unwrap_or(encoding_rs::UTF_8);
    e.decode(b).0.into_owned()
}
impl Speller {
    pub fn load(aff: &Path, dic: &Path, lang: &str) -> Result<Speller> {
        let a = std::fs::read(aff)?;
        let set = String::from_utf8_lossy(&a).lines().find_map(|l| l.trim_start_matches('\u{feff}').strip_prefix("SET ").map(|s| s.trim().to_string())).unwrap_or("UTF-8".into());
        let d = std::fs::read(dic)?;
        let d = spellbook::Dictionary::new(&decode(&a, &set), &decode(&d, &set)).map_err(|e| anyhow!("Das Wörterbuch kann nicht gelesen werden: {e}"))?;
        Ok(Speller { d, seen: Default::default(), german: lang.starts_with("de"), swiss: lang == "de-CH" })
    }
    fn raw(&self, w: &str) -> bool {
        let mut g = self.seen.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(b) = g.get(w) {
            return *b;
        }
        let ok = self.d.check(w);
        if g.len() > 200_000 {
            g.clear();
        }
        g.insert(w.to_string(), ok);
        ok
    }
    /// Ein Wort prüfen, mit den Freiheiten, die ein Erzähltext braucht.
    pub fn ok(&self, w: &str) -> bool {
        let w = w.replace('’', "'");
        let w = w.trim_matches('\'');
        if w.chars().count() < 2 || w.chars().any(|c| c.is_ascii_digit()) {
            return true;
        }
        // Abkürzungen wie USA, ADAC
        if w.chars().count() <= 6 && w.chars().all(|c| c.is_uppercase()) {
            return true;
        }
        if self.raw(w) {
            return true;
        }
        // Satzanfang: „Gestern“ steht klein im Wörterbuch
        let mut c = w.chars();
        let low: String = c.next().map(|x| x.to_lowercase().collect::<String>()).unwrap_or_default() + c.as_str();
        if low != w && self.raw(&low) {
            return true;
        }
        if self.german {
            // Umgangssprachlich verkürzt: hab', geh', ich's, wenn's, 'nen
            for e in ["'s", "'n", "'ne", "'nen", "'nem", "'m", "'ner"] {
                if let Some(b) = w.strip_suffix(e) {
                    if b.chars().count() > 1 && self.ok(b) {
                        return true;
                    }
                }
            }
            if ["s", "n", "ne", "nen", "nem", "ner", "nes", "türlich", "raus", "rein", "rauf", "runter", "rüber"].contains(&w) {
                return true;
            }
            // Verkürzte Verben ohne Zeichen: hab, sag, komm, hätt, würd
            if self.raw(&format!("{low}e")) && w.chars().count() > 2 && w == low {
                return true;
            }
            if w != low && self.compound(w) {
                return true;
            }
            if zahlwort(&w.to_lowercase()) || self.trennbar(&low) {
                return true;
            }
            if self.swiss && self.raw(&w.replace("ss", "ß")) {
                return true;
            }
        }
        false
    }
    /// Gebeugte trennbare Verben, die im Wörterbuch fehlen: „kaputtging“, „vorbeischlich“.
    fn trennbar(&self, w: &str) -> bool {
        const VOR: [&str; 37] = ["auseinander", "kaputt", "schief", "zurück", "herunter", "hinunter", "herauf", "hinauf", "heraus", "hinaus", "herein", "hinein", "herüber", "hinüber", "hervor", "herum", "umher", "vorbei", "vorüber", "voran", "voraus", "vorwärts", "weiter", "zusammen", "entgegen", "entlang", "empor", "davon", "dahin", "herbei", "hinzu", "herab", "hinab", "zurecht", "nieder", "fest", "fort"];
        // Kleine Wörter, die nur aneinandergerutscht sind: „weiterdann“
        const NICHT: [&str; 34] = ["dann", "wenn", "aber", "oder", "nicht", "auch", "noch", "nach", "eine", "einem", "einen", "einer", "sich", "sind", "über", "unter", "immer", "schon", "doch", "denn", "dass", "hier", "mehr", "sehr", "ohne", "alle", "alles", "dies", "diese", "kein", "mein", "sein", "ihre", "beim"];
        VOR.iter().filter_map(|v| w.strip_prefix(v)).any(|r| r.chars().count() >= 4 && !NICHT.contains(&r) && self.raw(r))
    }
    /// Seltene, aber richtig gebildete Zusammensetzung aus zwei Hauptwörtern: „Uhupopulation“, „Kontostandsabfrage“.
    fn compound(&self, w: &str) -> bool {
        // Nach diesen Endungen steht im Deutschen immer ein Fugen-s, sonst nur, wenn der erste Teil selbst eine Zusammensetzung ist
        const NEEDS: [&str; 10] = ["ung", "heit", "keit", "ion", "tät", "schaft", "ling", "tum", "ing", "sal"];
        let n: Vec<(usize, char)> = w.char_indices().collect();
        if n.len() < 10 || n.iter().skip(1).any(|c| !c.1.is_lowercase()) {
            return false;
        }
        let noun = |s: &str| {
            let mut c = s.chars();
            let up: String = c.next().map(|x| x.to_uppercase().collect::<String>()).unwrap_or_default() + c.as_str();
            // Nur echte Hauptwörter: klein geschrieben darf es sie nicht geben, sonst passt fast alles zusammen
            self.raw(&up) && !self.raw(&up.to_lowercase())
        };
        (4..=n.len() - 5).any(|k| {
            let (a, b) = w.split_at(n[k].0);
            if !noun(b) {
                return false;
            }
            let need = NEEDS.iter().any(|e| a.ends_with(e));
            if !need && noun(a) {
                return true;
            }
            a.strip_suffix('s').is_some_and(|x| x.chars().count() >= 4 && noun(x) && (NEEDS.iter().any(|e| x.ends_with(e)) || x.chars().count() >= 9))
        })
    }
    /// Text prüfen. `known` kennt Namen aus dem Codex und das eigene Wörterbuch.
    pub fn check(&self, text: &str, known: &dyn Fn(&str) -> bool) -> Vec<Miss> {
        let mut out = vec![];
        let c: Vec<(usize, char)> = text.char_indices().collect();
        let mut u = 0;
        let mut i = 0;
        let letter = |c: char| c.is_alphabetic();
        while i < c.len() {
            if !letter(c[i].1) {
                u += c[i].1.len_utf16();
                i += 1;
                continue;
            }
            let (s, su) = (i, u);
            while i < c.len() && (letter(c[i].1) || c[i].1.is_ascii_digit() || c[i].1 == '\u{ad}' || (matches!(c[i].1, '\'' | '’') && i + 1 < c.len() && letter(c[i + 1].1))) {
                u += c[i].1.len_utf16();
                i += 1;
            }
            let end = c.get(i).map(|x| x.0).unwrap_or(text.len());
            let w = text[c[s].0..end].replace('\u{ad}', "");
            // Webadressen, E-Mail, Dateinamen
            let around = (s > 1 && c[s - 1].1 == '.' && letter(c[s - 2].1) && c[s].1.is_lowercase()) || (s > 0 && c[s - 1].1.is_ascii_digit()) || (s > 0 && matches!(c[s - 1].1, '@' | '/' | '\\' | '_' | '#')) || (i < c.len() && (matches!(c[i].1, '@' | '\\' | '_') || (c[i].1 == '.' && i + 1 < c.len() && c[i + 1].1.is_lowercase()) || (c[i].1 == ':' && c.get(i + 1).is_some_and(|x| x.1 == '/'))));
            let dot = i < c.len() && c[i].1 == '.' && w.chars().count() <= 4;
            // Ergänzungsstrich: „Haus-“ in „Haus- und Hof“
            let dash = i < c.len() && matches!(c[i].1, '-' | '\u{2011}');
            if around || known(&w) || self.ok(&w) || (dot && self.raw(&format!("{w}."))) || (dash && (self.raw(&format!("{w}-")) || self.raw(&format!("{}-", w.to_lowercase())))) {
                continue;
            }
            // Bindestrichwort als Ganzes: „E-Mail“, „Make-up“
            let (mut a, mut b) = (s, i);
            while a > 1 && c[a - 1].1 == '-' && letter(c[a - 2].1) {
                a -= 1;
                while a > 0 && letter(c[a - 1].1) {
                    a -= 1;
                }
            }
            while b + 1 < c.len() && c[b].1 == '-' && letter(c[b + 1].1) {
                b += 1;
                while b < c.len() && letter(c[b].1) {
                    b += 1;
                }
            }
            if (a, b) != (s, i) {
                let full = &text[c[a].0..c.get(b).map(|x| x.0).unwrap_or(text.len())];
                if known(full) || self.raw(full) {
                    continue;
                }
            }
            out.push(Miss { from: su, to: u, word: w });
        }
        out
    }
    pub fn suggest(&self, w: &str) -> Vec<String> {
        let mut v = vec![];
        self.d.suggest(w, &mut v);
        // „einigem-al“, „einigem al“: zerhackte Wörter helfen niemandem
        v.retain(|x| (w.contains('-') || !x.contains('-')) && x.split(' ').all(|y| y.chars().count() > 2 || !x.contains(' ')));
        v.truncate(7);
        v
    }
}

/// Ausgeschriebene Zahlen: „zweitausendzehn“, „dreiundvierzigste“. Das Wörterbuch kennt nur die häufigen.
fn zahlwort(w: &str) -> bool {
    const TEIL: [&str; 27] = ["hundert", "tausend", "sieben", "zwanzig", "dreißig", "dreissig", "vierzig", "fünfzig", "sechzig", "siebzig", "achtzig", "neunzig", "zwölf", "sechs", "sech", "sieb", "zwei", "drei", "vier", "fünf", "acht", "neun", "zehn", "eins", "ein", "elf", "und"];
    const ENDE: [&str; 17] = ["", "ste", "sten", "ster", "stes", "stem", "te", "ten", "ter", "tes", "tem", "mal", "fach", "jährig", "jährige", "jährigen", "jähriger"];
    fn rest(w: &str, n: usize, was: &str) -> bool {
        (n > 1 && was != "und" && was != "sech" && was != "sieb" && ENDE.contains(&w)) || TEIL.iter().any(|t| (*t != "und" || (n > 0 && was != "und")) && (*t != was) && w.strip_prefix(t).is_some_and(|r| (!matches!(*t, "sech" | "sieb") || r.starts_with("zehn")) && rest(r, n + 1, t)))
    }
    rest(w, 0, "")
}
#[cfg(test)]
mod tests {
    use super::*;
    /// Kleines eigenes Wörterbuch, damit der Test ohne fremde Dateien läuft.
    fn s(lang: &str) -> Speller {
        let d = std::env::temp_dir().join(format!("suite-spell-{}-{lang}-{:?}", std::process::id(), std::thread::current().id()).replace(['(', ')'], ""));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.aff"), "SET UTF-8\nTRY esianrtolcdugmphbyfvkwqxz\n").unwrap();
        let w = ["Haus", "Tür", "Haustür", "gehen", "geht", "ging", "gestern", "sie", "ich", "habe", "gehe", "nach", "und", "Hof", "Haus-", "Wirtschaft", "Journalist", "Kontostand", "Abfrage", "Straße", "E-Mail", "z.B.", "Dr.", "war", "groß"];
        std::fs::write(d.join("a.dic"), format!("{}\n{}\n", w.len(), w.join("\n"))).unwrap();
        Speller::load(&d.join("a.aff"), &d.join("a.dic"), lang).unwrap()
    }
    #[test]
    fn erzaehltext() {
        let k = |w: &str| w == "Greta";
        let f = |t: &str, l: &str| s(l).check(t, &k).into_iter().map(|m| m.word).collect::<Vec<_>>();
        assert_eq!(f("Gestern ging Greta nach Haus- und Hof. Ich hab’s, ich geh nach Haustür. USA, Dr. Greta, 3km.", "de"), Vec::<String>::new());
        assert_eq!(f("Sie gign nach Hausstür. www.beispiel.de, ich@haus.de, E-Mail", "de"), ["gign", "Hausstür"]);
        assert_eq!(f("Kontostandsabfrage Wirtschaftsjournalist Wirtschaftjournalist", "de"), ["Wirtschaftjournalist"]);
        assert_eq!((f("Strasse gross", "de").len(), f("Strasse gross", "de-CH").len()), (2, 0));
    }
    #[test]
    fn zahlen_und_trennbare_verben() {
        for w in ["zweitausendzehn", "dreiundvierzig", "neunzehnhundertvierundachtzig", "siebzehnte", "zweiundzwanzigsten", "dreihundertfach", "zweitausend"] {
            assert!(zahlwort(w), "{w}");
        }
        for w in ["zweiund", "undzwei", "einund", "sechzwei", "zweizwei", "tausendund", "zweitausned"] {
            assert!(!zahlwort(w), "{w}");
        }
        let x = s("de");
        assert!(x.ok("kaputtging") && x.ok("vorbeiging") && !x.ok("kaputtgign") && !x.ok("weiternach"));
    }
    #[test]
    fn lage_in_utf16() {
        let m = s("de").check("🙂 und gign", &|_| false);
        assert_eq!((m[0].from, m[0].to), (7, 11));
    }
}
