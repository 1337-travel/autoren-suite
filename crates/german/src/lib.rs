//! German grammar and punctuation without internet.
//! The basis are rules and word forms of LanguageTool prepared by nlprule. In addition, there are own rules for what is only written in Java: that and that, commas, congruence, characters in literal speech.
use anyhow::{anyhow, Result};
use nlprule::types::Token;
use nlprule::{Rules, Tokenizer};
#[path = "frequent.rs"]
mod haeufig;
mod own;
mod say;

#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    /// Situation in UTF-16 units
    pub from: usize,
    pub to: usize,
    pub msg: String,
    pub rep: Vec<String>,
    pub rule: String,
}
pub struct German {
    tk: Tokenizer,
    rules: Rules,
}
/// Style checks the style check, quotation marks and strokes sets the typography. Figures are also allowed to talk as they want.
const OFF: &[&str] = &["TYPOGRAPHY", "STYLE", "COLLOQUIALISMS", "REDUNDANCY", "GENDER_NEUTRALITY", "EMPFOHLENE_RECHTSCHREIBUNG", "CORRESPONDENCE", "SEMANTICS", "PROPER_NOUNS"];
/// From the disabled groups, however: "greater as
const ON: &[&str] = &["KOMP_WIE"];
/// Individual rules, which are too often wrong in narrative texts or which makes a separate rule better.
const SKIP: &[&str] = &["ZU_KOMMA_ALS", "DOPPELTES_AUSRUFEZEICHEN", "DOPPELTE_SATZZEICHEN", "AUSLASSUNGSPUNKTE", "XJAEHRIG", "INDIREKTE_FRAGE", "FRAGEZEICHEN_STATT_PUNKT", "PUNKT_ENDE_DIREKTE_REDE", "NAJA_NA_JA", "EMAIL", "NIX", "INFINITIV_MIT_ZU", "FEHLERHAFTES_KOMMA_ALLG", "FALSCHES_RELATIVPRONOMEN", "PRAEP_PLUS_VERB", "BESTES_GEBEN", "FRAGEZEICHEN_NACH_DIREKTER_REDE", "ZEICHENSETZUNG_DIREKTE_REDE", "HIN_UND_WIDER", "DOPPELPUNKT_GROSS", "SONDER", "MAKE_UP", "MAENNER_VS_LEUTE", "LIEBE_SUBST"];

/// A word and its possible forms, for example SUB:NOM:SIN:NEU.
pub(crate) struct W<'a> {
    pub w: &'a str,
    pub low: String,
    pub a: usize,
    pub b: usize,
    pub space: bool,
    pub tags: Vec<&'a str>,
}
impl<'a> W<'a> {
    fn new(t: &'a Token<'a>) -> Self {
        let c = t.span().char().clone();
        W { w: t.word().as_str(), low: t.word().as_str().to_lowercase(), a: c.start, b: c.end, space: t.has_space_before(), tags: t.word().tags().iter().map(|x| x.pos().as_str()).filter(|p| !p.is_empty() && *p != "SENT_END" && *p != "UNKNOWN").collect() }
    }
    pub fn is(&self, l: &[&str]) -> bool {
        l.contains(&self.low.as_str())
    }
    pub fn any(&self, f: impl Fn(&str) -> bool) -> bool {
        self.tags.iter().any(|t| f(t))
    }
    pub fn all(&self, f: impl Fn(&str) -> bool) -> bool {
        !self.tags.is_empty() && self.tags.iter().all(|t| f(t))
    }
    pub fn word(&self) -> bool {
        self.w.chars().next().is_some_and(char::is_alphabetic)
    }
    pub fn upper(&self) -> bool {
        self.w.chars().next().is_some_and(char::is_uppercase)
    }
}
impl German {
    pub fn new(tokenizer: &[u8], rules: &[u8]) -> Result<German> {
        Ok(German { tk: Tokenizer::from_reader(tokenizer).map_err(|e| anyhow!("{e}"))?, rules: Rules::from_reader(rules).map_err(|e| anyhow!("{e}"))? })
    }
    /// Does the lexicon not know the word? This applies to names, but also to rare compositions.
    pub fn unbekannt(&self, w: &str) -> bool {
        !self.tk.pipe(w).any(|s| s.tokens().iter().any(|t| t.word().tags().iter().any(|x| !matches!(x.pos().as_str(), "" | "UNKNOWN" | "SENT_END" | "SENT_START"))))
    }
    /// Check a paragraph.
    pub fn check(&self, text: &str, swiss: bool) -> Vec<Hit> {
        // Character position → UTF-16
        let mut u = Vec::with_capacity(text.len() + 1);
        let mut n = 0;
        for c in text.chars() {
            u.push(n);
            n += c.len_utf16();
        }
        u.push(n);
        let mut raw: Vec<(usize, usize, String, Vec<String>, String)> = vec![];
        for s in self.rules.suggest(text, &self.tk) {
            let mut id = s.source().split('/');
            let (cat, rule) = (id.next().unwrap_or(""), id.next().unwrap_or(""));
            if OFF.contains(&cat) && !ON.contains(&rule) || SKIP.contains(&rule) {
                continue;
            }
            let c = s.span().char().clone();
            // "in replay, "in the forest: old dative-e, no missing h
            if rule == "IM_IHM" && text.chars().skip(c.end).skip_while(|x| x.is_whitespace()).take_while(|x| x.is_alphabetic()).last() == Some('e') {
                continue;
            }
            raw.push((c.start, c.end, say::meldung(rule, s.message()), s.replacements().iter().take(4).map(|x| x.to_string()).collect(), rule.to_string()));
        }
        for s in self.tk.pipe(text) {
            let t: Vec<W> = s.tokens().iter().map(W::new).collect();
            own::check(&t, &mut raw);
        }
        let c: Vec<char> = text.chars().collect();
        let mut i = 0;
        while i < c.len() {
            let a = i;
            while i < c.len() && c[i].is_alphabetic() {
                i += 1;
            }
            if i > a {
                let w: String = c[a..i].iter().collect();
                if let Some(r) = haeufig::richtig(&w) {
                    raw.push((a, i, format!("Das Wort schreibt man „{r}“."), vec![r], "TIPPFEHLER".into()));
                }
            } else {
                i += 1;
            }
        }
        own::speech(text, &mut raw);
        raw.sort_by_key(|x| (x.0, std::cmp::Reverse(x.1)));
        let chars: Vec<char> = text.chars().collect();
        let mut end = 0;
        let mut out: Vec<Hit> = vec![];
        for (a, b, msg, mut rep, rule) in raw {
            if a < end || b <= a || b > chars.len() {
                continue;
            }
            let old: String = chars[a..b].iter().collect();
            if swiss {
                rep.iter_mut().for_each(|r| *r = r.replace('ß', "ss"));
            }
            rep.retain(|r| *r != old);
            end = b;
            out.push(Hit { from: u[a], to: u[b], msg, rep, rule });
        }
        out
    }
}
#[cfg(test)]
mod tests;
