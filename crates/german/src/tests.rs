use super::*;
fn g() -> &'static German {
    static G: std::sync::OnceLock<German> = std::sync::OnceLock::new();
    G.get_or_init(|| {
        let d = concat!(env!("CARGO_MANIFEST_DIR"), "/../style/daten/");
        German::new(&std::fs::read(format!("{d}de_tokenizer.bin")).unwrap(), &std::fs::read(format!("{d}de_rules.bin")).unwrap()).unwrap()
    })
}
/// Fehlerhafter Satz, erwartete Regel, erwarteter Vorschlag (leer: egal)
const FALSCH: &[(&str, &str, &str)] = &[
    ("Ich gehe mit den Hund spazieren.", "DEN_DEM", "dem"),
    ("Das Haus das er kaufte war alt.", "KOMMA_RELATIV", ", das"),
    ("Sie wusste nicht das er kommt.", "DAS_DASS", ", dass"),
    ("Er sagte, das er morgen kommt.", "", "dass"),
    ("Seid gestern regnet es.", "", "Seit"),
    ("Die Kinder spielt im Garten.", "SUBJEKT_VERB", ""),
    ("Er ist größer wie ich.", "KOMP_WIE", "als"),
    ("Ich habe ein neue Auto.", "KONGRUENZ", "ein neues "),
    ("Er er lief weg.", "DOPPELT", ""),
    ("Wir geht heute ins Kino.", "VERBFORM", ""),
    ("Ich glaube dass es regnet.", "", ""),
    ("Sie blieb zu Hause weil es regnete.", "", ""),
    ("„Komm“ sagte er.", "", ""),
    ("„Komm.“, sagte er.", "REDE_PUNKT", "“,"),
    ("„Komm!“ rief Anna.", "", ""),
    ("Im dem Zimmer war es still.", "", ""),
    ("Es war nähmlich zu spät.", "TIPPFEHLER", "nämlich"),
    ("Vieleicht kommt er noch.", "TIPPFEHLER", "Vielleicht"),
    ("Das stimmt garnicht.", "TIPPFEHLER", "gar nicht"),
];
const RICHTIG: &[&str] = &[
    "Sie war die Frau, die heute im Nachspiele als Offizier auftrat.",
    "Es war viel zu spät, als der Kommissar merkte, was er vergaß.",
    "Das Haus, das er kaufte, war alt.",
    "Sie wusste nicht, dass er kommt.",
    "Das ist alles, das er hatte.",
    "Das Beste, das er kannte, war Schweigen.",
    "Denn das wusste er selbst nicht.",
    "Sie gab ihm das Buch zurück, das er vergessen hatte.",
    "Im Hause des alten Mannes wohnte ein Kind, und mit dem Manne sprach es nie.",
    "Er war sich im Klaren, was heute Abend geschah.",
    "Die Kinder sieht er selten.",
    "Die Kinder spielten im Garten.",
    "„Komm“, sagte er und ging.",
    "„Komm!“, rief Anna.",
    "Er flüsterte ihr etwas zu. „Komm.“ Dann ging er.",
    "Ein neues Auto stand vor der alten Mühle, und die kleinen Fenster waren dunkel.",
    "Er war so müde, dass er einschlief.",
    "Die, die die Tür öffneten, sahen nichts.",
    "Zwei Tage bevor er kam, schneite es.",
    "Der Mann, dem Kinder vertrauen, lächelte.",
    "Greta dachte an den Brief in ihrer Tasche, an die vier Zeilen, die ihr Vater geschrieben hatte, ohne Anrede und ohne Gruß.",
    "Das Wort „Haus“ sagt er oft.",
];
#[test]
fn findet() {
    let mut fehlt = vec![];
    for (s, r, v) in FALSCH {
        let h = g().check(s, false);
        if !h.iter().any(|x| (r.is_empty() || x.rule == *r) && (v.is_empty() || x.rep.iter().any(|y| y == v))) {
            fehlt.push(format!("{s} → {h:?}"));
        }
    }
    assert!(fehlt.is_empty(), "{}", fehlt.join("\n"));
}
#[test]
fn schweigt() {
    let l: Vec<String> = RICHTIG.iter().filter_map(|s| { let h = g().check(s, false); (!h.is_empty()).then(|| format!("{s} → {h:?}")) }).collect();
    assert!(l.is_empty(), "{}", l.join("\n"));
}
#[test]
fn lage_in_utf16() {
    let h = g().check("🙂 Er er lief weg.", false);
    assert_eq!((h[0].from, h[0].to), (3, 8));
}
#[test]
fn duzt() {
    assert_eq!(say::du("Meinten Sie „dem“?"), "Meintest du „dem“?");
    assert_eq!(say::du("Wenn Sie eine Unterschiedlichkeit ausdrücken wollen, dann verwenden Sie „als“."), "Wenn du eine Unterschiedlichkeit ausdrücken willst, dann nimm „als“.");
}

#[test]
fn unbekannt() {
    for w in ["Natalie", "Hamlet", "Marianen", "Greta"] { assert!(g().unbekannt(w), "{w}"); }
    for w in ["Rose", "Freund", "Gesellschaft", "Zustand", "Uhren", "Garten", "Morgen"] { assert!(!g().unbekannt(w), "{w}"); }
}
