//! Dokumentmodell: dieselbe Struktur wie ProseMirror-JSON.
//! Alle Exporte, Importe und Analysen arbeiten auf diesem Modell.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use unicode_segmentation::UnicodeSegmentation;

pub type Attrs = Map<String, Value>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Mark {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub attrs: Attrs,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Node {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub attrs: Attrs,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub content: Vec<Node>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<Mark>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

impl Mark {
    pub fn new(kind: &str) -> Self {
        Mark { kind: kind.into(), attrs: Attrs::new() }
    }
    pub fn with(mut self, k: &str, v: impl Into<Value>) -> Self {
        self.attrs.insert(k.into(), v.into());
        self
    }
    pub fn attr(&self, k: &str) -> &str {
        self.attrs.get(k).and_then(|v| v.as_str()).unwrap_or("")
    }
}

impl Node {
    pub fn new(kind: &str) -> Self {
        Node { kind: kind.into(), ..Default::default() }
    }
    pub fn text(t: &str) -> Self {
        Node { kind: "text".into(), text: Some(t.into()), ..Default::default() }
    }
    pub fn para(t: &str) -> Self {
        let mut p = Node::new("paragraph");
        if !t.is_empty() {
            p.content.push(Node::text(t));
        }
        p
    }
    pub fn doc(content: Vec<Node>) -> Self {
        Node { kind: "doc".into(), content, ..Default::default() }
    }
    pub fn with(mut self, k: &str, v: impl Into<Value>) -> Self {
        self.attrs.insert(k.into(), v.into());
        self
    }
    pub fn mark(mut self, m: Mark) -> Self {
        self.marks.push(m);
        self
    }
    pub fn children(mut self, c: Vec<Node>) -> Self {
        self.content = c;
        self
    }
    pub fn attr(&self, k: &str) -> &str {
        self.attrs.get(k).and_then(|v| v.as_str()).unwrap_or("")
    }
    pub fn attr_i(&self, k: &str, d: i64) -> i64 {
        self.attrs
            .get(k)
            .and_then(|v| v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)).or_else(|| v.as_str()?.parse().ok()))
            .unwrap_or(d)
    }
    pub fn attr_b(&self, k: &str) -> bool {
        match self.attrs.get(k) {
            Some(Value::Bool(b)) => *b,
            Some(Value::String(s)) => s == "true",
            _ => false,
        }
    }
    pub fn has_mark(&self, k: &str) -> bool {
        self.marks.iter().any(|m| m.kind == k)
    }
    pub fn get_mark(&self, k: &str) -> Option<&Mark> {
        self.marks.iter().find(|m| m.kind == k)
    }
    /// Block, dessen Inhalt Inline-Knoten sind.
    pub fn is_textblock(&self) -> bool {
        matches!(self.kind.as_str(), "paragraph" | "heading" | "code_block" | "screenplay" | "verse" | "message")
    }
    /// Sichtbarer Text ohne vorgeschlagene Löschungen, Blöcke mit \n getrennt.
    pub fn plain(&self) -> String {
        let mut s = String::new();
        self.collect(&mut s, false);
        while s.ends_with('\n') {
            s.pop();
        }
        s
    }
    /// Text einschließlich vorgeschlagener Löschungen.
    pub fn plain_all(&self) -> String {
        let mut s = String::new();
        self.collect(&mut s, true);
        while s.ends_with('\n') {
            s.pop();
        }
        s
    }
    /// Text mit gleichen Stellen wie `plain_all`, aber vorgeschlagene Löschungen sind geschwärzt: Sie zählen
    /// nicht als Wörter und lösen keine Hinweise aus.
    pub fn plain_masked(&self) -> String {
        let mut n = self.clone();
        n.walk_mut(&mut |x| if x.kind == "text" && x.has_mark("del") {
            let l = x.text.as_deref().unwrap_or("").encode_utf16().count();
            x.text = Some("\u{2060}".repeat(l));
        });
        n.plain_all()
    }
    fn collect(&self, out: &mut String, with_deleted: bool) {
        match self.kind.as_str() {
            "text" => {
                if with_deleted || !self.has_mark("del") {
                    out.push_str(self.text.as_deref().unwrap_or(""));
                }
            }
            "hard_break" => out.push('\n'),
            "scene_break" => out.push_str("* * *\n"),
            _ => {
                for c in &self.content {
                    c.collect(out, with_deleted);
                }
                if self.is_textblock() {
                    out.push('\n');
                }
            }
        }
    }
    pub fn walk<'a>(&'a self, f: &mut dyn FnMut(&'a Node)) {
        f(self);
        for c in &self.content {
            c.walk(f);
        }
    }
    pub fn walk_mut(&mut self, f: &mut dyn FnMut(&mut Node)) {
        f(self);
        for c in &mut self.content {
            c.walk_mut(f);
        }
    }
    /// Alle Textblöcke in Lesereihenfolge.
    pub fn textblocks(&self) -> Vec<&Node> {
        let mut v = Vec::new();
        fn go<'a>(n: &'a Node, v: &mut Vec<&'a Node>) {
            if n.is_textblock() {
                v.push(n);
            } else {
                for c in &n.content {
                    go(c, v);
                }
            }
        }
        go(self, &mut v);
        v
    }
    /// Benachbarte Textknoten mit gleichen Auszeichnungen zusammenfassen.
    pub fn normalize(&mut self) {
        for c in &mut self.content {
            c.normalize();
        }
        let old = std::mem::take(&mut self.content);
        for c in old {
            if c.kind == "text" {
                if c.text.as_deref().unwrap_or("").is_empty() {
                    continue;
                }
                if let Some(l) = self.content.last_mut() {
                    if l.kind == "text" && l.marks == c.marks {
                        l.text.as_mut().unwrap().push_str(c.text.as_deref().unwrap());
                        continue;
                    }
                }
            }
            self.content.push(c);
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub struct Stats {
    pub words: usize,
    pub chars: usize,
    pub chars_no_space: usize,
}

pub fn count(text: &str) -> Stats {
    Stats {
        words: text.unicode_words().count(),
        chars: text.chars().filter(|c| *c != '\n').count(),
        chars_no_space: text.chars().filter(|c| !c.is_whitespace()).count(),
    }
}
