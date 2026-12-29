//! Three ways to draw the spectrum on the 320x170 screen. One file next to spectrum.rs, no dependencies.
//! `Looks::update` once per picture after `Spectrum::update`, then `Looks::draw`.
use crate::spectrum::*;

pub const W: usize = 320;
pub const H: usize = 170;
pub type Rgb = [u8; 3];
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Look { Lines, Ring, Disc, /** The cover of the song, which is no spectrum: cover.rs in the app draws it, and here it is black. */ Cover }
pub const LOOKS: [Look; 3] = [Look::Lines, Look::Ring, Look::Disc];

/// Red, green and blue: every look is the same picture three times, a moment apart. Where all three meet
/// they make white; the colours show where the music has just moved.
const LAYER: [Rgb; 3] = [[255, 0, 0], [0, 255, 0], [0, 0, 255]];
/// Where the looks sit: the middle of the ring and of the disc, and the size of the disc and the lines.
pub const RING: (usize, usize) = (160, 78);
pub const DISC: (f32, f32) = (160.0, 80.0);
const DISC_SIZE: f32 = 370.0;
const LINES_TALL: f32 = 58.0;
/// Seconds between the layers.
const APART: f32 = 0.09;
/// The same between the layers of a wave in Lines: more makes the waves thicker.
const SPREAD: f32 = 0.055;

fn dim(c: Rgb, k: f32) -> Rgb { c.map(|v| (v as f32 * k) as u8) }
/// The brighter of what is there and what comes.
fn lit(px: &mut [Rgb], x: i32, y: i32, c: Rgb) { if (0..W as i32).contains(&x) && (0..H as i32).contains(&y) { let p = &mut px[y as usize * W + x as usize]; for i in 0..3 { p[i] = p[i].max(c[i]); } } }
/// A thin smooth line.
fn line(px: &mut [Rgb], a: (f32, f32), b: (f32, f32), c: Rgb) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let steep = dy.abs() > dx.abs();
    let (mut p, mut q) = if steep { ((a.1, a.0), (b.1, b.0)) } else { (a, b) };
    if p.0 > q.0 { std::mem::swap(&mut p, &mut q); }
    let k = if q.0 - p.0 < 1e-3 { 0.0 } else { (q.1 - p.1) / (q.0 - p.0) };
    for m in p.0.round() as i32..=q.0.round() as i32 {
        let v = p.1 + k * (m as f32 - p.0);
        let (n, f) = (v.floor() as i32, v - v.floor());
        for (o, k) in [(n, 1.0 - f), (n + 1, f)] { if k > 0.06 { let c = dim(c, k); if steep { lit(px, o, m, c) } else { lit(px, m, o, c) } } }
    }
}
fn triangle(px: &mut [Rgb], t: [(f32, f32); 3], c: Rgb) {
    let (top, end) = (t.iter().fold(f32::MAX, |m, p| m.min(p.1)), t.iter().fold(f32::MIN, |m, p| m.max(p.1)));
    for y in top.ceil() as i32..=end.floor() as i32 {
        let (mut l, mut r) = (f32::MAX, f32::MIN);
        for i in 0..3 { let (a, b) = (t[i], t[(i + 1) % 3]); let v = y as f32; if (a.1 <= v) != (b.1 <= v) { let x = a.0 + (b.0 - a.0) * (v - a.1) / (b.1 - a.1); l = l.min(x); r = r.max(x); } }
        for x in l.ceil() as i32..=(r.floor() as i32).min(W as i32) { lit(px, x, y, c); }
    }
}

const ROUND: usize = 1024;
/// The ring keeps a short past: its three layers are the same shape a moment apart.
const PAST: usize = 16;
/// Seconds of silence before the looks start to breathe.
const PAUSE: f32 = 0.6;
const BOX: usize = 168;
pub struct Looks { past: [[f32; 14]; PAST], waves: [[f32; LINES]; PAST], fine: [[f32; FINE]; PAST], ago: [f32; PAST], at: usize, spin: f32, polar: Vec<(u16, u16)>, quiet: f32, rest: f32, clock: f32,
    /// A song is loading: set it before `update`. The look then runs in a loop, instead of a text.
    pub busy: bool, /** How long it has been so, how much of the loop shows, and where in it. */ waited: f32, load: f32, run: f32 }
/// Seconds for one round of the loading loop, and how long a song may take before it starts.
const LOOP: f32 = 1.1; const SOON: f32 = 0.12;
/// A soft hill: 1 in the middle, 0 far away.
fn hill(x: f32, wide: f32) -> f32 { (-(x / wide) * (x / wide)).exp() }
impl Default for Looks { fn default() -> Self { Self::new() } }
impl Looks {
    pub fn new() -> Looks {
        let m = BOX as f32 / 2.0 - 0.5;
        // for every pixel around the middle: distance in 1/64 px, and direction
        let polar = (0..BOX * BOX).map(|i| { let (x, y) = ((i % BOX) as f32 - m, (i / BOX) as f32 - m); ((x.hypot(y) * 64.0) as u16, ((x.atan2(-y) / std::f32::consts::TAU + 1.0) * ROUND as f32) as u16 % ROUND as u16) }).collect();
        Looks { past: [[0.0; 14]; PAST], waves: [[0.0; LINES]; PAST], fine: [[0.0; FINE]; PAST], ago: [0.0; PAST], at: 0, spin: 0.0, polar, quiet: 0.0, rest: 0.0, clock: 0.0, busy: false, waited: 0.0, load: 0.0, run: 0.0 }
    }
    /// True when nothing plays and the picture only breathes: 15 pictures a second are enough then.
    pub fn idle(&self, s: &Spectrum) -> bool { s.idle() && self.quiet > PAUSE && !self.busy && self.load == 0.0 }
    pub fn update(&mut self, s: &Spectrum, dt: f32) {
        self.at = (self.at + 1) % PAST;
        // twelve soft points from the bars, plus the bass and the kick
        self.past[self.at] = std::array::from_fn(|i| if i < 12 { (s.bars[i * 2] + s.bars[i * 2 + 1]) / 2.0 } else if i == 12 { s.bass } else { s.kick });
        self.waves[self.at] = s.lines; self.fine[self.at] = s.fine;
        self.breathe(s, dt.clamp(0.0, 0.25));
        self.hurry(dt.clamp(0.0, 0.25));
        self.ago[self.at] = dt;
        self.spin = (self.spin + dt * 0.5 * s.bass).rem_euclid(std::f32::consts::TAU);
    }
    /// Without sound the looks don't freeze: after a moment they start to move slowly and stay small. The first
    /// sound takes over at once.
    fn breathe(&mut self, s: &Spectrum, dt: f32) {
        self.quiet = if s.idle() { (self.quiet + dt).min(60.0) } else { 0.0 };
        self.rest = if self.quiet > PAUSE { (self.rest + dt / 1.5).min(1.0) } else { (self.rest - dt / 0.2).max(0.0) };
        if self.rest == 0.0 { return; }
        // all speeds are whole parts of one long round, so the clock can start again without a jump
        self.clock = (self.clock + dt).rem_euclid(20.0 * std::f32::consts::PI);
        let (t, r) = (self.clock, self.rest * self.rest * (3.0 - 2.0 * self.rest));
        for (i, v) in self.past[self.at].iter_mut().enumerate() {
            let i = i as f32;
            *v = v.max(r * if i < 12.0 { 0.2 + 0.09 * (0.62 * i - 1.3 * t).sin() + 0.05 * (1.1 * i + 0.8 * t).sin() } else if i < 13.0 { 0.25 + 0.2 * (0.9 * t).sin() } else { 0.0 });
        }
        for (n, v) in self.waves[self.at].iter_mut().enumerate() { *v = v.max(r * (0.26 - 0.03 * n as f32 + 0.09 * (0.7 * t + 2.1 * n as f32).sin())); }
        for (i, v) in self.fine[self.at].iter_mut().enumerate() { let a = i as f32 / FINE as f32 * std::f32::consts::TAU; *v = v.max(r * (0.17 + 0.09 * (1.5 * a - 1.4 * t).sin() + 0.05 * (4.0 * a + 0.9 * t).sin())); }
        self.spin = (self.spin + dt * 0.12 * r).rem_euclid(std::f32::consts::TAU);
    }
    /// The loading loop. Ring: it opens and closes, one colour after the other. Disc: a wave runs from the back to the front on both sides.
    /// Lines: a knot runs from left to right. A song that is there at once shows nothing of it.
    fn hurry(&mut self, dt: f32) {
        self.waited = if self.busy { self.waited + dt } else { 0.0 };
        self.load = if self.waited > SOON { (self.load + dt / 0.15).min(1.0) } else if self.busy { self.load } else { (self.load - dt / 0.2).max(0.0) };
        if self.load == 0.0 { self.run = 0.0; return; }
        self.run = (self.run + dt / LOOP).fract();
        let k = self.loop_part();
        for v in &mut self.waves[self.at] { *v += (0.8 - *v) * k; }
        let mid = 1.5 * self.run - 0.25;
        for (i, v) in self.fine[self.at].iter_mut().enumerate() { let to = 0.03 + 0.62 * hill(i as f32 / FINE as f32 - mid, 0.13); *v += (to - *v) * k; }
    }
    fn loop_part(&self) -> f32 { self.load * self.load * (3.0 - 2.0 * self.load) }
    /// How tall the waves of Lines are at `u`, `ago` seconds ago: all of them, or only where the knot is.
    fn knot(&self, u: f32, ago: f32) -> f32 { let k = self.loop_part(); if k == 0.0 { 1.0 } else { 1.0 - k + k * hill(u - 3.0 * (self.run - ago / LOOP).rem_euclid(1.0) + 1.5, 0.34) } }
    /// Where the past of `secs` ago is kept, the next older one, and how far between them.
    fn then(&self, secs: f32) -> (usize, usize, f32) {
        let (mut i, mut t) = (self.at, 0.0);
        for _ in 0..PAST - 2 { if t + self.ago[i] > secs { break; } t += self.ago[i]; i = (i + PAST - 1) % PAST; }
        (i, (i + PAST - 1) % PAST, ((secs - t) / self.ago[i].max(1e-3)).clamp(0.0, 1.0))
    }
    /// A row of values as it was, smooth between two pictures.
    fn was<const N: usize>(&self, of: &[[f32; N]; PAST], secs: f32) -> [f32; N] { let (a, b, k) = self.then(secs); std::array::from_fn(|i| of[a][i] + (of[b][i] - of[a][i]) * k) }
    /// Fills the whole picture.
    pub fn draw(&self, px: &mut [Rgb], look: Look, s: &Spectrum) {
        assert!(px.len() == W * H);
        px.fill([0; 3]);
        match look { Look::Lines => self.lines(px, s), Look::Disc => self.disc(px, s), Look::Ring => return self.ring(px), Look::Cover => return }
        // no grey: where all three layers meet it is white, and a faint trace of all three is nothing
        for p in px.iter_mut() { let m = p[0].min(p[1]).min(p[2]); if m >= 120 { *p = [255; 3]; } else if m > 0 { *p = p.map(|v| v - m); } }
    }
    /// The three layers of the ring: inner and outer edge all the way round, in 1/64 pixels.
    fn edges(&self) -> [[(u16, u16); ROUND]; 3] {
        let mut edge = [[(0u16, 0u16); ROUND]; 3];
        for (k, edge) in edge.iter_mut().enumerate() {
            let p = self.was(&self.past, 0.07 * k as f32);
            let mean = p[..12].iter().sum::<f32>() / 12.0;
            let base = 50.0 + 7.0 * p[12] + 3.0 * p[13];
            let bump = |a: f32| {
                // the row of points runs down both sides, bass first
                let a = a.rem_euclid(1.0); let v = (if a > 0.5 { 1.0 - a } else { a }) * 2.0 * 11.0;
                let (i, t) = ((v as usize).min(10), v - (v as usize).min(10) as f32); let t = t * t * (3.0 - 2.0 * t);
                p[i] + (p[i + 1] - p[i]) * t
            };
            let shift = self.spin / std::f32::consts::TAU + (k as f32 - 1.0) * 0.022;
            // while a song loads: a plain circle that opens and closes
            let (q, pulse) = (self.loop_part(), 53.5 - 7.5 * (std::f32::consts::TAU * (self.run - 0.09 * k as f32)).cos());
            for (i, e) in edge.iter_mut().enumerate() {
                let a = i as f32 / ROUND as f32 + shift;
                let (i, o) = (base - 6.0 - 5.0 * (bump(a + 0.5) - mean), base + 2.0 * mean + 36.0 * (bump(a) - mean));
                // loud peaks bend softly before they reach the edge of the screen
                let o = if o > 64.0 { 64.0 + 10.0 * ((o - 64.0) / 10.0).tanh() } else { o };
                let (i, o) = (i + (pulse - 2.6 - i) * q, o + (pulse + 2.6 - o) * q);
                let i = i.min(68.0); *e = ((i * 64.0) as u16, (o.max(i + 3.0) * 64.0) as u16);
            }
        }
        edge
    }
    /// The ring anywhere and in any size (1: as on the player), added to what is there. For the menu, where half of
    /// it stands at the edge of the screen, and for the way there.
    pub fn ring_at(&self, px: &mut [Rgb], (cx, cy): (f32, f32), size: f32) {
        assert!(px.len() == W * H);
        if !(size > 0.01 && cx.is_finite() && cy.is_finite()) { return; }
        let edge = self.edges();
        let (low, high) = edge.iter().flatten().fold((u16::MAX, 0), |(l, h), e| (l.min(e.0), h.max(e.1)));
        let (low, high) = (low as f32 / 64.0 * size - 1.0, high as f32 / 64.0 * size + 1.0);
        for y in (cy - high).max(0.0) as usize..((cy + high).max(0.0) as usize + 1).min(H) {
            for x in (cx - high).max(0.0) as usize..((cx + high).max(0.0) as usize + 1).min(W) {
                let (dx, dy) = (x as f32 - cx, y as f32 - cy); let r = dx.hypot(dy);
                if r < low || r > high { continue; }
                let a = ((dx.atan2(-dy) / std::f32::consts::TAU + 1.0) * ROUND as f32) as usize % ROUND;
                let o = &mut px[y * W + x];
                for (e, o) in edge.iter().zip(o) { let (i, u) = (e[a].0 as f32 / 64.0 * size, e[a].1 as f32 / 64.0 * size); *o = (*o).max(((r - i + 0.5).min(u - r + 0.5).clamp(0.0, 1.0) * 255.0) as u8); }
            }
        }
    }
    fn ring(&self, px: &mut [Rgb]) {
        let edge = self.edges();
        let x0 = RING.0 - BOX / 2;
        let (low, high) = edge.iter().flatten().fold((u16::MAX, 0), |(l, h), e| (l.min(e.0), h.max(e.1)));
        for (row, o) in self.polar.chunks_exact(BOX).skip(BOX / 2 - RING.1).zip(px.chunks_exact_mut(W)) {
            for (&(r, a), o) in row.iter().zip(&mut o[x0..]) {
                if r + 32 < low || r > high + 32 { continue; }
                *o = edge.each_ref().map(|e| { let (i, u) = e[a as usize]; ((r as i32 + 32 - i as i32).min(u as i32 + 32 - r as i32).clamp(0, 64) * 255 / 64) as u8 });
            }
        }
    }
}
/// A point of the disc on the screen: distance from the middle, direction, height.
fn at(r: f32, (x, z): (f32, f32), up: f32) -> (f32, f32) {
    // sine and cosine of the tilt, 24 degrees
    const S: f32 = 0.40776; const C: f32 = 0.91309;
    let k = DISC_SIZE / (3.0 - r * z * C - up * S); (DISC.0 + r * x * k, DISC.1 - (up * C - r * z * S) * k)
}
/// A thick line along `f`, which gives the height for every column.
fn ribbon(px: &mut [Rgb], c: Rgb, half: f32, f: impl Fn(f32) -> f32) {
    let mut was = f32::NAN;
    for x in 0..W {
        let y = 85.0 - LINES_TALL * f(x as f32 / 159.5 - 1.0);
        let q = if was.is_nan() { y } else { was }; was = y;
        // as thick on a slope as on the flat
        let t = half * (1.0 + (y - q) * (y - q)).sqrt().min(2.2); let m = (q + y) / 2.0;
        let (a, b) = (m - t, m + t);
        for j in a.floor() as i32..b.ceil() as i32 { lit(px, x as i32, j, dim(c, (b.min(j as f32 + 1.0) - a.max(j as f32)).clamp(0.0, 1.0))); }
    }
}
impl Looks {
    /// A wave each for bass, middle and treble, made of the three layers: white where it rests, parting into
    /// colours as it moves.
    fn lines(&self, px: &mut [Rgb], s: &Spectrum) {
        for n in 0..LINES {
            // the body: a soft fill across all the layers, so the wave is thick while its lines are thin
            let then: [(f32, f32); 5] = std::array::from_fn(|k| { let ago = SPREAD * k as f32 / 2.0; (self.was(&self.waves, ago)[n], ago) });
            for x in 0..W {
                let u = x as f32 / 159.5 - 1.0;
                let y = then.map(|(v, ago)| 85.0 - LINES_TALL * self.knot(u, ago) * s.wave_was(n, u, v, ago));
                for (k, c) in LAYER.into_iter().enumerate() {
                    // each layer fills its own stretch, and they overlap in the middle
                    let part = &y[k..k + 3];
                    let (a, b) = part.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
                    for j in a.round() as i32..b.round() as i32 { lit(px, x as i32, j, dim(c, 0.62)); }
                }
            }
            for (k, c) in LAYER.into_iter().enumerate() {
                let ago = SPREAD * k as f32; let v = self.was(&self.waves, ago)[n];
                ribbon(px, c, 0.75 + 0.35 * v, |u| self.knot(u, ago) * s.wave_was(n, u, v, ago));
            }
        }
    }
    /// A tilted circle of spikes, white with colour at the edges, flat in silence. The bass is
    /// at the back, the treble in front, the same on both sides.
    fn disc(&self, px: &mut [Rgb], s: &Spectrum) {
        const SPOKES: usize = FINE;
        let past: [[f32; FINE]; 3] = std::array::from_fn(|k| self.was(&self.fine, APART * k as f32));
        let (mid, wide) = (0.56 + 0.03 * s.bass + 0.02 * s.kick, 0.06);
        for i in 0..SPOKES {
            let m = (i as f32 + 0.5) / SPOKES as f32;
            let j = i.min(SPOKES - 1 - i);
            let d = { let (x, z) = (m * std::f32::consts::TAU).sin_cos(); (x, -z) };
            for (k, c) in LAYER.into_iter().enumerate() {
                let h = past[k][j * 2].max(past[k][j * 2 + 1]);
                // like the ring: colour only where the music moves, and a thin edge outwards
                let r = mid + (k as f32 - 1.0) * 0.022;
                let (l, p, q) = (at(r - wide, d, 0.0), at(r, d, h * 0.44), at(r + wide, d, 0.0));
                triangle(px, [l, p, q], c); line(px, l, p, c); line(px, p, q, c);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loading_runs_in_a_loop_and_ends() {
        let (s, dt) = (Spectrum::new(), 1.0 / 30.0); let (mut a, mut b) = (Looks::new(), Looks::new()); b.busy = true;
        let mut p = [vec![[0u8; 3]; W * H], vec![[0u8; 3]; W * H]];
        // a song that is there at once shows nothing of it
        for _ in 0..3 { a.update(&s, dt); b.update(&s, dt); for l in LOOKS { a.draw(&mut p[0], l, &s); b.draw(&mut p[1], l, &s); assert!(p[0] == p[1]); } }
        for _ in 0..40 { b.update(&s, dt); assert!(!b.idle(&s)); }
        for l in LOOKS { b.draw(&mut p[0], l, &s); for _ in 0..8 { b.update(&s, dt); } b.draw(&mut p[1], l, &s); assert!(p[0] != p[1]); }
        b.busy = false; for _ in 0..60 { b.update(&s, dt); } assert!(b.idle(&s));
    }
    #[test]
    fn every_look_draws_and_settles() {
        let (mut s, mut l, mut px) = (Spectrum::new(), Looks::new(), vec![[9u8; 3]; W * H]);
        for full in [1.0f32, 0.0] {
            s.bars = [full; BARS]; s.caps = s.bars; s.fine = [full; FINE]; s.lines = [full; LINES]; s.fine = [full; FINE]; (s.bass, s.kick) = (full, full);
            for _ in 0..PAST { l.update(&s, 0.033); }
            assert!(!l.idle(&s));
            for k in LOOKS {
                l.draw(&mut px, k, &s);
                assert!(px.iter().any(|p| *p != [0; 3]), "{k:?}");
                // nothing runs off the picture
                if k != Look::Lines { for y in 0..H { assert!(px[y * W] == [0; 3] && px[y * W + W - 1] == [0; 3], "{k:?}"); } }
                assert!(px[..W].iter().all(|p| *p == [0; 3]) && px[W * (H - 1)..].iter().all(|p| *p == [0; 3]), "{k:?} {full}");
            }
        }
    }
    #[test]
    fn a_long_break_does_no_harm() {
        let (tap, mut s, mut l, mut px, mut r) = (Tap::default(), Spectrum::new(), Looks::new(), vec![[0u8; 3]; W * H], 1u32);
        let mut play = |tap: &Tap| for _ in 0..3 { tap.push(&std::array::from_fn::<[f32; 2], 512, _>(|_| { r ^= r << 13; r ^= r >> 17; r ^= r << 5; [r as f32 / u32::MAX as f32 - 0.5; 2] })); };
        for dt in std::iter::repeat_n(0.032, 60).chain([60.0, 3600.0, 0.0]).chain(std::iter::repeat_n(0.032, 30)) {
            // the sound went on while the screen was off
            for _ in 0..if dt > 1.0 { 200 } else { 1 } { play(&tap); }
            s.update(&tap, 512, dt); l.update(&s, dt);
            assert!(s.bars.iter().chain(&s.caps).chain(&s.fine).chain(&s.lines).chain([&s.bass, &s.kick]).all(|v| (0.0..=1.0).contains(v)), "{dt} {:?}", s.bars);
            assert!(s.phase.iter().all(|v| v.is_finite()));
            for k in LOOKS { l.draw(&mut px, k, &s); assert!(px.iter().any(|p| *p != [0; 3])); }
        }
        // back to normal at once
        assert!(s.bars.iter().sum::<f32>() > 2.0, "{:?}", s.bars);
    }
    #[test]
    fn it_breathes_in_silence_and_gives_way_to_sound() {
        let (mut s, mut l) = (Spectrum::new(), Looks::new());
        let shot = |l: &Looks, s: &Spectrum| LOOKS.map(|k| { let mut px = vec![[0u8; 3]; W * H]; l.draw(&mut px, k, s); px });
        let flat = shot(&l, &s);
        for _ in 0..8 { l.update(&s, 0.066); }
        assert!(shot(&l, &s) == flat && !l.idle(&s));
        for _ in 0..60 { l.update(&s, 0.066); }
        assert!(l.idle(&s));
        let mut last = shot(&l, &s);
        for _ in 0..1200 {
            for _ in 0..3 { l.update(&s, 0.066); }
            assert!(l.past[l.at].iter().chain(&l.waves[l.at]).chain(&l.fine[l.at]).all(|v| (0.0..0.5).contains(v)));
            let now = shot(&l, &s);
            for (a, b) in now.iter().zip(&last) { assert!(a != b); }
            last = now;
        }
        s.bars = [0.7; BARS];
        for _ in 0..8 { l.update(&s, 0.033); }
        assert!(!l.idle(&s) && l.rest == 0.0);
    }
    #[test]
    fn the_ring_goes_anywhere() {
        let (mut s, mut l) = (Spectrum::new(), Looks::new());
        s.bars = std::array::from_fn(|i| 0.9 - 0.03 * i as f32); (s.bass, s.kick) = (0.8, 0.5);
        for _ in 0..PAST { l.update(&s, 0.033); }
        // in its own place it is the ring of the player, apart from the finer edge
        let (mut a, mut b) = (vec![[0u8; 3]; W * H], vec![[0u8; 3]; W * H]);
        l.draw(&mut a, Look::Ring, &s); l.ring_at(&mut b, (RING.0 as f32 - 0.5, RING.1 as f32 - 0.5), 1.0);
        let far = a.iter().flatten().zip(b.iter().flatten()).filter(|(a, b)| a.abs_diff(**b) > 100).count();
        assert!(far < 60, "{far}");
        // half outside, far outside, tiny, huge, and what was there stays
        for (at, size) in [((0.0, 85.0), 1.35), ((-500.0, 900.0), 1.0), ((160.0, 85.0), 0.02), ((160.0, 85.0), 9.0), ((f32::NAN, 0.0), 1.0)] {
            let mut c = vec![[7u8; 3]; W * H]; l.ring_at(&mut c, at, size); assert!(c.iter().flatten().all(|v| *v >= 7));
            if size == 1.35 { assert!(c.iter().filter(|p| **p == [255; 3]).count() > 500 && c[85 * W + 150] == [7; 3]); }
        }
    }
}
