fn main() {
    let v: Vec<String> = std::env::args().collect();
    let t = std::time::Instant::now();
    let s = suite_spell::Speller::load(std::path::Path::new(&format!("{}.aff", v[1])), std::path::Path::new(&format!("{}.dic", v[1])), &v[2]).unwrap();
    let c = s.check(&v[3], &|_: &str| false);
    let u: Vec<u16> = v[3].encode_utf16().collect();
    println!("{} {:?}: {:?}", v[1], t.elapsed(), c.iter().map(|m| String::from_utf16_lossy(&u[m.from..m.to])).collect::<Vec<_>>());
}
