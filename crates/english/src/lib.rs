//! Englische Rechtschreibung und Grammatik ohne Internet, mit Harper (Apache-2.0). Ausgabe im Format von LanguageTool.
use harper_core::linting::{LintGroup, LintKind, Linter, Suggestion};
use harper_core::parsers::PlainEnglish;
use harper_core::spell::FstDictionary;
use harper_core::{Dialect, Document};
use serde_json::{json, Value};

pub fn check(text: &str, us: bool) -> Value {
    let doc = Document::new_curated(text, &PlainEnglish);
    let mut g = LintGroup::new_curated(FstDictionary::curated(), if us { Dialect::American } else { Dialect::British });
    let src = doc.get_source();
    // Zeichenposition → UTF-16
    let mut u = Vec::with_capacity(src.len() + 1);
    let mut n = 0;
    for c in src {
        u.push(n);
        n += c.len_utf16();
    }
    u.push(n);
    let mut hits = g.lint(&doc);
    hits.sort_by_key(|l| (l.span.start, l.priority));
    let mut end = 0;
    let mut out = vec![];
    for l in hits {
        let (a, b) = (l.span.start.min(src.len()), l.span.end.min(src.len()));
        if a < end {
            continue;
        }
        // Stil und Satzlänge prüft die eigene Stilprüfung
        if matches!(l.lint_kind, LintKind::Readability | LintKind::Style | LintKind::Enhancement | LintKind::WordChoice) {
            continue;
        }
        end = b;
        let own: String = src[a..b].iter().collect();
        let rep: Vec<Value> = l
            .suggestions
            .iter()
            .take(5)
            .map(|s| match s {
                Suggestion::ReplaceWith(c) => c.iter().collect(),
                Suggestion::InsertAfter(c) => own.clone() + &c.iter().collect::<String>(),
                Suggestion::Remove => String::new(),
            })
            .map(|v| json!({"value": v}))
            .collect();
        let ctx: String = src[a.saturating_sub(40)..(b + 40).min(src.len())].iter().map(|c| if *c == '\n' { ' ' } else { *c }).collect();
        let typo = l.lint_kind == LintKind::Spelling;
        out.push(json!({"offset": u[a], "length": u[b] - u[a], "message": l.message.replace('`', ""), "replacements": rep, "context": {"text": ctx},
            "rule": {"id": format!("{:?}", l.lint_kind), "category": {"id": if typo { "TYPOS" } else { "GRAMMAR" }}}}));
    }
    json!({"matches": out})
}

#[cfg(test)]
mod tests {
    #[test]
    fn findet_fehler() {
        let v = super::check("“Yes,” he said. 🙂 This is an test. Their is a problme in the the house.\n\nShe walked home and closed the door behind her.", false);
        for m in v["matches"].as_array().unwrap() {
            println!("{m}");
        }
        assert!(v["matches"].as_array().unwrap().len() >= 3);
    }
}
