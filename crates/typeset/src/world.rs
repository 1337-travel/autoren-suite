//! Geschlossene Typst-Welt: kein Netz, keine Dateien außerhalb der übergebenen Daten.
use anyhow::{bail, Result};
use std::collections::HashMap;
use std::sync::OnceLock;
use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;

include!(concat!(env!("OUT_DIR"), "/fonts.rs"));

struct Fonts {
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
}
fn fonts() -> &'static Fonts {
    static F: OnceLock<Fonts> = OnceLock::new();
    F.get_or_init(|| {
        let fonts: Vec<Font> = FONT_DATA.iter().flat_map(|d| Font::iter(Bytes::new(*d))).collect();
        Fonts { book: LazyHash::new(FontBook::from_fonts(&fonts)), fonts }
    })
}
pub fn families() -> Vec<String> {
    let mut v: Vec<String> = fonts().fonts.iter().map(|f| f.info().family.to_string()).collect();
    v.sort();
    v.dedup();
    v
}
/// Schriftdateien einer Familie (für EPUB und Vorschau).
pub fn font_files(family: &str) -> Vec<(String, bool, Vec<u8>)> {
    let mut v = vec![];
    for f in &fonts().fonts {
        if f.info().family.eq_ignore_ascii_case(family) {
            let i = f.info();
            v.push((format!("{}", i.variant.weight.to_number()), i.variant.style != typst::text::FontStyle::Normal, f.data().to_vec()));
        }
    }
    v
}

pub struct W {
    lib: LazyHash<Library>,
    main: Source,
    files: HashMap<FileId, Bytes>,
    /// Mitgelieferte und eigene Schriften, wenn das Buch eigene hat
    own: Option<Fonts>,
}
/// Schriftfamilie, Stärke, kursiv und ob der Hersteller das Einbetten erlaubt.
pub fn font_info(d: &[u8]) -> Option<(String, String, bool, bool)> {
    let f = Font::new(Bytes::new(d.to_vec()), 0)?;
    let i = f.info();
    Some((i.family.to_string(), i.variant.weight.to_number().to_string(), i.variant.style != typst::text::FontStyle::Normal, may_embed(d)))
}
/// fsType in der OS/2-Tabelle: Bit 1 allein heißt „nicht einbetten“.
fn may_embed(d: &[u8]) -> bool {
    let u16_at = |i: usize| d.get(i..i + 2).map(|x| u16::from_be_bytes([x[0], x[1]]) as usize);
    let n = u16_at(4).unwrap_or(0);
    for k in 0..n {
        let r = 12 + k * 16;
        if d.get(r..r + 4) == Some(b"OS/2") {
            let o = d.get(r + 8..r + 12).map(|x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]) as usize).unwrap_or(0);
            return u16_at(o + 8).is_none_or(|t| t & 0xf != 2);
        }
    }
    true
}
fn fid(p: &str) -> Result<FileId> {
    Ok(FileId::new(RootedPath::new(VirtualRoot::Project, VirtualPath::new(p).map_err(|e| anyhow::anyhow!("{e:?}"))?)))
}
impl W {
    pub fn new(main: String, files: Vec<(String, Vec<u8>)>) -> Result<W> {
        W::with_fonts(main, files, &[])
    }
    pub fn with_fonts(main: String, files: Vec<(String, Vec<u8>)>, own: &[(String, String, bool, Vec<u8>)]) -> Result<W> {
        let mut m = HashMap::new();
        for (n, d) in files {
            m.insert(fid(&n)?, Bytes::new(d));
        }
        Ok(W { lib: LazyHash::new(Library::default()), main: Source::new(fid("main.typ")?, main), files: m, own: (!own.is_empty()).then(|| {
            // Eigene zuerst: Bei gleichem Namen gilt die Datei des Autors
            let mut v: Vec<Font> = own.iter().flat_map(|f| Font::iter(Bytes::new(f.3.clone()))).collect();
            v.extend(fonts().fonts.iter().cloned());
            Fonts { book: LazyHash::new(FontBook::from_fonts(&v)), fonts: v }
        }) })
    }
    pub fn set_main(&mut self, s: String) {
        self.main.replace(&s);
    }
    pub fn compile(&self) -> Result<PagedDocument> {
        let r = typst::compile::<PagedDocument>(self);
        match r.output {
            Ok(d) => Ok(d),
            Err(e) => {
                let mut s = String::new();
                for d in e.iter().take(4) {
                    let at = self.range(d.span).map(|r| {
                        let t = self.main.text();
                        let a = (0..=r.start).rev().take(80).find(|i| t.is_char_boundary(*i) && r.start - i >= 60).unwrap_or(0);
                        let b = (r.end..=t.len()).find(|i| t.is_char_boundary(*i)).unwrap_or(t.len());
                        t[a..b.min(t.len())].chars().take(200).collect::<String>()
                    });
                    s.push_str(&format!("{} [{}] ", d.message, at.unwrap_or_default()));
                }
                bail!("Satz fehlgeschlagen: {s}")
            }
        }
    }
}
impl World for W {
    fn library(&self) -> &LazyHash<Library> {
        &self.lib
    }
    fn book(&self) -> &LazyHash<FontBook> {
        &self.own.as_ref().unwrap_or(fonts()).book
    }
    fn main(&self) -> FileId {
        self.main.id()
    }
    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main.id() {
            Ok(self.main.clone())
        } else {
            Err(FileError::AccessDenied)
        }
    }
    fn file(&self, id: FileId) -> FileResult<Bytes> {
        self.files.get(&id).cloned().ok_or(FileError::AccessDenied)
    }
    fn font(&self, i: usize) -> Option<Font> {
        self.own.as_ref().unwrap_or(fonts()).fonts.get(i).cloned()
    }
    fn today(&self, _: Option<Duration>) -> Option<Datetime> {
        let n = chrono::Local::now();
        use chrono::Datelike;
        Datetime::from_ymd(n.year(), n.month() as u8, n.day() as u8)
    }
}
use typst::WorldExt;
