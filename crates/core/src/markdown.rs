//! Read and write markdown (mirror, import, export).
use crate::doc::{Mark, Node};

fn esc(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        if matches!(c, '*' | '_' | '`' | '[' | ']' | '\\' | '<' | '~') {
            o.push('\\');
        }
        o.push(c);
    }
    o
}

pub fn inline(n: &[Node], notes: &mut Vec<String>) -> String {
    let mut o = String::new();
    for c in n {
        match c.kind.as_str() {
            "text" => {
                let raw = c.text.as_deref().unwrap_or("");
                let t = raw.trim();
                if t.is_empty() {
                    o.push_str(raw);
                    continue;
                }
                let lead = &raw[..raw.len() - raw.trim_start().len()];
                let tail = &raw[raw.trim_end().len()..];
                let mut s = esc(t);
                for m in c.marks.iter().rev() {
                    s = match m.kind.as_str() {
                        "strong" => format!("**{s}**"),
                        "em" => format!("*{s}*"),
                        "strike" => format!("~~{s}~~"),
                        "underline" => format!("<u>{s}</u>"),
                        "sup" => format!("<sup>{s}</sup>"),
                        "sub" => format!("<sub>{s}</sub>"),
                        "smallcaps" => format!("<sc>{s}</sc>"),
                        "code" => format!("`{t}`"),
                        "link" => format!("[{s}]({})", m.attr("href")),
                        "ins" => format!("{{++{s}++}}"),
                        "del" => format!("{{--{s}--}}"),
                        _ => s,
                    };
                }
                o.push_str(lead);
                o.push_str(&s);
                o.push_str(tail);
            }
            "hard_break" => o.push_str("  \n"),
            "footnote" => {
                notes.push(c.attr("text").to_string());
                o.push_str(&format!("[^{}]", notes.len()));
            }
            "citation" => {
                if c.attr("keys").is_empty() && !c.attr("tag").is_empty() {
                    // From Word: Placeholder until the proof of the identification is found
                    o.push_str(&format!("\u{E000}{}\u{E001}{}\u{E002}", c.attr("tag"), c.attr("text")));
                    continue;
                }
                let keys: Vec<String> = c.attr("keys").split(',').filter(|k| !k.is_empty()).map(|k| format!("@{}", k.trim())).collect();
                let loc = if c.attr("locator").is_empty() { String::new() } else { format!(", {}", c.attr("locator")) };
                let pre = if c.attr("prefix").trim().is_empty() { String::new() } else { format!("{} ", c.attr("prefix").trim()) };
                o.push_str(&format!("[{pre}{}{}]", keys.join("; "), loc));
            }
            _ => {}
        }
    }
    o
}

pub fn to_markdown(n: &Node) -> String {
    let mut notes = vec![];
    let mut o = String::new();
    blocks(&n.content, "", &mut o, &mut notes);
    for (i, t) in notes.iter().enumerate() {
        o.push_str(&format!("[^{}]: {}\n", i + 1, t.replace('\n', " ")));
    }
    o.trim_end().to_string() + "\n"
}

fn blocks(v: &[Node], pre: &str, o: &mut String, notes: &mut Vec<String>) {
    for b in v {
        match b.kind.as_str() {
            "heading" => o.push_str(&format!("{pre}{} {}\n\n", "#".repeat(b.attr_i("level", 2).clamp(1, 6) as usize), inline(&b.content, notes))),
            "scene_break" => o.push_str(&format!("{pre}***\n\n")),
            "page_break" => o.push_str(&format!("{pre}<!-- Seitenumbruch -->\n\n")),
            "code_block" => o.push_str(&format!("{pre}```\n{}\n{pre}```\n\n", b.plain())),
            "blockquote" | "callout" => {
                let mut s = String::new();
                blocks(&b.content, "", &mut s, notes);
                if b.kind == "callout" {
                    o.push_str(&format!("{pre}> **{}**\n{pre}>\n", b.attr("title")));
                }
                for l in s.trim_end().lines() {
                    o.push_str(&format!("{pre}> {l}\n"));
                }
                o.push('\n');
            }
            "bullet_list" | "ordered_list" => {
                for (i, it) in b.content.iter().enumerate() {
                    let mut s = String::new();
                    blocks(&it.content, "", &mut s, notes);
                    let bullet = if b.kind == "bullet_list" { "- ".to_string() } else { format!("{}. ", i as i64 + b.attr_i("start", 1)) };
                    for (j, l) in s.trim_end().lines().enumerate() {
                        let ind = if j == 0 { bullet.clone() } else { " ".repeat(bullet.len()) };
                        o.push_str(&format!("{pre}{}\n", format!("{ind}{l}").trim_end()));
                    }
                }
                o.push('\n');
            }
            "table" => {
                for (i, r) in b.content.iter().enumerate() {
                    let cells: Vec<String> = r.content.iter().map(|c| c.content.iter().map(|p| inline(&p.content, notes)).collect::<Vec<_>>().join(" ").replace('|', "\\|")).collect();
                    o.push_str(&format!("{pre}| {} |\n", cells.join(" | ")));
                    if i == 0 {
                        o.push_str(&format!("{pre}|{}\n", " --- |".repeat(cells.len())));
                    }
                }
                o.push('\n');
            }
            "image" => o.push_str(&format!("{pre}![{}](media/{})\n\n", b.attr("alt"), b.attr("src"))),
            _ if b.is_textblock() => {
                let mut t = inline(&b.content, notes);
                if b.kind == "message" {
                    t = format!("**{}:** {t}", match b.attr("name") { "" => if b.attr("side") == "r" { "→" } else { "←" }, n => n });
                }
                let t = if t.starts_with(['#', '>', '-', '+']) { format!("\\{t}") } else { t };
                o.push_str(&format!("{pre}{t}\n\n"));
            }
            _ => blocks(&b.content, pre, o, notes),
        }
    }
}

/// Inline citations include [@kant1781], [@kant1781; @arendt, S. 12] and [vgl. @kant1781, S. 5].
fn cite(r: &str) -> Option<(Node, usize)> {
    let b = r.strip_prefix('[')?;
    let e = b.find([']', '[', '\n'])?;
    let x = &b[..e];
    if !b[e..].starts_with(']') || b[e..].starts_with("](") {
        return None;
    }
    let a = x.find('@')?;
    let pre = &x[..a];
    if !(pre.is_empty() || pre.ends_with(char::is_whitespace)) {
        return None;
    }
    let (mut keys, mut loc) = (vec![], "");
    for p in x[a..].split(';') {
        let k = p.trim().strip_prefix('@')?;
        let end = k.find(|c: char| !(c.is_alphanumeric() || "-_:.".contains(c))).unwrap_or(k.len());
        let (k, rest) = k.split_at(end);
        if k.is_empty() || !(rest.trim().is_empty() || rest.trim_start().starts_with(',')) {
            return None;
        }
        loc = rest.trim().trim_start_matches(',').trim();
        keys.push(k);
    }
    let mut n = Node::new("citation").with("keys", keys.join(","));
    if !loc.is_empty() {
        n = n.with("locator", loc);
    }
    if !pre.trim().is_empty() {
        n = n.with("prefix", pre.trim());
    }
    Some((n, e + 2))
}
/// Simple inline award (also for footnote texts).
pub fn parse_inline(s: &str) -> Vec<Node> {
    let mut out = vec![];
    parse_run(s, &[], &mut out, &Default::default());
    let mut p = Node::new("paragraph").children(out);
    p.normalize();
    p.content
}

type Notes = std::collections::HashMap<String, String>;

fn parse_run(s: &str, marks: &[Mark], out: &mut Vec<Node>, notes: &Notes) {
    let push = |t: &str, out: &mut Vec<Node>| {
        if !t.is_empty() {
            let mut n = Node::text(t);
            n.marks = marks.to_vec();
            n.marks.sort_by_key(|x| crate::ydoc::MARK_ORDER.iter().position(|o| *o == x.kind).unwrap_or(99));
            out.push(n);
        }
    };
    let mut buf = String::new();
    let mut i = 0;
    while i < s.len() {
        let r = &s[i..];
        if let Some(x) = r.strip_prefix('\\') {
            if let Some(c) = x.chars().next() {
                if c.is_ascii_punctuation() {
                    buf.push(c);
                    i += 1 + c.len_utf8();
                    continue;
                }
            }
        }
        let mut hit = false;
        for (open, close, m) in [
            ("***", "***", "strong+em"),
            ("**", "**", "strong"),
            ("__", "__", "strong"),
            ("*", "*", "em"),
            ("_", "_", "em"),
            ("~~", "~~", "strike"),
            ("<u>", "</u>", "underline"),
            ("<sup>", "</sup>", "sup"),
            ("<sub>", "</sub>", "sub"),
            ("<sc>", "</sc>", "smallcaps"),
            ("{++", "++}", "ins"),
            ("{--", "--}", "del"),
            ("`", "`", "code"),
        ] {
            if !r.starts_with(open) {
                continue;
            }
            let body = &r[open.len()..];
            if (open == "_" || open == "__") && buf.chars().last().is_some_and(|c| c.is_alphanumeric()) {
                continue;
            }
            if body.starts_with(char::is_whitespace) {
                continue;
            }
            let mut from = 0;
            let mut end = None;
            while let Some(p) = body[from..].find(close) {
                let at = from + p;
                let esc = body[..at].ends_with('\\');
                let longer = open.len() == 1 && open != "`" && body[at..].starts_with(&close.repeat(2)) && !body[at..].starts_with(&close.repeat(3));
                if at == 0 || esc {
                    from = at + close.len();
                } else if longer {
                    // * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * *
                    from = at + 2;
                } else if body[..at].ends_with(char::is_whitespace) {
                    from = at + close.len();
                } else {
                    end = Some(at);
                    break;
                }
            }
            if let Some(e) = end {
                push(&buf, out);
                buf.clear();
                let mut ms = marks.to_vec();
                for k in m.split('+') {
                    if !ms.iter().any(|x| x.kind == k) {
                        ms.push(Mark::new(k));
                    }
                }
                if m == "code" {
                    let mut n = Node::text(&body[..e]);
                    n.marks = ms;
                    out.push(n);
                } else {
                    parse_run(&body[..e], &ms, out, notes);
                }
                i += open.len() + e + close.len();
                hit = true;
                break;
            }
        }
        if hit {
            continue;
        }
        if let Some(b) = r.strip_prefix("[^") {
            if let Some(e) = b.find(']') {
                if let Some(t) = notes.get(&b[..e]) {
                    push(&buf, out);
                    buf.clear();
                    out.push(Node::new("footnote").with("text", t.as_str()));
                    i += 2 + e + 1;
                    continue;
                }
            }
        }
        if let Some((n, l)) = cite(r) {
            push(&buf, out);
            buf.clear();
            out.push(n);
            i += l;
            continue;
        }
        if r.starts_with('[') {
            if let Some(e) = r.find("](") {
                if let Some(e2) = r[e + 2..].find(')') {
                    push(&buf, out);
                    buf.clear();
                    let mut ms = marks.to_vec();
                    ms.push(Mark::new("link").with("href", r[e + 2..e + 2 + e2].split(' ').next().unwrap_or("")));
                    parse_run(&r[1..e], &ms, out, notes);
                    i += e + 2 + e2 + 1;
                    continue;
                }
            }
        }
        if r.starts_with('\n') {
            if buf.ends_with("  ") {
                buf.truncate(buf.trim_end().len());
                push(&buf, out);
                buf.clear();
                out.push(Node::new("hard_break"));
            } else {
                buf.push(' ');
            }
            i += 1;
            continue;
        }
        let c = r.chars().next().unwrap();
        buf.push(c);
        i += c.len_utf8();
    }
    push(&buf, out);
}

pub fn from_markdown(src: &str) -> Node {
    let src = src.replace("\r\n", "\n");
    let mut notes = Notes::new();
    let mut lines: Vec<String> = vec![];
    let mut last: Option<String> = None;
    for l in src.lines() {
        if l.starts_with("[^") {
            if let Some(p) = l.find("]:") {
                last = Some(l[2..p].to_string());
                notes.insert(l[2..p].into(), l[p + 2..].trim().into());
                continue;
            }
        }
        if let (Some(k), true) = (&last, l.starts_with("    ")) {
            let e = notes.get_mut(k).unwrap();
            e.push(' ');
            e.push_str(l.trim());
            continue;
        }
        last = None;
        lines.push(l.to_string());
    }
    let refs: Vec<&str> = lines.iter().map(|s| s.as_str()).collect();
    let mut d = Node::doc(parse_blocks(&refs, &notes));
    d.normalize();
    d
}

fn list_marker(l: &str) -> Option<(usize, bool, i64)> {
    let ind = l.len() - l.trim_start().len();
    let t = l.trim_start();
    if ["- ", "* ", "+ "].iter().any(|m| t.starts_with(m)) {
        return Some((ind + 2, false, 1));
    }
    let d = t.chars().take_while(|c| c.is_ascii_digit()).count();
    if d > 0 && d < 10 && (t[d..].starts_with(". ") || t[d..].starts_with(") ")) {
        return Some((ind + d + 2, true, t[..d].parse().unwrap_or(1)));
    }
    None
}

fn parse_blocks(l: &[&str], notes: &Notes) -> Vec<Node> {
    let mut out = vec![];
    let mut i = 0;
    let inl = |s: &str| {
        let mut v = vec![];
        parse_run(s, &[], &mut v, notes);
        v
    };
    while i < l.len() {
        let t = l[i].trim();
        if t.is_empty() || t.starts_with("<!--") && t.ends_with("-->") {
            if t.contains("Seitenumbruch") {
                out.push(Node::new("page_break"));
            }
            i += 1;
            continue;
        }
        let compact: String = t.chars().filter(|c| !c.is_whitespace()).collect();
        if compact.len() >= 3 && (compact.chars().all(|c| c == '*') || compact.chars().all(|c| c == '-') || compact.chars().all(|c| c == '_')) || compact == "#" {
            out.push(Node::new("scene_break"));
            i += 1;
            continue;
        }
        let h = t.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&h) && t[h..].starts_with(' ') {
            out.push(Node::new("heading").with("level", h as i64).children(inl(t[h..].trim().trim_end_matches('#').trim_end())));
            i += 1;
            continue;
        }
        if t.starts_with("```") {
            let mut b = vec![];
            i += 1;
            while i < l.len() && !l[i].trim().starts_with("```") {
                b.push(l[i]);
                i += 1;
            }
            i += 1;
            out.push(Node::new("code_block").children(vec![Node::text(&b.join("\n"))]));
            continue;
        }
        if t.starts_with('>') {
            let mut b = vec![];
            while i < l.len() && l[i].trim_start().starts_with('>') {
                let x = &l[i].trim_start()[1..];
                b.push(x.strip_prefix(' ').unwrap_or(x));
                i += 1;
            }
            out.push(Node::new("blockquote").children(parse_blocks(&b, notes)));
            continue;
        }
        if t.starts_with('|') && i + 1 < l.len() && l[i + 1].contains("---") {
            let mut rows = vec![];
            let mut k = 0;
            while i < l.len() && l[i].trim().starts_with('|') {
                if k != 1 {
                    let r = l[i].trim().trim_matches('|').replace("\\|", "\u{1}");
                    rows.push(Node::new("table_row").children(
                        r.split('|')
                            .map(|c| Node::new(if k == 0 { "table_header" } else { "table_cell" }).children(vec![Node::new("paragraph").children(inl(&c.trim().replace('\u{1}', "|")))]))
                            .collect(),
                    ));
                }
                k += 1;
                i += 1;
            }
            out.push(Node::new("table").children(rows));
            continue;
        }
        if t.starts_with("![") {
            if let (Some(a), true) = (t.find("]("), t.ends_with(')')) {
                out.push(Node::new("image").with("alt", &t[2..a]).with("src", t[a + 2..t.len() - 1].trim_start_matches("media/")));
                i += 1;
                continue;
            }
        }
        if let Some((_, ord, start)) = list_marker(l[i]) {
            let mut items = vec![];
            while i < l.len() {
                let Some((w, o, _)) = list_marker(l[i]) else { break };
                if o != ord {
                    break;
                }
                let base = l[i].len() - l[i].trim_start().len();
                let mut b: Vec<String> = vec![l[i][w.min(l[i].len())..].to_string()];
                i += 1;
                while i < l.len() {
                    let ind = l[i].len() - l[i].trim_start().len();
                    if l[i].trim().is_empty() {
                        if i + 1 < l.len() && !l[i + 1].trim().is_empty() && l[i + 1].len() - l[i + 1].trim_start().len() >= w {
                            b.push(String::new());
                            i += 1;
                            continue;
                        }
                        break;
                    }
                    if ind >= w || (ind > base && list_marker(l[i]).is_some()) {
                        b.push(l[i].get(w.min(ind)..).unwrap_or(l[i].trim_start()).to_string());
                    } else if list_marker(l[i]).is_none() && !l[i].trim_start().starts_with(['#', '>']) {
                        b.push(l[i].trim().to_string());
                    } else {
                        break;
                    }
                    i += 1;
                }
                let r: Vec<&str> = b.iter().map(|s| s.as_str()).collect();
                let mut c = parse_blocks(&r, notes);
                if c.is_empty() {
                    c.push(Node::para(""));
                }
                items.push(Node::new("list_item").children(c));
                while i < l.len() && l[i].trim().is_empty() && i + 1 < l.len() && list_marker(l[i + 1]).is_some_and(|m| m.1 == ord) {
                    i += 1;
                }
            }
            let mut n = Node::new(if ord { "ordered_list" } else { "bullet_list" }).children(items);
            if ord && start != 1 {
                n.attrs.insert("start".into(), start.into());
            }
            out.push(n);
            continue;
        }
        let mut b = String::new();
        while i < l.len() && !l[i].trim().is_empty() {
            let x = l[i].trim_start();
            if !b.is_empty() && (x.starts_with('#') || x.starts_with("```") || x.starts_with('>')) {
                break;
            }
            if !b.is_empty() {
                b.push('\n');
            }
            b.push_str(x);
            i += 1;
        }
        out.push(Node::new("paragraph").children(inl(b.trim_end())));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn belege_im_text() {
        for t in ["[@kant1781]", "[vgl. @kant1781, S. 5]", "[@a; @b-c, S. 12]"] {
            let n = parse_inline(&format!("Siehe {t}."));
            assert_eq!((n.len(), n[1].kind.as_str()), (3, "citation"), "{t} {n:?}");
            assert_eq!(inline(&n, &mut vec![]), format!("Siehe {t}."));
        }
        for t in ["[ben@example.org]", "[Text](mailto:a@b.de)", "[@]", "[nur Text]"] {
            assert!(parse_inline(t).iter().all(|n| n.kind != "citation"), "{t}");
        }
    }
    #[test]
    fn rund() {
        let src = "# Titel\n\nEin *kursiver* und **fetter *beides*** Text[^1] mit \\*Stern\\*.\n\n***\n\n> Zitat\n> weiter\n\n- eins\n- zwei\n\n1. a\n2. b\n\n| A | B |\n| --- | --- |\n| 1 | 2 |\n\n[^1]: Eine *Notiz*\n";
        let d = from_markdown(src);
        let kinds: Vec<&str> = d.content.iter().map(|n| n.kind.as_str()).collect();
        assert_eq!(kinds, ["heading", "paragraph", "scene_break", "blockquote", "bullet_list", "ordered_list", "table"]);
        let again = from_markdown(&to_markdown(&d));
        assert_eq!(again, d, "{}", to_markdown(&d));
    }
}
