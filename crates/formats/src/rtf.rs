//! RTF lesen, so weit Scrivener und Textverarbeitungen es für Prosa brauchen.
use suite_core::{Mark, Node};

const CP1252: [char; 32] = ['€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ'];
const MAC: &str = "ÄÅÇÉÑÖÜáàâäãåçéèêëíìîïñóòôöõúùûü†°¢£§•¶ß®©™´¨≠ÆØ∞±≤≥¥µ∂∑∏π∫ªºΩæø¿¡¬√ƒ≈∆«»…\u{A0}ÀÃÕŒœ–—“”‘’÷◊ÿŸ⁄€‹›ﬁﬂ‡·‚„‰ÂÊÁËÈÍÎÏÌÓÔ\u{F8FF}ÒÚÛÙıˆ˜¯˘˙˚¸˝˛ˇ";

#[derive(Clone, Default)]
struct S {
    b: bool,
    i: bool,
    u: bool,
    st: bool,
    sup: i8,
    sc: bool,
    skip: bool,
    uc: usize,
    note: bool,
    inst: bool,
    link: String,
}
pub fn read(src: &[u8]) -> Node {
    let mut st = vec![S { uc: 1, ..Default::default() }];
    let mut out: Vec<Node> = vec![];
    let mut cur: Vec<Node> = vec![];
    let mut align = "";
    let mut note: Vec<Node> = vec![];
    let mut inst = String::new();
    let mut mac = false;
    let mut skipn = 0usize;
    let mut pend: Vec<u16> = vec![];
    let mut i = 0;
    let mut star = false;
    let n = src.len();
    fn text(t: &str, st: &[S], cur: &mut Vec<Node>, note: &mut Vec<Node>, inst: &mut String) {
        let s = st.last().unwrap();
        if s.inst {
            inst.push_str(t);
            return;
        }
        if s.skip || t.is_empty() {
            return;
        }
        let mut m = vec![];
        if !s.link.is_empty() {
            m.push(Mark::new("link").with("href", s.link.as_str()));
        }
        for (c, k) in [(s.b, "strong"), (s.i, "em"), (s.u, "underline"), (s.st, "strike"), (s.sup > 0, "sup"), (s.sup < 0, "sub"), (s.sc, "smallcaps")] {
            if c {
                m.push(Mark::new(k));
            }
        }
        let v = if s.note { note } else { cur };
        match v.last_mut() {
            Some(l) if l.kind == "text" && l.marks == m => l.text.as_mut().unwrap().push_str(t),
            _ => {
                let mut x = Node::text(t);
                x.marks = m;
                v.push(x);
            }
        }
    }
    macro_rules! flush_u {
        () => {
            if !pend.is_empty() {
                let t = String::from_utf16_lossy(&pend);
                pend.clear();
                text(&t, &st, &mut cur, &mut note, &mut inst);
            }
        };
    }
    while i < n {
        let c = src[i];
        match c {
            b'{' => {
                flush_u!();
                let s = st.last().unwrap().clone();
                if st.len() > 2000 {
                    break;
                }
                st.push(s);
                star = false;
                i += 1;
            }
            b'}' => {
                flush_u!();
                let s = st.pop().unwrap_or_default();
                if st.is_empty() {
                    break;
                }
                if s.note && !st.last().unwrap().note {
                    let mut x = vec![];
                    let mut d = Node::new("paragraph").children(std::mem::take(&mut note));
                    d.normalize();
                    let t = suite_core::markdown::inline(&d.content, &mut x).trim().to_string();
                    cur.push(Node::new("footnote").with("text", t));
                }
                if s.inst && !st.last().unwrap().inst {
                    let t = inst.trim().to_string();
                    inst.clear();
                    if let Some(h) = t.strip_prefix("HYPERLINK") {
                        st.last_mut().unwrap().link = h.trim().trim_matches('"').to_string();
                    }
                }
                i += 1;
            }
            b'\\' => {
                i += 1;
                if i >= n {
                    break;
                }
                let d = src[i];
                if d.is_ascii_alphabetic() {
                    let a = i;
                    while i < n && src[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                    let w = std::str::from_utf8(&src[a..i]).unwrap_or("");
                    let neg = i < n && src[i] == b'-';
                    let p0 = i + neg as usize;
                    let mut p = p0;
                    while p < n && src[p].is_ascii_digit() {
                        p += 1;
                    }
                    let arg: Option<i64> = if p > p0 { std::str::from_utf8(&src[p0..p]).unwrap().parse::<i64>().ok().map(|x| if neg { -x } else { x }) } else { None };
                    if p > p0 {
                        i = p;
                    }
                    if i < n && src[i] == b' ' {
                        i += 1;
                    }
                    if w != "u" {
                        flush_u!();
                    }
                    let on = arg != Some(0);
                    let was_star = std::mem::take(&mut star);
                    let top = st.last_mut().unwrap();
                    match w {
                        "par" | "sect" if !top.skip && !top.inst => {
                            if top.note {
                                note.push(Node::text(" "));
                            } else {
                                let mut q = Node::new("paragraph").children(std::mem::take(&mut cur));
                                if !align.is_empty() {
                                    q.attrs.insert("align".into(), align.into());
                                }
                                out.push(q);
                            }
                        }
                        "pard" => align = "",
                        "plain" => {
                            let (k, u, no, l) = (top.skip, top.uc, top.note, top.link.clone());
                            *top = S { skip: k, uc: u, note: no, link: l, ..Default::default() };
                        }
                        "b" => top.b = on,
                        "i" => top.i = on,
                        "ul" | "uld" | "ulw" => top.u = on,
                        "ulnone" => top.u = false,
                        "strike" | "striked" => top.st = on,
                        "super" => top.sup = on as i8,
                        "sub" => top.sup = -(on as i8),
                        "nosupersub" => top.sup = 0,
                        "scaps" => top.sc = on,
                        "qc" => align = "center",
                        "qr" => align = "right",
                        "ql" => align = "",
                        "qj" => align = "",
                        "line" => {
                            if !top.skip {
                                cur.push(Node::new("hard_break"));
                            }
                        }
                        "page" => {
                            if !top.skip {
                                if !cur.is_empty() {
                                    out.push(Node::new("paragraph").children(std::mem::take(&mut cur)));
                                }
                                out.push(Node::new("page_break"));
                            }
                        }
                        "tab" => text("\t", &st, &mut cur, &mut note, &mut inst),
                        "emdash" => text("—", &st, &mut cur, &mut note, &mut inst),
                        "endash" => text("–", &st, &mut cur, &mut note, &mut inst),
                        "lquote" => text("‘", &st, &mut cur, &mut note, &mut inst),
                        "rquote" => text("’", &st, &mut cur, &mut note, &mut inst),
                        "ldblquote" => text("“", &st, &mut cur, &mut note, &mut inst),
                        "rdblquote" => text("”", &st, &mut cur, &mut note, &mut inst),
                        "bullet" => text("•", &st, &mut cur, &mut note, &mut inst),
                        "mac" => mac = true,
                        "uc" => top.uc = arg.unwrap_or(1).max(0) as usize,
                        "u" => {
                            let v = arg.unwrap_or(63);
                            pend.push(if v < 0 { (v + 65536) as u16 } else { v as u16 });
                            skipn = top.uc;
                            // Ersatzzeichen überspringen
                            while skipn > 0 && i < n {
                                if src[i] == b'\\' && i + 3 < n && src[i + 1] == b'\'' {
                                    i += 4;
                                } else if src[i] == b'\\' || src[i] == b'{' || src[i] == b'}' {
                                    break;
                                } else {
                                    i += 1;
                                }
                                skipn -= 1;
                            }
                        }
                        "footnote" => top.note = true,
                        "fldinst" => top.inst = true,
                        "fldrslt" => {
                            top.skip = false;
                        }
                        "field" => {}
                        "bin" => i = (i + arg.unwrap_or(0).max(0) as usize).min(n),
                        "fonttbl" | "colortbl" | "stylesheet" | "info" | "pict" | "header" | "footer" | "headerl" | "headerr" | "headerf" | "footerl" | "footerr" | "footerf" | "listtext" | "pntext" | "ftnsep" | "ftnsepc" | "annotation" | "atnid" | "atnauthor" | "object" => top.skip = true,
                        _ if was_star => top.skip = true,
                        _ => {}
                    }
                } else {
                    match d {
                        b'\'' if i + 2 < n => {
                            flush_u!();
                            let h = std::str::from_utf8(&src[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()).unwrap_or(b'?');
                            let ch = match h {
                                0x80..=0xff if mac => MAC.chars().nth(h as usize - 0x80).unwrap_or('?'),
                                0x80..=0x9f => CP1252[h as usize - 0x80],
                                h => h as char,
                            };
                            text(&ch.to_string(), &st, &mut cur, &mut note, &mut inst);
                            i += 3;
                        }
                        b'*' => {
                            star = true;
                            i += 1;
                        }
                        b'\\' | b'{' | b'}' => {
                            flush_u!();
                            text(&(d as char).to_string(), &st, &mut cur, &mut note, &mut inst);
                            i += 1;
                        }
                        b'~' => {
                            flush_u!();
                            text("\u{A0}", &st, &mut cur, &mut note, &mut inst);
                            i += 1;
                        }
                        b'_' => {
                            text("\u{2011}", &st, &mut cur, &mut note, &mut inst);
                            i += 1;
                        }
                        b'\n' | b'\r' => {
                            // Maskierter Zeilenumbruch ist ein Absatz (so schreibt es macOS)
                            flush_u!();
                            if !st.last().unwrap().skip {
                                let mut q = Node::new("paragraph").children(std::mem::take(&mut cur));
                                if !align.is_empty() {
                                    q.attrs.insert("align".into(), align.into());
                                }
                                out.push(q);
                            }
                            i += 1;
                        }
                        _ => i += 1,
                    }
                }
            }
            b'\r' | b'\n' => i += 1,
            _ => {
                flush_u!();
                let a = i;
                while i < n && !matches!(src[i], b'\\' | b'{' | b'}' | b'\r' | b'\n') {
                    i += 1;
                }
                let t = String::from_utf8_lossy(&src[a..i]).into_owned();
                text(&t, &st, &mut cur, &mut note, &mut inst);
            }
        }
    }
    let _ = skipn;
    if !cur.is_empty() {
        out.push(Node::new("paragraph").children(cur));
    }
    while out.last().is_some_and(|p| p.kind == "paragraph" && p.content.is_empty()) {
        out.pop();
    }
    for p in &mut out {
        let t: String = p.plain().chars().filter(|c| !c.is_whitespace()).collect();
        if matches!(t.as_str(), "***" | "#" | "*" | "⁂") {
            *p = Node::new("scene_break");
        }
    }
    let mut d = Node::doc(out);
    d.normalize();
    d
}
