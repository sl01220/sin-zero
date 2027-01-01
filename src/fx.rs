//! Every sound setting, and what each does. The screen only needs `SET`, `shown` and `step`.
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};
use crate::dsp::B;

pub struct Set { pub key: &'static str, pub name: &'static str, pub min: i32, pub max: i32, pub step: i32, pub start: i32, pub unit: &'static str, pub group: &'static str }
macro_rules! sets { ($($id:ident $key:literal $name:literal $min:literal $max:literal $step:literal $start:literal $unit:literal $group:literal;)*) => {
    #[allow(non_camel_case_types, clippy::upper_case_acronyms)] #[derive(Clone, Copy)] pub enum Id { $($id),* }
    pub const SET: &[Set] = &[$(Set { key: $key, name: $name, min: $min, max: $max, step: $step, start: $start, unit: $unit, group: $group }),*];
} }
sets! {
    Amount "amount" "3D amount" 0 100 10 100 "%" "3D";
    Echo "echo" "Echo" 0 300 20 100 "%" "3D";
    Spin "spin" "Spin time" 4 60 2 12 "s" "3D";
    Way "way" "Spin direction" 0 1 1 0 "left|right" "3D";
    Match "match" "Match loudness" 0 1 1 1 "off|on" "3D";
    Preset "preset" "EQ preset" 0 9 1 0 "Flat|Bass|Phonk|Vocal|Bright|Warm|Game|Lo-fi|Quiet|Own" "EQ";
    E31 "eq31" "31 Hz" -12 12 1 0 "dB" "EQ";
    E62 "eq62" "62 Hz" -12 12 1 0 "dB" "EQ";
    E125 "eq125" "125 Hz" -12 12 1 0 "dB" "EQ";
    E250 "eq250" "250 Hz" -12 12 1 0 "dB" "EQ";
    E500 "eq500" "500 Hz" -12 12 1 0 "dB" "EQ";
    E1k "eq1k" "1 kHz" -12 12 1 0 "dB" "EQ";
    E2k "eq2k" "2 kHz" -12 12 1 0 "dB" "EQ";
    E4k "eq4k" "4 kHz" -12 12 1 0 "dB" "EQ";
    E8k "eq8k" "8 kHz" -12 12 1 0 "dB" "EQ";
    E16k "eq16k" "16 kHz" -12 12 1 0 "dB" "EQ";
    Bass "bass" "Bass boost" 0 12 1 0 "dB" "TONE";
    Treble "treble" "Treble" -12 12 1 0 "dB" "TONE";
    Warm "warm" "Tube warmth" 0 100 10 0 "%" "TONE";
    Shine "shine" "Sparkle" 0 100 10 0 "%" "TONE";
    Speed "speed" "Speed" 50 150 5 100 "%" "SPEED";
    Pitch "pitch" "Pitch" -12 12 1 0 "semitones" "SPEED";
    Link "link" "Pitch follows speed" 0 1 1 1 "no|yes" "SPEED";
    Width "width" "Stereo width" 0 200 10 100 "%" "EARS";
    Balance "balance" "Balance" -100 100 10 0 "right+" "EARS";
    Cross "cross" "Crossfeed" 0 100 10 0 "%" "EARS";
    Swap "swap" "Swap left/right" 0 1 1 0 "off|on" "EARS";
    Night "night" "Night mode" 0 100 10 0 "%" "LEVEL";
    Even "even" "Even out songs" 0 1 1 0 "off|on" "LEVEL";
    Gain "gain" "Extra gain" -12 12 1 0 "dB" "LEVEL";
    Bright "bright" "Brightness" 10 100 5 75 "%" "SCREEN";
    Accent "accent" "Accent" 0 5 1 3 "red|green|blue|cyan|magenta|yellow" "SCREEN";
    Dark "dark" "Screen off after" 0 4 1 3 "never|15 s|30 s|1 min|5 min" "SCREEN";
    Saver "saver" "Battery saver" 0 1 1 1 "off|on" "SCREEN";
    Wire "wire" "Headset button" 0 1 1 0 "off|on" "SCREEN";
    Stay "stay" "Play after leaving" 0 1 1 1 "off|on" "SCREEN";
    Blend "blend" "Fade songs" 0 12 1 4 "s" "NEXT";
    Trim "trim" "Skip silence" 0 1 1 1 "off|on" "NEXT";
}
pub const N: usize = SET.len();
const FREQ: [f32; 10] = [31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];
const PRESETS: [[i32; 10]; 9] = [[0; 10], [6, 6, 4, 1, 0, 0, 0, 0, 0, 0], [8, 7, 3, -2, -2, 0, 1, 3, 4, 3], [-3, -2, -1, 0, 2, 4, 4, 2, 0, -1], [-1, -1, 0, 0, 0, 1, 2, 4, 5, 6],
    [2, 3, 3, 2, 1, 0, -1, -2, -3, -4], [3, 4, 1, -1, -1, 0, 3, 5, 3, 1], [-8, -3, 2, 4, 3, 1, -2, -6, -10, -12], [7, 5, 2, 0, -1, 0, 1, 2, 4, 5]];

/// Whether a setting does anything now: some belong to a 3D mode, speed and pitch only to songs. `endless`: a program plays.
#[allow(dead_code)]
pub fn heard(i: usize, mode: crate::player::Mode, endless: bool) -> bool {
    use crate::player::Mode;
    let is = |list: &[Id]| list.iter().any(|x| *x as usize == i);
    if is(&[Id::Amount, Id::Echo, Id::Match]) { mode != Mode::Off } else if is(&[Id::Spin, Id::Way]) { mode == Mode::Spin }
    else if is(&[Id::Cross]) { mode == Mode::Off } else if is(&[Id::Speed, Id::Pitch, Id::Link]) { !endless } else { true }
}
pub struct Sets([AtomicI32; N]);
impl Default for Sets { fn default() -> Sets { Sets(std::array::from_fn(|i| AtomicI32::new(SET[i].start))) } }
impl Sets {
    pub fn get(&self, i: Id) -> i32 { self.0[i as usize].load(Relaxed) }
    pub fn raw(&self, i: usize) -> i32 { self.0[i].load(Relaxed) }
    pub fn put(&self, i: usize, v: i32) {
        self.0[i].store(v.clamp(SET[i].min, SET[i].max), Relaxed);
        let (p, e) = (Id::Preset as usize, Id::E31 as usize);
        if i == p && let Some(b) = PRESETS.get(v as usize) { for (k, v) in b.iter().enumerate() { self.0[e + k].store(*v, Relaxed); } }
        // moving a band makes it your own, unless it is a preset again
        if (e..e + 10).contains(&i) { let now: [i32; 10] = std::array::from_fn(|k| self.raw(e + k)); self.0[p].store(PRESETS.iter().position(|b| *b == now).unwrap_or(9) as i32, Relaxed); }
    }
    pub fn step(&self, i: usize, way: i32) {
        let (s, v) = (&SET[i], self.raw(i));
        let list = s.unit.contains('|');
        let v = v + way * s.step;
        self.put(i, if list { let n = s.max - s.min + 1 - (i == Id::Preset as usize) as i32; v.rem_euclid(n) } else { v });
    }
    pub fn reset(&self, i: usize) { self.put(i, SET[i].start); }
    pub fn shown(&self, i: usize) -> String {
        let (s, v) = (&SET[i], self.raw(i));
        if s.unit.contains('|') { return s.unit.split('|').nth((v - s.min) as usize).unwrap_or("?").into(); }
        if i == Id::Blend as usize && v == 0 { return "off".into(); }
        if i == Id::Balance as usize { return match v { 0 => "middle".into(), v if v > 0 => format!("right {v}%"), v => format!("left {}%", -v) }; }
        format!("{}{v}{}{}", if s.min < 0 && v > 0 { "+" } else { "" }, if s.unit == "%" { "" } else { " " }, s.unit)
    }
    /// The brightness is not ours to keep: it belongs to the whole device.
    pub fn save(&self) -> String { (0..N).filter(|&i| i != Id::Bright as usize).map(|i| format!("{} {}\n", SET[i].key, self.raw(i))).collect() }
    pub fn load(&self, t: &str) {
        for l in t.lines() { if let Some((k, v)) = l.split_once(' ') && let (Some(i), Ok(v)) = (SET.iter().position(|s| s.key == k), v.trim().parse()) && i != Id::Preset as usize && i != Id::Bright as usize { self.put(i, v); } }
    }
    /// How fast the samples run (pitch), and how much ffmpeg must stretch the rest.
    pub fn rates(&self) -> (f32, f32) {
        let (s, p) = (self.get(Id::Speed) as f32 / 100.0, 2f32.powf(self.get(Id::Pitch) as f32 / 12.0));
        if self.get(Id::Link) == 1 { (s * p, 1.0 / p) } else { (p, s / p) }
    }
}

/// A whole sound with one key: every sound setting, the 3D mode and the room. What is not named stands at its start.
pub struct Whole { pub name: &'static str, pub says: &'static str, mode: u32, size: u32, set: &'static [(Id, i32)] }
pub const WHOLE: [Whole; 9] = [
    Whole { name: "FLAT", says: "the song as it was made", mode: 0, size: 2, set: &[] },
    Whole { name: "SLOWED", says: "slow, deep, in a big room", mode: 1, size: 1, set: &[(Id::Speed, 85), (Id::Echo, 150), (Id::Bass, 3), (Id::Warm, 20), (Id::Gain, 1)] },
    Whole { name: "NIGHTCORE", says: "fast, high and bright", mode: 0, size: 2, set: &[(Id::Speed, 125), (Id::Treble, 2), (Id::Shine, 20), (Id::Width, 120)] },
    Whole { name: "8D", says: "goes round your head", mode: 2, size: 1, set: &[(Id::Spin, 10), (Id::Echo, 80), (Id::Bass, 2)] },
    Whole { name: "CONCERT", says: "a huge hall", mode: 1, size: 2, set: &[(Id::Echo, 180), (Id::Bass, 3), (Id::Treble, 2), (Id::Width, 120)] },
    Whole { name: "BASS", says: "as low as it goes", mode: 0, size: 2, set: &[(Id::Preset, 1), (Id::Bass, 5), (Id::Warm, 20), (Id::Gain, 2)] },
    Whole { name: "VOICE", says: "the singer in front", mode: 0, size: 2, set: &[(Id::Preset, 3), (Id::Width, 70), (Id::Even, 1), (Id::Gain, 6)] },
    Whole { name: "OLD TAPE", says: "warm, dull, a bit slow", mode: 0, size: 2, set: &[(Id::Preset, 7), (Id::Warm, 50), (Id::Width, 70), (Id::Speed, 95), (Id::Gain, 4)] },
    Whole { name: "LATE NIGHT", says: "clear when it is quiet", mode: 0, size: 2, set: &[(Id::Preset, 8), (Id::Night, 60), (Id::Even, 1), (Id::Cross, 40), (Id::Gain, 8)] },
];
type State = ([i32; N], u32, u32);
fn screen(i: usize) -> bool { matches!(SET[i].group, "SCREEN" | "NEXT") }
/// Which whole preset is on: 0 is none. `own`: how it sounded before, and will again after the last one.
pub struct Presets { pub at: usize, own: State, now: State }
impl Presets {
    fn state(s: &Sets, mode: u32, size: u32) -> State { (std::array::from_fn(|i| if screen(i) { 0 } else { s.raw(i) }), mode, size) }
    /// `saved`: what `save` gave. The settings themselves are already loaded.
    pub fn new(s: &Sets, mode: u32, size: u32, saved: &str) -> Presets {
        let now = Presets::state(s, mode, size); let mut own = now; let mut at = 0;
        for l in saved.lines() { if let Some((k, v)) = l.split_once(' ') && let Ok(v) = v.trim().parse::<i32>() { match k {
            "on" => at = (v.max(0) as usize).min(WHOLE.len()),
            // written up to 0.7.6, before FLAT became the first one
            "at" => at = if v > 0 { (v as usize).saturating_add(1).min(WHOLE.len()) } else { 0 },
            "mode" => own.1 = v.clamp(0, 2) as u32, "size" => own.2 = v.clamp(0, 2) as u32,
            _ => if let Some(i) = SET.iter().position(|s| s.key == k) && !screen(i) { own.0[i] = v.clamp(SET[i].min, SET[i].max); },
        } } }
        Presets { at, own: if at > 0 { own } else { now }, now }
    }
    pub fn save(&self) -> String { format!("on {}
mode {}
size {}
", self.at, self.own.1, self.own.2) + &(0..N).filter(|&i| !screen(i)).map(|i| format!("{} {}\n", SET[i].key, self.own.0[i])).collect::<String>() }
    /// The next one, and after the last your own sound again. Gives the mode and the room.
    pub fn next(&mut self, s: &Sets, mode: u32, size: u32) -> (u32, u32) {
        self.tuned(s, mode, size); if self.at == 0 { self.own = Presets::state(s, mode, size); }
        self.at = (self.at + 1) % (WHOLE.len() + 1);
        self.now = if self.at == 0 { self.own } else {
            let w = &WHOLE[self.at - 1]; let t = Sets::default(); for (i, v) in w.set { t.put(*i as usize, *v); }
            // these two belong to your ears and your headphones, not to a sound
            for i in [Id::Balance, Id::Swap] { t.put(i as usize, self.own.0[i as usize]); }
            Presets::state(&t, w.mode, w.size)
        };
        for i in (0..N).filter(|&i| !screen(i)) { s.0[i].store(self.now.0[i], Relaxed); }
        (self.now.1, self.now.2)
    }
    /// Any change by hand makes it your own sound: no preset is on then.
    pub fn tuned(&mut self, s: &Sets, mode: u32, size: u32) { if self.at > 0 && Presets::state(s, mode, size) != self.now { self.at = 0; } }
}

#[derive(Clone, Copy, Default)]
pub struct Bi { c: [f32; 5], z: [[f32; 2]; 2] }
impl Bi {
    /// 0 bell, 1 low shelf, 2 high shelf.
    pub fn set(&mut self, kind: u8, f: f32, q: f32, db: f32) {
        let (a, w) = (10f32.powf(db / 40.0), std::f32::consts::TAU * f / 48000.0);
        let (sn, cs) = w.sin_cos(); let al = sn / (2.0 * q);
        let (b0, b1, b2, a0, a1, a2) = if kind == 0 { (1.0 + al * a, -2.0 * cs, 1.0 - al * a, 1.0 + al / a, -2.0 * cs, 1.0 - al / a) } else {
            let (k, c) = (2.0 * a.sqrt() * al, if kind == 1 { cs } else { -cs });
            let s = if kind == 1 { 1.0 } else { -1.0 };
            (a * ((a + 1.0) - (a - 1.0) * c + k), s * 2.0 * a * ((a - 1.0) - (a + 1.0) * c), a * ((a + 1.0) - (a - 1.0) * c - k), (a + 1.0) + (a - 1.0) * c + k, -s * 2.0 * ((a - 1.0) + (a + 1.0) * c), (a + 1.0) + (a - 1.0) * c - k)
        };
        self.c = [b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0];
    }
    /// How much of the power at one frequency comes through: cos and sin of its step, and of the double.
    pub fn power(&self, &[c1, s1, c2, s2]: &[f32; 4]) -> f32 {
        let c = self.c;
        ((c[0] + c[1] * c1 + c[2] * c2).powi(2) + (c[1] * s1 + c[2] * s2).powi(2)) / ((1.0 + c[3] * c1 + c[4] * c2).powi(2) + (c[3] * s1 + c[4] * s2).powi(2))
    }
    #[cfg(test)]
    pub fn poles(&self) -> [f32; 2] { [self.c[3], self.c[4]] }
    /// A whole block, both sides side by side: the chip does the two in one step.
    pub fn go(&mut self, x: &mut Block) {
        let c = self.c; let [mut p, mut q] = self.z;
        for v in x.iter_mut() {
            let y: [f32; 2] = std::array::from_fn(|e| c[0] * v[e] + p[e]);
            p = std::array::from_fn(|e| c[1] * v[e] - c[3] * y[e] + q[e]);
            q = std::array::from_fn(|e| c[2] * v[e] - c[4] * y[e]);
            *v = y;
        }
        self.z = [p, q];
    }
}
pub type Block = [[f32; 2]; B];
/// Moves towards its setting a little every block, so nothing clicks.
fn near(now: &mut f32, to: f32) -> bool { if (*now - to).abs() < 0.01 { let c = *now != to; *now = to; c } else { *now += (to - *now) * 0.25; true } }

pub struct Before { eq: [Bi; 12], db: [f32; 12], pre: f32, warm: f32, shine: f32, hp: [f32; 2], sg: f32, width: f32, song: f32, sg2: f32 }
impl Before {
    pub fn new() -> Before { let mut b = Before { eq: [Bi::default(); 12], db: [0.0; 12], pre: 1.0, warm: 0.0, shine: 0.0, hp: [0.0; 2], sg: 1.0, width: 1.0, song: 0.0, sg2: 1.0 }; for i in 0..12 { b.tune(i); } b }
    fn tune(&mut self, i: usize) { match i { 10 => self.eq[i].set(1, 90.0, 0.7, self.db[i]), 11 => self.eq[i].set(2, 6000.0, 0.7, self.db[i]), _ => self.eq[i].set(0, FREQ[i], 1.41, self.db[i]) } }
    /// Tone and width, before the room.
    pub fn run(&mut self, x: &mut Block, s: &Sets) {
        for i in 0..12 { let to = match i { 10 => s.get(Id::Bass), 11 => s.get(Id::Treble), _ => s.raw(Id::E31 as usize + i) } as f32; if near(&mut self.db[i], to) { self.tune(i); } }
        // makes room for what the EQ lifts
        let up = self.db[..10].iter().cloned().fold(0.0, f32::max) + self.db[10].max(0.0) * 0.6 + self.db[11].max(0.0) * 0.4;
        let pre = 10f32.powf(-up * 0.6 / 20.0);
        near(&mut self.warm, s.get(Id::Warm) as f32); near(&mut self.shine, s.get(Id::Shine) as f32);
        let mut w = self.width * 100.0; near(&mut w, s.get(Id::Width) as f32); let (w0, w1) = (self.width, w / 100.0); self.width = w1;
        let (p0, d, sh) = (self.pre, 1.0 + self.warm * 0.05, self.shine * 0.03); self.pre = pre;
        let on = s.get(Id::Even) == 1;
        for (n, v) in x.iter_mut().enumerate() { let g = p0 + (pre - p0) * (n as f32 / B as f32); *v = [v[0] * g, v[1] * g]; }
        for (q, db) in self.eq.iter_mut().zip(&self.db) { if *db != 0.0 { q.go(x); } }
        for (n, v) in x.iter_mut().enumerate() {
            let k = n as f32 / B as f32;
            if self.warm > 0.0 || sh > 0.0 { for e in 0..2 {
                let mut y = v[e];
                // even overtones, like a tube: the curve leans to one side
                if self.warm > 0.0 { let t = y * d + 0.15 * (d - 1.0) * y * y; y = t.tanh() / (1.0 + (d - 1.0) * 0.6); }
                if sh > 0.0 { self.hp[e] += (y - self.hp[e]) * 0.4; let h = y - self.hp[e]; y += sh * (h * 6.0).tanh() * h.abs().sqrt() * 0.35; }
                v[e] = y;
            } }
            let (m, q) = ((v[0] + v[1]) / 2.0, (v[0] - v[1]) / 2.0 * (w0 + (w1 - w0) * k));
            *v = [m + q, m - q];
            // slow: a quiet song comes up, a loud one down
            self.song += (m * m + q * q - self.song) * 0.000005;
            let to = if on && self.song > 1e-6 { (0.12 / self.song.sqrt()).clamp(0.4, 2.5) } else { 1.0 };
            self.sg2 += (to - self.sg2) * 0.00002;
            *v = [v[0] * self.sg2, v[1] * self.sg2];
        }
    }
}
pub struct After { cross: f32, low: [f32; 2], line: [[f32; 2]; 16], at: usize, env: f32, g: [f32; 2] }
impl After {
    pub fn new() -> After { After { cross: 0.0, low: [0.0; 2], line: [[0.0; 2]; 16], at: 0, env: 0.0, g: [1.0; 2] } }
    /// Ears and level, after the room. `plain`: no room, so crossfeed may work.
    pub fn run(&mut self, x: &mut Block, s: &Sets, plain: bool) {
        near(&mut self.cross, if plain { s.get(Id::Cross) as f32 } else { 0.0 });
        let (c, night, b) = (self.cross / 100.0 * 0.6, s.get(Id::Night) as f32 / 100.0, s.get(Id::Balance) as f32 / 100.0);
        let gain = 10f32.powf(s.get(Id::Gain) as f32 / 20.0);
        let to = [gain * (1.0 - b.max(0.0)), gain * (1.0 + b.min(0.0))];
        let swap = s.get(Id::Swap) == 1;
        for v in x.iter_mut() {
            if c > 0.0 {
                // each ear also hears the other side: later, softer and duller, as from a real speaker
                let old = self.line[self.at]; self.line[self.at] = *v; self.at = (self.at + 1) % 14;
                for e in 0..2 { self.low[e] += (old[1 - e] - self.low[e]) * 0.088; }
                *v = [(v[0] + self.low[0] * c) / (1.0 + c * 0.5), (v[1] + self.low[1] * c) / (1.0 + c * 0.5)];
            }
            let p = v[0].abs().max(v[1].abs());
            self.env += (p - self.env) * if p > self.env { 0.004 } else { 0.00006 };
            if night > 0.0 { let g = (0.18 / self.env.max(0.02)).powf(0.65 * night); *v = [v[0] * g, v[1] * g]; }
            for e in 0..2 { self.g[e] += (to[e] - self.g[e]) * 0.002; v[e] *= self.g[e]; }
            if swap { v.swap(0, 1); }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tone(f: f32, s: &Sets) -> f32 {
        let (mut b, mut a, mut e, mut n) = (Before::new(), After::new(), 0f32, 0);
        for k in 0..300 { let mut x: Block = std::array::from_fn(|i| [0.02 * (std::f32::consts::TAU * f * (k * B + i) as f32 / 48000.0).sin(); 2]); b.run(&mut x, s); a.run(&mut x, s, true); if k > 200 { e += x.iter().map(|v| v[0] * v[0]).sum::<f32>(); n += B; } }
        20.0 * ((e / n as f32 * 2.0).sqrt() / 0.02).log10()
    }
    #[test]
    fn whole_presets_go_round_and_a_change_by_hand_ends_them() {
        let s = Sets::default(); s.put(Id::Bass as usize, 7); s.put(Id::Balance as usize, -20); s.put(Id::Accent as usize, 1); let mine = s.save();
        let mut p = Presets::new(&s, 2, 0, ""); let (mut m, mut z) = (2, 0); let mut seen = vec![mine.clone()];
        for k in 1..=WHOLE.len() {
            (m, z) = p.next(&s, m, z); assert_eq!(p.at, k); p.tuned(&s, m, z); assert_eq!(p.at, k); assert!(!seen.contains(&s.save())); seen.push(s.save());
            assert!(s.get(Id::Balance) == -20 && s.get(Id::Accent) == 1); for (i, v) in WHOLE[k - 1].set { assert_eq!(s.get(*i), *v); }
            // the light is no part of the sound; closed and opened again it is still on
            s.put(Id::Accent as usize, 2); p.tuned(&s, m, z); assert_eq!(p.at, k); s.put(Id::Accent as usize, 1); p = Presets::new(&s, m, z, &p.save()); assert_eq!(p.at, k);
        }
        (m, z) = p.next(&s, m, z); assert!(p.at == 0 && (m, z) == (2, 0) && s.save() == mine);
        for change in 0..3 {
            (m, z) = p.next(&s, m, z); assert_eq!(p.at, 1); let (s, mut m, mut z) = (&s, m, z); match change { 0 => s.step(Id::E1k as usize, 1), 1 => m = (m + 1) % 3, _ => z = 0 } p.tuned(s, m, z); assert_eq!(p.at, 0); let (now, was) = (s.save(), (m, z));
            // the tuned sound stays, and is the one that comes back
            for _ in 0..=WHOLE.len() { (m, z) = p.next(s, m, z); } assert!(p.at == 0 && (m, z) == was && s.save() == now);
        }
    }
    #[test]
    fn flat_is_first_and_leaves_the_song_alone() {
        let s = Sets::default(); for i in 0..N { s.put(i, SET[i].max); }
        let (m, _) = Presets::new(&s, 2, 0, "").next(&s, 2, 0); assert!(WHOLE[0].name == "FLAT" && m == 0);
        for i in (0..N).filter(|&i| !screen(i) && i != Id::Balance as usize && i != Id::Swap as usize) { assert_eq!(s.raw(i), SET[i].start, "{}", SET[i].key); }
        s.put(Id::Balance as usize, 0); s.put(Id::Swap as usize, 0);
        for f in [40.0, 1000.0, 9000.0] { assert!(tone(f, &s).abs() < 0.05, "{f}"); }
        // an older file still means the same preset
        for (t, name) in [("at 1\n", "SLOWED"), ("at 8\n", "LATE NIGHT"), ("on 1\n", "FLAT")] { assert_eq!(WHOLE[Presets::new(&s, 0, 2, t).at - 1].name, name); }
        assert_eq!(Presets::new(&s, 0, 2, "at 0\n").at, 0);
    }
    #[test]
    fn what_is_heard_in_each_mode() {
        use crate::player::Mode; let off = |m, e| (0..N).filter(|&i| !heard(i, m, e)).map(|i| SET[i].key).collect::<Vec<_>>();
        assert_eq!(off(Mode::Off, false), ["amount", "echo", "spin", "way", "match"]); assert_eq!(off(Mode::Room, false), ["spin", "way", "cross"]);
        assert_eq!(off(Mode::Spin, false), ["cross"]); assert_eq!(off(Mode::Spin, true), ["speed", "pitch", "link", "cross"]);
    }
    #[test]
    fn flat_changes_nothing_and_bands_lift_their_place() {
        let s = Sets::default();
        for f in [40.0, 1000.0, 9000.0] { assert!(tone(f, &s).abs() < 0.05, "{f}: {}", tone(f, &s)); }
        s.put(Id::E1k as usize, 6);
        let (at, off) = (tone(1000.0, &s), tone(62.0, &s));
        assert!((at - off - 6.0).abs() < 0.5, "{at} {off}");
        assert_eq!(s.shown(Id::Preset as usize), "Own");
        s.reset(Id::Preset as usize); s.put(Id::Bass as usize, 10);
        assert!(tone(35.0, &s) - tone(2000.0, &s) > 8.5);
    }
    #[test]
    fn nothing_blows_up() {
        for hi in [true, false] {
            let s = Sets::default(); for i in 0..N { s.put(i, if hi { SET[i].max } else { SET[i].min }); }
            let (mut b, mut a, mut r) = (Before::new(), After::new(), 1u32);
            for k in 0..400 { let mut x: Block = std::array::from_fn(|_| { r = r.wrapping_mul(1664525).wrapping_add(1013904223); let v = if k % 90 < 60 { (r >> 16) as f32 / 32768.0 - 1.0 } else { 0.0 }; [v, -v] }); b.run(&mut x, &s); a.run(&mut x, &s, true); assert!(x.iter().all(|v| v[0].is_finite() && v[0].abs() < 40.0), "{k} {hi}"); }
        }
    }
    #[test]
    fn saved_and_loaded() {
        let s = Sets::default(); s.put(Id::Preset as usize, 2); s.put(Id::Speed as usize, 80); s.put(Id::E4k as usize, -5);
        let t = Sets::default(); t.load(&s.save());
        assert!((0..N).all(|i| s.raw(i) == t.raw(i)));
        t.load("speed 9999\nnope 3\nbass x\n"); assert_eq!(t.get(Id::Speed), 150);
        let p = Sets::default(); p.put(Id::Speed as usize, 80); assert_eq!(p.rates(), (0.8, 1.0)); p.put(Id::Link as usize, 0); assert_eq!(p.rates(), (1.0, 0.8));
    }
}
