//! The turntable: the CardputerZero is the record. Turned by hand, the song follows, back and forth.
use std::io::Read;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A record turns 33 1/3 times a minute: 200 degrees a second.
const TURN: f32 = 200.0;
/// No longer than this is kept in memory: 8 minutes.
const LONG: usize = 48000 * 480;

/// Where the needle is, in samples, and how fast it runs now: 1 is normal, below 0 is backwards.
pub struct Plate { pub at: f64, pub v: f32, gain: f32, last: [f32; 2], slip: [f32; 2] }
impl Plate {
    pub fn new() -> Plate { Plate { at: 1.0, v: 0.0, gain: 0.0, last: [0.0; 2], slip: [0.0; 2] } }
    /// Another place, without a click: what was heard last dies away under the new sound.
    pub fn place(&mut self, at: f64) { self.at = at.max(1.0); self.slip = self.last; self.gain = 0.0; }
    /// The next samples. `to`: the speed asked for, `soft`: how many seconds it takes to get there, `out`: it fades away.
    pub fn fill(&mut self, song: &[[i16; 2]], to: f32, soft: f32, out: bool, o: &mut [[f32; 2]]) {
        let k = 1.0 - (-1.0 / (soft * 48000.0)).exp(); let end = song.len().saturating_sub(3) as f64;
        for o in o {
            self.v += (to - self.v) * k;
            // a needle that stands gives no sound, and neither do the ends of the song
            let stuck = self.at <= 1.0 && self.v < 0.0 || self.at >= end && self.v > 0.0;
            let g = if stuck || out { 0.0 } else { (self.v.abs() * 6.0).min(1.0) }; self.gain += (g - self.gain) * 0.01;
            let (i, t) = (self.at as usize, self.at.fract() as f32);
            // fast, the samples in between are heard too, blended: left out, they would come back as hiss
            let m = (self.v.abs().ceil() as usize).min(24);
            for e in 0..2 {
                if m > 2 {
                    // the nearest count most, over twice the way of one step
                    let n = 2 * m as i64; let mid = self.at as i64; let (mut x, mut all) = (0.0, 0.0);
                    for j in 1 - n / 2..n / 2 { let k = 1.0 - j.abs() as f32 / m as f32; all += k; if let Some(v) = usize::try_from(mid + j).ok().and_then(|i| song.get(i)) { x += k * v[e] as f32; } }
                    o[e] = x / all / 32768.0 * self.gain + self.slip[e]; self.slip[e] *= 0.99; self.last[e] = o[e]; continue;
                }
                let s = |k: usize| song.get((i + k).saturating_sub(1)).map_or(0.0, |v| v[e] as f32 / 32768.0); let (a, b, c, d) = (s(0), s(1), s(2), s(3));
                let x = b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)));
                o[e] = x * self.gain + self.slip[e]; self.slip[e] *= 0.99; self.last[e] = o[e];
            }
            self.at = (self.at + self.v as f64).clamp(1.0, end.max(1.0));
        }
    }
}
/// A song in memory, with the needle on it.
pub struct Deck { pub path: String, pub stretch: f32, /** Where in the song the memory begins, in seconds. */ base: f64, song: Arc<Mutex<Vec<[i16; 2]>>>, /** All of it is there; it was too long, and more would follow. */ done: Arc<AtomicBool>, cut: Arc<AtomicBool>, stop: Arc<AtomicBool>, pub plate: Plate, /** It is heard; and it goes. */ pub on: bool, pub out: bool }
impl Deck {
    /// `open`: gives the samples from a place on. `length` in seconds, 0 while it is not known.
    pub fn new(path: &str, secs: f64, length: u32, stretch: f32, open: impl FnOnce(f32) -> Option<std::process::Child>) -> Deck {
        // a very long one is kept from two minutes before the needle on
        let base = if length > 0 && (length as f32) < 470.0 * stretch { 0.0 } else { (secs - 120.0).max(0.0).floor() };
        let d = Deck { path: path.into(), stretch, base, song: Arc::new(Mutex::new(Vec::with_capacity(LONG))), done: Arc::default(), cut: Arc::default(), stop: Arc::default(), plate: Plate::new(), on: false, out: false };
        let (song, done, cut, stop) = (d.song.clone(), d.done.clone(), d.cut.clone(), d.stop.clone());
        if let Some(mut c) = open(base as f32) { std::thread::spawn(move || {
            let mut p = c.stdout.take().unwrap(); let mut b = vec![0u8; 65536]; let mut n = 0;
            while !stop.load(Relaxed) && let Ok(k) = p.read(&mut b[n..]) && k > 0 {
                n += k; let m = n / 8 * 8; let mut s = song.lock().unwrap(); if s.len() + m / 8 > LONG { cut.store(true, Relaxed); break; }
                let g = |v: &[u8]| (f32::from_le_bytes(v.try_into().unwrap()) * 32767.0).round() as i16; s.extend(b[..m].chunks_exact(8).map(|v| [g(&v[..4]), g(&v[4..])])); drop(s); b.copy_within(m..n, 0); n -= m;
            }
            let _ = c.kill(); let _ = c.wait(); done.store(true, Relaxed);
        }); }
        d
    }
    fn sample(&self, secs: f64) -> f64 { (secs - self.base) * 48000.0 / self.stretch as f64 }
    pub fn secs(&self) -> f64 { self.base + self.plate.at * self.stretch as f64 / 48000.0 }
    /// The sound of this place is in memory, and a second more, or all there is.
    pub fn has(&self, secs: f64) -> bool { let at = self.sample(secs); let n = self.song.lock().unwrap().len() as f64; at >= 0.0 && (at + 48000.0 < n || self.done.load(Relaxed) && at < n) }
    /// This place will never come into memory.
    pub fn gone(&self, secs: f64) -> bool { self.sample(secs) < 0.0 || self.done.load(Relaxed) && !self.has(secs) && self.cut.load(Relaxed) }
    pub fn place(&mut self, secs: f64) { self.plate.place(self.sample(secs)); }
    pub fn fill(&mut self, to: f32, soft: f32, o: &mut [[f32; 2]]) { let s = self.song.lock().unwrap(); self.plate.fill(&s, to, soft, self.out, o); }
    /// The needle is at the end of what is there: the song is over, or the rest has to be read.
    pub fn ends(&self) -> Option<bool> { (self.done.load(Relaxed) && self.plate.at >= self.song.lock().unwrap().len() as f64 - 4.0).then(|| self.cut.load(Relaxed)) }
}
impl Drop for Deck { fn drop(&mut self) { self.stop.store(true, Relaxed); } }

/// In degrees a second: a real turn takes the record, a wobble of the hand does not. Once taken it follows slow turns too, and
/// it is let go when it has rested this long.
const TAKE: f32 = 60.0;
const STILL: f32 = 20.0;
const REST: f32 = 0.14;
/// `turn`: degrees a second, clockwise from above; `held`: the hand is on the record. Without it the record runs on by itself,
/// if the motor is on. Gives the speed and how soft the way there is.
pub fn speed(turn: f32, held: bool, motor: bool) -> (f32, f32) { if held { (turn / TURN, 0.006) } else if motor { (1.0, 0.09) } else { (0.0, 0.25) } }

/// A hard flick to the left throws the record back: it spins on by itself, slower and slower, and then plays on.
#[derive(Clone, Copy)]
pub struct Throw { from: Instant, v: f32 }
/// So fast a turn is a flick, in degrees a second; and how long the record takes to calm down.
const FLICK: f32 = -450.0;
const CALM: f32 = 0.9;
impl Throw {
    /// The speed after `t` seconds. None: it is over.
    fn after(v: f32, t: f32) -> Option<f32> { let v = v * (-t / CALM).exp(); (v < -0.5).then_some(v) }
    pub fn speed(&self) -> Option<f32> { Throw::after(self.v, self.from.elapsed().as_secs_f32()) }
}
/// Finds the flick in the turns: its highest speed counts, and it is thrown when the hand slows down.
#[derive(Default)]
pub struct Flick { top: f32 }
impl Flick {
    pub fn see(&mut self, w: f32, held: bool) -> Option<Throw> {
        if !held { self.top = 0.0; return None; }
        self.top = self.top.min(w); if self.top > FLICK || w < self.top * 0.6 { return None; }
        let v = (self.top / TURN * 5.0).max(-20.0); self.top = 0.0; Some(Throw { from: Instant::now(), v })
    }
}
/// The turn around the axis through the screen, read while somebody wants it.
pub struct Hand { turn: Arc<AtomicU32>, stop: Arc<AtomicBool>, last: Option<Instant> }
fn sensor() -> Option<std::path::PathBuf> { let d = std::env::var("SIN_IIO").unwrap_or("/sys/bus/iio/devices".into()); std::fs::read_dir(d).ok()?.flatten().map(|d| d.path()).find(|p| std::fs::read_to_string(p.join("name")).is_ok_and(|n| n.trim() == "bmi270")) }
/// The CardputerZero-Lite has no motion sensor.
pub fn can() -> bool { sensor().is_some() }
impl Hand {
    pub fn new() -> Option<Hand> {
        let d = sensor()?; let scale: f32 = std::fs::read_to_string(d.join("in_anglvel_scale")).ok()?.trim().parse().ok()?; let file = std::fs::File::open(d.join("in_anglvel_z_raw")).ok()?;
        let h = Hand { turn: Arc::default(), stop: Arc::default(), last: None }; let (turn, stop) = (h.turn.clone(), h.stop.clone());
        std::thread::spawn(move || { use std::os::unix::fs::FileExt; let mut b = [0u8; 16]; while !stop.load(Relaxed) {
            if let Some(v) = file.read_at(&mut b, 0).ok().and_then(|n| std::str::from_utf8(&b[..n]).ok()?.trim().parse::<f32>().ok()) { turn.store((-(v * scale).to_degrees()).to_bits(), Relaxed); }
            std::thread::sleep(Duration::from_millis(4));
        } });
        Some(h)
    }
    /// The turn now, and whether the hand is on the record.
    pub fn read(&mut self) -> (f32, bool) {
        let w = f32::from_bits(self.turn.load(Relaxed)); let held = self.last.is_some_and(|t| t.elapsed().as_secs_f32() < REST);
        if w.abs() > if held { STILL } else { TAKE } { self.last = Some(Instant::now()); return (w, true); }
        (w, held)
    }
}
impl Drop for Hand { fn drop(&mut self) { self.stop.store(true, Relaxed); } }
#[cfg(test)]
mod tests {
    use super::*;
    fn song() -> Vec<[i16; 2]> { (0..96000).map(|i| { let v = ((i as f32 * 0.03).sin() * 9000.0) as i16; [v, -v] }).collect() }
    fn play(p: &mut Plate, s: &[[i16; 2]], to: f32, blocks: usize) -> Vec<f32> { let mut o = vec![[0f32; 2]; blocks * 256]; p.fill(s, to, 0.006, false, &mut o); o.iter().map(|v| v[0]).collect() }
    #[test]
    fn the_record_runs_forward_back_and_stands() {
        let s = song(); let mut p = Plate::new(); p.place(40000.0); play(&mut p, &s, 1.0, 40); let a = p.at; play(&mut p, &s, 1.0, 10); assert!((p.at - a - 2560.0).abs() < 1.0);
        play(&mut p, &s, -1.0, 40); let a = p.at; let o = play(&mut p, &s, -1.0, 4); assert!((a - p.at - 1024.0).abs() < 1.0);
        for (i, v) in o.iter().enumerate().step_by(50) { let w = (((a - i as f64) * 0.03).sin() * 9000.0 / 32768.0) as f32; assert!((v - w).abs() < 0.01, "{i} {v} {w}"); }
        play(&mut p, &s, 0.0, 60); assert!(play(&mut p, &s, 0.0, 4).iter().all(|v| v.abs() < 1e-3));
        // no click on the way from full speed back to full speed, and the ends hold
        let mut o = play(&mut p, &s, 1.0, 20); o.extend(play(&mut p, &s, -3.0, 20)); o.extend(play(&mut p, &s, 1.0, 20)); assert!(o.windows(2).all(|w| (w[1] - w[0]).abs() < 0.04));
        play(&mut p, &s, -8.0, 200); assert_eq!(p.at, 1.0); play(&mut p, &s, 8.0, 400); assert_eq!(p.at, 95997.0); assert!(play(&mut p, &s, 8.0, 4).iter().all(|v| v.abs() < 1e-3));
    }
    #[test]
    fn turning_like_a_record_is_normal_speed() {
        assert_eq!([speed(200.0, true, true).0, speed(-400.0, true, false).0, speed(3.0, false, true).0, speed(3.0, false, false).0], [1.0, -2.0, 1.0, 0.0]);
    }
    #[test]
    fn only_a_hard_flick_to_the_left_throws() {
        let see = |v: &[f32]| { let mut f = Flick::default(); v.iter().filter_map(|w| f.see(*w, true)).map(|t| t.v).collect::<Vec<_>>() };
        assert!(see(&[-100.0, -300.0, -400.0, -200.0, 0.0, 380.0, -390.0, 0.0]).is_empty() && see(&[300.0, 900.0, 200.0, 0.0]).is_empty());
        assert_eq!(see(&[-100.0, -500.0, -600.0, -500.0, -300.0, 0.0, 200.0]), [-15.0]); assert_eq!(see(&[-1900.0, -10.0]), [-20.0]);
        // it calms down, and brings back between 8 and 20 seconds of music
        for v in [-11.25f32, -20.0] { let (mut t, mut far) = (0.0, 0.0); while let Some(s) = Throw::after(v, t) { far -= s * 0.01; t += 0.01; } assert!((8.0..20.0).contains(&far) && t < 3.5, "{far} {t}"); }
    }
    #[test]
    fn fast_is_quiet_above_what_can_be_heard() {
        // a high tone at 12 times the speed lies far above hearing: hardly anything of it may be left
        let s: Vec<[i16; 2]> = (0..480000).map(|i| [((i as f32 * 1.3).sin() * 16000.0) as i16; 2]).collect(); let mut p = Plate::new(); p.place(470000.0); play(&mut p, &s, -12.0, 40); let o = play(&mut p, &s, -12.0, 20); assert!(o.iter().all(|v| v.abs() < 0.06), "{}", o.iter().fold(0f32, |a, v| a.max(v.abs())));
    }
    #[test]
    fn another_place_comes_without_a_click() {
        let s = song(); let mut p = Plate::new(); p.place(20000.0); let mut o = play(&mut p, &s, 1.0, 20); p.place(60033.0); o.extend(play(&mut p, &s, 1.0, 20));
        assert!(o.windows(2).all(|w| (w[1] - w[0]).abs() < 0.02), "{:?}", o.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max));
    }
    #[test]
    fn a_deck_knows_what_it_has() {
        let open = |from: f32| std::process::Command::new("ffmpeg").args(["-v", "error", "-f", "lavfi", "-i", "sine=f=300:d=6:r=48000", "-ss", &from.to_string(), "-ac", "2", "-f", "f32le", "-"]).stdout(std::process::Stdio::piped()).spawn().ok();
        let mut d = Deck::new("x", 2.0, 6, 1.0, open); while !d.done.load(Relaxed) { std::thread::sleep(Duration::from_millis(5)); }
        assert!(d.has(0.0) && d.has(5.9) && !d.has(6.1)); d.place(2.0); assert!((d.secs() - 2.0).abs() < 1e-6 && d.ends().is_none()); d.place(6.0); assert_eq!(d.ends(), Some(false));
        // of a long one only what lies around the needle
        assert_eq!(Deck::new("x", 1000.0, 3600, 1.0, |f| { assert_eq!(f, 880.0); None }).base, 880.0);
    }
}
