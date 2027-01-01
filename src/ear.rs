//! A tuning for headphones nobody measured, made by listening: the song that plays is heard in two ways, A and B, and the better
//! one is picked. Four parts of the sound, two rounds each: first the direction, then how far. After that three blind rounds
//! against no tuning at all, because a tuning that is not heard there is worth nothing.
use crate::phones::{Filter, Tuning};
use std::sync::Arc;

pub const NAME: &str = "Tuned by ear";
/// Bass, warmth, voices, treble, in dB.
pub type Vals = [f32; 4];
pub const PARTS: [&str; 4] = ["Bass", "Warmth", "Voices", "Treble"];
/// The bass is what most cheap ones get wrong, and it changes how the rest is heard: it comes first.
const ORDER: [usize; 4] = [0, 2, 3, 1];
/// One step of a part: the ear is finer in the middle.
const STEP: Vals = [1.2, 0.8, 0.8, 1.0];
pub const ROUNDS: usize = 8;
pub const CHECKS: usize = 3;

pub fn filters(v: &Vals) -> Vec<Filter> {
    [(1, 105.0, 0.7), (0, 260.0, 0.8), (0, 2500.0, 0.8), (2, 7000.0, 0.7)].iter().zip(v).filter(|(_, db)| **db != 0.0).map(|(&(kind, hz, q), &db)| Filter { kind, hz, db, q }).collect()
}
/// What the file keeps.
pub fn save(v: &Vals) -> String { v.map(|x| format!("{x:.1}")).join(" ") + "\n" }
pub fn load(t: &str) -> Option<Vals> { let v: Vec<f32> = t.split_whitespace().filter_map(|w| w.parse().ok()).filter(|x: &f32| x.abs() <= 12.0).collect(); v.try_into().ok() }

#[derive(Clone)]
struct At { vals: Vals, step: usize, /** Which way the first round of this part went. */ way: f32, won: usize, lost: usize }
pub struct Ear { now: At, before: Vec<At>, pub begun: bool, /** The one that is heard, 0 or 1. */ pub side: usize, pub heard: [bool; 2], flip: bool, seed: u32 }
impl Ear {
    pub fn new(seed: u32) -> Ear { Ear { now: At { vals: [0.0; 4], step: 0, way: 0.0, won: 0, lost: 0 }, before: vec![], begun: false, side: 0, heard: [true, false], flip: false, seed: seed | 1 } }
    pub fn done(&self) -> bool { self.now.step >= ROUNDS + CHECKS }
    pub fn vals(&self) -> &Vals { &self.now.vals }
    pub fn flat(&self) -> bool { self.now.vals == [0.0; 4] }
    /// Of the blind rounds: with the tuning, without it.
    pub fn score(&self) -> (usize, usize) { (self.now.won, self.now.lost) }
    /// The number of the blind round, or none while it is still tuned.
    pub fn check(&self) -> Option<usize> { (self.now.step >= ROUNDS).then(|| self.now.step - ROUNDS) }
    pub fn step(&self) -> usize { self.now.step }
    pub fn part(&self) -> usize { ORDER[(self.now.step / 2).min(3)] }
    fn two(&self) -> [Vals; 2] {
        let v = self.now.vals; if self.now.step >= ROUNDS { return [[0.0; 4], v]; }
        let p = self.part(); let with = |n: f32| { let mut v = v; v[p] = n * STEP[p]; v };
        let w = self.now.way; let r = if self.now.step.is_multiple_of(2) { [with(-3.0), with(3.0)] } else { [with(w), with(5.0 * w)] }; r
    }
    /// What is heard now. Every one of them is as loud as the song itself.
    pub fn tuning(&self) -> Arc<Tuning> { let v = if !self.begun { [0.0; 4] } else if self.done() { self.now.vals } else { self.two()[self.side ^ self.flip as usize] }; Arc::new(Tuning::even(filters(&v))) }
    fn fresh(&mut self) {
        // xorshift: which one is A must not be a pattern
        for (l, s) in [(true, 13), (false, 17), (true, 5)] { self.seed ^= if l { self.seed << s } else { self.seed >> s }; }
        self.flip = self.seed >> 16 & 1 == 1; self.side = 0; self.heard = [true, false];
    }
    /// The better one, or none: no difference.
    fn choose(&mut self, side: Option<usize>) {
        self.before.push(self.now.clone()); let pick = side.map(|s| s ^ self.flip as usize); let p = self.part(); let two = self.two(); let n = &mut self.now;
        if n.step >= ROUNDS { match pick { Some(1) => n.won += 1, Some(_) => n.lost += 1, None => {} } n.step += 1; }
        else if n.step % 2 == 0 { match pick { Some(k) => { n.vals = two[k]; n.way = if k == 1 { 1.0 } else { -1.0 }; n.step += 1; } None => { n.vals[p] = 0.0; n.step += 2; } } }
        else { if let Some(k) = pick { n.vals = two[k]; } n.step += 1; }
        // nothing was changed: there is nothing to check
        if n.step == ROUNDS && n.vals == [0.0; 4] { n.step = ROUNDS + CHECKS; }
        self.fresh();
    }
    /// A key as evdev has it. True: something else is heard now.
    pub fn key(&mut self, raw: u16, plays: bool) -> bool {
        if !self.begun { if matches!(raw, 28 | 96) && plays { self.begun = true; self.fresh(); return true; } return false; }
        if self.done() { if raw == 19 { *self = Ear::new(self.seed); self.begun = true; self.fresh(); return true; } if raw != 14 { return false; } }
        match raw {
            30 | 44 | 105 | 48 | 46 | 106 => { let s = matches!(raw, 48 | 46 | 106) as usize; let new = s != self.side; self.side = s; self.heard[s] = true; new }
            // nobody can say it before both were heard
            28 | 96 | 49 if self.both() => { self.choose((raw != 49).then_some(self.side)); true }
            14 => if let Some(b) = self.before.pop() { self.now = b; self.fresh(); true } else { false },
            _ => false,
        }
    }
    pub fn both(&self) -> bool { self.heard == [true; 2] }
}

const N: usize = 4096;
/// The spectrum of the song over the last seconds, as the ear weighs it, so that no change can win only by being louder.
#[derive(Default)]
pub struct Heard { /** For each step of the spectrum: cos and sin of it and of its double, the window's power aside, and what the ear makes of it. */ at: Vec<([f32; 4], f32)>, wait: Vec<[f32; 2]>, e: Vec<f32>, n: f32 }
/// The weighting of ITU-R BS.1770, as a power: its two filters at 48 kHz.
fn ear(hz: f64) -> f32 {
    let w = std::f64::consts::TAU * hz / 48000.0; let of = |b: [f64; 3], a: [f64; 2]| { let p = |x: f64, y: f64, z: f64| (x + y * w.cos() + z * (2.0 * w).cos()).powi(2) + (y * w.sin() + z * (2.0 * w).sin()).powi(2); p(b[0], b[1], b[2]) / p(1.0, a[0], a[1]) };
    (of([1.53512485958697, -2.69169618940638, 1.19839281085285], [-1.69065929318241, 0.73248077421585]) * of([1.0, -2.0, 1.0], [-1.99004745483398, 0.99007225036621])) as f32
}
/// Usual music, until this song was heard for a while: even in every octave up to 200 Hz, and then less and less.
fn usual(hz: f32) -> f32 { let o = 1.0 / hz.max(20.0); if hz < 30.0 { 0.0 } else if hz < 200.0 { o } else { o * (200.0 / hz).powf(0.9) } }
impl Heard {
    fn ready(&mut self) { if self.at.is_empty() { self.at = (0..N / 2).map(|k| { let w = std::f32::consts::TAU * k as f32 / N as f32; ([w.cos(), w.sin(), (2.0 * w).cos(), (2.0 * w).sin()], if k == 0 { 0.0 } else { ear(k as f64 * 48000.0 / N as f64) }) }).collect(); self.e = vec![0.0; N / 2]; self.wait.reserve(N); } }
    pub fn listen(&mut self, x: &crate::fx::Block) {
        const LONG: f32 = 12.0 * 48000.0 / N as f32;
        self.ready(); self.wait.extend(x); if self.wait.len() < N { return; }
        let (mut re, mut im) = ([0f32; N], [0f32; N]); // left as the real part, right as the other: step k and step N - k together hold the power of both sides
        for (k, ((r, i), v)) in re.iter_mut().zip(&mut im).zip(&self.wait).enumerate() { let w = 0.5 - 0.5 * (std::f32::consts::TAU * k as f32 / N as f32).cos(); (*r, *i) = (v[0] * w, v[1] * w); } self.wait.clear();
        crate::dsp::fft(&mut re, &mut im); self.n = (self.n + 1.0).min(LONG); let g = 1.0 / self.n; for (k, e) in self.e.iter_mut().enumerate() { let m = (N - k) % N; *e += (re[k] * re[k] + im[k] * im[k] + re[m] * re[m] + im[m] * im[m] - *e) * g; }
    }
    /// What makes the filtered sound as loud as the one before.
    pub fn even(&mut self, all: &[crate::fx::Bi]) -> f32 {
        self.ready(); let known = self.n > 12.0 && self.e.iter().sum::<f32>() > 1e-2; let (mut a, mut b) = (0.0, 0.0);
        for (k, ((at, w), e)) in self.at.iter().zip(&self.e).enumerate() { let e = w * if known { *e } else { usual(k as f32 * 48000.0 / N as f32) }; a += e; b += e * all.iter().map(|f| f.power(at)).product::<f32>(); }
        (a / b.max(1e-12)).sqrt().clamp(0.25, 2.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*; use crate::dsp::B; use crate::fx::Block;
    /// Goes through all of it. Says which of two is better: 0, 1 or none.
    fn sit(e: &mut Ear, mut says: impl FnMut(&Vals, &Vals) -> Option<usize>) -> usize {
        let mut n = 0; if !e.begun { assert!(!e.key(28, false) && e.key(28, true)); }
        while !e.done() { n += 1; assert!(n < 20 && !e.key(28, true) && !e.key(49, true)); let t = e.two(); let f = e.flip as usize; e.key(48, true); match says(&t[f], &t[f ^ 1]) { Some(s) => { e.key([30, 48][s], true); assert!(e.key(28, true)); } None => { assert!(e.key(49, true)); } } }
        n
    }
    #[test]
    fn a_good_ear_finds_what_is_missing() {
        let far = |a: &Vals, b: &Vals| a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum::<f32>();
        for (k, want) in [[6.0, 0.0, 0.0, -5.0], [-4.0, 2.4, -2.4, 3.0], [1.2, -4.0, 4.0, 1.0], [3.6, 1.0, 0.8, -3.0f32]].into_iter().enumerate() {
            let mut e = Ear::new(k as u32 * 77 + 5); let n = sit(&mut e, |a, b| { let (x, y) = (far(a, &want), far(b, &want)); if (x - y).abs() < 0.8 { None } else { Some((y < x) as usize) } });
            assert!(n <= ROUNDS + CHECKS && e.score() == (CHECKS, 0), "{want:?} {:?}", e.score()); for (g, w) in e.vals().iter().zip(want) { assert!((g - w).abs() <= 2.45, "{want:?} {:?}", e.vals()); }
            assert!(far(e.vals(), &want) < 0.35 * far(&[0.0; 4], &want), "{want:?} {:?}", e.vals()); assert_eq!(load(&save(e.vals())).unwrap().map(|v| (v * 10.0).round()), e.vals().map(|v| (v * 10.0).round()));
        }
        assert!(load("1 2 3").is_none() && load("").is_none() && load("1 2 3 99").is_none() && load("1 2 3 x").is_none());
    }
    #[test]
    fn no_difference_changes_nothing_and_a_guess_is_no_proof() {
        let mut e = Ear::new(9); assert_eq!(sit(&mut e, |_, _| None), 4); assert!(e.flat() && e.score() == (0, 0));
        // always the same side: the sides are mixed, so it wins about half
        let (mut won, mut all) = (0, 0); for s in 0..400 { let mut e = Ear::new(s * 7919 + 1); sit(&mut e, |_, _| Some(0)); let (a, b) = e.score(); won += a; all += a + b; } assert!((0.42..0.58).contains(&(won as f32 / all as f32)), "{won} of {all}");
    }
    #[test]
    fn one_round_back_and_once_more() {
        let mut e = Ear::new(3); e.key(28, true); assert!(!e.key(14, true)); e.key(48, true); e.key(28, true); assert_eq!(e.step(), 1); let v = *e.vals(); e.key(48, true); e.key(28, true); assert!(e.key(14, true)); assert_eq!((e.step(), *e.vals(), e.side, e.both()), (1, v, 0, false)); e.key(14, true); assert!(e.flat() && e.step() == 0);
        sit(&mut e, |_, _| Some(1)); assert!(e.done() && !e.key(48, true)); assert!(e.key(19, true) && e.step() == 0 && e.flat());
    }
    /// Loudness as BS.1770 has it, with filters of its own.
    fn loud(x: &[Block]) -> f32 {
        let run = |x: &[f32], b: [f64; 3], a: [f64; 2]| { let (mut p, mut q) = (0f64, 0f64); x.iter().map(|&v| { let v = v as f64; let y = b[0] * v + p; p = b[1] * v - a[0] * y + q; q = b[2] * v - a[1] * y; y as f32 }).collect::<Vec<f32>>() };
        let one = |e: usize| { let m: Vec<f32> = x.iter().flatten().map(|v| v[e]).collect(); let m = run(&m, [1.53512485958697, -2.69169618940638, 1.19839281085285], [-1.69065929318241, 0.73248077421585]); let m = run(&m, [1.0, -2.0, 1.0], [-1.99004745483398, 0.99007225036621]); m.iter().map(|v| v * v).sum::<f32>() / m.len() as f32 };
        10.0 * (one(0) + one(1)).log10()
    }
    /// The most that A and B differ in any round, in dB, whatever was picked before.
    fn pairs(song: &[Block]) -> f32 {
        let mut u = crate::phones::Tune::default(); let mut c = 0; let mut worst = 0f32; let from = song.len() / 2;
        let mut play = |t: Arc<Tuning>| { c += 1; let mut o = song.to_vec(); for x in &mut o { u.run(x, c, || Some(t.clone())); } loud(&o[from..]) };
        play(Arc::new(Tuning::even(vec![])));
        for s in [0u32, 5, 10, 15, 3] { let mut e = Ear::new(s + 1); e.key(28, true); while !e.done() { let a = play(e.tuning()); e.key(48, true); let b = play(e.tuning()); worst = worst.max((a - b).abs()); let up = s >> (e.step() / 2).min(3) & 1; let f = e.flip as u32; e.key(if up ^ f == 1 { 48 } else { 30 }, true); e.key(28, true); } }
        worst
    }
    /// With real songs: EAR_SONGS is a folder of raw f32 stereo files, 48 kHz.
    #[test]
    #[ignore]
    fn real_songs() {
        for f in std::fs::read_dir(std::env::var("EAR_SONGS").unwrap()).unwrap().flatten() {
            let b = std::fs::read(f.path()).unwrap(); let v: Vec<f32> = b.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect(); let song: Vec<Block> = v.chunks_exact(2 * B).map(|c| std::array::from_fn(|i| [c[2 * i], c[2 * i + 1]])).collect();
            println!("A and B differ by at most {:.2} dB: {}", pairs(&song), f.file_name().to_string_lossy());
        }
    }
    #[test]
    fn a_and_b_are_equally_loud() {
        // noise with much bass, like phonk; with little; and even
        for (low, name) in [(0.985f32, "bass"), (0.6, "bright"), (0.93, "middle")] {
            let (mut s, mut y) = (1u32, 0f32); let song: Vec<Block> = (0..900).map(|_| std::array::from_fn(|_| { s ^= s << 13; s ^= s >> 17; s ^= s << 5; let w = s as f32 / u32::MAX as f32 - 0.5; y = y * low + w * (1.0 - low); [y * 0.9 + w * 0.02; 2] })).collect();
            let d = pairs(&song); assert!(d < 0.6, "{name} {d}");
        }
    }
}
