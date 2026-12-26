//! Meldungen in der Sprache des Programms: kurz und mit „du“.
use regex::{Captures, Regex};
use std::sync::LazyLock;

const FORM: &[(&str, &str)] = &[
    ("Meinten Sie", "Meintest du"), ("Meinen Sie", "Meinst du"), ("Möchten Sie", "Möchtest du"), ("Wollten Sie", "Wolltest du"), ("Sollten Sie", "Solltest du"), ("Prüfen Sie", "Prüf"), ("prüfen Sie", "prüf"), ("überprüfen Sie", "prüf"), ("Überprüfen Sie", "Prüf"), ("Verwenden Sie", "Nimm"), ("verwenden Sie", "nimm"), ("Schreiben Sie", "Schreib"), ("schreiben Sie", "schreib"), ("ignorieren Sie", "ignorier"), ("Ignorieren Sie", "Ignorier"),
    ("Beachten Sie", "Beachte"), ("beachten Sie", "beachte"), ("Lassen Sie", "Lass"), ("lassen Sie", "lass"), ("Stellen Sie", "Stell"), ("Formulieren Sie", "Formulier"), ("formulieren Sie", "formulier"), ("schließen Sie", "schließ"), ("fügen Sie", "füg"), ("Fügen Sie", "Füg"), ("wählen Sie", "wähl"), ("Wählen Sie", "Wähl"), ("haben Sie", "hast du"), ("Haben Sie", "Hast du"), ("möchten Sie", "möchtest du"), ("könnten Sie", "könntest du"), ("sind Sie", "bist du"), ("wollten Sie", "wolltest du"), ("meinten Sie", "meintest du"),
];
const ENDE: &[(&str, &str)] = &[("meinten", "meintest"), ("meinen", "meinst"), ("möchten", "möchtest"), ("wollen", "willst"), ("wollten", "wolltest"), ("haben", "hast"), ("verwenden", "nimmst"), ("sind", "bist"), ("schreiben", "schreibst"), ("sollten", "solltest"), ("können", "kannst"), ("beziehen", "beziehst"), ("ausdrücken", "ausdrückst"), ("benutzen", "benutzt")];
static NEBEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b([Ww]enn|[Ff]alls|[Oo]b|[Dd]ass|[Ww]as|[Ww]ie) Sie ([^,.?!:]*?)(\p{Ll}+)([,.?!:)]|$)").unwrap());

static EINFACH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(^|[\s(])'([^']{1,40})'").unwrap());
/// Häufige Regeln bekommen einen kurzen, klaren Satz statt der ausführlichen Vorlage.
const KURZ: &[(&str, &str)] = &[
    ("KOMMA_ZWISCHEN_HAUPT_UND_NEBENSATZ", "Vor dem Nebensatz fehlt ein Komma."),
    ("KOMMA_DASS", "Vor „dass“ steht ein Komma."),
    ("SAGT_RUFT", "Hier fehlt ein Komma, oder ein Verb ist zu viel."),
    ("KOMP_WIE", "Beim Vergleich mit Unterschied heißt es „als“: größer als, anders als."),
    ("RELATIVPRONOMEN_STATT_DASS", "Hier leitet das Wort einen Nebensatz ein, dann heißt es „dass“ mit zwei s. Probe: „dieses“ oder „welches“ passt nicht."),
    ("DASS_STATT_DAS_RELATIVPRONOMEN", "Hier bezieht sich das Wort auf etwas davor, dann heißt es „das“ mit einem s. Probe: „welches“ passt."),
    ("DEN_DEM", "Nach diesem Wort steht hier der Wemfall."),
];
pub fn meldung(rule: &str, m: &str) -> String {
    if rule == "KOMMAFEHLER" && m.contains("direkten Rede") {
        return "Nach der wörtlichen Rede steht vor dem Begleitsatz ein Komma.".into();
    }
    KURZ.iter().find(|k| k.0 == rule).map_or_else(|| du(m), |k| k.1.to_string())
}
pub fn du(m: &str) -> String {
    let m = EINFACH.replace_all(m, "$1„$2“");
    let mut s = m.split_whitespace().collect::<Vec<_>>().join(" ");
    for (a, b) in FORM {
        s = s.replace(a, b);
    }
    NEBEN.replace_all(&s, |c: &Captures| match ENDE.iter().find(|e| e.0 == &c[3]) {
        Some((_, v)) => format!("{} du {}{v}{}", &c[1], c[2].replace("sich ", "dich "), &c[4]),
        None => c[0].to_string(),
    }).into_owned()
}
