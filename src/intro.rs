//! The very first start of SIN ZERO: put on headphones, then what the app can do, then the logo, which goes on as the
//! usual start. Drawn live from the app's own looks, pages and letters, with music made here.
//!
//!     let mut intro = Intro::new(accent); let zero = now;
//!     loop {
//!         let t = seconds since zero;
//!         // a key: move zero so that t is intro.next(t). Esc: intro.skip(t)
//!         if intro.over(t) { break; }
//!         spec.update(&tap, AHEAD, dt); intro.draw(t, &spec, dt, &mut cv); show cv
//!     }
//!     let (start, at) = intro.done(t); // the usual start goes on here, its clock is at "at" now
//!
//! Sound runs in its own thread: Sound::fill(time that is heard next) gives one block after the other. It follows the
//! time it is given, so a skip needs nothing else. What it made goes into the tap, as with songs: the looks move to it.
//! The picture never waits for the sound.
use crate::dsp::B;
use crate::find::{Entry, Find};
use crate::fx::{Before, Id, Sets};
use crate::gfx::{self, Canvas, F, H, TEXT, W};
use crate::looks::{self, Looks};
use crate::mind::{Mix, Pulse, SOUNDS, Weather};
use crate::moves::Move;
use crate::spectrum::Spectrum;
use crate::start::*;
use crate::ui;
use std::f32::consts::{PI, TAU};

/// When each scene begins: headphones, the three looks, 3D, ENDLESS, EQ, songs, the logo. The music has a beat every half second.
pub const SCENES: [f32; 7] = [0.0, 4.0, 10.0, 16.0, 21.0, 23.0, 25.6];
/// The last picture falls into a line in this time; the line is the one that opens the usual start.
const FALL: f32 = 0.25;
const LINE: f32 = 0.13;
/// The clock of the usual start is slow while the name stands.
const STAY: (f32, f32) = (1.0, 1.1);
/// The blow of the logo, on the beat. The end of the pictures.
const BLOW: f32 = SCENES[6] + FALL + HIT - LINE;
pub const END: f32 = SCENES[6] + FALL + STAY.0 - LINE + STAY.1;
const WORDS: [&str; 6] = ["RECOMMENDED", "MOVES TO THE BEAT", "SOUND ALL AROUND", "MUSIC WITHOUT END", "SHAPE THE SOUND", "FIND ANY SONG"];
/// Where the words stand, and the row above which the pictures stay: their middle is MID.
const FOOT: i32 = 147;
const FLOOR: i32 = 144;
const MID: f32 = 73.0;
/// The headphones: the middle of the band, its size, and where its ends are.
const BAND: P = (160.0, 72.0);
const BOW: f32 = 56.0;
const EARS: f32 = 1.74;
/// Around the head, in steps of its picture. The rings of sound: how fast they spread, and how long.
const SPREAD: f32 = 92.0;
const WAVE: f32 = 0.95;
const ORBIT: f32 = 64.0;
/// The words typed into the search, and when: seconds of the scene.
const TYPED: &str = "rain";
const TYPE: (f32, f32) = (1.55, 0.14);
const TURNS: [f32; 3] = [0.25, 0.5, 0.75];
const PAGE: f32 = 1.15;

/// Where the source of the 3D scene is, for the picture and the sound: metres to the right of the head, ahead of it, above it.
/// Slowly once around; then from behind close past the right ear and far away; back over the head.
pub fn place(u: f32) -> [f32; 3] {
    const ROUND: f32 = 3.1; if u < ROUND { let a = TAU * run_up(u - 0.4, ROUND - 0.4, 0.45); return [a.sin(), a.cos(), 0.0]; }
    const WAY: [(f32, [f32; 3]); 11] = [(2.8, [-0.69, 0.72, 0.0]), (ROUND, [0.0, 1.0, 0.0]), (3.4, [0.85, 0.6, 0.0]), (3.7, [0.7, -0.55, 0.0]), (4.0, [0.22, -0.03, 0.0]), (4.2, [0.4, 0.8, 0.0]), (4.7, [0.9, 6.0, 0.0]), (5.1, [0.25, 1.9, 0.38]), (5.35, [0.0, 0.0, 0.42]), (5.65, [0.0, -1.0, 0.0]), (6.6, [0.0, -1.0, 0.0])];
    let i = WAY.iter().rposition(|w| w.0 <= u).unwrap_or(0).clamp(1, WAY.len() - 2); let (a, b) = (WAY[i], WAY[i + 1]); let long = b.0 - a.0; let x = span(u, a.0, b.0);
    let z = WAY.get(i + 2);
    std::array::from_fn(|c| {
        // the speed at both ends: as from the point before to the point after
        let v0 = (b.1[c] - WAY[i - 1].1[c]) / (b.0 - WAY[i - 1].0); let v1 = z.map_or(0.0, |z| if i + 2 == WAY.len() - 1 && b.1 == z.1 { 0.0 } else { (z.1[c] - a.1[c]) / (z.0 - a.0) }); let (x2, x3) = (x * x, x * x * x);
        a.1[c] * (2.0 * x3 - 3.0 * x2 + 1.0) + v0 * long * (x3 - 2.0 * x2 + x) + b.1[c] * (3.0 * x2 - 2.0 * x3) + v1 * long * (x3 - x2)
    })
}
/// From 0 to 1 in this time, at an even speed after a soft beginning.
fn run_up(t: f32, long: f32, ease: f32) -> f32 { let t = t.clamp(0.0, long); (if t < ease { t * t / (2.0 * ease) } else { t - ease / 2.0 }) / (long - ease / 2.0) }
/// How far from the head, 1: at the ear, 0: a metre or more.
fn close(p: [f32; 3]) -> f32 { span((p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt(), 1.0, 0.25) }
/// The source sounds from here on, every quarter of a second.
const HIT0: f32 = 0.5;
/// Metres to steps of the picture: what is near is spread out, so it stays beside the head.
fn flat(p: [f32; 3]) -> [f32; 3] { let r = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt().max(1e-3); let k = ORBIT / r * if r < 1.0 { r.powf(0.35) } else { 1.0 + 0.3 * (r - 1.0) + 0.03 * (r - 1.0).powi(2) }; p.map(|v| v * k) }
/// From behind and above the listener: the place on the screen, and how big things are there.
fn view(p: [f32; 3]) -> (P, f32) {
    const TILT: (f32, f32) = (0.47, 0.8827); const EYE: f32 = 215.0;
    let k = EYE / (EYE + p[1] * TILT.1 - p[2] * TILT.0).max(60.0); ((160.0 + p[0] * k, SKULL - (p[1] * TILT.0 + p[2] * TILT.1) * k), k)
}
/// The middle of the head in that picture.
const SKULL: f32 = 64.0;
/// The way around the head as a ring that lies flat: a point of it, a quarter: to the right.
fn track(a: f32) -> (P, f32) { let (s, c) = (TAU * a).sin_cos(); view([ORBIT * s, ORBIT * c, 0.0]) }
/// The EQ in its scene: a hill runs through the bands, then they settle to the preset Bass.
fn bands(u: f32) -> [i32; 10] {
    const BASS: [f32; 10] = [6.0, 6.0, 4.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    std::array::from_fn(|i| { let x = i as f32 - crest(u); (11.0 * (-x * x / 3.4).exp() * (1.0 - span(u, 1.2, 1.4)) + BASS[i] * soft(span(u, 1.15, 1.5))).round() as i32 })
}
fn crest(u: f32) -> f32 { 13.0 * span(u, 0.15, 1.35) - 2.0 }
fn lerp(t: f32, k: &[(f32, f32)]) -> f32 { let i = k.iter().rposition(|p| p.0 <= t).unwrap_or(0); if i + 1 == k.len() { k[i].1 } else { mix(k[i].1, k[i + 1].1, span(t, k[i].0, k[i + 1].0)) } }

pub struct Intro { pen: Start, logo: Start, looks: Looks, slide: Move, fall: Option<Fall>, top: Canvas, find: Find, typed: usize, shelves: Vec<(String, usize)>, rows: Vec<(String, String)>, tops: Vec<&'static str>, set: Sets, none: Mix, ink: ui::Ink, at: (usize, bool), cut: bool, left: bool, listener: Option<Listener> }
impl Intro {
    pub fn new(accent: gfx::Rgb) -> Intro {
        // made up, so nothing of anyone's music is shown
        let songs = [("Night Train", "3:12", "Lo-fi"), ("Rain on Glass", "2:48", "Lo-fi"), ("Low Tide", "4:05", "Piano"), ("Neon Rain", "3:33", "Synthwave"), ("City Lights", "2:57", "Synthwave"), ("After the Rain", "3:41", "Piano"), ("Paper Moon", "3:08", "Jazz"), ("Rainy Sunday", "2:39", "Jazz")];
        let mut find = Find::default(); find.on = true; find.fill(songs.iter().map(|s| Entry::new(s.0, "", s.2)).collect(), 0);
        Intro { pen: Start::new(), logo: Start::new(), looks: Looks::new(), slide: Move::default(), fall: None, top: Canvas::new(), find, typed: 0,
            shelves: [("All songs", 248), ("Lo-fi", 96), ("Synthwave", 61), ("Piano", 54), ("Jazz", 37)].map(|s| (s.0.into(), s.1)).into(),
            rows: songs.iter().map(|s| (s.0.into(), s.1.into())).collect(), tops: songs.iter().map(|s| s.2).collect(), set: Sets::default(), none: Mix::default(), ink: ui::Ink { accent, part: 0.0, way: 0 }, at: (0, false), cut: false, left: false, listener: None }
    }
    pub fn scene(t: f32) -> usize { SCENES.iter().rposition(|s| *s <= t).unwrap_or(0) }
    /// A key: the time to go on from, the next scene. In the last one the player comes.
    pub fn next(&mut self, t: f32) -> f32 { let i = Intro::scene(t); if i + 1 == SCENES.len() { self.left = true; t } else { self.cut = true; SCENES[i + 1] } }
    /// Esc: straight to the logo; there it is like any key.
    pub fn skip(&mut self, t: f32) -> f32 { if Intro::scene(t) + 1 == SCENES.len() { self.left = true; t } else { SCENES[SCENES.len() - 1] } }
    pub fn over(&self, t: f32) -> bool { self.left || t >= END }
    /// The usual start, and where its clock is.
    pub fn done(self, t: f32) -> (Start, f32) { (self.logo, if self.left { INTRO + 0.001 } else { Intro::clock(t).clamp(LINE, INTRO) }) }
    fn clock(t: f32) -> f32 { let s = t - SCENES[6] - FALL + LINE; if s < STAY.0 { s } else { STAY.0 + (s - STAY.0) * (INTRO - STAY.0) / STAY.1 } }

    /// One picture, all of it.
    pub fn draw(&mut self, t: f32, m: &Spectrum, dt: f32, c: &mut Canvas) {
        let t = if t.is_finite() { t.clamp(0.0, END) } else { 0.0 }; let i = Intro::scene(t); let u = t - SCENES[i];
        // the folders and the search are one scene with two pages
        let now = (i, i == 5 && u >= PAGE);
        if now != self.at {
            // its words stay behind when it is pushed away
            if i > 0 && i < 6 { c.rect(0, FLOOR + 1, W, H, [0; 3]); }
            if i == 6 { self.fall = Some(Fall::new(c.px.clone())); } else if self.cut || i == 4 || i == 5 { self.slide.start(&c.px, if i == 4 { (0, 1) } else { (1, 0) }, 0); }
            if i == 1 { self.looks = Looks::new(); }
            (self.at, self.cut) = (now, false);
        }
        match i { 0 => self.phones(u, c), 1 => self.forms(u, m, dt, c), 2 => self.around(u, c), 3 => self.endless(u, m, c), 4 => self.eq(u, c), 5 => self.songs(u, m, dt, c), _ => return self.name(u, t, c) }
        if self.slide.on() { self.slide.draw(&mut c.px, dt); crossed(c, 0..H); }
        let end = if i == 0 { 3.76 } else { SCENES[i + 1] - SCENES[i] }; words(c, WORDS[i], FOOT, u - if i == 0 { 0.9 } else { 0.05 }, end - u);
        if i == 0 { words(c, "HEADPHONES", FOOT - 23, u - 0.75, end - u); }
    }
    /// Takes what the pen drew.
    fn lay(&self, c: &mut Canvas) { self.pen.finish(&mut c.px, false, |_, _| true); }

    /// The ring opens at the bottom and becomes the band, the ears snap on, and sound comes in from the left, from the right, from both.
    fn phones(&mut self, u: f32, c: &mut Canvas) {
        c.px.fill([0; 3]); self.pen.px.fill([0; 3]);
        for k in 0..3 {
            let t = u - LAG * k as f32; let p = &mut self.pen; if t <= 0.1 { continue; }
            // at the end it closes to the ring of the player
            let e = soft(span(t, 3.66, 3.93)); let on = 1.0 - e;
            let bend = mix(PI, EARS, soft(span(t, 0.55, 0.92)) * on); let r = mix(BOW, 47.0, e) * back(span(t, 0.1, 0.42), 1.8); let at = mix2(BAND, HOME, e);
            let thump = 3.0 * kick(t - 1.0, 9.0) * ((t - 1.0).max(0.0) * 30.0).cos();
            if r > 1.0 { let bow: [P; 72] = std::array::from_fn(|i| { let a = bend * (i as f32 / 71.0 * 2.0 - 1.0); (at.0 + r * a.sin(), at.1 - r * a.cos()) }); p.stroke(&bow, 3.0); p.pour(k); }
            let come = span(t, 0.84, 1.0).powi(2); if come == 0.0 { continue; }
            for s in [-1.0f32, 1.0] {
                let beat = if s < 0.0 { hits(t, &[1.5, 2.5, 3.0, 3.5]) } else { hits(t, &[2.0, 2.5, 3.25, 3.5]) };
                let (x, y) = (at.0 + s * (BOW * EARS.sin() + 4.0 + 70.0 * (1.0 - come) + thump + 2.5 * beat), at.1 - BOW * EARS.cos() + 2.0);
                p.pill((x, y), (9.0 * on, 23.0 * on), 7.0 * on); p.pour(k);
                p.pill((x - s * (15.0 + beat), y), (4.5 * on, 18.0 * on), 4.0 * on); p.pour(k);
            }
            // each side alone, then one wave from ear to ear
            let y = BAND.1 - BOW * EARS.cos() + 2.0; let wide = 37.0; let still = 1.0 - span(t, 3.5, 3.68);
            let alone = 1.0 - span(t, 2.42, 2.5);
            for (s, from) in [(-1.0, 1.5), (1.0, 2.0)] {
                let h = wide / 2.0 * out(span(t, from, from + 0.3)); let live = alone * (0.45 + 0.75 * kick(t - from, 2.4));
                if h > 1.0 && alone > 0.0 { p.wave(k, &Wave { at: (160.0 + s * (wide - h), y), angle: 0.0, half: h, swing: 0.8 * live, thick: 1.4, run: s * 9.0 * t }); p.pour(k); }
            }
            let up = span(t, 2.46, 2.56) * still; if up > 0.0 { p.wave(k, &Wave { at: (160.0, y), angle: 0.0, half: wide * still.sqrt(), swing: up * (0.6 + 0.65 * hits(t, &[2.5, 3.0, 3.25, 3.5])), thick: 1.5, run: 7.0 * t }); p.pour(k); }
        }
        self.lay(c);
    }

    /// Ring, 3D ring and lines with the real spectrum. On the way they are flat, as when the user changes them.
    fn forms(&mut self, u: f32, m: &Spectrum, dt: f32, c: &mut Canvas) {
        use looks::Look as L;
        let way = |from: f32, long: f32| (u >= from && u < from + long).then(|| (u - from) / long);
        // which look, how far it is from the ring, or none: it stands
        let (l, mid) = if let Some(k) = way(1.8, 0.2) { (L::Disc, Some(k)) } else if let Some(k) = way(3.74, 0.26) { if k < 0.5 { (L::Disc, Some(1.0 - 2.0 * k)) } else { (L::Lines, Some(2.0 * k - 1.0)) } }
            else if let Some(k) = way(5.8, 0.21) { (L::Lines, Some(1.0 - k)) } else { (if u < 1.8 { L::Ring } else if u < 3.74 { L::Disc } else { L::Lines }, None) };
        let from = if u < 1.8 { 0.0 } else if u < 3.74 { 2.0 } else { 4.0 }; let to = if u < 1.8 { 1.8 } else if u < 3.74 { 3.74 } else { 5.8 };
        let up = if mid.is_some() { 0.0 } else { soft(span(u, from, from + 0.13)) * (1.0 - soft(span(u, to - 0.07, to))) };
        if let Some(k) = mid {
            self.looks.update(&low(m, 0.0), 2.0 * dt);
            self.morph(l, k, &mut c.px);
        } else if up < 1.0 { let m = low(m, up); self.looks.update(&m, dt); self.looks.draw(&mut c.px, l, &m); } else { self.looks.update(m, dt); self.looks.draw(&mut c.px, l, m); }
    }
    /// Between the ring, 0, and a look, 1.
    fn morph(&mut self, l: looks::Look, k: f32, px: &mut [Rgb]) {
        px.fill([0; 3]); let look = match l { looks::Look::Ring => Look::Ring, looks::Look::Disc => Look::Disc, looks::Look::Lines => Look::Lines, looks::Look::Cover => Look::Ring };
        self.pen.draw(1.69 + 0.288 * k, &Load { ready_at: Some(1.57), progress: None, look }, px);
    }

    /// The ring lies down around a head, seen from behind and above, so left is left. A source of sound moves around it, with rings
    /// that spread from where it was. The ears hear it from there, too.
    fn around(&mut self, u: f32, c: &mut Canvas) {
        let who = self.listener.take().unwrap_or_else(|| Listener::new(&mut self.pen));
        c.px.fill([0; 3]); self.pen.px.fill([0; 3]);
        for k in 0..3 {
            let t = u - LAG * k as f32; let p = &mut self.pen; let e = back(span(t, 0.0, 0.34), 1.2);
            let on = back(span(t, 0.12, 0.4), 1.8) * (1.0 - span(t, 5.72, 5.95)); let going = t > 0.35 && t < 5.72;
            // the ring opens in front when the source leaves it, and closes again for the next scene
            let open = |t: f32| 0.5 * (1.0 - soft(span(t, 3.1, 3.5)) + soft(span(t, 5.4, 5.75))).clamp(0.0, 1.0); let half = open(t);
            // it cuts into the listener only where all three colours are
            let all = open(u).min(open(u - 2.0 * LAG)); let wall = mix(3.0, 0.7, span(t, 0.0, 0.3));
            let ring = |p: &mut Start, near: bool| if half > 0.01 {
                let w: Vec<(P, f32)> = (0..=96).map(|i| { let a = 0.5 + half * (i as f32 / 48.0 - 1.0); let (at, s) = track(a); let (x, y) = (TAU * a).sin_cos(); (mix2((HOME.0 + 47.0 * x, HOME.1 - 47.0 * y), at, e), (wall * mix(1.0, s, e)).max(0.58), a) }).filter(|w| if near { (0.239..=0.761).contains(&w.2) } else { !(0.251..=0.749).contains(&w.2) }).map(|w| (w.0, w.1)).collect();
                if near { let m = w.len(); let c: Vec<_> = w.iter().enumerate().filter(|(i, _)| all >= 0.5 || (*i as f32 - (m - 1) as f32 / 2.0).abs() * half / 48.0 <= all).map(|(_, w)| (w.0, w.1 + 1.0)).collect(); if all > 0.01 { p.tape(&c); p.wipe(k); } p.tape(&w); p.pour(k); } else { let m = w.len() / 2; p.tape(&w[..m]); p.pour(k); p.tape(&w[m..]); p.pour(k); }
            };
            // the rings of sound: each stays around the place it came from, and gets thinner until it is gone
            let over = |p: &mut Start, run: &[(P, f32)]| { let c: Vec<_> = run.iter().map(|w| (w.0, w.1 + span(w.1, 0.0, 0.5))).collect(); p.tape(&c); p.wipe(k); p.tape(run); p.pour(k); };
            let mut rings: Vec<(bool, [([f32; 3], P, f32); 65])> = Vec::with_capacity(12);
            if t < 5.9 { for (n, from) in who.rings.iter().enumerate() {
                let born = HIT0 + 0.25 * n as f32; let age = (t - born) / WAVE; let age = age + (0.006 + 0.034 * age) * (k as f32 - 1.0); if !(0.0..1.0).contains(&age) { continue; }
                let r = 5.0 + SPREAD * WAVE * age; let thick = 1.15 * (1.0 - age).powf(0.7) * (1.0 - span(t, 5.6, 5.9)); let least = mix(0.55, 0.3, span(age, 0.2, 0.8)) * (1.0 - span(t, 5.7, 5.9));
                rings.push((from[2] < 20.0, std::array::from_fn(|i| {
                    let (s, q) = who.round[i]; let w = [from[0] + r * s, from[1] + r * q, from[2]]; let (at, big) = view(w);
                    // it ends before the edges and the words
                    let room = span(at.0.min(W as f32 - at.0), 4.0, 26.0).min(span(at.1, 2.0, 12.0)).min(span(at.1, 140.0, 100.0)); (w, at, (thick * big.min(1.3)).max(least) * room)
                })));
            } }
            let waves = |p: &mut Start, near: bool| for (low, ring) in &rings {
                let mut run: Vec<(P, f32)> = Vec::with_capacity(66);
                for (w, at, h) in ring {
                    let inside = near && *low && ((w[0] / 20.0).powi(2) + (w[1] / 22.0).powi(2) < 1.0 || w[0].abs() < 30.0 && w[1].abs() < 9.0);
                    if *h > 0.06 && !inside && if near { w[1] < 5.0 } else { w[1] > -5.0 } { run.push((*at, *h)); } else if !run.is_empty() { over(p, &run); run.clear(); }
                }
                over(p, &run);
            };
            // the source with its tail; its colours part when it is close
            let lag = |t: f32| t - k as f32 * 0.03 * close(place(t)); let now = lag(t); let spot = place(now); let front = |p: [f32; 3]| p[1] < 0.0 && p[2] < 0.2;
            let grow = on.min(1.0) * (1.0 + 0.22 * beat8(t) * going as u8 as f32); let ball = |q: [f32; 3]| { let (at, s) = view(flat(q)); (at, 6.4 * s / (1.0 + 0.16 * ((q[0] * q[0] + q[1] * q[1] + q[2] * q[2]).sqrt() - 1.0).max(0.0)) * (1.0 + 0.55 * close(q)) * grow) };
            let source = |p: &mut Start, near: bool| {
                let mut run: Vec<(P, f32)> = vec![]; if going { for i in 0..=14 { let q = place((now - 0.3 * (1.0 - i as f32 / 14.0)).max(0.4)); let (at, r) = ball(q); if front(q) == near { run.push((at, 0.7 * r * (i as f32 / 14.0).powi(2))); } else if !run.is_empty() { p.tape(&run); p.pour(k); run.clear(); } } p.tape(&run); p.pour(k); }
                if front(spot) == near && on > 0.02 { let (at, r) = ball(spot); if near || spot[2] > 0.2 || close(spot) > 0.4 { p.hole(k, at, (r + 2.0, r + 2.0)); } p.hoop(&Hoop { at, size: r / 50.0, wild: 0.0, wall: 49.9, turn: 0.0 }, k); p.pour(k); }
            };
            ring(p, false); waves(p, false); if spot[2] <= 0.2 { source(p, false); }
            if on > 0.02 {
                let s = flat(place(u)); let l = (s[0].powi(2) + s[1].powi(2) + s[2].powi(2)).sqrt().max(1.0); let power = if u > 0.4 { (0.55 + 0.45 * close(place(u))) * (0.75 + 0.45 * beat8(u)) * soft(span(u, 0.4, 0.75)) * (1.0 - soft(span(u, 5.4, 5.7))) } else { 0.0 };
                p.person(k, on, [s[0] / l, s[1] / l, s[2] / l], power, [-1.0, 1.0].map(|s| who.heard(u, t, s)), &who);
            }
            if spot[2] > 0.2 { source(p, false); }
            ring(p, true); waves(p, true); source(p, true);
        }
        self.listener = Some(who); self.lay(c);
    }

    /// The way around the head becomes the sign of ENDLESS. A light runs along it without end, in the manner of each program.
    fn endless(&mut self, u: f32, m: &Spectrum, c: &mut Canvas) {
        const NAMES: [&str; 5] = ["FOCUS", "LO-FI", "CALM", "SLEEP", "NATURE"];
        c.px.fill([0; 3]); self.pen.px.fill([0; 3]); let n = (u as usize).min(4); let v = u - n as f32;
        // rounds until each second, and how long the light is
        const WAY: [f32; 6] = [0.0, 1.0, 1.75, 2.15, 2.4, 2.85]; const LONG: [f32; 6] = [0.07, 0.1, 0.16, 0.24, 0.13, 0.13];
        for k in 0..3 {
            let t = u - LAG * k as f32; let p = &mut self.pen; let e = back(span(t, 0.0, 0.36), 1.1);
            let run = { let i = (t.max(0.0) as usize).min(4); let x = (t.max(0.0) - i as f32).min(1.0); let y = 1.0 - x; const V: [f32; 6] = [1.0, 0.875, 0.575, 0.325, 0.35, 0.45]; WAY[i] * y * y * (1.0 + 2.0 * x) + WAY[i + 1] * x * x * (3.0 - 2.0 * x) + V[i] * x * y * y - V[i + 1] * x * x * y }; let long = mix(LONG[n], LONG[(n + 1).min(5)], v * v);
            let tall = 27.0 + 5.0 * m.bass; const N: usize = 112;
            let way: [(P, f32); N + 1] = std::array::from_fn(|i| {
                let s = i as f32 / N as f32; let a = s * TAU; let d = (s - run).rem_euclid(1.0); let d = d.min(1.0 - d);
                (mix2(track(0.25 + s).0, (160.0 + 78.0 * a.cos(), 52.0 + tall * (2.0 * a).sin()), e), mix(0.8, 1.2 + 4.6 * (-(d / long).powi(2)).exp(), span(t, 0.1, 0.4)))
            });
            p.ribbon(&way); p.pour(k);
            if n == 4 { for i in 0..34 {
                // rain
                let s = (i as f32 * 0.618034).fract(); let x = 10.0 + 300.0 * ((i as f32 + 0.5) / 34.0); let y = -20.0 + 210.0 * ((s + (t - 4.0) * (1.25 + 0.4 * s)).fract()); let up = span(t, 4.0 + 0.3 * s, 4.0 + 0.3 * s + 0.01);
                if up > 0.0 && y > 0.0 && y < FLOOR as f32 - 12.0 { p.stroke(&[(x, y), (x, y + 9.0)], 0.6); }
            } p.pour(k); }
        }
        self.lay(c);
        // the name opens from a line and closes to one
        let q = &mut self.top; q.px.fill([0; 3]); let mid = 112i32; q.mid(&F.j25, NAMES[n], 160.0, mid - F.j25.cap / 2, TEXT);
        for k in 0..3 {
            let t = v - LAG * k as f32; let tall = out(span(t, 0.0, 0.15)) * (1.0 - if n < 4 { span(t, 0.87, 0.95).powi(2) } else { 0.0 }); if tall < 0.06 { continue; }
            for y in mid - 15..mid + 16 { let from = mid + ((y - mid) as f32 / tall).round() as i32; if (from - mid).abs() > 15 { continue; } for x in 40..W - 40 { if q.px[(from * W + x) as usize][k] > 0 { c.px[(y * W + x) as usize][k] = 255; } } }
        }
        crossed(c, mid - 15..mid + 16);
    }

    /// The page of the app. The sound goes through the same EQ.
    fn eq(&mut self, u: f32, c: &mut Canvas) {
        for (i, v) in bands(u).into_iter().enumerate() { self.set.put(Id::E31 as usize + i, v); }
        let on = |u: f32| crest(u).round().clamp(0.0, 9.0) as usize; let n = on(u);
        let mut since = 0.0; while since < ui::PART && on(u - since) == n { since += 0.01; }
        let settled = u > 1.35; let ink = ui::Ink { part: if settled { 1.0 - span(u, 1.35, 1.35 + ui::PART) } else { 1.0 - since / ui::PART }, way: if settled { 0 } else { 1 }, ..self.ink };
        ui::settings(c, ink, &self.set, &self.none, 1, if settled { Id::Preset as usize } else { Id::E31 as usize + n }, 0, 2, "");
        // its title makes room for the words
        lift(c, 26);
    }

    /// The folders on the wheel, then the search.
    fn songs(&mut self, u: f32, m: &Spectrum, dt: f32, c: &mut Canvas) {
        if u < PAGE {
            let (n, turn) = TURNS.iter().fold((0, 0.0), |a, s| if u >= *s { (a.0 + 1, 1.0 - out(span(u, *s, s + 0.2))) } else { a });
            let names = self.shelves.iter().map(|e| ui::Name { text: e.0.to_uppercase(), songs: Some((e.1, "song")), plays: false }).collect();
            ui::menu(c, self.ink, &ui::Menu { keys: &[("", ""), ("", ""), ("G", "find")], names, pick: n, turn, come: 1.0, folder: "", gone: None, time: (0, 0), power: None, run: 0 });
            c.rect(W - 90, 0, 90, 25, [0; 3]); c.rect(90, 151, W, H, [0; 3]); lift(c, 10);
            self.looks.update(m, dt); self.looks.ring_at(&mut c.px, (ui::HUB.0.0, ui::HUB.0.1 - 10.0), ui::HUB.1); c.rect(0, FLOOR, W, H - FLOOR, [0; 3]); return;
        }
        let want = if u < TYPE.0 { 0 } else { (((u - TYPE.0) / TYPE.1) as usize + 1).min(TYPED.len()) };
        while self.typed > want { self.typed -= 1; self.find.key(None, 0); }
        while self.typed < want { self.find.key(TYPED[self.typed..].chars().next(), 0); self.typed += 1; }
        ui::songs(c, self.ink, &ui::Songs { kind: ui::Kind::Folder, said: None, out: false, sort: "Title", rows: &self.rows, pick: 0, playing: None, checked: self.rows.len(), artist: "", folder: self.find.at().map_or("", |i| self.tops[i]), shelf: "", find: Some(&self.find), tops: &|i| self.tops[i].into() });
        c.rect(0, FLOOR, W, H - FLOOR, [0; 3]);
    }

    /// Everything falls into a line, and the line is the beginning of the usual start.
    fn name(&mut self, u: f32, t: f32, c: &mut Canvas) {
        if u < FALL { if let Some(f) = &mut self.fall { f.draw(u, &mut c.px); return; } }
        self.logo.draw(Intro::clock(t), &Load { ready_at: None, progress: None, look: Look::Ring }, &mut c.px);
        // the wobbling O makes the name stand 2 pixels too far left; at the end it leaves to that side anyway
        let d = (2.0 * span(Intro::clock(t), 0.5, 0.7)).round() as usize; if d > 0 { for r in c.px.chunks_exact_mut(W as usize) { r.copy_within(..W as usize - d, d); r[..d].fill([0; 3]); } }
    }
}
/// The page goes up by some rows, and nothing stands where the words are.
fn lift(c: &mut Canvas, by: i32) { let (n, w) = (by as usize, W as usize); c.px.copy_within(n * w.., 0); c.rect(0, FLOOR.min(H - by), W, H, [0; 3]); }
/// The words of a scene: their layers come from both sides and meet, and part again at the end.
fn words(c: &mut Canvas, t: &str, y: i32, u: f32, left: f32) {
    if u < 0.0 || left <= 0.0 { return; }
    let far = 1.0 - out(span(u, 0.0, 0.3)); let go = 1.0 - span(left, 0.0, 0.1); let d = (26.0 * far + 18.0 * go * go).round() as i32;
    c.light(|c, k| c.mid(&F.j20, t, (160 + (k - 1) * d) as f32, y, TEXT));
    crossed(c, y..y + F.j20.cap + 1);
}
/// No grey where letters cross the picture.
fn crossed(c: &mut Canvas, rows: std::ops::Range<i32>) { for p in &mut c.px[(rows.start * W) as usize..(rows.end * W) as usize] { let m = p[0].min(p[1]).min(p[2]); if m > 0 && m < 255 { *p = p.map(|v| if v == 255 { v } else { 0 }); } } }
/// What is left of the last of these hits, 1 to 0.
fn hits(t: f32, at: &[f32]) -> f32 { at.iter().rfind(|a| **a <= t).map_or(0.0, |a| kick(t - a, 7.0)) }
fn beat8(t: f32) -> f32 { kick(t.rem_euclid(0.25), 9.0) }
/// The spectrum at a part of its height.
fn low(s: &Spectrum, k: f32) -> Spectrum { let mut m = s.clone(); for v in m.bars.iter_mut().chain(&mut m.fine).chain(&mut m.lines) { *v *= k; } m.bass *= k; m.kick *= k; m.caps.fill(1.0); m }
/// What stays the same in every picture of the 3D scene: the listener without light, in a frame of its own (how much it covers,
/// how white it is, how much stays free around it), the points that can shine, and where each ring of sound starts.
struct Listener { solid: Vec<[u8; 3]>, rims: Vec<[([f32; 3], [f32; 3]); AROUND]>, rings: [[f32; 3]; 21], round: [(f32, f32); 65] }
/// The frame: left, top, width, height.
const AREA: (usize, usize, usize, usize) = (110, 30, 100, 106);
/// The part of a picture inside the frame, with the row of the listener.
fn area<'a>(px: &'a mut [[u8; 3]], solid: &'a [[u8; 3]]) -> impl Iterator<Item = (&'a mut [u8; 3], &'a [u8; 3])> { px.chunks_exact_mut(W as usize).skip(AREA.1).zip(solid.chunks_exact(AREA.2)).flat_map(|(o, s)| o[AREA.0..AREA.0 + AREA.2].iter_mut().zip(s)) }
impl Listener {
    fn new(p: &mut Start) -> Listener {
        let l = Lamp::new([0.0; 3], 0.0, 1.0); p.px.fill([0, 255, 255]); p.solid(0, &l, 2.0); p.solid(1, &l, 2.0); p.around_it(&l, 2.0, 2.0); p.wipe(2);
        let solid = p.px.chunks_exact(W as usize).skip(AREA.1).take(AREA.3).flat_map(|r| &r[AREA.0..AREA.0 + AREA.2]).map(|v| [255 - (v[1] - v[0].min(v[1])), v[0], 255 - v[2]]).collect();
        let rims = PARTS.iter().flat_map(|(k, a, b)| { let n = ((b - a) / if *a < -50.0 { 1.5 } else { 5.0 }).ceil() as usize; (0..=n).map(move |i| oval(k, mix(*a, *b, i as f32 / n as f32))) }).map(|o| std::array::from_fn(|i| o.point(l.ways[i]))).collect();
        Listener { solid, rims, rings: std::array::from_fn(|n| flat(place(HIT0 + 0.25 * n as f32))), round: std::array::from_fn(|i| (TAU * i as f32 / 64.0).sin_cos()) }
    }
    /// How strongly the last ring of sound still shakes this ear.
    fn heard(&self, u: f32, t: f32, s: f32) -> f32 {
        let ear = [s * 23.0, 0.0, 0.0]; let mut lit = 0.0f32; if t >= 5.7 { return lit; }
        for (n, f) in self.rings.iter().enumerate() { let born = HIT0 + 0.25 * n as f32; if born > t { break; } let far = ((f[0] - ear[0]).powi(2) + (f[1] - ear[1]).powi(2) + (f[2] - ear[2]).powi(2)).sqrt(); if far < SPREAD * WAVE { lit = lit.max(kick(u - born - (far - 5.0).max(0.0) / SPREAD, 9.0) * mix(1.0, 0.45, far / (SPREAD * WAVE))); } }
        lit
    }
}
/// The listener as a pile of ovals: height, half of the width, half of the depth, and how far ahead the middle is.
type Key = (f32, f32, f32, f32);
const BUST: [Key; 10] = [(-74.0, 45.0, 18.0, -3.0), (-62.0, 47.0, 18.0, -3.0), (-54.0, 47.5, 17.5, -3.0), (-47.0, 45.5, 17.0, -3.0), (-42.0, 41.0, 16.0, -3.0), (-38.0, 33.5, 15.0, -3.0), (-35.0, 24.5, 14.0, -2.5), (-32.0, 16.0, 12.0, -2.0), (-29.0, 11.5, 10.5, -2.0), (-27.0, 10.5, 10.0, -2.0)];
const NECK: [Key; 4] = [(-31.0, 9.5, 9.5, -2.0), (-24.0, 8.8, 9.0, -1.5), (-16.0, 9.2, 9.5, -1.0), (-8.0, 10.0, 11.0, -1.0)];
const HEAD_: [Key; 11] = [(-15.0, 9.5, 11.0, -3.0), (-12.0, 13.0, 15.5, -2.0), (-7.0, 15.6, 18.6, -1.0), (0.0, 17.3, 20.6, 0.0), (6.0, 17.9, 21.0, 0.0), (12.0, 16.9, 19.8, 0.0), (17.0, 14.4, 17.0, 0.0), (20.5, 11.3, 13.2, 0.0), (23.0, 7.8, 9.0, 0.0), (24.4, 4.4, 5.0, 0.0), (25.0, 0.8, 1.0, 0.0)];
/// What can shine, and from where to where.
const PARTS: [(&[Key], f32, f32); 3] = [(&BUST, -54.0, -27.0), (&NECK, -28.5, -12.0), (&HEAD_, -15.0, 25.0)];
/// One oval, and how fast it grows upwards.
#[derive(Clone, Copy)]
struct Oval { z: f32, w: f32, d: f32, y: f32, dw: f32, dd: f32 }
fn oval(k: &[Key], z: f32) -> Oval {
    let i = k.iter().rposition(|k| k.0 <= z).unwrap_or(0).min(k.len() - 2); let (a, b) = (k[i], k[i + 1]); let long = b.0 - a.0; let x = span(z, a.0, b.0); let (x2, x3) = (x * x, x * x * x);
    let slope = |j: usize| { let (p, q) = (k[j.max(1) - 1], k[(j + 1).min(k.len() - 1)]); let l = long / (q.0 - p.0); [(q.1 - p.1) * l, (q.2 - p.2) * l, (q.3 - p.3) * l] }; let (v, w) = (slope(i), slope(i + 1));
    let at = |a: f32, b: f32, v: f32, w: f32| a * (2.0 * x3 - 3.0 * x2 + 1.0) + v * (x3 - 2.0 * x2 + x) + b * (3.0 * x2 - 2.0 * x3) + w * (x3 - x2);
    let grow = |a: f32, b: f32, v: f32, w: f32| ((b - a) * 6.0 * (x - x2) + v * (3.0 * x2 - 4.0 * x + 1.0) + w * (3.0 * x2 - 2.0 * x)) / long;
    Oval { z, w: at(a.1, b.1, v[0], w[0]), d: at(a.2, b.2, v[1], w[1]), y: at(a.3, b.3, v[2], w[2]), dw: grow(a.1, b.1, v[0], w[0]), dd: grow(a.2, b.2, v[1], w[1]) }
}
impl Oval {
    /// A point on it, and the way straight out from there.
    fn point(&self, (s, c): (f32, f32)) -> ([f32; 3], [f32; 3]) {
        let n = [c / self.w, s / self.d, -(self.dw / self.w * c * c + self.dd / self.d * s * s)]; let l = 1.0 / (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-4);
        ([self.w * c, self.y + self.d * s, self.z], n.map(|v| v * l))
    }
}
const AROUND: usize = 28;
/// What stands in the light: where it comes from, how strong, how big all is.
#[derive(Clone, Copy)]
struct Lamp { to: [f32; 3], power: f32, on: f32, ways: [(f32, f32); AROUND] }
impl Lamp {
    fn new(to: [f32; 3], power: f32, on: f32) -> Lamp { Lamp { to, power, on, ways: std::array::from_fn(|i| (TAU * i as f32 / AROUND as f32).sin_cos()) } }
    fn see(&self, p: [f32; 3]) -> P { view(p.map(|v| v * self.on)).0 }
    /// A point of an oval, moved out by grow.
    fn rim(&self, o: &Oval, way: (f32, f32), grow: f32) -> P { let (p, n) = o.point(way); self.see([p[0] + grow * n[0], p[1] + grow * n[1], p[2] + grow * n[2]]) }
}
impl Start {
    /// All ovals between two heights, as one shape.
    fn pile(&mut self, l: &Lamp, k: &[Key], z: (f32, f32), step: f32, grow: f32) {
        let n = ((z.1 - z.0) / step).ceil() as usize; for i in 0..=n { let o = oval(k, mix(z.0, z.1, i as f32 / n as f32)); let p: [P; AROUND] = std::array::from_fn(|i| l.rim(&o, l.ways[i], grow)); self.shape(&p); }
    }
    /// A part of an oval as a line; a: from and to, in turns, a quarter: ahead.
    fn arc(&mut self, l: &Lamp, k: &[Key], z: f32, a: (f32, f32), thick: impl Fn(f32) -> f32) { let o = oval(k, z); let p: [(P, f32); 25] = std::array::from_fn(|i| { let x = i as f32 / 24.0; (l.rim(&o, (TAU * mix(a.0, a.1, x)).sin_cos(), 0.0), thick(x)) }); self.tape(&p); }
    fn band(&mut self, k: usize, l: &Lamp) {
        // seen on its upper side
        let arch = |y: f32, r: f32| -> Vec<P> { (0..=32).map(|i| { let a = PI * (i as f32 / 32.0 - 0.5) * 1.06; l.see([(20.8 + r) * a.sin(), y, 1.0 + (27.2 + r) * a.cos()]) }).collect() };
        let strip = |p: &mut Start, w: f32, r: f32| { let (mut a, b) = (arch(1.0 - w, r), arch(1.0 + w, r)); a.extend(b.into_iter().rev()); p.shape(&a); };
        strip(self, 5.2, 0.6); strip(self, 5.2, -1.6); self.wipe(k); strip(self, 3.2, 0.0); strip(self, 3.2, -1.4); self.pour(k);
    }
    /// The cups; a wave shakes them.
    fn cups(&mut self, k: usize, l: &Lamp, lit: [f32; 2], glow: f32) {
        for (e, s) in [-1.0f32, 1.0].into_iter().enumerate() {
            let hit = lit[e]; let part = (1 - k as i32) as f32 * 2.4 * hit; let light = glow * (s * l.to[0]).max(0.0) * l.power;
            const N: usize = 16; let ways: [(f32, f32); N] = std::array::from_fn(|i| (TAU * i as f32 / N as f32).sin_cos());
            // turned shapes: how far from the head, and how big there
            let turned = |p: &mut Start, w: &[(f32, f32)], grow: f32| for j in 0..=5 { let x = j as f32 / 5.0 * (w.len() - 1) as f32; let i = (x as usize).min(w.len() - 2); let (a, b) = (w[i], w[i + 1]); let f = x - i as f32; let (x, r) = (mix(a.0, b.0, f), mix(a.1, b.1, f) + grow); let x = x + if j == 0 { -grow } else if j == 5 { grow } else { 0.0 };
                let q: [P; N] = std::array::from_fn(|i| { let (n, c) = ways[i]; let (at, big) = view([(s * (x + 1.0 * hit) + part) * l.on, r * 0.85 * c * l.on, (-1.0 + r * n) * l.on]); (at.0 + (i as f32 / 7.5 - 1.0).abs().mul_add(1.0, -0.5) * 0.9 * big, at.1) }); p.shape(&q); };
            const PAD: [(f32, f32); 3] = [(17.5, 8.2), (19.2, 9.2), (20.6, 8.6)]; const SHELL: [(f32, f32); 4] = [(22.4, 9.6), (24.0, 11.0), (26.6, 10.4), (28.4, 7.0)];
            turned(self, &PAD, 1.8 + hit); turned(self, &SHELL, 1.6 + hit); self.wipe(k); turned(self, &PAD, 0.6 * hit); turned(self, &SHELL, 0.8 * hit + light); self.pour(k);
        }
    }
    /// Shirt, neck, hair and band without the light.
    fn solid(&mut self, k: usize, l: &Lamp, step: f32) {
        self.pile(l, &BUST, (-54.0, -27.0), step, 0.0); self.trunk(l, 0.0); self.pour(k);
        self.pile(l, &NECK, (-28.0, -8.0), step, 1.5); self.wipe(k); self.pile(l, &NECK, (-28.5, -8.0), step, 0.0); self.pour(k);
        self.arc(l, &BUST, -28.5, (0.46, 1.04), |x| 0.9 * (PI * x).sin().max(0.0).sqrt()); self.wipe(k); self.seams(k, l); self.fade(k, l);
        self.pile(l, &HEAD_, (-15.0, 25.0), step, 1.8); self.wipe(k); self.pile(l, &HEAD_, (-15.0, 25.0), step, 0.0); self.pour(k); self.hair(k, l); self.band(k, l);
    }
    fn around_it(&mut self, l: &Lamp, step: f32, grow: f32) { self.trunk(l, grow); for (k, a, b) in PARTS { self.pile(l, k, (a, b), step, grow); } }
    /// The listener, at this size and in this light.
    #[allow(clippy::too_many_arguments)]
    fn person(&mut self, k: usize, on: f32, to: [f32; 3], power: f32, lit: [f32; 2], who: &Listener) {
        let l = Lamp::new(to, power, on); let shade = [1.0, 0.5, 0.0][k]; let rest = (on - 1.0).abs() < 1e-3;
        if rest { for (o, s) in area(&mut self.px, &who.solid) { o[k] = o[k].min(255 - s[2]); } } else { self.around_it(&l, 4.0, 2.0); self.wipe(k); }
        // its edge towards the sound shines in colours
        if shade > 0.0 && power > 0.0 { for r in &who.rims { let p: [P; AROUND] = std::array::from_fn(|i| { let (p, n) = r[i]; let g = 6.5 * shade * (n[0] * to[0] + n[1] * to[1] + n[2] * to[2]).max(0.0) * power; l.see([p[0] + g * n[0], p[1] + g * n[1], p[2] + g * n[2]]) }); self.shape(&p); } self.pour(k); }
        if rest { for (o, s) in area(&mut self.px, &who.solid) { if s[0] > 0 { o[k] = ((o[k] as u32 * (255 - s[0] as u32)) / 255) as u8 + s[1]; } } } else { self.solid(k, &l, 4.0); }
        self.cups(k, &l, lit, 3.0 * shade);
    }
    /// The back below the shoulders: its sides run straight down.
    fn trunk(&mut self, l: &Lamp, grow: f32) { let at = |x: f32, y: f32| (160.0 + x * l.on, SKULL + y * l.on); let (a, b) = (42.5 + grow, 41.0 + grow); self.shape(&[at(-b, 66.0), at(b, 66.0), at(a, 38.0), at(-a, 38.0)]); }
    /// The seams of the sleeves.
    fn seams(&mut self, k: usize, l: &Lamp) {
        for s in [-1.0f32, 1.0] { let p: [(P, f32); 11] = std::array::from_fn(|i| { let x = i as f32 / 10.0; ((160.0 + s * l.on * (33.5 + 3.0 * (1.0 - x).powi(3)), SKULL + l.on * mix(38.0, 66.0, x)), l.on * mix(0.2, 0.75, span(x, 0.0, 0.3))) }); self.tape(&p); }
        self.wipe(k);
    }
    /// The bottom goes out in lines that get further apart.
    fn fade(&mut self, k: usize, l: &Lamp) { for i in 0..5 { let y = 50.0 + 4.0 * i as f32; let h = 0.55 + 0.27 * i as f32; let p: [(P, f32); 13] = std::array::from_fn(|i| { let x = i as f32 / 6.0 - 1.0; ((160.0 + 48.0 * x * l.on, SKULL + l.on * (y - 3.0 * x * x)), h * l.on) }); self.tape(&p); self.wipe(k); } }
    /// Strands from the crown down to the neck.
    fn hair(&mut self, k: usize, l: &Lamp) { for (a, b, z0, z1) in [(-0.11, -0.19, 19.0, -4.0), (-0.045, -0.075, 20.5, -9.0), (0.03, 0.02, 21.0, -7.0), (0.085, 0.125, 20.0, -10.0), (0.14, 0.2, 18.0, -2.0)] {
        let p: Vec<(P, f32)> = (0..=12).map(|i| { let x = i as f32 / 12.0; (l.rim(&oval(&HEAD_, mix(z0, z1, x)), (TAU * (0.75 + mix(a, b, x) + 0.012 * (x * 5.0).sin())).sin_cos(), 0.0), 0.62 * (PI * mix(0.12, 1.0, x)).sin().max(0.05)) }).collect(); self.tape(&p); } self.wipe(k); }
    /// An open line whose thickness changes: each point with half of it.
    fn tape(&mut self, p: &[(P, f32)]) {
        let n = p.len(); if n < 2 { return; } let mut was = None;
        for i in 0..n {
            let (a, b) = (p[i.max(1) - 1].0, p[(i + 1).min(n - 1)].0); let (x, y) = (b.0 - a.0, b.1 - a.1); let l = p[i].1 / x.hypot(y).max(1e-3); let (x, y) = (-y * l, x * l); let o = p[i].0; let (a, b) = ((o.0 + x, o.1 + y), (o.0 - x, o.1 - y));
            if let Some((c, d)) = was { self.side(a, c); self.side(d, b); } else { self.side(a, b); } was = Some((a, b));
        }
        if let Some((a, b)) = was { self.side(b, a); }
    }
    /// Takes away what layer k has in this ellipse: what comes next stands before it.
    fn hole(&mut self, k: usize, at: P, half: P) {
        if half.0 < 0.5 || half.1 < 0.5 { return; }
        for y in (at.1 - half.1).max(0.0) as i32..((at.1 + half.1) as i32 + 1).clamp(0, H) { let v = (y as f32 + 0.5 - at.1) / half.1; if v.abs() >= 1.0 { continue; } let x = half.0 * (1.0 - v * v).sqrt(); for x in (at.0 - x).round().max(0.0) as i32..((at.0 + x).round() as i32).clamp(0, W) { self.px[(y * W + x) as usize][k] = 0; } }
    }
    /// A closed outline, filled.
    fn shape(&mut self, p: &[P]) { let mut a = p[p.len() - 1]; for b in p { self.side(a, *b); a = *b; } }
    /// A box with round corners: middle, half its size.
    fn pill(&mut self, at: P, half: P, r: f32) {
        if half.0 < 0.3 || half.1 < 0.3 { return; }
        let r = r.min(half.0).min(half.1);
        let p: [P; 28] = std::array::from_fn(|i| { let (q, j) = (i / 7, (i % 7) as f32 / 6.0); let (s, c) = ((q as f32 + j) * PI / 2.0).sin_cos(); let (x, y) = [(1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)][q]; (at.0 + x * (half.0 - r) + r * s, at.1 + y * (half.1 - r) - r * c) });
        self.shape(&p);
    }
    /// A closed line whose thickness changes along the way: each point with half of it. The last point is the first.
    fn ribbon(&mut self, p: &[(P, f32)]) {
        let n = p.len(); let mut was = None;
        for i in 0..n {
            let (a, b) = (p[if i == 0 { n - 2 } else { i - 1 }].0, p[if i + 1 == n { 1 } else { i + 1 }].0);
            let (x, y) = (b.0 - a.0, b.1 - a.1); let l = p[i].1 / x.hypot(y).max(1e-3); let (x, y) = (-y * l, x * l); let o = p[i].0; let (a, b) = ((o.0 + x, o.1 + y), (o.0 - x, o.1 - y));
            if let Some((c, d)) = was { self.side(a, c); self.side(d, b); } was = Some((a, b));
        }
    }
}

// ---------- the music

#[derive(Clone, Copy, PartialEq)]
enum Tone { Pluck, Bell, Saw, Bass, Kick, Clap, Hat, Tick, Boom, Rise, Grain }
#[derive(Clone, Copy)]
struct Note { at: f32, tone: Tone, hz: f32, amp: f32, pan: f32 }
struct Voice { n: Note, t: f32, ph: [f32; 2], lp: [f32; 2], l: f32, r: f32 }
/// Four notes of the chord, from this time on.
const CHORDS: [(f32, [f32; 4]); 17] = [(0.0, [57.0, 60.0, 64.0, 71.0]), (4.0, [53.0, 57.0, 60.0, 64.0]), (6.0, [55.0, 59.0, 62.0, 64.0]), (8.0, [57.0, 60.0, 64.0, 67.0]), (10.0, [53.0, 57.0, 60.0, 64.0]), (12.0, [52.0, 55.0, 59.0, 62.0]), (14.0, [57.0, 60.0, 64.0, 67.0]),
    (16.0, [57.0, 60.0, 64.0, 71.0]), (17.0, [53.0, 57.0, 60.0, 64.0]), (18.0, [55.0, 59.0, 60.0, 64.0]), (19.0, [45.0, 52.0, 57.0, 60.0]), (20.0, [48.0, 55.0, 60.0, 64.0]), (21.0, [53.0, 57.0, 60.0, 64.0]), (22.0, [55.0, 59.0, 62.0, 67.0]), (23.0, [57.0, 60.0, 64.0, 67.0]), (24.5, [55.0, 59.0, 62.0, 67.0]), (BLOW, [48.0, 55.0, 64.0, 74.0])];
fn chord(t: f32) -> [f32; 4] { CHORDS[CHORDS.iter().rposition(|c| c.0 <= t + 1e-3).unwrap_or(0)].1 }
fn hz(n: f32) -> f32 { 440.0 * ((n - 69.0) / 12.0).exp2() }
/// How loud the pad is, and how bright.
const PAD: [(f32, f32); 17] = [(0.0, 0.0), (1.5, 0.05), (3.5, 0.09), (4.0, 0.07), (9.9, 0.08), (10.25, 0.0), (15.98, 0.0), (16.05, 0.05), (18.0, 0.09), (19.1, 0.11), (20.1, 0.04), (21.0, 0.08), (23.0, 0.09), (25.1, 0.10), (25.65, 0.0), (BLOW - 0.02, 0.0), (BLOW + 0.05, 0.14)];
const AIR: [(f32, f32); 9] = [(0.0, 300.0), (4.0, 900.0), (10.0, 700.0), (16.0, 900.0), (19.0, 380.0), (20.5, 700.0), (21.1, 5000.0), (25.5, 3500.0), (BLOW, 2200.0)];
/// The source that moves, against the rest of the music.
const LOUD: f32 = 1.6;
/// The highest peak. The source may come closer than the rest.
const TOP: [(f32, f32); 4] = [(10.2, 0.7), (10.5, 1.1), (14.6, 1.1), (15.9, 0.7)];
/// Instead of a place between left and right: this note belongs to the source that moves.
const STAGE: f32 = 9.0;
/// The sound is over.
pub const QUIET: f32 = END + 0.05;

/// One point of sound around a head, as both ears get it. Each way to an ear, straight or by a wall, has its own length, which
/// moves smoothly (so the pitch bends when it comes and goes), its own loudness and the colour that head and ear give it from
/// there. Near: loud and dry, and the far ear gets much less. Far: quiet, and mostly the room.
pub struct Stage { ears: Vec<[f32; TAPS]>, line: Vec<f32>, w: usize, ways: Vec<Way>, fresh: bool, late: [Vec<f32>; 4], n: usize, lp: [f32; 4] }
struct Way { h: [[f32; TAPS]; 2], d: [f32; 2], past: [[f32; TAPS]; 2] }
const TAPS: usize = 96;
/// Half of the head in metres; metres of sound in a sample; samples that every way has more.
const HEAD: f32 = 0.078;
const STEP: f32 = 343.0 / 48000.0;
const LINE_LONG: usize = 8192;
impl Stage {
    pub fn new() -> Stage {
        let b = include_bytes!("ears.bin"); let k = f32::from_le_bytes(b[..4].try_into().unwrap());
        // backwards, as the sums below want them
        let ears = b[4..].chunks_exact(TAPS * 2).map(|c| std::array::from_fn(|i| { let j = (TAPS - 1 - i) * 2; i16::from_le_bytes([c[j], c[j + 1]]) as f32 * k })).collect();
        Stage { ears, line: vec![0.0; LINE_LONG], w: 0, ways: (0..7).map(|_| Way { h: [[0.0; TAPS]; 2], d: [0.0; 2], past: [[0.0; TAPS]; 2] }).collect(), fresh: true, late: [1499, 1889, 2377, 2897].map(|n| vec![0.0; n]), n: 0, lp: [0.0; 4] }
    }
    fn clear(&mut self) { self.line.fill(0.0); for w in &mut self.ways { w.past = [[0.0; TAPS]; 2]; } for l in &mut self.late { l.fill(0.0); } self.lp = [0.0; 4]; self.fresh = true; }
    /// The colour and the way in samples from p to an ear, -1 left or 1 right. p: metres to the right, ahead, up.
    fn ear(&self, p: [f32; 3], side: f32, g: f32) -> ([f32; TAPS], f32) {
        let r = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt().max(HEAD * 1.3); let to = (side * p[0] / r).clamp(-1.0, 1.0).acos(); let edge = (HEAD / r).acos();
        // straight, or along the head
        let way = if to < edge { (r * r + HEAD * HEAD - 2.0 * r * HEAD * to.cos()).sqrt() } else { (r * r - HEAD * HEAD).sqrt() + HEAD * (to - edge) };
        let a = ((side * p[0]).atan2(p[1]) / TAU).rem_euclid(1.0) * 72.0; let h = (p[2].max(0.0).atan2(p[0].hypot(p[1])) / (PI / 6.0)).clamp(0.0, 2.999);
        let (i, j, x, y) = (a as usize % 72, h as usize, a.fract(), h.fract()); let near = r / way * g;
        let q = [(j, i, (1.0 - x) * (1.0 - y)), (j, (i + 1) % 72, x * (1.0 - y)), (j + 1, i, (1.0 - x) * y), (j + 1, (i + 1) % 72, x * y)];
        let mut o = [0.0; TAPS]; for (j, i, k) in q { if k > 0.0 { for (o, v) in o.iter_mut().zip(&self.ears[j * 72 + i]) { *o += v * k * near; } } }
        (o, way / STEP)
    }
    /// One block; room: what only the room gets; at: where the source is at a sample of the block.
    pub fn run(&mut self, x: &[f32; B], room: &[f32; B], at: impl Fn(usize) -> [f32; 3]) -> [[f32; 2]; B] {
        const M: usize = 128;
        // the walls, ahead, behind, left, right, up, down, and what they give back
        const WALLS: [(usize, f32); 6] = [(1, 9.0), (1, -5.0), (0, -4.2), (0, 5.0), (2, 2.8), (2, -1.2)]; const BACK: f32 = 0.5;
        let loud = |r: f32| 1.0 / (0.35 + 0.65 * r);
        let mut o = [[0.0f32; 2]; B];
        for (part, x) in x.chunks_exact(M).enumerate() {
            for (i, v) in x.iter().enumerate() { self.line[(self.w + i) % LINE_LONG] = *v; }
            let p = at((part + usize::from(!self.fresh)) * M);
            for j in 0..self.ways.len() {
                let (q, g) = if j == 0 { (p, loud((p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt())) } else { let (a, w) = WALLS[j - 1]; let mut q = p; q[a] = 2.0 * w - q[a]; (q, BACK * loud((q[0] * q[0] + q[1] * q[1] + q[2] * q[2]).sqrt())) };
                for e in 0..2 {
                    let (h, d) = self.ear(q, [-1.0, 1.0][e], g); let w = &mut self.ways[j]; if self.fresh { (w.h[e], w.d[e]) = (h, d); }
                    let mut y = [0.0f32; TAPS + M]; y[..TAPS].copy_from_slice(&w.past[e]);
                    for n in 0..M {
                        // between the samples: a curve through four of them
                        let d = w.d[e] + (d - w.d[e]) * n as f32 / M as f32 + 2.0; let i = d as usize; let f = 1.0 - d.fract(); let v = |k: usize| self.line[(self.w + n + LINE_LONG - i - 2 + k) % LINE_LONG];
                        let (a, b, c, z) = (v(0), v(1), v(2), v(3)); y[TAPS + n] = b + 0.5 * f * (c - a + f * (2.0 * a - 5.0 * b + 4.0 * c - z + f * (3.0 * (b - c) + z - a)));
                    }
                    // a wall needs less of the colour than the straight way
                    let from = if j == 0 { 0 } else { TAPS / 2 };
                    for n in 0..M {
                        let s = &y[n + 1 + from..n + 1 + TAPS]; let sum = |h: &[f32; TAPS]| { let mut t = [0.0f32; 8]; for (s, h) in s.chunks_exact(8).zip(h[from..].chunks_exact(8)) { for i in 0..8 { t[i] += s[i] * h[i]; } } t.iter().sum::<f32>() };
                        let (a, b) = (sum(&w.h[e]), sum(&h)); o[part * M + n][e] += a + (b - a) * n as f32 / M as f32;
                    }
                    w.past[e].copy_from_slice(&y[M..]); w.h[e] = h; w.d[e] = d;
                }
            }
            // the room after that: as loud wherever the source is
            for n in 0..M {
                let x = self.line[(self.w + n + LINE_LONG - 900) % LINE_LONG] * 0.15 + room[part * M + n] * 0.15; let mut v = [0.0; 4];
                for i in 0..4 { let l = &self.late[i]; let y = l[self.n % l.len()]; self.lp[i] += (y - self.lp[i]) * 0.42; v[i] = self.lp[i] * 0.8; }
                let (a, b, c, d) = (v[0] + v[1], v[0] - v[1], v[2] + v[3], v[2] - v[3]); let m = [a + c, b + d, a - c, b - d];
                for i in 0..4 { let l = &mut self.late[i]; let k = self.n % l.len(); l[k] = m[i] * 0.5 + x; }
                self.n = self.n.wrapping_add(1); let o = &mut o[part * M + n]; o[0] += v[0] - v[2]; o[1] += v[1] - v[3];
            }
            self.w = (self.w + M) % LINE_LONG; self.fresh = false;
        }
        o
    }
}

pub struct Sound { notes: Vec<Note>, next: usize, voices: Vec<Voice>, /** The time of the next sample, and whether a block has to fade in. */ at: f32, /** 1: heard, 0: faded out after a skip. */ heard: f32, seed: u32, pads: [[f32; 2]; 4], pad: [f32; 4], lp: [[f32; 2]; 2], echo: Vec<[f32; 2]>, ep: usize, stage: Stage, sky: Weather, pulse: Pulse, eq: Before, set: Sets, limit: f32 }
impl Default for Sound { fn default() -> Sound { Sound::new() } }
impl Sound {
    pub fn new() -> Sound {
        use Tone::*;
        let mut v: Vec<Note> = vec![]; let mut add = |at: f32, tone: Tone, n: f32, amp: f32, pan: f32| v.push(Note { at, tone, hz: hz(n), amp, pan });
        // headphones: the ears snap on, then left, right, both
        add(0.12, Bell, 69.0, 0.05, 0.0); add(1.0, Tick, 60.0, 0.10, 0.0); add(1.0, Bass, 45.0, 0.16, 0.0);
        add(1.5, Pluck, 76.0, 0.2, -1.0); add(2.0, Pluck, 81.0, 0.2, 1.0);
        for (n, p) in [(76.0, -0.9), (84.0, 0.9), (69.0, 0.0)] { add(2.5, Pluck, n, 0.13, p); } add(3.0, Pluck, 79.0, 0.17, -1.0); add(3.25, Pluck, 83.0, 0.17, 1.0); for (n, p) in [(76.0, -0.9), (88.0, 0.9), (72.0, 0.0)] { add(3.5, Pluck, n, 0.13, p); }
        // beats: the looks, then the EQ and the songs
        for (a, b) in [(4.0, 10.0), (21.0, 25.0)] { let mut t = a; let mut n = 0; while t < b - 0.01 {
            let c = chord(t); add(t, Kick, 36.0, 0.42, 0.0); add(t + 0.25, Hat, 0.0, 0.055, 0.25); if n % 2 == 1 { add(t, Clap, 0.0, 0.13, 0.0); }
            for (d, up) in [(0.0, 0.0), (0.25, 0.0), (0.375, 12.0)] { add(t + d, Bass, c[0] - 12.0 + up, if d == 0.0 { 0.15 } else { 0.2 }, 0.0); }
            for j in 0..4 { let i = (n * 4 + j) as usize; let x = [0, 2, 1, 3, 2, 3, 1, 2][i % 8]; add(t + 0.125 * j as f32, Pluck, c[x] + 12.0 + if i % 8 == 5 { 12.0 } else { 0.0 }, if j == 0 { 0.085 } else { 0.06 }, if j % 2 == 0 { -0.5 } else { 0.5 }); }
            t += 0.5; n += 1;
        } }
        for t in [21.0, 21.375, 21.75, 22.0, 22.375, 22.75] { for (i, n) in chord(t).into_iter().enumerate() { add(t, Saw, n + 12.0, 0.055, [-0.7, 0.5, -0.3, 0.8][i]); } }
        // one source with many short beginnings: the ears can tell well where it is. The stage carries it around
        for n in 0..42 { add(10.5 + 0.125 * n as f32, Grain, 0.0, if n % 2 == 0 { 0.25 } else { 0.16 }, STAGE); }
        for n in 0..21 { let t = HIT0 + 10.0 + 0.25 * n as f32; let x = chord(t)[[0, 2, 3, 1, 2, 3, 2, 1][n % 8]]; add(t, Saw, x + 12.0, 0.2, STAGE); add(t, Pluck, x + 24.0, 0.1, STAGE); }
        // ENDLESS: a second of each
        for n in 0..8 { let c = chord(16.0); add(16.0 + 0.125 * n as f32, Pluck, c[[0, 2, 3, 1, 2, 0, 3, 2][n]] + 12.0, 0.12, if n % 2 == 0 { -0.4 } else { 0.4 }); } for n in 0..2 { add(16.0 + 0.5 * n as f32, Kick, 36.0, 0.3, 0.0); add(16.25 + 0.5 * n as f32, Hat, 0.0, 0.04, 0.2); }
        for (i, n) in chord(17.0).into_iter().enumerate() { add(17.0 + 0.012 * i as f32, Bell, n + 12.0, 0.075, [-0.4, 0.3, -0.1, 0.45][i]); add(17.66 + 0.012 * i as f32, Bell, n + 12.0, 0.05, [-0.4, 0.3, -0.1, 0.45][i]); }
        add(17.0, Kick, 36.0, 0.36, 0.0); add(17.66, Kick, 36.0, 0.3, 0.0); add(17.5, Clap, 0.0, 0.15, 0.0); add(17.0, Bass, 41.0, 0.24, 0.0); for t in [17.0, 17.16, 17.25, 17.41, 17.5, 17.66, 17.75, 17.91] { add(t, Hat, 0.0, 0.035, 0.25); }
        for (t, n, p) in [(18.0, 79.0, -0.4), (18.33, 83.0, 0.4), (18.66, 76.0, 0.0), (19.1, 64.0, 0.0), (20.2, 76.0, 0.3)] { add(t, Bell, n, 0.11, p); } add(18.0, Bass, 48.0, 0.16, 0.0); add(19.0, Bass, 45.0, 0.2, 0.0);
        // the wheel, the page, the letters
        for t in TURNS { add(23.0 + t, Tick, 72.0, 0.10, -0.2); } add(23.0 + PAGE, Tick, 65.0, 0.08, 0.2); for i in 0..TYPED.len() { add(23.0 + TYPE.0 + TYPE.1 * i as f32, Tick, 76.0 + 2.0 * i as f32, 0.12, 0.0); }
        // the breath before, and the blow
        add(25.0, Clap, 0.0, 0.12, 0.0); add(25.0, Kick, 36.0, 0.42, 0.0); add(25.25, Clap, 0.0, 0.1, 0.0); add(25.375, Clap, 0.0, 0.12, 0.0); add(25.5, Kick, 36.0, 0.42, 0.0);
        add(BLOW - 0.85, Rise, 0.0, 0.16, 0.0); add(BLOW, Boom, 36.0, 0.5, 0.0); add(BLOW, Kick, 36.0, 0.45, 0.0); add(BLOW, Clap, 0.0, 0.16, 0.0);
        for (i, n) in [60.0, 67.0, 74.0, 76.0, 84.0].into_iter().enumerate() { add(BLOW + 0.015 * i as f32, Bell, n, 0.11, [-0.5, 0.5, -0.3, 0.3, 0.0][i]); }
        v.sort_by(|a, b| a.at.total_cmp(&b.at));
        Sound { notes: v, next: 0, voices: Vec::with_capacity(48), at: 0.0, heard: 1.0, seed: 77, pads: [[0.1, 0.6], [0.35, 0.8], [0.5, 0.2], [0.7, 0.9]], pad: chord(0.0), lp: [[0.0; 2]; 2], echo: vec![[0.0; 2]; 18000], ep: 0, stage: Stage::new(), sky: Weather::new(5), pulse: Pulse::new(), eq: Before::new(), set: Sets::default(), limit: 1.0 }
    }
    /// One block. t: the time of its first sample. If that is far from where the music is, the user has skipped: it fades out
    /// softly, goes on from there, and comes up again.
    pub fn fill(&mut self, t: f32) -> [[f32; 2]; B] {
        const OUT: f32 = 1.0 / 8.0; const IN: f32 = 1.0 / 12.0; // blocks of 10.7 ms
        let away = t.is_finite() && (t - self.at).abs() > 0.15; let from = self.heard; self.heard = if away { (from - OUT).max(0.0) } else { (from + IN).min(1.0) };
        let mut o = self.block(); if from < 1.0 || self.heard < 1.0 { for (n, v) in o.iter_mut().enumerate() { let k = soft(mix(from, self.heard, n as f32 / B as f32)); *v = v.map(|e| e * k); } }
        if away && self.heard == 0.0 {
            self.at = t.max(0.0) + B as f32 / 48000.0;
            // notes that began a moment ago still belong to it
            self.voices.clear(); self.next = self.notes.partition_point(|n| n.at < self.at - 0.3); self.echo.fill([0.0; 2]); self.stage.clear(); self.pad = chord(self.at);
        }
        o
    }
    fn block(&mut self) -> [[f32; 2]; B] {
        const DT: f32 = 1.0 / 48000.0;
        let (t, end) = (self.at, self.at + B as f32 * DT); let mut o = [[0.0f32; 2]; B];
        if t > QUIET { self.at = end; return o; }
        // the pad
        let (g0, g1, cut) = (lerp(t, &PAD), lerp(end, &PAD), 1.0 - (-TAU * lerp(t, &AIR) * DT).exp()); let to = chord(t); let quick = if t >= BLOW - 0.02 { 1.0 } else { 0.35 };
        for (p, to) in self.pad.iter_mut().zip(to) { *p += (to - *p) * quick; }
        let step = self.pad.map(|n| hz(n) * DT);
        if g0 > 0.0 || g1 > 0.0 { for (i, v) in o.iter_mut().enumerate() {
            let g = g0 + (g1 - g0) * i as f32 / B as f32; let mut x = [0.0f32; 2];
            for (j, (p, d)) in self.pads.iter_mut().zip(step).enumerate() { for e in 0..2 { let d = d * if (e + j) % 2 == 0 { 1.0022 } else { 0.9978 }; p[e] = (p[e] + d).fract(); x[e] += saw(p[e], d); } }
            for e in 0..2 { self.lp[0][e] += (x[e] - self.lp[0][e]) * cut; self.lp[1][e] += (self.lp[0][e] - self.lp[1][e]) * cut; v[e] = self.lp[1][e] * g; }
        } }
        while self.next < self.notes.len() && self.notes[self.next].at < end { let n = self.notes[self.next]; let a = (n.pan * 0.5 + 0.5) * PI / 2.0; let late = t - n.at; self.voices.push(Voice { n, t: if late > 0.01 { late } else { 0.0 }, ph: [0.0; 2], lp: [0.0; 2], l: a.cos(), r: a.sin() }); self.next += 1; }
        let mut wet = [[0.0f32; 2]; B];
        let mut one = [[0.0f32; 2]; B];
        for v in &mut self.voices { let skip = if v.t == 0.0 { (((v.n.at - t) / DT) as i32).clamp(0, B as i32 - 1) as usize } else { 0 }; if v.n.pan == STAGE { v.run(&mut one[skip..], &mut [[0.0; 2]; B][skip..], &mut self.seed); } else { v.run(&mut o[skip..], &mut wet[skip..], &mut self.seed); } }
        self.voices.retain(|v| v.t < v.long());
        // before the 3D scene the music sinks away, while the echo and the room ring on; it comes back softly on the beat
        let bus = |t: f32| 1.0 - soft(span(t, 9.5, 10.05)) + soft(span(t, 15.8, 16.4)); let mut send = [0.0f32; B];
        for (i, v) in o.iter_mut().enumerate() { let t = t + i as f32 * DT; let k = bus(t); *v = v.map(|e| e * k); send[i] = 0.35 * (v[0] + v[1]) * soft(span(t, 9.0, 9.6)) * f32::from(t < 13.0); }
        for (i, w) in wet.iter_mut().enumerate() { let k = bus(t + i as f32 * DT).sqrt(); *w = w.map(|e| e * k); }
        // an echo from side to side
        for (v, w) in o.iter_mut().zip(&wet) { let d = self.echo[self.ep]; self.echo[self.ep] = [w[1] * 0.32 + d[1] * 0.36, w[0] * 0.32 + d[0] * 0.36]; self.ep = (self.ep + 1) % self.echo.len(); for e in 0..2 { v[e] += d[e]; } }
        // the app's own EQ, as its page shows it
        let u = t - SCENES[4]; for (i, b) in (if (0.0..SCENES[5] - SCENES[4]).contains(&u) { bands(u) } else { [0; 10] }).into_iter().enumerate() { self.set.put(Id::E31 as usize + i, b); }
        self.eq.run(&mut o, &self.set);
        // the source that moves
        let u = t - SCENES[2];
        if (-1.0..SCENES[3] - SCENES[2] + 1.0).contains(&u) {
            // a soft whirr between the hits; all of it comes and goes softly, and the room rings on
            for (i, v) in one.iter_mut().enumerate() { let t = u + i as f32 * DT; let g = soft(span(t, 0.25, 0.75)) * (1.0 - soft(span(t, 5.25, 5.85))); if g == 0.0 { v[0] = 0.0; continue; } self.seed ^= self.seed << 13; self.seed ^= self.seed >> 17; self.seed ^= self.seed << 5; let x = (self.seed >> 8) as f32 / 8388608.0 - 1.0; v[0] = g * (v[0] + 0.14 * x * (0.5 + 0.5 * (TAU * 24.0 * t).sin()).powi(3)); }
            let x = one.map(|v| v[0]); for (v, w) in o.iter_mut().zip(self.stage.run(&x, &send, |n| place(u + n as f32 * DT))) { for e in 0..2 { v[e] += LOUD * w[e]; } }
        }
        // the pulse of FOCUS, the rain of NATURE
        self.pulse.run(&mut o, if (16.0..16.95).contains(&t) { 0.6 } else { 0.0 });
        let mut sky = [0.0; SOUNDS]; if (19.9..20.95).contains(&t) { sky[0] = 0.9; } if (19.8..SCENES[4] + 0.5).contains(&t) { self.sky.add(&mut o, &sky, 1.4); }
        for (i, v) in o.iter_mut().enumerate() {
            let t = t + i as f32 * DT; let g = 1.25 * soft(span(t, 0.0, 1.6)) * (1.0 - soft(span(t, END - 0.95, END)));
            let top = v[0].abs().max(v[1].abs()) * g; let most = lerp(t, &TOP); let want = if top > most { most / top } else { 1.0 }; self.limit = if want < self.limit { want } else { self.limit + (1.0 - self.limit) * 0.0002 };
            *v = v.map(|e| e * g * self.limit);
        }
        self.at = end; o
    }
}
/// A sawtooth without the hard edge.
fn saw(p: f32, d: f32) -> f32 { let mut v = 2.0 * p - 1.0; if p < d { let t = p / d; v -= t + t - t * t - 1.0; } else if p > 1.0 - d { let t = (p - 1.0) / d; v -= t * t + t + t + 1.0; } v }
impl Voice {
    fn long(&self) -> f32 { match self.n.tone { Tone::Pluck => 0.9, Tone::Bell => 2.4, Tone::Saw => 0.5, Tone::Bass => 0.4, Tone::Kick => 0.4, Tone::Clap => 0.3, Tone::Hat => 0.09, Tone::Grain => 0.2, Tone::Tick => 0.12, Tone::Boom => 2.2, Tone::Rise => 0.85 } }
    fn run(&mut self, o: &mut [[f32; 2]], wet: &mut [[f32; 2]], seed: &mut u32) {
        const DT: f32 = 1.0 / 48000.0; let (n, long) = (self.n, self.long());
        let fall = |half: f32| (-std::f32::consts::LN_2 / half * DT).exp();
        let half = match n.tone { Tone::Pluck => 0.11, Tone::Bell => 0.42, Tone::Saw => 0.10, Tone::Bass => 0.12, Tone::Kick => 0.07, Tone::Clap => 0.045, Tone::Hat => 0.016, Tone::Grain => 0.026, Tone::Tick => 0.016, Tone::Boom => 0.42, Tone::Rise => 1.0 };
        let mut env = (0.5f32).powf(self.t / half); let k = fall(half); let send = match n.tone { Tone::Pluck | Tone::Bell => 1.0, Tone::Saw | Tone::Clap | Tone::Tick => 0.5, _ => 0.0 };
        for (o, w) in o.iter_mut().zip(wet) {
            let t = self.t; self.t += DT; if t >= long { break; } env *= k;
            let mut noise = || { *seed ^= *seed << 13; *seed ^= *seed >> 17; *seed ^= *seed << 5; (*seed >> 8) as f32 / 8388608.0 - 1.0 };
            let rise = |s: f32| (t / s).min(1.0); let d = n.hz * DT;
            let s = match n.tone {
                Tone::Pluck => { self.ph[0] = (self.ph[0] + d).fract(); self.ph[1] = (self.ph[1] + 2.0 * d).fract(); (TAU * self.ph[0] + 1.9 * env * env * (TAU * self.ph[1]).sin()).sin() * env * rise(0.002) }
                Tone::Bell => { self.ph[0] = (self.ph[0] + d).fract(); self.ph[1] = (self.ph[1] + 3.0 * d).fract(); (TAU * self.ph[0] + 0.5 * env * env * (TAU * self.ph[1]).sin()).sin() * env * rise(0.006) }
                Tone::Saw => { self.ph[0] = (self.ph[0] + d).fract(); let x = saw(self.ph[0], d); let c = 0.12 + 0.5 * env; self.lp[0] += (x - self.lp[0]) * c; self.lp[0] * env * rise(0.003) }
                Tone::Bass => { self.ph[0] = (self.ph[0] + d).fract(); let a = TAU * self.ph[0]; (a.sin() + 0.35 * (2.0 * a).sin() * env) * env * rise(0.006) }
                Tone::Kick => { self.ph[0] = (self.ph[0] + (47.0 + 130.0 * (-t * 42.0).exp()) * DT).fract(); (TAU * self.ph[0]).sin() * env * rise(0.002) }
                Tone::Clap => { let x = noise(); self.lp[0] += (x - self.lp[0]) * 0.45; self.lp[1] += (self.lp[0] - self.lp[1]) * 0.09; (self.lp[0] - self.lp[1]) * env * rise(0.002) }
                Tone::Hat => { let x = noise(); self.lp[0] += (x - self.lp[0]) * 0.6; (x - self.lp[0]) * env * rise(0.001) }
                // everything from 400 Hz up
                Tone::Grain => { let x = noise(); self.lp[0] += (x - self.lp[0]) * 0.05; (x - self.lp[0]) * env * rise(0.0004) }
                Tone::Tick => { self.ph[0] = (self.ph[0] + d).fract(); (TAU * self.ph[0]).sin() * env * rise(0.001) }
                Tone::Boom => { self.ph[0] = (self.ph[0] + (36.0 + 60.0 * (-t * 9.0).exp()) * DT).fract(); let a = TAU * self.ph[0]; (a.sin() + 0.2 * (2.0 * a).sin()) * env * rise(0.004) }
                Tone::Rise => { let u = t / long; let x = noise(); let c = 0.02 + 0.3 * u * u; self.lp[0] += (x - self.lp[0]) * c; self.lp[1] += (self.lp[0] - self.lp[1]) * c * 0.2; (self.lp[0] - self.lp[1]) * u * u * (1.0 - span(u, 0.94, 1.0)) }
            } * n.amp;
            // the end of a voice is never cut
            let s = s * ((long - t) / 0.01).min(1.0);
            o[0] += s * self.l * 1.4; o[1] += s * self.r * 1.4; w[0] += s * self.l * send; w[1] += s * self.r * send;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spectrum::Tap;
    const CYAN: gfx::Rgb = [0, 255, 255];
    fn grey(c: &Canvas) -> usize { c.px.iter().filter(|p| { let m = p[0].min(p[1]).min(p[2]); m > 0 && **p != [255; 3] }).count() }
    /// Music for the looks: made in advance.
    fn music() -> Vec<[f32; 2]> { let mut s = Sound::new(); let mut v = vec![]; while v.len() < (QUIET * 48000.0) as usize { let t = v.len() as f32 / 48000.0; v.extend(s.fill(t)); } v }
    fn wide(c: &Canvas, rows: std::ops::Range<i32>) -> Option<(i32, i32)> { let mut r = None::<(i32, i32)>; for y in rows { for x in 0..W { if c.px[(y * W + x) as usize] != [0; 3] { let q = r.get_or_insert((x, x)); *q = (q.0.min(x), q.1.max(x)); } } } r }
    #[test]
    fn every_scene_draws_and_nothing_is_grey() {
        let (pcm, tap, mut s) = (music(), Tap::default(), Spectrum::new()); let (mut i, mut c) = (Intro::new(CYAN), Canvas::new()); let mut n = 0;
        let mut dark = 0; let mut k = 0;
        while !i.over(k as f32 / 30.0) {
            let t = k as f32 / 30.0; let to = ((t * 48000.0) as usize + 5500).min(pcm.len()); tap.push(&pcm[n..to]); n = to; s.update(&tap, 5500, 1.0 / 30.0); i.draw(t, &s, 1.0 / 30.0, &mut c); k += 1;
            let lit = c.px.iter().filter(|p| **p != [0; 3]).count(); assert!(lit < 26000, "{t}: {lit}"); dark = if lit < 60 { dark + 1 } else { 0 }; assert!(dark < 6, "{t}");
            // the ring of the player has a few soft pixels on its edges, as in the app
            assert!(grey(&c) <= if (4.0..5.9).contains(&t) || (23.0..24.3).contains(&t) { 700 } else { 0 }, "{t}: {}", grey(&c));
        }
        let (mut s, at) = i.done(k as f32 / 30.0); assert!((at - INTRO).abs() < 1e-3); s.draw(at, &Load { ready_at: None, progress: Some(0.5), look: Look::Ring }, &mut [[0; 3]; 54400]);
    }
    #[test]
    fn everything_stands_in_the_middle() {
        let s = Spectrum::new(); let even = |c: &Canvas, rows: std::ops::Range<i32>, what: &str| { let (a, b) = wide(c, rows).expect(what); let d = a - (W - 1 - b); println!("{what}: {a} px left, {} px right", W - 1 - b); assert!(d.abs() <= 2, "{what} {d}"); };
        let at = |t: f32| { let (mut i, mut c) = (Intro::new(CYAN), Canvas::new()); for k in (0..12).rev() { let t = t - k as f32 / 30.0; if t >= 0.0 { i.draw(t, &s, 1.0 / 30.0, &mut c); } } c };
        let c = at(1.45); even(&c, 0..124, "headphones"); even(&c, 123..144, "HEADPHONES"); even(&c, 146..170, "RECOMMENDED");
        for (t, w) in [(4.0, "ring"), (7.0, "3D ring"), (9.0, "lines"), (10.33, "head and circle"), (16.75, "endless")] { let c = at(t); even(&c, 0..if t > 16.0 { 90 } else { FLOOR }, w); if t != 4.0 && t < 10.0 { even(&c, FLOOR + 1..H, "its words"); } }
        for (i, t) in [(2, 12.0), (3, 18.6), (4, 21.8), (5, 24.4)] { even(&at(t), FLOOR + 1..H, WORDS[i]); } even(&at(18.6), 100..126, "CALM"); even(&at(27.3), 0..H, "SIN ZERO");
    }
    #[test]
    fn the_source_is_heard_where_it_is_seen() {
        let mut seed = 9u32; for n in 0..54 {
            let p = place(0.4 + n as f32 * 0.1); let mut s = Stage::new(); let mut sum = [0.0f32; 2];
            for b in 0..12 { let x: [f32; B] = std::array::from_fn(|_| { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; (seed >> 8) as f32 / 8388608.0 - 1.0 }); let y = s.run(&x, &[0.0; B], |_| p); if b > 1 { for v in y { for e in 0..2 { sum[e] += v[e] * v[e]; } } } }
            let db = 10.0 * (sum[1] / sum[0]).log10(); let x = view(flat(p)).0.0 - 160.0;
            if x.abs() > 16.0 { assert!(db * x > 0.0 && db.abs() > 1.5, "{n}: {p:?} {x} {db}"); } else { assert!(db.abs() < 8.0, "{n}: {p:?} {x} {db}"); }
        }
        let at = |p: [f32; 3]| view(flat(p)); let (ahead, behind) = (at([0.0, 1.0, 0.0]), at([0.0, -1.0, 0.0])); assert!(ahead.0.1 < SKULL && behind.0.1 > SKULL && ahead.1 < behind.1 && at([0.9, 6.0, 0.0]).1 < 0.75 * ahead.1 && at([0.9, 6.0, 0.0]).0.1 > 4.0);
        // it never jumps
        for n in 0..600 { let (a, b) = (place(n as f32 * 0.01), place(n as f32 * 0.01 + 0.01)); assert!((0..3).all(|c| (a[c] - b[c]).abs() < 0.2), "{n}"); }
    }
    #[test]
    fn a_key_or_esc_at_any_moment_ends_well() {
        let s = Spectrum::new(); let dt = 1.0 / 30.0;
        for n in 0..260 {
            let (mut i, mut c) = (Intro::new(CYAN), Canvas::new()); let mut t = n as f32 * 0.1; for k in (0..3).rev() { i.draw(t - k as f32 * dt, &s, dt, &mut c); }
            if n % 2 == 0 { let was = Intro::scene(t); t = i.next(t); assert!(i.over(t) || Intro::scene(t) == was + 1); } else { t = i.skip(t); assert!(i.over(t) || Intro::scene(t) == 6); }
            let mut k = 0; while !i.over(t) { i.draw(t, &s, dt, &mut c); assert!(k < 7 || (9..16).contains(&k) || c.px.iter().any(|p| *p != [0; 3]), "{n} {t}"); t += dt; k += 1; if k == 9 { t = i.next(t); } if k > 14 && n % 3 == 0 { t = i.skip(t); } }
            let (mut l, at) = i.done(t); assert!((LINE..INTRO + 0.01).contains(&at)); let load = Load { ready_at: Some(0.0), progress: None, look: Look::Disc }; let mut k = 0; while !l.over(at + k as f32 * dt, &load) { l.draw(at + k as f32 * dt, &load, &mut c.px); k += 1; assert!(k < 40); }
        }
        let mut i = Intro::new(CYAN); let mut c = Canvas::new(); for t in [f32::NAN, -5.0, 1e9, f32::INFINITY] { i.draw(t, &s, dt, &mut c); }
    }
    #[test]
    fn the_sound_is_soft_at_first_never_jumps_and_goes_around() {
        let v = music(); let rms = |a: f32, b: f32, e: usize| { let v = &v[(a * 48000.0) as usize..(b * 48000.0) as usize]; (v.iter().map(|x| x[e] * x[e]).sum::<f32>() / v.len() as f32).sqrt() };
        assert!(v.iter().flatten().all(|e| e.abs() <= 1.11)); assert!(rms(0.0, 0.5, 0) < 0.02 && rms(QUIET - 0.1, QUIET, 0) < 0.001);
        // left first, then right; and once around: right, then left
        assert!(rms(1.5, 1.8, 0) > 3.0 * rms(1.5, 1.8, 1) && rms(2.0, 2.2, 1) > 1.5 * rms(2.0, 2.2, 0)); assert!(rms(11.0, 11.4, 1) > 3.0 * rms(11.0, 11.4, 0) && rms(12.2, 12.7, 0) > 3.0 * rms(12.2, 12.7, 1));
        // where it comes and goes, the loudness moves softly: the loudest of 100 ms never falls by more than 14 dB in the next 100
        let loud: Vec<f32> = v.chunks(480).map(|c| c.iter().flatten().map(|e| e * e).sum::<f32>() / 960.0).collect(); let mean = |t: f32| { let i = (t * 100.0) as usize; 10.0 * (loud[i..i + 20].iter().sum::<f32>() / 20.0 + 1e-7).log10() };
        for (a, b) in [(9.4, 10.6), (15.2, 15.75), (END - 1.0, END - 0.35)] { let mut t = a; while t < b { assert!(mean(t) - mean(t + 0.1) < 14.0, "{t}: {} {}", mean(t), mean(t + 0.1)); t += 0.02; } }
        // after a skip it fades out as it was, and never by more than 2 percent of the level in a millisecond
        { let (mut a, mut b) = (Sound::new(), Sound::new()); let mut t = 0.0; while t < 7.0 { a.fill(t); b.fill(t); t += B as f32 / 48000.0; } let mut was = 1.0f32; for n in 0..8 { let (x, y) = (a.fill(t), b.fill(t + 9.0)); t += B as f32 / 48000.0; for k in (0..B - 48).step_by(48) { let i = (k..k + 48).max_by(|i, j| x[*i][0].abs().total_cmp(&x[*j][0].abs())).unwrap(); if x[i][0].abs() < 0.01 { continue; } let g = y[i][0] / x[i][0]; assert!(g <= was + 0.01 && was - g < 0.045, "{n} {k}: {was} {g}"); was = g; } } assert!(was < 0.02 && b.heard == 0.0); }
        // a skip: no step in the wave larger than in the music itself
        let step = |v: &[[f32; 2]]| v.windows(2).map(|w| (w[0][0] - w[1][0]).abs()).fold(0.0, f32::max); let most = step(&v);
        for (a, b) in [(3.0, 4.0), (5.3, 10.0), (12.0, 16.0), (14.0, 16.0), (22.0, 23.0), (26.6, 25.6), (1.0, 25.6)] { let mut s = Sound::new(); let mut o = vec![]; let mut t = 0.0; while t < b + 0.6 { let ask = if t < a { t } else { t - a + b }; o.extend(s.fill(ask)); t += B as f32 / 48000.0; } assert!(step(&o) <= most * 1.1 && o.iter().flatten().all(|e| e.abs() < 1.11)); }
    }
}
