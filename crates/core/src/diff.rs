//! Word and paragraph comparison (Myers).
use crate::doc::Node;
use serde::Serialize;
use similar::{ChangeTag, TextDiff};

#[derive(Debug, Serialize, Clone, PartialEq)]
pub struct Piece {
    pub op: &'static str,
    pub text: String,
}
#[derive(Debug, Serialize, Clone)]
pub struct Block {
    pub op: &'static str,
    pub pieces: Vec<Piece>,
}

pub fn words(a: &str, b: &str) -> Vec<Piece> {
    let d = TextDiff::from_unicode_words(a, b);
    let mut out: Vec<Piece> = vec![];
    for c in d.iter_all_changes() {
        let op = match c.tag() {
            ChangeTag::Equal => "=",
            ChangeTag::Delete => "-",
            ChangeTag::Insert => "+",
        };
        match out.last_mut() {
            Some(l) if l.op == op => l.text.push_str(c.value()),
            _ => out.push(Piece { op, text: c.value().into() }),
        }
    }
    out
}

pub fn docs(a: &Node, b: &Node) -> Vec<Block> {
    let (ta, tb) = (a.plain(), b.plain());
    let (la, lb): (Vec<&str>, Vec<&str>) = (ta.split('\n').collect(), tb.split('\n').collect());
    let ops = similar::capture_diff_slices(similar::Algorithm::Myers, &la, &lb);
    let mut out = vec![];
    for o in ops {
        use similar::DiffOp::*;
        match o {
            Equal { old_index, len, .. } => out.extend(la[old_index..old_index + len].iter().map(|t| Block { op: "=", pieces: vec![Piece { op: "=", text: t.to_string() }] })),
            Delete { old_index, old_len, .. } => out.extend(la[old_index..old_index + old_len].iter().map(|t| Block { op: "-", pieces: vec![Piece { op: "-", text: t.to_string() }] })),
            Insert { new_index, new_len, .. } => out.extend(lb[new_index..new_index + new_len].iter().map(|t| Block { op: "+", pieces: vec![Piece { op: "+", text: t.to_string() }] })),
            Replace { old_index, old_len, new_index, new_len } => {
                let n = old_len.min(new_len);
                for i in 0..n {
                    out.push(Block { op: "~", pieces: words(la[old_index + i], lb[new_index + i]) });
                }
                out.extend(la[old_index + n..old_index + old_len].iter().map(|t| Block { op: "-", pieces: vec![Piece { op: "-", text: t.to_string() }] }));
                out.extend(lb[new_index + n..new_index + new_len].iter().map(|t| Block { op: "+", pieces: vec![Piece { op: "+", text: t.to_string() }] }));
            }
        }
    }
    out
}
