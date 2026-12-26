use suite_relay::{start, Config};
fn main() -> anyhow::Result<()> {
    let e = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.into());
    let mb = |k: &str, d: u64| e(k, "").parse::<u64>().unwrap_or(d) * 1_000_000;
    let c = Config { dir: e("ABGLEICH_ORDNER", "./abgleich-daten").into(), invite: e("ABGLEICH_EINLADUNG", ""), max_file: mb("ABGLEICH_DATEI_MB", 200), max_room: mb("ABGLEICH_RAUM_MB", 5000) };
    if c.invite.is_empty() {
        eprintln!("Achtung: ABGLEICH_EINLADUNG ist leer, jeder kann hier Räume anlegen.");
    }
    let (_s, port) = start(&e("ABGLEICH_ADRESSE", "127.0.0.1:8090"), c)?;
    println!("Abgleich läuft auf Port {port}");
    loop {
        std::thread::park();
    }
}
