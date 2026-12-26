//! Built-in reading voice. Calculates on this computer, without Internet and without foreign programs.
//! Model: Supertonic 3 (Supertone Inc., OpenRAIL-M), four subnets and ten voices in one folder.
use anyhow::{anyhow, bail, Context, Result};
use rten::{Model, ModelOptions, ValueOrView};
use rten_tensor::{prelude::*, NdTensor, Tensor};
use std::path::{Path, PathBuf};
use unicode_normalization::UnicodeNormalization;
pub mod text;

pub const RATE: u32 = 44_100;
/// One step in the hidden room is 512 times 6 sampling values.
const CHUNK: usize = 512 * 6;
const LATENT: usize = 24 * 6;
pub const LANGS: &[&str] = &["en", "ko", "ja", "ar", "bg", "cs", "da", "de", "el", "es", "et", "fi", "fr", "hi", "hr", "hu", "id", "it", "lt", "lv", "nl", "pl", "pt", "ro", "ru", "sk", "sl", "sv", "tr", "uk", "vi"];
const FILES: [&str; 6] = ["duration_predictor.int8.onnx", "text_encoder.int8.onnx", "vector_estimator.int8.onnx", "vocoder.int8.onnx", "unicode_indexer.bin", "voice.bin"];

pub struct Voice {
    duration: Model,
    encoder: Model,
    denoise: Model,
    vocoder: Model,
    index: Vec<i32>,
    style: Vec<f32>,
    dims: [usize; 6],
}
/// Where the voice lies: next to the program, in the Linux package or in the development folder.
pub fn find() -> Option<PathBuf> {
    [std::env::var_os("SUITE_STIMME").map(PathBuf::from), std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("Stimme"))), Some(PathBuf::from("/usr/share/autoren-suite/Stimme"))].into_iter().flatten().find(|d| FILES.iter().all(|f| d.join(f).is_file()))
}
fn run(m: &Model, inputs: Vec<(&str, ValueOrView)>, out: &str) -> Result<Tensor<f32>> {
    let id = |n: &str| m.node_id(n).map_err(|e| anyhow!("{e}"));
    let v = inputs.into_iter().map(|(k, v)| Ok((id(k)?, v))).collect::<Result<Vec<_>>>()?;
    let [x] = m.run_n(v, [id(out)?], None).map_err(|e| anyhow!("{e}"))?;
    x.try_into().map_err(|_| anyhow!("unerwartete Ausgabe"))
}
/// Chance with a fixed beginning: The same sentence sounds the same every time.
struct Noise(u64);
impl Noise {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    fn normal(&mut self) -> f32 {
        ((-2.0 * self.next().max(1e-12).ln()).sqrt() * (self.next() * std::f64::consts::TAU).cos()) as f32
    }
}
/// Shorten silence at the beginning and end to a short breath, so that sentences naturally follow one another.
fn trim(w: Vec<f32>) -> Vec<f32> {
    let loud = |x: &f32| x.abs() > 0.008;
    let (Some(a), Some(b)) = (w.iter().position(loud), w.iter().rposition(loud)) else { return w };
    let rest = RATE as usize * 13 / 100;
    w[a.saturating_sub(rest)..(b + rest).min(w.len())].to_vec()
}
impl Voice {
    pub fn load(dir: &Path) -> Result<Voice> {
        let model = |n: &str| ModelOptions::with_all_ops().load_file(dir.join(n)).map_err(|e| anyhow!("{n}: {e}")).context("Die Vorlesestimme kann nicht geladen werden");
        let index = std::fs::read(dir.join(FILES[4]))?.chunks_exact(4).map(|c| i32::from_le_bytes(c.try_into().unwrap())).collect();
        let v = std::fs::read(dir.join(FILES[5]))?;
        if v.len() < 48 {
            bail!("Die Stimmdatei ist beschädigt.");
        }
        let mut dims = [0usize; 6];
        for (d, c) in dims.iter_mut().zip(v[..48].chunks_exact(8)) {
            *d = u64::from_le_bytes(c.try_into().unwrap()) as usize;
        }
        if dims.iter().any(|d| *d == 0 || *d > 4096) || v.len() != 48 + 4 * (dims[0] * dims[1] * dims[2] + dims[3] * dims[4] * dims[5]) || dims[0] != dims[3] {
            bail!("Die Stimmdatei ist beschädigt.");
        }
        let style = v[48..].chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
        Ok(Voice { duration: model(FILES[0])?, encoder: model(FILES[1])?, denoise: model(FILES[2])?, vocoder: model(FILES[3])?, index, style, dims })
    }
    pub fn count(&self) -> usize {
        self.dims[0]
    }
    /// Synthesize text already normalized by text::speakable.
    pub fn say(&self, text: &str, lang: &str, who: usize, speed: f32, steps: usize) -> Result<Vec<f32>> {
        let mut out = vec![];
        for p in text::pieces(text, 280) {
            if !p.chars().any(char::is_alphanumeric) {
                continue;
            }
            if !out.is_empty() {
                out.resize(out.len() + RATE as usize / 5, 0.0);
            }
            out.extend(self.piece(&p, lang, who, speed, steps)?);
        }
        Ok(out)
    }
    fn piece(&self, text: &str, lang: &str, who: usize, speed: f32, steps: usize) -> Result<Vec<f32>> {
        let lang = if LANGS.contains(&lang) { lang } else { "en" };
        let mut t: String = text.nfkd().filter(|c| self.index.get(*c as usize).is_some_and(|i| *i >= 0)).collect();
        if !t.ends_with(['.', '!', '?', ',', ';', ':']) {
            t.push('.');
        }
        let ids: Vec<i32> = format!("<{lang}>{t}</{lang}>").chars().map(|c| self.index[c as usize]).collect();
        let (n, who) = (ids.len(), who % self.count());
        let seed = t.bytes().fold(0xcbf2_9ce4_8422_2325u64 ^ who as u64, |a, b| (a ^ b as u64).wrapping_mul(0x100_0000_01b3)) | 1;
        let [_, a1, a2, _, b1, b2] = self.dims;
        let (a, b) = (a1 * a2, b1 * b2);
        let ttl = NdTensor::from_data([1, a1, a2], self.style[who * a..(who + 1) * a].to_vec());
        let o = self.dims[0] * a + who * b;
        let sdp = NdTensor::from_data([1, b1, b2], self.style[o..o + b].to_vec());
        let ids = NdTensor::from_data([1, n], ids);
        let mask = NdTensor::from_data([1, 1, n], vec![1f32; n]);
        let sec = run(&self.duration, vec![("text_ids", ids.view().into()), ("style_dp", sdp.view().into()), ("text_mask", mask.view().into())], "duration")?.iter().next().copied().unwrap_or(0.0) / speed.clamp(0.5, 2.0);
        if !sec.is_finite() || sec <= 0.0 || sec > 90.0 {
            bail!("Dieser Satz kann nicht vorgelesen werden.");
        }
        let emb = run(&self.encoder, vec![("text_ids", ids.view().into()), ("style_ttl", ttl.view().into()), ("text_mask", mask.view().into())], "text_emb")?;
        let len = ((sec * RATE as f32) as usize).max(1);
        let l = len.div_ceil(CHUNK);
        let mut z = Noise(seed);
        let mut x: Tensor<f32> = Tensor::from_data(&[1, LATENT, l], (0..LATENT * l).map(|_| z.normal()).collect::<Vec<_>>());
        let lm = NdTensor::from_data([1, 1, l], vec![1f32; l]);
        let total = NdTensor::from_data([1], vec![steps as f32]);
        for i in 0..steps {
            let now = NdTensor::from_data([1], vec![i as f32]);
            x = run(&self.denoise, vec![("noisy_latent", x.view().into()), ("text_emb", emb.view().into()), ("style_ttl", ttl.view().into()), ("latent_mask", lm.view().into()), ("text_mask", mask.view().into()), ("current_step", now.view().into()), ("total_step", total.view().into())], "denoised_latent")?;
        }
        let w = run(&self.vocoder, vec![("latent", x.view().into())], "wav_tts")?;
        Ok(trim(w.iter().copied().take(len).collect()))
    }
}
/// Information showing playback programs to a listening file.
pub struct Tag<'a> {
    pub title: &'a str,
    pub album: &'a str,
    pub artist: &'a str,
    pub track: usize,
}
/// MP3 with titles written while speaking piece by piece.
pub struct Mp3<W: std::io::Write + std::io::Seek> {
    out: W,
    /// Where the first package with the length is written: It will be overwritten at the end
    head: u64,
    enc: rusty_mp3::Mp3Encoder,
}
impl<W: std::io::Write + std::io::Seek> Mp3<W> {
    pub fn new(mut out: W, tag: &Tag) -> Result<Self> {
        let mut f = vec![];
        for (id, v) in [("TIT2", tag.title), ("TALB", tag.album), ("TPE1", tag.artist), ("TRCK", &tag.track.to_string())] {
            // ID3v2.3: Text in UTF-16 with identifier
            let mut b = vec![1u8, 0xff, 0xfe];
            b.extend(v.encode_utf16().flat_map(u16::to_le_bytes));
            f.extend(id.bytes());
            f.extend((b.len() as u32).to_be_bytes());
            f.extend([0, 0]);
            f.extend(b);
        }
        let n = f.len() as u32;
        out.write_all(&[b'I', b'D', b'3', 3, 0, 0, (n >> 21) as u8 & 127, (n >> 14) as u8 & 127, (n >> 7) as u8 & 127, n as u8 & 127])?;
        out.write_all(&f)?;
        Ok(Self { out, head: 10 + n as u64, enc: rusty_mp3::Mp3Encoder::new(rusty_mp3::Mp3EncoderConfig { bitrate_kbps: 64, vbr_quality: None }) })
    }
    fn drain(&mut self) -> Result<()> {
        while let Ok(p) = self.enc.next_packet() {
            self.out.write_all(&p)?;
        }
        Ok(())
    }
    pub fn push(&mut self, s: &[f32]) -> Result<()> {
        self.enc.push_pcm_f32(s, 1, RATE).map_err(|e| anyhow!("{e}"))?;
        self.drain()
    }
    pub fn pause(&mut self, ms: usize) -> Result<()> {
        self.push(&vec![0.0; RATE as usize * ms / 1000])
    }
    pub fn finish(mut self) -> Result<W> {
        self.enc.finish();
        self.drain()?;
        if let Some(t) = self.enc.lame_tag_frame() {
            self.out.seek(std::io::SeekFrom::Start(self.head))?;
            self.out.write_all(&t)?;
        }
        self.out.flush()?;
        Ok(self.out)
    }
}
/// WAV file, 16 bits, one channel.
pub fn wav(s: &[f32]) -> Vec<u8> {
    let n = s.len() as u32 * 2;
    let mut f = Vec::with_capacity(44 + n as usize);
    f.extend(b"RIFF");
    f.extend((36 + n).to_le_bytes());
    f.extend(b"WAVEfmt ");
    f.extend(16u32.to_le_bytes());
    f.extend([1, 0, 1, 0]);
    f.extend(RATE.to_le_bytes());
    f.extend((RATE * 2).to_le_bytes());
    f.extend([2, 0, 16, 0]);
    f.extend(b"data");
    f.extend(n.to_le_bytes());
    s.iter().for_each(|x| f.extend(((x.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()));
    f
}
