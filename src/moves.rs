//! One screen pushes the other away: red goes first, green and blue follow, and they meet to white on arrival.
//! Over in 0.2 seconds. A new one starts from what is on the screen, so nothing waits.
use crate::gfx::*;

/// How long a layer moves, and how much later each one starts.
const TIME: f32 = 0.16;
const LAG: f32 = 0.010;
#[derive(Default)]
pub struct Move { old: Vec<Rgb>, new: Vec<Rgb>, t: f32, way: (i32, i32), top: usize, on: bool }
impl Move {
    /// `px`: what is on the screen now. `way`: where the new one comes from, (1, 0) is the right. Rows above `top` stay.
    pub fn start(&mut self, px: &[Rgb], way: (i32, i32), top: usize) { self.old.clear(); self.old.extend_from_slice(px); (self.t, self.way, self.top, self.on) = (0.0, way, top, true); }
    pub fn stop(&mut self) { self.on = false; }
    pub fn on(&self) -> bool { self.on }
    /// After the new screen was drawn into `px`.
    pub fn draw(&mut self, px: &mut [Rgb], dt: f32) {
        if !self.on { return; }
        self.t += dt.min(0.05);
        if self.t >= TIME + 2.0 * LAG { self.on = false; return; }
        self.new.clear(); self.new.extend_from_slice(px);
        let (w, top) = (W as usize, self.top); let high = H as usize - top;
        for k in 0..3 {
            let left = |n: usize| (n as f32 * (1.0 - ((self.t - LAG * k as f32) / TIME).clamp(0.0, 1.0)).powi(3)).round() as usize;
            for y in top..H as usize {
                let row = &mut px[y * w..(y + 1) * w];
                if self.way.0 != 0 {
                    let d = left(w); let (o, n) = (&self.old[y * w..(y + 1) * w], &self.new[y * w..(y + 1) * w]);
                    // d pixels are still the old one
                    if self.way.0 > 0 { for (p, q) in row[..d].iter_mut().zip(&o[w - d..]) { p[k] = q[k]; } for (p, q) in row[d..].iter_mut().zip(n) { p[k] = q[k]; } }
                    else { for (p, q) in row[w - d..].iter_mut().zip(o) { p[k] = q[k]; } for (p, q) in row[..w - d].iter_mut().zip(&n[d..]) { p[k] = q[k]; } }
                } else {
                    let (d, i) = (left(high), y - top);
                    let (from, j) = if self.way.1 > 0 { if i < d { (&self.old, i + high - d) } else { (&self.new, i - d) } } else if i >= high - d { (&self.old, i + d - high) } else { (&self.new, i + d) };
                    for (p, q) in row.iter_mut().zip(&from[(top + j) * w..]) { p[k] = q[k]; }
                }
            }
        }
    }
}
