//! Weitere Bücher, Bitte um eine Bewertung und Newsletter als eigene Seite im Buch.
//! Im E-Book je Händler mit den passenden Links, im Druck ohne Links.
use crate::App;
use anyhow::Result;
use serde_json::{json, Value};
use suite_core::book::{Book, Unit};
use suite_core::{Mark, Node};

const SHOPS: [(&str, &str); 4] = [("kindle", "Amazon"), ("tolino", "tolino"), ("apple", "Apple Books"), ("kobo", "Kobo")];

/// Adresse für einen Händler. Bei Amazon genügt die zehnstellige Nummer (ASIN).
pub fn link(links: &Value, store: &str, lang: &str) -> Option<(String, bool)> {
    let get = |k: &str| links[k].as_str().map(str::trim).filter(|s| !s.is_empty());
    let own = get(store).map(|s| {
        if store == "kindle" && s.len() == 10 && s.chars().all(|c| c.is_ascii_alphanumeric()) {
            format!("https://www.amazon.{}/dp/{}", if lang.starts_with("de") { "de" } else { "com" }, s.to_uppercase())
        } else {
            s.to_string()
        }
    });
    let (u, own) = match own {
        Some(u) => (u, true),
        None => (get("generisch")?.to_string(), false),
    };
    let u = if u.contains("://") { u } else { format!("https://{u}") };
    (u.starts_with("https://") || u.starts_with("http://")).then_some((u, own))
}
fn bare(u: &str) -> &str {
    u.trim_start_matches("https://").trim_start_matches("http://").trim_start_matches("www.").trim_end_matches('/')
}
fn linked(t: &str, href: &str) -> Node {
    let mut m = Mark::new("link");
    m.attrs.insert("href".into(), json!(href));
    Node::text(t).mark(m)
}
fn p(v: Vec<Node>) -> Node {
    Node::new("paragraph").children(v)
}

impl App {
    /// `store`: Händler der E-Book-Fassung, `None` für den Druck.
    pub(crate) fn more_books(&self, b: &mut Book, store: Option<&str>) -> Result<()> {
        let s = self.with(|p| Ok(p.collection_get("settings", "mehr")))?;
        let place = s["place"].as_str().unwrap_or("aus");
        if place == "aus" {
            return Ok(());
        }
        let de = b.lang.starts_with("de");
        let w = |d: &str, e: &str| if de { d.to_string() } else { e.to_string() };
        let books: Vec<&Value> = s["books"].as_array().into_iter().flatten().filter(|x| x["title"].as_str().is_some_and(|t| !t.trim().is_empty())).collect();
        let g = |x: &Value, k: &str| x[k].as_str().unwrap_or("").trim().to_string();
        let shop = |k: &str| SHOPS.iter().find(|x| x.0 == k).map(|x| x.1);
        let mut covers = vec![];
        let series = |x: &Value| {
            let (r, n) = (g(x, "series"), g(x, "nr"));
            match (r.is_empty(), n.is_empty()) {
                (true, _) => String::new(),
                (_, true) => r,
                _ => format!("{r}, {} {n}", w("Band", "Book")),
            }
        };
        let unit = |id: &str, kind: &str, title: String, v: Vec<Node>| Unit { id: id.into(), kind: kind.into(), title, synopsis: String::new(), depth: 0, number: 0, node: Node::doc(v), meta: Default::default() };
        let head = |x: &Value| {
            let mut v = vec![Node::text(&g(x, "title")).mark(Mark::new("strong"))];
            if !g(x, "subtitle").is_empty() {
                v.push(Node::text(&format!(". {}", g(x, "subtitle"))));
            }
            if !series(x).is_empty() {
                v.push(Node::text(&format!(" ({})", series(x))));
            }
            v
        };
        if matches!(place, "vorn" | "beide") && !books.is_empty() {
            let t = if b.author.is_empty() { w("Außerdem erschienen", "Also available") } else { format!("{} {}", w("Außerdem von", "Also by"), b.author) };
            b.units.insert(0, unit("mehr-vorn", "front", t, books.iter().map(|x| p(head(x))).collect()));
        }
        if !matches!(place, "hinten" | "beide") {
            return Ok(());
        }
        let mut v = vec![];
        if s["review"] == json!(true) {
            let ask = w(&format!("Hat dir „{}“ gefallen? Eine kurze Bewertung hilft anderen, das Buch zu finden.", b.title), &format!("Did you enjoy “{}”? A short review helps other readers find it.", b.title));
            let mut l = vec![Node::text(&ask)];
            if let Some(st) = store {
                let (own, asin) = (link(&s["own"], st, &b.lang), g(&s["own"], "kindle"));
                let review = if st == "kindle" && asin.len() == 10 && asin.chars().all(|c| c.is_ascii_alphanumeric()) {
                    Some(format!("https://www.amazon.{}/review/create-review?asin={}", if de { "de" } else { "com" }, asin.to_uppercase()))
                } else {
                    own.map(|x| x.0)
                };
                if let Some(u) = review {
                    l.push(Node::text(" "));
                    l.push(linked(&w("Jetzt bewerten", "Leave a review"), &u));
                }
            }
            v.push(p(l));
        }
        if let Some((u, _)) = link(&json!({"generisch": s["news"]}), "generisch", &b.lang) {
            let t = if g(&s, "news_text").is_empty() { w("Nachricht bekommen, wenn ein neues Buch erscheint:", "Hear about new books first:") } else { g(&s, "news_text") };
            v.push(p(vec![Node::text(&format!("{t} ")), if store.is_some() { linked(bare(&u), &u) } else { Node::text(bare(&u)) }]));
        }
        if !books.is_empty() {
            if !v.is_empty() {
                let t = if b.author.is_empty() { w("Weitere Bücher", "More books") } else { format!("{} {}", w("Weitere Bücher von", "More books by"), b.author) };
                v.push(Node::new("heading").with("level", 2).children(vec![Node::text(&t)]));
            }
            for x in &books {
                let sha = g(x, "cover");
                if !sha.is_empty() {
                    covers.push(sha.clone());
                    v.push(Node::new("image").with("src", sha).with("alt", format!("{}: {}", w("Titelbild", "Cover"), g(x, "title"))).with("width", 26));
                }
                v.push(p(head(x)));
                for t in g(x, "blurb").split('\n').filter(|t| !t.trim().is_empty()) {
                    v.push(p(vec![Node::text(t.trim())]));
                }
                match store {
                    Some(st) => {
                        if let Some((u, own)) = link(&x["links"], st, &b.lang) {
                            let t = match shop(st).filter(|_| own) {
                                Some(n) => w(&format!("Bei {n} ansehen"), &format!("View on {n}")),
                                None => w("Zum Buch", "Go to book"),
                            };
                            v.push(p(vec![linked(&t, &u)]));
                        }
                    }
                    None => {
                        let l = [g(x, "isbn"), x["links"]["generisch"].as_str().map(bare).unwrap_or("").to_string()];
                        let l: Vec<String> = [("ISBN ", &l[0]), ("", &l[1])].iter().filter(|x| !x.1.is_empty()).map(|x| format!("{}{}", x.0, x.1)).collect();
                        if !l.is_empty() {
                            v.push(p(vec![Node::text(&l.join(", "))]));
                        }
                    }
                }
            }
        }
        for c in covers {
            if !b.media.contains_key(&c) {
                if let Ok((_, m, d)) = self.with(|p| p.media_get(&c)) {
                    b.media.insert(c, (m, d));
                }
            }
        }
        if !v.is_empty() {
            let only_books = v.first().is_some_and(|n| n.kind == "image" || !books.is_empty() && s["review"] != json!(true) && g(&s, "news").is_empty());
            let t = if !g(&s, "heading").is_empty() { g(&s, "heading") } else if only_books && !b.author.is_empty() { format!("{} {}", w("Weitere Bücher von", "More books by"), b.author) } else { w("Zum Schluss", "Before you go") };
            b.units.push(unit("mehr-hinten", "back", t, v));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adressen() {
        let l = json!({"kindle": "b0abcd1234", "generisch": "books2read.com/fluss", "kobo": "javascript://x"});
        assert_eq!(link(&l, "kindle", "de"), Some(("https://www.amazon.de/dp/B0ABCD1234".into(), true)));
        assert_eq!(link(&l, "apple", "de"), Some(("https://books2read.com/fluss".into(), false)));
        assert_eq!(link(&l, "kobo", "de"), None);
        assert_eq!(link(&json!({}), "kindle", "en"), None);
    }
}
