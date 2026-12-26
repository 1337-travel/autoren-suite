//! Appearance of the e-book. Readers overwrite font and size, which is why the first chapter, distances and separators characterize the image.
pub const THEMES: [(&str, &str); 12] = [
    ("klassik", ""),
    ("modern", "body { font-family: sans-serif; } p { text-align: left; } h1 { font-weight: 700; font-size: 1.9em; margin-top: 3.4em; letter-spacing: -0.01em; } h1 .nr { font-size: 0.45em; }"),
    ("schlicht", "h1 { font-weight: normal; font-style: italic; }"),
    ("roman", "h1 { text-align: center; font-weight: normal; font-size: 1.7em; margin: 4em 0 2.4em; } h1 .nr { font-size: 0.55em; letter-spacing: 0.12em; }"),
    ("spannung", "h1 { font-family: sans-serif; font-weight: 700; font-size: 1.5em; margin: 3em 0 1.6em; padding-bottom: 0.5em; border-bottom: 0.18em solid currentColor; } h1 .nr { font-size: 1.9em; font-weight: 700; margin-bottom: 0.1em; letter-spacing: 0; }"),
    ("fantasy", "h1 { text-align: center; font-weight: normal; font-size: 1.8em; margin: 2.6em 0 2em; padding: 0.9em 0; border-top: 1px solid currentColor; border-bottom: 1px solid currentColor; font-variant: small-caps; } h1 .nr { font-size: 0.6em; }"),
    ("liebe", "h1 { text-align: center; font-weight: normal; font-style: italic; font-size: 2em; margin: 3.2em 0 2em; } h1 .nr { font-style: normal; font-size: 0.45em; letter-spacing: 0.15em; } .sep { font-style: italic; font-size: 1.2em; }"),
    ("literarisch", "h1 { font-weight: normal; font-size: 1.35em; margin: 6em 0 2.6em; } h1 .nr { font-size: 0.8em; } p { text-indent: 1.6em; } body { line-height: 1.55; }"),
    ("jugend", "h1 { text-align: left; font-weight: 700; font-size: 1.7em; margin: 2.4em 0 1.2em; } h1 .nr { font-size: 2.2em; font-weight: 700; line-height: 1; margin-bottom: 0.15em; letter-spacing: 0; } body { line-height: 1.6; } p { text-align: left; }"),
    ("maerchen", "h1 { text-align: center; font-weight: normal; font-size: 1.9em; margin: 2.8em 0 1.6em; } h1::after { content: \"\\2766\"; display: block; font-size: 0.7em; margin-top: 0.7em; } body { line-height: 1.6; }"),
    ("sachbuch", "h1 { font-family: sans-serif; font-weight: 700; font-size: 1.7em; margin: 1.8em 0 1.2em; } h2, h3, h4 { font-family: sans-serif; } h1 .nr { font-size: 0.6em; } p { text-indent: 0; margin-bottom: 0.7em; text-align: left; } .kasten { border-left-width: 0.4em; }"),
    ("ratgeber", "h1 { font-family: sans-serif; font-weight: 700; font-size: 1.8em; margin: 1.4em 0 1em; padding: 0.6em 0.7em; background-color: #ececec; color: #1a1a1a; } h2, h3, h4 { font-family: sans-serif; } p { text-indent: 0; margin-bottom: 0.8em; text-align: left; } .kasten { border: 1px solid #595959; border-radius: 0.5em; background-color: #f7f7f7; }"),
];
pub fn css(id: &str) -> &'static str {
    THEMES.iter().find(|t| t.0 == id).map_or("", |t| t.1)
}
