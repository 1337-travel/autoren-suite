//! Vorlesen: mit der eingebauten Stimme oder einem eigenen Programm wie Piper. Beides läuft auf diesem Rechner.
use crate::{App, A};
use anyhow::{anyhow, bail, Context, Result};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};
use suite_voice::{text::speakable, Mp3, Tag, Voice};

/// Namen der zehn mitgelieferten Stimmen, fünf Frauen und fünf Männer.
const NAMES: [&str; 10] = ["Ada", "Clara", "Edda", "Frieda", "Greta", "Anton", "Bruno", "Emil", "Konrad", "Viktor"];
static ENGINE: Mutex<Option<Arc<Voice>>> = Mutex::new(None);
/// Läuft gerade eine Ausgabe als Hördatei?
#[derive(Default, Clone)]
struct Job {
    run: bool,
    stop: bool,
    done: usize,
    all: usize,
    files: Vec<String>,
    dir: String,
    error: Option<String>,
}
fn job() -> MutexGuard<'static, Job> {
    static J: OnceLock<Mutex<Job>> = OnceLock::new();
    J.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}
fn engine() -> Result<Arc<Voice>> {
    let mut g = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(v) = &*g {
        return Ok(v.clone());
    }
    let d = suite_voice::find().ok_or_else(|| anyhow!("Die eingebaute Stimme fehlt in dieser Installation."))?;
    let v = Arc::new(Voice::load(&d)?);
    *g = Some(v.clone());
    Ok(v)
}

/// Angaben in Anführungszeichen bleiben zusammen, Platzhalter werden erst danach eingesetzt.
fn split(s: &str) -> Vec<String> {
    let (mut v, mut c, mut q, mut any) = (vec![], String::new(), false, false);
    for x in s.chars() {
        match x {
            '"' => {
                q = !q;
                any = true;
            }
            x if x.is_whitespace() && !q => {
                if any || !c.is_empty() {
                    v.push(std::mem::take(&mut c));
                }
                any = false;
            }
            x => c.push(x),
        }
    }
    if any || !c.is_empty() {
        v.push(c);
    }
    v
}
impl App {
    pub(crate) fn voice(&self, cmd: &str, a: &A) -> Result<Value> {
        let who = |a: &A| a.so("voice").and_then(|v| v.strip_prefix("suite:")).and_then(|n| n.parse::<usize>().ok());
        match cmd {
            "list" => Ok(json!({"ready": suite_voice::find().is_some(), "langs": suite_voice::LANGS, "voices": NAMES.iter().enumerate().map(|(i, n)| json!({"id": format!("suite:{i}"), "name": n, "female": i < 5})).collect::<Vec<_>>()})),
            // Die Stimme belegt rund 300 MB. Wer fertig ist, bekommt sie zurück.
            "free" => {
                if !job().run {
                    *ENGINE.lock().unwrap_or_else(|e| e.into_inner()) = None;
                }
                Ok(Value::Null)
            }
            "say" if who(a).is_some() => {
                let lang = a.so("lang").unwrap_or("de").get(..2).unwrap_or("de").to_string();
                let t = speakable(&a.s("text")?.chars().take(3000).collect::<String>(), &lang, &self.spoken());
                let speed = self.prefs()["tempo"].as_f64().unwrap_or(1.0) as f32;
                let v = engine()?;
                let s = v.say(&t, &lang, who(a).unwrap_or(0), speed, 8)?;
                Ok(json!({"data": B64.encode(suite_voice::wav(&s))}))
            }
            "book" => self.record(a, who(a).unwrap_or(1)),
            "progress" => {
                let j = job().clone();
                Ok(json!({"run": j.run, "done": j.done, "all": j.all, "files": j.files, "dir": j.dir, "error": j.error}))
            }
            "cancel" => {
                job().stop = true;
                Ok(Value::Null)
            }
            "say" => {
                let p = self.prefs();
                let prog = p["stimme_programm"].as_str().filter(|s| !s.is_empty()).ok_or_else(|| anyhow!("Es ist kein Vorleseprogramm eingerichtet."))?;
                if !Path::new(prog).is_file() {
                    bail!("Das Vorleseprogramm wurde nicht gefunden: {prog}");
                }
                let text: String = a.s("text")?.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(3000).collect();
                let out = std::env::temp_dir().join(format!("vorlesen-{}.wav", suite_core::project::new_id()));
                let speed = p["tempo"].as_f64().unwrap_or(1.0).clamp(0.3, 3.0);
                let args: Vec<String> = split(p["stimme_angaben"].as_str().filter(|s| !s.trim().is_empty()).unwrap_or("--model {modell} --output_file {ziel} --length_scale {laenge}")).into_iter().map(|x| x.replace("{modell}", p["stimme_modell"].as_str().unwrap_or("")).replace("{ziel}", &out.to_string_lossy()).replace("{laenge}", &format!("{:.2}", 1.0 / speed)).replace("{tempo}", &format!("{speed:.2}"))).collect();
                let r = run(prog, &args, &text).and_then(|_| {
                    let d = std::fs::read(&out).context("Das Vorleseprogramm hat keine Tondatei geschrieben")?;
                    if d.len() < 45 || !d.starts_with(b"RIFF") {
                        bail!("Das Vorleseprogramm hat keine WAV-Datei geschrieben.");
                    }
                    Ok(json!({"data": B64.encode(d)}))
                });
                std::fs::remove_file(&out).ok();
                r
            }
            _ => bail!("Unbekannter Befehl: voice.{cmd}"),
        }
    }
    /// Eigene Aussprache aus dem Codex: Name und Lautschrift in gewöhnlichen Buchstaben.
    fn spoken(&self) -> Vec<(String, String)> {
        let mut v: Vec<(String, String)> = self.with(|p| Ok(p.collection("codex"))).ok().and_then(|c| c.as_object().map(|m| m.values().filter_map(|e| Some((e["name"].as_str()?.trim().to_string(), e["say"].as_str()?.trim().to_string()))).filter(|(a, b)| !a.is_empty() && !b.is_empty()).collect())).unwrap_or_default();
        // „Anna Maria“ vor „Anna“
        v.sort_by_key(|(a, _)| std::cmp::Reverse(a.chars().count()));
        v
    }
    /// Kapitel als Hördateien. Rechnet im Hintergrund weiter, die Oberfläche fragt nach dem Stand.
    fn record(&self, a: &A, who: usize) -> Result<Value> {
        if job().run {
            bail!("Es entsteht gerade schon eine Hördatei.");
        }
        let mut b = self.book(a, true)?;
        b.keep("ebook");
        let lang = b.lang.get(..2).unwrap_or("de").to_string();
        let speed = self.prefs()["tempo"].as_f64().unwrap_or(1.0) as f32;
        let own = self.spoken();
        let clean = |s: &str| s.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { ' ' }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ").chars().take(60).collect::<String>();
        // Ein Stück je Kapitel: Titel und Absätze, None ist eine Pause zwischen Szenen
        let mut l: Vec<(String, Vec<Option<String>>)> = vec![];
        for u in &b.units {
            let head = u.kind != "scene";
            if head || l.is_empty() {
                l.push((if u.title.is_empty() || !head { b.title.clone() } else { u.title.clone() }, vec![]));
                if head && !u.title.is_empty() && u.meta.get("hide_title") != Some(&json!(true)) {
                    l.last_mut().unwrap().1.push(Some(format!("{}.", u.title.trim_end_matches('.'))));
                }
            } else if l.last().is_some_and(|x| x.1.len() > 1) {
                l.last_mut().unwrap().1.push(None);
            }
            let t = &mut l.last_mut().unwrap().1;
            t.extend(u.node.plain().split('\n').map(str::trim).filter(|s| !s.is_empty()).map(|s| if s == "* * *" { None } else { Some(s.to_string()) }));
        }
        l.retain(|x| x.1.iter().any(Option::is_some));
        let all: usize = l.iter().flat_map(|x| &x.1).flatten().map(|s| s.chars().count()).sum();
        if all == 0 {
            bail!("Es gibt noch keinen Text zum Ausgeben.");
        }
        let dir = Path::new(a.s("dir")?).join(format!("{} zum Anhören", Some(clean(&b.title)).filter(|s| !s.is_empty()).unwrap_or("Buch".into())));
        std::fs::create_dir_all(&dir).context("Der Ordner kann nicht angelegt werden")?;
        let v = engine()?;
        *job() = Job { run: true, all, dir: dir.to_string_lossy().into(), ..Default::default() };
        let (album, artist) = (b.title, b.author);
        std::thread::spawn(move || {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<()> {
                for (i, (title, text)) in l.iter().enumerate() {
                    let p = dir.join(format!("{:02} {}.mp3", i + 1, Some(clean(title)).filter(|s| !s.is_empty()).unwrap_or("Kapitel".into())));
                    let tmp = p.with_extension("teil");
                    let mut m = Mp3::new(std::io::BufWriter::new(std::fs::File::create(&tmp)?), &Tag { title, album: &album, artist: &artist, track: i + 1 })?;
                    for x in text {
                        if job().stop {
                            drop(m);
                            std::fs::remove_file(&tmp).ok();
                            return Ok(());
                        }
                        match x {
                            None => m.pause(1300)?,
                            Some(x) => {
                                let s = speakable(x, &lang, &own);
                                m.push(&v.say(&s, &lang, who, speed, 8)?)?;
                                m.pause(450)?;
                                job().done += x.chars().count();
                            }
                        }
                    }
                    m.finish()?;
                    std::fs::rename(&tmp, &p)?;
                    job().files.push(p.file_name().unwrap_or_default().to_string_lossy().into());
                }
                Ok(())
            }))
            .unwrap_or_else(|_| Err(anyhow!("Die Hördatei konnte nicht erstellt werden.")));
            let mut j = job();
            j.run = false;
            j.error = r.err().map(|e| e.to_string());
        });
        Ok(json!({"all": all}))
    }
}
fn run(prog: &str, args: &[String], text: &str) -> Result<()> {
    let mut c = Command::new(prog);
    c.args(args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped());
    if let Some(d) = Path::new(prog).parent() {
        c.current_dir(d);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // kein schwarzes Fenster
    }
    let mut k = c.spawn().context("Das Vorleseprogramm lässt sich nicht starten")?;
    if let Some(mut i) = k.stdin.take() {
        i.write_all(text.as_bytes()).ok();
        i.write_all(b"\n").ok();
    }
    // Meldungen laufend abholen, sonst bleibt ein gesprächiges Programm stehen
    let e = k.stderr.take();
    let log = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(e) = e {
            use std::io::Read;
            let mut b = vec![];
            e.take(200_000).read_to_end(&mut b).ok();
            s = String::from_utf8_lossy(&b).into_owned();
        }
        s
    });
    let t = Instant::now();
    loop {
        if let Some(s) = k.try_wait()? {
            if !s.success() {
                let l = log.join().unwrap_or_default();
                bail!("Das Vorleseprogramm meldet einen Fehler: {}", l.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("ohne Angabe"));
            }
            return Ok(());
        }
        if t.elapsed() > Duration::from_secs(60) {
            k.kill().ok();
            k.wait().ok();
            bail!("Das Vorleseprogramm antwortet nicht.");
        }
        std::thread::sleep(Duration::from_millis(15));
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn angaben_trennen() {
        assert_eq!(super::split(r#"--model "C:\Meine Stimmen\a.onnx"  -f {ziel} "" x"#), ["--model", r"C:\Meine Stimmen\a.onnx", "-f", "{ziel}", "", "x"]);
    }
}
