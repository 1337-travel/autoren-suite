//! Zusammengestelltes Buch: gemeinsame Grundlage aller Exporte.
use crate::doc::Node;
use crate::project::Project;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Unit {
    pub id: String,
    /// part, chapter, scene, front, back
    pub kind: String,
    pub title: String,
    pub synopsis: String,
    pub depth: usize,
    /// Laufende Nummer bei Teilen und Kapiteln (0 = ohne Nummer)
    pub number: usize,
    pub node: Node,
    pub meta: Map<String, Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Book {
    pub title: String,
    pub subtitle: String,
    pub author: String,
    pub lang: String,
    pub isbn: String,
    pub publisher: String,
    pub copyright: String,
    pub description: String,
    pub contact: String,
    pub units: Vec<Unit>,
    pub comments: BTreeMap<String, Value>,
    pub sources: BTreeMap<String, Value>,
    /// Zitierstil: mitgelieferter Name oder eigene CSL-Datei
    pub cite_style: String,
    pub csl: Option<String>,
    /// Eigene Schriften des Projekts: Familie, Stärke, kursiv, Datei
    #[serde(skip)]
    pub fonts: Vec<(String, String, bool, Vec<u8>)>,
    #[serde(skip)]
    pub media: BTreeMap<String, (String, Vec<u8>)>,
}

impl Book {
    /// Erst nach der Auswahl von Ausgabe und Band prüfen.
    pub fn require_images(&self) -> Result<()> {
        for unit in &self.units {
            let mut missing = false;
            unit.node.walk(&mut |n| {
                if n.kind == "image" && !self.media.contains_key(n.attr("src")) {
                    missing = true;
                }
            });
            if missing {
                anyhow::bail!("Ein Bild fehlt in „{}“. Bitte füge es vor der Ausgabe erneut ein.", unit.title);
            }
        }
        Ok(())
    }

    /// `resolve_changes`: vorgeschlagene Änderungen für die Ausgabe wie „abgelehnt“ behandeln (Originaltext),
    /// damit nichts Unbestätigtes gedruckt wird.
    pub fn compile(p: &mut Project, only: Option<&[String]>, resolve_changes: bool) -> Result<Book> {
        let s = p.collection_get("settings", "project");
        let g = |k: &str| s.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let mut b = Book {
            title: g("title"),
            subtitle: g("subtitle"),
            author: g("author"),
            lang: if g("lang").is_empty() { "de".into() } else { g("lang") },
            isbn: g("isbn"),
            publisher: g("publisher"),
            copyright: g("copyright"),
            description: g("description"),
            contact: g("contact"),
            ..Default::default()
        };
        let list = p.manuscript(true)?;
        // Ausgewählte Knoten samt allem darunter
        let mut take_depth: Option<usize> = None;
        let (mut parts, mut chapters) = (0, 0);
        for (depth, m) in list {
            let id = m["id"].as_str().unwrap_or("").to_string();
            let kind = m.get("kind").and_then(|k| k.as_str()).unwrap_or("scene").to_string();
            let numbered = m.get("numbered") != Some(&Value::Bool(false));
            let mut number = 0;
            if kind == "part" && numbered {
                parts += 1;
                number = parts;
            }
            if kind == "chapter" && numbered {
                chapters += 1;
                number = chapters;
            }
            if let Some(o) = only {
                if take_depth.is_some_and(|d| depth <= d) {
                    take_depth = None;
                }
                if take_depth.is_none() {
                    if o.contains(&id) {
                        take_depth = Some(depth);
                    } else {
                        continue;
                    }
                }
            }
            let mut node = p.scene_node(&id)?;
            if resolve_changes && crate::revise::has_changes(&node) {
                node = crate::revise::resolve(&node, false, None);
            }
            let kind = match kind.as_str() {
                "part" | "chapter" | "front" | "back" => kind,
                "folder" => "chapter".into(),
                _ => "scene".into(),
            };
            node.walk(&mut |n| {
                if n.kind == "image" {
                    let sha = n.attr("src").to_string();
                    if !b.media.contains_key(&sha) {
                        if let Ok((_, mime, d)) = p.media_get(&sha) {
                            b.media.insert(sha, (mime, d));
                        }
                    }
                }
            });
            b.units.push(Unit {
                title: m.get("title").and_then(|t| t.as_str()).unwrap_or("").into(),
                synopsis: m.get("synopsis").and_then(|t| t.as_str()).unwrap_or("").into(),
                id,
                kind,
                depth,
                number,
                node,
                meta: m,
            });
        }
        for (c, t) in [("comments", &mut b.comments), ("sources", &mut b.sources)] {
            if let Some(o) = p.collection(c).as_object() {
                t.extend(o.iter().map(|(k, v)| (k.clone(), v.clone())));
            }
        }
        Ok(b)
    }
    /// Nur behalten, was in diese Ausgabe gehört: „druck“ oder „ebook“ (Angabe `only` am Kapitel oder an der Szene).
    pub fn keep(&mut self, what: &str) {
        let mut cut: Option<usize> = None;
        self.units.retain(|u| {
            if cut.is_some_and(|d| u.depth > d) {
                return false;
            }
            cut = None;
            let other = u.meta.get("only").and_then(|v| v.as_str()).is_some_and(|o| !o.is_empty() && o != what);
            if other {
                cut = Some(u.depth);
            }
            !other
        });
    }
    /// Only drop empty planning placeholders. Keep images, notes, breaks and other non-text nodes.
    pub fn omit_blank_scenes(&mut self) {
        self.units.retain(|u| {
            u.kind != "scene" || u.node.content.iter().any(|p| {
                p.kind != "paragraph" || p.content.iter().any(|n| {
                    n.kind != "text" || !n.text.as_deref().unwrap_or("").trim().is_empty()
                })
            })
        });
    }
    pub fn words(&self) -> usize {
        self.units.iter().map(|u| crate::doc::count(&u.node.plain()).words).sum()
    }
    pub fn plain(&self) -> String {
        self.units.iter().map(|u| u.node.plain()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n")
    }
}
