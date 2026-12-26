//! Umwandlung zwischen Yjs-Dokumenten (so wie y-prosemirror sie schreibt) und unserem Dokumentmodell.
use crate::doc::{Attrs, Mark, Node};
use anyhow::{anyhow, Result};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Arc;
use yrs::types::text::YChange;
use yrs::types::xml::{XmlFragment, XmlIn, XmlOut};
use yrs::updates::decoder::Decode;
use yrs::{Any, Doc, Out, ReadTxn, StateVector, Text, Transact, TransactionMut, Update, Xml, XmlElementPrelim, XmlTextPrelim};

pub const ROOT: &str = "prosemirror";

fn any_to_json(a: &Any) -> Value {
    match a {
        Any::Null | Any::Undefined => Value::Null,
        Any::Bool(b) => Value::Bool(*b),
        Any::Number(n) => {
            let f = match n { yrs::Number::Int(i) => return Value::from(*i), yrs::Number::Float(f) => *f };
            if f.fract() == 0.0 && f.abs() < 9e15 {
                Value::from(f as i64)
            } else {
                serde_json::Number::from_f64(f).map(Value::Number).unwrap_or(Value::Null)
            }
        }
        Any::String(s) => Value::String(s.to_string()),
        Any::Buffer(_) => Value::Null,
        Any::Array(v) => Value::Array(v.iter().map(any_to_json).collect()),
        Any::Map(m) => {
            let mut keys: Vec<_> = m.keys().collect();
            keys.sort();
            Value::Object(keys.into_iter().map(|k| (k.to_string(), any_to_json(&m[k]))).collect())
        }
    }
}

fn json_to_any(v: &Value) -> Any {
    match v {
        Value::Null => Any::Null,
        Value::Bool(b) => Any::Bool(*b),
        Value::Number(n) => match n.as_i64() { Some(i) => Any::Number(i.into()), None => Any::Number(n.as_f64().unwrap_or(0.0).into()) },
        Value::String(s) => Any::String(s.as_str().into()),
        Value::Array(a) => Any::Array(a.iter().map(json_to_any).collect::<Vec<_>>().into()),
        Value::Object(o) => {
            let m: HashMap<String, Any> = o.iter().map(|(k, v)| (k.clone(), json_to_any(v))).collect();
            Any::Map(Arc::new(m))
        }
    }
}

fn out_to_json(o: &Out) -> Value {
    match o {
        Out::Any(a) => any_to_json(a),
        _ => Value::Null,
    }
}

/// Markennamen, die sich überlappen dürfen; y-prosemirror hängt dort einen Hash an.
const OVERLAP: &[&str] = &["comment"];

fn mark_name(raw: &str) -> &str {
    if raw.len() > 10 && raw.is_char_boundary(raw.len() - 10) {
        let (a, b) = raw.split_at(raw.len() - 10);
        if b.starts_with("--") && OVERLAP.contains(&a) {
            return a;
        }
    }
    raw
}

/// Rangfolge der Marken, identisch zur Reihenfolge im ProseMirror-Schema.
pub const MARK_ORDER: &[&str] = &[
    "link", "strong", "em", "underline", "strike", "sup", "sub", "smallcaps", "code", "highlight", "lang", "revision", "fmt", "ins",
    "del", "comment",
];

fn sort_marks(m: &mut [Mark]) {
    m.sort_by_key(|x| (MARK_ORDER.iter().position(|o| *o == x.kind).unwrap_or(99), x.attr("id").to_string()));
}

const LEAF_MARKS: &[(&str, &str)] = &[("m_ins", "ins"), ("m_del", "del")];
fn read_children<T: ReadTxn>(txn: &T, kids: Vec<XmlOut>) -> Vec<Node> {
    let mut out = Vec::new();
    for k in kids {
        match k {
            XmlOut::Element(e) => {
                let mut n = Node::new(e.tag());
                let mut at: Vec<(String, Value)> = e.attributes(txn).map(|(k, v)| (k.to_string(), out_to_json(&v))).collect();
                at.sort_by(|a, b| a.0.cmp(&b.0));
                n.attrs = at.into_iter().filter(|(_, v)| !v.is_null()).collect::<Attrs>();
                // Yjs trägt Marken nur an Text. Vorschläge an Bildern, Fußnoten und Umbrüchen stehen deshalb als Attribut
                for (a, m) in LEAF_MARKS {
                    if let Some(v) = n.attrs.remove(*a) {
                        n.marks.push(Mark { kind: m.to_string(), attrs: v.as_object().cloned().unwrap_or_default() });
                    }
                }
                n.content = read_children(txn, e.children(txn).collect());
                out.push(n);
            }
            XmlOut::Text(t) => {
                for d in t.diff(txn, YChange::identity) {
                    if let Out::Any(Any::String(s)) = &d.insert {
                        let mut n = Node::text(s);
                        if let Some(a) = &d.attributes {
                            for (k, v) in a.iter() {
                                let j = any_to_json(v);
                                if j.is_null() {
                                    continue;
                                }
                                n.marks.push(Mark { kind: mark_name(k).to_string(), attrs: j.as_object().cloned().unwrap_or_default() });
                            }
                            sort_marks(&mut n.marks);
                        }
                        out.push(n);
                    }
                }
            }
            XmlOut::Fragment(f) => out.extend(read_children(txn, f.children(txn).collect())),
        }
    }
    out
}

pub fn new_doc() -> Doc {
    let d = Doc::new();
    d.get_or_insert_xml_fragment(ROOT);
    d
}

pub fn to_node(doc: &Doc) -> Node {
    let f = doc.get_or_insert_xml_fragment(ROOT);
    let txn = doc.transact();
    let mut n = Node::doc(read_children(&txn, f.children(&txn).collect()));
    n.normalize();
    n
}

pub fn apply(doc: &Doc, update: &[u8]) -> Result<()> {
    let u = Update::decode_v1(update).map_err(|e| anyhow!("Beschädigtes Update: {e}"))?;
    doc.transact_mut().apply_update(u).map_err(|e| anyhow!("Update nicht anwendbar: {e}"))?;
    Ok(())
}

pub fn full_state(doc: &Doc) -> Vec<u8> {
    doc.transact().encode_state_as_update_v1(&StateVector::default())
}

fn y_attrs(marks: &[Mark]) -> yrs::types::Attrs {
    let mut a = yrs::types::Attrs::new();
    for m in marks {
        let v = json_to_any(&Value::Object(m.attrs.clone()));
        let key = if OVERLAP.contains(&m.kind.as_str()) {
            let h = hex::encode(Sha256::digest(serde_json::to_vec(&m.attrs).unwrap_or_default()));
            format!("{}--{}", m.kind, &h[..8])
        } else {
            m.kind.clone()
        };
        a.insert(key.into(), v);
    }
    a
}

fn write_children<P: XmlFragment>(txn: &mut TransactionMut, parent: &P, start: u32, nodes: &[Node]) -> u32 {
    let mut i = 0;
    let mut pos = start;
    while i < nodes.len() {
        if nodes[i].kind == "text" {
            let t = parent.insert(txn, pos, XmlTextPrelim::new(""));
            let mut off = 0u32;
            while i < nodes.len() && nodes[i].kind == "text" {
                let s = nodes[i].text.as_deref().unwrap_or("");
                if !s.is_empty() {
                    t.insert_with_attributes(txn, off, s, y_attrs(&nodes[i].marks));
                    off = t.len(txn);
                }
                i += 1;
            }
        } else {
            let n = &nodes[i];
            let e = parent.insert(txn, pos, XmlElementPrelim::new(n.kind.as_str(), Vec::<XmlIn>::new()));
            for (k, v) in &n.attrs {
                if !v.is_null() {
                    e.insert_attribute(txn, k.as_str(), json_to_any(v));
                }
            }
            for (a, m) in LEAF_MARKS {
                if let Some(m) = n.get_mark(m) {
                    e.insert_attribute(txn, *a, json_to_any(&Value::Object(m.attrs.clone())));
                }
            }
            write_children(txn, &e, 0, &n.content);
            i += 1;
        }
        pos += 1;
    }
    pos - start
}

/// Inhalt ersetzen, dabei unveränderte Blöcke am Anfang und Ende stehen lassen.
/// Liefert das Update für andere Kopien desselben Dokuments.
pub fn set_content(doc: &Doc, new: &Node) -> Vec<u8> {
    let old = to_node(doc);
    let (a, b) = (&old.content, &new.content);
    let mut pre = 0;
    while pre < a.len() && pre < b.len() && a[pre] == b[pre] {
        pre += 1;
    }
    let mut suf = 0;
    while suf < a.len() - pre && suf < b.len() - pre && a[a.len() - 1 - suf] == b[b.len() - 1 - suf] {
        suf += 1;
    }
    let f = doc.get_or_insert_xml_fragment(ROOT);
    let before = doc.transact().state_vector();
    {
        let mut txn = doc.transact_mut();
        let del = (a.len() - pre - suf) as u32;
        if del > 0 {
            f.remove_range(&mut txn, pre as u32, del);
        }
        write_children(&mut txn, &f, pre as u32, &b[pre..b.len() - suf]);
    }
    let up = doc.transact().encode_diff_v1(&before);
    up
}

pub fn attrs_from(v: Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn roundtrip() {
        let mut p = Node::new("paragraph").with("align", "center");
        p.content = vec![
            Node::text("Hallo "),
            Node::text("fette").mark(Mark::new("strong")),
            Node::text(" Welt 🌍 ").mark(Mark::new("em")).mark(Mark::new("ins").with("author", "L").with("id", "1")),
            Node::new("footnote").with("text", "Eine *Notiz*"),
            Node::text("Ende").mark(Mark::new("comment").with("id", "a")).mark(Mark::new("comment").with("id", "b")),
        ];
        let t = Node::new("table").children(vec![Node::new("table_row").children(vec![Node::new("table_cell")
            .with("colspan", json!(2))
            .children(vec![Node::para("Zelle")])])]);
        let d = Node::doc(vec![p, t, Node::para("")]);
        let y = new_doc();
        set_content(&y, &d);
        assert_eq!(to_node(&y), d);
        let y2 = new_doc();
        apply(&y2, &full_state(&y)).unwrap();
        assert_eq!(to_node(&y2), d);
        // nur mittlerer Block ändert sich
        let mut d2 = d.clone();
        d2.content[1] = Node::para("neu");
        let up = set_content(&y, &d2);
        apply(&y2, &up).unwrap();
        assert_eq!(to_node(&y2), d2);
    }
}
#[cfg(test)]
mod leaf_tests {
    use super::*;
    /// Eine vorgeschlagene Fußnote bleibt beim Speichern ein Vorschlag
    #[test]
    fn vorschlaege_an_fussnoten() {
        let mk = |k: &str| { let mut m = Mark::new(k); m.attrs.insert("id".into(), Value::from("7")); m.attrs.insert("author".into(), Value::from("Lena")); m };
        let mut f = Node::new("footnote").mark(mk("ins"));
        f.attrs.insert("text".into(), Value::from("Quelle?"));
        let n = Node::doc(vec![Node::new("paragraph").children(vec![Node::text("Text"), f, Node::new("hard_break").mark(mk("del")), Node::text("Ende")])]);
        let d = new_doc();
        set_content(&d, &n);
        assert_eq!(to_node(&d), n);
        let r = crate::revise::resolve(&to_node(&d), false, None);
        assert_eq!(r.content[0].content.len(), 3);
        assert_eq!(crate::revise::count_changes(&n), 1);
    }
}
