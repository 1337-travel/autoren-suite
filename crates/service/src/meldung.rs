//! Metadaten für den Buchhandel: ONIX 3.0 (VLB und Großhandel), Begleitzettel für die Deutsche Nationalbibliothek,
//! Angaben zur Barrierefreiheit und der Nachweis zur Ausnahme für Kleinstunternehmen.
use crate::{write_file, App, A};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::path::Path;
use suite_core::book::Book;
use suite_core::Node;
use suite_typeset::layout::{self, Layout};

fn x(s: &str) -> String {
    s.chars().filter(|c| *c >= ' ' || *c == '\n').collect::<String>().replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
/// ISO 639-2/B, wie ONIX es verlangt
fn iso(l: &str) -> &'static str {
    match l.split('-').next().unwrap_or("") {
        "de" => "ger", "en" => "eng", "fr" => "fre", "es" => "spa", "it" => "ita", "pt" => "por", "nl" => "dut", "sv" => "swe", "da" => "dan", "nb" => "nob", "fi" => "fin", "pl" => "pol", "cs" => "cze", "sk" => "slo", "hu" => "hun", "ro" => "rum", "hr" => "hrv", "sl" => "slv", "tr" => "tur", "el" => "gre", "ru" => "rus", "uk" => "ukr", "bg" => "bul", "ar" => "ara", "he" => "heb",
        _ => "und",
    }
}
pub(crate) fn isbn13(s: &str) -> Option<String> {
    let d: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
    if d.len() != 13 || !(d.starts_with("978") || d.starts_with("979")) {
        return None;
    }
    let sum: u32 = d.bytes().enumerate().map(|(i, c)| (c - b'0') as u32 * if i % 2 == 0 { 1 } else { 3 }).sum();
    (sum % 10 == 0).then_some(d)
}
fn price(v: &Value) -> Option<String> {
    let s = match v { Value::String(s) => s.trim().replace(',', "."), Value::Number(n) => n.to_string(), _ => return None };
    s.parse::<f64>().ok().filter(|p| *p > 0.0 && *p < 100_000.0).map(|p| format!("{p:.2}"))
}
/// Bilder im Buch: (alle, mit Beschreibung, nur Schmuck)
pub(crate) fn images(b: &Book) -> (usize, usize, usize) {
    let mut o = (0, 0, 0);
    for u in &b.units {
        u.node.walk(&mut |n| {
            if n.kind == "image" {
                o.0 += 1;
                if n.attr_b("decorative") { o.2 += 1 } else if !n.attr("alt").trim().is_empty() { o.1 += 1 }
            }
        });
    }
    o
}
struct Product {
    isbn: String,
    form: &'static str,
    detail: Vec<&'static str>,
    /// Größe in mm: Breite, Höhe, Rücken
    size: Option<(f64, f64, Option<f64>)>,
    pages: u32,
    price: Option<String>,
    subtitle: String,
    ebook: bool,
    name: String,
    /// Kennungen der anderen Ausgaben
    others: Vec<(String, bool)>,
}
struct Facts<'a> {
    b: &'a Book,
    m: &'a Value,
    now: String,
}
impl Facts<'_> {
    fn g(&self, k: &str) -> String {
        self.m[k].as_str().unwrap_or("").trim().to_string()
    }
    fn product(&self, p: &Product) -> String {
        let b = self.b;
        let mut o = String::from("<Product>\n");
        let date: String = self.g("date").chars().filter(|c| c.is_ascii_digit()).collect();
        let today: String = self.now[..10].chars().filter(|c| c.is_ascii_digit()).collect();
        let out = date.len() == 8 && date <= today;
        o.push_str(&format!("<RecordReference>autoren-suite.{}</RecordReference>\n<NotificationType>{}</NotificationType>\n<ProductIdentifier><ProductIDType>15</ProductIDType><IDValue>{}</IDValue></ProductIdentifier>\n", p.isbn, if out { "03" } else { "02" }, p.isbn));
        o.push_str(&format!("<DescriptiveDetail>\n<ProductComposition>00</ProductComposition>\n<ProductForm>{}</ProductForm>\n", p.form));
        for d in &p.detail {
            o.push_str(&format!("<ProductFormDetail>{d}</ProductFormDetail>\n"));
        }
        if p.ebook {
            for (c, t) in self.access(p.detail.contains(&"E201")) {
                o.push_str(&format!("<ProductFormFeature><ProductFormFeatureType>09</ProductFormFeatureType><ProductFormFeatureValue>{c}</ProductFormFeatureValue>{}</ProductFormFeature>\n", if t.is_empty() { String::new() } else { format!("<ProductFormFeatureDescription>{}</ProductFormFeatureDescription>", x(&t)) }));
            }
        }
        o.push_str("<PrimaryContentType>10</PrimaryContentType>\n");
        if let Some((w, h, s)) = p.size {
            for (t, v) in [("01", Some(h)), ("02", Some(w)), ("03", s)] {
                if let Some(v) = v {
                    o.push_str(&format!("<Measure><MeasureType>{t}</MeasureType><Measurement>{v:.1}</Measurement><MeasureUnitCode>mm</MeasureUnitCode></Measure>\n"));
                }
            }
        }
        if p.ebook {
            o.push_str(&format!("<EpubTechnicalProtection>{}</EpubTechnicalProtection>\n", match self.g("drm").as_str() { "wasserzeichen" => "02", "hart" => "01", _ => "00" }));
        }
        if !self.g("series").is_empty() {
            let nr = self.g("series_nr");
            o.push_str(&format!("<Collection><CollectionType>10</CollectionType><TitleDetail><TitleType>01</TitleType><TitleElement><SequenceNumber>1</SequenceNumber><TitleElementLevel>02</TitleElementLevel>{}<TitleText>{}</TitleText></TitleElement></TitleDetail></Collection>\n", if nr.is_empty() { String::new() } else { format!("<PartNumber>{}</PartNumber>", x(&nr)) }, x(&self.g("series"))));
        } else {
            o.push_str("<NoCollection/>\n");
        }
        o.push_str(&format!("<TitleDetail><TitleType>01</TitleType><TitleElement><SequenceNumber>1</SequenceNumber><TitleElementLevel>01</TitleElementLevel><TitleText>{}</TitleText>{}</TitleElement></TitleDetail>\n", x(&b.title), if p.subtitle.is_empty() { String::new() } else { format!("<Subtitle>{}</Subtitle>", x(&p.subtitle)) }));
        let mut nr = 0;
        for (role, names) in [("A01", b.author.clone()), ("A12", self.g("illustrator")), ("B06", self.g("translator")), ("B01", self.g("editor"))] {
            for n in names.split(&[';', '&'][..]).flat_map(|s| s.split(" und ")).map(str::trim).filter(|s| !s.is_empty()) {
                nr += 1;
                let mut ids = String::new();
                if role == "A01" && nr == 1 {
                    for (t, k) in [("16", "isni"), ("21", "orcid")] {
                        let v: String = self.g(k).chars().filter(|c| c.is_ascii_alphanumeric()).collect();
                        if v.len() == 16 {
                            ids.push_str(&format!("<NameIdentifier><NameIDType>{t}</NameIDType><IDValue>{v}</IDValue></NameIdentifier>"));
                        }
                    }
                }
                let (first, last) = n.rsplit_once(' ').unwrap_or(("", n));
                let bio = if role == "A01" && nr == 1 && !self.g("bio").is_empty() { format!("<BiographicalNote textformat=\"06\">{}</BiographicalNote>", x(&self.g("bio"))) } else { String::new() };
                o.push_str(&format!("<Contributor><SequenceNumber>{nr}</SequenceNumber><ContributorRole>{role}</ContributorRole>{ids}<PersonName>{}</PersonName>{}{}<KeyNames>{}</KeyNames>{bio}</Contributor>\n", x(n), if first.is_empty() { String::new() } else { format!("<PersonNameInverted>{}, {}</PersonNameInverted>", x(last), x(first)) }, if first.is_empty() { String::new() } else { format!("<NamesBeforeKey>{}</NamesBeforeKey>", x(first)) }, x(last)));
            }
        }
        if nr == 0 {
            o.push_str("<NoContributor/>\n");
        }
        let ed = self.g("edition");
        if let Ok(n) = ed.parse::<u32>() {
            if n > 0 {
                o.push_str(&format!("<EditionNumber>{n}</EditionNumber>\n"));
            }
        }
        o.push_str(&format!("<Language><LanguageRole>01</LanguageRole><LanguageCode>{}</LanguageCode></Language>\n", iso(&b.lang)));
        let from = self.g("orig_lang");
        if !from.is_empty() && iso(&from) != "und" {
            o.push_str(&format!("<Language><LanguageRole>02</LanguageRole><LanguageCode>{}</LanguageCode></Language>\n", iso(&from)));
        }
        if p.pages > 0 {
            o.push_str(&format!("<Extent><ExtentType>{}</ExtentType><ExtentValue>{}</ExtentValue><ExtentUnit>03</ExtentUnit></Extent>\n", if p.ebook { "08" } else { "00" }, p.pages));
        }
        let wgs: String = self.g("wgs").chars().filter(|c| c.is_ascii_digit()).collect();
        let mut main = true;
        for t in self.g("thema").split([',', ';', ' ']).map(str::trim).filter(|s| !s.is_empty()) {
            o.push_str(&format!("<Subject>{}<SubjectSchemeIdentifier>93</SubjectSchemeIdentifier><SubjectCode>{}</SubjectCode></Subject>\n", if main { "<MainSubject/>" } else { "" }, x(&t.to_uppercase())));
            main = false;
        }
        if wgs.len() >= 3 {
            // Erste Ziffer: 1 Hardcover, 2 Taschenbuch, 9 E-Book
            let code = if wgs.len() == 4 { wgs } else { format!("{}{wgs}", if p.ebook { 9 } else if p.form == "BB" { 1 } else { 2 }) };
            o.push_str(&format!("<Subject><SubjectSchemeIdentifier>26</SubjectSchemeIdentifier><SubjectSchemeVersion>2.0</SubjectSchemeVersion><SubjectCode>{code}</SubjectCode></Subject>\n"));
        }
        let kw: Vec<String> = self.g("keywords").split([',', ';']).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        if !kw.is_empty() {
            o.push_str(&format!("<Subject><SubjectSchemeIdentifier>20</SubjectSchemeIdentifier><SubjectHeadingText>{}</SubjectHeadingText></Subject>\n", x(&kw.join("; "))));
        }
        let (a, z) = (self.g("age_from"), self.g("age_to"));
        o.push_str(&format!("<Audience><AudienceCodeType>01</AudienceCodeType><AudienceCodeValue>{}</AudienceCodeValue></Audience>\n", if a.parse::<u32>().is_ok_and(|n| n < 16) { "02" } else { "01" }));
        if a.parse::<u32>().is_ok() {
            o.push_str(&format!("<AudienceRange><AudienceRangeQualifier>17</AudienceRangeQualifier><AudienceRangePrecision>03</AudienceRangePrecision><AudienceRangeValue>{a}</AudienceRangeValue>{}</AudienceRange>\n", if z.parse::<u32>().is_ok() { format!("<AudienceRangePrecision>04</AudienceRangePrecision><AudienceRangeValue>{z}</AudienceRangeValue>") } else { String::new() }));
        }
        o.push_str("</DescriptiveDetail>\n");
        let short = self.g("short");
        if !short.is_empty() || !b.description.trim().is_empty() {
            o.push_str("<CollateralDetail>\n");
            for (t, v) in [("02", short.chars().take(350).collect::<String>()), ("03", b.description.trim().to_string())] {
                if !v.is_empty() {
                    o.push_str(&format!("<TextContent><TextType>{t}</TextType><ContentAudience>00</ContentAudience><Text textformat=\"06\">{}</Text></TextContent>\n", x(&v)));
                }
            }
            o.push_str("</CollateralDetail>\n");
        }
        let house = if b.publisher.is_empty() { &b.author } else { &b.publisher };
        o.push_str(&format!("<PublishingDetail>\n<Imprint><ImprintName>{0}</ImprintName></Imprint>\n<Publisher><PublishingRole>01</PublishingRole><PublisherName>{0}</PublisherName></Publisher>\n", x(house)));
        if !self.g("city").is_empty() {
            o.push_str(&format!("<CityOfPublication>{}</CityOfPublication>\n", x(&self.g("city"))));
        }
        o.push_str(&format!("<CountryOfPublication>{}</CountryOfPublication>\n<PublishingStatus>{}</PublishingStatus>\n", self.country(), if out { "04" } else { "02" }));
        if date.len() == 8 {
            o.push_str(&format!("<PublishingDate><PublishingDateRole>01</PublishingDateRole><Date dateformat=\"00\">{date}</Date></PublishingDate>\n"));
        }
        o.push_str("<SalesRights><SalesRightsType>01</SalesRightsType><Territory><RegionsIncluded>WORLD</RegionsIncluded></Territory></SalesRights>\n</PublishingDetail>\n");
        if !p.others.is_empty() {
            o.push_str("<RelatedMaterial>\n");
            for (isbn, ebook) in &p.others {
                // 13: E-Book zum gedruckten Buch, 27: elektronische Fassung, 06: andere Ausgabe
                let c = if p.ebook && !*ebook { "13" } else if !p.ebook && *ebook { "27" } else { "06" };
                o.push_str(&format!("<RelatedProduct><ProductRelationCode>{c}</ProductRelationCode><ProductIdentifier><ProductIDType>15</ProductIDType><IDValue>{isbn}</IDValue></ProductIdentifier></RelatedProduct>\n"));
            }
            o.push_str("</RelatedMaterial>\n");
        }
        let supplier = if self.g("supplier").is_empty() { house.clone() } else { self.g("supplier") };
        o.push_str(&format!("<ProductSupply>\n<SupplyDetail><Supplier><SupplierRole>01</SupplierRole><SupplierName>{}</SupplierName></Supplier><ProductAvailability>{}</ProductAvailability>", x(&supplier), if out { "20" } else { "10" }));
        match &p.price {
            Some(v) => {
                let gross: f64 = v.parse().unwrap_or(0.0);
                let net = (gross / 1.07 * 100.0).round() / 100.0;
                o.push_str(&format!("<Price><PriceType>04</PriceType><PriceAmount>{v}</PriceAmount><Tax><TaxType>01</TaxType><TaxRateCode>R</TaxRateCode><TaxRatePercent>7</TaxRatePercent><TaxableAmount>{net:.2}</TaxableAmount><TaxAmount>{:.2}</TaxAmount></Tax><CurrencyCode>EUR</CurrencyCode><Territory><CountriesIncluded>DE</CountriesIncluded></Territory></Price>", gross - net));
                let at = price(&self.m[if p.ebook { "price_ebook_at" } else { "price_print_at" }]);
                if let Some(a) = at {
                    o.push_str(&format!("<Price><PriceType>04</PriceType><PriceAmount>{a}</PriceAmount><CurrencyCode>EUR</CurrencyCode><Territory><CountriesIncluded>AT</CountriesIncluded></Territory></Price>"));
                }
            }
            None => o.push_str("<UnpricedItemType>02</UnpricedItemType>"),
        }
        o.push_str("</SupplyDetail>\n</ProductSupply>\n</Product>\n");
        o
    }
    fn country(&self) -> String {
        let c = self.g("country");
        if c.len() == 2 { c.to_uppercase() } else { "DE".into() }
    }
    /// Merkmale der Barrierefreiheit nach ONIX-Liste 196: genau das, was unsere E-Books wirklich enthalten.
    fn access(&self, fixed: bool) -> Vec<(&'static str, String)> {
        let (all, alt, deco) = images(self.b);
        let covered = alt + deco >= all;
        let index = self.b.units.iter().any(|u| { let mut f = false; u.node.walk(&mut |n| f |= n.kind == "index_mark"); f });
        let mut v: Vec<(&str, String)> = vec![];
        if covered && !fixed {
            v.extend([("04", String::new()), ("81", String::new()), ("85", String::new())]);
        }
        v.extend([("11", String::new()), ("13", String::new())]);
        if index {
            v.push(("12", String::new()));
        }
        if all > deco && covered {
            v.push(("14", String::new()));
        }
        v.extend([("22", String::new()), ("29", String::new()), ("30", String::new())]);
        if !fixed {
            v.extend([("10", String::new()), ("36", String::new())]);
            if covered {
                v.push(("52", String::new()));
            }
        }
        match self.g("bfsg").as_str() {
            "klein" => v.push(("75", String::new())),
            "last" => v.push(("76", String::new())),
            _ => {}
        }
        if !self.g("mail").is_empty() {
            v.push(("99", self.g("mail")));
        }
        let de = self.b.lang.starts_with("de");
        v.push(("00", if fixed {
            if de { "Bilderbuch mit festen Seiten. Text und Bildbeschreibungen lassen sich vorlesen, die Schrift lässt sich nicht ändern." } else { "Fixed-layout picture book. Text and image descriptions can be read aloud, the type cannot be changed." }
        } else if !covered {
            if de { "Der Text lässt sich vorlesen und in der Darstellung anpassen. Einigen Bildern fehlt eine Beschreibung." } else { "The text can be read aloud and adjusted. Some images lack a description." }
        } else if de {
            "Navigation über Inhaltsverzeichnis und Überschriften, logische Lesereihenfolge, anpassbare Darstellung, Beschreibungen für alle Bilder."
        } else {
            "Navigation by table of contents and headings, logical reading order, adjustable display, descriptions for all images."
        }.to_string()));
        v
    }
}
impl App {
    pub(crate) fn meldung(&self, cmd: &str, a: &A) -> Result<Value> {
        let (m, eb, saved) = self.with(|p| Ok((p.collection_get("settings", "meldung"), p.collection_get("settings", "ebook"), p.collection_get("settings", "layout"))))?;
        let b = self.with(|p| Book::compile(p, None, true))?;
        let now = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
        let f = Facts { b: &b, m: &m, now: now.clone() };
        let l: Layout = a.0.get("layout").map(|v| serde_json::from_value(v.clone())).transpose().context("Ungültige Layoutangaben")?.unwrap_or_default();
        let fixed = !eb["fest"].as_str().unwrap_or("").is_empty();
        // Welche Ausgaben gibt es?
        let mut list: Vec<Product> = vec![];
        let hard = l.binding == "hardcover";
        let total = saved["seiten"].as_u64().unwrap_or(0) as u32;
        let bands = l.bands.len() > 1;
        let mut miss: Vec<(&str, String)> = vec![];
        let print = |isbn: String, pages: u32, sub: String, name: String| Product { isbn, form: if hard { "BB" } else { "BC" }, detail: vec![], size: Some((l.width, l.height, if pages > 0 { layout::spine(&l, pages) } else { None })), pages, price: price(&m["price_print"]), subtitle: sub, ebook: false, name, others: vec![] };
        if m["no_print"] != json!(true) {
            if bands {
                for (i, x) in l.bands.iter().enumerate() {
                    let pg = saved["baende"][i].as_u64().unwrap_or(0) as u32;
                    let name = format!("Band {}", i + 1);
                    match isbn13(&x.isbn) {
                        Some(n) => list.push(print(n, pg, if x.title.is_empty() { name.clone() } else { format!("{name}: {}", x.title) }, name)),
                        None => miss.push(("fehler", if x.isbn.trim().is_empty() { format!("{name} hat noch keine ISBN.") } else { format!("Die ISBN von {name} ist ungültig.") })),
                    }
                }
            } else {
                match isbn13(&b.isbn) {
                    Some(n) => list.push(print(n, total, b.subtitle.clone(), if hard { "Hardcover".into() } else { "Taschenbuch".into() })),
                    None => miss.push(("fehler", if b.isbn.trim().is_empty() { "Das gedruckte Buch hat noch keine ISBN.".into() } else { "Die ISBN des gedruckten Buchs ist ungültig.".to_string() })),
                }
            }
        }
        if m["no_ebook"] != json!(true) {
            let i = eb["isbn"].as_str().unwrap_or("");
            match isbn13(i) {
                Some(n) => list.push(Product { isbn: n, form: "ED", detail: vec!["E101", if fixed { "E201" } else { "E200" }], size: None, pages: total, price: price(&m["price_ebook"]), subtitle: b.subtitle.clone(), ebook: true, name: "E-Book".into(), others: vec![] }),
                None => miss.push(("fehler", if i.trim().is_empty() { "Das E-Book hat noch keine ISBN.".into() } else { "Die ISBN des E-Books ist ungültig.".to_string() })),
            }
        }
        for i in 1..list.len() {
            if list[..i].iter().any(|p| p.isbn == list[i].isbn) {
                miss.push(("fehler", "Jede Ausgabe braucht ihre eigene ISBN, eine kommt doppelt vor.".into()));
            }
        }
        let ids: Vec<(String, bool)> = list.iter().map(|p| (p.isbn.clone(), p.ebook)).collect();
        for p in &mut list {
            p.others = ids.iter().filter(|x| x.0 != p.isbn).cloned().collect();
        }
        for (k, t) in [("date", "Das Erscheinungsdatum fehlt."), ("wgs", "Die Warengruppe fehlt. Ohne sie wird das Buch im Handel kaum gefunden."), ("thema", "Die Thema-Kategorie fehlt, zum Beispiel FBA für Gegenwartsliteratur."), ("keywords", "Schlagwörter fehlen."), ("short", "Die Kurzbeschreibung fehlt.")] {
            if f.g(k).is_empty() {
                miss.push(("warnung", t.into()));
            }
        }
        if b.author.is_empty() {
            miss.push(("fehler", "Es ist keine Autorin und kein Autor eingetragen.".into()));
        }
        if b.description.trim().is_empty() {
            miss.push(("warnung", "Der Beschreibungstext fehlt (Einstellungen, Angaben zum Buch).".into()));
        }
        if f.g("isni").is_empty() && f.g("orcid").is_empty() {
            miss.push(("ok", "Eine ISNI oder ORCID ist freiwillig. Das VLB verlangt sie nur für die Gold-Stufe.".into()));
        }
        for p in &list {
            if p.price.is_none() {
                miss.push(("warnung", format!("{}: Der Preis fehlt.", p.name)));
            }
        }
        let (all, alt, deco) = images(&b);
        match cmd {
            "check" => Ok(json!({"checks": miss, "products": list.iter().map(|p| json!({"name": p.name, "isbn": p.isbn, "pages": p.pages, "price": p.price})).collect::<Vec<_>>(), "images": {"all": all, "alt": alt, "deco": deco}, "fixed": fixed, "features": f.access(fixed)})),
            "onix" => {
                if list.is_empty() {
                    bail!("Für eine ONIX-Datei braucht mindestens eine Ausgabe eine gültige ISBN.");
                }
                let house = if b.publisher.is_empty() { b.author.clone() } else { b.publisher.clone() };
                let mut o = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<ONIXMessage release=\"3.0\" xmlns=\"http://ns.editeur.org/onix/3.0/reference\">\n<Header><Sender><SenderName>{}</SenderName>{}</Sender><SentDateTime>{}</SentDateTime></Header>\n", x(&house), if f.g("mail").is_empty() { String::new() } else { format!("<EmailAddress>{}</EmailAddress>", x(&f.g("mail"))) }, now.replace(['-', ':'], ""));
                for p in &list {
                    o.push_str(&f.product(p));
                }
                o.push_str("</ONIXMessage>\n");
                let p = Path::new(a.s("path")?);
                write_file(p, o.as_bytes())?;
                Ok(json!({"path": p, "products": list.len()}))
            }
            // Begleitzettel mit allen Angaben, die das Formular der Nationalbibliothek abfragt
            "dnb" => {
                let dir = Path::new(a.s("dir")?).join(format!("DNB {}", crate::export::slug(&b.title)));
                std::fs::create_dir_all(&dir)?;
                let e = list.iter().find(|p| p.ebook);
                let mut t = String::new();
                let mut row = |k: &str, v: &str| if !v.trim().is_empty() { t.push_str(&format!("{k}: {}\r\n", v.trim())) };
                row("Titel", &b.title);
                row("Untertitel", &b.subtitle);
                row("Verfasser", &b.author);
                row("Übersetzung", &f.g("translator"));
                row("Illustration", &f.g("illustrator"));
                row("Verlag oder Selbstverlag", if b.publisher.is_empty() { &b.author } else { &b.publisher });
                row("Ort", &f.g("city"));
                row("Erscheinungsdatum", &f.g("date"));
                row("Auflage", &f.g("edition"));
                row("Sprache", iso(&b.lang));
                row("ISBN des E-Books", e.map(|p| p.isbn.as_str()).unwrap_or(""));
                for p in list.iter().filter(|p| !p.ebook) {
                    row(&format!("ISBN der gedruckten Ausgabe ({})", p.name), &p.isbn);
                }
                row("Reihe", &[f.g("series"), f.g("series_nr")].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(", "));
                row("Schlagwörter", &f.g("keywords"));
                row("Beschreibung", &b.description);
                let head = "Angaben für die Ablieferung bei der Deutschen Nationalbibliothek\r\n\r\nE-Book: Die Dateien in diesem Ordner über das Webformular abliefern (www.dnb.de/netzpublikationen, vorher einmal registrieren). Gibt es EPUB und PDF, werden beide abgeliefert. Kindle-Dateien nimmt die DNB nicht an.\r\nGedrucktes Buch: zwei Exemplare unverlangt und kostenfrei an die DNB schicken, aus Berlin, Brandenburg, Mecklenburg-Vorpommern, Nordrhein-Westfalen, Sachsen, Sachsen-Anhalt und Thüringen nach Leipzig, aus den übrigen Ländern nach Frankfurt am Main. Dazu kommt das Pflichtexemplar deiner Landesbibliothek.\r\nManche Dienstleister liefern für dich ab. Frag dort nach, bevor du doppelt lieferst.\r\n\r\n";
                write_file(&dir.join("Angaben für das Formular.txt"), format!("\u{feff}{head}{t}").as_bytes())?;
                Ok(json!({"dir": dir}))
            }
            // Word-Dokument zum Unterschreiben und Ablegen
            "bfsg" => {
                let head = |t: &str| Node::new("heading").with("level", 2).children(vec![Node::text(t)]);
                let who = if b.publisher.is_empty() { &b.author } else { &b.publisher };
                let kind = f.g("bfsg");
                let mut v = vec![Node::para(&format!("Buch: {}{}", b.title, list.iter().find(|p| p.ebook).map(|p| format!(", ISBN {}", p.isbn)).unwrap_or_default())), Node::para(&format!("Anbieter: {who}")), Node::para(&format!("Stand: {}", chrono::Local::now().format("%d.%m.%Y")))];
                if kind == "klein" {
                    v.push(head("Ausnahme für Kleinstunternehmen"));
                    v.push(Node::para("Der Anbieter ist ein Kleinstunternehmen im Sinne von § 2 Nummer 17 des Barrierefreiheitsstärkungsgesetzes (BFSG) und erbringt eine Dienstleistung. Nach § 3 Absatz 3 BFSG gelten die Anforderungen des Gesetzes für ihn deshalb nicht."));
                    v.push(Node::para(&format!("Beschäftigte Personen (Grenze: weniger als 10): {}", if f.g("staff").is_empty() { "________" } else { &m["staff"].as_str().unwrap_or("") })));
                    v.push(Node::para(&format!("Jahresumsatz oder Jahresbilanzsumme (Grenze: höchstens 2 Millionen Euro): {}", if f.g("turnover").is_empty() { "________" } else { &m["turnover"].as_str().unwrap_or("") })));
                    v.push(Node::para("Belege, zum Beispiel der letzte Steuerbescheid oder die Einnahmenüberschussrechnung, liegen bei."));
                } else {
                    v.push(head("Keine Ausnahme in Anspruch genommen"));
                    v.push(Node::para("Das E-Book wird barrierefrei angeboten. Die Merkmale stehen unten."));
                }
                v.push(head("Merkmale des E-Books"));
                let names = |c: &str| match c { "04" => "Erfüllt nach eigener Angabe EPUB Accessibility 1.1", "81" => "Grundlage: WCAG 2.1", "85" => "WCAG-Stufe AA", "11" => "Navigation über das Inhaltsverzeichnis", "12" => "Navigation über das Register", "13" => "Eine logische Lesereihenfolge", "14" => "Kurze Beschreibungen für alle Bilder", "22" => "Sprache des Textes und fremdsprachiger Stellen ist gekennzeichnet", "29" => "Sprung zum nächsten und vorigen Abschnitt", "30" => "ARIA-Rollen", "10" => "Keine Bedienungshilfe wird unterdrückt", "36" => "Die Darstellung des Textes ist frei anpassbar", "52" => "Vollständig ohne Sehen lesbar", _ => "" }.to_string();
                let items: Vec<Node> = f.access(fixed).iter().map(|c| names(c.0)).filter(|s| !s.is_empty()).map(|s| Node::new("list_item").children(vec![Node::para(&s)])).collect();
                v.push(Node::new("bullet_list").children(items));
                v.push(Node::para(&format!("Bilder: {all}, davon mit Beschreibung: {alt}, nur Schmuck: {deco}.")));
                v.push(head("Unterschrift"));
                v.push(Node::para("Ort, Datum, Name: ________________________________"));
                v.push(Node::para("Dieses Blatt ist eine Hilfe zum Dokumentieren und keine Rechtsberatung."));
                let mut e = b.clone();
                e.title = "Nachweis zur Barrierefreiheit (BFSG)".into();
                (e.subtitle, e.author) = Default::default();
                e.media.clear();
                e.comments.clear();
                e.units = vec![suite_core::book::Unit { id: "bfsg".into(), kind: "scene".into(), title: String::new(), synopsis: String::new(), depth: 0, number: 0, node: Node::doc(v), meta: Default::default() }];
                let o = suite_docx::Opts { layout: "expose".into(), track: false, anchors: false, export_id: String::new(), scene_sep: "* * *".into(), chapter_titles: true, zotero: false };
                write_file(Path::new(a.s("path")?), &suite_docx::write(&e, &o)?)?;
                Ok(json!({"path": a.s("path")?}))
            }
            _ => bail!("Unbekannter Befehl: meta.{cmd}"),
        }
    }
}
