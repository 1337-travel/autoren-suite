//! Abgleich über einen beliebigen gemeinsamen Ordner (Nextcloud, Dropbox, USB …), Ende-zu-Ende verschlüsselt.
//! Jede Datei hat genau ein schreibendes Gerät, deshalb entstehen keine Konfliktkopien.
use crate::remote::Remote;
use crate::{write_file, App, A};
use anyhow::{anyhow, bail, Context, Result};
use argon2::Argon2;
use chacha20poly1305::{aead::{Aead, Payload}, KeyInit, XChaCha20Poly1305, XNonce};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use suite_core::project::{new_id, Project};

pub(crate) fn rnd<const N: usize>() -> Result<[u8; N]> {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).map_err(|e| anyhow!("Kein Zufall verfügbar: {e}"))?;
    Ok(b)
}
fn derive(pass: &str, salt: &[u8]) -> Result<[u8; 32]> {
    let mut k = [0u8; 32];
    // 64 MiB, 3 Durchläufe
    let p = argon2::Params::new(65536, 3, 1, Some(32)).map_err(|e| anyhow!("{e}"))?;
    Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, p).hash_password_into(pass.as_bytes(), salt, &mut k).map_err(|e| anyhow!("{e}"))?;
    Ok(k)
}
fn seal(k: &[u8; 32], name: &str, d: &[u8]) -> Result<Vec<u8>> {
    let n: [u8; 24] = rnd()?;
    let c = XChaCha20Poly1305::new(k.into()).encrypt(XNonce::from_slice(&n), Payload { msg: d, aad: name.as_bytes() }).map_err(|_| anyhow!("Verschlüsselung fehlgeschlagen"))?;
    Ok([&n[..], &c[..]].concat())
}
fn open(k: &[u8; 32], name: &str, d: &[u8]) -> Result<Vec<u8>> {
    if d.len() < 40 {
        bail!("Datei unvollständig");
    }
    XChaCha20Poly1305::new(k.into()).decrypt(XNonce::from_slice(&d[..24]), Payload { msg: &d[24..], aad: name.as_bytes() }).map_err(|_| anyhow!("Passwort falsch oder Datei beschädigt"))
}
/// Dateinamen verraten nichts über den Inhalt.
fn blind(k: &[u8; 32], s: &str) -> String {
    hex::encode(&Sha256::digest([&k[..], b"name", s.as_bytes()].concat())[..16])
}
fn h(d: &[u8]) -> String {
    hex::encode(&Sha256::digest(d)[..12])
}

const ABC: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
/// Wiederherstellungscode: 160 Bit in 8 Vierergruppen, ohne verwechselbare Zeichen.
fn new_code() -> Result<String> {
    let r: [u8; 32] = rnd()?;
    let c: Vec<char> = r.iter().map(|b| ABC[(*b & 31) as usize] as char).collect();
    Ok(c.chunks(4).map(|x| x.iter().collect::<String>()).collect::<Vec<_>>().join(" "))
}
/// Code unabhängig von Leerzeichen und Kleinschreibung vergleichen; Passwörter bleiben, wie sie sind.
fn as_code(s: &str) -> Option<String> {
    let c: String = s.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_uppercase();
    (c.len() == 32 && c.bytes().all(|b| ABC.contains(&b))).then_some(c)
}
/// Der Projektschlüssel ist zufällig. Passwort und Code verpacken ihn nur, deshalb kostet ein neues Passwort nichts.
fn wrap(secret: &str, k: &[u8; 32]) -> Result<Value> {
    let salt: [u8; 16] = rnd()?;
    Ok(json!({"salt": hex::encode(salt), "key": hex::encode(seal(&derive(secret, &salt)?, "schluessel", k)?)}))
}
fn unwrap(secret: &str, v: &Value) -> Result<[u8; 32]> {
    let k = derive(secret, &hex::decode(v["salt"].as_str().unwrap_or(""))?)?;
    open(&k, "schluessel", &hex::decode(v["key"].as_str().unwrap_or(""))?)?.try_into().map_err(|_| anyhow!("Schlüssel beschädigt"))
}
fn head(dir: &Path) -> Result<Value> {
    serde_json::from_slice(&std::fs::read(dir.join("abgleich.json")).map_err(|_| anyhow!("Der Abgleich-Ordner ist gerade nicht da: {}", dir.display()))?).context("Abgleich-Ordner ist beschädigt")
}
/// Mit Passwort, Wiederherstellungscode oder Einladung aufschließen. Eine Einladung bringt Name und Rolle mit.
fn unlock(dir: &Path, secret: &str) -> Result<([u8; 32], Option<Value>)> {
    let v = head(dir)?;
    if let Ok(k) = unwrap(secret, &v["passwort"]) {
        return Ok((k, None));
    }
    if let Some(c) = as_code(secret) {
        if let Ok(k) = unwrap(&c, &v["code"]) {
            return Ok((k, None));
        }
        for e in v["einladungen"].as_array().into_iter().flatten() {
            if let Ok(k) = unwrap(&c, e) {
                let who = hex::decode(e["wer"].as_str().unwrap_or("")).map_err(anyhow::Error::from).and_then(|b| open(&k, "einladung", &b)).and_then(|b| Ok(serde_json::from_slice::<Value>(&b)?))?;
                return Ok((k, Some(who)));
            }
        }
    }
    bail!("Passwort oder Wiederherstellungscode passt nicht zu diesem Abgleich-Ordner.")
}
/// Fingerabdruck des Schlüssels: verrät nichts, zeigt aber, ob dieses Gerät noch dazugehört.
fn print_of(k: &[u8; 32]) -> String {
    hex::encode(&Sha256::digest([b"kennung".as_slice(), k].concat())[..8])
}
fn found(dir: &Path, pass: &str) -> Result<([u8; 32], String)> {
    if dir.join("abgleich.json").exists() {
        bail!("Für dieses Projekt gibt es dort schon einen Abgleich. Auf diesem Gerät bitte über „Von anderem Gerät holen“ verbinden.");
    }
    std::fs::create_dir_all(dir.join("t"))?;
    std::fs::create_dir_all(dir.join("m"))?;
    let k: [u8; 32] = rnd()?;
    let code = new_code()?;
    let v = json!({"format": 1, "kennung": print_of(&k), "passwort": wrap(pass, &k)?, "code": wrap(&as_code(&code).unwrap(), &k)?});
    write_file(&dir.join("abgleich.json"), &serde_json::to_vec(&v)?)?;
    Ok((k, code))
}

/// Eigene Stände schreiben, fremde einlesen.
fn run(p: &mut Project, dir: &Path, k: &[u8; 32], here: &Value) -> Result<Value> {
    if head(dir)?["kennung"].as_str().is_some_and(|f| f != print_of(k)) {
        bail!("Dieses Gerät wurde vom Abgleich abgemeldet. Bitte neu verbinden.");
    }
    let dev = match p.meta("device") {
        Some(d) => d,
        None => {
            let d = new_id();
            p.set_meta("device", &d)?;
            d
        }
    };
    if !dir.join("abgleich.json").exists() {
        bail!("Der Abgleich-Ordner ist gerade nicht da: {}", dir.display());
    }
    let mut seen: Value = p.meta("sync_seen").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({}));
    let (mut sent, mut got) = (0, 0);
    let mut bad = vec![];
    // ---- Verzeichnis je Gerät: Zähler und Prüfsummen, mit dem Projektschlüssel versiegelt ----
    // Ein Server kann damit nicht unbemerkt einen alten Stand unterschieben. Verloren ginge dabei nichts, es fehlte nur Neues.
    let head_name = |d: &str| format!("{}.{d}.bin", blind(k, "~"));
    let my_n = seen["~n"].as_u64().unwrap_or(0);
    let mut stale = vec![];
    let mut lists: std::collections::HashMap<String, Value> = Default::default();
    let pre = format!("{}.", blind(k, "~"));
    for e in std::fs::read_dir(dir.join("t"))?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Some(d) = name.strip_prefix(&pre).and_then(|x| x.strip_suffix(".bin")).map(String::from) else { continue };
        let Some(v) = std::fs::read(e.path()).ok().and_then(|b| open(k, &name, &b).ok()).and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else { continue };
        let n = v["n"].as_u64().unwrap_or(0);
        let last = if d == dev { my_n } else { seen["~"][&d].as_u64().unwrap_or(0) };
        if n < last {
            stale.push(d.clone());
            if d == dev {
                // Eigene Dateien wurden zurückgesetzt: alles neu schreiben
                if let Some(o) = seen.as_object_mut() {
                    o.retain(|f, _| !f.ends_with(&format!(".{dev}.bin")));
                }
            }
        } else if d != dev {
            seen["~"][&d] = json!(n);
        }
        lists.insert(d, v);
    }
    // ---- Wer ist gerade dabei? ----
    let near = format!("{}.", blind(k, "!"));
    let now = suite_core::project::now();
    let mut present = vec![];
    for e in std::fs::read_dir(dir.join("t"))?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !name.starts_with(&near) || name.contains(&dev) {
            continue;
        }
        if let Some(v) = std::fs::read(e.path()).ok().and_then(|b| open(k, &name, &b).ok()).and_then(|b| serde_json::from_slice::<Value>(&b).ok()) {
            // Uhren gehen verschieden, deshalb großzügig
            if (now - v["ts"].as_i64().unwrap_or(0)).abs() < 180_000 {
                present.push(v);
            }
        }
    }
    if here.is_object() {
        let name = format!("{near}{dev}.bin");
        let same = seen["!"]["scene"] == here["scene"] && seen["!"]["at"] == here["at"] && now - seen["!"]["ts"].as_i64().unwrap_or(0) < 60_000;
        if !same {
            let mut v = here.clone();
            v["ts"] = json!(now);
            write_file(&dir.join("t").join(&name), &seal(k, &name, &serde_json::to_vec(&v)?)?)?;
            seen["!"] = v;
        }
    }
    // ---- Einlesen ----
    let mut structure: Vec<Vec<u8>> = vec![];
    let mut scenes: Vec<(String, Vec<u8>)> = vec![];
    let mut marks: Vec<(String, String)> = vec![];
    for e in std::fs::read_dir(dir.join("t"))?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".bin") || name.contains(&dev) || name.starts_with(&pre) || name.starts_with(&near) {
            continue;
        }
        let m = e.metadata()?;
        let stamp = format!("{}-{}", m.len(), m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis()).unwrap_or(0));
        if seen[&name] == json!(stamp) {
            continue;
        }
        let raw = std::fs::read(e.path());
        // Passt die Datei nicht zum Verzeichnis ihres Geräts, ist sie noch unterwegs oder veraltet
        if let (Ok(b), Some(v)) = (&raw, name.trim_end_matches(".bin").rsplit('.').next().and_then(|d| lists.get(d))) {
            if v["f"][&name].as_str().is_some_and(|x| x != h(b)) {
                bad.push(name);
                continue;
            }
        }
        let d = match raw.map_err(anyhow::Error::from).and_then(|d| open(k, &name, &d)) {
            Ok(d) => d,
            Err(_) => {
                // vermutlich noch nicht fertig übertragen: beim nächsten Mal
                bad.push(name);
                continue;
            }
        };
        let l = d.get(..2).and_then(|x| x.try_into().ok()).map_or(0, u16::from_le_bytes) as usize;
        let Some((id, body)) = d.get(2..).and_then(|x| x.split_at_checked(l)) else {
            bad.push(name);
            continue;
        };
        let (id, body) = (String::from_utf8_lossy(id).into_owned(), body.to_vec());
        if id == "#" {
            structure.push(body);
        } else {
            scenes.push((id, body));
        }
        marks.push((name, stamp));
    }
    let mut changed = vec![];
    if !structure.is_empty() || !scenes.is_empty() {
        if structure.is_empty() {
            structure.push(p.structure_export()?);
        }
        for s in &structure[..structure.len() - 1] {
            p.merge_remote(s, &[])?;
        }
        changed = p.merge_remote(structure.last().unwrap(), &scenes)?;
        got = changed.len();
        for (n, s) in marks {
            seen[n] = json!(s);
        }
    }
    // ---- Medien ----
    let mine = p.media_list()?;
    for (sha, name, mime, _) in &mine {
        let f = dir.join("m").join(format!("{}.bin", blind(k, sha)));
        if !f.exists() {
            let d = p.media_get(sha)?.2;
            let head = serde_json::to_vec(&json!([sha, name, mime]))?;
            let mut b = (head.len() as u32).to_le_bytes().to_vec();
            b.extend(head);
            b.extend(d);
            write_file(&f, &seal(k, &f.file_name().unwrap().to_string_lossy(), &b)?)?;
            sent += 1;
        }
    }
    let have: Vec<String> = mine.iter().map(|m| format!("{}.bin", blind(k, &m.0))).collect();
    for e in std::fs::read_dir(dir.join("m"))?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.ends_with(".bin") && !have.contains(&name) {
            match std::fs::read(e.path()).map_err(anyhow::Error::from).and_then(|d| open(k, &name, &d)) {
                Ok(d) => {
                    let l = d.get(..4).and_then(|x| x.try_into().ok()).map_or(0, u32::from_le_bytes) as usize;
                    let Some((head, body)) = d.get(4..).and_then(|x| x.split_at_checked(l)) else {
                        bad.push(name);
                        continue;
                    };
                    let v: Value = serde_json::from_slice(head)?;
                    p.media_add(v[1].as_str().unwrap_or("Datei"), v[2].as_str().unwrap_or(""), body)?;
                    got += 1;
                }
                Err(_) => bad.push(name),
            }
        }
    }
    // ---- Schreiben ----
    let mut put = |p: &mut Project, id: &str, mark: &[u8], body: &mut dyn FnMut(&mut Project) -> Result<Vec<u8>>| -> Result<()> {
        let name = format!("{}.{dev}.bin", blind(k, id));
        let mk = h(mark);
        if seen[&name] == json!(mk) && dir.join("t").join(&name).exists() {
            return Ok(());
        }
        let b = body(p)?;
        let mut d = (id.len() as u16).to_le_bytes().to_vec();
        d.extend(id.as_bytes());
        d.extend(b);
        write_file(&dir.join("t").join(&name), &seal(k, &name, &d)?)?;
        seen[&name] = json!(mk);
        sent += 1;
        Ok(())
    };
    for id in p.scene_ids() {
        let m = p.scene_mark(&id)?;
        if m.len() > 1 {
            put(p, &id, &m, &mut |p| p.scene_state(&id, None))?;
        }
    }
    let m = p.structure_mark();
    put(p, "#", &m, &mut |p| p.structure_export())?;
    let mine = head_name(&dev);
    if sent > 0 || !dir.join("t").join(&mine).exists() || stale.contains(&dev) {
        let mut f = serde_json::Map::new();
        for e in std::fs::read_dir(dir.join("t"))?.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if n.ends_with(&format!(".{dev}.bin")) && n != mine && !n.starts_with(&near) {
                f.insert(n, json!(h(&std::fs::read(e.path())?)));
            }
        }
        write_file(&dir.join("t").join(&mine), &seal(k, &mine, &serde_json::to_vec(&json!({"n": my_n + 1, "f": f}))?)?)?;
        seen["~n"] = json!(my_n + 1);
    }
    p.set_meta("sync_seen", &seen.to_string())?;
    Ok(json!({"sent": sent, "received": got, "scenes": changed, "waiting": bad.len(), "stale": stale.len(), "present": present}))
}

impl App {
    pub(crate) fn sync_key(&self, id: &str) -> Option<(PathBuf, [u8; 32])> {
        let v = &self.prefs()["sync"][id];
        Some((PathBuf::from(v["dir"].as_str()?), hex::decode(v["key"].as_str()?).ok()?.try_into().ok()?))
    }
    pub(crate) fn sync(&self, cmd: &str, a: &A) -> Result<Value> {
        match cmd {
            "setup" => {
                let server = a.so("server").filter(|s| !s.trim().is_empty());
                let pass = a.s("pass")?;
                if pass.chars().count() < 10 {
                    bail!("Das Passwort braucht mindestens 10 Zeichen.");
                }
                let id = self.with(|p| Ok(p.meta("project_id").unwrap_or_default()))?;
                let (dir, net) = match server {
                    Some(s) => {
                        let (r, c) = Remote::create(s, a.so("invite").unwrap_or(""), &self.cfg)?;
                        (r.dir.clone(), Some((r, c)))
                    }
                    None => (PathBuf::from(a.s("dir")?).join(format!("Abgleich {}", &id[..8.min(id.len())])), None),
                };
                let (k, code) = found(&dir, pass)?;
                write_file(&dir.join("projekt.bin"), &seal(&k, "projekt", id.as_bytes())?)?;
                let mut r = self.with(|p| run(p, &dir, &k, &Value::Null))?;
                if let Some((n, _)) = &net {
                    n.push()?;
                }
                self.save_key(&id, &dir, &k, net.as_ref().map(|n| n.1.as_str()))?;
                r["link"] = json!(net.map(|n| n.1));
                r["code"] = json!(code);
                r["dir"] = json!(dir.to_string_lossy());
                Ok(r)
            }
            // Neues Passwort; der Projektschlüssel bleibt, alle Geräte bleiben verbunden
            "password" => {
                let pass = a.s("pass")?;
                if pass.chars().count() < 10 {
                    bail!("Das Passwort braucht mindestens 10 Zeichen.");
                }
                let id = self.with(|p| Ok(p.meta("project_id").unwrap_or_default()))?;
                let (dir, k) = self.sync_key(&id).ok_or_else(|| anyhow!("Der Abgleich ist nicht eingerichtet."))?;
                let net = self.remote(&id)?;
                if let Some(n) = &net {
                    n.pull()?;
                }
                let mut v = head(&dir)?;
                let code = new_code()?;
                v["passwort"] = wrap(pass, &k)?;
                v["code"] = wrap(&as_code(&code).unwrap(), &k)?;
                write_file(&dir.join("abgleich.json"), &serde_json::to_vec(&v)?)?;
                if let Some(n) = &net {
                    n.push()?;
                }
                Ok(json!({"code": code}))
            }
            // Zweites Gerät: Projekt aus dem Abgleich-Ordner anlegen
            "join" => {
                let link = a.so("link").filter(|s| !s.trim().is_empty());
                let net = link.map(|l| Remote::from_code(l, &self.cfg)).transpose()?;
                let dir = match &net {
                    Some(n) => {
                        n.pull()?;
                        n.dir.clone()
                    }
                    None => PathBuf::from(a.s("dir")?),
                };
                if !dir.join("abgleich.json").exists() {
                    bail!("In diesem Ordner liegt kein Abgleich. Bitte den Ordner „Abgleich …“ selbst auswählen.");
                }
                let (k, guest) = unlock(&dir, a.s("pass")?)?;
                let id = String::from_utf8(open(&k, "projekt", &std::fs::read(dir.join("projekt.bin"))?)?)?;
                let to = crate::free_dir(Path::new(a.s("parent")?), a.so("title").unwrap_or("Projekt"));
                let mut p = Project::create_blank(&to)?;
                p.set_meta("project_id", &id)?;
                // Rolle und Name gelten nur auf diesem Gerät und werden nicht abgeglichen
                if let Some(g) = &guest {
                    p.set_meta("rolle", g["role"].as_str().unwrap_or("kommentar"))?;
                    p.set_meta("person", g["name"].as_str().unwrap_or(""))?;
                }
                run(&mut p, &dir, &k, &Value::Null)?;
                if let Some(n) = &net {
                    n.push()?;
                }
                self.save_key(&id, &dir, &k, link)?;
                self.open_set(p)
            }
            "run" => {
                // Netz außerhalb der Sperre, damit das Schreiben nie darauf wartet
                let id = self.with(|p| Ok(p.meta("project_id").unwrap_or_default()))?;
                let net = self.remote(&id)?;
                if let Some(n) = &net {
                    n.pull()?;
                }
                let r = {
                let pr = self.prefs();
                let mut g = self.lock();
                let p = g.p.as_mut().ok_or_else(|| anyhow!("Kein Projekt geöffnet."))?;
                let me = p.meta("person").filter(|s| !s.is_empty()).or_else(|| pr["author"].as_str().filter(|s| !s.is_empty()).map(String::from)).unwrap_or_else(|| p.collection_get("settings", "project")["author"].as_str().unwrap_or("").to_string());
                let here = json!({"name": me, "role": p.meta("rolle").unwrap_or_default(), "scene": a.v("scene"), "at": a.v("at")});
                let (d, k) = self.sync_key(&p.meta("project_id").unwrap_or_default()).ok_or_else(|| anyhow!("Der Abgleich ist nicht eingerichtet."))?;
                run(p, &d, &k, &here)?
                };
                if let Some(n) = &net {
                    n.push()?;
                }
                Ok(r)
            }
            "status" => {
                let id = self.with(|p| Ok(p.meta("project_id").unwrap_or_default()))?;
                Ok(json!({"on": self.sync_key(&id).is_some(), "link": self.prefs()["sync"][&id]["link"], "dir": self.sync_key(&id).map(|k| k.0.to_string_lossy().into_owned())}))
            }
            // Jemanden einladen: eigener Zugangscode, damit niemand das Passwort der Autorin braucht
            "invite" => {
                let (name, role) = (a.s("name")?.trim().to_string(), a.s("role")?.to_string());
                if name.is_empty() || !["coautor", "lektorat", "kommentar"].contains(&role.as_str()) {
                    bail!("Angabe fehlt: Name und Rolle");
                }
                let id = self.with(|p| Ok(p.meta("project_id").unwrap_or_default()))?;
                let (dir, k) = self.sync_key(&id).ok_or_else(|| anyhow!("Der Abgleich ist nicht eingerichtet."))?;
                let net = self.remote(&id)?;
                if let Some(n) = &net {
                    n.pull()?;
                }
                let code = new_code()?;
                let mut e = wrap(&as_code(&code).unwrap(), &k)?;
                let who = json!({"id": new_id(), "name": name, "role": role, "since": suite_core::project::now()});
                e["wer"] = json!(hex::encode(seal(&k, "einladung", &serde_json::to_vec(&who)?)?));
                let mut v = head(&dir)?;
                if !v["einladungen"].is_array() {
                    v["einladungen"] = json!([]);
                }
                v["einladungen"].as_array_mut().unwrap().push(e);
                write_file(&dir.join("abgleich.json"), &serde_json::to_vec(&v)?)?;
                if let Some(n) = &net {
                    n.push()?;
                }
                Ok(json!({"code": code, "link": net.map(|n| n.code()), "dir": dir.file_name().map(|n| n.to_string_lossy().into_owned())}))
            }
            "people" | "uninvite" => {
                let id = self.with(|p| Ok(p.meta("project_id").unwrap_or_default()))?;
                let Some((dir, k)) = self.sync_key(&id) else { return Ok(json!([])) };
                let mut v = head(&dir)?;
                let who = |e: &Value| hex::decode(e["wer"].as_str().unwrap_or("")).ok().and_then(|b| open(&k, "einladung", &b).ok()).and_then(|b| serde_json::from_slice::<Value>(&b).ok());
                if cmd == "uninvite" {
                    let gone = a.s("id")?.to_string();
                    if let Some(l) = v["einladungen"].as_array_mut() {
                        l.retain(|e| who(e).is_none_or(|w| w["id"] != json!(gone)));
                    }
                    write_file(&dir.join("abgleich.json"), &serde_json::to_vec(&v)?)?;
                    if let Some(n) = self.remote(&id)? {
                        n.push()?;
                    }
                }
                Ok(json!(v["einladungen"].as_array().into_iter().flatten().filter_map(who).collect::<Vec<_>>()))
            }
            // Neuer Schlüssel für alles Künftige: andere Geräte müssen neu verbunden werden
            "renew" => {
                let pass = a.s("pass")?.to_string();
                self.sync("run", a)?;
                let id = self.with(|p| Ok(p.meta("project_id").unwrap_or_default()))?;
                let (dir, old) = self.sync_key(&id).ok_or_else(|| anyhow!("Der Abgleich ist nicht eingerichtet."))?;
                if unlock(&dir, &pass)?.0 != old {
                    bail!("Passwort oder Wiederherstellungscode passt nicht zu diesem Abgleich-Ordner.");
                }
                let net = self.remote(&id)?;
                self.sync("off", a)?;
                let made = match &net {
                    // Auf dem Server ein neuer Raum, der alte wird gelöscht
                    Some(n) => self.sync("setup", &A(&json!({"server": n.base(), "invite": a.so("invite").unwrap_or(""), "pass": pass}))),
                    None => {
                        let gone = dir.with_file_name(format!("{} alt {}", dir.file_name().and_then(|n| n.to_str()).unwrap_or("Abgleich"), chrono::Local::now().format("%Y-%m-%d %H-%M-%S")));
                        std::fs::rename(&dir, &gone).with_context(|| format!("Datei ist gesperrt oder noch geöffnet: {}", dir.display()))?;
                        let r = self.sync("setup", &A(&json!({"dir": dir.parent().unwrap_or(&dir), "pass": pass})));
                        if r.is_err() {
                            std::fs::rename(&gone, &dir).ok();
                        } else {
                            std::fs::remove_dir_all(&gone).ok();
                        }
                        r
                    }
                };
                match made {
                    Ok(v) => {
                        if let Some(n) = net {
                            n.delete().ok();
                        }
                        Ok(v)
                    }
                    Err(e) => {
                        // Misslungen: alter Zustand gilt weiter
                        self.save_key(&id, &dir, &old, net.as_ref().map(|n| n.code()).as_deref())?;
                        Err(e)
                    }
                }
            }
            "off" => {
                let id = self.with(|p| Ok(p.meta("project_id").unwrap_or_default()))?;
                let mut s = self.prefs()["sync"].clone();
                if let Some(o) = s.as_object_mut() {
                    o.remove(&id);
                }
                self.set_prefs(&json!({"sync": s})).map(|_| json!(true))
            }
            _ => bail!("Unbekannter Befehl: sync.{cmd}"),
        }
    }
    fn remote(&self, id: &str) -> Result<Option<Remote>> {
        self.prefs()["sync"][id]["link"].as_str().map(|l| Remote::from_code(l, &self.cfg)).transpose()
    }
    fn save_key(&self, id: &str, dir: &Path, k: &[u8; 32], link: Option<&str>) -> Result<()> {
        let mut s = self.prefs()["sync"].clone();
        if !s.is_object() {
            s = json!({});
        }
        s[id] = json!({"dir": dir.to_string_lossy(), "key": hex::encode(k), "link": link});
        self.set_prefs(&json!({"sync": s})).map(|_| ())
    }
}
