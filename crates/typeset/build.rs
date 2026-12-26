use std::io::Write;
fn main() {
    let dir = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../assets/fonts");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut v: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().into_string().unwrap()).filter(|n| n.ends_with(".ttf") || n.ends_with(".otf")).collect();
    v.sort();
    let out = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("fonts.rs");
    let mut f = std::fs::File::create(out).unwrap();
    writeln!(f, "static FONT_DATA: &[&[u8]] = &[").unwrap();
    for n in v {
        writeln!(f, "include_bytes!({:?}),", dir.join(n).canonicalize().unwrap()).unwrap();
    }
    writeln!(f, "];").unwrap();
}
