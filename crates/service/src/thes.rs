//! Synonyme: mitgeliefert für Deutsch (OpenThesaurus) und Englisch (WordNet), auf Wunsch eine eigene Datei von OpenThesaurus.
use crate::{write_file, App};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use suite_style::sprache;

/// Eine Zeile je Bedeutung, dazu ein Verzeichnis aller Wörter in Kleinschreibung.
struct Thes {
    lines: Vec<String>,
    index: HashMap<String, Vec<u32>>,
}
static CACHE: Mutex<Option<(String, Arc<Thes>)>> = Mutex::new(None);

/// Ohne Zusätze in Klammern: „flott (ugs.)“ wird „flott“.
fn bare(s: &str) -> String {
    let mut o = String::new();
    let mut d = 0;
    for c in s.chars() {
        match c {
            '(' => d += 1,
            ')' => d -= 1,
            c if d <= 0 => o.push(c),
            _ => {}
        }
    }
    o.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}
impl Thes {
    fn parse(t: &str) -> Thes {
        let lines: Vec<String> = t.lines().filter(|l| !l.starts_with('#') && l.contains(';')).map(str::to_string).collect();
        let mut index: HashMap<String, Vec<u32>> = HashMap::new();
        for (i, l) in lines.iter().enumerate() {
            for w in l.split(';') {
                let v = index.entry(bare(w)).or_default();
                if v.last() != Some(&(i as u32)) {
                    v.push(i as u32);
                }
            }
        }
        Thes { lines, index }
    }
    fn groups(&self, w: &str) -> Vec<Vec<String>> {
        let w = w.to_lowercase();
        let l = self.index.get(&w).map(Vec::as_slice).unwrap_or_default();
        l.iter().map(|i| self.lines[*i as usize].split(';').filter(|x| bare(x) != w).map(|x| x.trim().to_string()).collect::<Vec<_>>()).filter(|v| !v.is_empty()).take(12).collect()
    }
}
impl App {
    pub(crate) fn thes_set(&self, path: &str) -> Result<Value> {
        let d = std::fs::read(path).context("Datei kann nicht gelesen werden")?;
        let t = String::from_utf8_lossy(&d);
        if t.lines().filter(|l| !l.starts_with('#') && l.contains(';')).take(1000).count() < 500 {
            bail!("Das ist nicht die Textdatei von OpenThesaurus (openthesaurus.txt).");
        }
        write_file(&self.cfg.join("thesaurus.txt"), &d)?;
        *CACHE.lock().unwrap_or_else(|e| e.into_inner()) = None;
        Ok(json!({"lines": t.lines().count()}))
    }
    fn thes(&self, de: bool) -> Option<Arc<Thes>> {
        let own = self.cfg.join("thesaurus.txt");
        let own = (de && own.exists()).then_some(own);
        let key = own.as_ref().map_or(if de { "de".to_string() } else { "en".into() }, |p| p.to_string_lossy().into_owned());
        let mut g = CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((k, t)) = &*g {
            if *k == key {
                return Some(t.clone());
            }
        }
        let b = own.and_then(|p| std::fs::read(p).ok()).or_else(|| sprache::read(if de { "de.synonyme" } else { "en.synonyme" }))?;
        let t = Arc::new(Thes::parse(&String::from_utf8_lossy(&b)));
        *g = Some((key, t.clone()));
        Some(t)
    }
    pub(crate) fn thes_look(&self, w: &str, lang: &str) -> Result<Value> {
        let de = lang.starts_with("de");
        let Some(t) = (if de || lang.starts_with("en") { self.thes(de) } else { None }) else { return Ok(json!({"missing": true})) };
        // Erst das Wort, dann seine Grundform, zuletzt geraten ohne Endung
        let mut tries = vec![w.to_string()];
        tries.extend(sprache::get(de).and_then(|s| s.lemma(w).or_else(|| s.lemma(&w.to_lowercase()))));
        for e in if de { &["en", "er", "es", "em", "e", "n", "s", "st", "t", "te", "ten"][..] } else { &["s", "es", "ed", "ing", "ly"][..] } {
            if let Some(b) = w.strip_suffix(e).filter(|b| b.chars().count() > 2) {
                tries.push(b.into());
                tries.push(if de { format!("{b}en") } else { format!("{b}e") });
                if de {
                    tries.push(format!("{b}e"));
                }
            }
        }
        for x in tries {
            let g = t.groups(&x);
            if !g.is_empty() {
                let mut o = crate::werkbank::gegenteil(de, w);
                if o.is_empty() { o = crate::werkbank::gegenteil(de, &x); }
                // Ohne eigenen Eintrag: das Gegenteil eines Synonyms
                if o.is_empty() { o = g.iter().take(3).flat_map(|l| l.iter().take(5)).map(|s| crate::werkbank::gegenteil(de, &bare(s))).find(|v| !v.is_empty()).unwrap_or_default(); }
                return Ok(json!({"word": x, "groups": g, "gegenteil": o}));
            }
        }
        Ok(json!({"word": w, "groups": []}))
    }
}
