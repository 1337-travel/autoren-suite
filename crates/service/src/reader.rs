//! Datei für Testleser: eine einzelne HTML-Seite, ohne Server. Rückmeldungen kommen als kleine Datei zurück.
use crate::{import::root, write_file, App, A};
use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::Path;
use suite_core::book::Book;
use suite_core::{Mark, Node};

fn e(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
fn h(s: &str) -> String {
    hex::encode(&Sha256::digest(s.trim().as_bytes())[..6])
}
struct R {
    out: String,
    scene: String,
    block: usize,
    notes: Vec<String>,
}
impl R {
    fn inline(&mut self, v: &[Node]) -> String {
        let mut o = String::new();
        for n in v {
            match n.kind.as_str() {
                "text" => {
                    let mut t = e(n.text.as_deref().unwrap_or(""));
                    for m in n.marks.iter().rev() {
                        let g = match m.kind.as_str() { "strong" => "strong", "em" => "em", "underline" => "u", "strike" => "s", "sup" => "sup", "sub" => "sub", "code" => "code", "smallcaps" => { t = format!("<span class=\"kap\">{t}</span>"); continue; } _ => continue };
                        t = format!("<{g}>{t}</{g}>");
                    }
                    o.push_str(&t);
                }
                "hard_break" => o.push_str("<br>"),
                "footnote" => {
                    self.notes.push(n.attr("text").into());
                    o.push_str(&format!("<sup title=\"{}\">{}</sup>", e(n.attr("text")), self.notes.len()));
                }
                _ => {}
            }
        }
        o
    }
    fn blocks(&mut self, v: &[Node]) {
        for n in v {
            if n.is_textblock() {
                let i = self.block;
                self.block += 1;
                let t = n.plain();
                if t.trim().is_empty() {
                    continue;
                }
                let c = self.inline(&n.content);
                let (tag, cls) = match n.kind.as_str() { "heading" => ("h3", String::new()), "verse" => ("p", "vers".into()), "message" => ("p", format!("nachricht {}", if n.attr("side") == "r" { "r" } else { "l" })), "code_block" => ("pre", String::new()), "screenplay" => ("p", format!("sp-{}", n.attr("kind"))), _ => ("p", String::new()) };
                self.out.push_str(&format!("<{tag} class=\"b {cls}\" data-s=\"{}\" data-b=\"{i}\" data-h=\"{}\"{}>{c}</{tag}>\n", self.scene, h(&t), if n.attr("align").is_empty() { String::new() } else { format!(" style=\"text-align:{}\"", e(n.attr("align"))) }));
                continue;
            }
            match n.kind.as_str() {
                "scene_break" => self.out.push_str("<p class=\"tr\">* * *</p>\n"),
                "image" | "page_break" => {}
                k => {
                    let t = match k { "blockquote" => "blockquote", "bullet_list" => "ul", "ordered_list" => "ol", "list_item" => "li", "table" => "table", "table_row" => "tr", "table_cell" => "td", "table_header" => "th", _ => "div" };
                    self.out.push_str(&format!("<{t}>"));
                    self.blocks(&n.content);
                    self.out.push_str(&format!("</{t}>\n"));
                }
            }
        }
    }
}
/// AES-256-GCM, weil Browser genau das ohne Zusatz können. `was` trennt Buch und Antwort.
fn lock(k: &[u8; 32], was: &str, b: &[u8]) -> Result<Vec<u8>> {
    use aes_gcm::{aead::{Aead, Payload}, Aes256Gcm, KeyInit, Nonce};
    let n: [u8; 12] = crate::sync::rnd()?;
    let c = Aes256Gcm::new(k.into()).encrypt(Nonce::from_slice(&n), Payload { msg: b, aad: was.as_bytes() }).map_err(|_| anyhow!("Verschlüsselung fehlgeschlagen"))?;
    Ok([n.to_vec(), c].concat())
}
fn open(k: &[u8; 32], was: &str, b: &[u8]) -> Result<Vec<u8>> {
    use aes_gcm::{aead::{Aead, Payload}, Aes256Gcm, KeyInit, Nonce};
    if b.len() < 28 {
        bail!("Datei unvollständig");
    }
    Aes256Gcm::new(k.into()).decrypt(Nonce::from_slice(&b[..12]), Payload { msg: &b[12..], aad: was.as_bytes() }).map_err(|_| anyhow!("Passwort falsch oder Datei beschädigt"))
}
fn key_of(v: &Value) -> Result<[u8; 32]> {
    hex::decode(v["schluessel"].as_str().unwrap_or("")).ok().and_then(|k| k.try_into().ok()).ok_or_else(|| anyhow!("Schlüssel beschädigt"))
}
fn portal_of(v: &Value) -> Result<crate::remote::Portal> {
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    crate::remote::Portal::new(&s("server"), s("id"), s("zugang"))
}
const PAGE: &str = include_str!("testleser.html");

/// n-ter Textblock als veränderliche Referenz
fn nth<'a>(n: &'a mut Node, k: &mut usize, want: &dyn Fn(usize, &Node) -> bool) -> Option<&'a mut Node> {
    if n.is_textblock() {
        let i = *k;
        *k += 1;
        return if want(i, n) { Some(n) } else { None };
    }
    for c in &mut n.content {
        if let Some(x) = nth(c, k, want) {
            return Some(x);
        }
    }
    None
}

impl App {
    pub(crate) fn reader(&self, cmd: &str, a: &A) -> Result<Value> {
        match cmd {
            "export" => {
                let (page, words) = self.reader_page(a, false)?;
                write_file(Path::new(a.s("path")?), page.as_bytes())?;
                Ok(json!({"path": a.s("path")?, "size": page.len(), "words": words}))
            }
            // Leseprobe verschlüsselt auf den eigenen Server legen
            "publish" => {
                let (page, words) = self.reader_page(a, true)?;
                let r = crate::remote::portal_create(a.s("server")?, a.so("invite").unwrap_or(""))?;
                let k: [u8; 32] = crate::sync::rnd()?;
                r.put(&lock(&k, "buch", page.as_bytes())?)?;
                let pid = self.with(|p| Ok(p.meta("project_id").unwrap_or_default()))?;
                let v = json!({"id": r.id, "server": r.base, "zugang": r.key, "schluessel": hex::encode(k), "datum": chrono::Local::now().timestamp_millis(), "woerter": words, "name": a.so("name").unwrap_or(""), "gelesen": []});
                let mut all = self.prefs()["portale"][&pid].as_array().cloned().unwrap_or_default();
                all.push(v);
                self.set_portals(&pid, all)?;
                self.reader("portals", a)
            }
            "portals" => {
                let pid = self.with(|p| Ok(p.meta("project_id").unwrap_or_default()))?;
                Ok(json!(self.prefs()["portale"][&pid].as_array().into_iter().flatten().map(|v| json!({"id": v["id"], "name": v["name"], "datum": v["datum"], "woerter": v["woerter"], "antworten": v["anzahl"].as_u64().unwrap_or(0), "link": format!("{}/l/{}#{}", v["server"].as_str().unwrap_or(""), v["id"].as_str().unwrap_or(""), v["schluessel"].as_str().unwrap_or(""))})).collect::<Vec<_>>()))
            }
            // Neue Rückmeldungen aller Leseproben holen
            "fetch" => {
                let pid = self.with(|p| Ok(p.meta("project_id").unwrap_or_default()))?;
                let mut all = self.prefs()["portale"][&pid].as_array().cloned().unwrap_or_default();
                let mut out = vec![];
                for v in &mut all {
                    let r = portal_of(v)?;
                    let k = key_of(v)?;
                    for n in r.answers()? {
                        if v["gelesen"].as_array().is_some_and(|g| g.contains(&json!(n))) {
                            continue;
                        }
                        // Den Link kennt jeder Leser: Unlesbares wird übersprungen, nicht gemeldet
                        if let Some(x) = open(&k, "antwort", &r.answer(&n)?).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) {
                            if let Ok(y) = self.reader_take(&x) {
                                out.push(y);
                                v["anzahl"] = json!(v["anzahl"].as_u64().unwrap_or(0) + 1);
                            }
                        }
                        if let Some(g) = v["gelesen"].as_array_mut() {
                            g.push(json!(n));
                        }
                    }
                }
                self.set_portals(&pid, all)?;
                Ok(json!(out))
            }
            "unpublish" => {
                let pid = self.with(|p| Ok(p.meta("project_id").unwrap_or_default()))?;
                let mut all = self.prefs()["portale"][&pid].as_array().cloned().unwrap_or_default();
                let id = a.s("id")?;
                if let Some(v) = all.iter().find(|v| v["id"] == json!(id)) {
                    portal_of(v)?.delete()?;
                }
                all.retain(|v| v["id"] != json!(id));
                self.set_portals(&pid, all)?;
                self.reader("portals", a)
            }
            "import" => {
                let d = std::fs::read(a.s("path")?).context("Datei kann nicht gelesen werden")?;
                if d.len() > 20_000_000 {
                    bail!("Die Datei ist zu groß für eine Rückmeldung.");
                }
                self.reader_take(&serde_json::from_slice(&d).context("Das ist keine Rückmeldung von Testlesern.")?)
            }
            _ => bail!("Unbekannter Befehl: reader.{cmd}"),
        }
    }
    fn set_portals(&self, pid: &str, l: Vec<Value>) -> Result<()> {
        let mut o = self.prefs()["portale"].clone();
        if !o.is_object() {
            o = json!({});
        }
        o[pid] = json!(l);
        self.set_prefs(&json!({"portale": o})).map(|_| ())
    }
    fn reader_page(&self, a: &A, portal: bool) -> Result<(String, usize)> {
                let ids = a.list("ids").filter(|v| !v.is_empty());
                let (b, pid) = self.with(|p| Ok((Book::compile(p, ids.as_deref(), true)?, p.meta("project_id").unwrap_or_default())))?;
                let mut r = R { out: String::new(), scene: String::new(), block: 0, notes: vec![] };
                let mut nav = String::new();
                let mut n = 0;
                let mut after_scene = false;
                for u in &b.units {
                    if u.kind != "scene" {
                        n += 1;
                        if n > 1 {
                            r.out.push_str("</section>\n");
                        }
                        r.out.push_str(&format!("<section id=\"k{n}\"><h2>{}</h2>\n", e(&u.title)));
                        nav.push_str(&format!("<option value=\"k{n}\">{}</option>", e(&u.title)));
                    } else if after_scene && !u.node.content.is_empty() {
                        r.out.push_str("<p class=\"tr\">* * *</p>\n");
                    }
                    if n == 0 {
                        n = 1;
                        r.out.push_str("<section id=\"k1\">\n");
                    }
                    r.scene = u.id.clone();
                    r.block = 0;
                    r.blocks(&u.node.content);
                    after_scene = u.kind == "scene";
                }
                r.out.push_str("</section>\n");
                let qs: Vec<String> = a.so("questions").unwrap_or("").lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
                // `</` in eingebetteten Daten entschärfen
                let data = json!({"project": pid, "title": b.title, "author": b.author, "questions": qs, "portal": portal, "round": chrono::Local::now().format("%Y-%m-%d").to_string()}).to_string().replace("</", "<\\/");
                let page = PAGE.replace("%LANG%", &e(&b.lang)).replace("%TITEL%", &e(&b.title)).replace("%AUTOR%", &e(&b.author)).replace("%GRUSS%", &e(a.so("greeting").unwrap_or("")).replace('\n', "<br>")).replace("%HINWEIS%", if portal { "Deine Anmerkungen bleiben in diesem Browser, bis du auf „Rückmeldung senden“ klickst. Dann gehen sie verschlüsselt an die Autorin oder den Autor." } else { "Deine Anmerkungen bleiben in diesem Browser gespeichert, bis du sie am Ende als Datei zurückschickst. Es wird nichts ins Internet übertragen." }).replace("%NAV%", &nav).replace("%DATEN%", &data).replace("%TEXT%", &r.out);
                Ok((page, b.words() as usize))
    }
    fn reader_take(&self, v: &Value) -> Result<Value> {
                if v["art"] != "testleser" {
                    bail!("Das ist keine Rückmeldung von Testlesern.");
                }
                let who = v["name"].as_str().filter(|s| !s.trim().is_empty()).unwrap_or("Testleser").chars().take(80).collect::<String>();
                self.with(|p| {
                    if v["project"].as_str() != p.meta("project_id").as_deref() {
                        bail!("Diese Rückmeldung gehört zu einem anderen Projekt.");
                    }
                    let have = p.scene_ids();
                    let old = p.collection("comments");
                    let mut by: std::collections::BTreeMap<String, Vec<(usize, String, String, String, String)>> = Default::default();
                    let mut lost = vec![];
                    for c in v["comments"].as_array().into_iter().flatten().take(5000) {
                        let s = c["scene"].as_str().unwrap_or("").to_string();
                        let t = format!("{}{}", c["mood"].as_str().filter(|m| !m.is_empty()).map(|m| format!("{m} ")).unwrap_or_default(), c["text"].as_str().unwrap_or("")).trim().to_string();
                        let id = format!("tl-{}", h(&format!("{who}{s}{}{t}", c["id"])));
                        if t.is_empty() || !old[&id].is_null() {
                            continue;
                        }
                        let x = (c["block"].as_u64().unwrap_or(0) as usize, c["hash"].as_str().unwrap_or("").to_string(), id, t, c["date"].as_str().unwrap_or("").to_string());
                        if have.contains(&s) { by.entry(s).or_default().push(x) } else { lost.push(x) }
                    }
                    let mut texts = vec![];
                    let mut n = 0;
                    for (s, l) in by {
                        let mut node = p.scene_node(&s)?;
                        for x in l {
                            // Gleicher Wortlaut zuerst, sonst gleiche Stelle
                            let hash = x.1.clone();
                            let same = nth(&mut node, &mut 0, &|_, b| h(&b.plain()) == hash).is_some();
                            let bn = x.0;
                            let t = if same { nth(&mut node, &mut 0, &|_, b| h(&b.plain()) == hash) } else { nth(&mut node, &mut 0, &|i, b| i == bn && !b.content.is_empty()) };
                            let Some(b) = t else { lost.push(x); continue };
                            for c in &mut b.content {
                                if c.kind == "text" {
                                    c.marks.push(Mark::new("comment").with("id", x.2.as_str()));
                                }
                            }
                            p.collection_put("comments", &x.2, &json!({"author": who, "date": x.4, "text": x.3, "scene": s, "reader": true}), true)?;
                            n += 1;
                        }
                        texts.push((s, node));
                    }
                    p.set_scenes("Rückmeldung einlesen", texts)?;
                    // Antworten auf Fragen und Verwaistes in eine Notiz
                    let mut note = vec![];
                    for q in v["answers"].as_array().into_iter().flatten() {
                        if let (Some(f), Some(t)) = (q["question"].as_str(), q["text"].as_str().filter(|t| !t.trim().is_empty())) {
                            note.push(Node::new("heading").with("level", 3).children(vec![Node::text(f)]));
                            note.extend(t.lines().filter(|l| !l.trim().is_empty()).map(Node::para));
                        }
                    }
                    if !lost.is_empty() {
                        note.push(Node::new("heading").with("level", 3).children(vec![Node::text("Zu gelöschten Stellen")]));
                        note.extend(lost.iter().map(|x| Node::para(&x.3)));
                    }
                    let _ = root(p)?;
                    if !note.is_empty() {
                        let f = p.binder()?.as_array().and_then(|b| b.iter().find(|x| x["kind"] == "folder" && x["title"] == "Testleser" && x["trashed"].is_null()).and_then(|x| x["id"].as_str().map(String::from)));
                        let f = match f { Some(f) => f, None => p.node_create(None, None, "folder", "Testleser", &json!({}))? };
                        p.import_nodes(Some(&f), vec![(None, "note".into(), format!("Rückmeldung {who}"), json!({}), Some(Node::doc(note)))])?;
                    }
                    Ok(json!({"name": who, "comments": n, "lost": lost.len()}))
                })
    }
}
