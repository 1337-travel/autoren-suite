//! Designated motifs for envelopes. Everything is created from lines and surfaces in CMYK, without images and without transparency so that every printing house takes it.
use std::fmt::Write;

pub type Farbe = [f64; 4];
pub fn mix(a: Farbe, b: Farbe, t: f64) -> Farbe { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t.clamp(0.0, 1.0)) }
fn col(c: Farbe) -> String { format!("cmyk({:.1}%, {:.1}%, {:.1}%, {:.1}%)", c[0], c[1], c[2], c[3]) }

/// Canvas dimensions are in millimeters. cx and f are the front cover center and width.
pub struct Stift { s: String, pub w: f64, pub h: f64, pub cx: f64, pub f: f64, r: u64 }
type P = (f64, f64);
impl Stift {
    fn z(&mut self) -> f64 { self.r ^= self.r << 13; self.r ^= self.r >> 7; self.r ^= self.r << 17; (self.r >> 11) as f64 / (1u64 << 53) as f64 }
    fn zw(&mut self, a: f64, b: f64) -> f64 { a + (b - a) * self.z() }
    fn kreis(&mut self, x: f64, y: f64, r: f64, c: Farbe) { let _ = writeln!(self.s, "#place(top + left, dx: {:.2}mm, dy: {:.2}mm, circle(radius: {:.2}mm, fill: {}))", x - r, y - r, r, col(c)); }
    fn ring(&mut self, x: f64, y: f64, r: f64, d: f64, c: Farbe) { let _ = writeln!(self.s, "#place(top + left, dx: {:.2}mm, dy: {:.2}mm, circle(radius: {:.2}mm, stroke: {:.2}mm + {}))", x - r, y - r, r, d, col(c)); }
    fn rechteck(&mut self, x: f64, y: f64, w: f64, h: f64, c: Farbe) { let _ = writeln!(self.s, "#place(top + left, dx: {x:.2}mm, dy: {y:.2}mm, rect(width: {w:.2}mm, height: {h:.2}mm, fill: {}))", col(c)); }
    fn rahmen(&mut self, x: f64, y: f64, w: f64, h: f64, d: f64, c: Farbe) { let _ = writeln!(self.s, "#place(top + left, dx: {x:.2}mm, dy: {y:.2}mm, rect(width: {w:.2}mm, height: {h:.2}mm, stroke: {d:.2}mm + {}))", col(c)); }
    fn linie(&mut self, a: P, b: P, d: f64, c: Farbe) { self.zug(&[a, b], d, c, false); }
    fn flaeche(&mut self, p: &[P], c: Farbe) { self.kurve(p, None, Some(c), true); }
    fn zug(&mut self, p: &[P], d: f64, c: Farbe, zu: bool) { self.kurve(p, Some((d, c)), None, zu); }
    fn kurve(&mut self, p: &[P], st: Option<(f64, Farbe)>, f: Option<Farbe>, zu: bool) {
        let _ = write!(self.s, "#place(top + left, curve({}{}curve.move(({:.2}mm, {:.2}mm))", f.map(|c| format!("fill: {}, ", col(c))).unwrap_or_default(), st.map(|(d, c)| format!("stroke: (paint: {}, thickness: {d:.2}mm, cap: \"round\", join: \"round\"), ", col(c))).unwrap_or_default(), p[0].0, p[0].1);
        for q in &p[1..] { let _ = write!(self.s, ", curve.line(({:.2}mm, {:.2}mm))", q.0, q.1); }
        let _ = writeln!(self.s, "{}))", if zu { ", curve.close(mode: \"straight\")" } else { "" });
    }
    /// Soft curve through all points.
    fn weich(&mut self, p: &[P], zu: bool, st: Option<(f64, Farbe)>, f: Option<Farbe>) {
        let n = p.len() as i64;
        let g = |i: i64| if zu { p[i.rem_euclid(n) as usize] } else { p[i.clamp(0, n - 1) as usize] };
        let _ = write!(self.s, "#place(top + left, curve({}{}curve.move(({:.2}mm, {:.2}mm))", f.map(|c| format!("fill: {}, ", col(c))).unwrap_or_default(), st.map(|(d, c)| format!("stroke: (paint: {}, thickness: {d:.2}mm, cap: \"round\", join: \"round\"), ", col(c))).unwrap_or_default(), p[0].0, p[0].1);
        for i in 0..if zu { n } else { n - 1 } {
            let (a, b, c, d) = (g(i - 1), g(i), g(i + 1), g(i + 2));
            let _ = write!(self.s, ", curve.cubic(({:.2}mm, {:.2}mm), ({:.2}mm, {:.2}mm), ({:.2}mm, {:.2}mm))", b.0 + (c.0 - a.0) / 6.0, b.1 + (c.1 - a.1) / 6.0, c.0 - (d.0 - b.0) / 6.0, c.1 - (d.1 - b.1) / 6.0, c.0, c.1);
        }
        let _ = writeln!(self.s, "{}))", if zu { ", curve.close()" } else { "" });
    }
    /// History of stripes. Genuine gradients do not survive the transformation for pressure everywhere.
    fn himmel(&mut self, y0: f64, y1: f64, a: Farbe, b: Farbe) {
        let n = 72;
        let d = (y1 - y0) / n as f64;
        for i in 0..n { let (w, y) = (self.w, y0 + d * i as f64); self.rechteck(0.0, y, w, d + 0.35, mix(a, b, i as f64 / (n - 1) as f64)); }
    }
    /// Hill edge with several waves, closed below.
    fn ruecken(&mut self, y: f64, hub: f64, zack: f64, c: Farbe) -> Vec<P> {
        let (a, b, d) = (self.zw(0.0, 6.3), self.zw(0.0, 6.3), self.zw(0.0, 6.3));
        let n = 70;
        let mut p = vec![];
        for i in 0..=n {
            let x = self.w * i as f64 / n as f64;
            let t = x / self.f * 6.283;
            let r = self.zw(-1.0, 1.0) * zack;
            p.push((x, y - hub * (0.55 * (t * 0.55 + a).sin() + 0.3 * (t * 1.3 + b).sin() + 0.15 * (t * 2.9 + d).sin() + r)));
        }
        let kante = p.clone();
        p.push((self.w, self.h));
        p.push((0.0, self.h));
        self.flaeche(&p, c);
        kante
    }
    fn blatt(&mut self, x: f64, y: f64, l: f64, w: f64, b: f64, c: Farbe) {
        let (s, k) = w.sin_cos();
        let q = |u: f64, v: f64| (x + u * k - v * s, y + u * s + v * k);
        self.weich(&[q(0.0, 0.0), q(l * 0.3, -b * 0.42), q(l * 0.65, -b * 0.4), q(l, 0.0), q(l * 0.65, b * 0.4), q(l * 0.3, b * 0.42)], true, None, Some(c));
    }
    fn zweig(&mut self, x: f64, y: f64, w: f64, l: f64, k: f64, c: Farbe, c2: Farbe) {
        let n = 9;
        let mut p = vec![(x, y)];
        let mut a = w;
        let (mut px, mut py) = (x, y);
        for _ in 0..n { a += k / n as f64; px += a.cos() * l / n as f64; py += a.sin() * l / n as f64; p.push((px, py)); }
        self.weich(&p, false, Some((0.45, c)), None);
        for i in 1..p.len() {
            let r = (p[i].1 - p[i - 1].1).atan2(p[i].0 - p[i - 1].0);
            let g = l * 0.21 * (1.1 - i as f64 / (n as f64 * 1.6));
            for s in [-1.0, 1.0] { let d = self.zw(0.55, 0.95) * s; self.blatt(p[i].0, p[i].1, g, r + d, g * 0.55, if (i as f64 * s) as i64 % 2 == 0 { c } else { c2 }); }
        }
        let e = p[p.len() - 1];
        self.blatt(e.0, e.1, l * 0.14, a, l * 0.08, c);
    }
    fn bluete(&mut self, x: f64, y: f64, r: f64, c: Farbe, m: Farbe) {
        let o = self.zw(0.0, 1.2);
        for i in 0..6 { let w = o + i as f64 * 1.0472; self.blatt(x + w.cos() * r * 0.12, y + w.sin() * r * 0.12, r, w, r * 0.85, if i % 2 == 0 { c } else { mix(c, m, 0.22) }); }
        self.kreis(x, y, r * 0.26, m);
    }
    fn tanne(&mut self, x: f64, y: f64, g: f64, c: Farbe) {
        let b = g * 0.36;
        let mut p = vec![(x, y - g)];
        for i in 1..=5 { let t = i as f64 / 5.0; p.push((x + b * t * 0.5, y - g * (1.0 - t * 0.92))); if i < 5 { p.push((x + b * t * 0.28, y - g * (1.0 - t * 0.92))); } }
        let mut q: Vec<P> = p[1..].iter().rev().map(|a| (2.0 * x - a.0, a.1)).collect();
        p.append(&mut q);
        self.flaeche(&p, c);
        self.rechteck(x - g * 0.018, y - g * 0.09, g * 0.036, g * 0.12, c);
    }
    fn vogel(&mut self, x: f64, y: f64, g: f64, c: Farbe) { self.weich(&[(x - g, y - g * 0.35), (x - g * 0.45, y - g * 0.5), (x, y), (x + g * 0.45, y - g * 0.5), (x + g, y - g * 0.3)], false, Some((g * 0.13, c)), None); }
    fn wolke(&mut self, x: f64, y: f64, g: f64, c: Farbe) { for (a, b, r) in [(-0.9, 0.08, 0.42), (-0.35, -0.22, 0.55), (0.3, -0.12, 0.6), (0.95, 0.1, 0.4)] { self.kreis(x + a * g, y + b * g, r * g, c); } self.rechteck(x - g * 0.95, y + g * 0.1, g * 1.95, g * 0.4, c); }
    fn stern(&mut self, x: f64, y: f64, r: f64, n: usize, innen: f64, dreh: f64, c: Farbe) { let p: Vec<P> = (0..n * 2).map(|i| { let w = dreh + i as f64 * std::f64::consts::PI / n as f64 - 1.5708; let q = if i % 2 == 0 { r } else { r * innen }; (x + w.cos() * q, y + w.sin() * q) }).collect(); self.flaeche(&p, c); }
}
/// All motifs with German name.
pub const MOTIVE: [(&str, &str); 30] = [
    ("", "Ohne Motiv"), ("berge", "Berge"), ("wald", "Wald"), ("meer", "Meer bei Nacht"), ("stadt", "Stadt"), ("haus", "Haus am Hügel"), ("strasse", "Landstraße"), ("fenster", "Licht im Fenster"), ("sterne", "Sternenhimmel"), ("planeten", "Planeten"),
    ("kompass", "Kompass"), ("schluessel", "Schlüssel"), ("dolch", "Dolch"), ("krone", "Krone"), ("blaetter", "Blätter"), ("blumen", "Blumen"), ("herz", "Herz"), ("feder", "Feder"), ("deko", "Zwanziger Jahre"), ("rahmen", "Klassischer Rahmen"),
    ("flaechen", "Weiche Flächen"), ("formen", "Bunte Formen"), ("streifen", "Streifen"), ("punkte", "Punkte"), ("boegen", "Bögen"), ("spirale", "Sog"), ("riss", "Splitter"), ("linien", "Höhenlinien"), ("stufen", "Stufen nach oben"), ("ballon", "Ballons und Wolken"),
];
/// Generate Typst for a w by h millimeter canvas using the background, primary, secondary and accent colors in p.
pub fn zeichnen(name: &str, saat: u64, p: [Farbe; 4], w: f64, h: f64, cx: f64, f: f64) -> String {
    let mut s = Stift { s: String::new(), w, h, cx, f, r: saat.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x51_7C_C1_B7_27_22_0A_95 };
    s.z();
    let [bg, a, b, c] = p;
    match name {
        "berge" => {
            s.himmel(0.0, h * 0.78, bg, mix(bg, b, 0.75));
            s.kreis(cx + f * 0.16, h * 0.42, f * 0.15, c);
            for i in 0..5 { let t = i as f64 / 4.0; s.ruecken(h * (0.6 + 0.09 * i as f64), h * (0.085 - 0.01 * i as f64), 0.16 - 0.02 * i as f64, mix(mix(bg, b, 0.75), a, 0.3 + 0.7 * t)); }
            for i in 0..3 { let d = i as f64; s.vogel(cx - f * (0.22 - 0.07 * d), h * (0.4 - 0.022 * d), f * (0.022 - 0.003 * d), a); }
        }
        "wald" => {
            s.himmel(0.0, h * 0.8, bg, mix(bg, b, 0.8));
            s.kreis(cx, h * 0.45, f * 0.17, c);
            for l in 0..4 {
                let t = l as f64 / 3.0;
                let farbe = mix(mix(bg, b, 0.8), a, 0.3 + 0.7 * t);
                let y = h * (0.7 + 0.1 * l as f64);
                let mut x = -f * 0.05;
                while x < w + f * 0.05 { let g = f * s.zw(0.24, 0.42) * (0.75 + 0.5 * t); s.tanne(x, y + f * 0.02, g, farbe); x += f * s.zw(0.055, 0.11) * (0.8 + 0.7 * t); }
                s.rechteck(0.0, y, w, h - y, farbe);
            }
        }
        "meer" => {
            s.himmel(0.0, h * 0.6, bg, mix(bg, b, 0.55));
            for _ in 0..70 { let (x, y, r) = (s.zw(0.0, w), s.zw(0.0, h * 0.45), s.zw(0.12, 0.34)); s.kreis(x, y, r, mix(bg, c, 0.65)); }
            s.kreis(cx, h * 0.4, f * 0.17, c);
            s.rechteck(0.0, h * 0.6, w, h * 0.4, a);
            for i in 0..26 { let t = i as f64 / 25.0; let y = h * (0.615 + 0.37 * t); let b2 = f * (0.05 + 0.17 * t) * s.zw(0.5, 1.15); let v = f * s.zw(-0.05, 0.05) * (0.4 + t); s.linie((cx - b2 + v, y), (cx + b2 + v, y), 0.35 + 0.75 * t, mix(a, c, 0.85 - 0.45 * t)); }
            for i in 0..22 { let t = i as f64 / 21.0; let (y, x) = (h * (0.63 + 0.36 * t), s.zw(0.0, w)); let l = f * s.zw(0.05, 0.16); s.linie((x, y), (x + l, y), 0.3, mix(a, b, 0.55)); }
        }
        "stadt" => {
            s.himmel(0.0, h * 0.85, bg, mix(bg, b, 0.8));
            s.kreis(cx + f * 0.2, h * 0.36, f * 0.1, c);
            for l in 0..3 {
                let t = l as f64 / 2.0;
                let farbe = mix(mix(bg, b, 0.8), a, 0.4 + 0.6 * t);
                let mut x = -2.0;
                while x < w {
                    let bw = f * s.zw(0.07, 0.15);
                    let bh = h * s.zw(0.12, 0.34) * (1.15 - 0.35 * t);
                    let y = h * (0.76 + 0.09 * l as f64) - bh;
                    s.rechteck(x, y, bw + 0.2, h - y, farbe);
                    if s.z() < 0.3 { s.linie((x + bw / 2.0, y), (x + bw / 2.0, y - h * 0.04), 0.5, farbe); }
                    if l == 2 { let (nx, ny) = (4, ((h * 0.99 - y) / (f * 0.032)) as i64); let g = bw / 9.0; for i in 0..nx { for j in 1..ny { if s.z() < 0.34 { let q = if s.z() < 0.8 { c } else { mix(c, a, 0.5) }; s.rechteck(x + g * (1.0 + 2.0 * i as f64), y + f * 0.032 * j as f64, g, f * 0.016, q); } } } }
                    x += bw;
                }
            }
        }
        "haus" => {
            s.himmel(0.0, h, bg, mix(bg, b, 0.7));
            for _ in 0..60 { let (x, y, r) = (s.zw(0.0, w), s.zw(0.0, h * 0.5), s.zw(0.1, 0.3)); s.kreis(x, y, r, mix(bg, c, 0.6)); }
            s.kreis(cx - f * 0.2, h * 0.42, f * 0.1, mix(c, bg, 0.12));
            s.weich(&[(-10.0, h * 0.86), (cx - f * 0.3, h * 0.79), (cx + f * 0.08, h * 0.7), (cx + f * 0.35, h * 0.75), (w + 10.0, h * 0.84), (w + 10.0, h + 20.0), (-10.0, h + 20.0)], true, None, Some(a));
            let (x, y, g) = (cx + f * 0.04, h * 0.715, f * 0.2);
            s.rechteck(x, y - g * 0.75, g, g * 0.95, a);
            s.flaeche(&[(x - g * 0.12, y - g * 0.72), (x + g * 0.5, y - g * 1.35), (x + g * 1.12, y - g * 0.72)], a);
            s.rechteck(x + g * 0.74, y - g * 1.36, g * 0.14, g * 0.4, a);
            for (u, v, an) in [(0.18, 0.5, false), (0.6, 0.5, true), (0.18, 0.12, false)] { s.rechteck(x + g * u, y - g * v, g * 0.2, g * 0.24, if an { c } else { mix(a, bg, 0.35) }); }
            s.rechteck(x + g * 0.6, y - g * 0.14, g * 0.2, g * 0.36, mix(a, bg, 0.35));
            s.linie((x + g * 0.7, y - g * 0.5), (x + g * 0.7, y - g * 0.26), 0.4, a);
            // Bark tree
            let (bx, by) = (cx - f * 0.18, h * 0.78);
            let mut st = vec![(bx, by, -1.5708f64, f * 0.13, 1.5f64, 0)];
            while let Some((x, y, w0, l, d, n)) = st.pop() { let e = (x + w0.cos() * l, y + w0.sin() * l); s.linie((x, y), e, d, a); if n < 6 { for k in [-1.0, 1.0] { let v = s.zw(0.25, 0.6) * k; let q = s.zw(0.62, 0.82); st.push((e.0, e.1, w0 + v, l * q, (d * 0.66).max(0.2), n + 1)); } } }
        }
        "strasse" => {
            s.himmel(0.0, h * 0.62, bg, mix(bg, b, 0.9));
            s.kreis(cx, h * 0.57, f * 0.2, c);
            s.rechteck(0.0, h * 0.62, w, h * 0.38, a);
            let y0 = h * 0.62;
            s.flaeche(&[(cx - f * 0.012, y0), (cx + f * 0.012, y0), (cx + f * 0.42, h + 1.0), (cx - f * 0.42, h + 1.0)], mix(a, bg, 0.35));
            for i in 0..8 { let (t, u) = ((i as f64 / 9.0).powf(1.9), ((i as f64 + 0.5) / 9.0).powf(1.9)); let (p, q) = (y0 + (h - y0) * t, y0 + (h - y0) * u); s.flaeche(&[(cx - f * 0.012 * t - 0.1, p), (cx + f * 0.012 * t + 0.1, p), (cx + f * 0.012 * u + 0.1, q), (cx - f * 0.012 * u - 0.1, q)], c); }
            let mut alt: Option<(P, P)> = None;
            for i in 0..7 { let t = (i as f64 / 6.0).powf(2.2); let (x, y, g) = (cx + f * (0.05 + 0.6 * t), y0 + (h - y0) * 0.55 * t, f * (0.05 + 0.75 * t)); s.linie((x, y), (x, y - g), 0.3 + 1.5 * t, a); s.linie((x - g * 0.13, y - g * 0.88), (x + g * 0.13, y - g * 0.88), 0.25 + 1.0 * t, a); let n = ((x - g * 0.13, y - g * 0.88), (x + g * 0.13, y - g * 0.88)); if let Some(v) = alt { for (p, q) in [(v.0, n.0), (v.1, n.1)] { s.weich(&[p, ((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0 + (q.0 - p.0).abs() * 0.1), q], false, Some((0.22, a)), None); } } alt = Some(n); }
        }
        "fenster" => {
            let (x, y, g) = (cx - f * 0.15, h * 0.36, f * 0.3);
            s.flaeche(&[(x, y + g * 1.4), (x + g, y + g * 1.4), (x + g * 1.9, h + 1.0), (x - g * 0.9, h + 1.0)], mix(bg, b, 0.45));
            s.rechteck(x - g * 0.07, y - g * 0.07, g * 1.14, g * 1.54, a);
            s.rechteck(x, y, g, g * 1.4, c);
            s.rechteck(x + g * 0.47, y, g * 0.06, g * 1.4, a);
            s.rechteck(x, y + g * 0.66, g, g * 0.06, a);
            // Shape in the Light
            let (px, py, k) = (x + g * 0.72, y + g * 1.4, g * 0.72);
            s.kreis(px, py - k * 0.92, k * 0.12, a);
            s.weich(&[(px - k * 0.2, py), (px - k * 0.21, py - k * 0.55), (px - k * 0.08, py - k * 0.78), (px + k * 0.08, py - k * 0.78), (px + k * 0.21, py - k * 0.55), (px + k * 0.2, py)], true, None, Some(a));
            s.rechteck(x - g * 0.12, y + g * 1.4, g * 1.24, g * 0.09, a);
        }
        "sterne" => {
            s.himmel(0.0, h, bg, mix(bg, a, 0.85));
            for _ in 0..260 { let (x, y, r) = (s.zw(0.0, w), s.zw(0.0, h), s.zw(0.08, 0.42)); let t = s.zw(0.25, 0.95); s.kreis(x, y, r, mix(bg, c, t)); }
            let mut v = vec![];
            for i in 0..8 { v.push((cx + f * (-0.33 + 0.094 * i as f64), h * (0.5 + s.zw(-0.09, 0.09)))); }
            s.zug(&v, 0.28, mix(bg, c, 0.6), false);
            for q in v { let r = s.zw(0.9, 1.9); s.stern(q.0, q.1, r * 1.5, 4, 0.28, 0.0, c); }
        }
        "planeten" => {
            s.himmel(0.0, h, bg, mix(bg, a, 0.55));
            for _ in 0..200 { let (x, y, r) = (s.zw(0.0, w), s.zw(0.0, h), s.zw(0.08, 0.35)); s.kreis(x, y, r, mix(bg, c, 0.7)); }
            let (x, y, r) = (cx, h * 0.54, f * 0.24);
            for (i, k) in [1.0, 0.93, 0.83, 0.7, 0.55].iter().enumerate() { s.kreis(x - r * (1.0 - k) * 0.6, y - r * (1.0 - k) * 0.6, r * k, mix(a, b, 0.25 + 0.17 * i as f64)); }
            // Ring: rear part is covered by the planet, the front one lies above
            for (k, d) in [(1.75, 1.6), (1.55, 0.9), (1.95, 0.5)] { let p: Vec<P> = (0..=30).map(|i| { let w = -0.02 + i as f64 / 30.0 * 3.18; (x + (w.cos() * r * k) * 0.96 - (w.sin() * r * k * 0.22) * 0.28, y + (w.cos() * r * k) * -0.28 + (w.sin() * r * k * 0.22) * 0.96) }).collect(); s.weich(&p, false, Some((d, c)), None); }
            s.kreis(cx + f * 0.34, h * 0.33, f * 0.05, b);
            s.kreis(cx - f * 0.33, h * 0.75, f * 0.03, c);
        }
        "kompass" => {
            let (x, y, r) = (cx, h * 0.54, f * 0.36);
            for (k, d) in [(1.0, 0.9), (0.94, 0.3), (0.66, 0.3), (0.62, 0.6)] { s.ring(x, y, r * k, d, a); }
            for i in 0..72 { let w = i as f64 * 0.087266; let k = if i % 6 == 0 { 0.82 } else { 0.89 }; s.linie((x + w.cos() * r * 0.94, y + w.sin() * r * 0.94), (x + w.cos() * r * k, y + w.sin() * r * k), if i % 6 == 0 { 0.5 } else { 0.22 }, a); }
            s.stern(x, y, r * 0.6, 4, 0.2, 0.7854, b);
            s.stern(x, y, r * 0.92, 4, 0.13, 0.0, a);
            s.flaeche(&[(x, y - r * 0.92), (x + r * 0.085, y - r * 0.085), (x, y)], c);
            s.flaeche(&[(x, y + r * 0.92), (x - r * 0.085, y + r * 0.085), (x, y)], c);
            s.kreis(x, y, r * 0.055, c);
        }
        "schluessel" => {
            let (x, y, g) = (cx, h * 0.36, f * 0.13);
            for (dx, dy) in [(0.0, -0.95), (-0.82, 0.25), (0.82, 0.25)] { s.ring(x + dx * g * 0.72, y + dy * g * 0.72, g * 0.62, g * 0.2, a); }
            s.kreis(x, y, g * 0.3, c);
            s.rechteck(x - g * 0.13, y + g * 0.7, g * 0.26, h * 0.34, a);
            for k in [0.85, 1.15] { s.rechteck(x - g * 0.34, y + g * k, g * 0.68, g * 0.14, a); }
            let u = y + g * 0.7 + h * 0.34;
            s.rechteck(x + g * 0.1, u - g * 1.45, g * 0.78, g * 0.36, a); s.rechteck(x + g * 0.1, u - g * 0.85, g * 1.02, g * 0.5, a); s.rechteck(x + g * 0.55, u - g * 1.45, g * 0.33, g * 1.1, a);
            s.rechteck(x + g * 0.62, u - g * 1.02, g * 0.12, g * 0.24, bg);
        }
        "dolch" => {
            let (x, y, g) = (cx, h * 0.34, f * 0.05);
            s.flaeche(&[(x - g * 0.75, y + g * 3.2), (x + g * 0.75, y + g * 3.2), (x + g * 0.6, y + h * 0.36), (x, y + h * 0.43), (x - g * 0.6, y + h * 0.36)], b);
            s.flaeche(&[(x, y + g * 3.2), (x + g * 0.75, y + g * 3.2), (x + g * 0.6, y + h * 0.36), (x, y + h * 0.43)], mix(b, a, 0.3));
            s.weich(&[(x - g * 2.6, y + g * 2.55), (x - g * 1.0, y + g * 2.9), (x + g * 1.0, y + g * 2.9), (x + g * 2.6, y + g * 2.55), (x + g * 2.5, y + g * 3.3), (x, y + g * 3.6), (x - g * 2.5, y + g * 3.3)], true, None, Some(a));
            s.rechteck(x - g * 0.45, y, g * 0.9, g * 2.8, a);
            for i in 0..5 { s.linie((x - g * 0.45, y + g * (0.45 + 0.5 * i as f64)), (x + g * 0.45, y + g * (0.2 + 0.5 * i as f64)), 0.35, bg); }
            s.kreis(x, y - g * 0.2, g * 0.72, a); s.kreis(x, y - g * 0.2, g * 0.36, c);
            let t = y + h * 0.43 + g * 1.6;
            s.weich(&[(x, t - g * 1.0), (x + g * 0.48, t + g * 0.2), (x, t + g * 0.75), (x - g * 0.48, t + g * 0.2)], true, None, Some(c));
        }
        "krone" => {
            let (x, y, g) = (cx, h * 0.5, f * 0.26);
            for i in 0..36 { let w = i as f64 * 0.17453; let (r0, r1) = (g * 1.25, g * if i % 2 == 0 { 1.75 } else { 1.5 }); s.linie((x + w.cos() * r0, y + w.sin() * r0), (x + w.cos() * r1, y + w.sin() * r1), 0.4, mix(bg, a, 0.6)); }
            let u = y + g * 0.45;
            s.flaeche(&[(x - g * 0.85, u), (x - g, y - g * 0.4), (x - g * 0.48, y + g * 0.02), (x, y - g * 0.75), (x + g * 0.48, y + g * 0.02), (x + g, y - g * 0.4), (x + g * 0.85, u)], a);
            for (dx, dy, r) in [(-1.0, -0.46, 0.09), (0.0, -0.84, 0.12), (1.0, -0.46, 0.09)] { s.kreis(x + dx * g, y + dy * g, r * g, c); }
            s.rechteck(x - g * 0.88, u + g * 0.05, g * 1.76, g * 0.2, a);
            for i in 0..5 { s.kreis(x + g * (-0.66 + 0.33 * i as f64), u + g * 0.15, g * 0.055, if i % 2 == 0 { c } else { b }); }
        }
        "blaetter" => {
            let e = f / 2.0;
            for (x, y, w0, l, k) in [(cx - e, -4.0, 0.95, 0.78, -0.5), (cx - e - 3.0, h * 0.1, 0.35, 0.5, 0.5), (cx - e * 0.3, -6.0, 1.3, 0.34, 0.5), (cx + e, h + 4.0, -2.2, 0.85, -0.5), (cx + e + 3.0, h * 0.88, -2.8, 0.5, 0.6), (cx + e * 0.25, h + 5.0, -1.8, 0.38, 0.4), (cx + e + 2.0, -3.0, 2.3, 0.42, 0.4), (cx - e - 2.0, h + 3.0, -0.8, 0.46, 0.4)] { let t = s.zw(0.0, 0.45); s.zweig(x, y, w0, f * l, k, mix(a, b, t), mix(a, b, (t + 0.4).min(1.0))); }
            for _ in 0..12 { let (o, y) = (s.z(), s.zw(0.0, 1.0)); let x = if o < 0.5 { cx - e * s.zw(0.72, 0.95) } else { cx + e * s.zw(0.72, 0.95) }; let r = s.zw(0.6, 1.3); s.kreis(x, h * y, r, c); }
        }
        "blumen" => {
            let (x, y, r) = (cx, h * 0.5, f * 0.36);
            for i in 0..20 { let w = i as f64 * 0.31416; let (px, py) = (x + w.cos() * r, y + w.sin() * r * 1.18); let g = f * s.zw(0.09, 0.14); let d = s.zw(0.3, 1.0); s.blatt(px, py, g, w + 1.57 + d, g * 0.45, a); s.blatt(px, py, g * 0.9, w + 1.57 - d, g * 0.42, mix(a, b, 0.35)); }
            for i in 0..11 { let w = i as f64 * 0.5712 + 0.2; let q = f * s.zw(0.045, 0.085); let v = r * s.zw(0.96, 1.05); s.bluete(x + w.cos() * v, y + w.sin() * v * 1.18, q, if i % 3 == 0 { b } else { c }, if i % 3 == 0 { c } else { mix(b, bg, 0.3) }); }
        }
        "herz" => {
            let (x, y) = (cx, h * 0.54);
            let form = |k: f64| -> Vec<P> { (0..40).map(|i| { let t = i as f64 * 0.15708; (x + k * 16.0 * t.sin().powi(3) / 17.0, y - k * (13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos()) / 17.0) }).collect() };
            for (i, k) in [0.4, 0.34, 0.28, 0.22].iter().enumerate() { let q = form(f * k); s.weich(&q, true, None, Some([a, mix(a, b, 0.5), b, mix(b, c, 0.5)][i])); }
            let q = form(f * 0.14); s.weich(&q, true, None, Some(c));
        }
        "feder" => {
            let (x0, y0, l) = (cx - f * 0.2, h * 0.8, h * 0.5);
            let q = |t: f64| (x0 + f * 0.42 * t.powf(1.25), y0 - l * t);
            let n = 46;
            for i in 0..n { let t = 0.2 + 0.8 * i as f64 / n as f64; let (p, v) = (q(t), q(t + 0.02)); let r = (v.1 - p.1).atan2(v.0 - p.0); let g = f * 0.2 * ((t - 0.16) / 0.84).powf(0.45) * (1.12 - t).powf(0.55); for k in [-1.0, 1.0] { s.blatt(p.0, p.1, g * if k > 0.0 { 1.0 } else { 0.72 }, r + k * 0.72, f * 0.026, if i % 9 == 4 { mix(a, bg, 0.35) } else if k > 0.0 { a } else { b }); } }
            let p: Vec<P> = (0..=12).map(|i| q(i as f64 / 12.0)).collect();
            s.weich(&p, false, Some((0.7, c)), None);
            s.weich(&[(x0 - f * 0.12, y0 + h * 0.03), (x0, y0 + h * 0.012), (x0 + f * 0.1, y0 + h * 0.034), (x0 + f * 0.24, y0 + h * 0.018), (x0 + f * 0.42, y0 + h * 0.03)], false, Some((0.5, c)), None);
        }
        "deko" => {
            let u = h * 0.97;
            for i in 0..27 { let w = -std::f64::consts::PI * (i as f64 + 0.5) / 27.0; let k = if i % 2 == 0 { 0.62 } else { 0.5 }; s.linie((cx + w.cos() * f * 0.13, u + w.sin() * f * 0.13), (cx + w.cos() * h * k, u + w.sin() * h * k), if i % 2 == 0 { 0.7 } else { 0.35 }, if i % 2 == 0 { a } else { b }); }
            for (k, d) in [(0.13, 1.0), (0.1, 0.4), (0.3, 0.5), (0.32, 0.9)] { s.ring(cx, u, f * k, d, a); }
            s.kreis(cx, u, f * 0.07, c);
            let (x, m) = (cx - f / 2.0, f * 0.055);
            s.rahmen(x + m, m, f - 2.0 * m, h - 2.0 * m, 0.9, a);
            s.rahmen(x + m * 1.35, m * 1.35, f - 2.7 * m, h - 2.7 * m, 0.3, a);
            for (ex, ey, sx, sy) in [(x + m, m, 1.0, 1.0), (x + f - m, m, -1.0, 1.0), (x + m, h - m, 1.0, -1.0), (x + f - m, h - m, -1.0, -1.0)] { for k in 1..4 { let g = m * 0.62 * k as f64; s.linie((ex, ey + sy * g), (ex + sx * g, ey + sy * g), 0.5, a); s.linie((ex + sx * g, ey), (ex + sx * g, ey + sy * g), 0.5, a); } }
        }
        "rahmen" => {
            let (x, m) = (cx - f / 2.0, f * 0.065);
            s.rahmen(x + m, m, f - 2.0 * m, h - 2.0 * m, 1.1, a);
            s.rahmen(x + m * 1.4, m * 1.4, f - 2.8 * m, h - 2.8 * m, 0.3, a);
            for (ex, ey, sx, sy) in [(x + m * 1.4, m * 1.4, 1.0, 1.0), (x + f - m * 1.4, m * 1.4, -1.0, 1.0), (x + m * 1.4, h - m * 1.4, 1.0, -1.0), (x + f - m * 1.4, h - m * 1.4, -1.0, -1.0)] {
                let g = f * 0.13;
                for (u, v) in [(1.0, 0.0), (0.0, 1.0)] { let p: Vec<P> = (0..26).map(|i| { let t = i as f64 / 25.0; let w = t * 8.2; let r = 0.36 * (1.0 - t) + 0.02; let (e, q) = (0.62 - (w.cos() * r) , 0.38 - w.sin() * r); (ex + sx * g * (u * e + v * q), ey + sy * g * (u * q + v * e)) }).collect(); s.weich(&p, false, Some((0.45, a)), None); }
                s.blatt(ex + sx * g * 0.1, ey + sy * g * 0.1, g * 0.62, (sy).atan2(sx), g * 0.3, b);
                s.kreis(ex + sx * g * 0.62, ey + sy * g * 0.62, g * 0.06, c);
            }
            for (yy, k) in [(m * 1.4, 1.0), (h - m * 1.4, -1.0)] { for d in [-1.0, 1.0] { s.blatt(cx, yy + k * f * 0.045, f * 0.12, if d > 0.0 { 0.0 } else { std::f64::consts::PI }, f * 0.028, b); } s.stern(cx, yy + k * f * 0.045, f * 0.026, 4, 0.4, 0.0, a); }
        }
        "flaechen" => {
            for (i, (x, y, r)) in [(-0.38, 0.12, 0.42), (0.36, 0.3, 0.4), (-0.2, 0.58, 0.44), (0.3, 0.88, 0.5), (-0.46, 0.97, 0.3)].iter().enumerate() {
                let n = 8;
                let o = s.zw(0.0, 6.0);
                let p: Vec<P> = (0..n).map(|k| { let w = o + k as f64 * 6.2832 / n as f64; let q = f * r * s.zw(0.72, 1.15); (cx + f * x + w.cos() * q, h * y + w.sin() * q) }).collect();
                s.weich(&p, true, None, Some([a, b, mix(a, b, 0.5), c, mix(b, c, 0.5)][i]));
            }
        }
        "formen" => {
            let g = f / 5.0;
            let farben = [a, b, c, mix(a, b, 0.5), mix(b, bg, 0.4)];
            let mut y = 0.0;
            while y < h { let mut x = cx - f / 2.0 - ((cx - f / 2.0) / g).ceil() * g; while x < w {
                let i = (s.z() * 7.0) as usize;
                let (q, r) = (farben[(s.z() * 5.0) as usize], farben[(s.z() * 5.0) as usize]);
                let viertel = |s: &mut Stift, ex: f64, ey: f64, k: f64, q: Farbe| { let p: Vec<P> = std::iter::once((ex, ey)).chain((0..=12).map(|j| { let w = k * 1.5708 + j as f64 * 0.1309; (ex + w.cos() * g, ey + w.sin() * g) })).collect(); s.flaeche(&p, q); };
                match i { 0 => s.rechteck(x, y, g + 0.05, g + 0.05, q), 1 => { s.rechteck(x, y, g + 0.05, g + 0.05, r); s.kreis(x + g / 2.0, y + g / 2.0, g * 0.36, q); } 2 => viertel(&mut s, x, y, 0.0, q), 3 => viertel(&mut s, x + g, y + g, 2.0, q), 4 => { s.rechteck(x, y, g + 0.05, g + 0.05, r); viertel(&mut s, x + g, y, 1.0, q); } 5 => s.flaeche(&[(x, y + g), (x + g, y), (x + g, y + g)], q), _ => {} }
                x += g; } y += g; }
        }
        "streifen" => { let d = f / 9.0; let mut x = -h; let mut i = 0; while x < w + h { if i % 2 == 0 { s.flaeche(&[(x, 0.0), (x + d, 0.0), (x + d - h * 0.55, h), (x - h * 0.55, h)], [a, b, a, c][(i / 2) % 4]); } x += d; i += 1; } }
        "punkte" => { let g = f / 17.0; let (ny, nx) = ((h / g) as i64 + 2, (w / g) as i64 + 2); for j in 0..ny { for i in 0..nx { let (x, y) = (i as f64 * g + if j % 2 == 0 { 0.0 } else { g / 2.0 }, j as f64 * g); let d = ((x - cx).powi(2) + (y - h * 0.62).powi(2)).sqrt() / (h * 0.55); let r = g * 0.56 * (1.0 - d); if r > 0.15 { s.kreis(x, y, r, if d < 0.33 { c } else if d < 0.62 { b } else { a }); } } } }
        "boegen" => { let (y, n) = (h * 0.86, 7); for i in 0..n { let r = f * (0.56 - 0.075 * i as f64); let q = [a, b, bg, c, a, bg, b][i]; s.kreis(cx, y - f * 0.18, r, q); s.rechteck(cx - r, y - f * 0.18, 2.0 * r, h, q); } s.kreis(cx, y - f * 0.18, f * 0.03, c); }
        "spirale" => { for i in 0..26 { let k = 1.0 - i as f64 / 26.0; let w = i as f64 * 0.33; let v = f * 0.13 * (1.0 - k); let r = f * 0.92 * k.powf(1.25) + f * 0.012; s.kreis(cx + w.cos() * v, h * 0.55 + w.sin() * v, r, if i % 2 == 0 { mix(a, c, (1.0 - k).powi(3) * 0.9) } else { bg }); } s.kreis(cx + (8.25f64).cos() * f * 0.12, h * 0.55 + (8.25f64).sin() * f * 0.12, f * 0.013, c); }
        "riss" => {
            let (x, y) = (cx + f * 0.08, h * 0.46);
            let n = 17;
            let mut w0: Vec<f64> = (0..n).map(|i| (i as f64 + s.zw(-0.33, 0.33)) * 6.2832 / n as f64).collect();
            w0.push(w0[0] + 6.2832);
            let mut ringe: Vec<Vec<P>> = vec![vec![(x, y); n + 1]];
            for k in [0.06, 0.15, 0.28, 0.47, 0.75, 1.4] { let mut v: Vec<P> = w0[..n].iter().map(|w| { let q = f * k * s.zw(0.82, 1.2); (x + w.cos() * q, y + w.sin() * q) }).collect(); v.push(v[0]); ringe.push(v); }
            for j in 1..ringe.len() { for i in 0..n { let t = s.z(); let q = if t < 0.1 { c } else { mix(bg, if t < 0.55 { a } else { b }, s.zw(0.12, 0.85)) }; let p = [ringe[j - 1][i], ringe[j - 1][i + 1], ringe[j][i + 1], ringe[j][i]]; s.flaeche(&p, q); s.zug(&p, 0.32, bg, true); } }
        }
        "linien" => { for i in 0..34 { let y0 = h * (0.18 + 0.026 * i as f64); let p: Vec<P> = (0..=40).map(|k| { let x = w * k as f64 / 40.0; let t = (x - cx) / f; let berg = (-(t * 3.1).powi(2)).exp() * h * 0.17 * ((i as f64 * 0.55 + t * 5.0).sin() * 0.45 + 0.75) * (i as f64 / 14.0).min(1.0); (x, y0 - berg + (t * 9.0 + i as f64 * 0.35).sin() * h * 0.004) }).collect(); let mut z = p.clone(); z.push((w, h + 2.0)); z.push((0.0, h + 2.0)); s.flaeche(&z, bg); s.weich(&p, false, Some((0.42, if i % 8 == 5 { c } else { mix(a, b, i as f64 / 34.0) })), None); } }
        "stufen" => { let n = 6; let d = f * 0.82 / n as f64; for i in 0..n { let g = h * (0.07 + 0.068 * i as f64); let x = cx - f * 0.41 + d * i as f64; s.rechteck(x + d * 0.1, h * 0.88 - g, d * 0.8, g, if i == n - 1 { c } else { mix(a, b, i as f64 / n as f64) }); } s.linie((cx - f * 0.41, h * 0.88), (cx + f * 0.41, h * 0.88), 0.7, a); }
        "ballon" => {
            s.himmel(0.0, h, bg, mix(bg, b, 0.35));
            for _ in 0..9 { let (x, y, g) = (s.zw(0.0, w), s.zw(h * 0.3, h * 0.98), f * s.zw(0.05, 0.11)); s.wolke(x, y, g, mix(bg, [0.0; 4], 0.75)); }
            for (dx, y, g, p, q) in [(-0.02, 0.5, 0.2, a, c), (0.31, 0.36, 0.085, b, a), (-0.33, 0.68, 0.1, c, b)] {
                let (x, y, g) = (cx + f * dx, h * y, f * g);
                let huelle = |k: f64| -> Vec<P> { vec![(x, y - g), (x + g * 0.72 * k, y - g * 0.72), (x + g * k, y), (x + g * 0.62 * k, y + g * 0.75), (x + g * 0.2 * k, y + g * 1.22), (x - g * 0.2 * k, y + g * 1.22), (x - g * 0.62 * k, y + g * 0.75), (x - g * k, y), (x - g * 0.72 * k, y - g * 0.72)] };
                for (k, r) in [(1.0, p), (0.66, q), (0.3, p)] { let v = huelle(k); s.weich(&v, true, None, Some(r)); }
                for d in [-1.0, 1.0] { s.linie((x + d * g * 0.19, y + g * 1.2), (x + d * g * 0.14, y + g * 1.62), 0.3, mix(a, [0.0, 0.0, 0.0, 100.0], 0.5)); }
                s.rechteck(x - g * 0.17, y + g * 1.6, g * 0.34, g * 0.27, mix(a, [30.0, 60.0, 90.0, 40.0], 0.7));
            }
        }
        _ => {}
    }
    s.s
}
