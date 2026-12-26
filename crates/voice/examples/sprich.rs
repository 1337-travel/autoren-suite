//! `sprich <Ordner> <Sprache> <Stimme> <Schritte> <Ziel.wav> <Text>`
fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let v = suite_voice::Voice::load(a[0].as_ref())?;
    let t = suite_voice::text::speakable(&a[5], &a[1], &[]);
    let s = std::time::Instant::now();
    let x = v.say(&t, &a[1], a[2].parse()?, 1.0, a[3].parse()?)?;
    println!("{t}\n  {:.1} s Ton in {:.1} s", x.len() as f32 / suite_voice::RATE as f32, s.elapsed().as_secs_f32());
    Ok(std::fs::write(&a[4], suite_voice::wav(&x))?)
}
