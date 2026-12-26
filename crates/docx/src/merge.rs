//! 3-Wege-Zusammenführung: Stand beim Export (Basis), lektorierte Word-Datei, heutiger Stand im Projekt.
//!
//! Grundsatz: Nichts verschwindet still. Vorschläge landen als Marken im Text, nie als Löschung.
use crate::read::{IBlock, IComment, Imported, Role};
use crate::write::{atom_tag, norm_date};
use serde::Serialize;
use serde_json::{json, Value};
use similar::{Algorithm, DiffOp};
use std::collections::{BTreeMap, HashMap, HashSet};
use suite_core::revise::resolve;
use suite_core::{Mark, Node};

pub const UNTRACKED: &str = "Ohne Protokoll";
const FORMATS: &[&str] = &["strong", "em", "underline", "strike", "sup", "sub", "smallcaps", "highlight"];

#[derive(Debug, Default, Serialize, Clone)]
pub struct SceneReport {
    pub id: String,
    pub insertions: usize,
    pub deletions: usize,
    pub formats: usize,
    pub comments: usize,
    pub untracked: usize,
    pub conflicts: Vec<String>,
}
#[derive(Default)]
pub struct Merged {
    pub scenes: BTreeMap<String, Node>,
    pub comments: BTreeMap<String, Value>,
    pub titles: Vec<(String, String)>,
    pub reports: Vec<SceneReport>,
    /// Textstellen, die keiner Szene zugeordnet werden konnten
    pub lost: Vec<Node>,
    pub warnings: Vec<String>,
}

type Key = (String, String, String);
fn change_key(kind: &str, a: &serde_json::Map<String, Value>) -> Key {
    let g = |k: &str| a.get(k).and_then(|v| v.as_str()).unwrap_or("");
    (kind.into(), g("author").into(), norm_date(g("date")))
}
fn keys_of(blocks: &[Node]) -> HashSet<Key> {
    let mut s = HashSet::new();
    for b in blocks {
        b.walk(&mut |n| {
            for m in &n.marks {
                if matches!(m.kind.as_str(), "ins" | "del" | "fmt") {
                    s.insert(change_key(&m.kind, &m.attrs));
                }
            }
            for k in ["mark_ins", "mark_del", "row_ins", "row_del", "fmt_change"] {
                if let Some(v) = n.attrs.get(k).and_then(|v| v.as_object()) {
                    s.insert(change_key(k, v));
                }
            }
        });
    }
    s
}
fn new_ids(n: &Node, known: &HashSet<Key>) -> Vec<String> {
    let mut v = vec![];
    n.walk(&mut |x| {
        for m in &x.marks {
            if matches!(m.kind.as_str(), "ins" | "del" | "fmt") && !known.contains(&change_key(&m.kind, &m.attrs)) {
                v.push(m.attr("id").to_string());
            }
        }
        for k in ["mark_ins", "mark_del", "row_ins", "row_del", "fmt_change"] {
            if let Some(o) = x.attrs.get(k).and_then(|v| v.as_object()) {
                if !known.contains(&change_key(k, o)) {
                    v.push(o.get("id").and_then(|i| i.as_str()).unwrap_or("").to_string());
                }
            }
        }
    });
    v.sort();
    v.dedup();
    v
}

const ATOM: char = '\u{FFFC}';
#[derive(Clone, Debug)]
struct U {
    c: char,
    atom: Option<Node>,
    marks: Vec<Mark>,
}
fn units(content: &[Node]) -> Vec<U> {
    let mut v = vec![];
    for n in content {
        if n.kind == "text" {
            for c in n.text.as_deref().unwrap_or("").chars() {
                v.push(U { c, atom: None, marks: n.marks.clone() });
            }
        } else {
            let mut a = n.clone();
            let marks = std::mem::take(&mut a.marks);
            v.push(U { c: ATOM, atom: Some(a), marks });
        }
    }
    v
}
fn nodes(u: Vec<U>) -> Vec<Node> {
    let mut out: Vec<Node> = vec![];
    for x in u {
        let mut marks = x.marks;
        marks.sort_by_key(|m| (suite_core::ydoc::MARK_ORDER.iter().position(|o| *o == m.kind).unwrap_or(99), m.attr("id").to_string()));
        if let Some(mut a) = x.atom {
            a.marks = marks;
            out.push(a);
        } else {
            match out.last_mut() {
                Some(l) if l.kind == "text" && l.marks == marks => l.text.as_mut().unwrap().push(x.c),
                _ => {
                    let mut n = Node::text(&x.c.to_string());
                    n.marks = marks;
                    out.push(n);
                }
            }
        }
    }
    out
}
/// Vergleichstext eines Blocks mit allen Ebenen.
fn key(n: &Node) -> String {
    let mut s = format!("{}|", if matches!(n.kind.as_str(), "paragraph" | "heading" | "verse") { "p" } else { n.kind.as_str() });
    fn go(n: &Node, s: &mut String) {
        if n.kind == "text" {
            s.push_str(n.text.as_deref().unwrap_or(""));
        } else if n.content.is_empty() && !n.is_textblock() {
            s.push(ATOM);
        } else {
            for c in &n.content {
                go(c, s);
            }
            if n.is_textblock() {
                s.push('\n');
            }
        }
    }
    go(n, &mut s);
    s
}
fn ratio(a: &str, b: &str) -> f32 {
    if a == b {
        return 1.0;
    }
    let (x, y): (Vec<&str>, Vec<&str>) = (a.split_whitespace().collect(), b.split_whitespace().collect());
    if x.is_empty() || y.is_empty() {
        return 0.0;
    }
    similar::capture_diff_slices(Algorithm::Myers, &x, &y).iter().map(|o| if let DiffOp::Equal { len, .. } = o { *len as f32 } else { 0.0 }).sum::<f32>() * 2.0 / (x.len() + y.len()) as f32
}
/// Ordnet b-Einträge den a-Einträgen zu: Ergebnis je b der Index in a.
fn align(a: &[String], b: &[String]) -> Vec<Option<usize>> {
    let mut m = vec![None; b.len()];
    for op in similar::capture_diff_slices(Algorithm::Patience, a, b) {
        match op {
            DiffOp::Equal { old_index, new_index, len } => {
                for i in 0..len {
                    m[new_index + i] = Some(old_index + i);
                }
            }
            DiffOp::Replace { old_index, old_len, new_index, new_len } => {
                // Reihenfolgetreue Zuordnung mit größter Gesamtähnlichkeit
                let (n, k) = (old_len.min(400), new_len.min(400));
                let mut t = vec![vec![0f32; k + 1]; n + 1];
                let mut r = vec![vec![0f32; k]; n];
                for i in (0..n).rev() {
                    for j in (0..k).rev() {
                        r[i][j] = ratio(&a[old_index + i], &b[new_index + j]);
                        let hit = if r[i][j] >= 0.35 { r[i][j] + t[i + 1][j + 1] } else { 0.0 };
                        t[i][j] = hit.max(t[i + 1][j]).max(t[i][j + 1]);
                    }
                }
                let (mut i, mut j) = (0, 0);
                while i < n && j < k {
                    if r[i][j] >= 0.35 && t[i][j] == r[i][j] + t[i + 1][j + 1] {
                        m[new_index + j] = Some(old_index + i);
                        i += 1;
                        j += 1;
                    } else if t[i][j] == t[i + 1][j] {
                        i += 1;
                    } else {
                        j += 1;
                    }
                }
                if old_len == 1 && new_len == 1 && m[new_index].is_none() && a[old_index].split('|').next() == b[new_index].split('|').next() {
                    m[new_index] = Some(old_index);
                }
            }
            _ => {}
        }
    }
    m
}

fn untracked(kind: &str, now: &str, n: &mut usize) -> Mark {
    *n += 1;
    Mark::new(kind).with("id", format!("u{:x}{n}", now.len() * 7919 + *n * 104729)).with("author", UNTRACKED).with("date", now)
}

struct Ctx<'a> {
    known: &'a HashSet<Key>,
    now: &'a str,
    cmap: &'a HashMap<String, String>,
    check_format: bool,
    un: &'a mut usize,
    rep: &'a mut SceneReport,
}

fn is_new(m: &Mark, known: &HashSet<Key>) -> bool {
    !known.contains(&change_key(&m.kind, &m.attrs))
}
fn fmts(m: &[Mark]) -> Vec<&str> {
    FORMATS.iter().copied().filter(|f| m.iter().any(|x| x.kind == *f)).collect()
}

enum Edit {
    Ins(U),
    /// Absatz endet hier; Attribute für den Absatz davor, Art des nächsten
    Split(Value, Node),
}

/// Überträgt die Änderungen der Word-Blöcke `t` (Basis `b`) auf den heutigen Block `o`.
fn overlay(t: &[Node], b: &Node, o: &Node, c: &mut Ctx) -> Vec<Node> {
    let bu = units(&b.content);
    let ou = units(&o.content);
    // Word-Seite in Basis-Folge und Einfügungen zerlegen
    let mut tb: Vec<U> = vec![];
    let mut del: Vec<Option<Mark>> = vec![];
    let mut edits: Vec<(usize, Edit)> = vec![];
    for (bi, blk) in t.iter().enumerate() {
        for mut u in units(&blk.content) {
            let ni = u.marks.iter().find(|m| m.kind == "ins" && is_new(m, c.known)).cloned();
            let nd = u.marks.iter().find(|m| m.kind == "del" && is_new(m, c.known)).cloned();
            for m in &mut u.marks {
                if m.kind == "comment" {
                    let i = c.cmap.get(m.attr("id")).cloned().unwrap_or_default();
                    m.attrs.insert("id".into(), json!(i));
                }
            }
            u.marks.retain(|m| m.kind != "comment" || !m.attr("id").is_empty());
            if ni.is_some() {
                edits.push((tb.len(), Edit::Ins(u)));
            } else {
                tb.push(u);
                del.push(nd);
            }
        }
        if bi + 1 < t.len() {
            edits.push((tb.len(), Edit::Split(blk.attrs.get("mark_ins").cloned().unwrap_or(Value::Null), Node { content: vec![], ..t[bi + 1].clone() })));
        }
    }
    // Nicht protokollierte Textänderungen: Basis-Folge gegen echte Basis
    let bs: Vec<char> = bu.iter().map(|u| u.c).collect();
    let ts: Vec<char> = tb.iter().map(|u| u.c).collect();
    let mut t2b: Vec<Option<usize>> = vec![None; tb.len()];
    let mut b_del: Vec<Option<Mark>> = vec![None; bu.len()];
    let mut anchor: Vec<usize> = vec![0; tb.len() + 1];
    let mut extra: Vec<(usize, usize, U)> = vec![];
    if bs == ts {
        for i in 0..tb.len() {
            t2b[i] = Some(i);
            anchor[i] = i;
        }
        anchor[tb.len()] = bu.len();
    } else {
        for op in diff_words(&bs, &ts) {
            match op {
                DiffOp::Equal { old_index, new_index, len } => {
                    for i in 0..len {
                        t2b[new_index + i] = Some(old_index + i);
                        anchor[new_index + i] = old_index + i;
                    }
                }
                DiffOp::Delete { old_index, old_len, .. } | DiffOp::Replace { old_index, old_len, .. } => {
                    let m = untracked("del", c.now, c.un);
                    c.rep.untracked += 1;
                    for x in &mut b_del[old_index..old_index + old_len] {
                        *x = Some(m.clone());
                    }
                    if let DiffOp::Replace { new_index, new_len, .. } = op {
                        let m = untracked("ins", c.now, c.un);
                        for i in 0..new_len {
                            let mut u = tb[new_index + i].clone();
                            u.marks.push(m.clone());
                            anchor[new_index + i] = old_index + old_len;
                            extra.push((old_index + old_len, new_index + i, u));
                        }
                    }
                }
                DiffOp::Insert { old_index, new_index, new_len } => {
                    let m = untracked("ins", c.now, c.un);
                    c.rep.untracked += 1;
                    for i in 0..new_len {
                        let mut u = tb[new_index + i].clone();
                        u.marks.push(m.clone());
                        anchor[new_index + i] = old_index;
                        extra.push((old_index, new_index + i, u));
                    }
                }
            }
        }
        anchor[tb.len()] = bu.len();
    }
    for (i, d) in del.iter().enumerate() {
        if let (Some(m), Some(b)) = (d, t2b[i]) {
            b_del[b] = Some(m.clone());
        }
    }
    // Basis auf heutigen Stand abbilden
    let os: Vec<char> = ou.iter().map(|u| u.c).collect();
    let mut b2o: Vec<Option<usize>> = vec![None; bu.len()];
    if os == bs {
        for (i, x) in b2o.iter_mut().enumerate() {
            *x = Some(i);
        }
    } else {
        for op in diff_words(&bs, &os) {
            if let DiffOp::Equal { old_index, new_index, len } = op {
                for i in 0..len {
                    b2o[old_index + i] = Some(new_index + i);
                }
            }
        }
    }
    let mut conflict = false;
    let at_o = |b: usize| -> usize { b2o[..b].iter().rev().find_map(|x| x.map(|o| o + 1)).unwrap_or(0) };
    // Einfügungen vor O-Position sammeln: (O-Position, Reihenfolge, Edit)
    let mut ins: Vec<(usize, (usize, usize), Edit)> = vec![];
    for (n, (pos, e)) in edits.into_iter().enumerate() {
        let b = anchor[pos];
        let near = (b > 0 && b2o[b - 1].is_none()) || (b < b2o.len() && b2o[b].is_none());
        if near && matches!(&e, Edit::Ins(u) if !u.c.is_whitespace()) {
            conflict = true;
        }
        let known_in_base = b;
        ins.push((at_o(known_in_base), (pos * 2, n), e));
    }
    for (b, ti, u) in extra {
        ins.push((at_o(b), (ti * 2 + 1, 0), Edit::Ins(u)));
    }
    ins.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
    let mut o_del: Vec<Option<Mark>> = vec![None; ou.len()];
    let mut gone = 0;
    for (b, m) in b_del.iter().enumerate() {
        if let Some(m) = m {
            match b2o[b] {
                Some(o) => o_del[o] = Some(m.clone()),
                None => gone += 1,
            }
        }
    }
    let ndel = b_del.iter().filter(|m| m.is_some()).count();
    if gone > 0 && gone < ndel {
        conflict = true;
    }
    // Formatierung und Kommentare je Zeichen übernehmen
    let mut o_fmt: Vec<Option<(Vec<Mark>, Mark)>> = vec![None; ou.len()];
    let mut o_com: Vec<Vec<Mark>> = vec![vec![]; ou.len()];
    let mut um: Option<Mark> = None;
    for (i, u) in tb.iter().enumerate() {
        let Some(b) = t2b[i] else { continue };
        let Some(o) = b2o[b] else { continue };
        let f: Vec<Mark> = u.marks.iter().filter(|m| FORMATS.contains(&m.kind.as_str())).cloned().collect();
        if let Some(m) = u.marks.iter().find(|m| m.kind == "fmt" && is_new(m, c.known)) {
            o_fmt[o] = Some((f, m.clone()));
            um = None;
        } else if c.check_format && u.atom.is_none() && !u.c.is_whitespace() && fmts(&u.marks) != fmts(&bu[b].marks) && !bu[b].marks.iter().any(|m| m.kind == "fmt") {
            let m = um.get_or_insert_with(|| {
                c.rep.untracked += 1;
                let old: Vec<Mark> = bu[b].marks.iter().filter(|m| FORMATS.contains(&m.kind.as_str())).cloned().collect();
                untracked("fmt", c.now, c.un).with("old", json!(old))
            });
            o_fmt[o] = Some((f, m.clone()));
        } else if !u.c.is_whitespace() {
            um = None;
        }
        for m in u.marks.iter().filter(|m| m.kind == "comment") {
            if !ou[o].marks.contains(m) {
                o_com[o].push(m.clone());
            }
        }
    }
    // Ausgabe
    let mut out: Vec<Node> = vec![];
    let mut cur = Node { content: vec![], ..o.clone() };
    if let Some(l) = t.first() {
        block_attrs(&mut cur, l, b, c);
    }
    let mut buf: Vec<U> = vec![];
    let mut it = ins.into_iter().peekable();
    for i in 0..=ou.len() {
        while it.peek().is_some_and(|x| x.0 == i) {
            match it.next().unwrap().2 {
                Edit::Ins(u) => buf.push(u),
                Edit::Split(m, next) => {
                    cur.content = nodes(std::mem::take(&mut buf));
                    let mut nx = Node { content: vec![], attrs: cur.attrs.clone(), kind: cur.kind.clone(), ..Default::default() };
                    if !m.is_null() {
                        cur.attrs.insert("mark_ins".into(), m);
                    } else {
                        cur.attrs.insert("mark_ins".into(), Value::Object(untracked("ins", c.now, c.un).attrs));
                        c.rep.untracked += 1;
                    }
                    out.push(std::mem::take(&mut cur));
                    if next.kind != b.kind {
                        nx.kind = next.kind.clone();
                        nx.attrs = next.attrs.clone();
                    }
                    for k in ["mark_ins", "mark_del"] {
                        nx.attrs.remove(k);
                    }
                    if let Some(d) = next.attrs.get("mark_del") {
                        nx.attrs.insert("mark_del".into(), d.clone());
                    }
                    cur = nx;
                }
            }
        }
        if i < ou.len() {
            let mut u = ou[i].clone();
            if let Some(m) = &o_del[i] {
                if !u.marks.iter().any(|x| x.kind == "del") {
                    u.marks.push(m.clone());
                }
            }
            if let Some((f, m)) = &o_fmt[i] {
                u.marks.retain(|x| !FORMATS.contains(&x.kind.as_str()) && x.kind != "fmt");
                u.marks.extend(f.iter().cloned());
                u.marks.push(m.clone());
            }
            u.marks.extend(o_com[i].iter().cloned());
            buf.push(u);
        }
    }
    cur.content = nodes(buf);
    out.push(cur);
    if conflict {
        let s: String = b.plain_all().chars().take(120).collect();
        c.rep.conflicts.push(s);
        for x in &mut out {
            x.attrs.insert("conflict".into(), json!(true));
        }
    }
    out
}

fn block_attrs(cur: &mut Node, t: &Node, b: &Node, c: &mut Ctx) {
    for k in ["mark_del", "fmt_change"] {
        if let Some(v) = t.attrs.get(k).and_then(|v| v.as_object()) {
            if !c.known.contains(&change_key(k, v)) {
                cur.attrs.insert(k.into(), t.attrs[k].clone());
                if k == "fmt_change" {
                    cur.kind = t.kind.clone();
                    for a in ["align", "level"] {
                        match t.attrs.get(a) {
                            Some(v) => cur.attrs.insert(a.into(), v.clone()),
                            None => cur.attrs.remove(a),
                        };
                    }
                }
            }
        }
    }
    if t.kind != b.kind && !t.attrs.contains_key("fmt_change") && matches!((t.kind.as_str(), b.kind.as_str()), ("heading", "paragraph") | ("paragraph", "heading")) {
        let mut v = untracked("fmt", c.now, c.un).attrs;
        v.insert("kind".into(), json!(b.kind));
        let mut old = serde_json::Map::new();
        for a in ["align", "level"] {
            if let Some(x) = b.attrs.get(a) {
                old.insert(a.into(), x.clone());
            }
        }
        v.insert("old".into(), Value::Object(old));
        cur.kind = t.kind.clone();
        if let Some(l) = t.attrs.get("level") {
            cur.attrs.insert("level".into(), l.clone());
        }
        cur.attrs.insert("fmt_change".into(), Value::Object(v));
        c.rep.untracked += 1;
    }
}

/// Zeichenvergleich, der auf Wortgrenzen ausgerichtet ist.
fn diff_words(a: &[char], b: &[char]) -> Vec<DiffOp> {
    fn tok(s: &[char]) -> Vec<(usize, usize)> {
        let mut v = vec![];
        let mut i = 0;
        while i < s.len() {
            let st = i;
            if s[i].is_alphanumeric() {
                while i < s.len() && s[i].is_alphanumeric() {
                    i += 1;
                }
            } else {
                i += 1;
            }
            v.push((st, i));
        }
        v
    }
    let (ta, tb) = (tok(a), tok(b));
    let (wa, wb): (Vec<&[char]>, Vec<&[char]>) = (ta.iter().map(|t| &a[t.0..t.1]).collect(), tb.iter().map(|t| &b[t.0..t.1]).collect());
    let pa = |i: usize| ta.get(i).map(|t| t.0).unwrap_or(a.len());
    let pb = |i: usize| tb.get(i).map(|t| t.0).unwrap_or(b.len());
    similar::capture_diff_slices(Algorithm::Myers, &wa, &wb)
        .into_iter()
        .map(|o| match o {
            DiffOp::Equal { old_index, new_index, len } => DiffOp::Equal { old_index: pa(old_index), new_index: pb(new_index), len: pa(old_index + len) - pa(old_index) },
            DiffOp::Delete { old_index, old_len, new_index } => DiffOp::Delete { old_index: pa(old_index), old_len: pa(old_index + old_len) - pa(old_index), new_index: pb(new_index) },
            DiffOp::Insert { old_index, new_index, new_len } => DiffOp::Insert { old_index: pa(old_index), new_index: pb(new_index), new_len: pb(new_index + new_len) - pb(new_index) },
            DiffOp::Replace { old_index, old_len, new_index, new_len } => DiffOp::Replace { old_index: pa(old_index), old_len: pa(old_index + old_len) - pa(old_index), new_index: pb(new_index), new_len: pb(new_index + new_len) - pb(new_index) },
        })
        .collect()
}

/// Gleiche Verschachtelung bis auf den Text?
fn same_shape(a: &Node, b: &Node) -> bool {
    if a.is_textblock() && b.is_textblock() {
        return true;
    }
    a.kind == b.kind && a.content.len() == b.content.len() && !a.attrs.contains_key("row_ins") && !a.attrs.contains_key("row_del") && !a.is_textblock() && a.content.iter().zip(&b.content).all(|(x, y)| same_shape(x, y))
}
fn deep_overlay(t: &Node, b: &Node, o: &Node, c: &mut Ctx) -> Node {
    if t.is_textblock() {
        return overlay(std::slice::from_ref(t), b, o, c).pop().unwrap();
    }
    let mut r = o.clone();
    r.content = t.content.iter().zip(&b.content).zip(&o.content).map(|((t, b), o)| deep_overlay(t, b, o, c)).collect();
    r
}

/// Platzhalter für Belege in Notizen: über die Kennung zurück in `[@kant, S. 5]`, sonst bleibt der sichtbare Text.
fn note_cites(t: &str, tags: &HashMap<String, Node>) -> String {
    let mut o = String::new();
    let mut r = t;
    while let Some((a, rest)) = r.split_once('\u{E000}') {
        o.push_str(a);
        let (tag, rest) = rest.split_once('\u{E001}').unwrap_or(("", rest));
        let (shown, rest) = rest.split_once('\u{E002}').unwrap_or((rest, ""));
        match tags.get(tag) {
            Some(n) => o.push_str(&suite_core::markdown::inline(std::slice::from_ref(n), &mut vec![])),
            None => o.push_str(shown),
        }
        r = rest;
    }
    o + r
}
/// Beim Einlesen ohne Bezug zum Projekt: Belege in Notizen als einfacher Text.
pub fn plain_notes(blocks: &mut [Node]) {
    for b in blocks {
        b.walk_mut(&mut |n| {
            if n.kind == "footnote" && n.attr("text").contains('\u{E000}') {
                let t = note_cites(n.attr("text"), &HashMap::new());
                n.attrs.insert("text".into(), serde_json::json!(t));
            }
        });
    }
}
/// Zitate, Verweise, Registermarken und Notizen mit ihren vollständigen Daten aus der Basis versehen.
fn hydrate(blocks: &mut [Node], base: &[Node]) {
    let mut tags: HashMap<String, Node> = HashMap::new();
    let mut idx: HashMap<(String, String), Node> = HashMap::new();
    let mut notes: HashMap<String, Node> = HashMap::new();
    for b in base {
        b.walk(&mut |n| match n.kind.as_str() {
            "citation" | "xref" => {
                tags.insert(format!("zit_{}", atom_tag(&Node { marks: vec![], ..n.clone() })), n.clone());
            }
            "index_mark" => {
                idx.insert((n.attr("term").into(), n.attr("sub").into()), n.clone());
            }
            "footnote" => {
                for c in suite_core::markdown::parse_inline(n.attr("text")).into_iter().filter(|c| c.kind == "citation") {
                    tags.insert(format!("zit_{}", atom_tag(&Node { marks: vec![], ..c.clone() })), c);
                }
                notes.insert(n.attr("text").trim().into(), n.clone());
            }
            _ => {}
        });
    }
    for b in blocks {
        b.walk_mut(&mut |n| {
            if n.kind == "footnote" && n.attr("text").contains('\u{E000}') {
                let t = note_cites(n.attr("text"), &tags);
                n.attrs.insert("text".into(), serde_json::json!(t));
            }
            let src = match n.kind.as_str() {
                "citation" => tags.get(n.attr("tag")),
                "index_mark" => idx.get(&(n.attr("term").to_string(), n.attr("sub").to_string())),
                "footnote" => notes.get(n.attr("text").trim()),
                _ => None,
            };
            if let Some(s) = src {
                n.kind = s.kind.clone();
                n.attrs = s.attrs.clone();
            }
        });
    }
}

fn has_new_comment(n: &Node, cmap: &HashMap<String, String>, existing: &HashSet<String>) -> bool {
    let mut f = false;
    n.walk(&mut |x| {
        for m in x.marks.iter().filter(|m| m.kind == "comment") {
            if cmap.get(m.attr("id")).is_some_and(|i| !existing.contains(i)) {
                f = true;
            }
        }
    });
    f
}
fn mark_block(n: &mut Node, m: &Mark, attr: &str) {
    n.walk_mut(&mut |x| {
        if x.is_textblock() {
            for c in &mut x.content {
                if !c.has_mark(&m.kind) {
                    c.marks.push(m.clone());
                }
            }
            x.attrs.insert(attr.into(), Value::Object(m.attrs.clone()));
        }
    });
}
fn has_text(n: &Node) -> bool {
    let mut f = false;
    n.walk(&mut |x| f |= !x.is_textblock() && x.content.is_empty() && x.kind != "doc");
    f
}

pub struct Input<'a> {
    /// Stand beim Export je Szene
    pub base: &'a BTreeMap<String, Node>,
    /// Heutiger Stand je Szene
    pub ours: &'a BTreeMap<String, Node>,
    /// Reihenfolge der Szenen beim Export
    pub order: &'a [String],
    pub titles: &'a BTreeMap<String, String>,
    pub comments: &'a BTreeMap<String, Value>,
    pub check_format: bool,
    pub now: String,
    /// Texte der Titelseite, die nicht zum Manuskript gehören
    pub ignore: Vec<String>,
}

fn match_comments(list: &[IComment], have: &BTreeMap<String, Value>) -> (HashMap<String, String>, BTreeMap<String, Value>) {
    let mut map = HashMap::new();
    let mut new = BTreeMap::new();
    let mut used = HashSet::new();
    for c in list {
        let hit = have.iter().find(|(k, v)| {
            !used.contains(*k)
                && v.get("text").and_then(|t| t.as_str()).unwrap_or("").trim() == c.text.trim()
                && (v.get("author").and_then(|t| t.as_str()).unwrap_or("") == c.author || c.author == "Autor")
        });
        let id = match hit {
            Some((k, _)) => k.clone(),
            None => suite_core::project::new_id(),
        };
        used.insert(id.clone());
        map.insert(c.num.clone(), id.clone());
        if hit.is_none() || hit.is_some_and(|h| h.1.get("resolved").and_then(|r| r.as_bool()).unwrap_or(false) != c.done) {
            new.insert(id.clone(), json!({"id": id, "author": c.author, "date": c.date, "text": c.text, "resolved": c.done}));
        }
    }
    for c in list {
        if let (Some(p), Some(v)) = (c.parent.as_ref().and_then(|p| map.get(p)).cloned(), new.get_mut(&map[&c.num])) {
            v["parent"] = json!(p);
        }
    }
    (map, new)
}

pub fn merge(imp: &Imported, i: &Input) -> Merged {
    let mut out = Merged { warnings: imp.warnings.clone(), ..Default::default() };
    let (cmap, newc) = match_comments(&imp.comments, i.comments);
    let existing: HashSet<String> = i.comments.keys().cloned().collect();
    out.comments = newc;
    // 1. Blöcke den Szenen zuordnen
    let mut t: Vec<(Option<String>, Node)> = vec![];
    for b in &imp.blocks {
        match &b.role {
            Role::Separator => {}
            Role::Title(id) => {
                let n = resolve(&Node::doc(vec![b.node.clone()]), true, None).plain();
                if i.titles.get(id).is_some_and(|o| o.trim() != n.trim()) && !n.trim().is_empty() {
                    out.titles.push((id.clone(), n.trim().into()));
                }
            }
            Role::Text => {
                let known = b.scene.as_ref().filter(|s| i.base.contains_key(*s)).cloned();
                if known.is_none() && (i.ignore.iter().any(|x| !x.is_empty() && x == b.node.plain().trim()) || i.titles.values().any(|x| !x.is_empty() && x == b.node.plain().trim()) || (b.node.kind == "scene_break")) {
                    continue;
                }
                if known.is_none() && !has_text(&b.node) {
                    continue;
                }
                t.push((known, b.node.clone()));
            }
        }
    }
    let missing = t.iter().any(|x| x.0.is_none());
    if missing {
        // Anker fehlen: über den Text zuordnen
        let mut bk = vec![];
        let mut bs = vec![];
        for s in i.order {
            for b in i.base.get(s).map(|n| n.content.as_slice()).unwrap_or_default() {
                bk.push(key(b));
                bs.push(s.clone());
            }
        }
        let all: Vec<Node> = i.base.values().flat_map(|n| n.content.clone()).collect();
        let known = keys_of(&all);
        // Getrennte Absätze gehören zusammen und werden gemeinsam zugeordnet
        let blocks: Vec<Node> = t.iter().map(|x| x.1.clone()).collect();
        let gs = group(&blocks, &known);
        let tk: Vec<String> = gs
            .iter()
            .map(|g| {
                let d = Node::doc(blocks[g.clone()].to_vec());
                resolve(&d, false, Some(&new_ids(&d, &known))).content.iter().map(key).collect::<Vec<_>>().join("")
            })
            .collect();
        let m = align(&bk, &tk);
        let mut gsc: Vec<Option<String>> = gs.iter().zip(&m).map(|(g, a)| t[g.start].0.clone().or(a.map(|a| bs[a].clone()))).collect();
        for k in 1..gsc.len() {
            if gsc[k].is_none() {
                gsc[k] = gsc[k - 1].clone();
            }
        }
        for k in (0..gsc.len().saturating_sub(1)).rev() {
            if gsc[k].is_none() {
                gsc[k] = gsc[k + 1].clone();
            }
        }
        for (g, s) in gs.into_iter().zip(gsc) {
            for x in &mut t[g] {
                x.0 = x.0.clone().or(s.clone());
            }
        }
        out.warnings.push("Einige Szenen-Anker fehlten. Der Text wurde über den Inhalt zugeordnet.".into());
    }
    let mut per: BTreeMap<String, Vec<Node>> = BTreeMap::new();
    for (s, n) in t {
        match s {
            Some(s) => per.entry(s).or_default().push(n),
            None => out.lost.push(n),
        }
    }
    // 2. Je Szene zusammenführen
    for s in i.order {
        let Some(base) = i.base.get(s) else { continue };
        let mut tb = per.remove(s).unwrap_or_default();
        let Some(ours) = i.ours.get(s) else {
            if !tb.is_empty() {
                out.warnings.push(format!("Eine Szene gibt es im Projekt nicht mehr: {}", i.titles.get(s).cloned().unwrap_or_default()));
                out.lost.extend(tb);
            }
            continue;
        };
        hydrate(&mut tb, &base.content);
        let known = keys_of(&base.content);
        let mut rep = SceneReport { id: s.clone(), ..Default::default() };
        for b in &tb {
            let mut ids: HashSet<(String, String)> = HashSet::new();
            b.walk(&mut |n| {
                for m in &n.marks {
                    if is_new(m, &known) || m.kind == "comment" {
                        ids.insert((m.kind.clone(), m.attr("id").into()));
                    }
                }
            });
            rep.insertions += ids.iter().filter(|x| x.0 == "ins").count();
            rep.deletions += ids.iter().filter(|x| x.0 == "del").count();
            rep.formats += ids.iter().filter(|x| x.0 == "fmt").count();
            rep.comments += ids.iter().filter(|x| x.0 == "comment" && cmap.get(&x.1).is_some_and(|k| !existing.contains(k))).count();
        }
        let mut un = 0;
        let mut c = Ctx { known: &known, now: &i.now, cmap: &cmap, check_format: i.check_format, un: &mut un, rep: &mut rep };
        let doc = merge_scene(&tb, &base.content, &ours.content, &mut c, &existing);
        if doc != ours.content {
            let mut d = Node::doc(doc);
            d.normalize();
            out.scenes.insert(s.clone(), d);
        }
        if rep.insertions + rep.deletions + rep.formats + rep.comments + rep.untracked + rep.conflicts.len() > 0 {
            out.reports.push(rep);
        }
    }
    out
}

/// Durch eingefügte Absatzmarken getrennte Absätze gehören zusammen.
fn group(t: &[Node], known: &HashSet<Key>) -> Vec<std::ops::Range<usize>> {
    let mut g: Vec<std::ops::Range<usize>> = vec![];
    let mut join = false;
    for (i, n) in t.iter().enumerate() {
        match g.last_mut() {
            Some(l) if join => l.end = i + 1,
            _ => g.push(i..i + 1),
        }
        join = n.is_textblock() && n.attrs.get("mark_ins").and_then(|m| m.as_object()).is_some_and(|m| !known.contains(&change_key("mark_ins", m)));
    }
    g
}

fn merge_scene(t: &[Node], b: &[Node], o: &[Node], c: &mut Ctx, existing: &HashSet<String>) -> Vec<Node> {
    let groups: Vec<Vec<Node>> = group(t, c.known).into_iter().map(|r| t[r].to_vec()).collect();
    let empty_doc = |n: &Node| n.is_textblock() && n.content.is_empty();
    let rej: Vec<Vec<Node>> = groups
        .iter()
        .map(|g| {
            let d = Node::doc(g.clone());
            let ids = new_ids(&d, c.known);
            resolve(&d, false, Some(&ids)).content
        })
        .collect();
    let tk: Vec<String> = rej.iter().map(|r| r.iter().map(key).collect::<Vec<_>>().join("")).collect();
    let bk: Vec<String> = b.iter().map(key).collect();
    let ok: Vec<String> = o.iter().map(key).collect();
    let t2b = align(&bk, &tk);
    let o2b = align(&bk, &ok);
    let mut b2o: Vec<Option<usize>> = vec![None; b.len()];
    for (oi, bi) in o2b.iter().enumerate() {
        if let Some(bi) = bi {
            b2o[*bi] = Some(oi);
        }
    }
    let mut repl: Vec<Option<Vec<Node>>> = vec![None; o.len()];
    let mut after: BTreeMap<usize, Vec<Node>> = BTreeMap::new();
    let mut pos = 0usize;
    let mut seen = vec![false; b.len()];
    for (gi, g) in groups.iter().enumerate() {
        let gdoc = Node::doc(g.clone());
        let fresh = !new_ids(&gdoc, c.known).is_empty() || has_new_comment(&gdoc, c.cmap, existing);
        match t2b[gi] {
            Some(bi) => {
                seen[bi] = true;
                if let Some(oi) = b2o[bi] {
                    pos = oi + 1;
                }
                let fmt_diff = c.check_format && g.len() == 1 && format_differs(&g[0], &b[bi]);
                let kind_diff = g.len() == 1 && g[0].kind != b[bi].kind && g[0].is_textblock() && b[bi].is_textblock() && !matches!(b[bi].kind.as_str(), "verse" | "screenplay" | "code_block");
                if !fresh && tk[gi] == bk[bi] && !fmt_diff && !kind_diff {
                    continue;
                }
                let Some(oi) = b2o[bi] else {
                    c.rep.conflicts.push(format!("Absatz im Projekt entfernt, im Lektorat bearbeitet: {}", b[bi].plain_all().chars().take(120).collect::<String>()));
                    let mut g = g.clone();
                    for x in &mut g {
                        remap(x, c);
                        x.attrs.insert("conflict".into(), json!(true));
                    }
                    after.entry(pos).or_default().extend(g);
                    continue;
                };
                let (bb, oo) = (&b[bi], &o[oi]);
                if bb.is_textblock() && oo.is_textblock() && g.iter().all(|x| x.is_textblock()) {
                    repl[oi] = Some(overlay(g, bb, oo, c));
                } else if g.len() == 1 && same_shape(&g[0], bb) && same_shape(bb, oo) {
                    repl[oi] = Some(vec![deep_overlay(&g[0], bb, oo, c)]);
                } else if oo == bb {
                    let mut g = g.clone();
                    g.iter_mut().for_each(|x| remap(x, c));
                    repl[oi] = Some(g);
                } else {
                    c.rep.conflicts.push(format!("Beide Seiten geändert: {}", bb.plain_all().chars().take(120).collect::<String>()));
                    let mut g = g.clone();
                    for x in &mut g {
                        remap(x, c);
                        x.attrs.insert("conflict".into(), json!(true));
                    }
                    let mut v = vec![oo.clone()];
                    v.extend(g);
                    repl[oi] = Some(v);
                }
            }
            None => {
                let mut g = g.clone();
                g.iter_mut().for_each(|x| remap(x, c));
                if tk[gi].split('|').nth(1).is_none_or(|x| x.trim().is_empty()) && !g.iter().any(has_text) {
                    continue; // leere Absätze aus Word
                }
                if !rej[gi].is_empty() && rej[gi].iter().any(has_text) {
                    let m = untracked("ins", c.now, c.un);
                    c.rep.untracked += 1;
                    g.iter_mut().for_each(|x| mark_block(x, &m, "mark_ins"));
                }
                after.entry(pos).or_default().extend(g);
            }
        }
    }
    for (bi, s) in seen.iter().enumerate() {
        if *s || empty_doc(&b[bi]) {
            continue;
        }
        if let Some(oi) = b2o[bi] {
            if b[bi].kind == "page_break" {
                continue;
            }
            let m = untracked("del", c.now, c.un);
            c.rep.untracked += 1;
            if o[oi].content.is_empty() {
                c.rep.conflicts.push(format!("Im Word-Dokument fehlt: {}", if b[bi].kind == "image" { "ein Bild" } else { "ein Trenner" }));
                continue;
            }
            if ok[oi] != bk[bi] {
                c.rep.conflicts.push(format!("Im Projekt bearbeitet, im Lektorat gelöscht: {}", b[bi].plain_all().chars().take(120).collect::<String>()));
            }
            let mut n = o[oi].clone();
            mark_block(&mut n, &m, "mark_del");
            repl[oi] = Some(vec![n]);
        }
    }
    let mut out = vec![];
    for (oi, n) in o.iter().enumerate() {
        out.extend(after.remove(&oi).unwrap_or_default());
        match repl[oi].take() {
            Some(v) => out.extend(v),
            None => out.push(n.clone()),
        }
    }
    for (_, v) in after {
        out.extend(v);
    }
    out
}
fn remap(n: &mut Node, c: &Ctx) {
    n.walk_mut(&mut |x| {
        for m in &mut x.marks {
            if m.kind == "comment" {
                let i = c.cmap.get(m.attr("id")).cloned().unwrap_or_default();
                m.attrs.insert("id".into(), json!(i));
            }
        }
        x.marks.retain(|m| m.kind != "comment" || !m.attr("id").is_empty());
    });
}
fn format_differs(t: &Node, b: &Node) -> bool {
    let (x, y) = (t.textblocks(), b.textblocks());
    if x.len() != y.len() {
        return false;
    }
    x.iter().zip(&y).any(|(x, y)| {
        let (u, v) = (units(&x.content), units(&y.content));
        u.len() == v.len() && u.iter().zip(&v).any(|(p, q)| p.c == q.c && p.atom.is_none() && !p.c.is_whitespace() && fmts(&p.marks) != fmts(&q.marks))
    })
}

/// Freier Import ohne Bezug zu einem Projekt: Überschriften bilden Kapitel, Trenner Szenen.
pub struct Section {
    pub level: i64,
    pub title: String,
    pub scenes: Vec<Vec<Node>>,
}
pub fn sections(blocks: Vec<IBlock>, split_level: i64, split_scenes: bool) -> Vec<Section> {
    let mut v = vec![Section { level: 0, title: String::new(), scenes: vec![vec![]] }];
    for b in blocks {
        let n = b.node;
        if n.kind == "heading" && n.attr_i("level", 1) <= split_level && has_text(&n) {
            v.push(Section { level: n.attr_i("level", 1), title: n.plain().replace('\n', " "), scenes: vec![vec![]] });
        } else if n.kind == "scene_break" && split_scenes {
            if !v.last().unwrap().scenes.last().unwrap().is_empty() {
                v.last_mut().unwrap().scenes.push(vec![]);
            }
        } else {
            if n.is_textblock() && n.content.is_empty() && v.last().unwrap().scenes.last().unwrap().is_empty() {
                continue;
            }
            v.last_mut().unwrap().scenes.last_mut().unwrap().push(n);
        }
    }
    for s in &mut v {
        while s.scenes.len() > 1 && s.scenes.last().unwrap().is_empty() {
            s.scenes.pop();
        }
    }
    v.retain(|s| s.level > 0 || s.scenes.iter().any(|x| !x.is_empty()));
    v
}
