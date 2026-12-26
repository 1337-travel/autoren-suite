//! Match Codex names in context, including inflected forms such as Annas and des alten Fährmanns.
use regex::Regex;
use serde_json::{json, Value};

pub struct Matcher {
    all: Option<Regex>,
    single: Vec<(String, Regex)>,
}
fn word(w: &str, last: bool) -> String {
    let e = regex::escape(w);
    let n = w.chars().count();
    let lower = w.chars().next().is_some_and(|c| c.is_lowercase());
    if lower && n > 2 {
        let stem = w.trim_end_matches(|c: char| "enrms".contains(c));
        let stem = if stem.chars().count() >= 3 { regex::escape(stem) } else { e };
        return format!("{stem}(?:e|en|er|em|es|n|s|r|m)?");
    }
    if last && n > 2 {
        format!("{e}(?:s|es|n|en|ns|ens|’s|'s|’|')?")
    } else if n > 2 {
        format!("{e}s?")
    } else {
        e
    }
}
fn pattern(name: &str, exact: bool) -> Option<String> {
    let mut ws: Vec<&str> = name.split_whitespace().collect();
    // "The old ferryman: article changes with the case
    if ws.len() > 1 && !exact && matches!(ws[0].to_lowercase().as_str(), "der" | "die" | "das" | "ein" | "eine" | "the" | "a" | "an") {
        ws.remove(0);
    }
    if ws.is_empty() || name.chars().count() < 2 {
        return None;
    }
    let l = ws.len();
    Some(ws.iter().enumerate().map(|(i, w)| if exact { regex::escape(w) } else { word(w, i + 1 == l) }).collect::<Vec<_>>().join(r"\s+"))
}
impl Matcher {
    /// Codex entries use {id: {name, aliases: [...] or "a, b", match: "aus"|"genau"|""}}.
    pub fn new(codex: &Value) -> Matcher {
        let mut v: Vec<(usize, String, String)> = vec![];
        for (id, e) in codex.as_object().into_iter().flatten() {
            let mode = e.get("match").and_then(|m| m.as_str()).unwrap_or("");
            // Placeholders from a genre template ("You" or "Doer") only count when they have a name
            if mode == "aus" || e["vorlage"] == true {
                continue;
            }
            let mut names: Vec<String> = vec![e.get("name").and_then(|n| n.as_str()).unwrap_or("").into()];
            match e.get("aliases") {
                Some(Value::Array(a)) => names.extend(a.iter().filter_map(|x| x.as_str().map(String::from))),
                Some(Value::String(s)) => names.extend(s.split([',', ';']).map(|x| x.trim().to_string())),
                _ => {}
            }
            for n in names {
                if let Some(p) = pattern(n.trim(), mode == "genau") {
                    v.push((n.chars().count(), id.clone(), p));
                }
            }
        }
        v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        if v.is_empty() {
            return Matcher { all: None, single: vec![] };
        }
        let all = Regex::new(&format!(r"\b(?:{})(?:\b|$)", v.iter().map(|x| x.2.as_str()).collect::<Vec<_>>().join("|"))).ok();
        let single = v.into_iter().filter_map(|(_, id, p)| Regex::new(&format!("^(?:{p})$")).ok().map(|r| (id, r))).collect();
        Matcher { all, single }
    }
    /// (Identifier, beginning, end) in UTF-16 units
    pub fn find(&self, t: &str) -> Vec<(String, usize, usize)> {
        let Some(a) = &self.all else { return vec![] };
        let mut o = vec![];
        let (mut at, mut u) = (0, 0);
        for m in a.find_iter(t) {
            let s = m.as_str();
            if let Some((id, _)) = self.single.iter().find(|(_, r)| r.is_match(s)) {
                u += t[at..m.start()].encode_utf16().count();
                let e = u + s.encode_utf16().count();
                o.push((id.clone(), u, e));
                u = e;
                at = m.end();
            }
        }
        o
    }
    pub fn blocks(&self, n: &crate::Node) -> Value {
        let mut o = vec![];
        for (i, b) in n.textblocks().iter().enumerate() {
            for (id, a, e) in self.find(&b.plain_masked()) {
                o.push(json!([i, a, e, id]));
            }
        }
        Value::Array(o)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn beugung() {
        let m = Matcher::new(&json!({"a": {"name": "Anna", "aliases": ["Anni"]}, "f": {"name": "der alte Fährmann"}, "h": {"name":"Hans"}, "g": {"name": "Ina", "match": "genau"}}));
        let f = |t: &str| m.find(t).into_iter().map(|x| x.0).collect::<Vec<_>>().join("");
        assert_eq!(f("Annas Mantel gehörte Anna, sagte Anni."), "aaa");
        assert_eq!(f("Sie sah den alten Fährmann und das Boot des alten Fährmanns."), "ff");
        assert_eq!(f("Annabel ging. Inas Hut. Hans’ Hut"), "h");
        assert_eq!(m.find("😀 Anna")[0], ("a".into(), 3, 7));
    }
}
