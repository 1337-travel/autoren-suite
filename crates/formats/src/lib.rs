pub mod rtf;
pub mod screenplay;
pub mod scriv;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rtf_lesen() {
        let r = rtf::read(br#"{\rtf1\ansi\ansicpg1252{\fonttbl{\f0 Times;}}{\*\expandedcolortbl;;}\pard\f0 Der \b fette\b0  M\'fcller sagte: \'84Ja\'93 \u8211 ? und \i kursiv\i0 .{\footnote Eine \i Note\i0 .}\par
\pard\qc * * *\par
\pard Zweiter\~Absatz mit {\field{\*\fldinst{HYPERLINK "https://a.de"}}{\fldrslt Link}}.\
Mac-Absatz \uc0\u55357 \u56832 .}"#);
        let k: Vec<&str> = r.content.iter().map(|b| b.kind.as_str()).collect();
        assert_eq!(k, ["paragraph", "scene_break", "paragraph", "paragraph"], "{}", r.plain());
        assert_eq!(r.content[0].plain(), "Der fette Müller sagte: „Ja“ – und kursiv.");
        assert_eq!(r.content[0].content.last().unwrap().attr("text"), "Eine *Note*.");
        assert_eq!(r.content[2].plain(), "Zweiter\u{A0}Absatz mit Link.");
        assert_eq!(r.content[3].plain(), "Mac-Absatz 😀.");
    }
    #[test]
    fn scrivener() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join("Roman.scriv");
        std::fs::create_dir_all(d.join("Files/Data/A1")).unwrap();
        std::fs::write(d.join("Files/Data/A1/content.rtf"), br"{\rtf1 Hallo Welt.}").unwrap();
        std::fs::write(d.join("Files/Data/A1/synopsis.txt"), "Kurz").unwrap();
        std::fs::write(d.join("Roman.scrivx"), r#"<?xml version="1.0"?><ScrivenerProject Version="2.0"><Binder>
<BinderItem UUID="D" Type="DraftFolder"><Title>Manuskript</Title><Children><BinderItem UUID="K" Type="Folder"><Title>Kapitel Eins</Title><Children><BinderItem UUID="A1" Type="Text"><Title>Anfang</Title><MetaData><LabelID>1</LabelID><IncludeInCompile>No</IncludeInCompile></MetaData></BinderItem></Children></BinderItem></Children></BinderItem>
<BinderItem UUID="R" Type="ResearchFolder"><Title>Recherche</Title></BinderItem></Binder>
<LabelSettings><Labels><Label ID="-1">Kein</Label><Label ID="1" Color="1.0 0.0 0.0">Rot</Label></Labels></LabelSettings></ScrivenerProject>"#).unwrap();
        let s = scriv::read(&d).unwrap();
        assert_eq!(s.draft.iter().map(|i| i.kind.as_str()).collect::<Vec<_>>(), ["manuscript", "chapter", "scene"]);
        assert_eq!(s.draft[2].text.as_ref().unwrap().plain(), "Hallo Welt.");
        assert_eq!(s.draft[2].meta, serde_json::json!({"synopsis":"Kurz","compile":false,"label":"Rot"}));
        assert_eq!(s.labels, [("Rot".to_string(), "#ff0000".to_string())]);
    }
    #[test]
    fn drehbuch_rundweg() {
        let src = "Title: Die Mühle\nAuthor: Ben\n\n# Akt 1\n\n= Es beginnt.\n\nINNEN. MÜHLE - NACHT #12#\n\nRegen. Der *alte* Müller **wartet**.\nEr hört etwas.\n\nMÜLLER\n(leise)\nWer da?\n\nANNA ^\nIch.\n\n> SCHNITT AUF:\n\n.TRAUMBILD\n\n> Ende <\n";
        let s = screenplay::read_fountain(src);
        let k: Vec<String> = s.blocks.iter().map(|b| if b.kind == "screenplay" { b.attr("kind").to_string() } else { b.kind.clone() }).collect();
        assert_eq!(k, ["heading", "paragraph", "scene", "action", "character", "paren", "dialogue", "character", "dialogue", "transition", "scene", "action"]);
        assert_eq!(s.blocks[2].attr("number"), "12");
        let again = screenplay::read_fountain(&screenplay::write_fountain(&s.title, &s.blocks));
        assert_eq!(again.blocks, s.blocks, "{}", screenplay::write_fountain(&s.title, &s.blocks));
        assert_eq!(again.title, s.title);
        let f = screenplay::write_fdx("Die Mühle", "Ben", &s.blocks[2..]);
        let r = screenplay::read_fdx(&f).unwrap();
        assert_eq!(r.blocks.iter().map(|b| b.plain()).collect::<Vec<_>>(), s.blocks[2..].iter().map(|b| b.plain()).collect::<Vec<_>>());
        assert!(f.contains("<DualDialogue>"));
        assert!(r.blocks.iter().any(|b| b.attr_b("dual")));
    }
}
