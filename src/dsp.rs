//! The song through a room: two speakers in, two ears out, for 72 directions of the head.
pub const B: usize = 512;
const N: usize = B * 2;
const PARTS: usize = 4;
pub const YAWS: usize = 72;
pub const SIZES: usize = 3;
/// Blocks of the long echo, and how loud it is in each size.
const TAIL: usize = 32;
const ECHO: [f32; SIZES] = [0.0, 0.17, 0.34];
/// Where the loudness match starts for each size, measured on real songs.
/// Samples a sound straight ahead takes to the ears: the plain song waits as long when it is mixed in.
const LEAD: usize = 52;
const START: [f32; SIZES] = [0.95, 0.78, 0.59];
pub type C = (f32, f32);
fn mul(a: C, b: C) -> C { (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0) }

fn fft(a: &mut [C; N], inv: bool) {
    static TW: std::sync::OnceLock<Vec<C>> = std::sync::OnceLock::new();
    let tw = TW.get_or_init(|| (0..N / 2).map(|k| { let (s, c) = (std::f64::consts::TAU / N as f64 * k as f64).sin_cos(); (c as f32, s as f32) }).collect());
    let mut j = 0;
    for i in 1..N { let mut b = N >> 1; while j & b != 0 { j ^= b; b >>= 1; } j |= b; if i < j { a.swap(i, j); } }
    let mut len = 2;
    while len <= N {
        for s in a.chunks_exact_mut(len) {
            let (l, r) = s.split_at_mut(len / 2);
            for ((x, y), w) in l.iter_mut().zip(r).zip(tw.iter().step_by(N / len)) {
                let t = mul(*y, (w.0, if inv { w.1 } else { -w.1 }));
                (*y, *x) = ((x.0 - t.0, x.1 - t.1), (x.0 + t.0, x.1 + t.1));
            }
        }
        len *= 2;
    }
}
/// The spectra of two real signals from one FFT of a + ib.
fn split(z: &[C; N]) -> [Vec<C>; 2] {
    let (mut a, mut b) = (Vec::with_capacity(B + 1), Vec::with_capacity(B + 1));
    for k in 0..=B {
        let (p, q) = (z[k], z[(N - k) % N]);
        a.push(((p.0 + q.0) / 2.0, (p.1 - q.1) / 2.0));
        b.push(((p.1 + q.1) / 2.0, (q.0 - p.0) / 2.0));
    }
    [a, b]
}

pub const FRAME: usize = N;
/// Left and right of one windowed piece, as spectra. A sine at full level comes out near 1.
pub fn spectra(x: &[[f32; 2]; N]) -> [Vec<C>; 2] {
    let mut z = [(0.0, 0.0); N];
    for (n, z) in z.iter_mut().enumerate() { let w = (0.5 - 0.5 * (std::f32::consts::TAU * n as f32 / N as f32).cos()) * 4.0 / N as f32; *z = (x[n][0] * w, x[n][1] * w); }
    fft(&mut z, false);
    split(&z)
}
/// Impulses [set][speaker][ear], `parts` blocks long, as spectra.
fn load(t: &[u8], sets: usize, parts: usize) -> Vec<C> {
    let k = f32::from_le_bytes(t[..4].try_into().unwrap());
    let v = |i: usize| i16::from_le_bytes([t[4 + i * 2], t[5 + i * 2]]) as f32 * k;
    let mut spec = Vec::with_capacity(sets * 2 * parts * 2 * (B + 1));
    for y in 0..sets { for i in 0..2 { for p in 0..parts {
        let mut z = [(0.0, 0.0); N];
        for (n, z) in z[..B].iter_mut().enumerate() { *z = (v(((y * 2 + i) * 2) * B * parts + p * B + n), v(((y * 2 + i) * 2 + 1) * B * parts + p * B + n)); }
        fft(&mut z, false);
        for e in split(&z) { spec.extend(e); }
    } } }
    spec
}
pub struct Room { spec: Vec<C>, tail: Vec<C>, old: [[f32; 2]; B], hist: Vec<[Vec<C>; 2]>, at: usize, yaw: usize, wet: bool, even: [f32; SIZES], had: [f32; 2], low: [[f32; 2]; 2], pub fixed: bool,
    /// Set from outside: 0 to 1 of the room, how much echo, and whether to match the loudness.
    pub amount: f32, pub echo: f32, pub even_out: bool, mixed: f32, dry: [[f32; 2]; LEAD] }
impl Room {
    pub fn new() -> Room {
        Room { spec: load(include_bytes!("../assets/room.bin"), YAWS * SIZES, PARTS), tail: load(include_bytes!("../assets/tail.bin"), 1, TAIL), old: [[0.0; 2]; B], hist: vec![[vec![(0.0, 0.0); B + 1], vec![(0.0, 0.0); B + 1]]; PARTS + TAIL], at: 0, yaw: 0, wet: false, even: START, had: [0.0; 2], low: [[0.0; 2]; 2], fixed: false, amount: 1.0, echo: 1.0, even_out: true, mixed: 1.0, dry: [[0.0; 2]; LEAD] }
    }
    fn echo_of(&self, size: usize) -> f32 { (ECHO[size] + (self.echo - 1.0).max(0.0) * 0.12) * self.echo.min(1.0) }
    fn ears(&self, yaw: usize) -> [[f32; 2]; B] {
        let (mut l, mut r) = (vec![(0.0f32, 0.0f32); B + 1], vec![(0.0f32, 0.0f32); B + 1]);
        let mut add = |spec: &[C], set: usize, parts: usize, late: usize, k: f32| for i in 0..2 { for p in 0..parts {
            let x = &self.hist[(self.at + self.hist.len() - p - late) % self.hist.len()][i];
            let o = (((set * 2 + i) * parts + p) * 2) * (B + 1);
            for (e, y) in [&mut l, &mut r].into_iter().enumerate() {
                for ((y, x), h) in y.iter_mut().zip(x).zip(&spec[o + e * (B + 1)..]) { let m = mul(*x, *h); y.0 += m.0 * k; y.1 += m.1 * k; }
            }
        } };
        add(&self.spec, yaw, PARTS, 0, 1.0);
        let e = self.echo_of(yaw / YAWS); if e > 0.0 { add(&self.tail, 0, TAIL, PARTS - 1, e); }
        // both ears back with one FFT: left + i right
        let mut z = [(0.0, 0.0); N];
        for k in 0..=B { z[k] = (l[k].0 - r[k].1, l[k].1 + r[k].0); if k > 0 && k < B { z[N - k] = (l[k].0 + r[k].1, r[k].0 - l[k].1); } }
        fft(&mut z, true);
        std::array::from_fn(|n| [z[B + n].0 / N as f32, z[B + n].1 / N as f32])
    }
    /// One block. `yaw`: how far the head is turned left, in 5-degree steps, plus 72 for each size
    /// of room above the first; None: the plain song.
    /// Every change fades over the block.
    pub fn run(&mut self, x: &[[f32; 2]; B], yaw: Option<usize>) -> [[f32; 2]; B] {
        let mut z = [(0.0, 0.0); N];
        for n in 0..B { z[n] = (self.old[n][0], self.old[n][1]); z[B + n] = (x[n][0], x[n][1]); }
        fft(&mut z, false);
        self.at = (self.at + 1) % self.hist.len();
        self.hist[self.at] = split(&z);
        self.old = *x;
        let (was, had) = (self.yaw, self.wet);
        if let Some(y) = yaw { self.yaw = y % (YAWS * SIZES); }
        self.wet = yaw.is_some();
        let mut new = if self.wet { self.ears(self.yaw) } else { *x };
        let mut old = if (had, was) == (self.wet, self.yaw) { new } else if had { self.ears(was) } else { *x };
        // as loud as the plain song, over about 4 s; the bass is the same in both, so it does not count
        if self.fixed || !self.even_out { self.even = [1.0; SIZES]; }
        let (z, before) = (self.yaw / YAWS, self.even);
        if self.wet && !self.fixed && self.even_out {
            for (j, s) in [x, &new].into_iter().enumerate() { for v in s { for e in 0..2 { self.low[j][e] += (v[e] - self.low[j][e]) * 0.026; self.had[j] += ((v[e] - self.low[j][e]).powi(2) - self.had[j]) * 0.000003; } } }
            if was / YAWS != z || !had { self.had = [0.0; 2]; }
            if self.had[0] > 1e-7 && self.had[1] > 1e-7 { let g = (self.had[0] / self.had[1]).sqrt().clamp(0.4, 1.3); self.even[z] += (g - self.even[z]) * 0.004; }
        }
        let ramp = |v: &mut [[f32; 2]; B], a: f32, b: f32| for (n, v) in v.iter_mut().enumerate() { let k = a + (b - a) * n as f32 / B as f32; *v = [v[0] * k, v[1] * k]; };
        if self.wet { ramp(&mut new, before[z], self.even[z]); }
        if had { ramp(&mut old, before[was / YAWS], self.even[was / YAWS]); }
        // some of the plain song under the room
        let (m0, m1) = (self.mixed, self.amount); self.mixed = m1;
        let mut dry = [[0.0; 2]; B];
        dry[..LEAD].copy_from_slice(&self.dry); dry[LEAD..].copy_from_slice(&x[..B - LEAD]); self.dry.copy_from_slice(&x[B - LEAD..]);
        if m0 < 1.0 || m1 < 1.0 { for (v, on) in [(&mut new, self.wet), (&mut old, had)] { if on { for n in 0..B { let k = m0 + (m1 - m0) * n as f32 / B as f32; for e in 0..2 { v[n][e] = v[n][e] * k + dry[n][e] * (1.0 - k); } } } } }
        if (had, was) == (self.wet, self.yaw) { return new; }
        std::array::from_fn(|n| { let k = n as f32 / B as f32; [old[n][0] * (1.0 - k) + new[n][0] * k, old[n][1] * (1.0 - k) + new[n][1] * k] })
    }
}
/// Room for peaks, then a soft ceiling.
pub fn level(v: f32) -> f32 { let v = v * 0.7; let a = v.abs(); if a < 0.8 { v } else { v.signum() * (0.8 + 0.2 * ((a - 0.8) / 0.2).tanh()) } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn same_as_the_slow_way() {
        let t = include_bytes!("../assets/room.bin");
        let k = f32::from_le_bytes(t[..4].try_into().unwrap());
        let u = include_bytes!("../assets/tail.bin"); let ku = f32::from_le_bytes(u[..4].try_into().unwrap());
        for yaw in [0usize, 13, 71, 72, 215] {
            let h = |i: usize, e: usize, n: usize| { let a = ((yaw * 2 + i) * 2 + e) * 2048 + n; i16::from_le_bytes([t[4 + a * 2], t[5 + a * 2]]) as f32 * k };
            let mut s = 7u32;
            let x: Vec<[f32; 2]> = (0..B * 40).map(|_| std::array::from_fn(|_| { s = s.wrapping_mul(1664525).wrapping_add(1013904223); (s >> 16) as f32 / 65536.0 - 0.5 })).collect();
            let mut r = Room::new(); r.fixed = true;
            let y: Vec<[f32; 2]> = x.chunks(B).flat_map(|b| r.run(b.try_into().unwrap(), Some(yaw))).collect();
            for n in (B..x.len()).step_by(397) { for e in 0..2 {
                let want: f32 = (0..2048.min(n + 1)).map(|j| x[n - j][0] * h(0, e, j) + x[n - j][1] * h(1, e, j)).sum::<f32>()
                    + (0..16384.min((n + 1).saturating_sub(1536))).map(|j| (0..2).map(|i| { let a = (i * 2 + e) * 16384 + j; x[n - 1536 - j][i] * i16::from_le_bytes([u[4 + a * 2], u[5 + a * 2]]) as f32 * ku }).sum::<f32>()).sum::<f32>() * ECHO[yaw / 72];
                assert!((want - y[n][e]).abs() < 3e-3, "yaw {yaw} n {n}: {want} {}", y[n][e]);
            } }
        }
    }
    #[test]
    fn plain_is_untouched() { let mut r = Room::new(); let x = std::array::from_fn(|i| [i as f32, -(i as f32)]); assert_eq!(r.run(&x, None), x); }
}
