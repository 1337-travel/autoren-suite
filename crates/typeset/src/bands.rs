//! Ein Werk in mehreren Bänden: aufteilen, Seiten durchzählen, Register und Verweise über alle Bände.
use crate::layout::{rules, Layout};
use crate::markup::{build_parts, roman, BandInfo, Geo, Head, Known};
use crate::pdf::{shelf_turn, typeset_with, Extra, Set};
use anyhow::{bail, Result};
use serde::Serialize;
use std::collections::BTreeSet;
use suite_core::book::Book;

pub struct Volume {
    pub nr: u32,
    pub title: String,
    pub book: Book,
    pub set: Set,
}

/// Buch an den gewählten Stellen teilen.
pub fn split(b: &Book, l: &Layout) -> Result<Vec<Book>> {
    let mut cuts = vec![0];
    for (i, x) in l.bands.iter().enumerate().skip(1) {
        let Some(p) = b.units.iter().position(|u| u.id == x.start && u.kind != "scene") else {
            bail!("Band {} beginnt bei einem Kapitel, das es nicht mehr gibt. Bitte neu aufteilen.", roman(i as u32 + 1));
        };
        if cuts.last().is_some_and(|c| *c >= p) {
            bail!("Die Bände stehen nicht mehr in der Reihenfolge des Buchs. Bitte neu aufteilen.");
        }
        cuts.push(p);
    }
    cuts.push(b.units.len());
    Ok(cuts
        .windows(2)
        .enumerate()
        .map(|(i, w)| {
            let mut c = Book { units: vec![], media: Default::default(), ..b.clone() };
            c.units = b.units[w[0]..w[1]].to_vec();
            // Nur die Bilder dieses Bands, sonst würden fremde mitgeprüft
            for u in &c.units {
                u.node.walk(&mut |n| {
                    if n.kind == "image" {
                        if let Some(m) = b.media.get(n.attr("src")) {
                            c.media.insert(n.attr("src").to_string(), m.clone());
                        }
                    }
                });
            }
            if let Some(x) = l.bands.get(i) {
                c.isbn = x.isbn.clone();
            }
            c
        })
        .collect())
}

/// Alle Bände setzen. Verweise und Gesamtregister brauchen die Seitenzahlen der anderen Bände, deshalb mehrere Runden.
pub fn typeset_bands(b: &Book, l: &Layout, print: bool, whole: bool) -> Result<Vec<Volume>> {
    let books = split(b, l)?;
    let of = books.len() as u32;
    let mut regs = BTreeSet::new();
    for u in &b.units {
        u.node.walk(&mut |n| {
            if n.kind == "index_mark" {
                regs.insert(if n.attr("register").is_empty() { "sach".to_string() } else { n.attr("register").to_string() });
            }
        });
    }
    let name = |i: usize| l.bands.get(i).map(|x| x.title.clone()).unwrap_or_default();
    let info = |i: usize, overview: Vec<(u32, String, Vec<Head>)>| {
        let last = i + 1 == books.len();
        BandInfo {
            nr: i as u32 + 1,
            of,
            title: name(i),
            index_all: l.band_index == "alle" || (last && l.band_index != "jeder"),
            index_own: l.band_index == "jeder",
            regs: regs.iter().cloned().collect(),
            overview,
        }
    };
    // Kapitel aller Bände für den Überblick, noch ohne Satz
    let mut overview = vec![];
    if l.band_toc {
        for (i, c) in books.iter().enumerate() {
            let g = Geo { inner: 0.0, outer: 0.0, top: 0.0, bottom: 0.0, bleed: 0.0, print, fill: 0, total: 0, start: 0 };
            let h = build_parts(c, l, &g, usize::MAX, Some(&info(i, vec![]))).heads;
            overview.push((i as u32 + 1, name(i), h.into_iter().filter(|h| h.mark.starts_with("u-")).collect::<Vec<_>>()));
        }
    }
    let mut known: Vec<Known> = vec![Known::default(); books.len()];
    let mut sets: Vec<Set> = vec![];
    for _ in 0..5 {
        sets.clear();
        let mut at = 0;
        for (i, c) in books.iter().enumerate() {
            let mut k = Known::default();
            for (j, o) in known.iter().enumerate() {
                if i != j {
                    k.pages.extend(o.pages.iter().filter(|p| p.0.starts_with("u-")).map(|(a, b)| (a.clone(), *b)));
                    k.regs.extend(o.regs.iter().cloned());
                }
            }
            let x = Extra { offset: if l.band_pages == "neu" { 0 } else { at }, band: Some(info(i, overview.clone())), known: k, words: 0, whole };
            let s = typeset_with(c, l, print, &x)?;
            at += s.pages() as u32;
            sets.push(s);
        }
        let now: Vec<Known> = sets.iter().map(|s| s.known.clone()).collect();
        let same = now == known;
        known = now;
        if same {
            break;
        }
    }
    shelf_turn(1);
    Ok(books.into_iter().zip(sets).enumerate().map(|(i, (book, set))| Volume { nr: i as u32 + 1, title: name(i), book, set }).collect())
}

#[derive(Debug, Clone, Serialize)]
pub struct Proposal {
    pub total: u32,
    pub max: u32,
    pub bands: Vec<ProposedBand>,
}
#[derive(Debug, Clone, Serialize)]
pub struct ProposedBand {
    pub start: String,
    pub first: String,
    pub pages: u32,
}
/// Schlägt möglichst gleich dicke Bände vor, lieber an Teilen als an Kapiteln geschnitten. `count` 0 = so wenige wie nötig.
pub fn propose(b: &Book, l: &Layout, count: usize) -> Result<Proposal> {
    let plain = Layout { bands: vec![], ..l.clone() };
    let s = typeset_with(b, &plain, true, &Extra::default())?;
    shelf_turn(2);
    let max = rules(l).max;
    let total = s.pages() as u32;
    let parts = b.units.iter().filter(|u| u.kind == "part").count() > 1;
    // Mögliche Schnitte: (Kennung, Titel, Seite, ist ein Teil)
    let mut cuts: Vec<(String, String, u32, bool)> = vec![];
    for u in b.units.iter().filter(|u| matches!(u.kind.as_str(), "part" | "chapter")) {
        if let Some(p) = s.known.pages.get(&format!("u-{}", u.id)) {
            // Folgt ein Kapitel direkt auf seinen Teil, wird vor dem Teil geschnitten
            cuts.push((u.id.clone(), u.title.clone(), p.1, u.kind == "part"));
        }
    }
    if cuts.len() < 2 {
        bail!("Zum Aufteilen braucht das Buch mindestens zwei Kapitel oder Teile.");
    }
    cuts[0].2 = 1;
    let n = cuts.len();
    // Jeder weitere Band bekommt eine eigene Titelei
    let head = 6.0;
    let end = |j: usize| if j < n { cuts[j].2 as f64 } else { total as f64 + 1.0 };
    let solve = |k: usize| -> Vec<usize> {
        let want = total as f64 / k as f64 + head;
        let cost = |i: usize, j: usize| {
            let len = end(j) - cuts[i].2 as f64 + if i > 0 { head } else { 0.0 };
            let d = (len - want) / want;
            d * d + if len > max as f64 { 50.0 + d } else { 0.0 } + if i > 0 && parts && !cuts[i].3 { 0.03 } else { 0.0 }
        };
        let mut best = vec![vec![(f64::INFINITY, 0usize); n + 1]; k + 1];
        best[0][0].0 = 0.0;
        for q in 1..=k {
            for j in q..=n {
                for i in (q - 1)..j {
                    let c = best[q - 1][i].0 + cost(i, j);
                    if c < best[q][j].0 {
                        best[q][j] = (c, i);
                    }
                }
            }
        }
        let mut out = vec![];
        let mut j = n;
        for q in (1..=k).rev() {
            j = best[q][j].1;
            out.push(j);
        }
        out.reverse();
        out
    };
    let pages = |v: &[usize]| v.iter().enumerate().map(|(q, i)| (end(v.get(q + 1).copied().unwrap_or(n)) - cuts[*i].2 as f64 + if q > 0 { head } else { 0.0 }) as u32).collect::<Vec<_>>();
    let least = ((total as f64 / max.max(1) as f64).ceil() as usize).max(1);
    let v = if count > 0 {
        solve(count.min(n))
    } else {
        let mut v = solve(least.min(n));
        for k in least..=(least + 12).min(n) {
            v = solve(k);
            if pages(&v).iter().all(|p| *p <= max) {
                break;
            }
        }
        v
    };
    let p = pages(&v);
    Ok(Proposal { total, max, bands: v.iter().zip(p).map(|(i, pages)| ProposedBand { start: cuts[*i].0.clone(), first: cuts[*i].1.clone(), pages }).collect() })
}
