//! Test books: created prose text with a fixed random number, with a chapter with all the building blocks.
use crate::doc::{Mark, Node};
use serde_json::{json, Value};

pub type Item = (Option<usize>, String, String, Value, Option<Node>);

pub struct Rng(pub u64);
impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    pub fn pick<'a, T: ?Sized>(&mut self, v: &[&'a T]) -> &'a T {
        v[self.below(v.len())]
    }
}
const WHO: [&str; 12] = ["Anna", "Jakob", "die Müllerin", "der alte Fährmann", "Tilda", "Kommissar Brandt", "ihre Schwester", "der Junge", "Frau Lindenau", "niemand", "der Wirt", "Marek"];
const VERB: [&str; 16] = ["öffnete", "betrachtete", "vergaß", "suchte", "fand", "verlor", "beschrieb", "fürchtete", "liebte", "verkaufte", "reparierte", "verbarg", "zählte", "zerriss", "trug", "erkannte"];
const OBJ: [&str; 18] = ["den Brief", "die Tür zum Speicher", "das Hochwasserregister", "den Schlüssel", "die alte Fotografie", "das Schweigen im Haus", "den Donaudampfschifffahrtskalender", "eine Tasse Tee", "die Wahrheit", "den Hund", "das Versprechen vom letzten Winter", "die Landkarte", "den Mantel ihres Vaters", "die Silhouette am Ufer", "das Fenster", "den Namen auf dem Grabstein", "die Rechnung", "jede einzelne Stufe"];
const ADV: [&str; 14] = ["langsam", "ohne ein Wort", "wie jeden Morgen", "zum ersten Mal", "mit zitternden Fingern", "viel zu spät", "im Halbdunkel der Küche", "lange vor Sonnenaufgang", "trotz des Regens", "heimlich", "noch einmal", "am Ende des Flurs", "hinter dem Mühlrad", "in aller Ruhe"];
const LINK: [&str; 10] = ["und", "aber", "weil es dunkel war, und", "obwohl der Fluss stieg, denn", "während draußen der Wind an den Fensterläden riss und", "doch", "bevor", "als", "sodass", "wobei"];
const SAY: [&str; 10] = ["Das glaube ich dir nicht", "Wir müssen gehen", "Hast du die Tür abgeschlossen", "Es war nie so gemeint", "Frag deinen Bruder", "Morgen ist auch noch ein Tag", "Du hättest schreiben können", "Hier war seit Jahren niemand mehr", "Sag ihr nichts davon", "Vielleicht irre ich mich"];
const TITLE: [&str; 12] = ["Das Hochwasser", "Am anderen Ufer", "Ein Brief ohne Absender", "Die Mühle", "Nachtzug", "Was der Fährmann wusste", "Schnee im April", "Der Speicher", "Tilda", "Ein leeres Haus", "Rauch", "Der letzte Gast"];

fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}
pub fn sentence(r: &mut Rng) -> String {
    let mut s = format!("{} {} {} {}", cap(r.pick(&WHO)), r.pick(&VERB), r.pick(&OBJ), r.pick(&ADV));
    if r.below(3) == 0 {
        s = format!("{s}, {} {} {} {}", r.pick(&LINK), r.pick(&WHO), r.pick(&VERB), r.pick(&OBJ));
    }
    s + if r.below(20) == 0 { "!" } else { "." }
}
pub fn para(r: &mut Rng) -> Node {
    if r.below(3) == 0 {
        let q = r.below(4) == 0;
        return Node::para(&format!("„{}{}“, sagte {}. {}", r.pick(&SAY), if q { "?" } else { "" }, r.pick(&WHO), if r.below(2) == 0 { sentence(r) } else { String::new() }).trim_end().to_string());
    }
    let n = 1 + r.below(7);
    let mut c: Vec<Node> = vec![];
    for i in 0..n {
        let t = sentence(r) + if i + 1 < n { " " } else { "" };
        let mut x = Node::text(&t);
        if r.below(40) == 0 {
            x.marks.push(Mark::new("em"));
        }
        c.push(x);
        if r.below(400) == 0 {
            c.push(Node::new("footnote").with("text", "Siehe das *Hochwasserregister* der Stadt, Band 3."));
        }
    }
    let mut p = Node::new("paragraph").children(c);
    p.normalize();
    p
}
pub fn scene(r: &mut Rng, words: usize) -> Node {
    let mut v = vec![];
    let mut n = 0;
    while n < words {
        let p = para(r);
        n += p.plain().split_whitespace().count();
        v.push(p);
    }
    Node::doc(v)
}
/// Generate a novel with parts, chapters and scenes near the requested word count.
pub fn novel(words: usize, seed: u64) -> Vec<Item> {
    let mut r = Rng(seed | 1);
    let mut v: Vec<Item> = vec![];
    let mut n = 0;
    let mut part = 0;
    let mut ch = 0;
    while n < words {
        if ch % 12 == 0 && words > 40_000 {
            part = v.len();
            v.push((None, "part".into(), format!("Teil {}", ["Eins", "Zwei", "Drei", "Vier", "Fünf", "Sechs", "Sieben", "Acht"][(ch / 12) % 8]), json!({}), None));
        }
        let c = v.len();
        v.push((if words > 40_000 { Some(part) } else { None }, "chapter".into(), TITLE[ch % 12].into(), json!({}), None));
        for s in 0..2 + r.below(3) {
            let w = 700 + r.below(1400);
            let syn = sentence(&mut r);
            v.push((Some(c), "scene".into(), format!("Szene {}", s + 1), json!({"synopsis": syn}), Some(scene(&mut r, w.min(words)))));
            n += w;
        }
        ch += 1;
    }
    v
}
/// A chapter that uses every building block of the schema.
pub fn everything(image: Option<&str>) -> Node {
    let p = |t: &str| Node::para(t);
    let cell = |k: &str, t: &str| Node::new(k).children(vec![Node::para(t)]);
    let row = |k: &str, a: &str, b: &str| Node::new("table_row").children(vec![cell(k, a), cell(k, b)]);
    let li = |t: &str| Node::new("list_item").children(vec![Node::para(t)]);
    let m = |t: &str, k: &str| {
        let mut n = Node::text(t);
        n.marks.push(Mark::new(k));
        n
    };
    let mut v = vec![
        Node::new("paragraph").children(vec![
            Node::text("Normal, "), m("kursiv", "em"), Node::text(", "), m("fett", "strong"), Node::text(", "), m("unterstrichen", "underline"), Node::text(", "), m("gestrichen", "strike"), Node::text(", H"), m("2", "sub"), Node::text("O, m"), m("2", "sup"), Node::text(", "), m("Kapitälchen", "smallcaps"), Node::text(", "), m("Code #[x]", "code"), Node::text(" und Sonderzeichen: * _ # $ \\ @ < > [ ] ` ~ € „so“."),
            Node::new("footnote").with("text", "Eine Fußnote mit *Betonung*."),
            Node::new("index_mark").with("term", "Mühle").with("sub", "alte"),
            Node::new("index_mark").with("term", "Ähre"),
            Node::new("index_mark").with("term", "Brandt, Karl").with("register", "personen"),
        ]),
        Node::new("heading").with("level", 2).children(vec![Node::text("Eine Zwischenüberschrift")]),
        Node::new("paragraph").children(vec![Node::text("Ein Beleg"), Node::new("citation").with("keys", "mann1901").with("locator", "12"), Node::text(".")]),
        Node::new("blockquote").children(vec![p("Ein Zitat, das eingerückt steht und lang genug ist, um über mehr als eine Zeile zu laufen, damit man den Einzug auch sieht.")]),
        Node::new("callout").with("title", "Merke").children(vec![p("Ein Kasten mit Hinweis.")]),
        Node::new("bullet_list").children(vec![li("Erstens"), li("Zweitens")]),
        Node::new("ordered_list").with("start", 3).children(vec![li("Drei"), li("Vier")]),
        Node::new("table").children(vec![row("table_header", "Jahr", "Pegel"), row("table_cell", "1845", "6,24 m"), row("table_cell", "1862", "5,90 m")]),
        Node::new("verse").children(vec![Node::text("Der Fluss steht still,"), Node::new("hard_break"), Node::text("das Rad dreht sich weiter.")]),
        Node::new("scene_break"),
        Node::new("code_block").children(vec![Node::text("let x = 1;\n#set text()")]),
        Node::para("Rechtsbündig.").with("align", "right"),
        Node::para("Zentriert.").with("align", "center"),
    ];
    if let Some(s) = image {
        v.push(Node::new("image").with("src", s).with("alt", "Eine Mühle am Fluss").with("caption", "Die Mühle").with("width", 60));
    }
    Node::doc(v)
}
