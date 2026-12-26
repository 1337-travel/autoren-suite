//! Text zum Sprechen vorbereiten: Zahlen, Abkürzungen, Datum, Uhrzeit und Einheiten ausschreiben.
use regex::{Captures, Regex};
use std::sync::LazyLock;

macro_rules! re {
    ($n:ident, $r:expr) => {
        static $n: LazyLock<Regex> = LazyLock::new(|| Regex::new($r).unwrap());
    };
}
const EINER: [&str; 20] = ["null", "ein", "zwei", "drei", "vier", "fünf", "sechs", "sieben", "acht", "neun", "zehn", "elf", "zwölf", "dreizehn", "vierzehn", "fünfzehn", "sechzehn", "siebzehn", "achtzehn", "neunzehn"];
const ZEHNER: [&str; 10] = ["", "", "zwanzig", "dreißig", "vierzig", "fünfzig", "sechzig", "siebzig", "achtzig", "neunzig"];
const ONES: [&str; 20] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen"];
const TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];

/// Wortteil unter einer Million; `ein` am Ende bleibt ohne s.
fn stamm(n: u64) -> String {
    match n {
        0 => String::new(),
        1..=19 => EINER[n as usize].into(),
        20..=99 if n % 10 == 0 => ZEHNER[n as usize / 10].into(),
        20..=99 => format!("{}und{}", EINER[n as usize % 10], ZEHNER[n as usize / 10]),
        100..=999 => format!("{}hundert{}", EINER[n as usize / 100], stamm(n % 100)),
        _ => format!("{}tausend{}", stamm(n / 1000), stamm(n % 1000)),
    }
}
/// Grundzahl auf Deutsch, zählend („eins“). 1100 bis 1999 heißt „neunzehnhundert…“.
pub fn zahl(n: u64) -> String {
    if n == 0 {
        return "null".into();
    }
    if (1100..2000).contains(&n) {
        return eins(format!("{}hundert{}", stamm(n / 100), stamm(n % 100)));
    }
    let mut v = vec![];
    for (w, e, m) in [(1_000_000_000_000, "Billion", "Billionen"), (1_000_000_000, "Milliarde", "Milliarden"), (1_000_000, "Million", "Millionen")] {
        match n / w % 1000 {
            0 => {}
            1 => v.push(format!("eine {e}")),
            k => v.push(format!("{} {m}", stamm(k))),
        }
    }
    if n % 1_000_000 > 0 {
        v.push(eins(stamm(n % 1_000_000)));
    }
    v.join(" ")
}
fn eins(s: String) -> String {
    if s.ends_with("ein") {
        s + "s"
    } else {
        s
    }
}
/// Ordnungszahl ohne Endung: „dritt“, „vierundzwanzigst“.
fn ordnung(n: u64) -> String {
    let r = n % 100;
    let kopf = |k: &str| if n > 100 && r > 0 { format!("{}{k}", stamm(n - r)) } else { k.to_string() };
    match r {
        1 => kopf("erst"),
        3 => kopf("dritt"),
        7 => kopf("siebt"),
        8 => kopf("acht"),
        2 | 4..=19 => kopf(&format!("{}t", EINER[r as usize])),
        _ => format!("{}st", stamm(n)),
    }
}
fn under(n: u64) -> String {
    match n {
        0 => String::new(),
        1..=19 => ONES[n as usize].into(),
        20..=99 if n % 10 == 0 => TENS[n as usize / 10].into(),
        20..=99 => format!("{}-{}", TENS[n as usize / 10], ONES[n as usize % 10]),
        _ if n % 100 == 0 => format!("{} hundred", ONES[n as usize / 100]),
        _ => format!("{} hundred and {}", ONES[n as usize / 100], under(n % 100)),
    }
}
/// Grundzahl auf Englisch.
pub fn number(n: u64) -> String {
    if n == 0 {
        return "zero".into();
    }
    let mut v = vec![];
    for (w, e) in [(1_000_000_000_000, "trillion"), (1_000_000_000, "billion"), (1_000_000, "million"), (1000, "thousand")] {
        if n / w % 1000 > 0 {
            v.push(format!("{} {e}", under(n / w % 1000)));
        }
    }
    let r = n % 1000;
    if r > 0 {
        v.push(if r < 100 && n > 1000 { format!("and {}", under(r)) } else { under(r) });
    }
    v.join(" ")
}
fn year(n: u64) -> String {
    match n {
        1100..=1999 | 2010..=2099 if n % 100 == 0 => format!("{} hundred", under(n / 100)),
        1100..=1999 | 2010..=2099 if n % 100 < 10 => format!("{} oh {}", under(n / 100), under(n % 100)),
        1100..=1999 | 2010..=2099 => format!("{} {}", under(n / 100), under(n % 100)),
        _ => number(n),
    }
}
fn ordinal(n: u64) -> String {
    let s = number(n);
    let i = s.rfind(['-', ' ']).map_or(0, |i| i + 1);
    let (a, b) = s.split_at(i);
    let b = match b {
        "one" => "first".into(),
        "two" => "second".into(),
        "three" => "third".into(),
        "five" => "fifth".into(),
        "eight" => "eighth".into(),
        "nine" => "ninth".into(),
        "twelve" => "twelfth".into(),
        x if x.ends_with('y') => format!("{}ieth", &x[..x.len() - 1]),
        x => format!("{x}th"),
    };
    format!("{a}{b}")
}
fn digits(s: &str, de: bool) -> String {
    s.chars().filter_map(|c| c.to_digit(10)).map(|d| match (de, d) { (true, 1) => "eins", (true, _) => EINER[d as usize], _ => ONES[d as usize] }).collect::<Vec<_>>().join(" ")
}
fn roman(s: &str) -> Option<u64> {
    let v: Option<Vec<u64>> = s.chars().map(|c| Some(match c { 'I' => 1, 'V' => 5, 'X' => 10, 'L' => 50, 'C' => 100, 'D' => 500, 'M' => 1000, _ => return None })).collect();
    let v = v?;
    let n = (0..v.len()).fold(0i64, |a, i| if v.get(i + 1).is_some_and(|x| *x > v[i]) { a - v[i] as i64 } else { a + v[i] as i64 });
    // Nur echte römische Zahlen: „MILD“ und „DILL“ sind Wörter
    let mut r = n.max(0) as u64;
    let mut back = String::new();
    for (w, z) in [(1000, "M"), (900, "CM"), (500, "D"), (400, "CD"), (100, "C"), (90, "XC"), (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")] {
        while r >= w {
            back += z;
            r -= w;
        }
    }
    (n > 0 && back == s).then_some(n as u64)
}
const MONATE: &str = "Januar|Jänner|Februar|Feber|März|April|Mai|Juni|Juli|August|September|Oktober|November|Dezember";
re!(DE_DATUM, r"\b(\d{1,2})\.\s?(\d{1,2})\.\s?(\d{4}|\d{2})?");
re!(DE_ZEIT, r"\b(\d{1,2})[:.](\d{2})(\s?Uhr|\s?h)\b|\b([01]?\d|2[0-3]):([0-5]\d)\b");
re!(DE_ORD, r"\b(\d{1,3})\.(\s)(Januar|Jänner|Februar|Feber|März|April|Mai|Juni|Juli|August|September|Oktober|November|Dezember|Stock\w*|Etage|Jahrhundert\w*|Jh\.|Klasse|Kapitel\w*|Tage?s?|Mal|Geburtstag\w*|Platz\w*|Weltkrieg\w*|Akt\w*|Szene|Woche|Monat\w*|Jahr\w*|Reihe|Band\w*|Teil\w*|Stunde|Auflage|Runde|Lebensjahr\w*|Advent\w*|Generation|Regiment\w*|Division|Armee|Bezirk\w*|Obergeschoss|Untergeschoss)");
re!(DE_GELD, r"\b(\d{1,3}(?:\.\d{3})+|\d+)(?:,(\d{2}|-))?\s?(€|Euro|EUR|Mark|DM|Franken|CHF|Dollar|\$|£)");
re!(DE_ZAHL, r"\b\d{1,3}(?:\.\d{3})+(?:,\d+)?|\b\d+(?:,\d+)?");
re!(ROEM_KAPITEL, r"\b(Kapitel|Band|Teil|Buch|Akt|Szene|Chapter|Book|Part|Volume|Act|Scene|Louis|Weltkrieg|World War)\s([IVXLC]+)\b");
re!(ROEM_NAME, r"\b(\p{Lu}\p{Ll}+)\s([IVX]+)\.");
re!(NAME_ROEM, r"\b(\p{Lu}\p{Ll}+)\s([IVX]{2,})\b");
re!(EN_ZEIT, r"\b(\d{1,2}):(\d{2})\b");
re!(EN_GELD, r"([$£€])(\d{1,3}(?:,\d{3})+|\d+)(?:\.(\d{2}))?");
re!(EN_ORD, r"\b(\d{1,3}(?:,\d{3})*)(?:st|nd|rd|th)\b");
re!(EN_ZAHL, r"\b\d{1,3}(?:,\d{3})+(?:\.\d+)?|\b\d+(?:\.\d+)?");
re!(RAUM, r"\s+");

/// Endung der Ordnungszahl nach dem, was davor steht: „der dritte“, „am dritten“, „dritter Stock“.
fn endung(davor: &str) -> &'static str {
    let w: Vec<String> = davor.split_whitespace().rev().take(2).map(|x| x.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()).collect();
    let satz = davor.trim_end().ends_with(['.', '!', '?', ',', ';', ':']);
    let v = |i: usize| w.get(i).map(String::as_str).unwrap_or("");
    if satz || w.is_empty() {
        return "er";
    }
    match v(0) {
        "der" | "die" | "das" if ["in", "an", "auf", "mit", "von", "nach", "zu", "aus", "bei", "seit", "vor", "während", "hinter", "neben", "über", "unter"].contains(&v(1)) && v(0) == "der" => "en",
        "der" | "die" | "das" | "diese" | "jeder" => "e",
        "am" | "im" | "vom" | "zum" | "beim" | "ins" | "ans" | "dem" | "den" | "des" | "zur" | "ihrem" | "seinem" | "meinem" | "ihren" | "seinen" | "meinen" | "einem" | "bis" | "ab" | "seit" | "und" | "montag" | "dienstag" | "mittwoch" | "donnerstag" | "freitag" | "samstag" | "sonntag" => "en",
        "ihr" | "sein" | "mein" | "ein" | "dein" | "unser" => "er",
        "ihre" | "seine" | "meine" | "eine" => "e",
        _ => "er",
    }
}
fn int(s: &str) -> u64 {
    s.chars().filter(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0)
}
fn ersetze(t: &str, r: &Regex, f: impl Fn(&Captures, &str) -> Option<String>) -> String {
    let mut o = String::with_capacity(t.len() + 32);
    let mut l = 0;
    for c in r.captures_iter(t) {
        let m = c.get(0).unwrap();
        o.push_str(&t[l..m.start()]);
        match f(&c, &t[..m.start()]) {
            Some(s) => o.push_str(&s),
            None => o.push_str(m.as_str()),
        }
        l = m.end();
    }
    o + &t[l..]
}
/// Abkürzung und Langform. Der Punkt gehört dazu, danach geht der Satz weiter.
type Kurz = Vec<(Regex, &'static str)>;
fn kurz(l: &[(&str, &'static str)]) -> Kurz {
    l.iter().map(|(a, b)| (Regex::new(a).unwrap(), *b)).collect()
}
static DE_KURZ: LazyLock<Kurz> = LazyLock::new(|| {
    kurz(&[
        (r"\bz\.\s?B\.", "zum Beispiel"), (r"\bd\.\s?h\.", "das heißt"), (r"\bu\.\s?a\.", "unter anderem"), (r"\bv\.\s?Chr\.", "vor Christus"), (r"\bn\.\s?Chr\.", "nach Christus"), (r"\bi\.\s?d\.\s?R\.", "in der Regel"), (r"\bo\.\s?Ä\.", "oder Ähnliches"), (r"\bz\.\s?T\.", "zum Teil"), (r"\bs\.\s?o\.", "siehe oben"), (r"\bs\.\s?u\.", "siehe unten"),
        (r"\busw\.", "und so weiter"), (r"\betc\.", "et cetera"), (r"\bbzw\.", "beziehungsweise"), (r"\b[cC]a\.", "zirka"), (r"\bevtl\.", "eventuell"), (r"\bggf\.", "gegebenenfalls"), (r"\binkl\.", "inklusive"), (r"\b[vV]gl\.", "vergleiche"), (r"\bsog\.", "sogenannte"), (r"\bgeb\.", "geboren"), (r"\bgest\.", "gestorben"),
        (r"\bDr\.", "Doktor"), (r"\bProf\.", "Professor"), (r"\bHr\.", "Herr"), (r"\bFr\.\s", "Frau "), (r"\bNr\.", "Nummer"), (r"\bSt\.\s", "Sankt "), (r"\bDipl\.-Ing\.", "Diplomingenieur"), (r"\bMio\.", "Millionen"), (r"\bMrd\.", "Milliarden"), (r"\bTel\.", "Telefon"), (r"\bJh\.", "Jahrhundert"), (r"\bBd\.", "Band"), (r"\bAbs\.", "Absatz"), (r"\bKap\.", "Kapitel"),
        (r"(\p{Ll})str\.", "${1}straße"), (r"\bStr\.", "Straße"), (r"\bS\.\s(\d)", "Seite $1"), (r"§\s?", "Paragraf "),
    ])
});
static EN_KURZ: LazyLock<Kurz> = LazyLock::new(|| {
    kurz(&[
        (r"\be\.\s?g\.,?", "for example"), (r"\bi\.\s?e\.,?", "that is"), (r"\betc\.", "et cetera"), (r"\bMrs\.", "Missus"), (r"\bMr\.", "Mister"), (r"\bMs\.", "Miz"), (r"\bDr\.", "Doctor"), (r"\bProf\.", "Professor"), (r"\bSt\.\s(\p{Lu})", "Saint $1"), (r"\bNo\.\s(\d)", "number $1"), (r"\bvs\.", "versus"), (r"\bapprox\.", "approximately"), (r"\bSgt\.", "Sergeant"), (r"\bCapt\.", "Captain"), (r"\bLt\.", "Lieutenant"), (r"\bJr\.", "Junior"), (r"\bSr\.", "Senior"),
    ])
});
static DE_EINHEIT: LazyLock<Kurz> = LazyLock::new(|| {
    kurz(&[
        (r"(\d)\s?km/h\b", "$1 Kilometer pro Stunde"), (r"(\d)\s?km²", "$1 Quadratkilometer"), (r"(\d)\s?m²", "$1 Quadratmeter"), (r"(\d)\s?m³", "$1 Kubikmeter"), (r"(\d)\s?km\b", "$1 Kilometer"), (r"(\d)\s?cm\b", "$1 Zentimeter"), (r"(\d)\s?mm\b", "$1 Millimeter"), (r"(\d)\s?m\b", "$1 Meter"), (r"(\d)\s?kg\b", "$1 Kilogramm"), (r"(\d)\s?mg\b", "$1 Milligramm"), (r"(\d)\s?g\b", "$1 Gramm"), (r"(\d)\s?ml\b", "$1 Milliliter"), (r"(\d)\s?[lL]\b", "$1 Liter"),
        (r"(\d)\s?°\s?C\b", "$1 Grad Celsius"), (r"(\d)\s?°\s?F\b", "$1 Grad Fahrenheit"), (r"(\d)\s?°", "$1 Grad"), (r"(\d)\s?%", "$1 Prozent"), (r"(\d)\s?‰", "$1 Promille"), (r"(\d)\s?h\b", "$1 Stunden"), (r"(\d)\s?min\b\.?", "$1 Minuten"),
    ])
});
static EN_EINHEIT: LazyLock<Kurz> = LazyLock::new(|| {
    kurz(&[(r"(\d)\s?km/h\b", "$1 kilometres per hour"), (r"(\d)\s?mph\b", "$1 miles per hour"), (r"(\d)\s?km\b", "$1 kilometres"), (r"(\d)\s?cm\b", "$1 centimetres"), (r"(\d)\s?kg\b", "$1 kilograms"), (r"(\d)\s?lbs?\b\.?", "$1 pounds"), (r"(\d)\s?ft\b\.?", "$1 feet"), (r"(\d)\s?°\s?C\b", "$1 degrees Celsius"), (r"(\d)\s?°\s?F\b", "$1 degrees Fahrenheit"), (r"(\d)\s?°", "$1 degrees"), (r"(\d)\s?%", "$1 percent")])
});
const FRAUEN: &[&str] = &["Elisabeth", "Katharina", "Maria", "Margarethe", "Margrethe", "Victoria", "Viktoria", "Isabella", "Johanna", "Anna", "Beatrix", "Christina", "Elizabeth", "Catherine", "Mary"];
const HERRSCHER: &[&str] = &["Heinrich", "Karl", "Ludwig", "Friedrich", "Wilhelm", "Otto", "Georg", "Paul", "Pius", "Leo", "Konrad", "Leopold", "Joseph", "Josef", "Franz", "Peter", "Nikolaus", "Alexander", "Napoleon", "Philipp", "Rudolf", "Maximilian", "Ferdinand", "Benedikt", "Johannes", "Ramses", "Gustav", "Christian", "Henry", "Charles", "George", "Edward", "William", "James", "Richard", "Philip", "Nicholas"];

/// Lautet die Abkürzung mit dem Satzende zusammen, bleibt der Punkt: „… usw. Danach“ wird „und so weiter. Danach“.
fn kuerzel(t: &str, l: &Kurz) -> String {
    let mut t = t.to_string();
    for (r, b) in l {
        if !r.is_match(&t) {
            continue;
        }
        t = ersetze(&t, r, |c, _| {
            let mut o = String::new();
            c.expand(b, &mut o);
            let rest = &t[c.get(0).unwrap().end()..];
            let ende = c[0].ends_with('.') && (rest.trim().is_empty() || ["usw.", "etc.", "o. Ä.", "o.Ä."].contains(&&c[0]) && rest.trim_start().starts_with(char::is_uppercase));
            Some(if ende { o + "." } else { o })
        });
    }
    t
}
fn deutsch(t: &str) -> String {
    let t = kuerzel(t, &DE_KURZ);
    let t = ersetze(&t, &DE_DATUM, |c, d| {
        let (a, b) = (int(&c[1]), int(&c[2]));
        if !(1..=31).contains(&a) || !(1..=12).contains(&b) {
            return None;
        }
        let e = endung(d);
        let j = c.get(3).map(|x| int(x.as_str())).map(|j| if j < 100 { format!(" {}", zahl(j)) } else { format!(" {}", zahl(j)) }).unwrap_or_default();
        let nach = if c.get(3).is_none() && c[0].ends_with(' ') { " " } else { "" };
        Some(format!("{}{e} {}{e}{j}{nach}", ordnung(a), ordnung(b)))
    });
    let t = ersetze(&t, &DE_ZEIT, |c, _| {
        let (h, m) = if c.get(1).is_some() { (int(&c[1]), int(&c[2])) } else { (int(&c[4]), int(&c[5])) };
        if h > 24 || m > 59 {
            return None;
        }
        let s = if h == 1 { "ein".into() } else { zahl(h) };
        Some(if m == 0 { format!("{s} Uhr") } else { format!("{s} Uhr {}", zahl(m)) })
    });
    let t = ersetze(&t, &DE_ORD, |c, d| {
        let mut e = endung(d);
        if e == "er" && !MONATE.split('|').any(|m| &c[3] == m) {
            // „Kapitel“, „Jahrhundert“, „Mal“ sind sächlich, „Etage“ weiblich
            let w = c[3].to_lowercase();
            if ["jahrhundert", "kapitel", "mal", "jahr", "regiment", "obergeschoss", "lebensjahr", "untergeschoss", "jh."].iter().any(|x| w.starts_with(x)) {
                e = "es";
            } else if ["etage", "klasse", "szene", "woche", "reihe", "stunde", "auflage", "runde", "generation", "division", "armee"].contains(&w.as_str()) {
                e = "e";
            }
        }
        Some(format!("{}{e} {}", ordnung(int(&c[1])), &c[3]))
    });
    let t = ersetze(&t, &ROEM_KAPITEL, |c, _| Some(format!("{} {}", &c[1], zahl(roman(&c[2])?))));
    let t = ersetze(&t, &ROEM_NAME, |c, _| {
        if c[2].len() < 2 && !HERRSCHER.contains(&&c[1]) && !FRAUEN.contains(&&c[1]) {
            return None;
        }
        let o = format!("{}e", ordnung(roman(&c[2])?));
        let g: String = o[..1].to_uppercase() + &o[1..];
        Some(format!("{} {} {g}", &c[1], if FRAUEN.contains(&&c[1]) { "die" } else { "der" }))
    });
    let t = ersetze(&t, &DE_GELD, |c, _| {
        let n = int(&c[1]);
        let w = match &c[3] { "€" | "EUR" => "Euro", "DM" => "Mark", "CHF" => "Franken", "$" => "Dollar", "£" => "Pfund", x => x };
        let z = if n == 1 { if w == "Mark" { "eine".into() } else { "ein".into() } } else { zahl(n) };
        Some(match c.get(2).map(|x| x.as_str()) { None | Some("-" | "00") => format!("{z} {w}"), Some(x) => format!("{z} {w} {}", zahl(int(x))) })
    });
    let t = kuerzel(&t, &DE_EINHEIT);
    let t = ersetze(&t, &DE_ZAHL, |c, _| {
        let (a, b) = c[0].split_once(',').map_or((&c[0], None), |(a, b)| (a, Some(b)));
        let rest = t[c.get(0).unwrap().end()..].trim_start();
        let s = if a.len() > 13 || (a.len() > 1 && a.starts_with('0')) { digits(a, true) } else if a == "1" && b.is_none() && rest.starts_with(|c: char| c.is_alphabetic()) { "ein".into() } else { zahl(int(a)) };
        Some(match b { Some(b) => format!("{s} Komma {}", digits(b, true)), None => s })
    });
    t.replace('&', " und ").replace('+', " plus ").replace('=', " gleich ").replace('€', "Euro")
}
fn englisch(t: &str) -> String {
    let t = kuerzel(t, &EN_KURZ);
    let t = ersetze(&t, &EN_ZEIT, |c, _| {
        let (h, m) = (int(&c[1]), int(&c[2]));
        (h < 25 && m < 60).then(|| match m { 0 => format!("{} o'clock", number(h)), 1..=9 => format!("{} oh {}", number(h), number(m)), _ => format!("{} {}", number(h), number(m)) })
    });
    let t = ersetze(&t, &EN_GELD, |c, _| {
        let n = int(&c[2]);
        let (e, m) = match &c[1] { "$" => ("dollar", "dollars"), "£" => ("pound", "pounds"), _ => ("euro", "euros") };
        let s = format!("{} {}", number(n), if n == 1 { e } else { m });
        Some(match c.get(3).map(|x| int(x.as_str())) { None | Some(0) => s, Some(x) => format!("{s} {}", number(x)) })
    });
    let t = ersetze(&t, &EN_ORD, |c, _| Some(ordinal(int(&c[1]))));
    let t = ersetze(&t, &ROEM_KAPITEL, |c, _| Some(format!("{} {}", &c[1], number(roman(&c[2])?))));
    let t = ersetze(&t, &NAME_ROEM, |c, _| (HERRSCHER.contains(&&c[1]) || FRAUEN.contains(&&c[1])).then(|| roman(&c[2]).map(|n| format!("{} the {}", &c[1], ordinal(n)))).flatten());
    let t = kuerzel(&t, &EN_EINHEIT);
    let t = ersetze(&t, &EN_ZAHL, |c, _| {
        let (a, b) = c[0].split_once('.').map_or((&c[0], None), |(a, b)| (a, Some(b)));
        let s = if a.len() > 13 || (a.len() > 1 && a.starts_with('0')) { digits(a, false) } else if a.len() == 4 && b.is_none() { year(int(a)) } else { number(int(a)) };
        Some(match b { Some(b) => format!("{s} point {}", digits(b, false)), None => s })
    });
    t.replace('&', " and ").replace('+', " plus ").replace('=', " equals ")
}
/// Fertig zum Sprechen: ausgeschrieben, ohne Zeichen, die niemand liest.
pub fn speakable(t: &str, lang: &str, own: &[(String, String)]) -> String {
    let mut t: String = t.chars().filter_map(|c| match c {
        '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{feff}' => None,
        '\u{a0}' | '\u{202f}' | '\u{2009}' | '\n' | '\t' => Some(' '),
        '\u{2011}' => Some('-'),
        '’' | '‘' | '´' | '`' => Some('\''),
        '„' | '“' | '”' | '«' | '»' | '‚' | '‹' | '›' | '"' => Some('"'),
        '*' | '_' | '#' | '|' | '~' | '^' | '\\' | '<' | '>' | '[' | ']' | '{' | '}' => Some(' '),
        c => Some(c),
    }).collect();
    for (a, b) in own {
        if let Ok(r) = Regex::new(&format!(r"\b{}('s|s)?\b", regex::escape(a))) {
            t = r.replace_all(&t, |c: &Captures| format!("{b}{}", c.get(1).map_or("", |x| x.as_str().trim_start_matches('\'')))).into_owned();
        }
    }
    t = match lang {
        "de" => deutsch(&t),
        "en" => englisch(&t),
        _ => t,
    };
    // Gedankenstrich als Pause; Anführungszeichen hört man nicht
    let t = t.replace('/', " ").replace('"', "");
    let t = Regex::new(r"\s*[–—]\s*").unwrap().replace_all(&t, ", ").into_owned();
    let t = Regex::new(r"\s+([,.;:!?…])").unwrap().replace_all(&t, "$1").into_owned();
    let t = Regex::new(r"([,;:]\s*)+([,.!?…])").unwrap().replace_all(&t, "$2").into_owned();
    let t = Regex::new(r"([!?…]),").unwrap().replace_all(&t, "$1").into_owned();
    RAUM.replace_all(&t, " ").trim().trim_start_matches([',', '.', ';', ':', ' ']).to_string()
}
/// Lange Sätze an Satzzeichen teilen: Das Modell verträgt rund 300 Zeichen am Stück.
pub fn pieces(t: &str, max: usize) -> Vec<String> {
    let mut o: Vec<String> = vec![];
    let mut rest = t.trim();
    while rest.chars().count() > max {
        let grenze = rest.char_indices().nth(max).map_or(rest.len(), |x| x.0);
        let kopf = &rest[..grenze];
        let i = [". ", "! ", "? ", "… ", "; ", ": ", ", ", " "].iter().find_map(|z| kopf.rfind(z).filter(|i| *i > grenze / 4).map(|i| i + z.len())).unwrap_or(grenze);
        o.push(rest[..i].trim().to_string());
        rest = rest[i..].trim_start();
    }
    if !rest.is_empty() {
        o.push(rest.to_string());
    }
    o
}
#[cfg(test)]
mod tests {
    use super::*;
    fn de(a: &str, b: &str) {
        assert_eq!(speakable(a, "de", &[]), b);
    }
    #[test]
    fn zahlen() {
        for (n, s) in [(0, "null"), (1, "eins"), (7, "sieben"), (16, "sechzehn"), (21, "einundzwanzig"), (30, "dreißig"), (101, "einhunderteins"), (999, "neunhundertneunundneunzig"), (1000, "eintausend"), (1250, "zwölfhundertfünfzig"), (1924, "neunzehnhundertvierundzwanzig"), (2019, "zweitausendneunzehn"), (21001, "einundzwanzigtausendeins"), (1_000_000, "eine Million"), (3_200_001, "drei Millionen zweihunderttausendeins")] {
            assert_eq!(zahl(n), s);
        }
        for (n, s) in [(1, "erst"), (3, "dritt"), (7, "siebt"), (8, "acht"), (12, "zwölft"), (19, "neunzehnt"), (20, "zwanzigst"), (24, "vierundzwanzigst"), (101, "einhunderterst"), (100, "einhundertst")] {
            assert_eq!(ordnung(n), s);
        }
        assert_eq!(number(1250), "one thousand two hundred and fifty");
        assert_eq!(ordinal(22), "twenty-second");
        assert_eq!(ordinal(40), "fortieth");
        assert_eq!(year(1905), "nineteen oh five");
        assert_eq!((roman("VIII"), roman("MCMXC"), roman("MILD"), roman("IIII")), (Some(8), Some(1990), None, None));
    }
    #[test]
    fn deutsche_saetze() {
        de("Im Jahr 1924 zahlte sie 3,50 Mark für 12 Eier.", "Im Jahr neunzehnhundertvierundzwanzig zahlte sie drei Mark fünfzig für zwölf Eier.");
        de("Dr. Meyer wohnte z. B. in der Bahnhofstr. 17, 2. Stock.", "Doktor Meyer wohnte zum Beispiel in der Bahnhofstraße siebzehn, zweiter Stock.");
        de("Um 17:30 Uhr am 24. Dezember 1989 klingelte es.", "Um siebzehn Uhr dreißig am vierundzwanzigsten Dezember neunzehnhundertneunundachtzig klingelte es.");
        de("Am 3.5.2019 kamen 1.250 Gäste, also ca. 40 % mehr.", "Am dritten fünften zweitausendneunzehn kamen zwölfhundertfünfzig Gäste, also zirka vierzig Prozent mehr.");
        de("Heinrich VIII. hatte sechs Frauen, Elisabeth II. keine.", "Heinrich der Achte hatte sechs Frauen, Elisabeth die Zweite keine.");
        de("Die Straße war 5 km lang und bei 30 °C kaum zu gehen.", "Die Straße war fünf Kilometer lang und bei dreißig Grad Celsius kaum zu gehen.");
        de("„Nein!“, schrie er. „Nicht jetzt …“", "Nein! schrie er. Nicht jetzt…");
        de("Der 2. Weltkrieg endete 1945. Danach kam Karl V. zurück.", "Der zweite Weltkrieg endete neunzehnhundertfünfundvierzig. Danach kam Karl der Fünfte zurück.");
        de("In der 3. Reihe saß er – allein – und fror.", "In der dritten Reihe saß er, allein, und fror.");
        de("Sie wurde 17. Danach zog sie aus.", "Sie wurde siebzehn. Danach zog sie aus.");
        de("Äpfel, Birnen usw. Dann ging er.", "Äpfel, Birnen und so weiter. Dann ging er.");
        de("Es kostete 1.299,99 € und 1 Euro.", "Es kostete zwölfhundertneunundneunzig Euro neunundneunzig und ein Euro.");
        de("Ruf 0172 an, 0,5 l Milch, 1 Hund.", "Ruf null eins sieben zwei an, null Komma fünf Liter Milch, ein Hund.");
        de("Kapitel IV beginnt um 9:00.", "Kapitel vier beginnt um neun Uhr.");
        de("Ich, sagte J. K. und ging.", "Ich, sagte J. K. und ging.");
    }
    #[test]
    fn englische_saetze() {
        let en = |a: &str, b: &str| assert_eq!(speakable(a, "en", &[]), b);
        en("In 1924 Mr. Smith paid $3.50 for 12 eggs at 7:05.", "In nineteen twenty-four Mister Smith paid three dollars fifty for twelve eggs at seven oh five.");
        en("Henry VIII, the 2nd son, had 1,250 guests.", "Henry the eighth, the second son, had one thousand two hundred and fifty guests.");
    }
    #[test]
    fn eigene_aussprache() {
        let o = [("Siobhán".to_string(), "Schiwon".to_string())];
        assert_eq!(speakable("Siobhán lachte. Siobháns Hut fiel.", "de", &o), "Schiwon lachte. Schiwons Hut fiel.");
    }
    #[test]
    fn stuecke() {
        let t = "Ein Satz mit Komma, und noch einem. ".repeat(20);
        let p = pieces(&t, 300);
        assert!(p.iter().all(|x| x.chars().count() <= 300) && p.len() >= 2);
        assert_eq!(RAUM.replace_all(&p.join(" "), " "), t.trim());
        assert_eq!(pieces(&"ä".repeat(700), 300).len(), 3);
    }
}
