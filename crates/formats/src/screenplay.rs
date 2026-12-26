//! Fountain and Final Draft (FDX) read and write.
use anyhow::{bail, Result};
use serde_json::json;
use suite_core::markdown::parse_inline;
use suite_core::{Mark, Node};
use suite_docx::xml::{esc, parse, El};

fn sp(kind: &str, c: Vec<Node>) -> Node {
    Node::new("screenplay").with("kind", kind).children(c)
}
#[derive(Default, Debug)]
pub struct Script {
    pub title: Vec<(String, String)>,
    pub blocks: Vec<Node>,
}
fn is_heading(l: &str) -> bool {
    let u = l.to_uppercase();
    ["INT.", "INT ", "EXT.", "EXT ", "EST.", "EST ", "INT./EXT.", "INT/EXT", "I/E", "INNEN", "AUSSEN", "INNEN/AUSSEN"].iter().any(|p| u.starts_with(p))
}
fn is_caps(l: &str) -> bool {
    let b = l.split('(').next().unwrap_or(l);
    b.chars().any(|c| c.is_alphabetic()) && !b.chars().any(|c| c.is_lowercase())
}
fn strip_boneyard(s: &str) -> String {
    let mut o = String::new();
    let mut r = s;
    while let Some(a) = r.find("/*") {
        o.push_str(&r[..a]);
        match r[a..].find("*/") {
            Some(b) => r = &r[a + b + 2..],
            None => return o,
        }
    }
    o + r
}
fn scene_no(l: &str) -> (String, Option<String>) {
    let t = l.trim_end();
    if t.ends_with('#') {
        if let Some(a) = t[..t.len() - 1].rfind('#') {
            return (t[..a].trim_end().into(), Some(t[a + 1..t.len() - 1].into()));
        }
    }
    (t.into(), None)
}

pub fn read_fountain(src: &str) -> Script {
    let src = strip_boneyard(&src.replace("\r\n", "\n").replace('\t', "    "));
    let l: Vec<&str> = src.lines().collect();
    let mut s = Script::default();
    let mut i = 0;
    // Title
    if l.first().is_some_and(|x| x.contains(':') && !is_heading(x) && !x.trim_end().to_uppercase().ends_with("TO:")) {
        while i < l.len() && !l[i].trim().is_empty() {
            if let (Some((k, v)), false) = (l[i].split_once(':'), l[i].starts_with(' ')) {
                s.title.push((k.trim().into(), v.trim().into()));
            } else if let Some(x) = s.title.last_mut() {
                if !x.1.is_empty() {
                    x.1.push('\n');
                }
                x.1.push_str(l[i].trim());
            }
            i += 1;
        }
    }
    let notes = |t: &str| -> Vec<Node> {
        let mut v = vec![];
        let mut r = t;
        while let Some(a) = r.find("[[") {
            v.extend(parse_inline(&r[..a]));
            let e = r[a..].find("]]").map(|e| a + e).unwrap_or(r.len());
            v.push(Node::new("footnote").with("text", r[a + 2..e].trim()).with("kind", "note"));
            r = if e + 2 <= r.len() { &r[e + 2..] } else { "" };
        }
        v.extend(parse_inline(r));
        v
    };
    let mut blank = true;
    while i < l.len() {
        let raw = l[i];
        let t = raw.trim();
        if t.is_empty() {
            blank = true;
            i += 1;
            continue;
        }
        let next_blank = l.get(i + 1).is_none_or(|x| x.trim().is_empty());
        if t.starts_with("===") {
            s.blocks.push(Node::new("page_break"));
        } else if let Some(x) = t.strip_prefix('=') {
            s.blocks.push(Node::para(x.trim()).with("fountain", "synopsis"));
        } else if t.starts_with('#') {
            let n = t.chars().take_while(|c| *c == '#').count();
            s.blocks.push(Node::new("heading").with("level", n.min(6) as i64).children(parse_inline(t[n..].trim())));
        } else if t.starts_with('.') && !t.starts_with("..") {
            let (h, n) = scene_no(&t[1..]);
            let mut b = sp("scene", notes(&h)).with("forced", true);
            if let Some(n) = n {
                b.attrs.insert("number".into(), json!(n));
            }
            s.blocks.push(b);
        } else if blank && is_heading(t) {
            let (h, n) = scene_no(t);
            let mut b = sp("scene", notes(&h));
            if let Some(n) = n {
                b.attrs.insert("number".into(), json!(n));
            }
            s.blocks.push(b);
        } else if t.starts_with('>') && t.ends_with('<') {
            s.blocks.push(sp("action", notes(t[1..t.len() - 1].trim())).with("align", "center"));
        } else if let Some(x) = t.strip_prefix('>') {
            s.blocks.push(sp("transition", notes(x.trim())).with("forced", true));
        } else if blank && next_blank && is_caps(t) && t.ends_with("TO:") {
            s.blocks.push(sp("transition", notes(t)));
        } else if let Some(x) = t.strip_prefix('~') {
            s.blocks.push(sp("dialogue", notes(x.trim())).with("lyric", true));
        } else if blank && !next_blank && (t.starts_with('@') || is_caps(t) && !t.starts_with('!')) {
            let dual = t.ends_with('^');
            let c = t.trim_start_matches('@').trim_end_matches('^').trim();
            let mut b = sp("character", notes(c));
            if t.starts_with('@') {
                b.attrs.insert("forced".into(), json!(true));
            }
            if dual {
                b.attrs.insert("dual".into(), json!(true));
            }
            s.blocks.push(b);
            i += 1;
            let mut d: Vec<Node> = vec![];
            while i < l.len() && (!l[i].trim().is_empty() || l[i].len() >= 2) {
                let x = l[i].trim();
                if x.starts_with('(') && x.ends_with(')') {
                    if !d.is_empty() {
                        s.blocks.push(sp("dialogue", std::mem::take(&mut d)));
                    }
                    s.blocks.push(sp("paren", notes(x)));
                } else {
                    if !d.is_empty() {
                        d.push(Node::new("hard_break"));
                    }
                    d.extend(notes(x));
                }
                i += 1;
            }
            if !d.is_empty() {
                s.blocks.push(sp("dialogue", d));
            }
            blank = true;
            continue;
        } else {
            let mut d = vec![];
            while i < l.len() && !l[i].trim().is_empty() {
                if !d.is_empty() {
                    d.push(Node::new("hard_break"));
                }
                d.extend(notes(l[i].trim_end().strip_prefix('!').unwrap_or(l[i].trim_end())));
                i += 1;
            }
            s.blocks.push(sp("action", d));
            continue;
        }
        blank = false;
        i += 1;
    }
    let mut d = Node::doc(s.blocks);
    d.normalize();
    s.blocks = d.content;
    s
}

fn inl(n: &[Node]) -> String {
    let mut o = String::new();
    for c in n {
        match c.kind.as_str() {
            "text" if !c.has_mark("del") => {
                let mut t: String = c.text.as_deref().unwrap_or("").replace('*', "\\*").replace('_', "\\_");
                for m in c.marks.iter().rev() {
                    t = match m.kind.as_str() {
                        "strong" => format!("**{t}**"),
                        "em" => format!("*{t}*"),
                        "underline" => format!("_{t}_"),
                        _ => t,
                    };
                }
                o.push_str(&t);
            }
            "hard_break" => o.push('\n'),
            "footnote" => o.push_str(&format!("[[{}]]", c.attr("text"))),
            _ => {}
        }
    }
    o
}
pub fn write_fountain(title: &[(String, String)], blocks: &[Node]) -> String {
    let mut o = String::new();
    for (k, v) in title.iter().filter(|x| !x.1.is_empty()) {
        if v.contains('\n') {
            o.push_str(&format!("{k}:\n{}\n", v.lines().map(|l| format!("    {l}")).collect::<Vec<_>>().join("\n")));
        } else {
            o.push_str(&format!("{k}: {v}\n"));
        }
    }
    if !o.is_empty() {
        o.push('\n');
    }
    for (i, b) in blocks.iter().enumerate() {
        let t = inl(&b.content);
        let next = blocks.get(i + 1).map(|n| n.attr("kind")).unwrap_or("");
        match (b.kind.as_str(), b.attr("kind")) {
            ("page_break", _) => o.push_str("===\n\n"),
            ("heading", _) => o.push_str(&format!("{} {t}\n\n", "#".repeat(b.attr_i("level", 1) as usize))),
            ("screenplay", "scene") => {
                let f = if is_heading(&t) { "" } else { "." };
                let n = if b.attr("number").is_empty() { String::new() } else { format!(" #{}#", b.attr("number")) };
                o.push_str(&format!("{f}{}{n}\n\n", t.to_uppercase()));
            }
            ("screenplay", "character") => {
                let u = if b.attr_b("forced") { format!("@{t}") } else { t.to_uppercase() };
                o.push_str(&format!("{u}{}\n", if b.attr_b("dual") { " ^" } else { "" }));
            }
            ("screenplay", "paren") => {
                let p = if t.starts_with('(') { t } else { format!("({t})") };
                o.push_str(&format!("{p}\n"));
            }
            ("screenplay", "dialogue") => {
                let t = if b.attr_b("lyric") { format!("~{t}") } else { t.replace("\n\n", "\n  \n") };
                o.push_str(&format!("{t}\n{}", if matches!(next, "paren" | "dialogue") { "" } else { "\n" }));
            }
            ("screenplay", "transition") => {
                let u = t.to_uppercase();
                o.push_str(&format!("{}{u}\n\n", if u.ends_with("TO:") && is_caps(&u) { "" } else { "> " }));
            }
            ("paragraph", _) if b.attr("fountain") == "synopsis" => o.push_str(&format!("= {t}\n\n")),
            _ if b.attr("align") == "center" => o.push_str(&format!("> {t} <\n\n")),
            _ if b.is_textblock() => {
                let bang = t.lines().next().is_some_and(|l| is_caps(l) || is_heading(l) || l.starts_with(['.', '>', '@', '=', '#', '~']));
                o.push_str(&format!("{}{t}\n\n", if bang { "!" } else { "" }));
            }
            ("scene_break", _) => o.push_str("> * * * <\n\n"),
            _ => o.push_str(&format!("{}\n\n", b.plain())),
        }
    }
    o.trim_end().to_string() + "\n"
}

const FDX: [(&str, &str); 6] = [("scene", "Scene Heading"), ("action", "Action"), ("character", "Character"), ("dialogue", "Dialogue"), ("paren", "Parenthetical"), ("transition", "Transition")];
pub fn read_fdx(src: &str) -> Result<Script> {
    let x = parse(src.trim_start_matches('\u{FEFF}'))?;
    if x.name != "FinalDraft" {
        bail!("Das ist keine Final-Draft-Datei.");
    }
    let mut s = Script::default();
    fn runs(p: &El) -> Vec<Node> {
        let mut v = vec![];
        for t in p.els().filter(|t| t.name == "Text") {
            let mut n = Node::text(&t.text());
            for st in t.attr("Style").unwrap_or("").split('+') {
                match st {
                    "Bold" => n.marks.push(Mark::new("strong")),
                    "Italic" => n.marks.push(Mark::new("em")),
                    "Underline" => n.marks.push(Mark::new("underline")),
                    "Strikeout" => n.marks.push(Mark::new("strike")),
                    _ => {}
                }
            }
            if let Some(r) = t.attr("RevisionID").and_then(|r| r.parse::<i64>().ok()).filter(|r| *r > 0) {
                n.marks.push(Mark::new("revision").with("level", ((r - 1) % 5) + 1));
            }
            v.push(n);
        }
        v
    }
    fn go(e: &El, dual: bool, s: &mut Script) {
        let mut chars = 0;
        for p in e.els().filter(|p| p.name == "Paragraph") {
            if let Some(d) = p.find("DualDialogue") {
                go(d, true, s);
                continue;
            }
            let ty = p.attr("Type").unwrap_or("Action");
            let k = FDX.iter().find(|x| x.1 == ty).map(|x| x.0).unwrap_or(if ty == "Shot" { "scene" } else { "action" });
            let mut n = sp(k, runs(p));
            if ty == "Shot" || ty == "General" || ty == "Cast List" || ty == "Lyrics" {
                n.attrs.insert("fdx".into(), json!(ty));
            }
            if let Some(x) = p.attr("Number") {
                n.attrs.insert("number".into(), json!(x));
            }
            if p.attr("Alignment") == Some("Center") {
                n.attrs.insert("align".into(), json!("center"));
            }
            if p.attr("StartsNewPage") == Some("Yes") {
                s.blocks.push(Node::new("page_break"));
            }
            if let Some(sum) = p.deep("Summary") {
                n.attrs.insert("synopsis".into(), json!(sum.text().trim()));
            }
            if k == "character" && dual {
                chars += 1;
                if chars == 2 {
                    n.attrs.insert("dual".into(), json!(true));
                }
            }
            s.blocks.push(n);
        }
    }
    if let Some(c) = x.find("Content") {
        go(c, false, &mut s);
    }
    if let Some(c) = x.path(&["TitlePage", "Content"]) {
        let t: Vec<String> = c.els().map(|p| p.text().trim().to_string()).filter(|t| !t.is_empty()).collect();
        if let Some(f) = t.first() {
            s.title.push(("Title".into(), f.clone()));
        }
        if t.len() > 1 {
            s.title.push(("Author".into(), t.last().unwrap().clone()));
        }
    }
    let mut d = Node::doc(s.blocks);
    d.normalize();
    s.blocks = d.content;
    Ok(s)
}
pub fn write_fdx(title: &str, author: &str, blocks: &[Node]) -> String {
    let mut o = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\" ?>\n<FinalDraft DocumentType=\"Script\" Template=\"No\" Version=\"5\">\n<Content>\n");
    let runs = |b: &Node| {
        let mut s = String::new();
        for n in &b.content {
            let t = match n.kind.as_str() {
                "text" if !n.has_mark("del") => n.text.clone().unwrap_or_default(),
                "hard_break" => "\n".into(),
                _ => continue,
            };
            let st: Vec<&str> = [("strong", "Bold"), ("em", "Italic"), ("underline", "Underline"), ("strike", "Strikeout")].iter().filter(|m| n.has_mark(m.0)).map(|m| m.1).collect();
            let rev = n.get_mark("revision").and_then(|m| m.attrs.get("level")).and_then(|l| l.as_i64());
            s.push_str(&format!("<Text{}{}>{}</Text>", if st.is_empty() { String::new() } else { format!(" Style=\"{}\"", st.join("+")) }, rev.map(|r| format!(" RevisionID=\"{r}\"")).unwrap_or_default(), esc(&t)));
        }
        s
    };
    let para = |b: &Node| {
        let ty = if !b.attr("fdx").is_empty() { b.attr("fdx") } else { FDX.iter().find(|x| x.0 == b.attr("kind")).map(|x| x.1).unwrap_or("Action") };
        let mut a = String::new();
        if !b.attr("number").is_empty() {
            a.push_str(&format!(" Number=\"{}\"", esc(b.attr("number"))));
        }
        if b.attr("align") == "center" {
            a.push_str(" Alignment=\"Center\"");
        }
        let sum = if b.attr("synopsis").is_empty() { String::new() } else { format!("<SceneProperties><Summary><Paragraph><Text>{}</Text></Paragraph></Summary></SceneProperties>", esc(b.attr("synopsis"))) };
        format!("<Paragraph Type=\"{}\"{a}>{sum}{}</Paragraph>\n", esc(ty), runs(b))
    };
    let mut i = 0;
    while i < blocks.len() {
        // Dual dialogue starts with speaker A followed by speaker B marked dual.
        if blocks[i].attr("kind") == "character" {
            let end = |s: usize| (s + 1..blocks.len()).find(|k| !matches!(blocks[*k].attr("kind"), "dialogue" | "paren")).unwrap_or(blocks.len());
            let e = end(i);
            if blocks.get(e).is_some_and(|b| b.attr("kind") == "character" && b.attr_b("dual")) {
                let e2 = end(e);
                o.push_str("<Paragraph><DualDialogue>\n");
                blocks[i..e2].iter().for_each(|b| o.push_str(&para(b)));
                o.push_str("</DualDialogue></Paragraph>\n");
                i = e2;
                continue;
            }
        }
        if blocks[i].is_textblock() {
            o.push_str(&para(&blocks[i]));
        }
        i += 1;
    }
    o.push_str(&format!("</Content>\n<TitlePage><Content><Paragraph Alignment=\"Center\"><Text>{}</Text></Paragraph><Paragraph Alignment=\"Center\"><Text>{}</Text></Paragraph></Content></TitlePage>\n</FinalDraft>\n", esc(title), esc(author)));
    o
}
