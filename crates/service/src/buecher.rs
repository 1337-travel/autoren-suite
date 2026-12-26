//! Vergleichsregal: freie Bücher suchen und holen, eigene E-Books dazustellen, Steckbriefe rechnen. Alles bleibt auf diesem Rechner.
use crate::lesen::{self, Buch, Kap, SZENE};
use crate::{write_file, App, A};
use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};
use suite_core::project::{new_id, Project};
use suite_style::profil::{MASS, profil, teil, Profil, Teil};

/// Romane und Dramen aus Forschungssammlungen, mit Jahr. Die Liste liegt bei, die Texte kommen auf Klick.
static SAMMLUNG: &str = include_str!("../daten/sammlung.json");
/// Fertig gerechnete Steckbriefe dieser Romane.
static VORBILDER: &str = include_str!("../daten/vorbilder.json");
static EMPFOHLEN: &str = include_str!("../daten/empfohlen.tsv");
const PG: &str = "https://www.gutenberg.org/cache/epub/feeds/pg_catalog.csv.gz";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Titel {
    /// `pg:1661`, `eltec:DEU001`, `dracor:…`
    pub id: String,
    pub t: String,
    pub a: String,
    /// Sterbejahr der zuletzt gestorbenen beteiligten Person; 0 = unbekannt, -1 = laut Sammlung gemeinfrei
    #[serde(default)]
    pub tot: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub j: Option<i32>,
    pub l: String,
    #[serde(default)]
    pub g: Vec<String>,
    #[serde(default, skip_serializing_if = "is0")]
    pub w: u32,
    /// Name der Übersetzerin, falls es eine Übersetzung ist
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub ue: String,
}
fn is0(x: &u32) -> bool { *x == 0 }
#[derive(Default)]
pub struct Regal {
    kat: Mutex<Option<Arc<Vec<Titel>>>>,
    /// Gerechnete Stücke des eigenen Buchs, nach Inhalt
    stuecke: Mutex<HashMap<u64, Arc<Teil>>>,
}
/// In Deutschland frei, wenn alle Beteiligten vor mehr als 70 vollen Jahren gestorben sind.
pub fn frei(tot: i32, jahr: i32) -> Option<bool> { if tot < 0 { Some(true) } else { (tot > 0).then_some(tot + 70 < jahr) } }
fn heute() -> i32 { use chrono::Datelike; chrono::Local::now().year() }
fn falten(s: &str) -> String {
    s.to_lowercase().chars().map(|c| match c { 'ä' => 'a', 'ö' => 'o', 'ü' => 'u', 'é' | 'è' | 'ê' | 'ë' => 'e', 'á' | 'à' | 'â' => 'a', 'ç' => 'c', 'ó' | 'ô' => 'o', 'ß' => 's', c => c }).collect()
}
/// Gattung aus den Schlagworten von Project Gutenberg.
fn gattung(fach: &str, locc: &str, regal: &str) -> Vec<String> {
    let s = format!("{fach};{regal}").to_lowercase();
    let mut o = vec![];
    for (g, w) in [("krimi", &["detective", "crime", "murder", "mystery"][..]), ("thriller", &["spy stories", "suspense", "espionage"]), ("scifi", &["science fiction", "interplanetary", "time travel"]), ("fantasy", &["fantasy", "imaginary places"]), ("liebe", &["love stories", "romance fiction", "courtship", "man-woman"]), ("historisch", &["historical fiction"]), ("abenteuer", &["adventure", "western stories", "sea stories", "pirates"]), ("horror", &["horror", "ghost stor", "vampires", "gothic", "supernatural"]), ("humor", &["humor", "satire"]), ("kinder", &["juvenile fiction", "children's", "children’s", "fairy tales", "juvenile lit"]), ("lyrik", &["poetry", "poems"]), ("drama", &["drama", "tragedies", "comedies"]), ("kurz", &["short stories"])] {
        if w.iter().any(|x| s.contains(x)) { o.push(g.to_string()); }
    }
    let lit = locc.split(';').any(|x| x.trim().starts_with('P'));
    if s.contains("biography") || s.contains("biographies") { o.push("biografie".into()); }
    if o.is_empty() || o == ["kurz"] || o == ["humor"] {
        if s.contains("fiction") && !s.contains("history and criticism") { o.push("roman".into()); } else if !lit && o.is_empty() { o.push("sach".into()); }
    }
    o
}
/// „Austen, Jane, 1775-1817 [Author]“ in Name, Sterbejahr, Rolle.
fn person(s: &str) -> (String, i32, String) {
    let (s, rolle) = match s.rsplit_once('[') { Some((a, r)) => (a.trim(), r.trim_end_matches(']').to_lowercase()), None => (s.trim(), String::new()) };
    let mut n = vec![];
    let mut tot = 0;
    let mut geb = 0;
    for p in s.split(", ") {
        let q = p.trim();
        if q.chars().any(|c| c.is_ascii_digit()) && q.chars().all(|c| c.is_ascii_digit() || " -?–BCE.".contains(c)) {
            let mut it = q.split(['-', '–']);
            let z = |x: Option<&str>| x.map(|x| x.trim_matches(|c: char| !c.is_ascii_digit())).and_then(|x| x.parse::<i32>().ok()).unwrap_or(0);
            geb = z(it.next());
            tot = z(it.next());
            if q.contains("BCE") { tot = 1; }
        } else { n.push(q); }
    }
    // Wer vor über 200 Jahren geboren wurde, ist auch ohne Angabe lange tot
    if tot == 0 && geb > 0 && geb + 200 < heute() { tot = geb + 90; }
    let name = if n.len() == 2 { format!("{} {}", n[1], n[0]) } else { n.join(", ") };
    let name = name.split(" (").next().unwrap_or("").to_string();
    (name, tot, rolle)
}
pub fn katalog_lesen(csv: &[u8]) -> Result<Vec<Titel>> {
    let mut r = csv::ReaderBuilder::new().flexible(true).from_reader(csv);
    let kopf: HashMap<String, usize> = r.headers()?.iter().enumerate().map(|(i, h)| (h.trim_start_matches('\u{feff}').to_string(), i)).collect();
    let mut o = vec![];
    for z in r.records().flatten() {
        let f = |k: &str| kopf.get(k).and_then(|i| z.get(*i)).unwrap_or("").trim();
        if f("Type") != "Text" { continue; }
        let l = match f("Language") { "de" => "de", "en" => "en", _ => continue };
        let ps: Vec<_> = f("Authors").split("; ").filter(|x| !x.trim().is_empty()).map(person).collect();
        let zaehlt = |r: &str| !matches!(r, "illustrator" | "editor" | "commentator" | "dubious author" | "engraver" | "printer" | "publisher" | "other");
        let (mut tot, mut offen) = (0, ps.is_empty());
        for p in ps.iter().filter(|p| zaehlt(&p.2)) { if p.1 == 0 { offen = true; } tot = tot.max(p.1); }
        let wer: Vec<&str> = ps.iter().filter(|p| p.2.is_empty() || p.2 == "author").map(|p| p.0.as_str()).collect();
        o.push(Titel { id: format!("pg:{}", f("Text#")), t: f("Title").split_whitespace().collect::<Vec<_>>().join(" "), a: if wer.is_empty() { ps.first().map(|p| p.0.clone()).unwrap_or_default() } else { wer.join(", ") }, tot: if offen { 0 } else { tot }, l: l.into(), g: gattung(f("Subjects"), f("LoCC"), f("Bookshelves")), ue: ps.iter().filter(|p| p.2 == "translator").map(|p| p.0.clone()).collect::<Vec<_>>().join(", "), ..Default::default() });
    }
    if o.len() < 5 { bail!("Die Liste der Bücher ist unvollständig angekommen."); }
    Ok(o)
}
/// Empfehlungen: je Sprache und Gattung Nachname und Titelanfang.
fn empfohlen() -> &'static Vec<(String, String, String, String)> {
    static E: OnceLock<Vec<(String, String, String, String)>> = OnceLock::new();
    E.get_or_init(|| EMPFOHLEN.lines().filter(|l| !l.starts_with('#')).filter_map(|l| { let v: Vec<&str> = l.split('\t').collect(); (v.len() == 4).then(|| (v[0].into(), v[1].into(), falten(v[2]), falten(v[3]))) }).collect())
}
fn teile_von(k: &[Kap], lang: &str) -> Vec<Teil> {
    // Kapitel auf die Kerne verteilen, die Reihenfolge bleibt
    let v: Vec<&Kap> = k.iter().filter(|c| !c.aus).collect();
    let n = std::thread::available_parallelism().map(|x| x.get()).unwrap_or(2).clamp(1, 6);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out: Mutex<Vec<(usize, Teil)>> = Mutex::new(vec![]);
    std::thread::scope(|s| for _ in 0..n { s.spawn(|| loop {
        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let Some(c) = v.get(i) else { break };
        let t = teil(&c.t, &c.b, lang, true);
        out.lock().unwrap().push((i, t));
    }); });
    let mut o = out.into_inner().unwrap();
    o.sort_by_key(|x| x.0);
    o.into_iter().map(|x| x.1).collect()
}
fn gueltig(id: &str) -> Result<&str> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') { bail!("Ungültige Daten"); }
    Ok(id)
}
pub fn steckbrief(k: &[Kap], lang: &str) -> Profil { profil(&teile_von(k, lang), lang) }

impl App {
    fn regal_liste(&self) -> Result<Value> {
        let v: Value = std::fs::read(self.lager("Buecher")?.join("liste.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(json!({}));
        Ok(if v.is_object() { v } else { json!({}) })
    }
    fn regal_schreiben(&self, v: &Value) -> Result<()> {
        write_file(&self.lager("Buecher")?.join("liste.json"), v.to_string().as_bytes())
    }
    fn text_von(&self, id: &str) -> Result<Vec<Kap>> {
        let b = std::fs::read(self.lager("Buecher")?.join(format!("{}.json", gueltig(id)?))).context("Der Text dieses Buchs fehlt. Stell es noch einmal ins Regal.")?;
        Ok(serde_json::from_slice(&b)?)
    }
    /// Text ablegen, Steckbrief rechnen, in die Liste eintragen.
    fn einstellen(&self, b: Buch, mut meta: Value, id: Option<String>) -> Result<Value> {
        let mut l = self.regal_liste()?;
        let q = meta["quelle"].as_str().unwrap_or("").to_string();
        // Dasselbe Buch noch einmal: ersetzen statt doppelt hinstellen
        let id = id.or_else(|| (!q.is_empty()).then(|| l.as_object().and_then(|m| m.iter().find(|(_, v)| v["quelle"] == json!(q)).map(|x| x.0.clone()))).flatten()).unwrap_or_else(new_id);
        let p = steckbrief(&b.kap, &b.sprache);
        write_file(&self.lager("Buecher")?.join(format!("{}.json", gueltig(&id)?)), &serde_json::to_vec(&b.kap)?)?;
        let m = meta.as_object_mut().unwrap();
        let mut put = |k: &str, v: Value| { m.entry(k).or_insert(v); };
        put("titel", json!(b.titel));
        put("autor", json!(b.autor));
        put("jahr", json!(b.jahr));
        put("sprache", json!(b.sprache));
        put("genre", json!(b.genre));
        put("ts", json!(chrono::Utc::now().timestamp_millis()));
        m.insert("profil".into(), serde_json::to_value(&p)?);
        m.insert("mass".into(), json!(MASS));
        m.insert("aus".into(), json!(b.kap.iter().filter(|k| k.aus).count()));
        l[&id] = meta;
        self.regal_schreiben(&l)?;
        let mut o = l[&id].clone();
        o["id"] = json!(id);
        Ok(o)
    }
    fn katalog_da(&self) -> Result<Option<Arc<Vec<Titel>>>> {
        let mut g = self.regal.kat.lock().unwrap_or_else(|e| e.into_inner());
        if g.is_none() {
            let mut v: Vec<Titel> = serde_json::from_str(SAMMLUNG).unwrap_or_default();
            if let Ok(b) = std::fs::read(self.lager("Buecher")?.join("katalog.json")) { v.extend(serde_json::from_slice::<Vec<Titel>>(&b).unwrap_or_default()); }
            *g = Some(Arc::new(v));
        }
        Ok(g.clone())
    }
    fn holen_buch(&self, t: &Titel) -> Result<(String, Vec<u8>)> {
        let (q, n) = t.id.split_once(':').unwrap_or(("", ""));
        if !n.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') { bail!("Ungültige Daten"); }
        let zw = "Bücher laden";
        match q {
            "eltec" => Ok((format!("{n}.xml"), self.holen(&format!("https://raw.githubusercontent.com/COST-ELTeC/ELTeC-{}/master/level1/{}.xml", if t.l == "de" { "deu" } else { "eng" }, n), zw, 30_000_000, 120)?)),
            "dracor" => Ok((format!("{n}.xml"), self.holen(&format!("https://raw.githubusercontent.com/dracor-org/gerdracor/main/tei/{n}.xml"), zw, 30_000_000, 120)?)),
            "pg" => {
                // Erst der offizielle Spiegel, dann die Hauptseite; EPUB hat die Kapitel, der reine Text ist der Ersatz
                let mut err = anyhow!("Das Buch ist nicht erreichbar.");
                for u in [format!("https://aleph.gutenberg.org/cache/epub/{n}/pg{n}.epub"), format!("https://www.gutenberg.org/ebooks/{n}.epub.noimages"), format!("https://www.gutenberg.org/cache/epub/{n}/pg{n}.txt")] {
                    match self.holen(&u, zw, 60_000_000, 90) {
                        Ok(b) if b.starts_with(b"PK") => return Ok(("b.epub".into(), b)),
                        Ok(b) if u.ends_with(".txt") && b.len() > 1000 => return Ok(("b.txt".into(), b)),
                        Ok(_) => {}
                        Err(e) => err = e,
                    }
                }
                Err(err)
            }
            _ => bail!("Ungültige Daten"),
        }
    }
    pub(crate) fn buecher(&self, cmd: &str, a: &A) -> Result<Value> {
        match cmd {
            "stand" => {
                let f = self.lager("Buecher")?.join("katalog.json");
                let ts = std::fs::metadata(&f).ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64);
                Ok(json!({"katalog": ts, "anzahl": self.katalog_da()?.map(|k| k.len())}))
            }
            "katalog" => {
                self.darf("buecher")?;
                let z = self.holen(PG, "Liste der freien Bücher", 40_000_000, 180)?;
                let mut b = vec![];
                std::io::Read::read_to_end(&mut std::io::Read::take(flate2::read::GzDecoder::new(&z[..]), 200 << 20), &mut b).context("Die Liste der Bücher ist unvollständig angekommen.")?;
                let v = katalog_lesen(&b)?;
                write_file(&self.lager("Buecher")?.join("katalog.json"), &serde_json::to_vec(&v)?)?;
                *self.regal.kat.lock().unwrap_or_else(|e| e.into_inner()) = None;
                self.buecher("stand", a)
            }
            "suchen" => {
                let k = self.katalog_da()?.context("Die Liste der Bücher fehlt.")?;
                let j = heute();
                let (l, g) = (a.so("lang").unwrap_or(""), a.so("genre").unwrap_or(""));
                let w: Vec<String> = falten(a.so("q").unwrap_or("")).split_whitespace().map(String::from).collect();
                let nur = a.b("frei");
                let emp = empfohlen();
                let nach = |t: &Titel| -> i32 {
                    let (ti, au) = (falten(&t.t), falten(&t.a));
                    let gut = emp.iter().position(|e| e.0 == t.l && au.split([' ', '-']).any(|x| x == e.2 || e.2.contains(' ') && au.contains(&e.2)) && ti.starts_with(&e.3) && (g.is_empty() || e.1 == g || t.g.iter().any(|x| x == g)));
                    gut.map(|p| 100_000 - p as i32).unwrap_or(0) + if !w.is_empty() && ti.starts_with(&w[0]) { 500 } else { 0 } + if t.j.is_some() { 60 } else { 0 } - (ti.chars().count() as i32).min(200) / 4
                };
                let mut v: Vec<(i32, &Titel)> = k.iter().filter(|t| (l.is_empty() || t.l == l) && (g.is_empty() || t.g.iter().any(|x| x == g) || emp.iter().any(|e| e.1 == g && e.0 == t.l && falten(&t.a).split(' ').next_back() == Some(&e.2) && falten(&t.t).starts_with(&e.3))) && (!nur || frei(t.tot, j) == Some(true))).filter(|t| { if w.is_empty() { return true; } let h = falten(&format!("{} {}", t.t, t.a)); w.iter().all(|x| h.contains(x)) }).map(|t| (nach(t), t)).collect();
                v.sort_by(|x, y| y.0.cmp(&x.0).then(x.1.t.cmp(&y.1.t)));
                let n = v.len();
                let da = self.regal_liste()?;
                let hat = |id: &str| da.as_object().into_iter().flatten().any(|(_, v)| v["quelle"] == json!(id));
                let von = a.i("offset", 0) as usize;
                Ok(json!({"anzahl": n, "treffer": v.into_iter().skip(von).take(a.i("limit", 40) as usize).map(|(p, t)| { let mut x = serde_json::to_value(t).unwrap(); x["frei"] = json!(frei(t.tot, j)); x["bis"] = json!(t.tot.max(0) + 71); x["tipp"] = json!(p > 50_000); x["da"] = json!(hat(&t.id)); x }).collect::<Vec<_>>()}))
            }
            "holen" => {
                let id = a.s("id")?;
                let k = self.katalog_da()?.context("Die Liste der Bücher fehlt.")?;
                let t = k.iter().find(|t| t.id == id).ok_or_else(|| anyhow!("Dieses Buch steht nicht in der Liste."))?.clone();
                self.darf("buecher")?;
                if frei(t.tot, heute()) == Some(false) && !a.b("trotzdem") { bail!("Dieses Buch ist in Deutschland noch bis Ende {} geschützt.", t.tot + 70); }
                let (n, d) = self.holen_buch(&t)?;
                let mut b = lesen::lesen(&n, &d)?;
                b.titel = t.t.split(['\n']).next().unwrap_or("").into();
                if !t.a.is_empty() { b.autor = t.a.clone(); }
                b.sprache = t.l.clone();
                let g = a.so("genre").map(String::from).or(t.g.first().cloned()).unwrap_or(b.genre.clone());
                let (qn, url) = match t.id.split_once(':').unwrap() { ("pg", n) => ("Project Gutenberg", format!("https://www.gutenberg.org/ebooks/{n}")), ("eltec", _) => ("ELTeC", "https://github.com/COST-ELTeC".to_string()), (_, n) => ("DraCor", format!("https://dracor.org/ger/{n}")) };
                self.einstellen(b, json!({"art": "frei", "quelle": t.id, "von": qn, "url": url, "genre": g, "jahr": t.j, "tot": t.tot}), None)
            }
            // Eigene Datei; PDF-Text liest die Oberfläche und schickt ihn mit
            "dazu" => {
                let name = match a.so("name") { Some(n) => n.to_string(), None => Path::new(a.s("path")?).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() };
                let b = match a.so("text") {
                    Some(t) => { let mut b = lesen::lesen("x.txt", t.as_bytes())?; b.titel = name.rsplit_once('.').map(|x| x.0).unwrap_or(&name).replace('_', " "); b }
                    None => { let p = Path::new(a.s("path")?); if std::fs::metadata(p).map(|m| m.len()).unwrap_or(0) > 400_000_000 { bail!("Die Datei ist zu groß."); } lesen::lesen(&name, &std::fs::read(p).context("Datei kann nicht gelesen werden")?)? }
                };
                let q = format!("datei:{name}:{}", b.kap.iter().map(Kap::worte).sum::<usize>());
                self.einstellen(b, json!({"art": "eigen", "quelle": q, "datei": name}), None)
            }
            // E-Books in einem Ordner, eine Ebene tief
            "dateien" => {
                let mut o: Vec<String> = vec![];
                let gut = |p: &Path| matches!(p.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref(), Some("epub" | "mobi" | "azw" | "azw3" | "fb2" | "pdf"));
                for e in std::fs::read_dir(a.s("dir")?).context("Der Ordner ist nicht lesbar.")?.flatten() {
                    let p = e.path();
                    if p.is_file() && gut(&p) { o.push(p.to_string_lossy().into_owned()); }
                    if p.is_dir() { o.extend(std::fs::read_dir(&p).into_iter().flatten().flatten().map(|x| x.path()).filter(|x| x.is_file() && gut(x)).map(|x| x.to_string_lossy().into_owned())); }
                    if o.len() > 300 { break; }
                }
                // Dasselbe Buch in mehreren Formaten nur einmal, EPUB zuerst
                o.sort_by_key(|x| (!x.to_lowercase().ends_with(".epub"), x.clone()));
                let mut da = std::collections::HashSet::new();
                o.retain(|x| da.insert(x.rsplit_once('.').map(|y| y.0.to_lowercase()).unwrap_or_default()));
                Ok(json!(o))
            }
            // Nur PDF: Den Text darin liest die Oberfläche
            "roh" => {
                let p = Path::new(a.s("path")?);
                if p.extension().is_none_or(|e| !e.eq_ignore_ascii_case("pdf")) { bail!("Ungültige Daten"); }
                let d = std::fs::read(p).context("Datei kann nicht gelesen werden")?;
                if d.len() > 200_000_000 { bail!("Die Datei ist zu groß."); }
                Ok(json!(base64::Engine::encode(&base64::engine::general_purpose::STANDARD, d)))
            }
            // Ein eigenes Projekt vom Rechner, zum Beispiel der erste Band
            "projekt" => {
                let d = a.s("dir")?;
                let mut p = Project::open(Path::new(d)).context("In diesem Ordner liegt kein Projekt.")?;
                let s = p.collection_get("settings", "project");
                let b = Buch { titel: s["title"].as_str().unwrap_or("").into(), autor: s["author"].as_str().unwrap_or("").into(), sprache: s["lang"].as_str().unwrap_or("de").chars().take(2).collect(), kap: projekt_kapitel(&mut p)?.into_iter().map(|x| Kap { t: x.1, b: x.2.into_iter().flat_map(|s| s.1.into_iter().chain([SZENE.to_string()])).collect(), aus: false }).collect(), ..Default::default() };
                if b.kap.iter().map(Kap::worte).sum::<usize>() < 100 { bail!("In diesem Projekt steht noch kaum Text."); }
                self.einstellen(b, json!({"art": "mein", "quelle": format!("projekt:{d}")}), None)
            }
            "liste" => {
                // Nach einer besseren Messung die alten Steckbriefe einmal neu rechnen
                let mut l = self.regal_liste()?;
                let mut neu = false;
                if let Some(m) = l.as_object_mut() {
                    for (id, v) in m.iter_mut().filter(|(_, v)| v["mass"] != json!(MASS)) {
                        let Ok(k) = self.text_von(id) else { continue };
                        v["profil"] = serde_json::to_value(steckbrief(&k, v["sprache"].as_str().unwrap_or("de")))?;
                        v["mass"] = json!(MASS);
                        neu = true;
                    }
                }
                if neu { self.regal_schreiben(&l)?; }
                Ok(l)
            }
            "weg" => {
                let mut l = self.regal_liste()?;
                for i in a.ids("ids") {
                    if l.as_object_mut().and_then(|m| m.remove(&i)).is_some() { std::fs::remove_file(self.lager("Buecher")?.join(format!("{}.json", gueltig(&i)?))).ok(); }
                }
                self.regal_schreiben(&l)?;
                Ok(json!(true))
            }
            "aendern" => {
                let id = a.s("id")?;
                let mut l = self.regal_liste()?;
                if !l[id].is_object() { bail!("Dieses Buch steht nicht im Regal."); }
                for (k, v) in a.v("patch").as_object().into_iter().flatten().filter(|(k, _)| matches!(k.as_str(), "titel" | "autor" | "jahr" | "genre" | "sprache")) { l[id][k] = v.clone(); }
                if let Some(x) = a.list("aus") {
                    let mut k = self.text_von(id)?;
                    k.iter_mut().enumerate().for_each(|(i, c)| c.aus = x.contains(&i.to_string()));
                    if k.iter().all(|c| c.aus) { bail!("Mindestens ein Kapitel muss zählen."); }
                    write_file(&self.lager("Buecher")?.join(format!("{}.json", gueltig(id)?)), &serde_json::to_vec(&k)?)?;
                    l[id]["aus"] = json!(x.len());
                    l[id]["profil"] = serde_json::to_value(steckbrief(&k, l[id]["sprache"].as_str().unwrap_or("de")))?;
                }
                self.regal_schreiben(&l)?;
                let mut o = l[id].clone();
                o["id"] = json!(id);
                Ok(o)
            }
            "inhalt" => Ok(json!(self.text_von(a.s("id")?)?.iter().map(|k| json!({"t": k.t, "w": k.worte(), "aus": k.aus, "a": k.b.first().map(|x| x.chars().take(120).collect::<String>())})).collect::<Vec<_>>())),
            "kapitel" => { let k = self.text_von(a.s("id")?)?; Ok(json!(k.get(a.i("nr", 0).max(0) as usize).context("Dieses Kapitel gibt es nicht.")?)) }
            // Anfänge und Enden aller Kapitel, für die Galerie
            "raender" => {
                let mut o = vec![];
                for id in a.ids("ids").iter().take(30) {
                    let Ok(k) = self.text_von(id) else { continue };
                    let lang = self.regal_liste()?[id]["sprache"].as_str().unwrap_or("de").to_string();
                    for (i, c) in k.iter().enumerate().filter(|(_, c)| !c.aus && c.worte() >= 60) { o.push(rand_von(id, i, &c.t, &c.b, &lang)); }
                }
                Ok(json!(o))
            }
            "vorbilder" => Ok(serde_json::from_str(VORBILDER)?),
            "stellen" => self.stellen(a),
            _ => bail!("Unbekannter Befehl: buecher.{cmd}"),
        }
    }
    /// Stellen in Vergleichsbüchern, an denen ein Merkmal besonders deutlich ist.
    fn stellen(&self, a: &A) -> Result<Value> {
        let was = a.s("was")?;
        let hoch = a.0.get("hoch").and_then(|x| x.as_bool()).unwrap_or(true);
        let l = self.regal_liste()?;
        let mut o: Vec<(f64, Value)> = vec![];
        for id in a.ids("ids").iter().take(12) {
            let Ok(k) = self.text_von(id) else { continue };
            let lang = l[id]["sprache"].as_str().unwrap_or("de").to_string();
            let mut f: Vec<(usize, usize, usize)> = vec![];
            for (i, c) in k.iter().enumerate().filter(|(_, c)| !c.aus) {
                let (mut s, mut n) = (0, 0);
                for (j, b) in c.b.iter().enumerate() {
                    if b == SZENE { s = j + 1; n = 0; continue; }
                    n += b.split_whitespace().count();
                    if n >= 110 { if n < 420 { f.push((i, s, j + 1)); } s = j + 1; n = 0; }
                }
            }
            // Bei dicken Büchern genügt eine gleichmäßige Auswahl
            let st = f.len().div_ceil(160).max(1);
            let f: Vec<_> = f.into_iter().step_by(st).collect();
            let kern = std::thread::available_parallelism().map(|x| x.get()).unwrap_or(2).clamp(1, 6);
            let mut hier: Vec<(f64, Value)> = std::thread::scope(|sc| {
                let (k, lang) = (&k, &lang);
                let h: Vec<_> = f.chunks(f.len().div_ceil(kern).max(1)).map(|c| sc.spawn(move || c.iter().filter_map(|(i, s, e)| {
                    let b = &k[*i].b[*s..*e];
                    let z = profil(&[teil("", b, lang, false)], lang).z.get(was).copied()?;
                    Some((z, json!({"id": id, "nr": i, "von": s, "bis": e, "titel": k[*i].t, "wert": z, "text": b})))
                }).collect::<Vec<_>>())).collect();
                h.into_iter().flat_map(|x| x.join().unwrap_or_default()).collect()
            });
            hier.sort_by(|x, y| y.0.total_cmp(&x.0));
            if !hoch { hier.reverse(); }
            o.extend(hier.into_iter().take(4));
        }
        o.sort_by(|x, y| y.0.total_cmp(&x.0));
        if !hoch { o.reverse(); }
        // Reihum aus jedem Buch, damit nicht eines alles füllt
        let mut z: HashMap<String, usize> = HashMap::new();
        let mut v: Vec<(usize, usize, Value)> = o.into_iter().enumerate().map(|(i, x)| { let c = z.entry(x.1["id"].as_str().unwrap_or("").into()).or_default(); *c += 1; (*c, i, x.1) }).collect();
        v.sort_by_key(|x| (x.0, x.1));
        Ok(json!(v.into_iter().take(a.i("n", 6) as usize).map(|x| x.2).collect::<Vec<_>>()))
    }
    fn stueck(&self, t: &str, b: &[String], lang: &str) -> Arc<Teil> {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (b, lang).hash(&mut h);
        let h = h.finish();
        if let Some(x) = self.regal.stuecke.lock().unwrap_or_else(|e| e.into_inner()).get(&h) { return x.clone(); }
        let x = Arc::new(teil(t, b, lang, true));
        let mut g = self.regal.stuecke.lock().unwrap_or_else(|e| e.into_inner());
        if g.len() > 6000 { g.clear(); }
        g.insert(h, x.clone());
        x
    }
    pub(crate) fn vergleich(&self, cmd: &str, a: &A) -> Result<Value> {
        match cmd {
            // Steckbrief des eigenen Buchs, dazu die Zahlen jedes Kapitels und jeder Szene
            "mein" => {
                let (k, lang) = self.with(|p| Ok((projekt_kapitel(p)?, p.collection_get("settings", "project")["lang"].as_str().unwrap_or("de").to_string())))?;
                let mut teile = vec![];
                let mut sz = vec![];
                let mut kap = vec![];
                let mut rand = vec![];
                for (id, t, scenes) in &k {
                    let mut c = Teil { titel: t.clone(), ..Default::default() };
                    let mut roh: Vec<String> = vec![];
                    for (sid, b) in scenes {
                        let x = self.stueck("", b, &lang);
                        if x.w >= 60 { sz.push(json!({"id": sid, "kap": id, "w": x.w, "z": profil(std::slice::from_ref(&x), &lang).z})); }
                        c.plus(&x);
                        roh.extend(b.iter().cloned());
                    }
                    if c.w >= 60 { kap.push(json!({"id": id, "t": t, "w": c.w, "z": profil(std::slice::from_ref(&c), &lang).z})); if a.b("raender") { rand.push(rand_von("", 0, t, &roh, &lang)); if let Some(x) = rand.last_mut() { x["kap"] = json!(id); } } }
                    teile.push(c);
                }
                Ok(json!({"profil": profil(&teile, &lang), "kapitel": kap, "szenen": sz, "sprache": lang, "raender": rand}))
            }
            // Eine Kapitelseite des eigenen Buchs als reiner Text, zum Nebeneinanderlegen
            "text" => {
                let id = a.s("id")?;
                let k = self.with(|p| projekt_kapitel(p))?;
                let x = k.into_iter().find(|x| x.0 == id).context("Dieses Kapitel gibt es nicht.")?;
                let mut b = vec![];
                for (i, s) in x.2.into_iter().enumerate() { if i > 0 { b.push(SZENE.to_string()); } b.extend(s.1); }
                Ok(json!({"t": x.1, "b": b}))
            }
            // Freier Text, zum Beispiel eine Übung
            "messen" => {
                let b: Vec<String> = a.s("text")?.split('\n').map(str::trim).filter(|x| !x.is_empty()).map(String::from).collect();
                let lang = a.so("lang").unwrap_or("de");
                Ok(json!(profil(&[teil("", &b, lang, true)], lang)))
            }
            // Welche Sätze, Reden und Wörter färben? Bereiche je Absatz in UTF-16.
            "farben" => {
                let b: Vec<String> = a.ids("b");
                Ok(json!(suite_style::focus(&b, a.so("lang").unwrap_or("de"), a.s("was")?)))
            }
            _ => bail!("Unbekannter Befehl: vergleich.{cmd}"),
        }
    }
}
/// Anfang oder Ende eines Kapitels in ganzen Sätzen, rund `n` Wörter.
fn kuerzen(b: &[String], hinten: bool, n: usize) -> Vec<String> {
    let mut o: Vec<String> = vec![];
    let mut w = 0;
    let it: Box<dyn Iterator<Item = &String>> = if hinten { Box::new(b.iter().rev()) } else { Box::new(b.iter()) };
    for x in it.filter(|x| *x != SZENE) {
        if w >= n * 3 / 4 { break; }
        let mut s: Vec<&str> = suite_style::sentences(x).into_iter().map(|(a, e)| x[a..e].trim()).filter(|x| !x.is_empty()).collect();
        if s.is_empty() { s.push(x.trim()); }
        if hinten { s.reverse(); }
        let mut hier: Vec<&str> = vec![];
        for y in &s {
            let k = y.split_whitespace().count();
            if w > 0 && w + k > n + 25 { break; }
            hier.push(y);
            w += k;
            if w >= n { break; }
        }
        if hier.is_empty() { break; }
        let ganz = hier.len() == s.len();
        if hinten { hier.reverse(); }
        let t = hier.join(" ");
        o.push(if ganz { t } else if hinten { format!("… {t}") } else { format!("{t} …") });
        if !ganz { break; }
    }
    if hinten { o.reverse(); }
    o
}
fn rand_von(id: &str, nr: usize, t: &str, b: &[String], lang: &str) -> Value {
    let x: Vec<String> = b.iter().filter(|x| *x != SZENE).cloned().collect();
    let (f, l) = (x.first().cloned().unwrap_or_default(), x.last().cloned().unwrap_or_default());
    let art = |s: String| teil("", &[s], lang, false);
    json!({"id": id, "nr": nr, "t": t, "a": kuerzen(&x, false, 70), "e": kuerzen(&x, true, 70), "aa": art(f).anfang, "ea": art(l).ende})
}
type Szenen = Vec<(String, Vec<String>)>;
/// Manuskript als Kapitel mit Szenen: Kennung, Titel, Szenen mit Absätzen.
fn projekt_kapitel(p: &mut Project) -> Result<Vec<(String, String, Szenen)>> {
    let mut o: Vec<(String, String, Szenen)> = vec![];
    for (_, m) in p.manuscript(true)? {
        let g = |k: &str| m.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        match g("kind").as_str() {
            "scene" => {
                let n = p.scene_node(&g("id"))?;
                let mut b = vec![];
                for x in &n.content { if x.kind == "scene_break" { b.push(SZENE.to_string()); } else { b.extend(x.textblocks().iter().map(|y| y.plain()).chain(x.is_textblock().then(|| x.plain()).filter(|_| x.textblocks().is_empty())).filter(|s| !s.trim().is_empty())); } }
                if o.is_empty() { o.push((g("id"), g("title"), vec![])); }
                o.last_mut().unwrap().2.push((g("id"), b));
            }
            "manuscript" => {}
            _ => o.push((g("id"), g("title"), vec![])),
        }
    }
    o.retain(|x| x.2.iter().any(|s| !s.1.is_empty()));
    Ok(o)
}

#[cfg(test)]
mod tests {
    use super::*;
    const CSV: &str = "Text#,Type,Issued,Title,Language,Authors,Subjects,LoCC,Bookshelves\n1661,Text,2002,The Adventures of Sherlock Holmes,en,\"Doyle, Arthur Conan, 1859-1930\",\"Detective and mystery stories, English; Holmes, Sherlock (Fictitious character) -- Fiction\",PR,Detective Fiction\n2,Sound,2002,X,en,A,,,\n3,Text,2002,\"Effi Briest\nRoman\",de,\"Fontane, Theodor, 1819-1898\",German fiction,PT,\n4,Text,2002,Faust,en,\"Goethe, Johann Wolfgang von, 1749-1832; Unbekannt, Eva [Translator]\",Drama,PT,\n5,Text,2002,Alexanderplatz,de,\"Döblin, Alfred, 1878-1957\",Fiction,PT,\n6,Text,2002,Bienen,de,\"Alt, Otto, 1750-\",Bees,SF,\n7,Text,2002,Bild,en,\"Austen, Jane, 1775-1817; Thomson, Hugh, 1860-1990 [Illustrator]\",Love stories,PR,\n";
    #[test]
    fn katalog_und_rechte() {
        let k = katalog_lesen(CSV.as_bytes()).unwrap();
        assert_eq!(k.len(), 6);
        assert_eq!((k[0].a.as_str(), k[0].tot, k[0].g[0].as_str()), ("Arthur Conan Doyle", 1930, "krimi"));
        assert_eq!((k[1].t.as_str(), k[1].g[0].as_str()), ("Effi Briest Roman", "roman"));
        // Übersetzerin ohne Sterbejahr: nicht als frei ausgeben
        assert_eq!(frei(k[2].tot, 2026), None);
        assert_eq!((frei(k[3].tot, 2027), frei(k[3].tot, 2028)), (Some(false), Some(true)));
        assert_eq!((frei(k[4].tot, 2026), k[4].g[0].as_str()), (Some(true), "sach"));
        // Illustrationen lädt das Programm nicht, sie zählen nicht mit
        assert_eq!(k[5].tot, 1817);
    }
    #[test]
    fn beilagen_sind_ganz() {
        let s: Vec<Titel> = serde_json::from_str(SAMMLUNG).unwrap();
        let v: Vec<Value> = serde_json::from_str(VORBILDER).unwrap();
        assert!(s.len() > 300 && v.len() > 100, "{} {}", s.len(), v.len());
        assert!(v.iter().all(|x| x["profil"]["z"]["satz"].as_f64().unwrap_or(0.0) > 4.0));
        assert!(empfohlen().len() > 100);
    }
    #[test]
    fn raender() {
        let l: Vec<String> = (0..30).map(|i| format!("Satz {i} ist hier zu Ende.")).collect();
        let b = vec![l.join(" ")];
        let (a, e) = (kuerzen(&b, false, 40), kuerzen(&b, true, 40));
        assert!(a[0].starts_with("Satz 0") && a[0].ends_with("Ende. …"), "{a:?}");
        assert!(e[0].starts_with("… Satz") && e[0].ends_with("Ende."), "{e:?}");
    }
}
