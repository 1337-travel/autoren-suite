//! Kleiner XML-Baum. Keine externen Entitäten, keine DTD, begrenzte Tiefe und Größe.
use anyhow::{anyhow, bail, Result};
use quick_xml::events::Event;
use std::io::Read;

#[derive(Debug, Clone, Default)]
pub struct El {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub kids: Vec<X>,
}
#[derive(Debug, Clone)]
pub enum X {
    E(El),
    T(String),
}
impl El {
    pub fn attr(&self, k: &str) -> Option<&str> {
        self.attrs.iter().find(|(n, _)| n == k || n.rsplit(':').next() == Some(k)).map(|(_, v)| v.as_str())
    }
    pub fn els(&self) -> impl Iterator<Item = &El> {
        self.kids.iter().filter_map(|k| if let X::E(e) = k { Some(e) } else { None })
    }
    pub fn find(&self, n: &str) -> Option<&El> {
        self.els().find(|e| e.name == n)
    }
    pub fn path(&self, p: &[&str]) -> Option<&El> {
        let mut c = self;
        for n in p {
            c = c.find(n)?;
        }
        Some(c)
    }
    pub fn text(&self) -> String {
        let mut s = String::new();
        for k in &self.kids {
            match k {
                X::T(t) => s.push_str(t),
                X::E(e) => s.push_str(&e.text()),
            }
        }
        s
    }
    pub fn deep<'a>(&'a self, n: &str) -> Option<&'a El> {
        for e in self.els() {
            if e.name == n {
                return Some(e);
            }
            if let Some(x) = e.deep(n) {
                return Some(x);
            }
        }
        None
    }
}

/// Text kommt in Stücken (vor und nach „&amp;“): zu einem Stück zusammenfügen.
fn add(e: &mut El, t: &str) {
    if let Some(X::T(x)) = e.kids.last_mut() {
        x.push_str(t);
    } else {
        e.kids.push(X::T(t.into()));
    }
}
pub fn parse(s: &str) -> Result<El> {
    let mut r = quick_xml::Reader::from_str(s);
    r.config_mut().trim_text(false);
    let mut stack = vec![El::default()];
    let mk = |e: &quick_xml::events::BytesStart| -> Result<El> {
        let mut el = El { name: e.name().as_ref().to_string(), ..Default::default() };
        for a in e.attributes().with_checks(false) {
            let a = a.map_err(|e| anyhow!("XML: {e}"))?;
            el.attrs.push((a.key.as_ref().to_string(), a.normalized_value(quick_xml::XmlVersion::Implicit1_0).map_err(|e| anyhow!("XML: {e}"))?.into_owned()));
        }
        Ok(el)
    };
    loop {
        match r.read_event().map_err(|e| anyhow!("XML an Stelle {}: {e}", r.buffer_position()))? {
            Event::Start(e) => {
                if stack.len() > 400 {
                    bail!("XML ist zu tief verschachtelt.");
                }
                stack.push(mk(&e)?);
            }
            Event::Empty(e) => {
                let el = mk(&e)?;
                stack.last_mut().unwrap().kids.push(X::E(el));
            }
            Event::End(_) => {
                let el = stack.pop().unwrap();
                stack.last_mut().ok_or_else(|| anyhow!("XML: Ende ohne Anfang"))?.kids.push(X::E(el));
            }
            Event::Text(t) => {
                add(stack.last_mut().unwrap(), &t.xml10_content());
            }
            Event::GeneralRef(t) => {
                let c = match t.resolve_char_ref().map_err(|e| anyhow!("XML: {e}"))? {
                    Some(c) => c,
                    None => match &*t {
                        "amp" => '&',
                        "lt" => '<',
                        "gt" => '>',
                        "quot" => '"',
                        "apos" => '\'',
                        x => bail!("XML: unbekannte Entität {x}"),
                    },
                };
                add(stack.last_mut().unwrap(), c.encode_utf8(&mut [0; 4]));
            }
            Event::CData(t) => add(stack.last_mut().unwrap(), &t.xml10_content()),
            Event::DocType(_) => bail!("XML mit DOCTYPE wird aus Sicherheitsgründen nicht gelesen."),
            Event::Eof => break,
            _ => {}
        }
    }
    if stack.len() != 1 {
        bail!("XML ist unvollständig.");
    }
    let root = stack.pop().unwrap();
    root.kids.into_iter().find_map(|k| if let X::E(e) = k { Some(e) } else { None }).ok_or_else(|| anyhow!("XML ist leer."))
}

pub fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\t' | '\n' | '\r' => o.push(c),
            c if (c as u32) < 0x20 || c == '\u{FFFE}' || c == '\u{FFFF}' => {}
            c => o.push(c),
        }
    }
    o
}

pub struct Package {
    z: zip::ZipArchive<std::io::Cursor<Vec<u8>>>,
}
const MAX_PART: u64 = 200 << 20;
impl Package {
    pub fn open(b: &[u8]) -> Result<Package> {
        let z = zip::ZipArchive::new(std::io::Cursor::new(b.to_vec())).map_err(|_| anyhow!("Die Datei ist kein gültiges Dokument (ZIP)."))?;
        if z.len() > 20_000 {
            bail!("Das Dokument enthält zu viele Teile.");
        }
        Ok(Package { z })
    }
    pub fn bytes(&mut self, n: &str) -> Option<Vec<u8>> {
        let f = self.z.by_name(n.trim_start_matches('/')).ok()?;
        if f.size() > MAX_PART {
            return None;
        }
        let mut v = vec![];
        f.take(MAX_PART).read_to_end(&mut v).ok()?;
        Some(v)
    }
    pub fn xml(&mut self, n: &str) -> Result<Option<El>> {
        let Some(b) = self.bytes(n) else { return Ok(None) };
        let s = if b.starts_with(&[0xFF, 0xFE]) {
            String::from_utf16_lossy(&b[2..].chunks(2).map(|c| u16::from_le_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect::<Vec<_>>())
        } else {
            String::from_utf8_lossy(&b).into_owned()
        };
        Ok(Some(parse(s.trim_start_matches('\u{FEFF}'))?))
    }
    pub fn names(&self) -> Vec<String> {
        self.z.file_names().filter_map(|n| n.ok().map(|n| n.into_owned())).collect()
    }
}
