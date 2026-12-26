//! Schreibprotokoll: wie viel getippt, eingefügt und gelöscht wurde, Tag für Tag, ohne Text. Daraus wird der Schreibnachweis.
use crate::{App, A};
use anyhow::{bail, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use suite_core::Project;

const KEYS: [&str; 5] = ["typed", "pasted", "deleted", "dictated", "seconds"];
fn hash(v: &Value) -> String {
    let mut c = v.clone();
    if let Some(o) = c.as_object_mut() {
        o.remove("hash");
    }
    hex::encode(Sha256::digest(c.to_string().as_bytes()))
}
fn days(p: &Project) -> Vec<Value> {
    let l: Vec<String> = p.meta("log:days").map(|s| s.split(',').filter(|x| !x.is_empty()).map(String::from).collect()).unwrap_or_default();
    l.iter().filter_map(|d| p.meta(&format!("log:{d}")).and_then(|s| serde_json::from_str(&s).ok())).collect()
}
/// Erster Tag, an dem die Kette nicht mehr stimmt
fn broken(l: &[Value]) -> Option<String> {
    let mut prev = String::new();
    for d in l {
        if d["prev"].as_str().unwrap_or("") != prev || d["hash"].as_str() != Some(&hash(d)) {
            return Some(d["day"].as_str().unwrap_or("").into());
        }
        prev = d["hash"].as_str().unwrap_or("").into();
    }
    None
}
impl App {
    pub(crate) fn protokoll(&self, cmd: &str, a: &A) -> Result<Value> {
        match cmd {
            "add" => self.with(|p| {
                if p.read_only {
                    return Ok(json!(false));
                }
                let day = chrono::Local::now().format("%Y-%m-%d").to_string();
                let mut l: Vec<String> = p.meta("log:days").map(|s| s.split(',').filter(|x| !x.is_empty()).map(String::from).collect()).unwrap_or_default();
                let mut d: Value = p.meta(&format!("log:{day}")).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_else(|| {
                    let prev = l.last().and_then(|x| p.meta(&format!("log:{x}"))).and_then(|s| serde_json::from_str::<Value>(&s).ok()).and_then(|v| v["hash"].as_str().map(String::from)).unwrap_or_default();
                    json!({"day": day, "prev": prev, "typed": 0, "pasted": 0, "deleted": 0, "dictated": 0, "seconds": 0, "big": []})
                });
                for k in KEYS {
                    d[k] = json!(d[k].as_i64().unwrap_or(0) + a.i(k, 0).clamp(0, 5_000_000));
                }
                for b in a.v("big").as_array().into_iter().flatten().filter_map(|x| x.as_i64()) {
                    let v = d["big"].as_array_mut().unwrap();
                    if v.len() < 200 {
                        v.push(json!({"t": chrono::Local::now().format("%H:%M").to_string(), "n": b}));
                    }
                }
                d["words"] = json!(p.total_words()?);
                d["hash"] = json!(hash(&d));
                p.set_meta(&format!("log:{day}"), &d.to_string())?;
                if l.last() != Some(&day) {
                    l.push(day);
                    p.set_meta("log:days", &l.join(","))?;
                }
                Ok(json!(true))
            }),
            "read" => self.with(|p| { let d = days(p); let b = broken(&d); Ok(json!({"days": d, "broken": b})) }),
            "report" => {
                let w = a.v("words").clone();
                let t = |k: &str| w[k].as_str().unwrap_or(k).to_string();
                let (d, pr, text) = self.with(|p| {
                    let mut h = Sha256::new();
                    for (_, m) in p.manuscript(false)? {
                        if let Some(id) = m.get("id").and_then(Value::as_str) {
                            h.update(p.scene_node(id)?.plain().as_bytes());
                            h.update([0]);
                        }
                    }
                    Ok((days(p), p.collection_get("settings", "project"), hex::encode(h.finalize())))
                })?;
                if d.is_empty() {
                    bail!("Es ist noch nichts aufgezeichnet.");
                }
                let sum = |k: &str| d.iter().map(|x| x[k].as_i64().unwrap_or(0)).sum::<i64>();
                let en = a.so("lang") == Some("en") || pr["lang"].as_str().is_some_and(|l| l.starts_with("en"));
                let n = |v: i64| { let s = v.abs().to_string(); let mut o = String::new(); for (i, c) in s.chars().enumerate() { if i > 0 && (s.len() - i) % 3 == 0 { o.push(if en { ',' } else { '.' }); } o.push(c); } if v < 0 { format!("−{o}") } else { o } };
                let date = |s: &str| { let v: Vec<&str> = s.split('-').collect(); if v.len() == 3 { if en { format!("{}/{}/{}", v[2], v[1], v[0]) } else { format!("{}.{}.{}", v[2], v[1], v[0]) } } else { s.into() } };
                let g = |x: &Value, k: &str| x[k].as_str().unwrap_or("").to_string();
                let (ty, pa) = (sum("typed") + sum("dictated"), sum("pasted"));
                let sec = sum("seconds");
                let chain = match broken(&d) { None => t("ok"), Some(x) => t("broken").replace("{0}", &date(&x)) };
                let big: Vec<Value> = d.iter().flat_map(|x| x["big"].as_array().into_iter().flatten().map(|b| json!([format!("{}, {}", date(&g(x, "day")), g(b, "t")), n(b["n"].as_i64().unwrap_or(0))])).collect::<Vec<_>>()).collect();
                let mut blocks = vec![
                    json!({"facts": [[t("book"), g(&pr, "title")], [t("author"), g(&pr, "author")], [t("first"), date(&g(&d[0], "day"))], [t("last"), date(&g(d.last().unwrap(), "day"))], [t("days"), n(d.len() as i64)], [t("time"), format!("{} {} {} {}", sec / 3600, t("h"), sec % 3600 / 60, t("min"))],
                        [t("words"), n(d.last().unwrap()["words"].as_i64().unwrap_or(0))], [t("typed"), n(ty)], [t("pasted"), n(pa)], [t("deleted"), n(sum("deleted"))], [t("share"), format!("{} %", if ty + pa > 0 { ty * 100 / (ty + pa) } else { 0 })], [t("chain"), chain]]}),
                    json!({"facts": [[t("hash"), text]]}),
                ];
                if d.len() > 1 {
                    blocks.push(json!({"h": t("course")}));
                    blocks.push(json!({"line": d.iter().map(|x| x["words"].clone()).collect::<Vec<_>>()}));
                }
                blocks.push(json!({"note": t("note")}));
                blocks.push(json!({"h": t("daily")}));
                blocks.push(json!({"table": {"head": [t("day"), t("typed"), t("pasted"), t("deleted"), t("time"), t("words")], "rows": d.iter().map(|x| json!([date(&g(x, "day")), n(x["typed"].as_i64().unwrap_or(0) + x["dictated"].as_i64().unwrap_or(0)), n(x["pasted"].as_i64().unwrap_or(0)), n(x["deleted"].as_i64().unwrap_or(0)), format!("{} {}", x["seconds"].as_i64().unwrap_or(0) / 60, t("min")), n(x["words"].as_i64().unwrap_or(0))])).collect::<Vec<_>>()}}));
                if !big.is_empty() {
                    blocks.push(json!({"h": t("big")}));
                    blocks.push(json!({"table": {"head": [t("day"), t("pasted")], "rows": big}}));
                }
                let doc = json!({"title": t("title"), "sub": t("sub"), "foot": format!("{}, {}", g(&pr, "title"), g(&pr, "author")), "lang": if en { "en" } else { "de" }, "blocks": blocks});
                crate::write_file(std::path::Path::new(a.s("path")?), &suite_typeset::report::report(&doc)?)?;
                Ok(json!(true))
            }
            _ => bail!("Unbekannter Befehl: log.{cmd}"),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kette_und_nachweis() {
        let t = tempfile::tempdir().unwrap();
        let app = App::new(&t.path().join("cfg"));
        app.call("project.create", &json!({"title": "Suppe", "author": "Ben", "parent": t.path(), "archetype": "roman", "lang": "de", "template": []})).unwrap();
        app.call("log.add", &json!({"typed": 1200, "pasted": 300, "seconds": 600, "big": [300]})).unwrap();
        app.call("log.add", &json!({"typed": 50, "deleted": 7})).unwrap();
        let r = app.call("log.read", &json!({})).unwrap();
        assert_eq!((r["days"][0]["typed"].as_i64(), r["days"][0]["deleted"].as_i64(), r["broken"].is_null()), (Some(1250), Some(7), true));
        let day = r["days"][0]["day"].as_str().unwrap().to_string();
        app.with(|p| { let s = p.meta(&format!("log:{day}")).unwrap().replace("1250", "9250"); p.set_meta(&format!("log:{day}"), &s) }).unwrap();
        assert_eq!(app.call("log.read", &json!({})).unwrap()["broken"], json!(day));
        let f = t.path().join("n.pdf");
        app.call("log.report", &json!({"path": f, "words": {"title": "Schreibnachweis", "broken": "unterbrochen am {0}"}})).unwrap();
        assert!(std::fs::read(f).unwrap().starts_with(b"%PDF"));
    }
}
