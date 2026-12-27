//! Drawing for the light design: every pixel of the UI is one of a few pure colours, or red, green and blue
//! light laid over each other. No grey, no soft edges.
use std::collections::HashMap;
use std::sync::LazyLock;

pub const W: i32 = 320;
pub const H: i32 = 170;
pub type Rgb = [u8; 3];
pub const BLACK: Rgb = [0, 0, 0];
pub const TEXT: Rgb = [255; 3];
/// Now, the value, or more. On. No sound.
pub const LIT: Rgb = [255, 255, 0];
pub const LAMP: Rgb = [0, 255, 0];
pub const HOT: Rgb = [255, 0, 0];
/// What the user picks from. Blue is lifted just so far that small letters can be read.
pub const ACCENTS: [(&str, Rgb); 6] = [("red", [255, 0, 0]), ("green", [0, 255, 0]), ("blue", [0x50, 0x6e, 0xff]), ("cyan", [0, 255, 255]), ("magenta", [255, 0, 255]), ("yellow", [255, 255, 0])];

static FONTS: &[u8] = include_bytes!("../assets/fonts.bin");
#[derive(Clone, Copy)]
struct Glyph { adv: i32, w: i32, h: i32, x: i32, y: i32, at: usize }
pub struct Font { /** Height of the capitals. */ pub cap: i32, mono: i32, map: HashMap<char, Glyph> }
/// Letters the others lack, 16 px high: how many, where their numbers and where their rows are.
struct More { n: usize, cps: usize, rows: usize }
fn u32_at(i: usize) -> u32 { u32::from_le_bytes(FONTS[i..i + 4].try_into().unwrap()) }
impl More {
    fn find(&self, c: char) -> Option<Glyph> {
        let (mut a, mut b) = (0, self.n);
        while a < b { let m = (a + b) / 2; if u32_at(self.cps + m * 4) & 0x7FFF_FFFF < c as u32 { a = m + 1; } else { b = m; } }
        if a == self.n { return None; }
        let v = u32_at(self.cps + a * 4);
        if v & 0x7FFF_FFFF != c as u32 { return None; }
        let w = if v >> 31 == 1 { 16 } else { 8 };
        Some(Glyph { adv: w + 1, w, h: 16, x: 0, y: 0, at: self.rows + u32_at(self.cps + self.n * 4 + a * 4) as usize })
    }
}
pub struct Fonts { /** Terminus 14 and 16, Jersey 10, 15, 20 and 25. */ pub t14: Font, pub t16: Font, pub j10: Font, pub j15: Font, pub j20: Font, pub j25: Font, more: More, plain: HashMap<char, &'static str>, pair: HashMap<(char, char), char> }
pub static F: LazyLock<Fonts> = LazyLock::new(Fonts::load);
impl Fonts {
    fn load() -> Fonts {
        let mut i = 0;
        let mut one = || {
            let (cap, mono, n) = (FONTS[i] as i32, FONTS[i + 1] as i32, u16::from_le_bytes([FONTS[i + 2], FONTS[i + 3]]));
            i += 4;
            let mut map = HashMap::with_capacity(n as usize);
            for _ in 0..n {
                let b = &FONTS[i..i + 9];
                let g = Glyph { adv: b[4] as i32, w: b[5] as i32, h: b[6] as i32, x: b[7] as i8 as i32, y: b[8] as i8 as i32, at: i + 9 };
                if let Some(c) = char::from_u32(u32_at(i)) { map.insert(c, g); }
                i += 9 + (g.w as usize).div_ceil(8) * g.h as usize;
            }
            Font { cap, mono, map }
        };
        let (t14, t16, j10, j15, j20, j25) = (one(), one(), one(), one(), one(), one());
        let n = u32_at(i) as usize;
        let more = More { n, cps: i + 4, rows: i + 4 + n * 8 };
        let (mut plain, mut pair) = (HashMap::new(), HashMap::new());
        for l in include_str!("../assets/plain.txt").lines() {
            let Some((a, b)) = l.split_once('\t') else { continue };
            let mut a = a.chars();
            match (a.next(), a.next()) { (Some(c), None) => { plain.insert(c, b); } (Some(c), Some(d)) => { pair.insert((c, d), b.chars().next().unwrap_or(c)); } _ => {} }
        }
        Fonts { t14, t16, j10, j15, j20, j25, more, plain, pair }
    }
    /// A title or a name as it is shown: plain letters, no signs that no font has, no video id, no Nightcore tag.
    pub fn clean(&self, t: &str) -> String {
        let mut s: Vec<char> = vec![];
        for c in t.chars() {
            let c = match c { '｜' => '|', '⧸' => '/', '＂' | '“' | '”' => '"', '’' => '\'', '「' => '[', '」' => ']', '→' => ' ', c => c };
            if let Some(l) = s.last_mut() && let Some(&o) = self.pair.get(&(*l, c)) { *l = o; continue; }
            if let Some(p) = self.plain.get(&c) { s.extend(p.chars()); } else { s.push(c); }
        }
        let s: String = s.into_iter().filter(|c| self.t14.map.contains_key(c) && self.j10.map.contains_key(c) || c.is_alphanumeric() && self.more.find(*c).is_some()).collect();
        let mut s = s.replace("(SPOTISAVER)", "").split_whitespace().collect::<Vec<_>>().join(" ");
        // " [dQw4w9WgXcQ]" at the end
        if s.ends_with(']') && let Some(i) = s.rfind('[') { let id = &s[i + 1..s.len() - 1]; if id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') { s = s[..i].trim_end().into(); } }
        if s.get(..10).is_some_and(|h| h.eq_ignore_ascii_case("[nightcore")) || s.get(..9).is_some_and(|h| h.eq_ignore_ascii_case("nightcore")) {
            let r = s.trim_start_matches('[')[9..].trim_start_matches(']').trim_start().trim_start_matches(['-', '|']).trim_start();
            if !r.is_empty() { s = r.into(); }
        }
        s
    }
}
impl Font {
    fn glyph(&self, c: char) -> Option<Glyph> { self.map.get(&c).copied().or_else(|| F.more.find(c).map(|g| Glyph { y: self.cap - 14, ..g })) }
    /// Up to the last pixel of the last letter.
    pub fn width(&self, s: &str) -> i32 {
        let (mut x, mut end) = (0, 0);
        for g in s.chars().filter_map(|c| self.glyph(c)) { end = if self.mono > 0 || g.h == 16 && g.adv == g.w + 1 { x + g.adv - 1 } else if g.w > 0 { x + g.x + g.w } else { end }; x += g.adv; }
        end
    }
    /// Cut with dots so that it fits.
    pub fn fit(&self, s: &str, w: i32) -> String {
        if self.width(s) <= w { return s.into(); }
        let mut c: Vec<char> = s.chars().collect();
        while c.pop().is_some() { let t: String = c.iter().collect(); let t = format!("{}...", t.trim_end_matches([' ', '(', '-', ','])); if self.width(&t) <= w { return t; } }
        "...".into()
    }
}

pub struct Canvas { pub px: Vec<Rgb>, /** 0, 1, 2: only this layer is written; 3: all of them. */ lay: usize }
impl Canvas {
    pub fn new() -> Canvas { Canvas { px: vec![BLACK; (W * H) as usize], lay: 3 } }
    pub fn dot(&mut self, x: i32, y: i32, c: Rgb) {
        if (0..W).contains(&x) && (0..H).contains(&y) { let p = &mut self.px[(y * W + x) as usize]; if self.lay == 3 { *p = c; } else { p[self.lay] = 255; } }
    }
    /// The same thing three times as light: `draw(canvas, layer)`, red first. Together they are white.
    pub fn light(&mut self, mut draw: impl FnMut(&mut Canvas, i32)) { for k in 0..3 { self.lay = k; draw(self, k as i32); } self.lay = 3; }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgb) { for j in y.max(0)..(y + h).min(H) { for i in x.max(0)..(x + w).min(W) { self.dot(i, j, c); } } }
    /// Every pixel of a box whose middle is inside the shape.
    fn shape(&mut self, b: [f32; 4], c: Rgb, inside: impl Fn(f32, f32) -> bool) {
        for j in (b[1].floor() as i32).max(0)..=(b[3].ceil() as i32).min(H - 1) { for i in (b[0].floor() as i32).max(0)..=(b[2].ceil() as i32).min(W - 1) {
            if inside(i as f32 + 0.5, j as f32 + 0.5) { self.dot(i, j, c); }
        } }
    }
    pub fn rr(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgb) { self.shape([x, y, x + w, y + h], c, |i, j| in_rr(i, j, x, y, w, h, r)); }
    /// A round frame, `t` thick.
    pub fn frame(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, t: f32, c: Rgb) { self.shape([x, y, x + w, y + h], c, |i, j| in_rr(i, j, x, y, w, h, r) && !in_rr(i, j, x + t, y + t, w - 2.0 * t, h - 2.0 * t, r - 1.0)); }
    pub fn disc(&mut self, x: f32, y: f32, r: f32, c: Rgb) { self.shape([x - r, y - r, x + r, y + r], c, |i, j| (i - x).powi(2) + (j - y).powi(2) <= r * r); }
    /// Part of a ring: `r` outside, `t` thick inwards, from angle `a` to `b`, 0 up, clockwise; nothing from row `end` on.
    pub fn arc(&mut self, x: f32, y: f32, r: f32, t: f32, a: f32, b: f32, end: i32, c: Rgb) {
        let (o, n) = (r * r, (r - t).max(0.0).powi(2));
        for j in ((y - r) as i32).max(0)..((y + r) as i32 + 1).min(end) {
            let dy = j as f32 + 0.5 - y;
            let (far, near) = ((o - dy * dy).max(0.0).sqrt(), (n - dy * dy).max(0.0).sqrt());
            for s in [-1.0, 1.0] {
                let (p, q) = (x + s * near, x + s * far);
                for i in (p.min(q).floor() as i32).max(0)..=(p.max(q).ceil() as i32).min(W - 1) {
                    let dx = i as f32 + 0.5 - x; let d = dx * dx + dy * dy;
                    if d > o || d < n || dx * s < 0.0 { continue; }
                    let g = dx.atan2(-dy).to_degrees().rem_euclid(360.0);
                    if g >= a && g <= b { self.dot(i, j, c); }
                }
            }
        }
    }
    pub fn poly(&mut self, p: &[(f32, f32)], c: Rgb) {
        let (mut b, mut hits) = ([f32::MAX, f32::MAX, f32::MIN, f32::MIN], Vec::with_capacity(4));
        for q in p { b = [b[0].min(q.0), b[1].min(q.1), b[2].max(q.0), b[3].max(q.1)]; }
        for j in (b[1].floor() as i32).max(0)..=(b[3].ceil() as i32).min(H - 1) {
            let y = j as f32 + 0.5; hits.clear();
            for n in 0..p.len() { let (q, r) = (p[n], p[(n + 1) % p.len()]); if (q.1 > y) != (r.1 > y) { hits.push((r.0 - q.0) * (y - q.1) / (r.1 - q.1) + q.0); } }
            hits.sort_by(f32::total_cmp);
            for h in hits.chunks_exact(2) { for i in (h[0] - 0.5).ceil() as i32..(h[1] - 0.5).ceil() as i32 { self.dot(i, j, c); } }
        }
    }
    /// A filled arrow, `h` high; to the right, or to the left.
    pub fn tri(&mut self, x: i32, y: i32, h: i32, c: Rgb, right: bool) {
        let (x, y, h) = (x as f32, y as f32, h as f32); let w = h * 0.85;
        self.poly(&if right { [(x, y), (x + w, y + h / 2.0), (x, y + h)] } else { [(x + w, y), (x, y + h / 2.0), (x + w, y + h)] }, c);
    }
    pub fn pause(&mut self, x: i32, y: i32, h: i32) { self.rect(x, y, 3, h, LIT); self.rect(x + 6, y, 3, h, LIT); }
    /// y: the top of the capitals. Gives back where it ends.
    pub fn text(&mut self, f: &Font, s: &str, x: i32, y: i32, c: Rgb) -> i32 {
        let mut p = x;
        for g in s.chars().filter_map(|c| f.glyph(c)) {
            let bw = (g.w as usize).div_ceil(8);
            for j in 0..g.h { for i in 0..g.w { if FONTS[g.at + j as usize * bw + i as usize / 8] >> (7 - i % 8) & 1 == 1 { self.dot(p + g.x + i, y + g.y + j, c); } } }
            p += g.adv;
        }
        x + f.width(s)
    }
    pub fn right(&mut self, f: &Font, s: &str, x: i32, y: i32, c: Rgb) { self.text(f, s, x - f.width(s), y, c); }
    pub fn mid(&mut self, f: &Font, s: &str, x: f32, y: i32, c: Rgb) { self.text(f, s, (x - f.width(s) as f32 / 2.0).round_ties_even() as i32, y, c); }
    /// The Optic eye, `w` wide.
    pub fn eye(&mut self, x: f32, y: f32, w: f32, c: Rgb) {
        const P: [&[(f32, f32)]; 4] = [
            &[(7.5, 57.5), (35., 30.), (85., 30.), (112.5, 57.5), (102.5, 57.5), (82.5, 37.5), (37.5, 37.5), (17.5, 57.5)],
            &[(17.5, 62.5), (37.5, 82.5), (82.5, 82.5), (102.5, 62.5), (112.5, 62.5), (85., 90.), (35., 90.), (7.5, 62.5)],
            &[(40., 57.5), (60., 37.5), (80., 57.5), (67.5, 57.5), (60., 50.), (52.5, 57.5)],
            &[(52.5, 62.5), (60., 70.), (67.5, 62.5), (80., 62.5), (60., 82.5), (40., 62.5)],
        ];
        for p in P { let q: Vec<_> = p.iter().map(|q| (x + (q.0 - 7.5) * w / 105.0, y + (q.1 - 30.0) * w / 105.0)).collect(); self.poly(&q, c); }
    }
    /// A QR code on a white card `w` wide: github.com/sl01220 with the eye in its middle, or the address for donations.
    pub fn qr(&mut self, x: i32, y: i32, w: i32, coin: bool) {
        static G: &[u8] = include_bytes!("../assets/credits.bin"); static C: &[u8] = include_bytes!("../assets/bitcoin.bin");
        let b = if coin { C } else { G };
        let s = b[0] as i32; let (m, cut) = ((w - s * 3) / 2, if s <= 33 { 9 } else { 11 }); let hole = (s - cut) / 2..(s + cut) / 2;
        self.rr(x as f32, y as f32, w as f32, w as f32, 5.0, [255; 3]);
        for j in 0..s { for i in 0..s { if b[1 + (j * 5 + i / 8) as usize] >> (7 - i % 8) & 1 == 1 && !(hole.contains(&i) && hole.contains(&j)) { self.rect(x + m + i * 3, y + m + j * 3, 3, 3, BLACK); } } }
        if coin { let (a, t) = (x + w / 2, y + w / 2); self.disc(a as f32 + 0.5, t as f32 + 0.5, 13.0, [247, 147, 26]); let f = &F.j20; self.text(f, "B", a - f.width("B") / 2 + 1, t - f.cap / 2, [255; 3]); for i in [-2, 2] { self.rect(a + i, t - f.cap / 2 - 2, 2, 2, [255; 3]); self.rect(a + i, t - f.cap / 2 + f.cap, 2, 2, [255; 3]); } return; }
        self.eye(x as f32 + w as f32 / 2.0 - 12.5, y as f32 + w as f32 / 2.0 - 7.0, 25.0, BLACK);
    }
    /// Another picture's light on top of this one.
    pub fn over(&mut self, o: &Canvas) { for (p, q) in self.px.iter_mut().zip(&o.px) { for i in 0..3 { p[i] = p[i].max(q[i]); } } }
}
fn in_rr(i: f32, j: f32, x: f32, y: f32, w: f32, h: f32, r: f32) -> bool {
    if i < x || j < y || i > x + w || j > y + h { return false; }
    let (dx, dy) = ((x + r - i).max(i - (x + w - r)).max(0.0), (y + r - j).max(j - (y + h - r)).max(0.0));
    dx * dx + dy * dy <= r * r
}
pub fn to565(c: Rgb) -> u16 { (c[0] as u16 >> 3) << 11 | (c[1] as u16 >> 2) << 5 | c[2] as u16 >> 3 }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn titles_are_cleaned() {
        for (a, b) in [("NO RADAR [dQw4w9WgXcQ]", "NO RADAR"), ("Nightcore - Angel", "Angel"), ("[Nightcore] | Angel", "Angel"), ("Nightcore", "Nightcore"), ("𝐏𝐇𝐎𝐍𝐊  ＂x＂ 🔥", "PHONK \"x\""), ("Cafe\u{301}", "Café"), ("夜に駆ける", "夜に駆ける"), ("[abc]", "[abc]"), ("é", "é"), ("", "")] { assert_eq!(F.clean(a), b); }
    }
    #[test]
    fn cut_text_fits() {
        for f in [&F.t14, &F.t16, &F.j10, &F.j15] { for w in [30, 100, 200] { let t = f.fit("KEYGEN FUNK (Slowed + Reverb) 夜に駆ける and more of it", w); assert!(f.width(&t) <= w && t.ends_with("..."), "{t}"); } }
        assert_eq!(F.t14.width("abc"), 23);
    }
}
