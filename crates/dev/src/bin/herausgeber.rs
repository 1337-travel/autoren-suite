//! Werkzeug des Herausgebers: Schlüssel erzeugen, Updates und Lizenzen unterschreiben. Gehört nicht zum ausgelieferten Programm.
use anyhow::{bail, Context, Result};
use ed25519_dalek::{Signer, SigningKey};
use serde_json::{json, Value};
fn key(p: &str) -> Result<SigningKey> {
    let t = std::fs::read_to_string(p).with_context(|| format!("Schlüsseldatei {p}"))?;
    let h = t.lines().rev().find(|l| l.trim().len() == 64).context("In der Datei steht kein Schlüssel")?;
    Ok(SigningKey::from_bytes(&hex::decode(h.trim())?.try_into().ok().context("Schlüssel hat die falsche Länge")?))
}
fn sign(k: &SigningKey, v: Value) -> String {
    let t = v.to_string();
    json!({"inhalt": t, "signatur": hex::encode(k.sign(t.as_bytes()).to_bytes())}).to_string()
}
fn main() -> Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let s: Vec<&str> = a.iter().map(|x| x.as_str()).collect();
    match s[..] {
        ["schluessel", geheim, offen] => {
            if std::path::Path::new(geheim).exists() {
                bail!("{geheim} gibt es schon. Ein neuer Schlüssel macht alle ausgelieferten Programme blind für Updates.");
            }
            let mut b = [0u8; 32];
            getrandom::fill(&mut b).map_err(|e| anyhow::anyhow!("{e}"))?;
            let k = SigningKey::from_bytes(&b);
            std::fs::write(geheim, format!("Geheimer Schlüssel der Autoren-Suite.\nMit ihm werden Updates und Lizenzen unterschrieben. Niemandem geben, nicht ins Internet stellen, an zwei Orten aufheben.\nGeht er verloren, bekommen bestehende Installationen keine Updates mehr.\n\n{}\n", hex::encode(b)))?;
            std::fs::write(offen, hex::encode(k.verifying_key().to_bytes()))?;
        }
        ["update", geheim, installer, version, url, anteil, notizen, ziel] => {
            use sha2::{Digest, Sha256};
            let b = std::fs::read(installer)?;
            let n: Value = serde_json::from_str(notizen).context("Notizen: {\"de\": …, \"en\": …}")?;
            let v = json!({"version": version, "datum": chrono::Local::now().format("%Y-%m-%d").to_string(), "anteil": anteil.parse::<u64>()?, "druckdaten": serde_json::from_str::<Value>(include_str!("../../../typeset/src/druckdaten.json"))?, "notizen": n, "windows": {"url": url, "sha256": hex::encode(Sha256::digest(&b)), "groesse": b.len()}, "linux": {"seite": "https://github.com/1337-travel/autoren-suite/releases/latest"}});
            std::fs::write(ziel, sign(&key(geheim)?, v))?;
        }
        ["lizenz", geheim, name, stufe, plaetze, updates_bis, bestellung, ziel] => {
            use sha2::{Digest, Sha256};
            let v = json!({"art": "lizenz", "name": name, "stufe": stufe, "plaetze": plaetze.parse::<u32>()?, "updates_bis": updates_bis, "bestellung": hex::encode(Sha256::digest(bestellung.as_bytes())), "ausgestellt": chrono::Local::now().format("%Y-%m-%d").to_string()});
            std::fs::write(ziel, sign(&key(geheim)?, v))?;
        }
        ["daten", geheim, quelle, ziel] => std::fs::write(ziel, sign(&key(geheim)?, serde_json::from_slice(&std::fs::read(quelle)?)?))?,
        _ => bail!("herausgeber schluessel <geheim> <offen>\nherausgeber update <geheim> <installer> <version> <url> <anteil 1-100> <notizen-json> <ziel>\nherausgeber lizenz <geheim> <name> <stufe> <plätze> <updates bis> <bestellnummer> <ziel>\nherausgeber daten <geheim> <quelle.json> <ziel>"),
    }
    Ok(())
}
