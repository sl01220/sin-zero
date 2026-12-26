//! Test sounds, made here and not played from files, so they are exact.
use crate::dsp::B;

pub struct Test { pub name: &'static str, pub hint: &'static str }
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u32)]
pub enum Kind { Hearing = 1, Sweep, Tone, Bass, Sides, Phase, Pink, Around }
pub const TESTS: [Test; 8] = [
    Test { name: "Your hearing range", hint: "Press SPACE as soon as you hear it" },
    Test { name: "Sweep 20 Hz to 20 kHz", hint: "Should be smooth, no rattle or gaps" },
    Test { name: "Tone you set", hint: "Left/right change the pitch" },
    Test { name: "Bass drop 150 to 20 Hz", hint: "How low can your headphones go?" },
    Test { name: "Left and right", hint: "1 beep = left ear, 2 beeps = right" },
    Test { name: "Wired right?", hint: "First from the middle, then wide" },
    Test { name: "Pink noise", hint: "Even hiss, the same in both ears" },
    Test { name: "Noise around you", hint: "Walks around your head, needs 3D" },
];
/// Sweeps last this long, in seconds.
const SWEEP: f64 = 30.0; const DROP: f64 = 15.0;
/// From hearing it to the key, with the sound that waits in the buffer.
const REACT: f64 = 0.25 + crate::AHEAD as f64 / 48000.0;
/// In the ears: quiet enough for high tones nobody hears and turns up; low ones need more to be heard at all.
/// On the small speaker: about as loud as music, else nothing of it is heard.
fn amp(hz: f64, speaker: bool) -> f32 {
    let (mid, high) = if speaker { (0.35, 0.2) } else { (0.16, 0.1) };
    let k = (hz / 4000.0).log2().clamp(0.0, 1.0); let a = mid + (high - mid) * k;
    (if speaker { a } else { a.max(0.1 * (200.0 / hz.clamp(20.0, 200.0)).powf(0.7)) }) as f32
}
/// What to know about a test while the sound comes from the built-in speaker.
pub fn note(pick: usize) -> &'static str { match pick { 0 => "Speaker: high end only, low needs headphones", 4 | 5 | 7 => "Needs headphones to mean something", 1 => "Speaker: starts at 200 Hz", 3 => "Speaker: 600 to 150 Hz, bass needs headphones", _ => "Playing on the speaker" } }

pub struct Gen { pub kind: u32, speaker: bool, n: u64, phase: f64, seed: u32, pink: [f32; 7],
    /// Hearing: 0 going up from below, 1 coming down from above, 2 done; when this part starts; what was heard, 0 for nothing.
    pub stage: u32, from: f64, pub low: f32, pub high: f32 }
impl Gen {
    pub fn new(kind: u32, seed: u32, speaker: bool) -> Gen { let mut g = Gen { kind, speaker, n: 0, phase: 0.0, seed: seed | 1, pink: [0.0; 7], stage: 0, from: 0.0, low: 0.0, high: 0.0 };
        // the speaker has no low end, so nothing is asked about it
        if kind == 1 && speaker { g.stage = 1; }
        g.from = g.wait(); g }
    fn rnd(&mut self) -> f32 { self.seed ^= self.seed << 13; self.seed ^= self.seed >> 17; self.seed ^= self.seed << 5; (self.seed >> 8) as f32 / 8388608.0 - 1.0 }
    /// A silence of unknown length, so the key can't be pressed by guessing.
    fn wait(&mut self) -> f64 { self.n as f64 / 48000.0 + 2.0 + 1.5 * self.rnd().abs() as f64 }
    fn hz(&self, t: f64, set: u32) -> f64 {
        match self.kind {
            1 => { let s = t - self.from; if s < 0.0 { 0.0 } else if self.stage == 0 { 12.0 * (s / 4.0).exp2() } else if self.stage == 1 { 22000.0 * (-s / 12.0).exp2() } else { 0.0 } }
            2 => { let a = if self.speaker { 200.0 } else { 20.0f64 }; a * (20000.0 / a).powf((t / SWEEP).clamp(0.0, 1.0)) }
            3 => set as f64,
            4 => { let (a, b) = if self.speaker { (600.0, 150.0) } else { (150.0, 20.0f64) }; a * (b / a).powf((t / DROP).clamp(0.0, 1.0)) }
            _ => 0.0,
        }
    }
    /// What is heard now, for the screen.
    pub fn heard_hz(&self, set: u32) -> f32 { self.hz(self.n as f64 / 48000.0 - crate::AHEAD as f64 / 48000.0, set) as f32 }
    /// The key: "I hear it".
    pub fn heard(&mut self) {
        if self.kind != 1 { return; }
        let hz = self.hz(self.n as f64 / 48000.0 - REACT, 0) as f32;
        // too early: nothing was playing
        if hz == 0.0 { self.from = self.wait(); return; }
        if self.stage == 0 { self.low = hz; } else if self.stage == 1 { self.high = hz; } else { return; }
        self.stage += 1; self.from = self.wait();
    }
    pub fn fill(&mut self, set: u32) -> [[f32; 2]; B] {
        let mut x = [[0f32; 2]; B];
        let (beep, hiss) = if self.speaker { (0.35, 1.0) } else { (0.16, 0.7) };
        if self.kind == 1 && self.stage < 2 {
            let hz = self.hz(self.n as f64 / 48000.0, 0);
            if hz > 0.0 && (self.stage == 0 && hz > 300.0 || self.stage == 1 && hz < 3000.0) { self.stage += 1; self.from = self.wait(); }
        }
        for v in &mut x {
            let t = self.n as f64 / 48000.0;
            self.n += 1;
            *v = match self.kind {
                1..=4 => {
                    let hz = self.hz(t, set);
                    // each tone starts and ends softly: a click has every pitch in it
                    let s = match self.kind { 1 => t - self.from, 2 => (SWEEP - t).min(t), 4 => (DROP - t).min(t), _ => t };
                    if hz == 0.0 || s <= 0.0 { [0.0; 2] } else {
                        self.phase = (self.phase + hz / 48000.0).fract();
                        [(self.phase * std::f64::consts::TAU).sin() as f32 * amp(hz, self.speaker) * (s / 0.05).min(1.0) as f32; 2]
                    }
                }
                5 => {
                    // left once, right twice, every 3 s
                    let s = t % 3.0;
                    let env = |a: f64| if s > a && s < a + 0.2 { ((s - a).min(a + 0.2 - s) / 0.01).min(1.0) } else { 0.0 };
                    let w = (std::f64::consts::TAU * 660.0 * t).sin() * beep;
                    [(w * env(0.2)) as f32, (w * (env(1.5) + env(1.85))) as f32]
                }
                6 => {
                    let (p, s) = (self.pinks() * hiss, t % 4.0);
                    let e = ((s % 2.0).min(2.0 - s % 2.0) / 0.05).min(1.0) as f32;
                    [p * e, if s < 2.0 { p * e } else { -p * e }]
                }
                7 | 8 => { let p = self.pinks() * hiss; [p; 2] }
                _ => [0.0; 2],
            };
        }
        x
    }
    /// Paul Kellet's filter: white noise made pink, within 0.05 dB above 9 Hz.
    fn pinks(&mut self) -> f32 {
        let w = self.rnd(); let b = &mut self.pink;
        for (i, (a, g)) in [(0.99886, 0.0555179), (0.99332, 0.0750759), (0.969, 0.153852), (0.8665, 0.3104856), (0.55, 0.5329522), (-0.7616, -0.016898)].iter().enumerate() { b[i] = a * b[i] + w * g; }
        let o = b[..6].iter().sum::<f32>() + b[6] + w * 0.5362; b[6] = w * 0.115926;
        o * 0.11
    }
    /// The sweeps end by themselves.
    pub fn over(&self) -> bool { let t = self.n as f64 / 48000.0; self.kind == 2 && t > SWEEP + 0.3 || self.kind == 4 && t > DROP + 0.3 }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn take(g: &mut Gen, secs: f64, set: u32) -> Vec<[f32; 2]> { (0..(secs * 48000.0) as usize / B).flat_map(|_| g.fill(set)).collect() }
    fn pitch(x: &[[f32; 2]]) -> f32 { x.windows(2).filter(|w| w[0][0] < 0.0 && w[1][0] >= 0.0).count() as f32 * 48000.0 / x.len() as f32 }
    #[test]
    fn sweep_goes_from_20_to_20000_without_a_click() {
        let x = take(&mut Gen::new(2, 5, false), 30.0, 0);
        for (t, hz) in [(10.0, 200.0), (20.0, 2000.0), (29.0, 15887.0)] { let a = (t * 48000.0) as usize; let p = pitch(&x[a - 4800..a + 4800]); assert!((p / hz - 1.0).abs() < 0.06, "{t} s: {p}"); }
        assert!(x.iter().all(|v| v[0].abs() < 0.51 && v[0] == v[1]));
        assert!(x[..4800].windows(2).all(|w| (w[1][0] - w[0][0]).abs() < 0.01), "click at the start");
    }
    #[test]
    fn a_set_tone_is_exact_and_changes_smoothly() {
        let mut g = Gen::new(3, 5, false);
        assert!((pitch(&take(&mut g, 2.0, 1000)) - 1000.0).abs() < 2.0);
        let x: Vec<_> = [500, 505, 510, 600].iter().flat_map(|&h| g.fill(h)).collect();
        // the steepest place of the highest tone itself
        assert!(x.windows(2).all(|w| (w[1][0] - w[0][0]).abs() < 0.16 * std::f32::consts::TAU * 600.0 / 48000.0 * 1.02));
    }
    #[test]
    fn hearing_finds_what_a_listener_hears() {
        for (lo, hi) in [(30.0, 17000.0), (45.0, 12000.0)] {
            let mut g = Gen::new(1, 77, false);
            // this listener presses REACT seconds after the tone comes into what they hear
            let (mut since, mut blocks) = (0, 0);
            while g.stage < 2 && blocks < 20000 {
                blocks += 1; let s = g.stage; let hz = g.hz(g.n as f64 / 48000.0, 0); g.fill(0);
                if hz >= lo && hz <= hi { since += 1; } else { since = 0; }
                if since as f64 * B as f64 / 48000.0 >= REACT { g.heard(); since = 0; assert_eq!(g.stage, s + 1); }
            }
            assert!((g.low as f64 / lo - 1.0).abs() < 0.03 && (g.high as f64 / hi - 1.0).abs() < 0.03, "{} {}", g.low, g.high);
        }
        // pressed while it is silent: nothing counts. Never pressed: it ends.
        let mut g = Gen::new(1, 9, false); g.fill(0); g.heard(); assert_eq!((g.stage, g.low), (0, 0.0));
        take(&mut g, 90.0, 0); assert_eq!((g.stage, g.low, g.high), (2, 0.0, 0.0));
    }
    #[test]
    fn sides_and_phase() {
        let x = take(&mut Gen::new(5, 5, false), 3.0, 0);
        let e = |a: f64, b: f64, c: usize| x[(a * 48000.0) as usize..(b * 48000.0) as usize].iter().map(|v| v[c].abs()).sum::<f32>();
        assert!(e(0.1, 0.5, 0) > 100.0 && e(0.1, 0.5, 1) == 0.0 && e(1.4, 2.2, 1) > 200.0 && e(1.4, 2.2, 0) == 0.0);
        let x = take(&mut Gen::new(6, 5, false), 4.0, 0);
        assert!(x[..90000].iter().all(|v| v[0] == v[1]) && x[100000..180000].iter().all(|v| v[0] == -v[1]));
    }
    #[test]
    fn pink_noise_falls_3_db_an_octave() {
        let x = take(&mut Gen::new(7, 5, false), 20.0, 0);
        let mut p = vec![0f32; crate::dsp::FRAME / 2];
        for b in x.chunks_exact(crate::dsp::FRAME) { let [l, _] = crate::dsp::spectra(b.try_into().unwrap()); for (p, c) in p.iter_mut().zip(&l) { *p += c.0 * c.0 + c.1 * c.1; } }
        let d = |hz: f32| { let k = (hz / 48000.0 * crate::dsp::FRAME as f32) as usize; 10.0 * (p[k * 9 / 10..k * 11 / 10 + 1].iter().sum::<f32>() / (k * 11 / 10 + 1 - k * 9 / 10) as f32).log10() };
        for (a, b) in [(500.0, 4000.0), (1000.0, 8000.0)] { assert!((d(a) - d(b) - 9.03).abs() < 1.0, "{}", d(a) - d(b)); }
        assert!(x.iter().all(|v| v[0].abs() < 0.9));
    }
    #[test]
    fn the_speaker_gets_what_it_can_play() {
        let rms = |x: &[[f32; 2]]| (x.iter().map(|v| v[0] * v[0] + v[1] * v[1]).sum::<f32>() / x.len() as f32 / 2.0).sqrt();
        for kind in 2..=8 {
            let (s, h) = (take(&mut Gen::new(kind, 5, true), 14.0, 1000), take(&mut Gen::new(kind, 5, false), 14.0, 1000));
            assert!(s.iter().chain(&h).all(|v| v[0].abs() < 0.99 && v[1].abs() < 0.99), "{kind} clips");
            // the sound is there within half a second, and the speaker gets more of it, except of the bass
            assert!(rms(&s[..24000]) > 0.05 && rms(&h[..24000]) > 0.01, "{kind}: {} {}", rms(&s[..24000]), rms(&h[..24000])); if kind != 4 { assert!(kind == 2 || rms(&s) > 1.3 * rms(&h), "{kind}"); }
        }
        let x = take(&mut Gen::new(2, 5, true), 1.0, 0); assert!(pitch(&x) > 195.0); let mut g = Gen::new(4, 5, true); take(&mut g, 14.9, 0); assert!(g.hz(14.9, 0) > 149.0);
        // high tones stay as quiet in the ears as they were
        assert_eq!(amp(9000.0, false), 0.1); assert!((amp(20.0, false) - 0.501).abs() < 0.01);
        let mut g = Gen::new(1, 9, true); assert_eq!(g.stage, 1); take(&mut g, 5.0, 0); g.heard(); assert!(g.stage == 2 && g.low == 0.0 && g.high > 15000.0);
    }
}
