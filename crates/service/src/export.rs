use crate::{write_file, App, A};
use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;
use suite_core::book::Book;
use suite_core::markdown::to_markdown;
use suite_core::Node;
use suite_typeset::layout::{self, Layout};
use suite_typeset::{bands, cover, pdf};

/// Zitierstil des Buchs: Auswahl unter „Ausgabe“, sonst die Vorgabe der Vorlage. „datei“ steht für die eigene CSL-Datei.
fn style_of(p: &suite_core::Project, l: Option<&Layout>) -> Result<(String, Option<String>)> {
    let set = p.collection_get("settings", "layout");
    let name = match l {
        Some(l) => l.cite_style.clone(),
        None => match set["cite_style"].as_str().filter(|s| !s.is_empty()) {
            Some(s) => s.to_string(),
            None => {
                let t = set["template"].as_str().unwrap_or("klassik");
                layout::templates().into_iter().find(|x| x.0 == t).map(|x| x.2.cite_style).unwrap_or_else(|| Layout::default().cite_style)
            }
        },
    };
    if name != "datei" {
        return Ok((name, None));
    }
    let x = p.collection_get("settings", "csl")["xml"].as_str().map(String::from);
    if x.is_none() {
        bail!("Die Datei mit dem Zitierstil fehlt. Wähle sie unter „Veröffentlichen“ neu aus.");
    }
    Ok((name, x))
}
pub(crate) fn slug(s: &str) -> String {
    s.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { '_' }).collect::<String>().trim().to_string()
}
/// „Buch.pdf“ → „Buch Band 2.pdf“
fn band_path(p: &Path, nr: u32, de: bool) -> std::path::PathBuf {
    let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = p.extension().map(|s| format!(".{}", s.to_string_lossy())).unwrap_or_default();
    p.with_file_name(format!("{stem} {} {nr}{ext}", if de { "Band" } else { "Volume" }))
}
/// Ein barrierefreies PDF muss ein einziges Dokument sein. Darüber reicht der Speicher vieler Rechner nicht.
const WHOLE_MAX: usize = 450_000;
impl App {
    pub(crate) fn layout_of(&self, a: &A) -> Result<Layout> {
        let mut l: Layout = serde_json::from_value(a.v("layout").clone()).context("Ungültige Layoutangaben")?;
        if !l.icc.is_empty() {
            l.icc_data = Some(self.with(|p| p.media_get(&l.icc)).context("Das eigene Druckprofil fehlt, wähle es neu aus")?.2);
        }
        Ok(l)
    }
    /// Buch mit dem Zitierstil des übergebenen Layouts (die Vorschau zeigt auch ungespeicherte Änderungen).
    fn book_for(&self, a: &A, l: &Layout) -> Result<Book> {
        let mut b = self.book(a, true)?;
        if a.so("boxset").is_none() {
            (b.cite_style, b.csl) = self.with(|p| style_of(p, Some(l)))?;
            if a.list("ids").is_none_or(|v| v.is_empty()) {
                b.keep("druck");
                self.more_books(&mut b, None)?;
            }
        }
        self.dress(&mut b, &[&l.chapter_image, &l.sep_image, &l.edge_image])?;
        Ok(b)
    }
    /// Schmuckbilder und eigene Schriften gehören nicht zum Text und kommen erst für die Ausgabe dazu.
    fn dress(&self, b: &mut Book, images: &[&str]) -> Result<()> {
        let mut want: Vec<String> = images.iter().filter(|s| !s.is_empty() && **s != "karte").map(|s| s.to_string()).collect();
        if images.contains(&"karte") {
            want.extend(b.units.iter().filter(|u| u.kind == "chapter").filter_map(|u| u.meta.get("image").and_then(|x| x.as_str())).map(String::from));
        }
        for sha in want {
            if !b.media.contains_key(&sha) {
                if let Ok((_, m, d)) = self.with(|p| p.media_get(&sha)) {
                    if m.starts_with("image/") {
                        b.media.insert(sha, (m, d));
                    }
                }
            }
        }
        b.fonts.extend(self.eigene_schriften()?);
        Ok(())
    }
    /// Schriften, die im Projekt mitreisen.
    pub(crate) fn eigene_schriften(&self) -> Result<Vec<(String, String, bool, Vec<u8>)>> {
        let own = self.with(|p| Ok(p.collection_get("settings", "schriften")))?;
        Ok(own.as_object().into_iter().flatten().filter(|x| x.1.is_object()).filter_map(|(sha, v)| {
            let d = self.with(|p| p.media_get(sha)).ok()?.2;
            Some((v["family"].as_str().unwrap_or("").to_string(), v["weight"].as_str().unwrap_or("400").to_string(), v["italic"] == json!(true), d))
        }).collect())
    }
    pub(crate) fn book(&self, a: &A, resolve: bool) -> Result<Book> {
        if let Some(t) = a.so("boxset") {
            let mut b = self.boxset(t)?;
            if resolve { b.omit_blank_scenes(); }
            return Ok(b);
        }
        let ids = a.list("ids").filter(|v| !v.is_empty());
        let b = self.with(|p| {
            let mut b = Book::compile(p, ids.as_deref(), resolve)?;
            if resolve { b.omit_blank_scenes(); }
            (b.cite_style, b.csl) = style_of(p, None)?;
            Ok(b)
        })?;
        if b.units.iter().all(|u| u.node.content.is_empty() && u.title.is_empty()) {
            bail!("Es gibt noch keinen Text zum Ausgeben.");
        }
        Ok(b)
    }
    pub(crate) fn export(&self, cmd: &str, a: &A) -> Result<Value> {
        let path = a.s("path").map(Path::new);
        match cmd {
            "docx" => {
                let layout = a.so("layout").unwrap_or("lektorat").to_string();
                let anchors = (layout == "lektorat" || a.b("anchors")) && a.so("boxset").is_none();
                let b = self.book(a, !anchors)?;
                let export_id = if anchors {
                    let scenes: BTreeMap<&String, &Node> = b.units.iter().map(|u| (&u.id, &u.node)).collect();
                    let titles: BTreeMap<&String, &String> = b.units.iter().map(|u| (&u.id, &u.title)).collect();
                    let order: Vec<&String> = b.units.iter().map(|u| &u.id).collect();
                    let v = json!({"scenes": scenes, "titles": titles, "order": order, "date": suite_core::project::now()});
                    self.with(|p| p.export_save("docx", &v))?
                } else {
                    String::new()
                };
                let o = suite_docx::Opts { layout, track: a.0.get("track").and_then(|x| x.as_bool()).unwrap_or(anchors), anchors, export_id, scene_sep: a.so("scene_sep").unwrap_or("* * *").into(), chapter_titles: true, zotero: a.b("zotero") };
                let d = suite_docx::write(&b, &o)?;
                write_file(path?, &d)?;
                Ok(json!({"path": a.s("path")?, "size": d.len(), "words": b.words()}))
            }
            // Vorschau der Seiten „Weitere Bücher“
            "more" => {
                let s = self.with(|p| Ok(p.collection_get("settings", "project")))?;
                let g = |k: &str| s[k].as_str().unwrap_or("").to_string();
                let mut b = Book { title: g("title"), author: g("author"), lang: if g("lang").is_empty() { "de".into() } else { g("lang") }, ..Default::default() };
                self.more_books(&mut b, a.so("store"))?;
                Ok(json!(b.units.iter().map(|u| json!({"kind": u.kind, "title": u.title, "node": u.node})).collect::<Vec<_>>()))
            }
            "epub" => {
                let mut b = self.book(a, true)?;
                if a.so("boxset").is_none() {
                    b.keep("ebook");
                    self.more_books(&mut b, Some(a.v("opts")["store"].as_str().unwrap_or("generisch")))?;
                }
                let nr = a.i("band", 0);
                if nr > 0 {
                    let l = self.layout_of(a)?;
                    let title = l.bands.get(nr as usize - 1).map(|x| x.title.clone()).unwrap_or_default();
                    b = bands::split(&b, &l)?.into_iter().nth(nr as usize - 1).ok_or_else(|| anyhow!("Diesen Band gibt es nicht."))?;
                    let name = format!("{} {}", if b.lang.starts_with("de") { "Band" } else { "Volume" }, suite_typeset::markup::roman(nr as u32));
                    b.title = if title.is_empty() { format!("{}, {name}", b.title) } else { format!("{}, {name}: {title}", b.title) };
                }
                let mut o: suite_epub::Opts = serde_json::from_value(a.v("opts").clone()).context("Ungültige EPUB-Angaben")?;
                o.identifier = self.with(|p| Ok(p.meta("project_id").unwrap_or_default()))? + &if nr > 0 { format!("-{nr}") } else { String::new() };
                if !o.cover.is_empty() {
                    let (n, m, d) = self.with(|p| p.media_get(&o.cover))?;
                    let _ = n;
                    b.media.insert(o.cover.clone(), (m, d));
                }
                self.dress(&mut b, &[&o.chapter_image, &o.sep_image])?;
                if let Some(f) = a.so("font") {
                    o.fonts = b.fonts.iter().filter(|x| x.0 == f).cloned().collect();
                }
                if let Some(f) = a.so("font").filter(|_| o.fonts.is_empty()) {
                    o.fonts = suite_typeset::world::font_files(f).into_iter().map(|(w, i, d)| (f.to_string(), w, i, d)).collect();
                }
                // Seitenzahlen der Druckausgabe übernehmen
                if a.0.get("layout").is_some() && !o.print_isbn.is_empty() && nr == 0 {
                    let l = self.layout_of(a)?;
                    if l.bands.len() < 2 {
                        o.page_list = pdf::unit_pages(&pdf::typeset(&b, &l, true)?);
                    } else if l.band_pages != "neu" {
                        // Zählt jeder Band neu, sind Seitenzahlen im E-Book nicht eindeutig
                        for v in bands::typeset_bands(&b, &l, true, false)? {
                            o.page_list.extend(pdf::unit_pages(&v.set));
                        }
                    }
                }
                let (d, r) = suite_epub::build(&b, &o)?;
                if a.b("keep") {
                    *self.ebook.lock().unwrap_or_else(|e| e.into_inner()) = d.clone();
                }
                if let Ok(p) = path {
                    write_file(p, &d)?;
                }
                Ok(json!({"path": a.so("path"), "size": d.len(), "checks": r.checks, "errors": r.errors()}))
            }
            "pdf" => {
                let l = self.layout_of(a)?;
                let b = self.book_for(a, &l)?;
                let print = a.so("mode").unwrap_or("druck") == "druck";
                let x3 = a.so("standard") == Some("x3");
                let ua = a.b("accessible");
                if ua && !print && l.bands.len() < 2 && b.words() > WHOLE_MAX {
                    bail!("Für ein PDF mit Lesestruktur bitte das Buch in kleinere Bände unterteilen.");
                }
                if l.bands.len() > 1 {
                    let path = path?;
                    let only = a.i("band", 0) as u32;
                    let whole = ua && !print && b.words() / l.bands.len() <= WHOLE_MAX;
                    let (mut files, mut errors, mut reports) = (vec![], 0, vec![]);
                    for mut v in bands::typeset_bands(&b, &l, print, whole)? {
                        if only > 0 && v.nr != only {
                            continue;
                        }
                        if ua && !print && (!whole || v.book.words() > WHOLE_MAX) {
                            bail!("Für ein PDF mit Lesestruktur bitte das Buch in kleinere Bände unterteilen.");
                        }
                        let d = if print { pdf::print_pdf(&mut v.set, &v.book, &l, x3)? } else { pdf::screen_pdf(&v.set, ua)? };
                        let p = band_path(path, v.nr, b.lang.starts_with("de"));
                        write_file(&p, &d)?;
                        errors += v.set.report.errors();
                        files.push(json!(p));
                        reports.push(json!({"nr": v.nr, "report": v.set.report}));
                    }
                    if files.is_empty() {
                        bail!("Diesen Band gibt es nicht.");
                    }
                    return Ok(json!({"path": files[0], "files": files, "errors": errors, "bands": reports}));
                }
                let mut s = pdf::typeset_with(&b, &l, print, &pdf::Extra { whole: ua && !print && b.words() <= WHOLE_MAX, ..Default::default() })?;
                pdf::shelf_turn(2);
                let d = if print { pdf::print_pdf(&mut s, &b, &l, x3)? } else { pdf::screen_pdf(&s, ua)? };
                write_file(path?, &d)?;
                Ok(json!({"path": a.s("path")?, "size": d.len(), "report": s.report, "errors": s.report.errors()}))
            }
            "cover" => {
                let l = self.layout_of(a)?;
                let c: cover::Cover = serde_json::from_value(a.v("cover").clone()).context("Ungültige Umschlagangaben")?;
                let img = if c.image.is_empty() { None } else { Some(self.with(|p| p.media_get(&c.image))?.2) };
                let o = cover::cover(&c, &l, a.i("pages", 200).max(1) as u32, img, a.so("standard") == Some("x3"), &self.eigene_schriften()?)?;
                if let Ok(p) = path {
                    write_file(p, &o.pdf)?;
                }
                Ok(json!({"svg": if path.is_err() { o.svg } else { String::new() }, "report": o.report, "spine": o.spine, "width": o.width, "height": o.height, "path": a.so("path")}))
            }
            // Nur die Vorderseite als Bild, auch viele Entwürfe auf einmal
            "front" => {
                let l = self.layout_of(a)?;
                let own = self.eigene_schriften()?;
                let mut bilder: std::collections::HashMap<String, Vec<u8>> = Default::default();
                let mut o = vec![];
                for v in a.0["covers"].as_array().into_iter().flatten() {
                    let c: cover::Cover = serde_json::from_value(v.clone()).context("Ungültige Umschlagangaben")?;
                    if !c.image.is_empty() && !bilder.contains_key(&c.image) { let d = self.with(|p| p.media_get(&c.image))?.2; bilder.insert(c.image.clone(), d); }
                    o.push(c);
                }
                use rayon::prelude::*;
                let r: Result<Vec<Value>> = o.par_iter().map(|c| cover::front(c, &l, bilder.get(&c.image).map(|b| &b[..]), &own).map(|(s, w, h)| json!({"svg": s, "w": w, "h": h}))).collect();
                Ok(json!(r?))
            }
            // Ein im Fenster gerechnetes Bild ablegen
            "bild" => { write_file(path?, &a.data("data")?)?; Ok(json!(true)) }
            "motive" => Ok(json!(suite_typeset::motiv::MOTIVE.iter().map(|m| json!([m.0, m.1])).collect::<Vec<_>>())),
            "text" => {
                let b = self.book(a, true)?;
                let fmt = a.so("format").unwrap_or("md");
                if fmt == "md" {
                    b.require_images()?;
                    if !b.media.is_empty() {
                        let folder = path.as_ref().map_err(|e| anyhow!("{e}"))?.parent().unwrap_or(Path::new(".")).join("media");
                        std::fs::create_dir_all(&folder)?;
                        for (sha, (_, data)) in &b.media {
                            if sha.len() != 64 || !sha.bytes().all(|c| c.is_ascii_hexdigit()) {
                                bail!("Ungültiger Bildverweis.");
                            }
                            let dest = folder.join(sha);
                            if dest.exists() {
                                if std::fs::read(&dest)? != *data {
                                    bail!("Die vorhandene Bilddatei weicht vom Original ab.");
                                }
                            } else {
                                write_file(&dest, data)?;
                            }
                        }
                    }
                }
                let s = match fmt {
                    "fountain" | "fdx" => {
                        let mut v = vec![];
                        for u in &b.units {
                            if u.kind == "chapter" && fmt == "fountain" && b.units.iter().filter(|x| x.kind == "chapter").count() > 1 {
                                v.push(Node::new("heading").with("level", 1).children(vec![Node::text(&u.title)]));
                            }
                            v.extend(u.node.content.iter().cloned());
                        }
                        if fmt == "fdx" {
                            suite_formats::screenplay::write_fdx(&b.title, &b.author, &v)
                        } else {
                            suite_formats::screenplay::write_fountain(&[("Title".into(), b.title.clone()), ("Author".into(), b.author.clone()), ("Contact".into(), b.contact.clone())], &v)
                        }
                    }
                    _ => {
                        let md = fmt == "md";
                        let mut o = if md { format!("# {}\n\n", b.title) } else { format!("{}\n\n", b.title) };
                        let mut last_scene = false;
                        for u in &b.units {
                            if u.kind != "scene" {
                                if !u.title.is_empty() && u.meta.get("hide_title") != Some(&json!(true)) {
                                    o.push_str(&if md { format!("{} {}\n\n", if u.kind == "part" { "#" } else { "##" }, u.title) } else { format!("\n{}\n\n", u.title) });
                                }
                                last_scene = false;
                            } else if last_scene {
                                o.push_str("* * *\n\n");
                            }
                            let t = if md { to_markdown(&u.node) } else { u.node.plain().replace('\n', "\n\n") };
                            if !t.trim().is_empty() {
                                o.push_str(t.trim_end());
                                o.push_str("\n\n");
                                last_scene = true;
                            }
                        }
                        if md { o } else { o.replace('\n', "\r\n") }
                    }
                };
                write_file(path?, s.as_bytes())?;
                Ok(json!({"path": a.s("path")?, "size": s.len()}))
            }
            // Exposé für Verlag oder Agentur aus Projektangaben, Codex und Zusammenfassungen
            "expose" => {
                let b = self.book(a, true)?;
                let (codex, set) = self.with(|p| Ok((p.collection("codex"), p.collection_get("settings", "expose"))))?;
                let g = |k: &str| set[k].as_str().unwrap_or("").trim().to_string();
                let h = |t: &str| Node::new("heading").with("level", 2).children(vec![Node::text(t)]);
                let mut v: Vec<Node> = vec![];
                let mut facts = vec![];
                for (l, x) in [("Titel", b.title.clone()), ("Untertitel", b.subtitle.clone()), ("Autorin/Autor", b.author.clone()), ("Genre", g("genre")), ("Zielgruppe", g("audience")), ("Umfang", { let c: usize = b.units.iter().map(|u| u.node.plain().chars().count()).sum(); format!("{} Wörter, rund {} Normseiten", b.words(), (c as f64 / 1500.0).ceil()) }), ("Stand", g("state")), ("Vergleichstitel", g("comparable"))] {
                    if !x.is_empty() {
                        facts.push(Node::para(&format!("{l}: {x}")));
                    }
                }
                v.extend(facts);
                for (l, x) in [("Worum es geht", if g("premise").is_empty() { b.description.clone() } else { g("premise") })] {
                    if !x.is_empty() {
                        v.push(h(l));
                        v.extend(x.lines().filter(|l| !l.trim().is_empty()).map(Node::para));
                    }
                }
                let mut fig: Vec<&Value> = codex.as_object().into_iter().flat_map(|m| m.values()).filter(|e| e["kind"].as_str().unwrap_or("figur") == "figur").collect();
                if fig.iter().any(|e| e["main"] == json!(true)) {
                    fig.retain(|e| e["main"] == json!(true));
                }
                fig.truncate(6);
                if !fig.is_empty() {
                    v.push(h("Hauptfiguren"));
                    for f in fig {
                        let t = [f["summary"].as_str(), f["want"].as_str(), f["arc"].as_str()].into_iter().flatten().map(|s| s.trim()).filter(|s| !s.is_empty()).map(|s| if s.ends_with(['.', '!', '?']) { s.to_string() } else { format!("{s}.") }).collect::<Vec<_>>().join(" ");
                        v.push(Node::new("paragraph").children(vec![Node::text(f["name"].as_str().unwrap_or("")).mark(suite_core::Mark::new("strong")), Node::text(&if t.is_empty() { String::new() } else { format!(": {t}") })]));
                    }
                }
                v.push(h("Handlung"));
                let mut miss = 0;
                let mut par = String::new();
                let push = |v: &mut Vec<Node>, par: &mut String| if !par.trim().is_empty() { v.push(Node::para(par.trim())); par.clear(); };
                for u in &b.units {
                    let s = u.synopsis.trim();
                    if u.kind == "chapter" || u.kind == "part" {
                        push(&mut v, &mut par);
                    }
                    if s.is_empty() {
                        miss += (u.kind == "scene") as usize;
                    } else {
                        par.push_str(s);
                        par.push_str(if s.ends_with(['.', '!', '?', '…']) { " " } else { ". " });
                    }
                }
                push(&mut v, &mut par);
                if !g("bio").is_empty() {
                    v.push(h("Über die Autorin oder den Autor"));
                    v.extend(g("bio").lines().filter(|l| !l.trim().is_empty()).map(Node::para));
                }
                let words = v.iter().map(|n| n.plain().split_whitespace().count()).sum::<usize>();
                let mut e = b.clone();
                e.title = format!("Exposé: {}", b.title);
                e.subtitle = String::new();
                e.media.clear();
                e.comments.clear();
                e.units = vec![suite_core::book::Unit { id: "expose".into(), kind: "scene".into(), title: String::new(), synopsis: String::new(), depth: 0, number: 0, node: Node::doc(v), meta: Default::default() }];
                let o = suite_docx::Opts { layout: "expose".into(), track: false, anchors: false, export_id: String::new(), scene_sep: "* * *".into(), chapter_titles: true, zotero: a.b("zotero") };
                write_file(path?, &suite_docx::write(&e, &o)?)?;
                Ok(json!({"path": a.s("path")?, "words": words, "missing": miss}))
            }
            "name" => {
                let t = self.with(|p| Ok(p.collection_get("settings", "project")["title"].as_str().unwrap_or("Buch").to_string()))?;
                Ok(json!(slug(&t)))
            }
            _ => bail!("Unbekannte Ausgabe: {cmd}"),
        }
    }
    pub(crate) fn layout(&self, cmd: &str, a: &A) -> Result<Value> {
        match cmd {
            "templates" => Ok(json!({"templates": layout::templates().into_iter().map(|(i, n, l)| json!({"id": i, "name": n, "layout": l})).collect::<Vec<_>>(), "fonts": suite_typeset::world::families(), "date": layout::print_data().stand, "printers": layout::print_data().anbieter.iter().map(|(k, p)| (k.clone(), json!({"checked": p.geprueft, "source": p.quelle}))).collect::<serde_json::Map<_, _>>(), "styles": pdf::cite_styles()})),
            "run" => {
                let l = self.layout_of(a)?;
                let b = self.book_for(a, &l)?;
                let t0 = std::time::Instant::now();
                // Die alte Vorschau zuerst freigeben, sonst liegen zwei ganze Bücher im Speicher
                self.set.lock().unwrap_or_else(|e| e.into_inner()).clear();
                let (r, v) = if l.bands.len() > 1 {
                    let v = bands::typeset_bands(&b, &l, a.b("print"), false)?;
                    let pages: usize = v.iter().map(|x| x.set.pages()).sum();
                    let list: Vec<Value> = v.iter().map(|x| json!({"nr": x.nr, "title": x.title, "pages": x.set.pages(), "from": x.set.offset + 1, "report": x.set.report})).collect();
                    (json!({"pages": pages, "bands": list, "words": b.words(), "millis": t0.elapsed().as_millis() as u64}), v.into_iter().map(|x| x.set).collect())
                } else {
                    let s = pdf::typeset(&b, &l, a.b("print"))?;
                    pdf::shelf_turn(1);
                    (json!({"report": s.report, "pages": s.pages(), "words": b.words(), "max": layout::rules(&l).max}), vec![s])
                };
                *self.set.lock().unwrap_or_else(|e| e.into_inner()) = v;
                Ok(r)
            }
            // Wie viele Buchseiten sind es, und wo beginnt welche? Rührt die Vorschau nicht an
            "stand" => {
                let l = self.layout_of(a)?;
                let b = self.book_for(a, &l)?;
                let t0 = std::time::Instant::now();
                let sets: Vec<pdf::Set> = if l.bands.len() > 1 { bands::typeset_bands(&b, &l, true, false)?.into_iter().map(|x| x.set).collect() } else { vec![pdf::typeset(&b, &l, true)?] };
                pdf::shelf_turn(1);
                let pages: usize = sets.iter().map(|s| s.pages()).sum();
                let (ids, text): (Vec<String>, Vec<Vec<String>>) = self.with(|p| {
                    let mut v = vec![];
                    for (_, s) in p.manuscript(false)? {
                        let id = s["id"].as_str().unwrap_or("").to_string();
                        let t: Vec<String> = p.scene_node(&id)?.textblocks().iter().map(|b| b.plain_all()).collect();
                        if !t.is_empty() { v.push((id, t)); }
                    }
                    Ok(v.into_iter().unzip())
                })?;
                let (mut starts, mut last): (std::collections::BTreeMap<&str, Vec<[usize; 3]>>, usize) = Default::default();
                let mut davor = 0;
                if a.b("stellen") {
                    for s in &sets {
                        for x in suite_typeset::anfang::anfaenge(s, &text) { starts.entry(ids[x.unit].as_str()).or_default().push([x.block, x.off, davor + x.page]); last = davor + x.page; }
                        davor += s.pages();
                    }
                }
                let chars: usize = text.iter().flatten().map(|t| t.chars().count()).sum();
                Ok(json!({"seiten": pages, "woerter": b.words(), "zeichen": chars, "norm": normseiten(&b), "starts": starts, "letzte": last, "breite": l.width, "hoehe": l.height, "zeile": sets.first().map_or(0.0, |s| (l.width - s.geo.inner - s.geo.outer) / (l.size * 0.3528)), "max": layout::rules(&l).max, "ms": t0.elapsed().as_millis() as u64}))
            }
            // Vorschlag für die Aufteilung in Bände
            "propose" => {
                let l = self.layout_of(a)?;
                let b = self.book_for(a, &l)?;
                Ok(json!(bands::propose(&b, &l, a.i("count", 0).clamp(0, 20) as usize)?))
            }
            // Drehbuch: Seiten der jetzigen Fassung sperren
            "lock" => {
                let l = self.layout_of(a)?;
                let b = self.book_for(a, &l)?;
                let s = pdf::typeset(&b, &l, true)?;
                Ok(json!(pdf::lock_pages(&s, &b)))
            }
            "page" => {
                let g = self.set.lock().unwrap_or_else(|e| e.into_inner());
                let s = g.get(a.i("band", 0).max(0) as usize).ok_or_else(|| anyhow!("Es gibt noch keine Vorschau."))?;
                Ok(json!(pdf::svg_page(s, a.i("i", 0) as usize)))
            }
            // Eigene CSL-Datei prüfen und im Projekt ablegen
            "style" => {
                let d = std::fs::read_to_string(a.s("path")?).context("Datei kann nicht gelesen werden")?;
                let name = suite_cite::style_title(&d)?;
                self.with(|p| p.collection_put("settings", "csl", &json!({"name": name, "xml": d}), true))?;
                Ok(json!({"name": name}))
            }
            // Eigene Schrift prüfen und im Projekt ablegen
            "font" => {
                let f = Path::new(a.s("path")?);
                let d = std::fs::read(f).context("Datei kann nicht gelesen werden")?;
                if d.len() > 30_000_000 {
                    bail!("Die Schriftdatei ist zu groß.");
                }
                let (family, weight, italic, embed) = suite_typeset::world::font_info(&d).ok_or_else(|| anyhow!("Das ist keine Schrift im Format TTF oder OTF."))?;
                let sha = self.with(|p| p.media_add(&f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), "font/ttf", &d))?;
                let v = json!({"family": family, "weight": weight, "italic": italic, "embed": embed});
                self.with(|p| p.collection_put("settings", "schriften", &json!({&sha: v}), false))?;
                Ok(json!({"sha": sha, "family": family, "embed": embed}))
            }
            // Eigenes CMYK-Druckprofil prüfen und im Projekt ablegen
            "icc" => {
                let f = Path::new(a.s("path")?);
                let d = std::fs::read(f).context("Datei kann nicht gelesen werden")?;
                let name = pdf::check_icc(&d)?;
                let sha = self.with(|p| p.media_add(&f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), "application/vnd.iccprofile", &d))?;
                Ok(json!({"sha": sha, "name": name}))
            }
            _ => bail!("Unbekannter Befehl: layout.{cmd}"),
        }
    }
}
/// Normseiten, wirklich ausgezählt: 30 Zeilen zu 60 Zeichen, jedes Kapitel beginnt auf einer neuen Seite.
fn normseiten(b: &Book) -> usize {
    let (mut seiten, mut zeilen) = (0usize, 0usize);
    for u in &b.units {
        if u.kind == "chapter" || u.kind == "part" { seiten += zeilen.div_ceil(30); zeilen = if u.title.is_empty() { 0 } else { 3 }; }
        for t in u.node.textblocks() {
            for x in t.plain_all().split('\n') {
                let (mut z, mut n) = (1, 0);
                for w in x.split_whitespace().map(|w| w.chars().count()) { if n > 0 && n + 1 + w > 60 { z += 1; n = w; } else { n += w + (n > 0) as usize; } }
                zeilen += z;
            }
        }
    }
    seiten + zeilen.div_ceil(30)
}
