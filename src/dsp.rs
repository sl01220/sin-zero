//! The song through a room: two speakers in, two ears out, for 72 directions of the head.
pub const B: usize = 512;
const N: usize = B * 2;
const PARTS: usize = 4;
pub const YAWS: usize = 72;
pub const SIZES: usize = 3;
/// The long echo: 8 pieces of 2048 samples, each as long as four blocks, and how loud it is in each size.
const TAIL: usize = 8;
const LONG: usize = 4;
const M: usize = N * LONG;
const ECHO: [f32; SIZES] = [0.0, 0.17, 0.34];
/// Where the loudness match starts for each size, measured on real songs.
/// Samples a sound straight ahead takes to the ears: the plain song waits as long when it is mixed in.
const LEAD: usize = 52;
const START: [f32; SIZES] = [0.95, 0.78, 0.59];
pub type C = (f32, f32);

/// A spectrum stands in groups: four real parts, then their four imaginary parts. So the chip can work on four at once and
/// still reads one row of memory. This is how long one is, for an FFT of n.
const fn room(n: usize) -> usize { n + 8 }
const SPEC: usize = room(N);
/// Where bin k stands; its imaginary part is 4 further.
#[inline(always)]
fn bin(k: usize) -> usize { k / 4 * 8 + k % 4 }
/// a * b + c. In one step where the chip can, and only there: elsewhere that would be slow.
#[inline(always)]
fn ma(a: f32, b: f32, c: f32) -> f32 { if cfg!(target_arch = "aarch64") { a.mul_add(b, c) } else { a * b + c } }

/// The order the FFT starts in, and its factors: for each step that joins 4, 8 ... with as many, all it needs in a row.
struct Plan { from: [u16; M], wr: [f32; M], wi: [f32; M] }
fn plan() -> &'static Plan {
    static P: std::sync::OnceLock<Box<Plan>> = std::sync::OnceLock::new();
    P.get_or_init(|| {
        let mut p = Box::new(Plan { from: [0; M], wr: [0.0; M], wi: [0.0; M] });
        for i in 0..M { p.from[i] = ((i as u32).reverse_bits() >> (32 - M.trailing_zeros())) as u16; }
        let mut h = 4; while h < M { for k in 0..h { let (s, c) = (std::f64::consts::PI / h as f64 * k as f64).sin_cos(); (p.wr[h + k], p.wi[h + k]) = (c as f32, -s as f32); } h *= 2; }
        p
    })
}
/// One step of the FFT for two pieces that stand next to each other.
fn wing(ar: &mut [f32], ai: &mut [f32], br: &mut [f32], bi: &mut [f32], wr: &[f32], wi: &[f32]) {
    let n = ar.len(); let (ai, br, bi, wr, wi) = (&mut ai[..n], &mut br[..n], &mut bi[..n], &wr[..n], &wi[..n]);
    for k in 0..n {
        let (r, i) = (ma(-bi[k], wi[k], br[k] * wr[k]), ma(bi[k], wr[k], br[k] * wi[k]));
        (br[k], bi[k]) = (ar[k] - r, ai[k] - i); (ar[k], ai[k]) = (ar[k] + r, ai[k] + i);
    }
}
/// Real and imaginary parts, forward. The way back is the same with the two changed places.
pub fn fft<const N: usize>(re: &mut [f32; N], im: &mut [f32; N]) {
    let p = plan(); let (r, i) = (*re, *im); let less = M.trailing_zeros() - N.trailing_zeros();
    // the first two steps have no factors
    for (k, f) in p.from[..N].chunks_exact(4).enumerate() {
        let g = |v: &[f32; N], j: usize| v[(f[j] >> less) as usize % N];
        let (a, b, c, d) = ((g(&r, 0), g(&i, 0)), (g(&r, 1), g(&i, 1)), (g(&r, 2), g(&i, 2)), (g(&r, 3), g(&i, 3)));
        let (s, t, u, v) = ((a.0 + b.0, a.1 + b.1), (a.0 - b.0, a.1 - b.1), (c.0 + d.0, c.1 + d.1), (c.0 - d.0, c.1 - d.1));
        re[k * 4..][..4].copy_from_slice(&[s.0 + u.0, t.0 + v.1, s.0 - u.0, t.0 - v.1]);
        im[k * 4..][..4].copy_from_slice(&[s.1 + u.1, t.1 - v.0, s.1 - u.1, t.1 + v.0]);
    }
    let mut h = 4;
    while h < N {
        for (r, i) in re.chunks_exact_mut(h * 2).zip(im.chunks_exact_mut(h * 2)) { let ((a, b), (c, d)) = (r.split_at_mut(h), i.split_at_mut(h)); wing(a, c, b, d, &p.wr[h..], &p.wi[h..]); }
        h *= 2;
    }
}
/// The spectra of two real signals from one FFT of a + ib.
fn split<const N: usize>(re: &[f32; N], im: &[f32; N], a: &mut [f32], b: &mut [f32]) {
    for k in 0..=N / 2 {
        let (p, q, o) = ((re[k], im[k]), (re[(N - k) % N], im[(N - k) % N]), bin(k));
        (a[o], a[o + 4]) = ((p.0 + q.0) / 2.0, (p.1 - q.1) / 2.0);
        (b[o], b[o + 4]) = ((p.1 + q.1) / 2.0, (q.0 - p.0) / 2.0);
    }
}
/// Two spectra back into two signals: the first in re, the second in im.
fn join<const N: usize>([l, r]: [&[f32]; 2]) -> ([f32; N], [f32; N]) {
    let (mut re, mut im) = ([0.0; N], [0.0; N]); let k1 = 1.0 / N as f32;
    for k in 0..=N / 2 { let o = bin(k); let (lr, li, rr, ri) = (l[o] * k1, l[o + 4] * k1, r[o] * k1, r[o + 4] * k1); (re[k], im[k]) = (lr - ri, li + rr); if k > 0 && k < N / 2 { (re[N - k], im[N - k]) = (lr + ri, rr - li); } }
    fft(&mut im, &mut re); (re, im)
}
/// Adds what both speakers (x) give through their impulses to both ears: h is speaker 0 to ear 0 and 1, then speaker 1 to the same.
#[cfg(any(not(target_arch = "aarch64"), test))]
fn plain_mix(y: &mut [Vec<f32>; 2], x: [&[f32]; 2], h: [&[f32]; 4]) {
    for (e, y) in y.iter_mut().enumerate() { for i in 0..2 { for ((y, x), h) in y.chunks_exact_mut(8).zip(x[i].chunks_exact(8)).zip(h[i * 2 + e].chunks_exact(8)) {
        for k in 0..4 { y[k] += x[k] * h[k] - x[k + 4] * h[k + 4]; y[k + 4] += x[k] * h[k + 4] + x[k + 4] * h[k]; }
    } } }
}
#[cfg(not(target_arch = "aarch64"))]
use plain_mix as mix;
/// The same by hand for the chip of the CardputerZero: this is where half of the time went. It reads eight rows of memory at
/// once, more than the chip foresees by itself, so it is told what comes next.
#[cfg(target_arch = "aarch64")]
fn mix(y: &mut [Vec<f32>; 2], x: [&[f32]; 2], h: [&[f32]; 4]) {
    use std::arch::aarch64::*;
    let [y0, y1] = y; let n = y0.len() / 8 * 8; assert!(y1.len() >= n && x.iter().chain(&h).all(|v| v.len() >= n));
    let (y0, y1, x, h) = (y0.as_mut_ptr(), y1.as_mut_ptr(), x.map(|v| v.as_ptr()), h.map(|v| v.as_ptr()));
    // SAFETY: every row has n numbers, checked above, and o stops before n. A hint may point anywhere.
    unsafe {
        let mut o = 0;
        while o < n {
            if o % 16 == 0 { for p in h.iter().chain(&x) { std::arch::asm!("prfm pldl1keep, [{}]", in(reg) p.wrapping_add(o + 64), options(nostack, readonly, preserves_flags)); } }
            let (ar, ai, br, bi) = (vld1q_f32(x[0].add(o)), vld1q_f32(x[0].add(o + 4)), vld1q_f32(x[1].add(o)), vld1q_f32(x[1].add(o + 4)));
            let ear = |y: *mut f32, h: *const f32, g: *const f32| {
                let (hr, hi, gr, gi) = (vld1q_f32(h.add(o)), vld1q_f32(h.add(o + 4)), vld1q_f32(g.add(o)), vld1q_f32(g.add(o + 4)));
                let (r, i) = (vld1q_f32(y.add(o)), vld1q_f32(y.add(o + 4)));
                let (r, i) = (vfmaq_f32(r, ar, hr), vfmaq_f32(i, ar, hi)); let (r, i) = (vfmsq_f32(r, ai, hi), vfmaq_f32(i, ai, hr));
                let (r, i) = (vfmaq_f32(r, br, gr), vfmaq_f32(i, br, gi)); let (r, i) = (vfmsq_f32(r, bi, gi), vfmaq_f32(i, bi, gr));
                vst1q_f32(y.add(o), r); vst1q_f32(y.add(o + 4), i);
            };
            ear(y0, h[0], h[2]); ear(y1, h[1], h[3]);
            o += 8;
        }
    }
}

pub const FRAME: usize = N;
/// Left and right of one windowed piece, as spectra. A sine at full level comes out near 1.
pub fn spectra(x: &[[f32; 2]; N]) -> [Vec<C>; 2] {
    let (mut re, mut im, mut a, mut b) = ([0.0; N], [0.0; N], [0.0; SPEC], [0.0; SPEC]);
    for n in 0..N { let w = (0.5 - 0.5 * (std::f32::consts::TAU * n as f32 / N as f32).cos()) * 4.0 / N as f32; (re[n], im[n]) = (x[n][0] * w, x[n][1] * w); }
    fft(&mut re, &mut im); split(&re, &im, &mut a, &mut b);
    [a, b].map(|v| (0..=B).map(|k| (v[bin(k)], v[bin(k) + 4])).collect())
}
/// Impulses [set][speaker][ear], `parts` pieces of half an FFT long, as spectra.
fn load<const N: usize>(t: &[u8], sets: usize, parts: usize) -> Vec<f32> {
    let k = f32::from_le_bytes(t[..4].try_into().unwrap());
    let v = |i: usize| i16::from_le_bytes([t[4 + i * 2], t[5 + i * 2]]) as f32 * k;
    let half = N / 2; let mut spec = vec![0.0; sets * 2 * parts * 2 * room(N)]; let mut to = spec.chunks_exact_mut(room(N) * 2);
    for y in 0..sets { for i in 0..2 { for p in 0..parts {
        let (mut re, mut im) = ([0.0; N], [0.0; N]);
        for n in 0..half { (re[n], im[n]) = (v(((y * 2 + i) * 2) * half * parts + p * half + n), v(((y * 2 + i) * 2 + 1) * half * parts + p * half + n)); }
        fft(&mut re, &mut im); let (a, b) = to.next().unwrap().split_at_mut(room(N)); split(&re, &im, a, b);
    } } }
    spec
}
pub struct Room { spec: Vec<f32>, tail: Vec<f32>, old: [[f32; 2]; B], hist: Vec<[Vec<f32>; 2]>, at: usize,
    /// For the echo: the last two long pieces of the song, their spectra, how many blocks of the new one are there, and its sound for the next four blocks once somebody asked for it.
    piece: Box<[[f32; M]; 2]>, far: Vec<[Vec<f32>; 2]>, now: usize, has: usize, rest: Vec<[f32; 2]>, made: bool,
    yaw: usize, wet: bool, even: [f32; SIZES], had: [f32; 2], low: [[f32; 2]; 2], pub fixed: bool,
    /// Set from outside: 0 to 1 of the room, how much echo, and whether to match the loudness.
    pub amount: f32, pub echo: f32, pub even_out: bool, mixed: f32, dry: [[f32; 2]; LEAD] }
impl Room {
    pub fn new() -> Room {
        Room { spec: load::<N>(include_bytes!("../assets/room.bin"), YAWS * SIZES, PARTS), tail: load::<M>(include_bytes!("../assets/tail.bin"), 1, TAIL), old: [[0.0; 2]; B], hist: vec![[vec![0.0; SPEC], vec![0.0; SPEC]]; PARTS], at: 0, piece: Box::new([[0.0; M]; 2]), far: vec![[vec![0.0; room(M)], vec![0.0; room(M)]]; TAIL], now: 0, has: 0, rest: vec![[0.0; 2]; M / 2], made: false, yaw: 0, wet: false, even: START, had: [0.0; 2], low: [[0.0; 2]; 2], fixed: false, amount: 1.0, echo: 1.0, even_out: true, mixed: 1.0, dry: [[0.0; 2]; LEAD] }
    }
    fn echo_of(&self, size: usize) -> f32 { (ECHO[size] + (self.echo - 1.0).max(0.0) * 0.12) * self.echo.min(1.0) }
    /// What the last pieces of the song, the newest at `at`, give through these impulses.
    fn through(hist: &[[Vec<f32>; 2]], at: usize, spec: &[f32], set: usize) -> [Vec<f32>; 2] {
        let (parts, n) = (hist.len(), hist[0][0].len()); let mut y = [vec![0f32; n], vec![0f32; n]];
        for p in 0..parts {
            let [a, b] = &hist[(at + parts - p) % parts];
            let h = |i: usize, e: usize| &spec[(((set * 2 + i) * parts + p) * 2 + e) * n..][..n];
            mix(&mut y, [a, b], [h(0, 0), h(0, 1), h(1, 0), h(1, 1)]);
        }
        y
    }
    /// The echo begins three blocks after the sound. So when the fourth block of a long piece comes in, the echo of that whole
    /// piece begins in the same block, and is worked out once for four blocks.
    /// Without an echo it is silent, and nothing is worked out.
    fn far(&mut self, x: &[[f32; 2]; B], on: bool) {
        let half = M / 2; let [re, im] = &mut *self.piece;
        for (n, v) in x.iter().enumerate() { let o = half + self.has * B + n; (re[o], im[o]) = (v[0], v[1]); }
        self.has += 1; if self.has < LONG { return; }
        (self.has, self.made) = (0, false); self.now = (self.now + 1) % TAIL; let [a, b] = &mut self.far[self.now];
        let (mut r, mut i) = (*re, *im); re.copy_within(half.., 0); im.copy_within(half.., 0);
        if on { fft(&mut r, &mut i); split(&r, &i, a, b); } else { a.fill(0.0); b.fill(0.0); }
    }
    fn ears(&mut self, yaw: usize) -> [[f32; 2]; B] {
        // both ears back with one FFT
        let [l, r] = Self::through(&self.hist, self.at, &self.spec, yaw); let (l, r) = join::<N>([&l, &r]);
        let e = self.echo_of(yaw / YAWS); if e <= 0.0 { return std::array::from_fn(|n| [l[B + n], r[B + n]]); }
        if !self.made { self.made = true; let [l, r] = Self::through(&self.far, self.now, &self.tail, 0); let (l, r) = join::<M>([&l, &r]); for (n, v) in self.rest.iter_mut().enumerate() { *v = [l[M / 2 + n], r[M / 2 + n]]; } }
        let t = &self.rest[self.has * B..][..B]; std::array::from_fn(|n| [l[B + n] + t[n][0] * e, r[B + n] + t[n][1] * e])
    }
    /// One block. `yaw`: how far the head is turned left, in 5-degree steps, plus 72 for each size
    /// of room above the first; None: the plain song.
    /// Every change fades over the block.
    pub fn run(&mut self, x: &[[f32; 2]; B], yaw: Option<usize>) -> [[f32; 2]; B] {
        let (mut re, mut im) = ([0.0; N], [0.0; N]);
        for n in 0..B { ([re[n], im[n]], [re[B + n], im[B + n]]) = (self.old[n], x[n]); }
        fft(&mut re, &mut im);
        self.at = (self.at + 1) % self.hist.len();
        let [a, b] = &mut self.hist[self.at]; split(&re, &im, a, b);
        let echo = yaw.is_some_and(|y| self.echo_of(y / YAWS % SIZES) > 0.0); self.far(x, echo);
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
