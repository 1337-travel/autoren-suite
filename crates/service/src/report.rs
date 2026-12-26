//! Fehlerprotokoll nur auf diesem Rechner. Es enthält nie Manuskripttext und wird nie von selbst verschickt.
use std::io::Write;
use std::path::Path;
use std::sync::OnceLock;

static FILE: OnceLock<std::path::PathBuf> = OnceLock::new();

/// Fehlermeldungen können Textstücke zitieren. Alles in Anführungszeichen und alles nach 160 Zeichen fällt weg.
pub fn scrub(s: &str) -> String {
    let mut o = String::new();
    let mut close: Option<char> = None;
    for c in s.lines().next().unwrap_or("").chars() {
        if let Some(e) = close {
            if c == e {
                close = None;
                o.push('…');
                o.push(c);
            }
            continue;
        }
        o.push(c);
        close = match c {
            '`' => Some('`'),
            '"' => Some('"'),
            '\'' => Some('\''),
            '„' => Some('“'),
            '“' => Some('”'),
            '»' => Some('«'),
            _ => None,
        };
    }
    o.chars().take(160).collect()
}
pub fn add(file: &Path, what: &str) {
    // Höchstens die letzten rund 60 KB behalten
    if std::fs::metadata(file).is_ok_and(|m| m.len() > 60_000) {
        if let Ok(s) = std::fs::read_to_string(file) {
            let from = s.len() - s.len() / 2;
            let from = s[..].char_indices().find(|(i, c)| *i >= from && *c == '\n').map_or(0, |x| x.0 + 1);
            std::fs::write(file, &s[from..]).ok();
        }
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
        writeln!(f, "{}  {}  {}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), env!("CARGO_PKG_VERSION"), what.replace(['\n', '\r'], " ")).ok();
    }
}
/// Abstürze im Kern mitschreiben: nur Ort im Quelltext und bereinigte Meldung.
pub(crate) fn watch(cfg: &Path) {
    if FILE.set(cfg.join("fehler.log")).is_err() {
        return;
    }
    let old = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |i| {
        if let Some(f) = FILE.get() {
            let m = i.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| i.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
            let at = i.location().map(|l| format!("{}:{}", l.file().rsplit(['/', '\\']).take(3).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("/"), l.line())).unwrap_or_default();
            add(f, &format!("Kern {at}  {}", scrub(&m)));
        }
        old(i);
    }));
}

#[cfg(test)]
mod tests {
    #[test]
    fn kein_text_im_bericht() {
        let m = "byte index 2 is not a char boundary; it is inside 'ä' (bytes 1..3) of `Anna ging heimlich`";
        let s = super::scrub(m);
        assert!(!s.contains("Anna") && !s.contains('ä') && s.starts_with("byte index 2"), "{s}");
        assert!(!super::scrub("Szene „Der geheime Mord“ fehlt\nund noch Text").contains("Mord"));
    }
}
