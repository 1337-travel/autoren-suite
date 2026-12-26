//! Second step of the language data: Learn word types and put everything into one file per language.
//! cargo run --release -p suite-style --example language_data -- <directory containing .conllu and .tsv files> <output>
use std::collections::{BTreeMap, HashMap};
use suite_style::sprache::{features, Sprache, TAGS};

type Sent = Vec<(String, u8)>;
fn tag(u: &str, x: &str, f: &str, de: bool) -> u8 {
    let vf = if f.contains("VerbForm=Part") { "Part" } else if f.contains("VerbForm=Inf") { "Inf" } else { "Fin" };
    let t = match u {
        "VERB" | "AUX" => format!("{u}.{vf}"),
        "ADJ" if de && x == "ADJD" => "ADJD".into(),
        "ADP" if x == "PTKVZ" => "VZ".into(),
        _ => u.to_string(),
    };
    TAGS.iter().position(|a| *a == t).unwrap_or(21) as u8
}
fn read(p: &str, de: bool) -> Vec<Sent> {
    let mut out = vec![];
    let mut cur: Sent = vec![];
    let mut skip = 0;
    for l in std::fs::read_to_string(p).unwrap().lines() {
        if l.is_empty() {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            skip = 0;
            continue;
        }
        if l.starts_with('#') {
            continue;
        }
        let c: Vec<&str> = l.split('\t').collect();
        if c[0].contains('.') {
            continue;
        }
        if let Some((a, b)) = c[0].split_once('-') {
            // "In the text it is written as a word, the tree bench divides it into "in the
            skip = b.parse::<usize>().unwrap() - a.parse::<usize>().unwrap() + 1;
            cur.push((c[1].into(), 255));
            continue;
        }
        let t = tag(c[3], c[4], c[5], de);
        if skip > 0 {
            skip -= 1;
            let e = cur.last_mut().unwrap();
            if e.1 == 255 {
                e.1 = t;
            }
            continue;
        }
        cur.push((c[1].into(), t));
    }
    out
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    for (l, tr, te) in [("de", "de_gsd-ud-train", "de_gsd-ud-test"), ("en", "en_ewt-ud-train", "en_ewt-ud-test")] {
        let de = l == "de";
        let mut train = read(&format!("{}/{tr}.conllu", a[1]), de);
        // Writers use "you", "I" and typographical characters: Uniform quotation marks
        for s in &mut train {
            for w in s.iter_mut() {
                if w.0 == "``" || w.0 == "''" { w.0 = "\"".into(); }
            }
        }
        let mut cnt: HashMap<&str, HashMap<u8, usize>> = HashMap::new();
        for s in &train {
            for (w, t) in s {
                *cnt.entry(w).or_default().entry(*t).or_default() += 1;
            }
        }
        let fixed: BTreeMap<String, u8> = cnt.iter().filter_map(|(w, m)| {
            let n: usize = m.values().sum();
            let (t, k) = m.iter().max_by_key(|x| x.1)?;
            (n >= 30 && *k as f64 / n as f64 >= 0.995).then(|| (w.to_string(), *t))
        }).collect();
        const N: usize = TAGS.len();
        let mut w: HashMap<u32, [f32; N]> = HashMap::new();
        let mut tot: HashMap<u32, [f64; N]> = HashMap::new();
        let mut c = 1f64;
        let mut f = vec![];
        let mut seed = 7u64;
        for ep in 0..8 {
            for i in (1..train.len()).rev() {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                train.swap(i, (seed >> 33) as usize % (i + 1));
            }
            let (mut ok, mut n) = (0, 0);
            for s in &train {
                let raw: Vec<&str> = s.iter().map(|x| x.0.as_str()).collect();
                let low: Vec<String> = raw.iter().map(|x| x.to_lowercase()).collect();
                let (mut p1, mut p2) = (23u8, 23u8);
                for i in 0..s.len() {
                    let g = s[i].1;
                    let p = if let Some(t) = fixed.get(raw[i]) { *t } else {
                        features(&low, &raw, i, p1, p2, &mut f);
                        let mut sc = [0f32; N];
                        for h in &f { if let Some(x) = w.get(h) { for k in 0..N { sc[k] += x[k]; } } }
                        let p = (0..N - 1).max_by(|a, b| sc[*a].total_cmp(&sc[*b]).then(b.cmp(a))).unwrap() as u8;
                        if p != g {
                            for h in &f {
                                let x = w.entry(*h).or_insert([0.0; N]);
                                let y = tot.entry(*h).or_insert([0.0; N]);
                                x[g as usize] += 1.0; y[g as usize] += c;
                                x[p as usize] -= 1.0; y[p as usize] -= c;
                            }
                        }
                        c += 1.0;
                        p
                    };
                    n += 1; ok += (p == g) as usize;
                    p2 = p1; p1 = p;
                }
            }
            eprintln!("{l} Durchgang {ep}: {:.2} %", ok as f64 / n as f64 * 100.0);
        }
        // Means, round, little one omitting
        let mut avg: Vec<(u32, Vec<(u8, f64)>)> = w.iter().map(|(h, x)| (*h, (0..N).map(|k| (k as u8, x[k] as f64 - tot[h][k] / c)).collect())).collect();
        let max = avg.iter().flat_map(|x| x.1.iter().map(|y| y.1.abs())).fold(0.0, f64::max);
        let q = (127.0 / max).min(12.0);
        avg.sort_by_key(|x| x.0);
        let mut b = b"SPRACHE1".to_vec();
        let rows: Vec<(u32, Vec<(u8, i8)>)> = avg.into_iter().filter_map(|(h, v)| { let v: Vec<(u8, i8)> = v.into_iter().map(|(t, x)| (t, (x * q).round() as i8)).filter(|x| x.1.abs() >= 3).collect(); (!v.is_empty()).then_some((h, v)) }).collect();
        b.extend((rows.len() as u32).to_le_bytes());
        for (h, v) in &rows { b.extend(h.to_le_bytes()); b.push(v.len() as u8); for (t, x) in v { b.push(*t); b.push(*x as u8); } }
        let txt = |b: &mut Vec<u8>, s: &str| { b.push(s.len() as u8); b.extend(s.as_bytes()); };
        b.extend((fixed.len() as u32).to_le_bytes());
        for (w, t) in &fixed { txt(&mut b, w); b.push(*t); }
        // Basic forms: back n characters away, ending on it
        let mut suf: Vec<String> = vec![]; let mut ix: HashMap<String, u64> = HashMap::new();
        let mut m = fst::MapBuilder::memory();
        for l in std::fs::read_to_string(format!("{}/{l}.lemma.tsv", a[1])).unwrap().lines() {
            let (k, v) = l.split_once('\t').unwrap();
            let (kc, vc): (Vec<char>, Vec<char>) = (k.chars().collect(), v.chars().collect());
            let p = kc.iter().zip(&vc).take_while(|x| x.0 == x.1).count();
            let s: String = vc[p..].iter().collect();
            if kc.len() - p > 63 { continue; }
            let i = *ix.entry(s.clone()).or_insert_with(|| { suf.push(s); suf.len() as u64 - 1 });
            m.insert(k, i << 6 | (kc.len() - p) as u64).unwrap();
        }
        let lem = m.into_inner().unwrap();
        b.extend((suf.len() as u32).to_le_bytes());
        for s in &suf { txt(&mut b, s); }
        b.extend((lem.len() as u32).to_le_bytes()); b.extend(&lem);
        let mut m = fst::MapBuilder::memory();
        for l in std::fs::read_to_string(format!("{}/{l}.freq.tsv", a[1])).unwrap().lines() { let (k, v) = l.split_once('\t').unwrap(); m.insert(k, v.parse().unwrap()).unwrap(); }
        let fr = m.into_inner().unwrap();
        b.extend((fr.len() as u32).to_le_bytes()); b.extend(&fr);
        std::fs::write(format!("{}/{l}.language", a[2]), &b).unwrap();
        // Review of unseen text
        let s = Sprache::parse(&b).unwrap();
        let (mut ok, mut n) = (0, 0);
        let mut conf: HashMap<(u8, u8), usize> = HashMap::new();
        for x in read(&format!("{}/{te}.conllu", a[1]), de) {
            let r: Vec<&str> = x.iter().map(|y| y.0.as_str()).collect();
            for (p, g) in s.tag(&r).iter().zip(&x) { n += 1; if *p == g.1 { ok += 1 } else { *conf.entry((g.1, *p)).or_default() += 1 } }
        }
        let mut cf: Vec<_> = conf.into_iter().collect(); cf.sort_by_key(|x| std::cmp::Reverse(x.1));
        println!("{l}: {:.2} % richtige Wortarten auf dem Testteil, Datei {} KB, davon Gewichte {}, Grundformen {} KB, Häufigkeiten {} KB", ok as f64 / n as f64 * 100.0, b.len() / 1000, rows.len(), lem.len() / 1000, fr.len() / 1000);
        println!("  häufigste Verwechslungen: {:?}", cf.iter().take(8).map(|((g, p), n)| format!("{}→{} {n}", TAGS[*g as usize], TAGS[*p as usize])).collect::<Vec<_>>());
    }
}
