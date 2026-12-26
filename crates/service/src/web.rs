//! Netzzugriffe. Alle passieren nur auf ausdrücklichen Wunsch des Nutzers.
use crate::{App, A};
use anyhow::{anyhow, bail, Context, Result};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde_json::{json, Value};
use std::time::Duration;

fn agent(secs: u64) -> ureq::Agent {
    crate::web::net().timeout_global(Some(Duration::from_secs(secs))).user_agent("Mozilla/5.0 (Autoren-Suite)").build().into()
}
/// Verbindungen mit dem Zertifikatsspeicher des Betriebssystems, damit auch Virenscanner und Firmennetze funktionieren.
pub(crate) fn net() -> ureq::config::ConfigBuilder<ureq::typestate::AgentScope> {
    ureq::Agent::config_builder().tls_config(ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
}
pub(crate) fn get(u: &str, max: u64) -> Result<(String, Vec<u8>)> {
    let mut r = agent(25).get(u).call().map_err(|e| anyhow!("Seite nicht erreichbar: {e}"))?;
    let ct = r.headers().get("content-type").and_then(|c| c.to_str().ok()).unwrap_or("").to_string();
    let b = r.body_mut().with_config().limit(max).read_to_vec().context("Seite ist zu groß oder abgebrochen")?;
    Ok((ct, b))
}
fn decode(ct: &str, b: &[u8]) -> String {
    let head = String::from_utf8_lossy(&b[..b.len().min(2048)]).to_lowercase();
    if ct.to_lowercase().contains("8859-1") || ct.to_lowercase().contains("1252") || head.contains("iso-8859-1") || head.contains("windows-1252") {
        return b.iter().map(|c| *c as char).collect();
    }
    String::from_utf8_lossy(b).into_owned()
}
/// Liegt der Rechner im eigenen Netz? Eine fremde Seite darf uns nicht dorthin schicken.
pub(crate) fn private(u: &url::Url) -> bool {
    use std::net::{IpAddr, ToSocketAddrs};
    let Some(h) = u.host_str() else { return true };
    let Ok(a) = (h.trim_matches(['[', ']']), u.port_or_known_default().unwrap_or(80)).to_socket_addrs() else { return false };
    a.into_iter().any(|s| match s.ip() {
        IpAddr::V4(i) => i.is_loopback() || i.is_private() || i.is_link_local() || i.is_unspecified() || i.is_broadcast(),
        IpAddr::V6(i) => i.is_loopback() || i.is_unspecified() || (i.segments()[0] & 0xfe00) == 0xfc00 || (i.segments()[0] & 0xffc0) == 0xfe80 || i.to_ipv4_mapped().is_some_and(|v| v.is_loopback() || v.is_private() || v.is_link_local()),
    })
}
/// Eine Seite als eine einzige Datei: Bilder, Schriften und Gestaltung eingebettet, Skripte und Formulare entfernt.
struct Archive {
    home: Option<String>,
    left: usize,
    bytes: usize,
    until: std::time::Instant,
    cache: std::collections::HashMap<String, Option<(String, Vec<u8>)>>,
    missed: usize,
}
impl Archive {
    fn load(&mut self, u: &url::Url) -> Option<(String, Vec<u8>)> {
        if let Some(x) = self.cache.get(u.as_str()) {
            return x.clone();
        }
        if self.left == 0 || self.bytes == 0 || std::time::Instant::now() > self.until {
            self.missed += 1;
            return None;
        }
        self.left -= 1;
        let r = self.fetch(u.clone());
        match &r {
            Some(x) => self.bytes = self.bytes.saturating_sub(x.1.len()),
            None => self.missed += 1,
        }
        self.cache.insert(u.to_string(), r.clone());
        r
    }
    fn fetch(&self, mut u: url::Url) -> Option<(String, Vec<u8>)> {
        let ag: ureq::Agent = crate::web::net().timeout_global(Some(Duration::from_secs(12))).max_redirects(0).max_redirects_will_error(false).user_agent("Mozilla/5.0 (Autoren-Suite)").build().into();
        for _ in 0..5 {
            if !matches!(u.scheme(), "http" | "https") || (private(&u) && u.host_str() != self.home.as_deref()) {
                return None;
            }
            let mut r = ag.get(u.as_str()).call().ok()?;
            if r.status().is_redirection() {
                u = u.join(r.headers().get("location")?.to_str().ok()?).ok()?;
                continue;
            }
            let ct = r.headers().get("content-type").and_then(|c| c.to_str().ok()).unwrap_or("").to_string();
            return Some((ct, r.body_mut().with_config().limit((self.bytes as u64).min(12_000_000)).read_to_vec().ok()?));
        }
        None
    }
    fn data(&mut self, u: &url::Url) -> Option<String> {
        let (ct, b) = self.load(u)?;
        let mut mime = ct.split(';').next().unwrap_or("").trim().to_lowercase();
        if !(mime.starts_with("image/") || mime.starts_with("font/") || mime.contains("font")) {
            // Manche Server nennen Schriften und Bilder nur „octet-stream“
            mime = match u.path().rsplit('.').next().unwrap_or("") {
                "woff2" => "font/woff2", "woff" => "font/woff", "ttf" => "font/ttf", "otf" => "font/otf",
                "png" => "image/png", "jpg" | "jpeg" => "image/jpeg", "gif" => "image/gif", "webp" => "image/webp", "svg" => "image/svg+xml", "avif" => "image/avif", "ico" => "image/x-icon",
                _ => return None,
            }.into();
        }
        Some(format!("data:{mime};base64,{}", B64.encode(b)))
    }
    fn css(&mut self, s: &str, base: &url::Url, depth: usize) -> String {
        let mut o = String::with_capacity(s.len());
        let mut r = s;
        loop {
            let low = r.to_ascii_lowercase();
            let (a, b) = (low.find("url("), low.find("@import"));
            match (a, b) {
                (a, Some(i)) if a.is_none_or(|x| i < x) => {
                    o.push_str(&r[..i]);
                    let e = r[i..].find(';').map(|x| i + x + 1).unwrap_or(r.len());
                    let t = r[i + 7..e].trim().trim_end_matches(';').trim();
                    let t = t.strip_prefix("url(").unwrap_or(t).trim_start();
                    let quote = t.chars().next().filter(|c| matches!(c, '"' | '\''));
                    let v = match quote { Some(c) => t[1..].split(c).next().unwrap_or(""), None => t.split([')', ' ']).next().unwrap_or("") };
                    if depth < 3 {
                        if let Some((ct, b)) = base.join(v).ok().and_then(|u| self.load(&u).map(|x| (u, x))).map(|(u, x)| (u, x.1)) {
                            let t = String::from_utf8_lossy(&b).into_owned();
                            o.push_str(&self.css(&t, &ct, depth + 1));
                        }
                    }
                    r = &r[e..];
                }
                (Some(i), _) => {
                    o.push_str(&r[..i]);
                    let q = r[i + 4..].trim_start();
                    let start = r.len() - q.len();
                    let (v, e) = match q.chars().next() {
                        Some(c @ ('"' | '\'')) => { let x = q[1..].find(c).unwrap_or(q.len() - 1); (&q[1..1 + x], r[start + 1 + x..].find(')').map(|y| start + 1 + x + y + 1).unwrap_or(r.len())) }
                        _ => { let x = q.find(')').unwrap_or(q.len()); (q[..x].trim(), (start + x + 1).min(r.len())) }
                    };
                    if v.starts_with("data:") || v.starts_with('#') {
                        o.push_str(&r[i..e]);
                    } else {
                        let d = base.join(v).ok().and_then(|u| self.data(&u)).unwrap_or_default();
                        o.push_str(&format!("url(\"{d}\")"));
                    }
                    r = &r[e..];
                }
                _ => { o.push_str(r); break }
            }
        }
        // Ein „</style“ im Stylesheet darf die Seite nicht aufbrechen
        o.replace("</", "<\\/")
    }
    fn page(&mut self, html: &str, base: &url::Url) -> String {
        let d = dom_query::Document::from(html);
        let base = d.select("base[href]").attr("href").and_then(|h| base.join(&h).ok()).unwrap_or_else(|| base.clone());
        d.select("script, noscript, iframe, frame, object, embed, applet, base, template, audio, video, link[rel~=preload], link[rel~=prefetch], link[rel~=modulepreload], link[rel~=preconnect], link[rel~=dns-prefetch], link[rel~=manifest], meta[http-equiv]").remove();
        for n in d.select("link").iter() {
            let rel = n.attr_or("rel", "").to_lowercase();
            if rel.contains("stylesheet") && !rel.contains("alternate") {
                if let Some(u) = n.attr("href").and_then(|h| base.join(&h).ok()) {
                    if let Some((ct, b)) = self.load(&u) {
                        let c = self.css(&decode(&ct, &b), &u, 0);
                        let m = n.attr_or("media", "all").replace(['"', '<', '>'], "");
                        n.replace_with_html(format!("<style media=\"{m}\">{c}</style>"));
                        continue;
                    }
                }
            }
            n.remove();
        }
        for n in d.select("style:not([media])").iter() {
            let c = self.css(&n.text(), &base, 0);
            n.set_html(c);
        }
        for n in d.select("img, source, input[type=image]").iter() {
            // Nachgeladene Bilder stehen oft nur in data-src oder srcset
            let set = |v: &str| v.split(", ").filter_map(|x| { let mut p = x.split_whitespace(); Some((p.next()?.to_string(), p.next().and_then(|w| w.trim_end_matches(['w', 'x']).parse::<f64>().ok()).unwrap_or(1.0))) }).filter(|x| x.1 <= 1600.0).fold(None, |a: Option<(String, f64)>, x| if a.as_ref().is_none_or(|a| x.1 > a.1) { Some(x) } else { a }).map(|x| x.0);
            let src = n.attr("data-src").or(n.attr("src")).map(|s| s.to_string()).filter(|s| !s.is_empty() && !s.starts_with("data:")).or_else(|| n.attr("srcset").or(n.attr("data-srcset")).and_then(|s| set(&s)));
            if n.is("source") {
                n.remove();
                continue;
            }
            n.remove_attrs(&["srcset", "data-srcset", "data-src", "sizes", "loading"]);
            if let Some(u) = src.and_then(|s| base.join(&s).ok()) {
                match self.data(&u) {
                    Some(x) => n.set_attr("src", &x),
                    None => n.remove_attr("src"),
                }
            }
        }
        for n in d.select("*").iter() {
            for a in n.attrs() {
                let k = a.name.local.to_string();
                let v = a.value.trim().to_lowercase();
                if k.starts_with("on") || k == "srcdoc" || k == "ping" || k == "formaction" || v.starts_with("javascript:") {
                    n.remove_attr(&k);
                } else if k == "style" && v.contains("url(") {
                    let c = self.css(&a.value, &base, 0).replace('"', "'");
                    n.set_attr("style", &c);
                }
            }
        }
        for n in d.select("a[href], area[href]").iter() {
            if let Some(u) = n.attr("href").filter(|h| !h.starts_with('#')).and_then(|h| base.join(&h).ok()) {
                n.set_attr("href", u.as_str());
            }
        }
        let body = d.html().to_string();
        let head = "<meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src data:; style-src 'unsafe-inline'; font-src data:; form-action 'none'\">";
        match body.to_ascii_lowercase().find("<head>") {
            Some(i) => format!("{}{head}{}", &body[..i + 6], &body[i + 6..]),
            None => format!("<!DOCTYPE html><head>{head}</head>{body}"),
        }
    }
}
impl App {
    pub(crate) fn web(&self, cmd: &str, a: &A) -> Result<Value> {
        match cmd {
            // Seite lesbar machen und samt Bildern im Projekt ablegen
            "clip" => {
                let u = url::Url::parse(a.s("url")?.trim()).or_else(|_| url::Url::parse(&format!("https://{}", a.s("url").unwrap_or("").trim()))).context("Das ist keine gültige Adresse.")?;
                if !matches!(u.scheme(), "http" | "https") {
                    bail!("Nur Webadressen (http, https) werden gespeichert.");
                }
                // Aus der Browser-Erweiterung kommt die Seite fertig mit, so wie sie dort zu sehen war
                let (ct, b) = match a.so("html") {
                    Some(h) => ("text/html; charset=utf-8".to_string(), h.as_bytes().to_vec()),
                    None => get(u.as_str(), 30_000_000)?,
                };
                if ct.contains("pdf") {
                    let name = u.path_segments().and_then(|mut s| s.next_back()).filter(|s| !s.is_empty()).unwrap_or("Dokument.pdf").to_string();
                    let sha = self.with(|p| p.media_add(&name, "application/pdf", &b))?;
                    return Ok(json!({"pdf": sha, "title": name, "url": u.as_str()}));
                }
                let html = decode(&ct, &b);
                // Vollständige Kopie der Seite neben dem Artikeltext
                let mut full = Value::Null;
                let mut missed = 0;
                if a.b("full") {
                    let mut ar = Archive { home: u.host_str().map(str::to_string), left: 200, bytes: 40_000_000, until: std::time::Instant::now() + Duration::from_secs(90), cache: Default::default(), missed: 0 };
                    let s = ar.page(&html, &u);
                    missed = ar.missed;
                    full = json!(self.with(|p| p.media_add("Webseite.html", "text/html", s.as_bytes()))?);
                }
                let mut r = dom_smoothie::Readability::new(html, Some(u.as_str()), None).map_err(|e| anyhow!("{e}"))?;
                let art = match r.parse() {
                    Ok(x) => x,
                    Err(_) if !full.is_null() => {
                        let d = dom_query::Document::from(decode(&ct, &b));
                        let t = d.select("title").text().trim().to_string();
                        return Ok(json!({"title": t, "html": "", "text": d.select("body").text().to_string(), "url": u.as_str(), "date": chrono::Local::now().format("%Y-%m-%d").to_string(), "full": full, "missed": missed}));
                    }
                    Err(_) => bail!("Auf dieser Seite wurde kein Artikeltext gefunden."),
                };
                let mut content = art.content.to_string();
                // Bilder mitnehmen
                let mut n = 0;
                let mut out = String::new();
                while let Some(i) = content.find("<img") {
                    let e = content[i..].find('>').map(|x| i + x + 1).unwrap_or(content.len());
                    let tag = content[i..e].to_string();
                    out.push_str(&content[..i]);
                    let at = |k: &str| tag.find(&format!(" {k}=\"")).map(|p| { let s = &tag[p + k.len() + 3..]; s[..s.find('"').unwrap_or(s.len())].replace("&amp;", "&") });
                    if let Some(abs) = at("src").and_then(|s| u.join(&s).ok()).filter(|_| n < 25) {
                        if let Ok((ct, d)) = get(abs.as_str(), 12_000_000) {
                            let mime = ct.split(';').next().unwrap_or("").trim().to_string();
                            if matches!(mime.as_str(), "image/png" | "image/jpeg" | "image/gif" | "image/webp") {
                                let sha = self.with(|p| p.media_add("bild", &mime, &d))?;
                                out.push_str(&format!("<img data-sha=\"{sha}\" alt=\"{}\">", at("alt").unwrap_or_default().replace('"', "&quot;")));
                                n += 1;
                            }
                        }
                    }
                    content = content[e..].to_string();
                }
                out.push_str(&content);
                Ok(json!({"full": full, "missed": missed, "title": art.title, "byline": art.byline, "site": art.site_name, "html": out, "text": art.text_content.to_string(), "url": u.as_str(), "date": chrono::Local::now().format("%Y-%m-%d").to_string()}))
            }
            // LanguageTool: lokaler Server oder vom Nutzer eingetragene Adresse
            "languagetool" => {
                let base = a.s("url")?.trim_end_matches('/').to_string();
                let (t, l) = (a.s("text")?, a.so("lang").unwrap_or("de-DE"));
                let mut f = vec![("text", t), ("language", l), ("enabledOnly", "false")];
                if a.b("picky") {
                    f.push(("level", "picky"));
                }
                let mut r = agent(40).post(format!("{base}/v2/check")).send_form(f).map_err(|e| match e {
                    ureq::Error::StatusCode(429) => anyhow!("LanguageTool ist gerade überlastet. Bitte kurz warten."),
                    e => anyhow!("LanguageTool ist nicht erreichbar: {e}"),
                })?;
                Ok(serde_json::from_slice(&r.body_mut().with_config().limit(50_000_000).read_to_vec()?)?)
            }
            // Laufendes Zotero auf diesem Rechner: Better BibTeX, sonst die eingebaute Schnittstelle
            "zotero" => {
                let mut last = String::new();
                for u in ["http://127.0.0.1:23119/better-bibtex/export/library?/1/library.biblatex", "http://127.0.0.1:23119/api/users/0/items/top?format=biblatex&limit=100"] {
                    match get(u, 200_000_000) {
                        Ok((_, b)) => {
                            let mut t = String::from_utf8_lossy(&b).into_owned();
                            if u.contains("/api/") {
                                let mut at = 100;
                                while t.matches("\n@").count() + 1 >= at && at < 20_000 {
                                    let (_, b) = get(&format!("{u}&start={at}"), 50_000_000)?;
                                    if b.is_empty() {
                                        break;
                                    }
                                    t.push('\n');
                                    t.push_str(&String::from_utf8_lossy(&b));
                                    at += 100;
                                }
                            }
                            return Ok(json!({"bib": t}));
                        }
                        Err(e) => last = format!("{e:#}"),
                    }
                }
                bail!("Zotero antwortet nicht. Bitte Zotero starten und in den Einstellungen unter „Erweitert“ den Zugriff durch andere Anwendungen erlauben. ({last})")
            }
            "image" => {
                let (ct, d) = get(a.s("url")?, 20_000_000)?;
                Ok(json!({"mime": ct, "data": B64.encode(d)}))
            }
            _ => bail!("Unbekannter Befehl: web.{cmd}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    #[test]
    fn kaputte_seiten() {
        let page = "<!DOCTYPE html><html><head><title>Mühle</title><base href='x/'><link rel=stylesheet href=a.css><style>@import url(\"b.css\") screen; body{background:url('ä.png')} @font-face{src:url(data:x),url( c.woff2 )}</style></head><body onload=x()><img srcset='a.png 1x, b.png 2x' data-src=c.png><p style=\"background:url(ü.gif)\">Text „hier“ <a href=javascript:x>da</a><svg><image href=q/></svg><table><tr><td>1</table></body></html>";
        let base = url::Url::parse("https://example.org/a/b").unwrap();
        let mut r = suite_core::sample::Rng(5);
        for _ in 0..4000 {
            let mut v = page.as_bytes().to_vec();
            for _ in 0..1 + r.below(5) {
                let i = r.below(v.len());
                let l = (1 + r.below(30)).min(v.len() - i);
                match r.below(4) {
                    0 => v[i] = b"\"'()<>;@ "[r.below(9)],
                    1 => drop(v.drain(i..i + l)),
                    2 => v.truncate(i.max(1)),
                    _ => {
                        let c = v[i..i + l].to_vec();
                        let j = r.below(v.len());
                        v.splice(j..j, c);
                    }
                }
                if v.is_empty() {
                    v.push(b'<');
                }
            }
            let s = String::from_utf8_lossy(&v).into_owned();
            let mut a = Archive { home: None, left: 0, bytes: 0, until: std::time::Instant::now(), cache: Default::default(), missed: 0 };
            let o = a.page(&s, &base);
            // Noch einmal gelesen, wie es ein Browser täte: nichts Ausführbares übrig
            for n in dom_query::Document::from(o.as_str()).select("*").iter() {
                assert!(!n.is("script, iframe, object, embed"), "{s}");
                for x in n.attrs() {
                    assert!(!x.name.local.starts_with("on") && !x.value.trim().to_lowercase().starts_with("javascript:"), "{s}\n{o}");
                }
            }
            a.css(&s, &base, 0);
        }
    }
    #[test]
    fn seite_wird_eine_datei() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let hits = std::sync::Arc::new(std::sync::Mutex::new(vec![]));
        let hs = hits.clone();
        std::thread::spawn(move || {
            for s in l.incoming() {
                let mut s = s.unwrap();
                let mut b = [0u8; 4096];
                let n = s.read(&mut b).unwrap_or(0);
                let p = String::from_utf8_lossy(&b[..n]).split_whitespace().nth(1).unwrap_or("").to_string();
                hs.lock().unwrap().push(p.clone());
                let (ct, body) = match p.as_str() {
                    "/a/stil.css" => ("text/css", "@import url('mehr.css'); body{background:url( \"../b.png\" )} p{color:red}/* </style><script>x</script> */"),
                    "/a/mehr.css" => ("text/css", "@font-face{src:url(f.woff2)}"),
                    "/a/f.woff2" => ("application/octet-stream", "SCHRIFT"),
                    "/b.png" | "/gross.png" => ("image/png", "PNGDATEN"),
                    _ => ("text/plain", "x"),
                };
                let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: {ct}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            }
        });
        let u = url::Url::parse(&format!("http://127.0.0.1:{port}/seite.html")).unwrap();
        let html = r#"<html><head><title>T</title><link rel="stylesheet" href="a/stil.css"><script src="/boese.js"></script></head><body onload="x()"><p style="background:url(b.png)">Hällo</p><img srcset="/klein.png 300w, /gross.png 900w" alt="B"><a href="javascript:x()">x</a><a href="/weiter">w</a><iframe src="http://10.0.0.1/"></iframe><img src="http://localhost:1/geheim.png"></body></html>"#;
        let mut a = Archive { home: Some("127.0.0.1".into()), left: 50, bytes: 1_000_000, until: std::time::Instant::now() + Duration::from_secs(20), cache: Default::default(), missed: 0 };
        let o = a.page(html, &u);
        println!("{o}");
        // Am gelesenen Baum prüfen: im Stylesheet-Kommentar darf „<script“ als Text stehen
        let d = dom_query::Document::from(o.as_str());
        assert!(d.select("script, iframe").is_empty() && d.select("p").text().contains("Hällo"));
        assert!(!o.contains("onload") && !o.contains("javascript:") && !o.contains("geheim"));
        assert!(o.contains("data:font/woff2") && o.matches("data:image/png").count() == 3 && o.contains("Hällo") && o.contains(&format!("http://127.0.0.1:{port}/weiter")) && o.contains("default-src 'none'"));
        assert!(!hits.lock().unwrap().iter().any(|p| p.contains("boese")));
        assert!(private(&url::Url::parse("http://192.168.1.1/").unwrap()) && private(&url::Url::parse("http://[::1]/").unwrap()) && !private(&url::Url::parse("http://93.184.216.34/").unwrap()));
    }
}
