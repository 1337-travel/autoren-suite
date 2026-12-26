//! Vorgeschlagene Änderungen annehmen oder ablehnen.
//! Textmarken `ins`/`del`, Formatmarke `fmt` (Attribut `old`: vorherige Marken),
//! Absatzattribute `mark_ins`/`mark_del` für eingefügte oder gelöschte Absatzmarken,
//! `row_ins`/`row_del` für Tabellenzeilen.
use crate::doc::{Mark, Node};
use serde_json::Value;

pub fn has_changes(n: &Node) -> bool {
    let mut f = false;
    n.walk(&mut |x| {
        if x.has_mark("ins") || x.has_mark("del") || x.has_mark("fmt") || ["mark_ins", "mark_del", "row_ins", "row_del", "fmt_change"].iter().any(|k| x.attrs.contains_key(*k)) {
            f = true;
        }
    });
    f
}
/// Zählt wie ein Mensch: Ein Wort durch ein anderes ersetzt ist eine Änderung, nicht zwei.
pub fn count_changes(n: &Node) -> usize {
    let mut seen = std::collections::HashSet::new();
    let mut paar = std::collections::HashSet::new();
    n.walk(&mut |x| {
        for w in x.content.windows(2) {
            let id = |n: &Node, k: &str| n.marks.iter().find(|m| m.kind == k).map(|m| m.attr("id").to_string());
            let p = id(&w[0], "del").zip(id(&w[1], "ins")).or_else(|| id(&w[0], "ins").zip(id(&w[1], "del")));
            if let Some((a, b)) = p {
                if a != b && !paar.contains(&a) && !paar.contains(&b) {
                    paar.insert(a);
                    paar.insert(b);
                }
            }
        }
        for m in &x.marks {
            if matches!(m.kind.as_str(), "ins" | "del" | "fmt") {
                seen.insert(m.attr("id").to_string());
            }
        }
        for k in ["mark_ins", "mark_del", "row_ins", "row_del", "fmt_change"] {
            if let Some(v) = x.attrs.get(k) {
                seen.insert(format!("{k}{}", v.get("id").and_then(|i| i.as_str()).unwrap_or("")));
            }
        }
    });
    seen.len() - paar.len() / 2
}

/// Wer hat wie viele offene Vorschläge? Name → Kennungen
pub fn by_author(n: &Node) -> std::collections::BTreeMap<String, std::collections::BTreeSet<String>> {
    let mut o: std::collections::BTreeMap<String, std::collections::BTreeSet<String>> = Default::default();
    n.walk(&mut |x| {
        for m in &x.marks {
            if matches!(m.kind.as_str(), "ins" | "del" | "fmt") {
                o.entry(m.attr("author").to_string()).or_default().insert(m.attr("id").to_string());
            }
        }
        for k in ["mark_ins", "mark_del", "row_ins", "row_del", "fmt_change"] {
            if let Some(v) = x.attrs.get(k) {
                let g = |f: &str| v.get(f).and_then(|i| i.as_str()).unwrap_or("").to_string();
                o.entry(g("author")).or_default().insert(g("id"));
            }
        }
    });
    o
}
/// Der Text ohne alle Vorschläge, Absatz für Absatz. Daran darf ein Lektorat nichts ändern.
pub fn original(n: &Node) -> Vec<(String, String)> {
    resolve(n, false, None).textblocks().iter().map(|b| (b.kind.clone(), b.plain())).filter(|x| !x.1.is_empty()).collect()
}
fn hit(id: Option<&str>, only: Option<&[String]>) -> bool {
    only.map(|o| id.is_some_and(|i| o.iter().any(|x| x == i))).unwrap_or(true)
}
fn attr_id<'a>(n: &'a Node, k: &str) -> Option<Option<&'a str>> {
    n.attrs.get(k).map(|v| v.get("id").and_then(|i| i.as_str()))
}

/// `only`: Kennungen einzelner Änderungen, sonst alle.
pub fn resolve(n: &Node, accept: bool, only: Option<&[String]>) -> Node {
    let mut d = n.clone();
    go(&mut d, accept, only);
    d.normalize();
    if d.kind == "doc" && d.content.is_empty() {
        d.content.push(Node::para(""));
    }
    d
}

fn go(n: &mut Node, accept: bool, only: Option<&[String]>) {
    let (keep, drop) = if accept { ("ins", "del") } else { ("del", "ins") };
    let old = std::mem::take(&mut n.content);
    let mut merge_next: Option<Node> = None;
    for mut c in old {
        // Inline
        if let Some(m) = c.get_mark(drop) {
            if hit(Some(m.attr("id")), only) {
                continue;
            }
        }
        c.marks.retain(|m| !(m.kind == keep && hit(Some(m.attr("id")), only)));
        if let Some(m) = c.get_mark("fmt").cloned() {
            if hit(Some(m.attr("id")), only) {
                c.marks.retain(|x| x.kind != "fmt");
                if !accept {
                    let prev: Vec<Mark> = m.attrs.get("old").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
                    c.marks.retain(|x| matches!(x.kind.as_str(), "ins" | "del" | "comment" | "link" | "revision" | "lang"));
                    c.marks.extend(prev);
                    c.marks.sort_by_key(|x| crate::ydoc::MARK_ORDER.iter().position(|o| *o == x.kind).unwrap_or(99));
                }
            }
        }
        // Tabellenzeilen
        let (rk, rd) = if accept { ("row_ins", "row_del") } else { ("row_del", "row_ins") };
        if attr_id(&c, rd).is_some_and(|i| hit(i, only)) {
            continue;
        }
        if attr_id(&c, rk).is_some_and(|i| hit(i, only)) {
            c.attrs.remove(rk);
        }
        if c.kind != "text" {
            go(&mut c, accept, only);
        }
        if c.kind == "table" && c.content.is_empty() {
            continue;
        }
        if let Some(i) = attr_id(&c, "fmt_change") {
            if hit(i, only) {
                let v = c.attrs.remove("fmt_change").unwrap();
                if !accept {
                    if let Some(k) = v.get("kind").and_then(|k| k.as_str()) {
                        c.kind = k.into();
                    }
                    if let Some(o) = v.get("old").and_then(|o| o.as_object()) {
                        for k in ["align", "level", "style"] {
                            c.attrs.remove(k);
                        }
                        c.attrs.extend(o.clone());
                    }
                }
            }
        }
        // Absatzmarken: weg fallende Marke zieht den nächsten Absatz heran
        let (mk, md) = if accept { ("mark_ins", "mark_del") } else { ("mark_del", "mark_ins") };
        if attr_id(&c, mk).is_some_and(|i| hit(i, only)) {
            c.attrs.remove(mk);
        }
        let falls = attr_id(&c, md).is_some_and(|i| hit(i, only));
        if falls {
            c.attrs.remove(md);
        }
        if let Some(mut p) = merge_next.take() {
            if c.is_textblock() {
                // Der verbleibende Absatz behält die Eigenschaften des letzten (wie in Word)
                p.content.append(&mut c.content);
                c.content = p.content;
            } else if !p.content.is_empty() {
                n.content.push(p);
            }
        }
        if falls && c.is_textblock() {
            merge_next = Some(c);
        } else {
            n.content.push(c);
        }
    }
    if let Some(p) = merge_next {
        if !p.content.is_empty() {
            n.content.push(p);
        }
    }
    if matches!(n.kind.as_str(), "table_cell" | "table_header" | "list_item" | "blockquote" | "callout") && n.content.is_empty() {
        n.content.push(Node::para(""));
    }
}

pub fn rev(id: &str, author: &str, date: &str) -> Value {
    serde_json::json!({"id": id, "author": author, "date": date})
}

/// Eine zusammenhängende Stelle aus einem Überarbeitungsdurchgang.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct PassSpot {
    pub level: i64,
    /// Beginn des Durchgangs (Millisekunden), 0 = unbekannt
    pub at: i64,
    pub block: usize,
    /// UTF-16-Stelle im Absatz
    pub from: usize,
    pub to: usize,
    pub text: String,
}
fn pass_of(n: &Node) -> Option<(i64, i64)> {
    n.get_mark("revision").map(|m| (m.attrs.get("level").and_then(|l| l.as_i64()).unwrap_or(1), m.attrs.get("at").and_then(|l| l.as_f64()).unwrap_or(0.0) as i64))
}
fn size(n: &Node) -> usize {
    match n.kind.as_str() {
        "text" => n.text.as_deref().unwrap_or("").encode_utf16().count(),
        "hard_break" => 1,
        _ => 0,
    }
}
/// Alle Stellen in Lesereihenfolge. Der Index in dieser Liste ist die Kennung für `resolve_passes`.
pub fn passes(n: &Node) -> Vec<PassSpot> {
    let mut v: Vec<PassSpot> = vec![];
    for (block, b) in n.textblocks().into_iter().enumerate() {
        let mut p = 0;
        let mut open = false;
        for c in &b.content {
            let e = p + size(c);
            if let Some((level, at)) = pass_of(c) {
                let t = c.text.as_deref().unwrap_or(if c.kind == "hard_break" { " " } else { "" });
                match v.last_mut() {
                    Some(l) if open && l.level == level && l.at == at => {
                        l.to = e;
                        l.text.push_str(t);
                    }
                    _ => v.push(PassSpot { level, at, block, from: p, to: e, text: t.into() }),
                }
                open = true;
            } else {
                open = false;
            }
            p = e;
        }
    }
    v
}
/// `what` entscheidet je Stelle: annehmen (Farbe weg), verwerfen (Text weg) oder `None` für unverändert.
pub fn resolve_passes(n: &Node, what: &dyn Fn(usize, &PassSpot) -> Option<bool>) -> Node {
    let all = passes(n);
    let mut out = n.clone();
    let mut block = 0;
    fn go(n: &mut Node, block: &mut usize, f: &mut dyn FnMut(&mut Node, usize)) {
        if n.is_textblock() {
            f(n, *block);
            *block += 1;
        } else {
            for c in &mut n.content {
                go(c, block, f);
            }
        }
    }
    go(&mut out, &mut block, &mut |b, i| {
        let mut p = 0;
        b.content = std::mem::take(&mut b.content)
            .into_iter()
            .filter_map(|mut c| {
                let e = p + size(&c);
                let d = pass_of(&c).and_then(|(l, at)| {
                    let (k, s) = all.iter().enumerate().find(|(_, s)| s.block == i && s.level == l && s.at == at && s.from <= p && e <= s.to)?;
                    what(k, s)
                });
                p = e;
                match d {
                    Some(true) => {
                        c.marks.retain(|m| m.kind != "revision");
                        Some(c)
                    }
                    Some(false) => None,
                    None => Some(c),
                }
            })
            .collect();
    });
    out.normalize();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn annehmen_ablehnen() {
        let ins = Mark::new("ins").with("id", "1").with("author", "L");
        let del = Mark::new("del").with("id", "2").with("author", "L");
        let a = Node::new("paragraph").with("mark_ins", rev("3", "L", "")).children(vec![Node::text("Das ist "), Node::text("nicht ").mark(del), Node::text("sehr ").mark(ins)]);
        let b = Node::para("gut.");
        let d = Node::doc(vec![a, b]);
        assert_eq!(resolve(&d, true, None).plain(), "Das ist sehr \ngut.");
        assert_eq!(resolve(&d, false, None).plain(), "Das ist nicht gut.");
        assert_eq!(count_changes(&d), 2);
        let one = resolve(&d, true, Some(&["2".into()]));
        assert_eq!(count_changes(&one), 2);
        assert!(!has_changes(&resolve(&d, true, None)));
    }
    #[test]
    fn durchgaenge() {
        let m = |l: i64, at: i64| Mark::new("revision").with("level", l).with("at", at);
        let mut p = Node::new("paragraph");
        p.content = vec![Node::text("Der "), Node::text("alte ").mark(m(1, 5)), Node::text("müde ").mark(m(1, 5)).mark(Mark::new("em")), Node::text("Hund "), Node::text("schlief.").mark(m(2, 9))];
        let d = Node::doc(vec![Node::para("Vorher."), p]);
        let v = passes(&d);
        assert_eq!(v.iter().map(|x| (x.level, x.block, x.from, x.to, x.text.as_str())).collect::<Vec<_>>(), vec![(1, 1, 4, 14, "alte müde "), (2, 1, 19, 27, "schlief.")]);
        let a = resolve_passes(&d, &|k, _| (k == 0).then_some(false));
        assert_eq!(a.plain(), "Vorher.\nDer Hund schlief.");
        assert_eq!(passes(&a).len(), 1);
        let b = resolve_passes(&d, &|_, s| (s.level == 1).then_some(true));
        assert_eq!(b.plain(), d.plain());
        assert_eq!(passes(&b).len(), 1);
    }
}
