//! Grammatik absatzweise und ohne Internet: Deutsch mit `suite-german`, Englisch mit `suite-english`.
use crate::{App, A};
use anyhow::{bail, Result};
use serde_json::{json, Value};
use std::sync::OnceLock;
use suite_german::German;
use suite_style::sprache;

pub(crate) fn german() -> Option<&'static German> {
    static G: OnceLock<Option<German>> = OnceLock::new();
    G.get_or_init(|| German::new(&sprache::read("de_tokenizer.bin")?, &sprache::read("de_rules.bin")?).ok()).as_ref()
}
impl App {
    pub(crate) fn grammar(&self, cmd: &str, a: &A) -> Result<Value> {
        let lang = a.so("lang").unwrap_or("de");
        match cmd {
            "status" => Ok(json!({"ready": lang.starts_with("en") || lang.starts_with("de") && german().is_some()})),
            // Je Absatz eine Liste: von, bis, Meldung, Vorschläge, Regel
            "check" => {
                let names = self.names();
                let off: Vec<&str> = a.0["off"].as_array().map(|v| v.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
                let de = if lang.starts_with("de") { german() } else { None };
                if de.is_none() && !lang.starts_with("en") {
                    return Ok(json!({"missing": true}));
                }
                let one = |t: &str| -> Vec<Value> {
                    if t.trim().is_empty() {
                        return vec![];
                    }
                    let u: Vec<u16> = t.encode_utf16().collect();
                    let named = |f: usize, to: usize| String::from_utf16_lossy(&u[f.min(u.len())..to.min(u.len())]).split(|c: char| !c.is_alphanumeric()).any(|w| names.contains(w));
                    if let Some(g) = de {
                        return g.check(t, lang == "de-CH").into_iter().filter(|h| !off.contains(&h.rule.as_str()) && !(h.rule == "KONGRUENZ" && named(h.from, h.to))).map(|h| json!([h.from, h.to, h.msg, h.rep, h.rule])).collect();
                    }
                    suite_english::check(t, lang != "en-GB")["matches"].as_array().into_iter().flatten().filter_map(|m| {
                        let (f, l) = (m["offset"].as_u64()? as usize, m["length"].as_u64()? as usize);
                        let rule = m["rule"]["id"].as_str()?;
                        // Unbekannte Wörter meldet die Rechtschreibung
                        if rule == "Spelling" || off.contains(&rule) || named(f, f + l) {
                            return None;
                        }
                        Some(json!([f, f + l, m["message"], m["replacements"].as_array()?.iter().map(|r| r["value"].clone()).collect::<Vec<_>>(), rule]))
                    }).collect()
                };
                let blocks: Vec<&str> = a.0["blocks"].as_array().map(|b| b.iter().map(|t| t.as_str().unwrap_or("")).collect()).unwrap_or_default();
                // Lange Bücher auf alle Kerne verteilen
                let n = std::thread::available_parallelism().map_or(2, |n| n.get()).min(8);
                let size = blocks.len().div_ceil(n).max(1);
                let hits: Vec<Vec<Value>> = if blocks.len() < 8 { blocks.iter().map(|t| one(t)).collect() } else {
                    std::thread::scope(|s| {
                        let h: Vec<_> = blocks.chunks(size).map(|c| s.spawn(|| c.iter().map(|t| one(t)).collect::<Vec<_>>())).collect();
                        h.into_iter().flat_map(|x| x.join().unwrap_or_default()).collect()
                    })
                };
                Ok(json!({"hits": hits}))
            }
            _ => bail!("Unbekannter Befehl: grammar.{cmd}"),
        }
    }
}
