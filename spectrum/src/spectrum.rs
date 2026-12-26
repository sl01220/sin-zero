//! The spectrum of what is being heard. One file, no dependencies.
//!
//! The sound thread only copies samples into `Tap`. All the maths runs on the screen thread, once per
//! picture, in `Spectrum::update`. The player writes sound before it is heard, so the windows can be
//! centred on the moment that is heard now, with some of the future in them: hits land on the beat.
//!
//! Bass has its own part: `BASS` bars with a finer look at the frequencies (3 kHz copy of the sound), and
//! their height follows a quick loudness meter, so a kick is both sharp in pitch and sharp in time.
use std::sync::atomic::{AtomicU64, Ordering::{Acquire, Relaxed, Release}};

pub const BASS: usize = 8;
pub const REST: usize = 16;
pub const BARS: usize = BASS + REST;
/// Bars of the fine row: each bar in four.
pub const FINE: usize = BARS * 4;
/// The mirrored picture: bar 0 (the deepest) in the middle, the treble at both ends.
pub const COLUMNS: usize = BARS * 2 - 1;
pub fn column(c: usize) -> usize { c.abs_diff(BARS - 1) }
/// The line picture: one line for each of these groups of bars, deep to high.
pub const LINES: usize = 3;
const GROUP: [(usize, usize); LINES] = [(0, 7), (7, 15), (15, 24)];
/// Each line's height, waves across half the screen, and speed.
const WAVE: [(f32, f32, f32); LINES] = [(1.0, 1.5, 2.8), (0.82, 2.3, -3.7), (0.62, 3.3, 4.9)];
/// How fast a line runs at this level.
fn turn(line: usize, level: f32) -> f32 { WAVE[line].2 * 2.2 * (0.4 + level) }
/// How low the outer bars stay next to the middle one.
const EDGE: f32 = 0.38;
/// Where the bass part starts, where it hands over, and the end, in Hz.
pub const LOW: f32 = 32.0;
pub const SPLIT: f32 = 160.0;
pub const HIGH: f32 = 16000.0;

const RATE: f32 = 48000.0;
const RING: usize = 16384;
const N: usize = 2048;
/// The slow copy: every 16th sample, 128 ms of it at a time, padded to 1024 for a smooth curve.
const STEP: usize = 16;
const LRING: usize = 1024;
const LWIN: usize = 384;
const LN: usize = 1024;
/// Bars that end below this use the slow copy.
const CROSS: f32 = 420.0;
/// dB from the bottom of a bar to its top, and the tilt for each octave below and above 1 kHz:
/// music gets thinner up there. Only for the look; `db` stays as measured.
const RANGE: f32 = 36.0;
const TILT: [f32; 2] = [1.0, 3.0];

type C = (f32, f32);

/// The last third of a second of sound, written by the sound thread without ever waiting.
pub struct Tap { buf: Box<[AtomicU64]>, n: AtomicU64 }
impl Default for Tap { fn default() -> Tap { Tap { buf: (0..RING).map(|_| AtomicU64::new(0)).collect(), n: AtomicU64::new(0) } } }
impl Tap {
    pub fn push(&self, x: &[[f32; 2]]) {
        let n = self.n.load(Relaxed);
        for (i, v) in x.iter().enumerate() { self.buf[(n as usize + i) % RING].store((v[0].to_bits() as u64) << 32 | v[1].to_bits() as u64, Relaxed); }
        self.n.store(n + x.len() as u64, Release);
    }
    fn get(&self, i: i64) -> [f32; 2] {
        if i < 0 { return [0.0; 2]; }
        let v = self.buf[i as usize % RING].load(Relaxed);
        [f32::from_bits((v >> 32) as u32), f32::from_bits(v as u32)]
    }
}

#[derive(Clone, Copy, Default)]
struct Biquad { b: [f32; 3], a: [f32; 2], s: [[f32; 2]; 2] }
impl Biquad {
    fn low(f: f32, rate: f32, q: f32) -> Biquad {
        let (s, c) = (std::f32::consts::TAU * f / rate).sin_cos();
        let al = s / (2.0 * q); let a0 = 1.0 + al;
        Biquad { b: [(1.0 - c) / 2.0 / a0, (1.0 - c) / a0, (1.0 - c) / 2.0 / a0], a: [-2.0 * c / a0, (1.0 - al) / a0], s: [[0.0; 2]; 2] }
    }
    fn run(&mut self, x: [f32; 2]) -> [f32; 2] {
        std::array::from_fn(|e| {
            let y = self.b[0] * x[e] + self.s[0][e];
            self.s[0][e] = self.b[1] * x[e] - self.a[0] * y + self.s[1][e];
            self.s[1][e] = self.b[2] * x[e] - self.a[1] * y;
            y
        })
    }
}

/// What to draw. Everything is 0 to 1 except `db`.
#[derive(Clone)]
pub struct Spectrum {
    /// Bar heights, bass first: `bars[..BASS]` is the bass part. Every bar is lifted towards the loudest one by
    /// what it lacks on average, then the row slopes down to the treble, so the middle of the mirror is the top.
    pub bars: [f32; BARS],
    /// The small caps that stay up for a moment.
    pub caps: [f32; BARS],
    /// How loud the bass is as a whole, and a flash on every kick.
    pub bass: f32, pub kick: f32,
    /// Four times as many bars without the slope or the smoothing between neighbours, for spiky pictures.
    pub fine: [f32; FINE],
    /// How strong each line is now, and where its wave has got to; `wave` turns them into a curve.
    pub lines: [f32; LINES], pub phase: [f32; LINES],
    /// Measured level of each bar: 0 dB is a full-scale sine. No smoothing, no lift, no auto level.
    pub db: [f32; BARS],
    fine_db: [f32; FINE], fine_fall: [f32; FINE], line_fall: [f32; LINES], own: [f32; BARS],
    fall: [f32; BARS], hold: [f32; BARS], drop: [f32; BARS], bass_fall: f32,
    edge: [(f32, f32); BARS],
    tw: Vec<C>, win: Vec<f32>, lwin: Vec<f32>,
    z: Vec<C>,
    aa: [Biquad; 3], deep: [Biquad; 2],
    slow: Vec<[f32; 2]>, power: Vec<f32>, eaten: i64,
    pos: f64, top: f32, armed: bool,
}
impl Default for Spectrum { fn default() -> Self { Self::new() } }
impl Spectrum {
    pub fn new() -> Spectrum {
        let hann = |n: usize| -> Vec<f32> { (0..n).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * (i as f32 + 0.5) / n as f32).cos()).collect() };
        let edge = std::array::from_fn(|i| if i < BASS {
            let r = SPLIT / LOW; (LOW * r.powf(i as f32 / BASS as f32), LOW * r.powf((i + 1) as f32 / BASS as f32))
        } else {
            let (r, k) = (HIGH / SPLIT, (i - BASS) as f32); (SPLIT * r.powf(k / REST as f32), SPLIT * r.powf((k + 1.0) / REST as f32))
        });
        Spectrum {
            bars: [0.0; BARS], caps: [0.0; BARS], bass: 0.0, kick: 0.0, fine: [0.0; FINE], fine_db: [-120.0; FINE], fine_fall: [0.0; FINE], lines: [0.0; LINES], phase: [0.0, 1.0, 2.0], db: [-120.0; BARS],
            line_fall: [0.0; LINES], own: [-30.0; BARS],
            fall: [0.0; BARS], hold: [0.0; BARS], drop: [0.0; BARS], bass_fall: 0.0, edge,
            tw: (0..N / 2).map(|k| { let (s, c) = (std::f64::consts::TAU * k as f64 / N as f64).sin_cos(); (c as f32, -s as f32) }).collect(),
            win: hann(N), lwin: hann(LWIN), z: vec![(0.0, 0.0); N],
            // 6th order Butterworth at 700 Hz before keeping every 16th sample, 4th order at 160 Hz for the kick meter
            aa: [0.51764, 0.70711, 1.93185].map(|q| Biquad::low(700.0, RATE, q)),
            deep: [0.54120, 1.30656].map(|q| Biquad::low(160.0, RATE / STEP as f32, q)),
            slow: vec![[0.0; 2]; LRING], power: vec![0.0; LRING], eaten: 0, pos: 0.0, top: -30.0, armed: true,
        }
    }
    /// Nothing left to move: no need to draw again until sound comes back.
    pub fn idle(&self) -> bool { self.kick == 0.0 && self.bass == 0.0 && self.lines.iter().all(|v| *v == 0.0) && self.bars.iter().chain(&self.caps).chain(&self.fine).all(|v| *v == 0.0) }
    /// The frequencies of a bar, for labels.
    pub fn range(&self, bar: usize) -> (f32, f32) { self.edge[bar] }

    /// Once per picture. `ahead`: how many samples are written but not heard yet; `dt`: seconds since the last call.
    pub fn update(&mut self, tap: &Tap, ahead: usize, dt: f32) {
        let dt = dt.clamp(0.001, 0.25);
        let n = tap.n.load(Acquire) as i64;
        // sound is written in blocks: follow an even clock and only lean towards the real count
        let want = (n - ahead as i64) as f64;
        self.pos += (dt * RATE) as f64;
        let off = want - self.pos;
        self.pos += if off.abs() > 4096.0 { off } else { off * 0.1 };
        let now = (self.pos as i64).min(n);
        self.eat(tap, n);

        let lo = self.low_bars(now);
        self.high_bars(tap, now.min(n - N as i64 / 2));

        // the level that reaches the top follows the music: up fast, down 1.5 dB a second
        let lift = |i: usize| { let o = ((self.edge[i].0 * self.edge[i].1).sqrt() / 1000.0).log2(); o * TILT[(o > 0.0) as usize] } - 10.0 * (self.edge[i].1 / self.edge[i].0).log2().log10();
        let mut seen: [f32; BARS] = std::array::from_fn(|i| self.db[i] + lift(i));
        let most = seen.iter().fold(-120f32, |a, &b| a.max(b));
        if most > self.top { self.top += (most - self.top) * (1.0 - (-dt / 0.06).exp()); } else { self.top = (self.top - 1.5 * dt).max(most).max(-48.0); }

        let raw = seen;
        for i in 0..BARS {
            let o = &mut self.own[i];
            if seen[i] > *o { *o += (seen[i] - *o) * (1.0 - (-dt / 0.06).exp()); } else { *o = (*o - 1.5 * dt).max(seen[i]).max(-70.0); }
            seen[i] += (self.top - *o).clamp(0.0, 20.0);
        }
        let height = |db: f32, top: f32| ((db - top) / RANGE + 1.0).clamp(0.0, 1.0).powf(2.4);
        for (k, (a, b)) in GROUP.into_iter().enumerate() {
            let v = seen[a..b].iter().map(|s| height(*s, self.top)).sum::<f32>() / (b - a) as f32;
            glide(&mut self.lines[k], &mut self.line_fall[k], v, dt, 8.0);
            // twenty half turns: both waves of the line are back at their start
            self.phase[k] = (self.phase[k] + turn(k, self.lines[k]) * dt).rem_euclid(20.0 * std::f32::consts::PI);
        }
        for i in 0..BARS {
            let slope = EDGE + (1.0 - EDGE) * (0.5 + 0.5 * (std::f32::consts::PI * i as f32 / BARS as f32).cos());
            // a little of both neighbours, so the row reads as one shape; the middle bar has the same one twice
            let near = (height(seen[i.abs_diff(1).min(BARS - 1)], self.top) + height(seen[(i + 1).min(BARS - 1)], self.top)) / 2.0;
            let v = (0.6 * height(seen[i], self.top) + 0.4 * near) * slope;
            glide(&mut self.bars[i], &mut self.fall[i], v, dt, if i < BASS { 11.0 } else { 9.0 });
            if self.bars[i] >= self.caps[i] { self.caps[i] = self.bars[i]; self.hold[i] = 0.25; self.drop[i] = 0.0; }
            else if self.hold[i] > 0.0 { self.hold[i] -= dt; }
            else { glide(&mut self.caps[i], &mut self.drop[i], self.bars[i], dt, 7.0); self.caps[i] = self.caps[i].max(self.bars[i]); }
        }
        for i in 0..FINE {
            // a quarter of a bar holds a quarter of its power; what sticks out of its bar is shown stronger
            let d = self.fine_db[i] + 6.0 - self.db[i / 4];
            let v = height(raw[i / 4] + (seen[i / 4] - raw[i / 4]) * 0.8 + if d > 0.0 { d * 1.5 } else { d * 2.0 }, self.top).powf(1.3);
            glide(&mut self.fine[i], &mut self.fine_fall[i], v, dt, 10.0);
        }
        // the whole bass, and its kicks: a jump of 5 dB within 40 ms, near the loudest there is
        let b = seen[..BASS].iter().fold(-120f32, |a, &b| a.max(b));
        glide(&mut self.bass, &mut self.bass_fall, height(b, self.top), dt, 11.0);
        let jump = lo.0 - lo.1;
        self.kick *= (-dt / 0.11).exp();
        if self.kick < 0.004 { self.kick = 0.0; }
        if self.armed && jump > 5.0 && b > self.top - 12.0 { self.kick = 1.0; self.armed = false; }
        if jump < 2.0 { self.armed = true; }
    }

    /// Height of a line, -1 to 1, at `u`: -1 is the left end, 0 the middle, 1 the right end. The strength is
    /// measured; the wave itself is drawn, not the real waveform. Always flat at both ends.
    pub fn wave(&self, line: usize, u: f32) -> f32 {
        self.wave_was(line, u, self.lines[line], 0.0)
    }
    /// The same `ago` seconds earlier, when the line's level was `level`.
    pub fn wave_was(&self, line: usize, u: f32, level: f32, ago: f32) -> f32 {
        let ((h, n, _), p, t) = (WAVE[line], self.phase[line] - turn(line, level) * ago, std::f32::consts::TAU);
        let e = (1.0 - u * u).max(0.0);
        level * h * e * e * (0.74 * (t * n * u - p).sin() + 0.26 * (t * n * 1.6 * u + 0.7 * p).sin())
    }
    /// New samples into the slow copy.
    fn eat(&mut self, tap: &Tap, n: i64) {
        if n - self.eaten > (RING - 1024) as i64 { self.eaten = (n - (RING - 1024) as i64) / STEP as i64 * STEP as i64; }
        while self.eaten + STEP as i64 <= n {
            let mut v = [0.0; 2];
            for i in 0..STEP as i64 { v = tap.get(self.eaten + i); for f in &mut self.aa { v = f.run(v); } }
            // keeps the filters out of the very slow tiny-number maths in silence
            for f in self.aa.iter_mut().chain(&mut self.deep) { for s in f.s.iter_mut().flatten() { if s.abs() < 1e-15 { *s = 0.0; } } }
            let at = (self.eaten / STEP as i64) as usize % LRING;
            self.slow[at] = v;
            for f in &mut self.deep { v = f.run(v); }
            self.power[at] = (v[0] * v[0] + v[1] * v[1]) / 2.0;
            self.eaten += STEP as i64;
        }
    }
    /// Bars from the slow copy; returns the quick bass level now and 40 ms ago, in dB.
    fn low_bars(&mut self, now: i64) -> (f32, f32) {
        let last = self.eaten / STEP as i64;
        let mid = now / STEP as i64;
        let start = (mid - LWIN as i64 / 2).min(last - LWIN as i64);
        let at = |i: i64| i.rem_euclid(LRING as i64) as usize;
        for i in 0..LN { self.z[i] = if i < LWIN { let (v, w) = (self.slow[at(start + i as i64)], self.lwin[i]); (v[0] * w, v[1] * w) } else { (0.0, 0.0) }; }
        fft(&mut self.z[..LN], &self.tw);
        let norm = 4.0 / (LN as f32 * self.lwin.iter().map(|w| w * w).sum::<f32>());
        // loudness right now (27 ms) against the whole window: gives the bass bars their timing back
        let quick = |c: i64| { let (mut s, mut k) = (1e-12, 0.0); for j in -40..=40i64 { if c + j < last { let w = 0.5 + 0.5 * (std::f32::consts::PI * j as f32 / 41.0).cos(); s += self.power[at(c + j)] * w; k += w; } } s / f32::max(k, 1.0) };
        let (q, p) = (quick(mid), quick(mid - 120));
        let (mut whole, mut k) = (1e-12, 0.0);
        for i in 0..LWIN { let w = self.lwin[i] * self.lwin[i]; whole += self.power[at(start + i as i64)] * w; k += w; }
        let shape = (q / (whole / k)).clamp(0.02, 4.0);
        for i in 0..BARS {
            if self.edge[i].1 > CROSS { break; }
            let e = band(&self.z[..LN], self.edge[i], RATE / STEP as f32 / LN as f32) * norm;
            // fades out over the first bars after the bass
            let mix = if i < BASS { 1.0 } else { (1.0 - (i - BASS + 1) as f32 / 4.0).max(0.0) };
            self.db[i] = 10.0 * (e * shape.powf(mix)).max(1e-12).log10();
            for (k, r) in quarters(self.edge[i]).into_iter().enumerate() { self.fine_db[i * 4 + k] = 10.0 * (band(&self.z[..LN], r, RATE / STEP as f32 / LN as f32) * norm * shape.powf(mix)).max(1e-12).log10(); }
        }
        (10.0 * q.log10(), 10.0 * p.log10())
    }
    fn high_bars(&mut self, tap: &Tap, mid: i64) {
        for i in 0..N { let (v, w) = (tap.get(mid - N as i64 / 2 + i as i64), self.win[i]); self.z[i] = (v[0] * w, v[1] * w); }
        fft(&mut self.z, &self.tw);
        let norm = 4.0 / (N as f32 * N as f32 * 0.375);
        for i in 0..BARS { if self.edge[i].1 > CROSS {
            let e = quarters(self.edge[i]).map(|r| band(&self.z, r, RATE / N as f32) * norm);
            self.db[i] = 10.0 * e.iter().sum::<f32>().max(1e-12).log10();
            for k in 0..4 { self.fine_db[i * 4 + k] = 10.0 * e[k].max(1e-12).log10(); }
        } }
    }
}

/// Up almost at once. Down on a soft spring that never bounces: it lets go gently, moves, and slows down
/// again before it arrives. The exact answer for any `dt`, so it falls the same at every picture rate.
fn glide(v: &mut f32, speed: &mut f32, to: f32, dt: f32, spring: f32) {
    if to >= *v { *v += (to - *v) * (1.0 - (-dt / 0.014).exp()); *speed = 0.0; }
    else {
        let (x, e) = (*v - to, (-spring * dt).exp());
        let m = (*speed + spring * x) * dt;
        *speed = (*speed - spring * m) * e;
        *v = to + (x + m) * e;
        if *v < to { *v = to; *speed = 0.0; }
    }
    if to < 0.003 && *v < 0.003 { *v = 0.0; *speed = 0.0; }
}
fn quarters((a, b): (f32, f32)) -> [(f32, f32); 4] { let q = (b / a).sqrt().sqrt(); let m = [a, a * q, a * q * q, a * q * q * q, b]; std::array::from_fn(|k| (m[k], m[k + 1])) }
/// Power between two frequencies; bins on the border count for the part that is inside.
/// Left went in as the real part and right as the imaginary one: both powers come out of one FFT.
fn band(z: &[C], (f0, f1): (f32, f32), hz: f32) -> f32 {
    let (a, b, n) = (f0 / hz, f1 / hz, z.len());
    let mut s = 0.0;
    for k in ((a - 0.5).ceil().max(1.0) as usize)..=((b + 0.5) as usize).min(n / 2 - 1) {
        let part = (b.min(k as f32 + 0.5) - a.max(k as f32 - 0.5)).max(0.0);
        let (p, q) = (z[k], z[n - k]);
        // both together are 2 |L|^2 + 2 |R|^2; the mean of the two sides is wanted
        s += part * (p.0 * p.0 + p.1 * p.1 + q.0 * q.0 + q.1 * q.1) / 4.0;
    }
    s
}
/// In place. `tw` is the table for size N; smaller sizes step through it.
fn fft(a: &mut [C], tw: &[C]) {
    let n = a.len();
    let mut j = 0;
    for i in 1..n { let mut b = n >> 1; while j & b != 0 { j ^= b; b >>= 1; } j |= b; if i < j { a.swap(i, j); } }
    for p in a.chunks_exact_mut(2) { let (x, y) = (p[0], p[1]); p[0] = (x.0 + y.0, x.1 + y.1); p[1] = (x.0 - y.0, x.1 - y.1); }
    let mut len = 4;
    while len <= n {
        for s in a.chunks_exact_mut(len) {
            let (l, r) = s.split_at_mut(len / 2);
            for ((x, y), w) in l.iter_mut().zip(r).zip(tw.iter().step_by(tw.len() * 2 / len)) {
                let t = (y.0 * w.0 - y.1 * w.1, y.0 * w.1 + y.1 * w.0);
                (*y, *x) = ((x.0 - t.0, x.1 - t.1), (x.0 + t.0, x.1 + t.1));
            }
        }
        len *= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const AHEAD: usize = 4096;
    /// Plays f(second) and returns the spectrum after each picture, with the moment that is heard.
    fn play(secs: f32, fps: f32, f: impl Fn(f32) -> [f32; 2], mut see: impl FnMut(f32, &Spectrum)) {
        let (tap, mut s, mut made) = (Tap::default(), Spectrum::new(), 0usize);
        for i in 0..(secs * fps) as usize {
            let heard = (i as f32 / fps * RATE) as usize;
            while made < heard + AHEAD { let b: Vec<_> = (0..512).map(|k| f((made + k) as f32 / RATE)).collect(); tap.push(&b); made += 512; }
            s.update(&tap, made - heard, 1.0 / fps);
            see(i as f32 / fps, &s);
        }
    }
    fn sine(f: f32) -> impl Fn(f32) -> [f32; 2] { move |t| [(std::f64::consts::TAU * f as f64 * t as f64).sin() as f32 * 0.5; 2] }
    #[test]
    fn a_tone_lands_in_its_own_bar_at_its_own_level() {
        let e = Spectrum::new().edge;
        for b in 0..BARS {
            let f = (e[b].0 * e[b].1).sqrt();
            let mut db = [0.0; BARS];
            play(1.0, 30.0, sine(f), |_, s| db = s.db);
            let top = (0..BARS).max_by(|&x, &y| db[x].total_cmp(&db[y])).unwrap();
            let all = 10.0 * db.iter().map(|d| 10f32.powf(d / 10.0)).sum::<f32>().log10();
            println!("{f:7.0} Hz bar {b:2} top {top:2} own {:6.2} all {all:6.2}", db[b]);
            assert_eq!(top, b, "{f} Hz");
            if b > 0 && b < BARS - 1 { assert!((all + 6.02).abs() < 0.7, "{f} Hz reads {all}"); }
        }
    }
    #[test]
    fn opposite_sides_do_not_cancel() { play(1.0, 30.0, |t| { let v = sine(1000.0)(t)[0]; [v, -v] }, |t, s| if t > 0.5 { assert!(s.db.iter().fold(-120f32, |a, &b| a.max(b)) > -8.0) }); }
    #[test]
    fn kicks_land_on_the_beat() {
        // a 55 Hz kick every half second over a steady 2 kHz tone
        let kick = |t: f32| { let u = t % 0.5; let v = (std::f32::consts::TAU * 55.0 * u).sin() * (-u / 0.08).exp() * 0.7 + (t * 12566.0).sin() * 0.05; [v; 2] };
        let (mut hits, mut was, mut low, mut high) = (vec![], 0.0, 1f32, 0f32);
        play(6.0, 40.0, kick, |t, s| { if s.kick > was { hits.push(t); } was = s.kick; if t > 2.0 { let u = t % 0.5; if u > 0.44 && u < 0.48 { low = low.min(s.bass); } if u > 0.03 && u < 0.1 { high = high.max(s.bass); } } });
        println!("{hits:?} bass {low}..{high}");
        assert!((10..=12).contains(&hits.len()));
        for h in &hits[1..] { let late = (h + 0.25) % 0.5 - 0.25; assert!(late.abs() <= 0.03, "{h}"); }
        assert!(high > 0.9 && low < 0.35);
    }
    #[test]
    fn silence_is_flat_and_music_ends() { play(3.0, 30.0, |t| if t < 1.0 { sine(80.0)(t) } else { [0.0; 2] }, |t, s| if t > 2.9 { assert!(s.idle()); }); }
    #[test]
    fn the_mirror_and_the_lines_hold() {
        assert_eq!((column(0), column(BARS - 1), column(COLUMNS - 1)), (BARS - 1, 0, BARS - 1));
        play(3.0, 30.0, |t| { let v = [50.0, 170.0, 500.0, 2000.0, 8000.0].iter().map(|f| (std::f64::consts::TAU * f * t as f64).sin() as f32).sum::<f32>() * 0.15; [v; 2] }, |t, s| if t > 1.0 {
            for k in 0..LINES { assert!(s.lines[k] > 0.05, "{k} {:?}", s.lines); assert!(s.wave(k, -1.0) == 0.0 && s.wave(k, 1.0) == 0.0); for i in -50..=50 { assert!(s.wave(k, i as f32 / 50.0).abs() <= 1.0); } }
        });
    }
    #[test]
    fn the_fall_is_soft_and_the_same_at_every_rate() {
        for fps in [20.0f32, 30.0, 60.0] {
            let (mut v, mut s, mut at, mut last, mut sharp) = (1.0f32, 0.0, vec![], 0.0f32, 0.0f32);
            for i in 1..=(fps * 0.8) as usize { let was = v; glide(&mut v, &mut s, 0.2, 1.0 / fps, 11.0); assert!(v <= was && v >= 0.2); let d = (was - v) * fps; sharp = sharp.max((d - last).abs() / fps.recip()); last = d; if i as f32 % (fps / 10.0) == 0.0 { at.push(v); } }
            println!("{fps} {at:?} {sharp}");
            for (k, v) in at.iter().enumerate() { let t = (k + 1) as f32 * 0.1; assert!((v - (0.2 + 0.8 * (1.0 + 11.0 * t) * (-11.0 * t).exp())).abs() < 1e-3); }
        }
    }
    #[test]
    fn it_settles_when_the_sound_thread_stops() {
        // the player pushes 1.6 s of silence after a pause and then nothing at all
        let (tap, mut s) = (Tap::default(), Spectrum::new());
        let f = sine(80.0);
        for i in 0..90usize { let b: Vec<_> = (0..1600).map(|k| if i < 40 { f((i * 1600 + k) as f32 / RATE) } else { [0.0; 2] }).collect(); if i < 88 { tap.push(&b); } s.update(&tap, 5500, 1.0 / 30.0); if i == 35 { assert!(s.bars[4] > 0.3); } }
        for _ in 0..45 { s.update(&tap, 5500, 1.0 / 30.0); }
        assert!(s.idle());
    }
    #[test]
    fn even_noise_looks_even() {
        // pink noise (Kellet): the same power in every octave
        let mut r = 1u32; let mut p = [0f32; 7];
        let x: Vec<f32> = (0..48000 * 8).map(|_| { r ^= r << 13; r ^= r >> 17; r ^= r << 5; let w = r as f32 / u32::MAX as f32 * 2.0 - 1.0;
            for (i, (a, b)) in [(0.99886, 0.0555179), (0.99332, 0.0750759), (0.969, 0.153852), (0.8665, 0.3104856), (0.55, 0.5329522), (-0.7616, -0.016898)].iter().enumerate() { p[i] = a * p[i] + w * b; }
            let o = p[..6].iter().sum::<f32>() + p[6] + w * 0.5362; p[6] = w * 0.115926; o * 0.05 }).collect();
        let (mut sum, mut n) = ([0f32; BARS], 0.0);
        play(7.5, 30.0, |t| [x[((t * RATE).round() as usize).min(x.len() - 1)]; 2], |t, s| if t > 0.5 { n += 1.0; for i in 0..BARS { sum[i] += 10f32.powf(s.db[i] / 10.0) / (s.edge[i].1 / s.edge[i].0).log2(); } });
        let d: Vec<f32> = sum.iter().map(|s| 10.0 * (s / n).log10()).collect();
        let m = d.iter().sum::<f32>() / BARS as f32;
        println!("{:?}", d.iter().map(|v| ((v - m) * 10.0).round() / 10.0).collect::<Vec<_>>());
        assert!(d.iter().all(|v| (v - m).abs() < 2.5));
    }
}
