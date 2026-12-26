//! Rechtschreibung: Wörterbuch laden (auf Wunsch des Nutzers), prüfen, eigene Wörter.
use crate::{write_file, App, A};
use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use suite_spell::Speller;

/// (Sprache, Adresse ohne Endung, Name). Die Lizenzen der Wörterbücher stehen bei den Quellen.
const LO: &str = "https://raw.githubusercontent.com/LibreOffice/dictionaries/master";
const WO: &str = "https://raw.githubusercontent.com/wooorm/dictionaries/main/dictionaries";
const SOURCES: [(&str, &str, &str, &str); 26] = [
    ("de", LO, "de/de_DE_frami", "Deutsch"),
    ("de-AT", LO, "de/de_AT_frami", "Deutsch (Österreich)"),
    ("de-CH", LO, "de/de_CH_frami", "Deutsch (Schweiz)"),
    ("en", LO, "en/en_US", "Englisch (USA)"),
    ("en-GB", LO, "en/en_GB", "Englisch (Großbritannien)"),
    ("fr", WO, "fr/index", "Französisch"),
    ("es", LO, "es/es_ES", "Spanisch"),
    ("it", LO, "it_IT/it_IT", "Italienisch"),
    ("pt", LO, "pt_PT/pt_PT", "Portugiesisch"),
    ("nl", LO, "nl_NL/nl_NL", "Niederländisch"),
    ("sv", WO, "sv/index", "Schwedisch"),
    ("nb", LO, "no/nb_NO", "Norwegisch"),
    ("pl", LO, "pl_PL/pl_PL", "Polnisch"),
    ("cs", LO, "cs_CZ/cs_CZ", "Tschechisch"),
    ("sk", LO, "sk_SK/sk_SK", "Slowakisch"),
    ("hu", LO, "hu_HU/hu_HU", "Ungarisch"),
    ("ro", LO, "ro/ro_RO", "Rumänisch"),
    ("hr", LO, "hr_HR/hr_HR", "Kroatisch"),
    ("sl", LO, "sl_SI/sl_SI", "Slowenisch"),
    ("el", LO, "el_GR/el_GR", "Griechisch"),
    ("ru", LO, "ru_RU/ru_RU", "Russisch"),
    ("uk", LO, "uk_UA/uk_UA", "Ukrainisch"),
    ("bg", LO, "bg_BG/bg_BG", "Bulgarisch"),
    ("ar", LO, "ar/ar", "Arabisch"),
    ("he", LO, "he_IL/he_IL", "Hebräisch"),
    ("", "", "", ""),
];
#[derive(Default)]
pub struct Spell(Mutex<Option<(String, Arc<Speller>)>>);
/// Wörterbuch zu einer Buchsprache. Leer: Es gibt keins, dann prüft das Betriebssystem.
fn norm(l: &str) -> &'static str {
    let find = |k: &str| SOURCES.iter().find(|s| !s.0.is_empty() && s.0 == k).map(|s| s.0);
    find(l).or_else(|| find(l.split('-').next().unwrap_or(""))).unwrap_or("")
}
impl App {
    fn dict(&self, l: &str) -> (PathBuf, PathBuf) {
        let d = self.cfg.join("woerterbuch");
        (d.join(format!("{l}.aff")), d.join(format!("{l}.dic")))
    }
    fn speller(&self, l: &str) -> Result<Option<Arc<Speller>>> {
        let mut g = self.sp.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((k, s)) = g.as_ref() {
            if k == l {
                return Ok(Some(s.clone()));
            }
        }
        let (a, d) = self.dict(l);
        if !a.exists() || !d.exists() {
            return Ok(None);
        }
        let s = Arc::new(Speller::load(&a, &d, l)?);
        *g = Some((l.into(), s.clone()));
        Ok(Some(s))
    }
    pub(crate) fn own_words(&self) -> Vec<String> {
        std::fs::read_to_string(self.cfg.join("eigene-woerter.txt")).unwrap_or_default().lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()
    }
    /// Namen aus dem Codex und eigene Wörter: Sie sind nie falsch geschrieben.
    pub(crate) fn names(&self) -> HashSet<String> {
        let mut names: HashSet<String> = self.own_words().into_iter().collect();
        self.with(|p| {
            for (_, e) in p.collection("codex").as_object().into_iter().flatten() {
                for f in ["name", "aliases"] {
                    names.extend(e[f].as_str().unwrap_or("").split(|c: char| !c.is_alphabetic() && c != '\'' && c != '’').filter(|w| w.chars().count() > 1).map(str::to_string));
                }
            }
            if let Some(v) = p.collection("settings")["woerter"]["list"].as_array() {
                names.extend(v.iter().filter_map(|w| w.as_str().map(str::to_string)));
            }
            Ok(())
        })
        .ok();
        names
    }
    pub(crate) fn spell(&self, cmd: &str, a: &A) -> Result<Value> {
        let l = norm(a.so("lang").unwrap_or("de"));
        match cmd {
            "status" => Ok(json!({"ready": self.dict(l).0.exists(), "lang": l, "name": SOURCES.iter().find(|s| s.0 == l && !l.is_empty()).map(|s| s.3), "own": self.own_words()})),
            // Ein Klick des Nutzers: Wörterbuch aus der LibreOffice-Sammlung in das eigene Verzeichnis
            "load" => {
                let src = SOURCES.iter().find(|s| s.0 == l && !l.is_empty()).ok_or_else(|| anyhow!("Für diese Sprache gibt es kein Wörterbuch."))?;
                let (af, df) = self.dict(l);
                let hol = |basis: &str| -> Result<(Vec<u8>, Vec<u8>)> { Ok((crate::web::get(&format!("{basis}.aff"), 5_000_000)?.1, crate::web::get(&format!("{basis}.dic"), 40_000_000)?.1)) };
                // GitHub lässt manchmal eine Weile niemanden mehr laden. Dann kommt dasselbe Wörterbuch von jsDelivr
                let (aff, dic) = hol(&format!("{}/{}", src.1, src.2)).or_else(|e| hol(&format!("https://cdn.jsdelivr.net/npm/dictionary-{}/index", l.to_lowercase())).map_err(|_| e))?;
                std::fs::create_dir_all(self.cfg.join("woerterbuch"))?;
                write_file(&af, &aff)?;
                write_file(&df, &dic)?;
                *self.sp.0.lock().unwrap_or_else(|e| e.into_inner()) = None;
                match self.speller(l) {
                    Ok(Some(_)) => Ok(json!({"ready": true})),
                    r => {
                        std::fs::remove_file(&af).ok();
                        std::fs::remove_file(&df).ok();
                        r.and_then(|_| bail!("Das Wörterbuch kann nicht gelesen werden."))
                    }
                }
            }
            "check" => {
                let Some(s) = (if l.is_empty() { None } else { self.speller(l)? }) else { return Ok(json!({"missing": true})) };
                let names = self.names();
                let known = |w: &str| {
                    names.contains(w) || ["’s", "'s", "s", "ns", "n", "’", "'"].iter().any(|e| w.strip_suffix(e).is_some_and(|b| names.contains(b)))
                };
                let out: Vec<Value> = a.0["blocks"].as_array().map(|b| b.iter().map(|t| json!(s.check(t.as_str().unwrap_or(""), &known).into_iter().map(|m| json!([m.from, m.to])).collect::<Vec<_>>())).collect()).unwrap_or_default();
                Ok(json!({"hits": out}))
            }
            "suggest" => Ok(json!((if l.is_empty() { None } else { self.speller(l)? }).map(|s| s.suggest(a.s("word").unwrap_or(""))).unwrap_or_default())),
            "learn" | "forget" => {
                let w = a.s("word")?.trim().to_string();
                let mut v = self.own_words();
                v.retain(|x| *x != w);
                if cmd == "learn" && !w.is_empty() {
                    v.push(w);
                }
                v.sort();
                write_file(&self.cfg.join("eigene-woerter.txt"), (v.join("\n") + "\n").as_bytes())?;
                Ok(json!(v))
            }
            _ => bail!("Unbekannter Befehl: spell.{cmd}"),
        }
    }
}
