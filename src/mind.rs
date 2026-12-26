//! Endless music and weather, made while it plays: nothing is recorded and nothing repeats.
//!
//! Focus follows what was tested in Woods et al., Commun. Biol. 7:1376 (2024) and arXiv 1907.06909: 120 beats
//! a minute, no voices, and the part from 200 Hz to 1 kHz pulsing 16 times a second, in step with the beat.
//! No binaural beats: they did not hold up (Ingendoh et al., PLOS ONE 2023; Klichowski et al., Sci. Rep. 2023).
use crate::dsp::B;
use std::f32::consts::TAU;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Focus, Lofi, Calm, Sleep, Quiet }
/// Name, and what is known about it, in two short lines.
pub const PROGRAMS: [(Kind, &str, [&str; 2]); 5] = [
    (Kind::Focus, "Focus", ["MAYBE: in one 2024 study it helped", "some people with attention trouble"]),
    (Kind::Lofi, "Lo-fi", ["MAYBE: groovy drums helped focus, but", "only for people who like them (2022)"]),
    (Kind::Calm, "Calm", ["GOOD: music lowered stress and pulse", "in reviews of many studies"]),
    (Kind::Sleep, "Sleep", ["GOOD: people with insomnia said they", "slept better with music (10 studies)"]),
    (Kind::Quiet, "Nature", ["No music, just rain, sea and wind.", "Turn on what you like below"]),
];

/// The number of the program after the last one: the user's own mix. No chords, only what its sliders say.
pub const OWN: usize = PROGRAMS.len();
/// What makes the music of a program, and its name.
pub fn program(i: usize) -> (Kind, &'static str) { PROGRAMS.get(i).map_or((Kind::Quiet, "Own mix"), |p| (p.0, p.1)) }

#[derive(Clone)]
pub struct Rng(u32);
impl Rng {
    pub fn new(s: u32) -> Rng { let mut r = Rng(s.wrapping_mul(2654435761) | 1); for _ in 0..8 { r.f(); } r }
    /// -1 to 1
    fn f(&mut self) -> f32 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 17; self.0 ^= self.0 << 5; (self.0 >> 8) as f32 / 8388608.0 - 1.0 }
    /// 0 to 1
    fn u(&mut self) -> f32 { self.f() * 0.5 + 0.5 }
    fn n(&mut self, n: usize) -> usize { ((self.u() * n as f32) as usize).min(n - 1) }
    fn yes(&mut self, p: f32) -> bool { self.u() < p }
}
fn midi(n: f32) -> f32 { 440.0 * ((n - 69.0) / 12.0).exp2() }

#[derive(Clone, Copy, PartialEq)]
enum Tone { Pad, Keys, Bell, Bass, Kick, Shake }
#[derive(Clone)]
struct Voice { tone: Tone, hz: f32, amp: f32, l: f32, r: f32, t: f32, ph: [f32; 3], env: f32, off: bool, lp: [f32; 2], wait: usize }
/// A sine from a table: the chip is slow at the real one.
struct Sine([f32; 1025]);
impl Sine {
    fn new() -> Sine { Sine(std::array::from_fn(|i| (TAU * i as f32 / 1024.0).sin())) }
    #[inline] fn at(&self, p: f32) -> f32 { let x = (p - p.floor()) * 1024.0; let i = x as usize & 1023; let f = x - x.floor(); self.0[i] + (self.0[i + 1] - self.0[i]) * f }
}
/// A sawtooth without the hard edge that would alias.
#[inline] fn saw(p: f32, d: f32) -> f32 { let mut v = 2.0 * p - 1.0; if p < d { let t = p / d; v -= t + t - t * t - 1.0; } else if p > 1.0 - d { let t = (p - 1.0) / d; v -= t * t + t + t + 1.0; } v }

const SCALES: [[i32; 7]; 3] = [[0, 2, 3, 5, 7, 9, 10], [0, 2, 3, 5, 7, 8, 10], [0, 2, 4, 5, 7, 9, 11]];
/// Which chords like to follow which, as steps of the scale.
const NEXT: [[usize; 4]; 7] = [[5, 3, 4, 2], [4, 0, 6, 3], [5, 3, 0, 6], [0, 4, 5, 1], [0, 5, 3, 2], [3, 2, 0, 6], [2, 0, 5, 4]];

pub struct Composer { pub kind: Kind, rng: Rng, sine: Sine, voices: Vec<Voice>, step: u64, left: usize, len: usize,
    root: i32, scale: usize, chords: [usize; 4], loops: u32, chord: Vec<i32>, voicing: Vec<i32>, motif: Vec<(usize, i32, f32)>, arp: Vec<Option<usize>>,
    /// How loud each layer is and where it is heading: pad, arpeggio, bass, kick, shaker, melody.
    mix: [f32; 6], to: [f32; 6], wow: f32, pub beat: Beat, /** The drums of the last block, apart from the music. */ pub hits: [[f32; 2]; B], delay: Vec<[f32; 2]>, dp: usize, slow: f32, fade: f32 }
impl Composer {
    pub fn new(kind: Kind, seed: u32) -> Composer {
        let mut rng = Rng::new(seed);
        let len = match kind { Kind::Focus => 6000, Kind::Lofi | Kind::Quiet => 9474, Kind::Calm => 12000, Kind::Sleep => 15000 };
        let (root, scale) = (rng.n(12) as i32 - 5, if kind == Kind::Focus { rng.n(2) } else if kind == Kind::Lofi { [0, 2][rng.n(2)] } else { [0, 2, 2][rng.n(3)] });
        let mut c = Composer { kind, sine: Sine::new(), voices: Vec::with_capacity(48), step: 0, left: 0, len, root, scale, chords: [0; 4], loops: 0, chord: vec![], voicing: vec![], motif: vec![], arp: vec![],
            mix: [0.0; 6], to: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0], delay: vec![[0.0; 2]; len * 3], dp: 0, slow: 0.0, fade: 0.0, wow: 0.0, beat: Beat::new(seed ^ 0x5bd1e995), hits: [[0.0; 2]; B], rng };
        c.walk(0); c.motifs(); c
    }
    fn note(&self, step: i32) -> i32 { self.root + SCALES[self.scale][step.rem_euclid(7) as usize] + 12 * step.div_euclid(7) }
    /// New chords from place `from` on.
    fn walk(&mut self, from: usize) { for i in from..4 { self.chords[i] = if i == 0 { [0, 5, 3][self.rng.n(3)] } else { NEXT[self.chords[i - 1]][self.rng.n(4)] }; } }
    fn motifs(&mut self) {
        // an arpeggio: some of 16 steps, the strong ones more often, always the same way for a while
        let dense = match self.kind { Kind::Focus => 0.62, Kind::Lofi => 0.26, _ => 0.2 };
        self.arp = (0..16).map(|i| { let p = dense * if i % 4 == 0 { 1.35 } else if i % 2 == 0 { 1.1 } else { 0.8 }; if self.rng.yes(p) { Some(self.rng.n(5)) } else { None } }).collect();
        // a melody: few notes, small steps
        let mut at = self.rng.n(5) as i32; let n = 2 + self.rng.n(3); let mut s = self.rng.n(4);
        self.motif.clear();
        for _ in 0..n { self.motif.push((s, at, 0.6 + 0.4 * self.rng.u())); s += 2 + 2 * self.rng.n(4); at += self.rng.n(5) as i32 - 2; if s >= 32 { break; } }
    }
    fn play(&mut self, tone: Tone, n: i32, amp: f32, pan: f32, wait: usize) {
        if self.voices.len() >= 40 { return; }
        let a = (pan * 0.5 + 0.5) * std::f32::consts::FRAC_PI_2;
        let ph = [self.rng.u(), self.rng.u(), self.rng.u()];
        self.voices.push(Voice { tone, hz: midi(n as f32), amp, l: a.cos(), r: a.sin(), t: 0.0, ph: if tone == Tone::Pad { ph } else { [0.0; 3] }, env: 0.0, off: false, lp: [0.0; 2], wait });
    }
    fn beat(&mut self) {
        let (k, s) = (self.kind, self.step); self.step += 1;
        // Focus runs at 120: the drums take half of that
        let every = if k == Kind::Focus { 2 } else { 1 };
        if s % every == 0 && k != Kind::Sleep { self.beat.step(s / every, self.len * every as usize); }
        if k == Kind::Quiet { return; }
        let (in_bar, bars) = ((s % 16) as usize, if k == Kind::Focus { 2 } else { 1 });
        let hold = 16 * bars as u64;
        let ease = |r: &mut Rng, most: usize| r.n(most);
        if s % hold == 0 {
            let place = (s / hold % 4) as usize;
            if place == 0 && s > 0 {
                self.loops += 1;
                // small changes often, big ones seldom: familiar, but never the same
                if self.loops % 2 == 0 { let f = 1 + self.rng.n(3); self.walk(f); }
                if self.loops % 3 == 0 { self.motifs(); }
                if self.loops % 7 == 0 { self.root += [5, -5, 7, -7, 2, -2][self.rng.n(6)]; if self.root > 7 { self.root -= 12; } if self.root < -6 { self.root += 12; } self.walk(0); }
            }
            if place == 0 && self.loops % 2 == 0 {
                let r = &mut self.rng; let mut on = |p: f32, v: f32| if r.yes(p) { v } else { 0.0 };
                self.to = match k {
                    Kind::Focus => [1.0, on(0.92, 1.0), on(0.88, 1.0), on(0.75, 1.0), on(0.65, 1.0), on(0.3, 0.7)],
                    Kind::Lofi => [0.75, on(0.7, 0.8), 1.0, 0.0, 0.0, on(0.7, 0.9)],
                    Kind::Calm => [1.0, on(0.6, 0.8), on(0.6, 0.8), 0.0, 0.0, on(0.8, 1.0)],
                    _ => [1.0, on(0.2, 0.5), on(0.5, 0.7), 0.0, 0.0, on(0.5, 0.6)],
                };
            }
            // the chord, each note moved to the nearest place
            let c = self.chords[place] as i32;
            let mut want = vec![c, c + 2, c + 4, c + 6]; if self.rng.yes(0.35) { want[0] = c + 8; }
            self.chord = want.iter().map(|&d| self.note(d)).collect();
            let old = std::mem::take(&mut self.voicing);
            self.voicing = self.chord.iter().enumerate().map(|(i, &n)| { let near = old.get(i).copied().unwrap_or(57 + 4 * i as i32).clamp(52, 71); let m = n.rem_euclid(12); let v = near - near.rem_euclid(12) + m; if v - near > 6 { v - 12 } else if near - v > 6 { v + 12 } else { v } }).collect();
            for v in &mut self.voices { if v.tone == Tone::Pad { v.off = true; } }
            for (i, n) in self.voicing.clone().into_iter().enumerate() { let n = if k == Kind::Sleep { n - 5 - (n - 5 - self.root).rem_euclid(12).min(0) } else { n }; let _ = i; self.play(Tone::Pad, if k == Kind::Sleep { n + 5 } else { n }, 0.075, [-0.7, 0.4, -0.25, 0.75][i % 4], 0); }
            let low = 33 + (self.note(c) - 33).rem_euclid(12);
            if self.mix[2] > 0.02 && !matches!(k, Kind::Focus | Kind::Lofi) { self.play(Tone::Bass, low, 0.2 * self.mix[2], 0.0, 0); }
        }
        let mut swing = ease(&mut self.rng, 90);
        if k == Kind::Lofi && s % 2 == 1 { swing += (self.len as f32 * SWING) as usize; }
        if k == Kind::Lofi {
            // soft chords on the electric piano, a little rolled, and a round bass with the kick
            let c = self.chords[(s / hold % 4) as usize] as i32; let low = 33 + (self.note(c) - 33).rem_euclid(12);
            let hit = in_bar == 0 || in_bar == 7 && s / 16 % 2 == 0 || in_bar == 10 && s / 16 % 2 == 1;
            if hit { for (i, n) in self.voicing.clone().into_iter().enumerate() { let r = self.rng.n(500); self.play(Tone::Keys, n, if in_bar == 0 { 0.075 } else { 0.05 }, [-0.4, 0.3, -0.1, 0.45][i % 4], swing + i * 420 + r); } }
            if matches!(in_bar, 0 | 7 | 10) && (in_bar == 0 || self.rng.yes(0.6)) { let up = if in_bar == 10 && self.rng.yes(0.4) { 7 } else { 0 }; self.play(Tone::Bass, low + up, if in_bar == 0 { 0.24 } else { 0.17 }, 0.0, swing); }
        }
        if k == Kind::Focus {
            let c = self.chords[(s / hold % 4) as usize] as i32; let low = 33 + (self.note(c) - 33).rem_euclid(12);
            if self.mix[2] > 0.02 && matches!(in_bar, 0 | 6 | 10) { let v = if in_bar == 0 { 0.24 } else { 0.17 }; self.play(Tone::Bass, low, v * self.mix[2], 0.0, 0); }
            if self.mix[3] > 0.02 && in_bar % 4 == 0 { self.play(Tone::Kick, 0, 0.26 * self.mix[3], 0.0, 0); }
            if self.mix[4] > 0.02 && in_bar % 2 == 0 { let v = if in_bar % 4 == 2 { 0.05 } else { 0.022 }; let v = v * (0.8 + 0.2 * self.rng.u()); self.play(Tone::Shake, 0, v * self.mix[4], 0.25, swing); }
        }
        if self.mix[1] > 0.02 && let Some(Some(i)) = self.arp.get(in_bar).copied() {
            let n = self.voicing[i % 4] + if i > 3 { 24 } else { 12 };
            let v = (if in_bar % 4 == 0 { 0.085 } else { 0.06 }) * (0.75 + 0.25 * self.rng.u());
            let pan = self.rng.f() * 0.6; self.play(if k == Kind::Focus { Tone::Keys } else { Tone::Bell }, n, v * self.mix[1], pan, swing);
        }
        if self.mix[5] > 0.02 && s / 32 % 2 == 0 {
            for (at, d, v) in self.motif.clone() { if at as u64 == s % 32 {
                // the five notes that fit every chord
                let five = if self.scale == 2 { [0, 1, 2, 4, 5] } else { [0, 2, 3, 4, 6] };
                let n = self.note(five[d.rem_euclid(5) as usize] + 7 * d.div_euclid(5)); let n = 72 + (n - 72).rem_euclid(12) + if d > 4 { 12 } else { 0 };
                self.play(if k == Kind::Focus { Tone::Keys } else { Tone::Bell }, n - if k == Kind::Sleep { 12 } else { 0 }, 0.09 * v * self.mix[5], 0.2, swing);
            } }
        }
    }
    pub fn fill(&mut self) -> [[f32; 2]; B] {
        let mut out = [[0f32; 2]; B];
        self.hits = [[0.0; 2]; B];
        // an old tape: the pitch leans a little, up and down
        self.wow = (self.wow + B as f32 / 48000.0 * 0.45).fract();
        let bend = if self.kind == Kind::Lofi { 1.0 + 0.0022 * self.sine.at(self.wow) + 0.0009 * self.sine.at(self.wow * 7.0) } else { 1.0 };
        let mut at = 0;
        while at < B {
            if self.left == 0 { self.beat(); self.left = self.len; }
            let n = self.left.min(B - at);
            for v in &mut self.voices { v.run(&mut out[at..at + n], &self.sine, &mut self.rng, self.mix[0], self.slow, self.kind, bend); }
            self.beat.run(&mut self.hits[at..at + n]);
            self.voices.retain(|v| !(v.off && v.env < 1e-4 || v.tone != Tone::Pad && v.t > 0.2 && v.env < 1e-4));
            (at, self.left) = (at + n, self.left - n);
        }
        // layers come and go over about 8 s
        for (m, t) in self.mix.iter_mut().zip(&self.to) { *m += (t - *m) * 0.0035; }
        self.slow = (self.slow + B as f32 / 48000.0 / 37.0).fract();
        for v in &mut out {
            // an echo from side to side, softer each time
            let d = self.delay[self.dp];
            self.delay[self.dp] = [v[1] * 0.3 + d[1] * 0.42, v[0] * 0.3 + d[0] * 0.42];
            self.dp = (self.dp + 1) % self.delay.len();
            self.fade = (self.fade + 1.0 / 96000.0).min(1.0);
            *v = std::array::from_fn(|e| (v[e] + d[e]) * self.fade * 0.85);
        }
        out
    }
}
impl Voice {
    fn run(&mut self, out: &mut [[f32; 2]], sine: &Sine, rng: &mut Rng, pad: f32, slow: f32, kind: Kind, bend: f32) {
        let skip = self.wait.min(out.len()); self.wait -= skip;
        let dt = 1.0 / 48000.0; let d = self.hz * dt * bend;
        // how the sound dies away, per sample
        let fall = |half: f32| (-std::f32::consts::LN_2 * dt / half).exp();
        let half = match self.tone { Tone::Keys => if kind == Kind::Lofi { 0.55 } else { 0.16 }, Tone::Bell => if kind == Kind::Sleep { 0.9 } else { 0.65 }, Tone::Bass => match kind { Kind::Focus => 0.16, Kind::Lofi => 0.3, _ => 1.4 }, Tone::Kick => 0.055, Tone::Shake => 0.018, Tone::Pad => 0.8 };
        let (k, cut) = (fall(half), { let f = match kind { Kind::Sleep => 420.0, Kind::Lofi => 560.0, _ => 850.0 } * (1.0 + 0.35 * sine.at(slow + self.l * 0.3)); 1.0 - (-TAU * f * dt).exp() });
        for o in &mut out[skip..] {
            self.t += dt;
            let rise = |s: f32| (self.t / s).min(1.0);
            let s = match self.tone {
                Tone::Pad => {
                    if self.off { self.env *= k; } else { self.env += (1.0 - self.env) * (dt / 0.9); }
                    let (a, b) = (d * 1.0025, d * 0.9975);
                    self.ph[0] = (self.ph[0] + a).fract(); self.ph[1] = (self.ph[1] + b).fract();
                    let x = saw(self.ph[0], a) + saw(self.ph[1], b);
                    self.lp[0] += (x - self.lp[0]) * cut; self.lp[1] += (self.lp[0] - self.lp[1]) * cut;
                    self.lp[1] * self.env * pad
                }
                Tone::Keys | Tone::Bell => {
                    if self.t <= dt { self.env = 1.0; } self.env *= k;
                    self.ph[0] = (self.ph[0] + d).fract(); self.ph[1] = (self.ph[1] + d * if self.tone == Tone::Keys { 2.0 } else { 3.0 }).fract();
                    let deep = if self.tone == Tone::Keys { 0.22 } else { 0.1 } * self.env * self.env;
                    sine.at(self.ph[0] + deep * sine.at(self.ph[1])) * self.env * rise(if self.tone == Tone::Keys { 0.004 } else { 0.012 })
                }
                Tone::Bass => { if self.t <= dt { self.env = 1.0; } self.env *= k; self.ph[0] = (self.ph[0] + d).fract(); (sine.at(self.ph[0]) + 0.25 * sine.at(self.ph[0] * 2.0) * self.env) * self.env * rise(if matches!(kind, Kind::Focus | Kind::Lofi) { 0.008 } else { 0.15 }) }
                Tone::Kick => { if self.t <= dt { self.env = 1.0; } self.env *= k; self.ph[0] = (self.ph[0] + (44.0 + 75.0 * (-self.t * 38.0).exp()) * dt).fract(); sine.at(self.ph[0]) * self.env * rise(0.003) }
                Tone::Shake => { if self.t <= dt { self.env = 1.0; } self.env *= k; let x = rng.f(); self.lp[0] += (x - self.lp[0]) * 0.55; (x - self.lp[0]) * self.env * rise(0.006) }
            } * self.amp;
            o[0] += s * self.l * 1.35; o[1] += s * self.r * 1.35;
        }
    }
}

/// How late every second step comes, as a part of a step.
const SWING: f32 = 0.24;
pub const KITS: [&str; 4] = ["Dusty", "Soft", "Tape", "Room"];
struct Hit { sound: usize, at: usize, amp: f32, wait: usize }
/// Lo-fi drums that write themselves: kick, snare, and a hi-hat for those who want one.
pub struct Beat { rng: Rng, sound: Vec<Vec<f32>>, pub kit: usize, /** How loud the hi-hat is, and the rest. */ pub hat: f32, pub drum: f32, base: [[bool; 16]; 4], bar: [[f32; 16]; 4], hits: Vec<Hit> }
/// How likely each step is, 0 to 9: kicks, snare, soft ghost snare, hat. Nine means always.
const KICKS: [&[u8; 16]; 4] = [b"9000000400700000", b"9000000005700020", b"9002000400700000", b"9000000200900040"];
const REST: [&[u8; 16]; 3] = [b"0000900000009000", b"0000000201000003", b"9080908190809082"];
impl Beat {
    fn new(seed: u32) -> Beat {
        let mut t = &include_bytes!("../assets/drums.bin")[..]; let mut sound = vec![];
        while t.len() > 4 { let n = u32::from_le_bytes(t[..4].try_into().unwrap()) as usize * 2; sound.push(t[4..4 + n].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect()); t = &t[4 + n..]; }
        let mut b = Beat { rng: Rng::new(seed), sound, kit: 0, hat: 0.0, drum: 1.0, base: [[false; 16]; 4], bar: [[0.0; 16]; 4], hits: Vec::with_capacity(16) };
        b.fresh(1.0); b
    }
    fn fresh(&mut self, part: f32) {
        let k = KICKS[self.rng.n(KICKS.len())];
        for (v, p) in [k, REST[0], REST[1], REST[2]].into_iter().enumerate() { for i in 0..16 { if self.rng.yes(part) { let c = (p[i] - b'0') as f32 / 9.0; self.base[v][i] = self.rng.yes(c); } } }
    }
    /// Eight bars at a time: the same groove, small changes, a soft fill at the end.
    fn step(&mut self, s: u64, len: usize) {
        let (i, n) = ((s % 16) as usize, s / 16);
        if i == 0 {
            let at = n % 8;
            if at == 0 && n > 0 { self.fresh(if n % 32 == 0 { 1.0 } else { 0.35 }); }
            self.bar = self.base.map(|v| v.map(|x| x as u8 as f32));
            if at % 2 == 1 { let i = 1 + self.rng.n(15); if i % 4 != 0 { self.bar[0][i] = 1.0 - self.bar[0][i]; } let i = [2, 7, 9, 11, 15][self.rng.n(5)]; self.bar[2][i] = 1.0; }
            if at == 7 { for (i, p) in [(10, 0.4), (13, 0.5), (14, 0.7), (15, 0.6)] { if self.rng.yes(p) { self.bar[1][i] = 0.35 + 0.03 * i as f32 / 2.0; } } }
            // now and then the kick leaves room before the beat changes
            if n % 32 == 31 { self.bar[0] = [0.0; 16]; }
        }
        // played by a relaxed hand: late off-beats, snare a touch behind
        let late = if i % 2 == 1 { len as f32 * SWING } else { 0.0 };
        for v in 0..4 { let a = self.bar[v][i]; if a > 0.0 && self.hits.len() < 24 {
            let (sound, amp, drag) = match v { 0 => (0, if i == 0 { 1.0 } else { 0.85 }, 0.0), 1 => (1, 0.9, 0.012), 2 => (1, if self.bar[1][i] > 0.0 { 0.0 } else { 0.16 }, 0.008), _ => (2, if self.hat == 0.0 { 0.0 } else if i % 4 == 0 { 0.8 } else { 0.55 }, 0.004) };
            let (soft, wait) = (0.86 + 0.14 * self.rng.u(), late + (drag + 0.005 * self.rng.u()) * 48000.0);
            if amp > 0.0 { self.hits.push(Hit { sound, at: 0, amp: amp * a * soft, wait: wait as usize }); }
        } }
    }
    fn run(&mut self, out: &mut [[f32; 2]]) {
        for h in &mut self.hits {
            let s = &self.sound[self.kit % KITS.len() * 3 + h.sound];
            let skip = h.wait.min(out.len()); h.wait -= skip;
            let (l, r) = if h.sound == 2 { (0.75 * self.hat, self.hat) } else { (self.drum, self.drum) };
            for (o, v) in out[skip..].iter_mut().zip(s.get(h.at..).unwrap_or(&[])) { o[0] += v * h.amp * l; o[1] += v * h.amp * r; }
            h.at += out.len() - skip;
        }
        let (s, k) = (&self.sound, self.kit % KITS.len() * 3); self.hits.retain(|h| h.at < s[k + h.sound].len());
    }
}

/// How loud drums and hi-hat are for their sliders. Each works by itself.
pub fn drum_gain(l: &Levels) -> [f32; 2] { [l.drums * l.drums * 1.9, l.hat * 0.684] }
/// Drums and rain on top of a song that is loud already: where the sum gets too loud, all of it goes down for a moment.
pub struct Limit { g: f32 }
impl Limit {
    pub fn new() -> Limit { Limit { g: 1.0 } }
    /// `most`: `level` in dsp.rs leaves what is below it as it is.
    pub fn run(&mut self, x: &mut [[f32; 2]; B]) {
        let most = 1.14; let top = x.iter().flatten().fold(0f32, |a, v| a.max(v.abs()));
        let to = if top > most { most / top } else { 1.0 };
        if to == 1.0 && self.g == 1.0 { return; }
        // down within a millisecond, up again over a third of a second
        let from = self.g; let end = if to < from { to } else { from + (to - from) * 0.03 }; let n = if to < from { 48 } else { B };
        for (i, v) in x.iter_mut().enumerate() { let g = from + (end - from) * ((i + 1).min(n) as f32 / n as f32); *v = v.map(|e| e * g); }
        self.g = if end > 0.9995 { 1.0 } else { end };
    }
}
/// The pulse of Focus: 200 Hz to 1 kHz goes down and up 16 times a second, everything else stays.
pub struct Pulse { z: [[[f32; 2]; 4]; 2], at: u32, deep: f32 }
/// 48000 / 16: at 120 beats a minute the 32nd notes.
const PERIOD: u32 = 3000;
impl Pulse {
    pub fn new() -> Pulse { Pulse { z: [[[0.0; 2]; 4]; 2], at: 0, deep: 0.0 } }
    /// `deep`: 0 off, 1 down to silence.
    pub fn run(&mut self, x: &mut [[f32; 2]; B], deep: f32) {
        if deep == 0.0 && self.deep < 1e-3 { self.at = (self.at + B as u32) % PERIOD; return; }
        let q = |f: f32, high: bool| { let (s, c) = (TAU * f / 48000.0).sin_cos(); let al = s / std::f32::consts::SQRT_2; let a0 = 1.0 + al; let b = if high { (1.0 + c) / 2.0 } else { (1.0 - c) / 2.0 }; ([b / a0, if high { -2.0 * b } else { 2.0 * b } / a0], [-2.0 * c / a0, (1.0 - al) / a0]) };
        let f = [q(200.0, true), q(1000.0, false)];
        for v in x.iter_mut() {
            self.deep += (deep - self.deep) * 0.0004;
            let g = self.deep * (0.5 - 0.5 * (TAU * self.at as f32 / PERIOD as f32).cos());
            self.at = (self.at + 1) % PERIOD;
            for e in 0..2 {
                let mut s = v[e];
                for (i, (b, a)) in f.iter().enumerate() { let z = &mut self.z[e][i]; let o = b[0] * s + z[0]; z[0] = b[1] * s - a[0] * o + z[1]; z[1] = b[0] * s - a[1] * o; s = o; }
                v[e] -= s * g;
            }
        }
    }
}

pub const SOUNDS: usize = 8;
const NATURE: [&str; 2] = ["GOOD: nature sounds lowered stress", "in a review of 18 studies"];
const NOISE: [&str; 2] = ["MIXED: helps focus a bit with ADHD,", "hurts it a bit without"];
pub const NAMES: [(&str, [&str; 2]); SOUNDS] = [("Rain", NATURE), ("Thunder", ["For the mood. A roll now and then,", "never a sudden bang"]), ("Sea", NATURE), ("Stream", NATURE), ("Wind", ["For the mood. Not tested by itself", "as far as we found"]), ("White noise", NOISE), ("Pink noise", NOISE), ("Brown noise", ["UNKNOWN: popular online, but the", "2024 review found no studies"])];
/// Minutes until it fades out; 0: never.
pub const TIMES: [u32; 7] = [0, 10, 20, 30, 45, 60, 90];
/// The rows of the page: the programs, the drums, the hi-hat, the kit, the sounds, the pulse, the timer.
pub const ROWS: usize = PROGRAMS.len() + 3 + SOUNDS + 2;
const DRUMS: usize = PROGRAMS.len();
const SKY: usize = DRUMS + 3;
const PULSE: usize = SKY + SOUNDS;
/// One set of sliders: the pulse, the sounds, the drums, the hi-hat, the kit.
const LEVELS: usize = SOUNDS + 4; const DRUM: usize = SOUNDS + 1; const HAT: usize = SOUNDS + 2; const KIT: usize = SOUNDS + 3;
/// How each one starts: the own mix with nothing in it, then the programs.
///                                         pulse rain thun sea strm wind whte pink brwn drum hat kit
const PRESETS: [[u32; LEVELS]; PROGRAMS.len() + 1] = [
    /* own   */ [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    /* Focus */ [60, 0, 0, 0, 0, 0, 0, 0, 5, 0, 0, 0],
    /* Lo-fi */ [60, 5, 0, 0, 0, 0, 0, 0, 0, 6, 4, 0],
    /* Calm  */ [60, 0, 0, 0, 6, 4, 0, 0, 0, 0, 0, 0],
    /* Sleep */ [0, 4, 0, 0, 0, 0, 0, 0, 5, 0, 0, 0],
    /* Natur */ [60, 6, 0, 6, 0, 0, 0, 0, 0, 0, 0, 0]];
/// Whether a row does anything in program `on`. None: no program is on, the sliders are those of the own mix, for when it
/// starts. The sound asks this too, in `levels`.
pub fn heard(on: Option<usize>, row: usize) -> bool {
    let kind = on.and_then(|i| PROGRAMS.get(i)).map(|p| p.0);
    if row == PULSE { matches!(kind, None | Some(Kind::Focus)) } else if (DRUMS..SKY).contains(&row) { kind != Some(Kind::Sleep) } else { true }
}
/// What the user chose. Every program has its own sliders: what is changed belongs to what plays, and while songs
/// play, to the own mix. Nothing of it is ever heard over a song.
#[derive(Default)]
pub struct Mix { /** 0: songs play, not this. Else the program after one: 1 is the first, OWN + 1 the own mix. */ pub kind: AtomicU32, all: [[AtomicU32; LEVELS]; PRESETS.len()], /** Minutes asked for, seconds left. */ pub timer: AtomicU32, pub left: AtomicU32 }
/// The sliders of one program as the sound needs them.
pub struct Levels { /** 0 to 1. */ pub pulse: f32, pub sounds: [f32; SOUNDS], pub drums: f32, pub hat: f32, pub kit: usize }
impl Mix {
    /// Of `kind`, as in the field: a program that fades out keeps its own. With songs, nothing.
    pub fn levels(&self, kind: u32) -> Levels { let a = &self.all[kind as usize % PRESETS.len()]; let on = (kind as usize).checked_sub(1);
        let v = |i: usize| if on.is_some() && heard(on, match i { 0 => PULSE, DRUM.. => DRUMS + i - DRUM, _ => SKY + i - 1 }) { a[i].load(Relaxed) as f32 } else { 0.0 };
        Levels { pulse: v(0) / 100.0, sounds: std::array::from_fn(|i| v(i + 1) / 10.0), drums: v(DRUM) / 10.0, hat: v(HAT) / 10.0, kit: v(KIT) as usize } }
    fn a(&self, i: usize) -> &AtomicU32 { &self.all[self.kind.load(Relaxed) as usize % PRESETS.len()][i] }
    pub fn on(&self) -> Option<usize> { (self.kind.load(Relaxed) as usize).checked_sub(1) }
    /// Starts a program, with its sliders where the user left them, or else where they start.
    pub fn start(&self, i: usize) { self.kind.store(i as u32 + 1, Relaxed); }
    /// The own mix would make no sound: the pulse alone is none.
    pub fn empty(&self) -> bool { let l = self.levels(OWN as u32 + 1); l.drums == 0.0 && l.hat == 0.0 && l.sounds == [0.0; SOUNDS] }
    /// The sliders of what is on go back to where they start. The timer stays.
    pub fn reset(&self) { for (i, v) in PRESETS[self.kind.load(Relaxed) as usize % PRESETS.len()].into_iter().enumerate() { self.a(i).store(v, Relaxed); } }
    /// Left or right on a row.
    pub fn step(&self, row: usize, by: i32) {
        let add = |a: &AtomicU32, d: i32, top: i32| a.store((a.load(Relaxed) as i32 + d * by).clamp(0, top) as u32, Relaxed);
        if row == PULSE { add(self.a(0), 10, 100); } else if row == DRUMS { add(self.a(DRUM), 1, 10); } else if row == DRUMS + 1 { add(self.a(HAT), 1, 10); }
        else if row == DRUMS + 2 { self.a(KIT).store((self.a(KIT).load(Relaxed) as i32 + by).rem_euclid(KITS.len() as i32) as u32, Relaxed); }
        else if (SKY..PULSE).contains(&row) { add(self.a(row - SKY + 1), 1, 10); }
        else if row == ROWS - 1 { let i = TIMES.iter().position(|&t| t == self.timer.load(Relaxed)).unwrap_or(0) as i32; let m = TIMES[(i + by).clamp(0, TIMES.len() as i32 - 1) as usize]; self.timer.store(m, Relaxed); self.left.store(m * 60, Relaxed); }
    }
    /// A row that is no program, as an upright line: a short name and its level, 0 to 1.
    pub fn strip(&self, row: usize) -> (&'static str, f32) {
        let k = |a: &AtomicU32, top: f32| a.load(Relaxed) as f32 / top;
        const SHORT: [&str; SOUNDS] = ["RAIN", "STORM", "SEA", "STREAM", "WIND", "WHITE", "PINK", "BROWN"];
        if row == DRUMS { ("DRUMS", k(self.a(DRUM), 10.0)) } else if row == DRUMS + 1 { ("HI-HAT", k(self.a(HAT), 10.0)) } else if row == DRUMS + 2 { ("KIT", (k(self.a(KIT), 1.0) + 1.0) / KITS.len() as f32) }
        else if row == PULSE { ("PULSE", k(self.a(0), 100.0)) } else if (SKY..PULSE).contains(&row) { (SHORT[row - SKY], k(self.a(row - SKY + 1), 10.0)) }
        else { ("STOP", TIMES.iter().position(|&t| t == self.timer.load(Relaxed)).unwrap_or(0) as f32 / (TIMES.len() - 1) as f32) }
    }
    /// Name, value and what is known about a row.
    pub fn row(&self, row: usize) -> (&'static str, String, [&'static str; 2]) {
        let num = |a: &AtomicU32| match a.load(Relaxed) { 0 => "off".to_string(), v => v.to_string() };
        if row < DRUMS { (PROGRAMS[row].1, if self.on() == Some(row) { "ON".into() } else { String::new() }, PROGRAMS[row].2) }
        else if row == DRUMS { ("Lo-fi drums", num(self.a(DRUM)), ["Kick and snare, a new beat all the", "time. Not in Sleep"]) }
        else if row == DRUMS + 1 { ("Hi-hat", num(self.a(HAT)), ["A soft tick, with the drums", "or by itself"]) }
        else if row == DRUMS + 2 { ("Drum sound", KITS[self.a(KIT).load(Relaxed) as usize % KITS.len()].into(), ["Four real drum kits, made dull and", "warm like an old tape"]) }
        else if row == PULSE { ("Focus pulse", match self.a(0).load(Relaxed) { 0 => "off".into(), v => format!("{v}%") }, ["How deep the music pulses, 16 times", "a second. Turn it down if it annoys"]) }
        else if row < PULSE { let (n, t) = NAMES[row - SKY]; (n, num(self.a(row - SKY + 1)), t) }
        else { ("Stop after", match self.timer.load(Relaxed) { 0 => "never".into(), _ => { let s = self.left.load(Relaxed); format!("{} min", s.div_ceil(60)) } }, ["Fades out over the last minute.", "Works for your songs too"]) }
    }
    /// One set after the other, with ; between them.
    pub fn save(&self) -> String { self.all.iter().map(|p| p.iter().map(|a| a.load(Relaxed).to_string()).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join(";") + ";2" }
    /// An older file has one set for everything: it goes to the own mix. Before the 2 at the end that one had no pulse
    /// and no drums, whatever the file says: they stay off.
    pub fn load(&self, t: &str) {
        for (p, v) in self.all.iter().zip(PRESETS) { for (a, v) in p.iter().zip(v) { a.store(v, Relaxed); } }
        let old = t.split(';').nth(PRESETS.len()) != Some("2");
        for (p, t) in self.all.iter().zip(t.split(';')) { for (i, (a, v)) in p.iter().zip(t.split_whitespace()).enumerate() { if let Ok(v) = v.parse::<u32>() { a.store(v.min(match i { 0 => 100, KIT => KITS.len() as u32 - 1, _ => 10 }), Relaxed); } } }
        if old { for i in [0, DRUM, HAT, KIT] { self.all[0][i].store(0, Relaxed); } }
    }
}
#[derive(Clone, Copy, Default)]
struct Drop { hz: f32, up: f32, ph: f32, env: f32, k: f32, l: f32, r: f32 }
/// Rain, thunder, sea, stream, wind, and white, pink and brown noise, mixed.
pub struct Weather { rng: Rng, sine: Sine, vol: [f32; SOUNDS], lp: [[f32; 2]; 12], pink: [[f32; 7]; 2], drops: [Drop; 40], slow: [f32; 4], aim: [f32; 4], swell: [f32; 2], swells: [f32; 2], boom: f32, next: f32, crack: f32, side: f32 }
impl Weather {
    pub fn new(seed: u32) -> Weather { Weather { rng: Rng::new(seed), sine: Sine::new(), vol: [0.0; SOUNDS], lp: [[0.0; 2]; 12], pink: [[0.0; 7]; 2], drops: [Drop::default(); 40], slow: [0.5; 4], aim: [0.5; 4], swell: [0.0, 0.45], swells: [9.0, 12.0], boom: 0.0, next: 6.0, crack: 0.0, side: 0.0 } }
    fn drip(&mut self, hz: f32, up: f32, ms: f32, amp: f32) {
        let (p, r) = (self.rng.u() * std::f32::consts::FRAC_PI_2, self.rng.n(40));
        // the quietest place out of two
        let i = if self.drops[r].env < self.drops[(r + 7) % 40].env { r } else { (r + 7) % 40 };
        self.drops[i] = Drop { hz, up, ph: 0.0, env: amp, k: (-6.9 / (ms * 48.0)).exp(), l: p.cos(), r: p.sin() };
    }
    /// Adds the sounds to `out`. `to`: how loud each is, 0 to 1.
    pub fn add(&mut self, out: &mut [[f32; 2]; B], to: &[f32; SOUNDS], gain: f32) {
        if to.iter().chain(&self.vol).all(|v| *v < 1e-4) { return; }
        let dt = B as f32 / 48000.0;
        // slow wandering: gusts
        for i in 0..4 { if self.rng.yes(dt / 3.0) { self.aim[i] = self.rng.u(); } self.slow[i] += (self.aim[i] - self.slow[i]) * dt / 1.8; }
        let [rain, thunder, sea, stream, wind, white, pink, brown] = std::array::from_fn(|i| { self.vol[i] += (to[i] - self.vol[i]) * 0.07; self.vol[i] * self.vol[i] * gain });
        if rain > 1e-5 { for _ in 0..B / 128 { if self.rng.yes(0.5 + 0.3 * self.slow[0]) { let a = self.rng.u(); let (hz, ms) = (1400.0 + 5200.0 * self.rng.u(), 3.0 + 9.0 * self.rng.u()); self.drip(hz, 0.4, ms, 0.2 * rain * a * a * a); } } }
        if stream > 1e-5 { for _ in 0..B / 128 { if self.rng.yes(0.34) { let a = self.rng.u(); let (hz, ms) = (380.0 + 1100.0 * self.rng.u() * self.rng.u(), 18.0 + 40.0 * self.rng.u()); self.drip(hz, 3.5, ms, 0.26 * stream * a * a); } } }
        if thunder > 1e-5 { self.next -= dt; if self.next < 0.0 { self.next = 18.0 + 45.0 * self.rng.u(); self.boom = 0.5 + 0.5 * self.rng.u(); self.crack = self.rng.u(); self.side = self.rng.u(); } self.boom *= (-dt / 2.6).exp(); }
        for i in 0..2 { self.swell[i] += dt / self.swells[i]; if self.swell[i] >= 1.0 { self.swell[i] -= 1.0; self.swells[i] = 7.0 + 7.0 * self.rng.u(); } }
        // a wave comes in slowly, breaks, and runs back
        let wave = |p: f32| { let s = if p < 0.38 { p / 0.38 } else { 1.0 - (p - 0.38) / 0.62 }; s * s * (3.0 - 2.0 * s) };
        let (w0, w1) = (wave(self.swell[0]), wave(self.swell[1]));
        let lp = |f: f32| 1.0 - (-TAU * f / 48000.0).exp();
        let (r1, r2, s1, t1, b1) = (lp(900.0), lp(7500.0), lp(300.0 + 3800.0 * w0 * w0), lp(300.0 + 2600.0 * w1 * w1), lp(28.0));
        let (wc, wq) = (2.0 * (std::f32::consts::PI * (180.0 + 620.0 * self.slow[1]) / 48000.0).sin(), 0.35);
        let gust = 0.25 + 0.75 * self.slow[2]; let (th, st) = (lp(70.0 + 260.0 * self.crack * self.boom), lp(1800.0));
        let shiver = 0.6 + 0.8 * self.slow[3];
        for v in out.iter_mut() {
            let mut o = [0f32; 2];
            for e in 0..2 {
                let n = self.rng.f(); let z = &mut self.lp;
                if rain > 1e-5 { z[0][e] += (n - z[0][e]) * r1; z[1][e] += (n - z[0][e] - z[1][e]) * r2; o[e] += z[1][e] * 0.14 * rain * (0.75 + 0.5 * self.slow[0]) + z[0][e] * 0.10 * rain; }
                if sea > 1e-5 { z[2][e] += (n - z[2][e]) * s1; z[3][e] += (n - z[3][e]) * t1; let (a, b) = if e == 0 { (1.0, 0.6) } else { (0.6, 1.0) }; o[e] += (z[2][e] * (0.05 + 0.45 * w0) * a + z[3][e] * (0.05 + 0.4 * w1) * b) * sea; }
                if stream > 1e-5 { z[4][e] += (n - z[4][e]) * st; z[5][e] += (z[4][e] - z[5][e]) * s1.min(0.05); o[e] += (z[4][e] - z[5][e]) * 0.15 * stream; }
                if wind > 1e-5 { z[6][e] += wc * z[7][e]; let h = n * 0.5 - z[6][e] - wq * z[7][e]; z[7][e] += wc * h; o[e] += z[6][e] * 1.05 * wind * gust; }
                if thunder > 1e-5 && self.boom > 1e-3 { z[8][e] += (n - z[8][e]) * th; z[9][e] += (z[8][e] - z[9][e]) * th; o[e] += z[9][e] * 6.5 * self.boom * shiver * thunder * if e == 0 { 1.2 - self.side } else { 0.2 + self.side }; }
                o[e] += n * 0.11 * white;
                if pink > 1e-5 { let b = &mut self.pink[e]; for (i, (a, g)) in [(0.99886, 0.0555179), (0.99332, 0.0750759), (0.969, 0.153852), (0.8665, 0.3104856), (0.55, 0.5329522), (-0.7616, -0.016898)].iter().enumerate() { b[i] = a * b[i] + n * g; } let p = b[..6].iter().sum::<f32>() + b[6] + n * 0.5362; b[6] = n * 0.115926; o[e] += p * 0.06 * pink; }
                if brown > 1e-5 { z[10][e] += (n - z[10][e]) * b1; o[e] += z[10][e] * 3.4 * brown; }
            }
            for d in &mut self.drops { if d.env > 1e-5 {
                d.ph = (d.ph + d.hz / 48000.0).fract(); d.hz *= 1.0 + d.up / 48000.0 * 4.0; d.env *= d.k;
                let s = self.sine.at(d.ph) * d.env; o[0] += s * d.l; o[1] += s * d.r;
            } }
            v[0] += o[0]; v[1] += o[1];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn music(k: Kind, seed: u32, secs: usize) -> Vec<[f32; 2]> { let mut c = Composer::new(k, seed); (0..secs * 48000 / B).flat_map(|_| c.fill()).collect() }
    fn db(x: &[[f32; 2]]) -> f32 { 10.0 * (x.iter().map(|v| v[0] * v[0] + v[1] * v[1]).sum::<f32>() / (2 * x.len()) as f32 + 1e-12).log10() }
    #[test] fn focus_1() { even(Kind::Focus, 1) }
    #[test] fn focus_2() { even(Kind::Focus, 2) }
    #[test] fn calm_1() { even(Kind::Calm, 1) }
    #[test] fn calm_2() { even(Kind::Calm, 2) }
    #[test] fn sleep_1() { even(Kind::Sleep, 1) }
    #[test] fn sleep_2() { even(Kind::Sleep, 2) }
    #[test]
    fn choices_step_save_and_load() {
        let m = Mix::default(); m.load("");
        for _ in 0..20 { m.step(PULSE, 1); m.step(SKY, 1); m.step(ROWS - 1, 1); } m.step(SKY + 1, -1); m.step(DRUMS + 2, -1);
        let l = m.levels(6); assert_eq!((l.pulse, l.sounds[0], l.sounds[1], l.kit, m.left.load(Relaxed)), (1.0, 1.0, 0.0, 3, 5400));
        let n = Mix::default(); n.load(&m.save()); assert_eq!(n.save(), m.save());
        for i in 0..ROWS { let r = m.row(i); assert!(r.2.iter().all(|t| t.len() <= 38), "too wide: {:?}", r.2); }
        // a file from before the presets: its sliders go to the songs, the programs start fresh
        n.load("40 5 0 0 0 0 0 0 0 7 2 1"); let (s, f) = (n.levels(6), n.levels(1)); assert_eq!((s.pulse, s.sounds[0], s.drums, s.hat, s.kit), (0.0, 0.5, 0.0, 0.0, 0)); assert_eq!((f.pulse, f.drums, f.sounds[7]), (0.6, 0.0, 0.5));
        // one from 0.3.4: its 60 % pulse was never heard with songs
        n.load("60 1 0 0 0 0 0 0 0 7 2 1;40 0 0 0 0 0 0 0 0 0 0 0"); assert_eq!((n.levels(6).pulse, n.levels(6).drums, n.levels(6).sounds[0], n.levels(1).pulse), (0.0, 0.0, 0.1, 0.4));
        n.load("junk 99 x;500 400"); assert_eq!((n.levels(6).sounds[0], n.levels(1).pulse, n.levels(1).sounds[0]), (1.0, 1.0, 1.0));
    }
    #[test]
    fn a_preset_moves_the_sliders_and_keeps_what_is_changed() {
        let m = Mix::default(); m.load(""); m.timer.store(30, Relaxed);
        let all = || (DRUMS..ROWS - 1).map(|r| (m.strip(r).1 * 100.0).round() as i32).collect::<Vec<_>>();
        let songs = all(); let mut seen = vec![songs.clone()];
        for i in 0..PROGRAMS.len() { m.start(i); let a = all(); assert!(!seen.contains(&a), "{i} moves nothing"); seen.push(a); }
        // changed in Lo-fi: only there, still there after a visit elsewhere, and gone with R
        m.start(1); m.step(SKY, 4); m.start(2); assert_eq!(all(), seen[3]); m.start(1); assert_eq!(m.levels(2).sounds[0], 0.9); m.reset(); assert_eq!(all(), seen[2]);
        // back to the songs: nothing of it is heard there
        m.kind.store(0, Relaxed); assert!(all() == songs && m.levels(6).sounds == [0.0; SOUNDS] && m.timer.load(Relaxed) == 30);
    }
    #[test]
    fn the_own_mix_has_every_slider_and_songs_none() {
        let m = Mix::default(); m.load(""); assert!((DRUMS..ROWS).all(|r| heard(None, r)));
        let l = m.levels(6); assert!(l.pulse == 0.0 && l.drums == 0.0 && l.hat == 0.0 && l.sounds == [0.0; SOUNDS]);
        assert!(m.empty()); m.step(PULSE, 1); assert!(m.empty()); m.step(PULSE, -1);
        for r in DRUMS..ROWS - 1 { m.step(r, 1); } let l = m.levels(6); assert!(l.pulse > 0.0 && l.drums > 0.0 && l.hat > 0.0 && l.kit == 1 && l.sounds.iter().all(|v| *v > 0.0));
        let n = Mix::default(); n.load(&m.save()); assert_eq!(n.levels(6).drums, 0.1);
        // songs stay clean, whatever the sliders say; the own mix is a program with the same sliders
        assert!(!m.empty() && m.on().is_none()); let l = m.levels(0); assert!(l.pulse == 0.0 && l.drums == 0.0 && l.hat == 0.0 && l.sounds == [0.0; SOUNDS]);
        let was = m.row(DRUMS).1; m.start(OWN); assert_eq!((m.on(), program(OWN), m.row(DRUMS).1), (Some(OWN), (Kind::Quiet, "Own mix"), was)); assert!((DRUMS..ROWS).all(|r| heard(m.on(), r))); m.reset(); assert!(m.empty()); m.kind.store(0, Relaxed);
        // the page and the sound agree: Calm has no pulse, Sleep no drums
        m.start(2); m.step(PULSE, 1); assert!(!heard(m.on(), PULSE) && m.levels(3).pulse == 0.0); m.start(3); m.step(DRUMS, 5); assert!(!heard(m.on(), DRUMS) && m.levels(4).drums == 0.0);
        // the hi-hat by itself
        let mut c = Composer::new(Kind::Quiet, 4); (c.beat.drum, c.beat.hat) = (0.0, 0.5); let x: Vec<_> = (0..900).flat_map(|_| { c.fill(); c.hits }).collect(); assert!(db(&x) > -60.0);
    }
    #[test]
    fn all_of_it_over_a_loud_song_is_not_cut_off() {
        let (mut c, mut w, mut p, mut l, mut r) = (Composer::new(Kind::Quiet, 4), Weather::new(4), Pulse::new(), Limit::new(), Rng::new(3)); (c.beat.drum, c.beat.hat) = (1.9, 0.684);
        let (mut top, mut over, mut n, mut last, mut jump) = (0f32, 0, 0, 1f32, 0f32);
        for b in 0..60 * 48000 / B {
            let mut y: [[f32; 2]; B] = std::array::from_fn(|i| { let v = 0.7 * (TAU * 60.0 * (b * B + i) as f32 / 48000.0).sin() + 0.3 * r.f(); [v, v] });
            p.run(&mut y, 1.0); c.fill(); for (v, h) in y.iter_mut().zip(&c.hits) { for e in 0..2 { v[e] += h[e]; } } w.add(&mut y, &[1.0; SOUNDS], 1.4);
            l.run(&mut y); jump = jump.max(l.g - last); last = l.g; for v in y.iter().flatten() { n += 1; over += (v.abs() > 1.15) as usize; top = top.max(crate::dsp::level(*v).abs()); }
        }
        println!("highest {top:.3}, above the straight part {:.4} %", over as f32 * 100.0 / n as f32); assert!(top < 1.0 && over * 5000 < n && jump < 0.04);
        let mut q = [[0.9, -1.0]; B]; Limit::new().run(&mut q); assert_eq!(q, [[0.9, -1.0]; B]);
    }
    #[test] fn focus_mix() { mixed(0) } #[test] fn lofi_mix() { mixed(1) } #[test] fn calm_mix() { mixed(2) } #[test] fn sleep_mix() { mixed(3) } #[test] fn sound_mix() { mixed(4) }
    /// A preset as it is played: never silent, nothing cut off, and its sounds are heard but don't cover the music.
    fn mixed(i: usize) {
        let m = Mix::default(); m.load(""); m.start(i); let l = m.levels(i as u32 + 1);
        let (mut c, mut w) = (Composer::new(PROGRAMS[i].0, 5), Weather::new(5)); c.beat.kit = l.kit; [c.beat.drum, c.beat.hat] = drum_gain(&l);
        let (mut x, mut tune, mut sky) = (vec![], vec![], vec![]);
        for _ in 0..90 * 48000 / B { let t = c.fill().map(|v| v.map(|e| e * 1.4)); let mut s = [[0.0; 2]; B]; w.add(&mut s, &l.sounds, 1.4); for k in 0..B { x.push(std::array::from_fn(|e| t[k][e] + s[k][e] + c.hits[k][e])); } tune.extend(t); sky.extend(s); }
        let top = x.iter().flatten().fold(0f32, |a, v: &f32| a.max(v.abs())); let (a, t, s) = (db(&x), db(&tune), db(&sky[96000..]));
        println!("{}: {a:.1} dB, peak {top:.2}, music {t:.1}, sounds {s:.1}", PROGRAMS[i].1);
        assert!(top < 1.0 && a > -32.0 && (i == 4 || s < t - 3.0 && s > t - 17.0));
    }
    #[test] fn lofi_1() { even(Kind::Lofi, 1) }
    #[test] fn lofi_2() { even(Kind::Lofi, 2) }
    #[test]
    fn drums_keep_time_change_and_stay_level() {
        for kit in 0..KITS.len() {
            let mut c = Composer::new(Kind::Quiet, 9 + kit as u32); c.beat.kit = kit; c.beat.hat = 0.5;
            let x: Vec<[f32; 2]> = (0..150 * 48000 / B).flat_map(|_| { let m = c.fill(); assert_eq!(m, [[0.0; 2]; B]); c.hits }).collect();
            let top = x.iter().flatten().fold(0f32, |a, v| a.max(v.abs()));
            println!("kit {}: {:.1} dB, peak {top:.2}", KITS[kit], db(&x)); assert!(top < 0.95 && db(&x) > -32.0);
            let bar = 9474 * 16; let l = |b: usize, i: usize, n: usize| db(&x[b * bar + i * 9474..][..n]);
            // the first beat and both snares are always there, but for the one bar without a kick
            for b in 0..x.len() / bar - 1 { if b % 32 != 31 { assert!(l(b, 0, 4800) > -26.0, "no kick in bar {b}"); } for i in [4, 12] { assert!(l(b, i, 6000) > -28.0, "no snare in bar {b}"); } }
            let same = (1..40).filter(|b| (0..16).all(|i| (l(0, i, 9000) > -34.0) == (l(*b, i, 9000) > -34.0))).count(); assert!(same < 30, "{same} of 39 bars alike");
        }
        let mut c = Composer::new(Kind::Sleep, 3); assert!((0..2000).all(|_| { c.fill(); c.hits == [[0.0; 2]; B] }));
    }
    #[test] fn seeds_differ() { assert_ne!(music(Kind::Focus, 5, 10), music(Kind::Focus, 6, 10)); }
    /// Seven minutes: even loudness, no clipping, nothing repeated.
    fn even(k: Kind, seed: u32) {
        {
            let x = music(k, seed, 420);
            assert!(x.iter().flatten().all(|v| v.is_finite() && v.abs() < 0.98), "{k:?} {seed} peak {}", x.iter().flatten().fold(0f32, |a, v| a.max(v.abs())));
            let l: Vec<f32> = x[48000 * 20..].chunks_exact(48000 * 20).map(db).collect();
            let (lo, hi) = (l.iter().cloned().fold(0.0, f32::min), l.iter().cloned().fold(-99.0, f32::max));
            println!("{k:?} {seed}: {lo:.1} to {hi:.1} dB");
            assert!(hi - lo < 9.0 && lo > -36.0 && hi < -11.0, "{k:?} {seed}: {lo} to {hi}");
            // no two pieces of 16 s alike
            let p: Vec<_> = x[48000 * 20..].chunks_exact(768000).collect();
            for i in 0..p.len() { for j in 0..i { let (mut a, mut b, mut c) = (0f64, 0f64, 0f64); for (u, v) in p[i].iter().zip(p[j]).step_by(7) { a += (u[0] * v[0]) as f64; b += (u[0] * u[0]) as f64; c += (v[0] * v[0]) as f64; } assert!(a / (b * c).sqrt() < 0.9, "{k:?} repeats"); } }
        }
    }
    #[test]
    fn pulse_moves_only_its_part_16_times_a_second() {
        for (hz, want) in [(450.0f32, 0.4f32), (60.0, 0.9), (6000.0, 0.9)] {
            let mut p = Pulse::new(); let mut x: Vec<[f32; 2]> = vec![];
            for b in 0..300 { let mut y = std::array::from_fn(|i| [(TAU * hz * (b * B + i) as f32 / 48000.0).sin(); 2]); p.run(&mut y, 0.6); x.extend(y); }
            // loudness over one pulse, averaged over many
            let mut e = [0f32; 30]; let from = 48000 - 48000 % 3000;
            for (i, v) in x[from..from + 30 * 3000].iter().enumerate() { let k = &mut e[i % 3000 / 100]; *k = k.max(v[0].abs()); }
            let (lo, hi) = (e.iter().cloned().fold(9.0, f32::min), e.iter().cloned().fold(0.0, f32::max));
            if want < 0.5 { assert!((lo / hi - want).abs() < 0.12, "{hz}: {lo} {hi}"); } else { assert!(lo / hi > want, "{hz}: {lo} {hi}"); }
        }
    }
    #[test]
    fn sounds_are_even_loud_and_never_too_loud() {
        for i in 0..SOUNDS {
            let mut w = Weather::new(3); let mut to = [0.0; SOUNDS]; to[i] = 1.0;
            let x: Vec<[f32; 2]> = (0..90 * 48000 / B).flat_map(|_| { let mut o = [[0.0; 2]; B]; w.add(&mut o, &to, 1.0); o }).collect();
            let (l, top) = (db(&x[96000..]), x.iter().flatten().fold(0f32, |a, v| a.max(v.abs())));
            println!("sound {i}: {l:.1} dB, peak {top:.2}");
            assert!(top < 0.95 && l > -40.0 && l < -14.0, "{i}: {l} dB, peak {top}");
        }
        let mut w = Weather::new(3); let mut o = [[0.0; 2]; B]; w.add(&mut o, &[0.0; SOUNDS], 1.0); assert_eq!(o, [[0.0; 2]; B]);
    }
}
