//! Plays a list of files: ffmpeg opens them, the room turns them, pacat plays them.
use crate::dj::{Deck, Flick, Hand, Throw};
use crate::dsp::*;
use crate::fx::*;
use crate::mind;
use crate::tone::*;
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering::Relaxed};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode { Off, Room, Spin }
pub const MODES: [Mode; 3] = [Mode::Off, Mode::Room, Mode::Spin];
/// What the screen may read and set.
#[derive(Default)]
pub struct Shared {
    pub mode: AtomicU32,
    /// How big the room is: 0, 1, 2.
    pub size: AtomicU32,
    /// The playing order, as song numbers; empty: as they are. What has been played lately, for the spectrum.
    pub order: Mutex<Vec<u32>>, /** The same songs as they stand in the list: a song keeps its number while it is shuffled. */ pub list: Mutex<Vec<u32>>,
    /// 0: stop after the last song, 1: begin again, 2: this song again.
    /// The turntable is on; and the hand on it does not count now.
    pub dj: AtomicBool, pub deaf: AtomicBool, /** The song lies on it; the hand is on it; how fast it runs, as the bits of an f32. */ pub ready: AtomicBool, pub held: AtomicBool, pub speed: AtomicU32,
    pub repeat: AtomicU32, pub shuffle: AtomicBool, pub tap: crate::spectrum::Tap,
    /// The test sound: which (0 none), the pitch asked for, the pitch heard now, "I hear it", the stage and
    /// the results in Hz (0: not heard).
    pub test: AtomicU32, pub tone: AtomicU32, pub hz: AtomicU32, pub heard: AtomicBool, pub stage: AtomicU32, pub low: AtomicU32, pub high: AtomicU32,
    pub mind: mind::Mix,
    /** The song whose end is known, where it ends, and where its sound does, in seconds. */ pub tail: Mutex<(String, f64, f64)>,
    /** The correction for the user's headphones, and how often it was changed. */ pub tuning: Mutex<Option<Arc<crate::phones::Tuning>>>, pub tunings: AtomicU32,
    pub set: Sets, pub playing: AtomicBool, pub stop: AtomicBool, pub song: AtomicU32,
    /// Asked for: +1 next, -1 back, and seconds to jump.
    pub skip: AtomicI32, pub jump: AtomicI32,
    /// The jump key went down just now; false while it is only held.
    pub press: AtomicBool,
    /// The sound comes out of the built-in speaker. Read before each test.
    pub speaker: AtomicBool,
    /// The app closes: how much of the sound is gone, 0 to 1000. For checks: open no song before it plays.
    pub hush: AtomicU32, /** The sound fades before the device itself is muted. */ pub mute: AtomicBool, pub late: AtomicBool,
    /// Milliseconds into the song; how far the head is turned left, in degrees.
    pub at: AtomicU32,
    /// The place in the song in ms, also behind endless music. At the start: where to begin.
    pub spot: AtomicU32,
    /// Seconds the song lasts at normal speed, 0 while unknown; a song asked for by number, plus 1.
    pub length: AtomicU32, pub pick: AtomicU32, pub yaw: AtomicI32, pub level: AtomicU32, pub dead: AtomicBool,
    /// A song was asked for and no sound of it has come yet.
    pub loading: AtomicBool, /** A link gave no sound at all: the page it came from has to say so. */ pub lost: AtomicBool,
    /** A song of the list that gave no sound, and why. */ pub bad: Mutex<Option<(u32, &'static str)>>,
    /// Played instead of a song from the list: file, title, artist.
    pub guest: Mutex<Option<(String, String, String)>>,
    /// What a station says while it plays.
    pub air: Arc<crate::station::Air>,
    /// Longest time one block took, in microseconds; a block lasts 10667.
    pub work: AtomicU32,
}

impl Shared {
    /// The file that plays now.
    pub fn path(&self, songs: &Songs) -> String { self.guest.lock().unwrap().as_ref().map_or_else(|| songs.get(self.song.load(Relaxed) as usize).to_string(), |g| g.0.clone()) }
}
/// How long one press of a key waits for another, before its song is heard.
const ONCE: Duration = Duration::from_millis(120);
/// Asks for the guest instead of a number.
pub const GUEST: u32 = u32::MAX;
fn child(c: &mut Command) -> Option<Child> {
    // SAFETY: prctl is async-signal-safe. The tool must not outlive the app, even a killed one.
    unsafe { c.pre_exec(|| { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL); Ok(()) }); }
    c.stderr(Stdio::null()).spawn().ok()
}
/// The sound of a song as ffmpeg makes it. Most of the time to open one goes into starting ffmpeg itself, 0.8 s on the
/// CardputerZero. So one is started ahead and waits for a list of files on its input; a song is then open in a tenth.
fn decoder(input: &[&str], stretch: f32, stdin: Stdio) -> Option<Child> {
    // Songs at 48 kHz pass untouched; soxr brings the rest there with errors near -120 dB, which nobody hears. The stretcher
    // costs three times as much as the decoding and leaves errors at -67 dB: only when it is needed.
    let mut chain = String::from("aresample=48000:resampler=soxr:precision=20");
    if (stretch - 1.0).abs() > 1e-4 { chain += &format!(",atempo={0:.5},atempo={0:.5}", stretch.sqrt()); }
    child(Command::new("ffmpeg").args(["-v", "error", "-nostdin", "-threads", "1", "-filter_threads", "1"]).args(input).args(["-vn", "-af", &chain, "-f", "f32le", "-ac", "2", "-ar", "48000", "-"]).stdin(stdin).stdout(Stdio::piped()))
}
/// Starts from nothing: slow, but it opens whatever ffmpeg can.
fn cold(f: &str, from: f32, stretch: f32) -> Option<Child> {
    let s = format!("{from:.2}"); let mut a = vec!["-ss", &s, "-i", f];
    if net(f) { a.splice(0..0, ["-rw_timeout", "15000000", "-reconnect", "1", "-reconnect_streamed", "1", "-reconnect_on_network_error", "1", "-reconnect_delay_max", "5"]); }
    decoder(&a, stretch, Stdio::null())
}
/// A song that comes over the network while it plays.
pub fn net(f: &str) -> bool { f.starts_with("https://") || crate::station::live(f) }
/// Such a link says itself how long the song is.
fn told(f: &str) -> Option<u32> { if !net(f) { return None; } if crate::station::live(f) { return Some(0); } f.split(['?', '&']).find_map(|p| p.strip_prefix("dur=")?.parse::<f32>().ok()).map(|s| s.round() as u32) }
fn spare(stretch: f32) -> Option<Child> { decoder(&["-f", "concat", "-safe", "0", "-protocol_whitelist", "file,pipe,https,tls,tcp,http,crypto", "-i", "pipe:0"], stretch, Stdio::piped()) }
/// The list for a waiting ffmpeg. None: a name it can't say.
fn list(f: &str, from: f32) -> Option<String> {
    if f.contains(['\n', '\r']) || !f.starts_with('/') && !net(f) { return None; }
    Some(format!("ffconcat version 1.0\nfile '{}{}'\n{}", if net(f) { "" } else { "file:" }, f.replace('\'', "'\\''"), if from > 0.0 { format!("inpoint {from:.2}\n") } else { String::new() }))
}
/// Songs being opened: the waiting ffmpeg, and which stretch it was started with.
#[derive(Default)]
struct Opener { spare: Option<(Child, f32)>, air: Arc<crate::station::Air> }
impl Opener {
    /// The song from `from` on, and whether the waiting one took it.
    fn open(&mut self, f: &str, from: f32, stretch: f32) -> (Option<Child>, bool) {
        if crate::station::live(f) { return (self.air.open(f), false); }
        if let Some((mut c, s)) = self.spare.take() {
            if s == stretch && let Some(l) = list(f, from) && let Some(mut i) = c.stdin.take() && i.write_all(l.as_bytes()).is_ok() { return (Some(c), true); }
            end(Some(c));
        }
        (cold(f, from, stretch), false)
    }
    fn ready(&mut self, stretch: f32) { if self.spare.as_ref().is_some_and(|s| s.1 != stretch) { end(self.spare.take().map(|s| s.0)); } if self.spare.is_none() { self.spare = spare(stretch).map(|c| (c, stretch)); } }
}
#[derive(PartialEq, Debug)]
enum Has { Nothing, Enough, Empty }
/// What a song just opened has to give, without waiting for it. Empty: ffmpeg ended and gave nothing.
fn has(c: &Child) -> Has {
    let Some(o) = &c.stdout else { return Has::Empty }; let mut n: libc::c_int = 0; let mut p = libc::pollfd { fd: o.as_raw_fd(), events: libc::POLLIN, revents: 0 };
    // SAFETY: our own pipe, and memory that outlives the calls. The poll comes first: what is written before the end is seen.
    unsafe { libc::poll(&mut p, 1, 0); libc::ioctl(o.as_raw_fd(), libc::FIONREAD, &mut n); }
    // a block at three times the speed
    if n >= 16384 { Has::Enough } else if p.revents & libc::POLLHUP != 0 { if n > 0 { Has::Enough } else { Has::Empty } } else { Has::Nothing }
}
/// Plays samples faster or slower, which also moves the pitch. Smooth curve through four samples.
#[derive(Default)]
pub struct Resample { have: Vec<[f32; 2]>, at: f64, odd: Vec<u8>, eof: bool, /** So many samples of silence may still be left out at the start; so many were. */ lead: usize, cut: usize }
/// Quieter than this counts as silence: -60 dB, far below any fade that is still heard.
const HUSH: f32 = 0.001;
/// Silence at the start of a song is left out only when there is more than `LEAST` of it, never more than `MOST`, and `KEEP` of it stays.
const LEAST: usize = 28800;
const KEEP: usize = 14400;
const MOST: usize = 48000 * 15;
impl Resample {
    /// A song from its start, without the silence there if that is wanted.
    fn from_start(cut: bool) -> Resample { Resample { lead: if cut { MOST } else { 0 }, ..Resample::default() } }
    /// Goes through the silence at the start without waiting for ffmpeg. True: the song can begin.
    fn prime(&mut self, c: &mut Child) -> bool {
        for _ in 0..60 {
            if self.lead == 0 { return true; }
            match has(c) { Has::Enough => {} Has::Nothing => return false, Has::Empty => { self.lead = 0; return true; } }
            let (from, mut b) = (self.have.len(), [0u8; 8192]);
            match c.stdout.as_mut().map(|o| o.read(&mut b)) { Some(Ok(n)) if n > 0 => self.take(&b[..n]), _ => { self.eof = true; self.lead = 0; return true; } }
            self.begin(from);
        }
        self.lead == 0
    }
    /// Looks through the samples from `from` on: at the first sound it is over.
    fn begin(&mut self, from: usize) {
        let loud = self.have[from..].iter().position(|v| v[0].abs().max(v[1].abs()) > HUSH).map(|i| from + i);
        let end = loud.unwrap_or(self.have.len());
        if self.cut > 0 || end > LEAST { let n = end.saturating_sub(KEEP).min(self.lead); self.have.drain(..n); self.cut += n; self.lead -= n; }
        if loud.is_some() { self.lead = 0; }
    }
    fn take(&mut self, b: &[u8]) {
        self.odd.extend_from_slice(b); let k = self.odd.len() / 8 * 8;
        self.have.extend(self.odd[..k].chunks_exact(8).map(|b| [f32::from_le_bytes([b[0], b[1], b[2], b[3]]), f32::from_le_bytes([b[4], b[5], b[6], b[7]])])); self.odd.drain(..k);
    }
    /// Reads what a block needs; true when the song has not that much left.
    fn short(&mut self, rate: f32, from: &mut impl Read) -> bool {
        let need = (self.at + rate as f64 * B as f64) as usize + 4;
        let mut b = [0u8; 8192];
        while self.have.len() < need && !self.eof {
            match from.read(&mut b) { Ok(n) if n > 0 => self.take(&b[..n]), _ => self.eof = true }
        }
        self.have.len() < need
    }
    /// Another song goes on right behind the last sample of this one.
    fn join(&mut self, next: Resample) { self.odd = next.odd; self.eof = next.eof; self.have.extend(next.have); }
    /// Fills a block; false when the song is over.
    pub fn fill(&mut self, x: &mut [[f32; 2]; B], rate: f32, from: &mut impl Read) -> bool {
        let over = self.short(rate, from);
        for v in x.iter_mut() {
            let (i, t) = (self.at as usize, self.at.fract() as f32);
            let g = |k: usize, e: usize| self.have.get(i + k).map_or(0.0, |v| v[e]);
            *v = std::array::from_fn(|e| { let (a, b, c, d) = (g(0, e), g(1, e), g(2, e), g(3, e)); if t == 0.0 { b } else { b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a))) } });
            self.at += rate as f64;
        }
        let n = (self.at as usize).min(self.have.len()); self.have.drain(..n); self.at -= n as f64;
        !over
    }
}
/// The files of all songs. Songs only ever come in at the end, so the number of a song stays the same while the app runs.
/// The names live as long as the app does.
#[derive(Clone, Default)]
pub struct Songs(Arc<std::sync::RwLock<Vec<&'static str>>>);
impl Songs {
    pub fn new(all: Vec<String>) -> Songs { Songs(Arc::new(std::sync::RwLock::new(all.into_iter().map(|s| &*s.leak()).collect()))) }
    pub fn len(&self) -> usize { self.0.read().unwrap().len() }
    pub fn get(&self, i: usize) -> &'static str { self.0.read().unwrap()[i] }
    /// A song that came while the app runs. False: it is there already.
    #[cfg(test)]
    pub fn add(&self, path: String) -> bool { let mut v = self.0.write().unwrap(); let new = !v.contains(&path.as_str()); if new { v.push(path.leak()); } new }
}
/// Any order, with this song first.
fn mix(o: &mut Vec<u32>, first: u32) {
    let mut r = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_nanos() as u64) | 1;
    for i in (1..o.len()).rev() { r ^= r << 13; r ^= r >> 7; r ^= r << 17; o.swap(i, ((r >> 20) % (i as u64 + 1)) as usize); }
    if let Some(p) = o.iter().position(|&s| s == first) { o.swap(0, p); }
}
/// The song that plays but is no more in the list keeps its place in the order, before the one that came after it: so the next
/// song is that one.
fn stay(old: &[u32], new: &mut Vec<u32>, now: u32) {
    if new.contains(&now) { return; } let Some(p) = old.iter().position(|&s| s == now) else { return };
    let has: std::collections::HashSet<u32> = new.iter().copied().collect(); let at = old[p + 1..].iter().find(|s| has.contains(s)).and_then(|s| new.iter().position(|n| n == s)).unwrap_or(new.len()); new.insert(at, now);
}
impl Shared {
    /// The songs that play now, as they stand in the list. `anew`: they are shuffled again, with this one first.
    pub fn queue(&self, list: Vec<u32>, anew: Option<u32>) {
        let mut o = self.order.lock().unwrap(); let now = anew.unwrap_or(self.song.load(Relaxed)); let mut l = list.clone(); stay(&o, &mut l, now);
        if self.shuffle.load(Relaxed) {
            // the same songs in another order: what is shuffled stays as it is
            let sorted = |v: &[u32]| { let mut v = v.to_vec(); v.sort_unstable(); v };
            if anew.is_some() || sorted(&o) != sorted(&l) { *o = l; mix(&mut o, now); }
        } else { *o = l; }
        *self.list.lock().unwrap() = list;
    }
    /// A song came into the list that plays, or left it. What is shuffled goes on as it was: a new song comes after a while.
    pub fn change(&self, list: Vec<u32>) {
        let mut o = self.order.lock().unwrap(); let now = self.song.load(Relaxed); let has: std::collections::HashSet<u32> = list.iter().copied().collect(); let had: std::collections::HashSet<u32> = o.iter().copied().collect();
        let new: Vec<u32> = list.iter().copied().filter(|s| !had.contains(s)).collect();
        if !self.shuffle.load(Relaxed) || new.len() > 8 { drop(o); return self.queue(list, None); }
        o.retain(|s| *s == now || has.contains(s)); let p = o.iter().position(|&s| s == now).map_or(0, |p| p + 1);
        for s in new { let r = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.subsec_nanos() as usize / 7); let at = p + r % (o.len() - p + 1); o.insert(at, s); }
        *self.list.lock().unwrap() = list;
    }
    /// Song n plays now: one that left the list while it played is out of the order too.
    fn prune(&self, n: i32) { let mut o = self.order.lock().unwrap(); let l = self.list.lock().unwrap(); if o.len() > l.len() { o.retain(|s| *s as i32 == n || l.contains(s)); } }
    /// The song after this one if nobody presses a key. None: that was the last one.
    fn follow(&self, n: i32, count: i32) -> Option<i32> {
        let r = self.repeat.load(Relaxed); if r == 2 { return Some(n); }
        let mut o = self.order.lock().unwrap();
        if o.last().is_some_and(|&l| l as i32 == n) { if r == 0 { return None; } if self.shuffle.load(Relaxed) { mix(&mut o, n as u32); } }
        Some(step(&o, n, 1, count))
    }
    /// Shuffled, a key at an end of the round: forward another round begins, back brings a song before this one, and the rest still follows.
    fn around(&self, o: &mut Vec<u32>, n: i32, skip: i32) {
        let at = |s: Option<&u32>| s == Some(&(n as u32)); if !self.shuffle.load(Relaxed) { return; }
        if skip > 0 && at(o.last()) { mix(o, n as u32); } else if skip < 0 && at(o.first()) { o.rotate_right(1); }
    }
    /// All have been played: the one to wait at. Shuffled, the next round is another one, and this song comes last in it.
    fn round(&self, n: i32) -> u32 { let mut o = self.order.lock().unwrap(); if self.shuffle.load(Relaxed) { mix(&mut o, n as u32); if !o.is_empty() { o.rotate_left(1); } } o.first().copied().unwrap_or(n as u32) }
}
/// The song `by` places further in the order.
pub fn step(order: &[u32], n: i32, by: i32, count: i32) -> i32 {
    match order.iter().position(|&s| s as i32 == n) { Some(p) => order[(p as i32 + by).rem_euclid(order.len() as i32) as usize] as i32, None => (n + by).rem_euclid(count) }
}
/// How the sound starts and stops, in seconds: after a pause, and for keys that ask for something else.
const PAUSE: (f32, f32) = (0.4, 0.3);
const TURN: (f32, f32) = (0.12, 0.15);
/// A soft edge: `at` runs from 0 to 1 and back at an even pace, what is heard eases in and out. It can turn anywhere without a jump.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Edge { at: f32 }
impl Edge {
    fn gain(&self) -> f32 { self.at * self.at * (3.0 - 2.0 * self.at) }
    /// The same for two songs that blend: together they stay as loud as one.
    fn blend(&mut self, up: bool, secs: f32) -> f32 { self.step(up, secs); (self.at * std::f32::consts::FRAC_PI_2).sin() }
    /// One sample further, up or down, the whole way in `secs`.
    fn step(&mut self, up: bool, secs: f32) -> f32 { let d = 1.0 / (secs * 48000.0); self.at = if up { (self.at + d).min(1.0) } else { (self.at - d).max(0.0) }; self.gain() }
}
/// A song that still sounds under the new one: how loud it is by now, how long it takes to go, and whether the two blend.
struct Old { c: Child, res: Resample, edge: Edge, secs: f32, blend: bool }
/// Where a song really ends and where its last sound is, in seconds: its last 40 s are decoded once, small and in the
/// background. None: the file doesn't end where it says, so nobody may count on it.
fn last_sound(f: &str, long: f64) -> Option<(f64, f64)> {
    const RATE: f64 = 8000.0; let from = (long - 40.0).max(0.0);
    let o = Command::new("timeout").args(["20", "nice", "-n", "15", "ffmpeg", "-v", "error", "-nostdin", "-threads", "1", "-ss", &format!("{from:.3}"), "-i", f, "-vn", "-ac", "2", "-ar", "8000", "-f", "s16le", "-"]).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?.stdout;
    let n = o.len() / 4; if (n as f64 / RATE - (long - from)).abs() > 1.5 { return None; }
    let loud = o.chunks_exact(4).rposition(|b| [i16::from_le_bytes([b[0], b[1]]), i16::from_le_bytes([b[2], b[3]])].iter().any(|v| v.unsigned_abs() as f32 > HUSH * 32768.0));
    Some((from + n as f64 / RATE, from + loud.map_or(0, |i| i + 1) as f64 / RATE))
}
/// Where the next song may begin: `blend` seconds before the end, or where the sound ends if the silence behind it is left out.
/// Half a second of it stays, and less than a second is left alone. None: at the very last sample, as the file has it.
fn leave_at(end: f64, sound: f64, trim: bool, blend: f64) -> Option<f64> {
    let cut = trim && end - sound > 1.0; let end = if cut { sound + 0.5 } else { end };
    // a short song is not eaten up by its two blends
    let blend = blend.min(end / 4.0); (cut || blend > 0.0).then_some(end - blend)
}
/// Broken songs in a row before it stops: one or two are passed over, more mean that something is wrong with them all.
const BROKEN: usize = 5;
/// The user may not open it.
pub const LOCKED: &str = "no permission";
/// Why a file gives no sound, in words for the user.
fn why(f: &str) -> &'static str {
    use std::io::ErrorKind::*;
    if f.contains('\u{fffd}') { return "bad file name"; }
    let mut b = vec![]; let r = std::fs::File::open(f).and_then(|f| f.take(65536).read_to_end(&mut b));
    match r { Err(e) if e.kind() == PermissionDenied => LOCKED, Err(e) if e.kind() == NotFound => "file is gone", Err(_) => "card error",
        Ok(0) => "empty file", Ok(_) if b.iter().all(|v| *v == 0) => "broken file", Ok(_) => "not a music file" }
}
fn end(c: Option<Child>) { if let Some(mut c) = c { let _ = c.kill(); let _ = c.wait(); } }

/// ffprobe tells how long each new song is.
fn measure(sh: Arc<Shared>, songs: Songs) {
    let (mut known, mut long) = (String::new(), 0); let (mut exact, mut since, mut looked) = (0f64, std::time::Instant::now(), false);
    while !sh.stop.load(Relaxed) {
        let n = sh.path(&songs);
        if n != known {
            // the same song, now from the disk: its length is known
            let same = net(&known) && !net(&n) && long > 0 && sh.length.load(Relaxed) == long; known = n; if same { continue; }
            (exact, since, looked) = (0.0, std::time::Instant::now(), false);
            sh.length.store(0, Relaxed); if let Some(s) = told(&known) { long = s; continue; }
            let o = Command::new("timeout").args(["5", "ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", &known]).stdin(Stdio::null()).stderr(Stdio::null()).output();
            let secs = o.ok().and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<f32>().ok()).unwrap_or(0.0);
            long = secs.round() as u32; exact = secs as f64;
        }
        // the player sets it to 0 at every change, also when the same song comes back
        if sh.length.load(Relaxed) == 0 && sh.path(&songs) == known { sh.length.store(long, Relaxed); }
        // once the song plays quietly along: opening it and jumping about come first
        if !looked && exact > 20.0 && since.elapsed().as_secs() >= 5 && sh.playing.load(Relaxed) && !sh.dj.load(Relaxed) && (sh.set.get(Id::Blend) > 0 || sh.set.get(Id::Trim) == 1) {
            looked = true; if let Some((e, s)) = last_sound(&known, exact) { *sh.tail.lock().unwrap() = (known.clone(), e, s); }
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}
/// Another song: nothing is known of it yet.
fn new_song(sh: &Shared) { sh.jump.store(0, Relaxed); sh.length.store(0, Relaxed); sh.at.store(0, Relaxed); sh.spot.store(0, Relaxed); }
/// Where a jump leads: never before the start, nor behind the end once the length is known (0: not yet).
fn seek(secs: f64, jump: i32, length: u32) -> f64 { let t = (secs + jump as f64).max(0.0); if length > 0 { t.min(length as f64) } else { t } }
/// The way to the speakers: raw samples go in.
fn speakers(sink: Option<String>, late: u32) -> Option<Child> {
    let mut c = Command::new("pacat");
    c.args(["--playback", "--raw", "--format=float32le", "--rate=48000", "--channels=2", &format!("--latency-msec={late}"), "--client-name=Sin Zero"]).stdin(Stdio::piped()).stdout(Stdio::null());
    if let Some(s) = sink { c.arg(format!("--device={s}")); }
    child(&mut c)
}
/// The music of the intro. Zero: when its clock began; it moves when the user skips, and the sound follows. Without a way to
/// the speakers it still goes into the tap, so the looks move all the same. Stop: it fades out softly in a quarter of a second.
pub fn intro(zero: &Mutex<std::time::Instant>, tap: &crate::spectrum::Tap, stop: &AtomicBool, mute: &AtomicBool) {
    let mut heard = Edge { at: if mute.load(Relaxed) { 0.0 } else { 1.0 } };
    let (mut s, mut out) = (crate::intro::Sound::new(), speakers(None, 60)); const LAST: usize = 24; let mut left = LAST;
    let mut pipe = out.as_mut().and_then(|o| o.stdin.take());
    // SAFETY: our own pipe, short as the one of the songs.
    if let Some(p) = &pipe { unsafe { libc::fcntl(p.as_raw_fd(), libc::F_SETPIPE_SZ, 8192); } }
    loop {
        let t = zero.lock().unwrap().elapsed().as_secs_f32() + crate::AHEAD as f32 / 48000.0; let end = stop.load(Relaxed);
        if t > crate::intro::QUIET { break; }
        let mut y = s.fill(t); for (i, v) in y.iter_mut().enumerate() { let k = if end { (left as f32 - i as f32 / B as f32) / LAST as f32 } else { 1.0 }; let k = k * k * (3.0 - 2.0 * k); *v = v.map(|e| level(e) * k); }
        tap.push(&y);
        let m = mute.load(Relaxed); for v in &mut y { let k = heard.step(!m, if m { TURN.0 } else { TURN.1 }); *v = v.map(|e| e * k); }
        let o: Vec<u8> = y.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
        if pipe.as_mut().is_none_or(|p| p.write_all(&o).is_err()) { pipe = None; std::thread::sleep(Duration::from_micros(10667)); }
        if end { left -= 1; if left == 0 { break; } }
    }
    // what is written is still heard
    drop(pipe); if let Some(mut o) = out { let _ = o.wait(); }
}
pub fn run(sh: Arc<Shared>, songs: Songs, sink: Option<String>) {
    { let (s, l) = (sh.clone(), songs.clone()); std::thread::spawn(move || measure(s, l)); }
    #[cfg(test)]
    let speakers = |s: Option<String>, _: u32| match s.filter(|s| s.starts_with('/')) {
        // as fast as a speaker takes it, and kept
        Some(f) => Command::new("ffmpeg").args(["-v", "error", "-y", "-re", "-f", "f32le", "-ar", "48000", "-ac", "2", "-i", "-", "-f", "f32le", &f]).stdin(Stdio::piped()).stdout(Stdio::null()).spawn().ok(),
        None => Command::new("cat").stdin(Stdio::piped()).stdout(Stdio::null()).spawn().ok() };
    let Some(mut out) = speakers(sink.clone(), 60) else { sh.dead.store(true, Relaxed); return };
    let mut pipe = out.stdin.take().unwrap();
    // SAFETY: our own pipe. A short one, so keys and head turns are heard at once.
    unsafe { libc::fcntl(pipe.as_raw_fd(), libc::F_SETPIPE_SZ, 8192); }
    let (mut room, mut dec, mut secs, mut turn) = (Room::new(), None::<Child>, sh.spot.load(Relaxed) as f64 / 1000.0, 0f32);
    let (mut before, mut after, mut res, mut stretch) = (Before::new(), After::new(), Resample::default(), 1f32);
    let (mut moved, mut failed, mut asked, mut played) = (std::time::Instant::now(), String::new(), None::<std::time::Instant>, false);
    // the next song, open already: its file, its stretch
    let mut next = None::<(String, f32, Child, bool, Resample)>;
    // Another song or place was asked for: a song on its way gives no sound yet (`waits`), and `warm` says who opens it.
    // The first press opens at once; more of them in a row wait until the user has stopped, so only the last one is opened.
    let (mut opener, mut waits, mut warm, mut hold, mut turned, mut key) = (Opener { air: sh.air.clone(), ..Opener::default() }, false, false, None::<std::time::Instant>, None::<std::time::Instant>, None::<std::time::Instant>);
    // `edge`: the sound as a whole; `rise`: a song that a key asked for; `eye`: what the picture sees, always quick; `heard`: not muted
    let (mut edge, mut rise, mut eye, mut heard) = (Edge { at: 0.0 }, Edge { at: 1.0 }, Edge { at: 0.0 }, Edge { at: 1.0 });
    // a link that broke off: how often, where last, and no new try before then. Asking on and on gets us refused for longer
    let (mut tries, mut broke, mut pause) = (0, 0f64, None::<std::time::Instant>);
    let mut tuner = crate::station::Tuner::default();
    let (mut flick, mut throw) = (Flick::default(), None::<Throw>);
    // the song a key ended plays on until it has faded; `slow`: what the timer and the closing leave; `paused`: this edge is a pause
    let (mut olds, mut slow, mut paused, mut follow) = (Vec::<Old>::new(), 1f32, true, false);
    // how long the song that plays takes to come in: longer than `TURN` while it blends with the one before
    let mut rise_in = TURN.1; let mut tune = crate::phones::Tune::default();
    let (mut still, mut tests, mut ended, mut blind) = (0, 0u32, false, false);
    let mut gen_ = Gen::new(0, 1, false);
    // songs in a row that gave no sound
    let (mut mute_songs, mut chosen) = (0usize, false);
    let seed = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_micros() as u32);
    // the endless music, the pulse in it, the weather, and which of it plays
    let (mut band, mut pulse, mut sky, mut made, mut since, mut quiet, mut drums) = (None::<mind::Composer>, mind::Pulse::new(), mind::Weather::new(seed()), 0u32, 0f64, 0f64, [0f32; 2]);
    let mut limit = mind::Limit::new();
    // the turntable: its song, the hand, and the quicker way to the speakers that it needs, which takes a moment to open
    let (mut deck, mut hand, mut quick_way, mut opening) = (None::<Deck>, None::<Hand>, false, None::<(Child, std::time::Instant)>);
    // the song that plays stops here, softly if it can be heard
    macro_rules! leave { () => { if let Some(c) = dec.take() { if edge.at > 0.0 && !waits && made == 0 { for o in &mut olds { o.secs = o.secs.min(TURN.0); } if olds.len() > 2 { end(Some(olds.remove(0).c)); } olds.push(Old { c, res: std::mem::take(&mut res), edge: rise, secs: TURN.0, blend: rise_in > TURN.1 }); } else { end(Some(c)); } } rise_in = TURN.1; } }
    while !sh.stop.load(Relaxed) {
        let mut other = false;
        let skip = sh.skip.swap(0, Relaxed);
        let mut n = sh.song.load(Relaxed) as i32;
        if skip != 0 { *sh.guest.lock().unwrap() = None; n = { let mut o = sh.order.lock().unwrap(); sh.around(&mut o, n, skip); step(&o, n, skip, songs.len() as i32) }; sh.prune(n); sh.song.store(n as u32, Relaxed); secs = 0.0; new_song(&sh); leave!(); other = true; }
        // what is over stays in the hands of the user: again, the next one, or the end
        macro_rules! over { () => {{ (ended, follow) = (true, true); end(dec.take()); if secs == 0.0 { std::thread::sleep(Duration::from_millis(200)); } 
                // broken songs are passed over; when all of them are, it ends in a pause instead of going round forever
                let bad = secs == 0.0 && sh.guest.lock().unwrap().is_none();
                if bad { let f = songs.get(n as usize); let w = why(f); eprintln!("play: no sound in {f}: {w}"); *sh.bad.lock().unwrap() = Some((n as u32, w)); }
                mute_songs = if secs == 0.0 { mute_songs + 1 } else { 0 }; let stop = bad && chosen || mute_songs >= sh.order.lock().unwrap().len().clamp(1, BROKEN); if stop { mute_songs = 0; edge.at = 0.0; sh.playing.store(false, Relaxed); sh.loading.store(false, Relaxed); }
                match sh.follow(n, songs.len() as i32) {
                    // one the user picked: it stays on the screen, and so does the last of many
                    _ if stop => follow = false,
                    // again from its start; a key that was pressed just now counts more
                    Some(m) if m == n && secs > 0.0 => if sh.skip.load(Relaxed) == 0 { let g = sh.guest.lock().unwrap().is_some(); let _ = sh.pick.compare_exchange(0, if g { GUEST } else { n as u32 + 1 }, Relaxed, Relaxed); },
                    // it stops here, or the fade of a pause would let the first one be heard
                    None => if sh.skip.load(Relaxed) == 0 { edge.at = 0.0; sh.playing.store(false, Relaxed); let _ = sh.pick.compare_exchange(0, sh.round(n) + 1, Relaxed, Relaxed); eprintln!("play: that was the last song"); },
                    _ => { sh.skip.fetch_add(1, Relaxed); }
                }
        }} }
        let pick = sh.pick.swap(0, Relaxed) as usize;
        if pick == GUEST as usize { secs = 0.0; new_song(&sh); leave!(); other = true; }
        if (1..=songs.len()).contains(&pick) { *sh.guest.lock().unwrap() = None; n = pick as i32 - 1; sh.prune(n); sh.song.store(n as u32, Relaxed); secs = 0.0; new_song(&sh); leave!(); other = true; }
        if other { chosen = (1..=songs.len()).contains(&pick); if !follow { mute_songs = 0; } (tries, broke, pause, tuner) = (0, 0.0, None, Default::default()); sh.air.say(""); }
        let live = sh.guest.lock().unwrap().as_ref().is_some_and(|g| crate::station::live(&g.0));
        let resting = pause.is_some_and(|t| std::time::Instant::now() < t);
        let mut jump = sh.jump.swap(0, Relaxed);
        // held at the end of a song, the key would run through the next ones too: it has to be pressed again
        if sh.press.swap(false, Relaxed) { ended = false; }
        if ended && jump > 0 || live { jump = 0; }
        if pick != 0 { sh.mind.kind.store(0, Relaxed); }
        if made == 0 {
            // a jump made before the length was known is put right once it is. Never without a jump:
            // some files play longer than they say
            let long = sh.length.load(Relaxed);
            let to = seek(secs, jump, long);
            let late = blind && long > 0;
            if jump != 0 || late && to < secs { blind = long == 0; secs = to; sh.at.store((secs * 1000.0) as u32, Relaxed); match deck.as_mut().filter(|d| d.on && !d.out && !other && d.has(secs)) { Some(d) => d.place(secs), None => { leave!(); other = true; } } }
            if late { blind = false; }
        }
        sh.spot.store(if live { 0 } else { (secs * 1000.0) as u32 }, Relaxed);
        // another song: the record goes
        if other && let Some(d) = &mut deck { d.out = true; }
        // a song that follows by itself comes without a gap and without an edge
        if other && std::mem::take(&mut follow) { (waits, hold, turned, rise) = (true, None, None, Edge { at: 1.0 }); }
        else if other {
            rise = Edge { at: 0.0 };
            let now = std::time::Instant::now(); let quick = turned.is_some_and(|t| now - t < Duration::from_millis(450));
            (hold, turned, key) = (quick.then(|| now + Duration::from_millis(250)), Some(now), Some(now)); waits = true;
            // the first press used the waiting one: the next is started while the user still presses
            if quick && !sh.late.load(Relaxed) { opener.ready(sh.set.rates().1); }
        }
        let settled = hold.is_none_or(|h| std::time::Instant::now() >= h);
        // a test sound takes the place of the music once that has faded out, and gives it back the same way
        let test = sh.test.load(Relaxed);
        if gen_.kind != test && edge.at == 0.0 { tests += 1; gen_ = Gen::new(test, std::process::id().wrapping_mul(2654435761).wrapping_add(tests * 7919), sh.speaker.load(Relaxed)); sh.heard.store(false, Relaxed); }
        if sh.heard.swap(false, Relaxed) { gen_.heard(); }
        let testing = gen_.kind != 0;
        // the same way between songs and endless music
        let want = sh.mind.kind.load(Relaxed);
        if want != made && edge.at == 0.0 {
            made = want; since = 0.0; if made == 0 { sh.at.store((secs * 1000.0) as u32, Relaxed); } end(dec.take()); key = None; for o in olds.drain(..) { end(Some(o.c)); }
            band = (made as usize).checked_sub(1).map(|i| mind::Composer::new(mind::program(i).0, seed()));
            // nothing of the last one goes on in this one
            (pulse, sky, limit, drums) = (mind::Pulse::new(), mind::Weather::new(seed()), mind::Limit::new(), mind::drum_gain(&sh.mind.levels(made)));
        }
        let dj = sh.dj.load(Relaxed);
        if dj != quick_way {
            if opening.is_none() { opening = speakers(sink.clone(), if dj { 30 } else { 60 }).map(|c| (c, std::time::Instant::now())); hand = if dj { Hand::new() } else { None }; if opening.is_none() { quick_way = dj; } }
            // the old way still holds a twelfth of a second: it plays that out, then the new one goes on
            if opening.as_ref().is_some_and(|o| o.1.elapsed().as_millis() > 500) && let Some((mut c, _)) = opening.take() {
                // SAFETY: our own pipe.
                let p = c.stdin.take().unwrap(); unsafe { libc::fcntl(p.as_raw_fd(), libc::F_SETPIPE_SZ, if dj { 4096 } else { 8192 }); }
                drop(std::mem::replace(&mut pipe, p)); let mut old = std::mem::replace(&mut out, c); std::thread::sleep(Duration::from_millis(if dj { 60 } else { 20 })); std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(600)); let _ = old.kill(); let _ = old.wait(); }); quick_way = dj;
            }
        } else if let Some((mut c, _)) = opening.take() { drop(c.stdin.take()); end(Some(c)); }
        let play = if testing { gen_.kind == test } else { test == 0 && made == want && sh.playing.load(Relaxed) };
        // the song goes on the record while it still plays the usual way, once nobody skips any more
        let (w, mut held) = hand.as_mut().map_or((0.0, false), |h| h.read()); if sh.deaf.load(Relaxed) { held = false; }
        let here = dj && !live && made == 0 && want == 0 && !testing && test == 0; let on = deck.as_ref().is_some_and(|d| d.on && !d.out);
        // while it is thrown the hand may come back: that is no turn
        if throw.is_none() { throw = flick.see(w, held && here && on); } let thrown = throw.and_then(|t| t.speed()).filter(|_| here && on && deck.as_ref().is_some_and(|d| d.plate.at > 1.0)); if thrown.is_none() { throw = None; } else { held = true; }
        let long = sh.length.load(Relaxed);
        if !here { if let Some(d) = &mut deck { if d.on { d.out = true; } else { deck = None; } } }
        else if settled && turned.is_none_or(|t| t.elapsed().as_millis() > 400) {
            let st = sh.set.rates().1; let path = sh.path(&songs);
            if deck.as_ref().is_none_or(|d| !d.out && (d.path != path || d.stretch != st || d.ends() == Some(true) || !d.on && d.gone(secs))) && failed != path {
                if deck.as_ref().is_some_and(|d| d.on) { deck.as_mut().unwrap().out = true; } else { deck = Some(Deck::new(&path, secs, long, st, |from| cold(&path, from, st))); }
            }
            if let Some(d) = deck.as_mut().filter(|d| !d.on && !d.out && d.path == path && d.has(secs)) {
                d.on = true; d.place(secs); if let Some(c) = dec.take() { if edge.at > 0.0 && !waits { olds.push(Old { c, res: std::mem::take(&mut res), edge: rise, secs: TURN.0, blend: rise_in > TURN.1 }); d.plate.v = sh.set.rates().0; } else { end(Some(c)); } }
                (waits, blind) = (false, false); if let Some(t) = next.take() { end(Some(t.2)); } sh.loading.store(false, Relaxed);
            }
        }
        let turns = deck.as_ref().is_some_and(|d| d.on);
        sh.ready.store(turns, Relaxed); sh.held.store(turns && held, Relaxed); sh.speed.store(if let Some(d) = deck.as_ref().filter(|d| d.on) { d.plate.v } else if play { 1.0 } else { 0.0 }.to_bits(), Relaxed);
        // stopped, the record still runs out, and a hand can move it
        let go = play || turns && here && (held || deck.as_ref().is_some_and(|d| d.plate.v.abs() > 0.03));
        // a station is let go while it is paused or a test sounds, and play joins it live again. It is not opened before that
        if live && (testing || !go && edge.at == 0.0) { end(dec.take()); (waits, pause, secs, tuner) = (true, None, 0.0, Default::default()); sh.loading.store(false, Relaxed); }
        let trim = sh.set.get(Id::Trim) == 1;
        // the song on the screen is open before anyone presses play, once the user has stopped jumping in it
        if jump != 0 { moved = std::time::Instant::now(); }
        if dec.is_none() && !live && !turns && settled && !play && !testing && made == 0 && want == 0 && !sh.late.load(Relaxed) && failed != sh.path(&songs) && (secs == 0.0 || moved.elapsed().as_millis() > 300) {
            stretch = sh.set.rates().1; let path = sh.path(&songs);
            (dec, warm) = opener.open(&path, secs as f32, stretch); (res, waits) = (Resample::from_start(trim && secs == 0.0 && !net(&path)), true);
            if dec.is_none() { failed = path; }
        }
        // one more ffmpeg gets ready for the next key, once nothing else is being opened
        if !sh.late.load(Relaxed) && failed.is_empty() && settled && dec.as_ref().is_none_or(|d| !waits || has(d) != Has::Nothing) && (dec.is_some() || made != 0) { opener.ready(sh.set.rates().1); }
        // from the key to the sound, for the log
        if play && !played { asked = Some(std::time::Instant::now()); if live { sh.air.say(""); } }
        played = play; if !play { key = None; }
        // paused, and the echo has died away: nothing to compute
        still = if go || edge.at > 0.0 { 0 } else { still + 1 };
        if still > 150 { std::thread::sleep(Duration::from_millis(40)); continue; }
        let mut x = [[0f32; 2]; B];
        // the song a key ended, or that the record took over, fades under the new sound
        macro_rules! old_song { ($rate:expr) => {
            for o in &mut olds {
                let mut old = [[0f32; 2]; B]; if crate::station::dry(&o.c) { o.res.eof = true; } o.res.fill(&mut old, $rate, o.c.stdout.as_mut().unwrap());
                for (v, w) in x.iter_mut().zip(old) { let k = if o.blend { o.edge.blend(false, o.secs) } else { o.edge.step(false, o.secs) }; for c in 0..2 { v[c] += w[c] * k; } }
            }
            while let Some(i) = olds.iter().position(|o| o.edge.at == 0.0) { end(Some(olds.remove(i).c)); }
        } }
        if testing {
            x = gen_.fill(sh.tone.load(Relaxed));
            sh.hz.store(gen_.heard_hz(sh.tone.load(Relaxed)) as u32, Relaxed);
            sh.stage.store(gen_.stage, Relaxed); sh.low.store(gen_.low as u32, Relaxed); sh.high.store(gen_.high as u32, Relaxed);
            if gen_.over() { let _ = sh.test.compare_exchange(gen_.kind, 0, Relaxed, Relaxed); }
        } else if let Some(c) = &mut band && (play || edge.at > 0.0) {
            c.beat.kit = sh.mind.levels(made).kit; [c.beat.drum, c.beat.hat] = drums;
            x = c.fill(); for v in &mut x { *v = v.map(|e| e * 1.4); }
            sh.loading.store(false, Relaxed);
            since += B as f64 / 48000.0; sh.at.store((since * 1000.0) as u32, Relaxed);
        } else if turns && let Some(d) = &mut deck {
            let rate = sh.set.rates().0; let (to, soft) = thrown.map_or(crate::dj::speed(w, held, sh.playing.load(Relaxed)), |v| (v, 0.03)); d.fill(to * rate, soft, &mut x);
            old_song!(rate);
            if d.out { deck = None; (waits, rise) = (true, Edge { at: 0.0 }); }
            else { secs = d.secs(); sh.at.store((secs * 1000.0) as u32, Relaxed); sh.loading.store(false, Relaxed); if !held && sh.playing.load(Relaxed) && d.ends() == Some(false) { deck = None; over!(); } }
        } else if go || edge.at > 0.0 {
            // a station comes as fast as it is sent, never faster or slower; and while the sound fades for a pause it is not opened again
            let resting = resting || live && !play;
            let (rate, st) = if live { (1.0, 1.0) } else { sh.set.rates() };
            // a new stretch needs ffmpeg to start again from here
            if st != stretch { stretch = st; leave!(); (waits, rise) = (true, Edge { at: 0.0 }); }
            // near the end the next one gets ready, so there is no gap
            let long = sh.length.load(Relaxed) as f64;
            // the place where the next one begins, if that is before the last sample
            let blend = sh.set.get(Id::Blend) as f64 * (rate * stretch) as f64;
            let part = if live || long == 0.0 { None } else { let t = sh.tail.lock().unwrap(); if t.0 == sh.path(&songs) { leave_at(t.1, t.2, trim, blend) } else { None } };
            if next.is_none() && !waits && long > 20.0 && secs > part.unwrap_or(long) - 8.0 && secs < long - 1.0 && !sh.late.load(Relaxed) && sh.guest.lock().unwrap().is_none() && let Some(m) = sh.follow(n, songs.len() as i32) {
                let p = songs.get(m as usize).to_string();
                if let (Some(c), w) = opener.open(&p, 0.0, stretch) { next = Some((p, stretch, c, w, Resample::from_start(trim))); }
            }
            if let Some((.., c, _, r)) = &mut next { r.prime(c); }
            if dec.is_none() && secs == 0.0 && let Some((p, s, c, w, r)) = next.take() { if p == sh.path(&songs) && s == stretch { (dec, warm, waits) = (Some(c), w, true); res = r; } else { end(Some(c)); } }
            if dec.is_none() && settled && !resting { let path = sh.path(&songs); (dec, warm) = opener.open(&path, secs as f32, stretch); (res, waits) = (Resample::from_start(trim && secs == 0.0 && !net(&path)), true); }
            // nobody waits for a song here: until it has sound there is silence, and every key still works
            let mut over = dec.is_none() && settled && !resting;
            if waits && let Some(d) = &dec { match has(d) {
                Has::Enough if live && !tuner.ready() => {}
                Has::Nothing if live => over = tuner.stuck(),
                // a moment without a key, or the songs between two presses would be heard
                Has::Enough => waits = turned.is_some_and(|t| t.elapsed() < if hold.is_some() { Duration::from_millis(250) } else { ONCE }),
                // the waiting one can't open it: the slow way can, if any
                Has::Empty if warm && !net(&sh.path(&songs)) => { end(dec.take()); (dec, warm) = (cold(&sh.path(&songs), secs as f32, stretch), false); }
                Has::Empty => over = true,
                Has::Nothing => {}
            } }
            // the silence at its start is left out, and the clock starts behind it
            if res.lead > 0 && !waits && let Some(d) = &mut dec { waits = !res.prime(d); }
            if !waits && res.cut > 0 { secs += std::mem::take(&mut res.cut) as f64 / 48000.0 * stretch as f64; }
            sh.loading.store(waits && !over, Relaxed);
            // the next song is open, and it is time: the two blend, or it follows on the last sound of this one
            let open = |t: &(String, f32, Child, bool, Resample)| t.1 == stretch && t.4.lead == 0 && has(&t.2) == Has::Enough;
            if !waits && dec.is_some() && part.is_some_and(|p| secs >= p) && next.as_ref().is_some_and(open) && sh.skip.load(Relaxed) == 0 && sh.pick.load(Relaxed) == 0
                && let Some(m) = sh.follow(n, songs.len() as i32) && sh.guest.lock().unwrap().is_none() && next.as_ref().is_some_and(|t| t.0 == songs.get(m as usize)) && let Some((_, _, c, w, r)) = next.take() {
                let took = (sh.set.get(Id::Blend) as f32).min((long / 4.0) as f32).max(0.05);
                if let Some(c) = dec.replace(c) { olds.push(Old { c, res: std::mem::replace(&mut res, r), edge: rise, secs: took, blend: true }); }
                (rise, rise_in, warm, ended) = (Edge { at: 0.0 }, took, w, true); secs = std::mem::take(&mut res.cut) as f64 / 48000.0 * stretch as f64;
                sh.song.store(m as u32, Relaxed); new_song(&sh);
            }
            // or its first sample comes right behind the last one of this
            if !waits && secs > 0.0 && next.as_ref().is_some_and(open) && let Some(d) = &mut dec && res.short(rate, d.stdout.as_mut().unwrap()) {
                if let Some(m) = sh.follow(n, songs.len() as i32) && sh.guest.lock().unwrap().is_none() && next.as_ref().is_some_and(|t| t.0 == songs.get(m as usize)) && let Some((_, _, c, w, mut r)) = next.take() {
                    end(dec.replace(c)); (warm, ended, secs) = (w, true, std::mem::take(&mut r.cut) as f64 / 48000.0 * stretch as f64); res.join(r); sh.song.store(m as u32, Relaxed); new_song(&sh);
                }
            }
            // the network is late: silence until there is more, and the keys still work
            let far = net(&sh.path(&songs)); if far && !waits && dec.as_ref().is_some_and(|d| has(d) == Has::Nothing) { (waits, rise) = (true, Edge { at: 0.0 }); sh.loading.store(true, Relaxed); tuner.late(); }
            if !waits { tuner.plays(&sh.air); }
            if !waits && let Some(d) = &mut dec {
                over = !res.fill(&mut x, rate, d.stdout.as_mut().unwrap());
                if rise.at < 1.0 { for v in &mut x { let k = if rise_in > TURN.1 || rise_in < TURN.0 { rise.blend(true, rise_in) } else { rise.step(true, TURN.1) }; *v = v.map(|e| e * k); } if rise.at >= 1.0 { rise_in = TURN.1; } }
                if let Some(k) = key.take() { eprintln!("load: {} ms from the last key, {}", k.elapsed().as_millis(), if warm { "warm" } else { "cold" }); }
            }
            // it broke off in the middle: again from here, a few times
            if secs > broke + 30.0 { tries = 0; }
            if over && live {
                end(dec.take()); (over, waits, rise) = (false, true, Edge { at: 0.0 });
                match tuner.broke(secs, &sh.air) { Some(t) => pause = Some(std::time::Instant::now() + t), None => { sh.playing.store(false, Relaxed); sh.loading.store(false, Relaxed); } }
            } else if over && far && tries < if secs == 0.0 { 1 } else { 4 } && (secs == 0.0 || secs + 5.0 < sh.length.load(Relaxed) as f64) {
                tries += 1; broke = secs; pause = Some(std::time::Instant::now() + Duration::from_secs(2 * tries)); end(dec.take()); (over, waits, rise) = (false, true, Edge { at: 0.0 }); eprintln!("play: the link broke off at {secs:.0} s, try {tries}");
            } else if over && far && secs == 0.0 {
                // refused for good: it ends here, nothing else starts by itself
                eprintln!("play: the link gives no sound"); end(dec.take()); (over, waits) = (false, true); *sh.guest.lock().unwrap() = None; new_song(&sh);
                sh.playing.store(false, Relaxed); sh.loading.store(false, Relaxed); sh.lost.store(true, Relaxed);
            }
            old_song!(rate);
            if over {
                over!(); }
            if waits || over && secs == 0.0 { } else {
            secs += B as f64 / 48000.0 * (rate * stretch) as f64;
            sh.at.store((secs * 1000.0) as u32, Relaxed);
            }
        }
        let t = std::time::Instant::now();
        let yaw = match MODES[sh.mode.load(Relaxed) as usize % 3] {
            Mode::Off => None, Mode::Room => Some(0),
            // the music walks around you once in 12 s
            Mode::Spin => { if play { turn = (turn + 360.0 / sh.set.get(Id::Spin) as f32 * B as f32 / 48000.0 * if sh.set.get(Id::Way) == 0 { -1.0 } else { 1.0 }).rem_euclid(360.0); } sh.yaw.store(turn as i32, Relaxed); Some((turn / 5.0) as usize) }
        };
        // tests are heard as they are: no room, no settings. One is about the room.
        let around = gen_.kind == Kind::Around as u32;
        let yaw = if around { turn = (turn + 360.0 / 8.0 * B as f32 / 48000.0).rem_euclid(360.0); sh.yaw.store(turn as i32, Relaxed); Some((turn / 5.0) as usize) } else { yaw };
        if !testing { before.run(&mut x, &sh.set); }
        (room.amount, room.echo, room.even_out) = (sh.set.get(Id::Amount) as f32 / 100.0, sh.set.get(Id::Echo) as f32 / 100.0, sh.set.get(Id::Match) == 1);
        let mut y = if testing && !around { x } else { room.run(&x, yaw.map(|y| y % YAWS + YAWS * if around { 0 } else { sh.size.load(Relaxed) as usize % SIZES })) };
        if !testing && (go || edge.at > 0.0) {
            // only for the endless music: a song stays as it is, whatever the sliders say
            if let Some(c) = &band {
                // the sliders of what is heard now, also while it fades out for the next one
                let l = sh.mind.levels(made); let own = made as usize == mind::OWN + 1;
                // after the room: its echo would fill the gaps of the pulse
                if !own { pulse.run(&mut y, l.pulse); }
                // the drums stay out of the pulse and the room: dry and close
                for (d, t) in drums.iter_mut().zip(mind::drum_gain(&l)) { *d += (t - *d) * 0.1; }
                if !own { for (v, h) in y.iter_mut().zip(&c.hits) { for e in 0..2 { v[e] += h[e]; } } }
                sky.add(&mut y, &l.sounds, 1.4);
                // the own mix has no chords: there the pulse is in the sounds
                if own { pulse.run(&mut y, l.pulse); for (v, h) in y.iter_mut().zip(&c.hits) { for e in 0..2 { v[e] += h[e]; } } }
                limit.run(&mut y);
            }
            let left = sh.mind.left.load(Relaxed);
            if play && left > 0 {
                quiet += B as f64 / 48000.0;
                if quiet >= 1.0 { quiet -= 1.0; let _ = sh.mind.left.compare_exchange(left, left - 1, Relaxed, Relaxed); if left == 1 { sh.mind.timer.store(0, Relaxed); sh.playing.store(false, Relaxed); } }
            }
        }
        if !testing { tune.run(&mut y, sh.tunings.load(Relaxed), || sh.tuning.lock().unwrap().clone()); after.run(&mut y, &sh.set, yaw.is_none()); }
        let left = sh.mind.left.load(Relaxed);
        let hush = 1.0 - sh.hush.load(Relaxed).min(1000) as f32 / 1000.0;
        let to = if !play { slow.min(hush) } else if testing || left == 0 || left >= 60 { hush } else { ((left as f64 - quiet).max(0.0) / 60.0) as f32 * hush };
        if edge.at == 0.0 { slow = to; }
        // a pause takes its time, anything else a key asks for is quick
        if !play { paused = !testing && test == 0 && made == want && !sh.playing.load(Relaxed); }
        let secs = if paused { PAUSE } else { TURN }; let secs = if go { secs.1 } else { secs.0 }; let mute = sh.mute.load(Relaxed);
        let (mut o, mut top) = (Vec::with_capacity(B * 8), 0f32);
        for (i, v) in y.iter_mut().enumerate() {
            let l = slow + (to - slow) * i as f32 / B as f32; let k = edge.step(go, secs) * heard.step(!mute, if mute { TURN.0 } else { TURN.1 }) * l; let see = eye.step(go, TURN.0) * l;
            *v = v.map(|e| { let e = level(e); let s = e * k; top = top.max(s.abs()); o.extend(s.to_le_bytes()); e * see });
        }
        slow = to;
        sh.tap.push(&y);
        sh.level.fetch_max((top * 1000.0) as u32, Relaxed);
        sh.work.fetch_max(t.elapsed().as_micros() as u32, Relaxed);
        if top > 0.001 && let Some(t) = asked.take() { eprintln!("play: first sound made after {} ms", t.elapsed().as_millis()); }
        if pipe.write_all(&o).is_err() { sh.dead.store(true, Relaxed); break; }
    }
    end(dec); end(opening.map(|o| o.0)); for o in olds { end(Some(o.c)); } end(next.map(|n| n.2)); end(opener.spare.map(|s| s.0)); drop(pipe); end(Some(out));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn jumps_stay_inside_the_song() { assert_eq!([seek(5.0, -10, 100), seek(95.0, 10, 100), seek(95.0, 10, 0), seek(50.0, 10, 100), seek(500.0, 0, 100)], [0.0, 100.0, 105.0, 60.0, 100.0]); }
    /// Songs that can't be played: a picked one stays and says why, in the list one is passed over, and five in a row are enough.
    #[test]
    fn broken_songs_say_why_and_do_not_run_through_the_list() {
        let d = std::env::temp_dir().join(format!("sin-bad-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); let p = |n: &str| d.join(n).to_str().unwrap().to_string();
        let tone = |n: &str, s: u32| assert!(Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "lavfi", "-i", &format!("sine=d={s}"), &p(n)]).status().unwrap().success()); tone("00.mp3", 3); tone("02.mp3", 60);
        let all: Vec<String> = (0..40).map(|i| p(&format!("{i:02}.mp3"))).collect(); for (i, f) in all.iter().enumerate() { if i != 0 && i != 2 { std::fs::write(f, if i == 17 { vec![0u8; 90000] } else { vec![] }).unwrap(); } }
        assert_eq!([why(&all[17]), why(&all[5]), why(&p("no.mp3"))], ["broken file", "empty file", "file is gone"]); std::fs::write(p("x.mp3"), "hello").unwrap(); assert_eq!(why(&p("x.mp3")), "not a music file");
        let sh = Arc::new(Shared::default()); sh.queue((0..40).collect(), Some(0)); let (s, l) = (sh.clone(), Songs::new(all)); let h = std::thread::spawn(move || run(s, l, Some("sin-zero-test".into())));
        let until = |what: &str, ok: &dyn Fn() -> bool| { let t = std::time::Instant::now(); while !ok() { assert!(t.elapsed().as_secs() < 30, "{what}: song {} playing {} bad {:?}", sh.song.load(Relaxed), sh.playing.load(Relaxed), sh.bad.lock().unwrap()); std::thread::sleep(Duration::from_millis(20)); } };
        let pick = |n: u32| { *sh.bad.lock().unwrap() = None; sh.pick.store(n + 1, Relaxed); sh.playing.store(true, Relaxed); };
        pick(17); until("picked", &|| !sh.playing.load(Relaxed)); std::thread::sleep(Duration::from_millis(1500)); assert_eq!((sh.song.load(Relaxed), *sh.bad.lock().unwrap(), sh.playing.load(Relaxed)), (17, Some((17, "broken file")), false));
        // play again says it again
        *sh.bad.lock().unwrap() = None; sh.playing.store(true, Relaxed); until("again", &|| sh.bad.lock().unwrap().is_some() && !sh.playing.load(Relaxed)); assert_eq!(sh.song.load(Relaxed), 17);
        // a good one still plays, the broken one behind it is passed over
        pick(0); until("passed over", &|| sh.song.load(Relaxed) == 2 && sh.at.load(Relaxed) > 300); assert_eq!(sh.bad.lock().unwrap().map(|b| b.0), Some(1)); assert!(sh.playing.load(Relaxed));
        // next: five broken ones, then it stops
        sh.skip.store(1, Relaxed); until("five", &|| !sh.playing.load(Relaxed)); std::thread::sleep(Duration::from_millis(600)); assert_eq!((sh.song.load(Relaxed), sh.playing.load(Relaxed)), (7, false));
        pick(2); until("good again", &|| sh.at.load(Relaxed) > 300 && sh.playing.load(Relaxed)); sh.stop.store(true, Relaxed); let _ = h.join(); std::fs::remove_dir_all(d).unwrap();
    }
    /// A server that hangs up on everybody counts how often it is asked: a refused link is no reason to ask on and on.
    #[test]
    fn a_refused_link_is_given_up() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); let url = format!("https://{}/song", l.local_addr().unwrap());
        let asked = Arc::new(AtomicU32::new(0)); let a = asked.clone();
        std::thread::spawn(move || for s in l.incoming() { a.fetch_add(1, Relaxed); drop(s); });
        let sh = Arc::new(Shared::default()); let songs = Songs::new(vec!["/none/a.mp3".into()]);
        sh.queue(vec![0], Some(0)); *sh.guest.lock().unwrap() = Some((url, "a".into(), "b".into())); sh.pick.store(GUEST, Relaxed); sh.playing.store(true, Relaxed);
        let (s, t) = (sh.clone(), std::time::Instant::now()); let h = std::thread::spawn(move || run(s, songs, Some("sin-zero-test".into())));
        while !sh.lost.load(Relaxed) && t.elapsed().as_secs() < 60 { std::thread::sleep(Duration::from_millis(50)); }
        let took = t.elapsed(); std::thread::sleep(Duration::from_secs(3)); let n = asked.load(Relaxed);
        assert!(sh.lost.load(Relaxed) && !sh.playing.load(Relaxed) && sh.guest.lock().unwrap().is_none(), "not given up: asked {n} times, dead {}, loading {}", sh.dead.load(Relaxed), sh.loading.load(Relaxed));
        sh.stop.store(true, Relaxed); let _ = h.join(); println!("asked {n} times in {took:?}"); assert!(n <= 8, "asked {n} times");
    }
    #[test]
    fn a_waiting_ffmpeg_gives_the_same_sound() {
        let d = std::env::temp_dir().join(format!("sin-open-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); let f = d.join("it's 1.flac"); let f = f.to_str().unwrap();
        assert!(Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "lavfi", "-i", "anoisesrc=d=5:r=44100:seed=2", f]).status().unwrap().success());
        let take = |c: Option<Child>| { let mut c = c.unwrap(); while has(&c) == Has::Nothing { std::thread::sleep(Duration::from_millis(5)); } assert_eq!(has(&c), Has::Enough); let mut b = vec![]; c.stdout.take().unwrap().read_to_end(&mut b).unwrap(); let _ = c.wait(); b };
        let mut o = Opener::default(); o.ready(1.0); let (c, warm) = o.open(f, 0.0, 1.0); assert!(warm && o.spare.is_none()); let a = take(c); assert_eq!(a, take(cold(f, 0.0, 1.0))); assert!(a.len() > 8 * 48000 * 4);
        o.ready(1.0); let (c, warm) = o.open(f, 3.0, 1.0); let n = take(c).len() / 8; assert!(warm && (94000..101000).contains(&n), "{n}");
        // another speed, or a name it can't say: the slow way
        o.ready(1.0); let (c, warm) = o.open(f, 0.0, 0.8); assert!(!warm); end(c); assert_eq!(list("/a\nb", 0.0), None); assert_eq!(list("/it's", 1.5).unwrap(), "ffconcat version 1.0\nfile 'file:/it'\\''s'\ninpoint 1.50\n");
        // nothing there
        o.ready(1.0); let c = o.open("/no/such.mp3", 0.0, 1.0).0.unwrap(); std::thread::sleep(Duration::from_millis(900)); assert_eq!(has(&c), Has::Empty); end(Some(c)); std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn where_a_song_is_left() {
        // with silence at its end, without, with less than a second of it, and a short one
        assert_eq!([leave_at(200.0, 190.0, true, 4.0), leave_at(200.0, 190.0, false, 4.0), leave_at(200.0, 199.2, true, 4.0), leave_at(200.0, 190.0, true, 0.0), leave_at(200.0, 199.9, true, 0.0), leave_at(24.0, 24.0, true, 12.0)], [Some(186.5), Some(196.0), Some(196.0), Some(190.5), None, Some(18.0)]);
    }
    #[test]
    fn silence_at_the_start_goes_but_not_all_of_it() {
        let cut = |quiet: usize, level: f32| { let mut r = Resample::from_start(true); let all: Vec<u8> = (0..quiet + 9000).flat_map(|i| { let b = (if i < quiet { level } else { 0.5 }).to_le_bytes(); [b, b].concat() }).collect();
            for b in all.chunks(8192) { let from = r.have.len(); r.take(b); if r.lead > 0 { r.begin(from); } } assert_eq!(r.have.len() + r.cut, quiet + 9000); (r.cut, r.have.iter().position(|v| v[0] == 0.5).unwrap()) };
        assert_eq!(cut(20000, 0.0), (0, 20000)); assert_eq!(cut(0, 0.0), (0, 0)); let (c, left) = cut(96000, 0.0); assert!(c == 81600 && left == KEEP, "{c} {left}");
        // a soft start is music
        assert_eq!(cut(96000, 0.002), (0, 96000)); assert_eq!(cut(48000 * 20, 0.0).0, MOST);
    }
    /// Two real files, each with silence around its tone, and what comes out of the speakers.
    #[test]
    fn songs_blend_and_their_silence_is_left_out() {
        let d = std::env::temp_dir().join(format!("sin-blend-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); let p = |n: &str| d.join(n).to_str().unwrap().to_string();
        let song = |n: &str, hz: u32, a: u32, b: u32, c: u32| assert!(Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "lavfi", "-i", &format!("aevalsrc=0.3*sin({hz}*2*PI*t)*between(t\\,{a}\\,{}):s=48000:d={}", a + b, a + b + c), "-ac", "2", &p(n)]).status().unwrap().success());
        song("a.flac", 440, 2, 20, 5); song("b.flac", 1760, 3, 25, 0); song("c.flac", 440, 0, 25, 0);
        let near = |a: Option<(f64, f64)>, b: (f64, f64)| a.is_some_and(|a| (a.0 - b.0).abs() < 0.05 && (a.1 - b.1).abs() < 0.05); assert!(near(last_sound(&p("a.flac"), 27.0), (27.0, 22.0)), "{:?}", last_sound(&p("a.flac"), 27.0)); assert!(near(last_sound(&p("c.flac"), 25.0), (25.0, 25.0)));
        // it is shorter than it says
        assert_eq!(last_sound(&p("c.flac"), 60.0), None);
        let run_ = |blend: i32, trim: i32| { let (a, b, out) = (p("a.flac"), p("b.flac"), p(&format!("{blend}-{trim}.raw"))); std::thread::spawn(move || {
            let sh = Arc::new(Shared::default()); let songs = Songs::new(vec![a, b]); sh.queue(vec![0, 1], Some(0)); sh.set.put(Id::Blend as usize, blend); sh.set.put(Id::Trim as usize, trim); sh.spot.store(10_000, Relaxed); sh.playing.store(true, Relaxed);
            let (s, o) = (sh.clone(), out.clone()); let h = std::thread::spawn(move || run(s, songs, Some(o))); std::thread::sleep(Duration::from_secs(29)); let at = (sh.song.load(Relaxed), sh.at.load(Relaxed)); sh.stop.store(true, Relaxed); let _ = h.join(); std::thread::sleep(Duration::from_millis(500));
            let x: Vec<f32> = std::fs::read(out).unwrap().chunks_exact(8).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
            // each 50 ms: how much of either tone
            let of = |w: &[f32], hz: f32| { let (mut s, mut c) = (0f32, 0f32); for (i, v) in w.iter().enumerate() { let t = std::f32::consts::TAU * hz * i as f32 / 48000.0; s += v * t.sin(); c += v * t.cos(); } (s * s + c * c).sqrt() * 2.0 / w.len() as f32 };
            (x.chunks_exact(2400).map(|w| (of(w, 440.0), of(w, 1760.0))).collect::<Vec<_>>(), at) }) };
        let (both, trim, none) = (run_(3, 1), run_(0, 1), run_(0, 0)); let (both, trim, none) = (both.join().unwrap(), trim.join().unwrap(), none.join().unwrap());
        let last = |v: &[(f32, f32)]| v.iter().rposition(|e| e.0 > 0.01).unwrap() as f32 / 20.0; let first = |v: &[(f32, f32)]| v.iter().position(|e| e.1 > 0.01).unwrap() as f32 / 20.0; let full = both.0[200].0; assert!(full > 0.1, "{full}");
        println!("blend: 440 until {:.2}, 1760 from {:.2}; only trimmed: {:.2}, {:.2}; as it is: {:.2}, {:.2}; at {:?}", last(&both.0), first(&both.0), last(&trim.0), first(&trim.0), last(&none.0), first(&none.0), both.1);
        assert!(last(&both.0) - first(&both.0) > 1.5 && both.1.0 == 1); let (a, b) = ((first(&both.0) * 20.0) as usize, (last(&both.0) * 20.0) as usize);
        // while they blend it is about as loud as before, and it never jumps
        for w in both.0[a..b + 20].windows(2) { let l = |e: (f32, f32)| (e.0 * e.0 + e.1 * e.1).sqrt(); assert!(l(w[0]) > full * 0.6 && l(w[0]) < full * 1.3 && (w[1].0 - w[0].0).abs() < full * 0.35 && (w[1].1 - w[0].1).abs() < full * 0.25, "{w:?} of {full}"); }
        let gap = first(&trim.0) - last(&trim.0); assert!((0.6..1.1).contains(&gap), "{gap}"); let gap = first(&none.0) - last(&none.0); assert!((7.7..8.3).contains(&gap), "{gap}"); std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn songs_join_without_a_gap() {
        let song = |from: usize, n: usize| -> Vec<u8> { (from..from + n).flat_map(|i| { let v = (i as f32).to_le_bytes(); [v, v].concat() }).collect() };
        let (a, b) = (song(1, 1300), song(1301, 4000)); let (mut a, mut b) = (&a[..], &b[..]); let (mut r, mut o, mut second) = (Resample::default(), vec![], false);
        for _ in 0..8 { let mut x = [[0.0; 2]; B]; if !second && r.short(1.0, &mut a) { r.join(Resample::default()); second = true; } assert!(if second { r.fill(&mut x, 1.0, &mut b) } else { r.fill(&mut x, 1.0, &mut a) }); o.extend(x.map(|v| v[0])); }
        // one by one, and nothing twice or left out
        assert!(second && o.windows(2).skip(2).all(|w| w[1] - w[0] == 1.0), "{:?}", o.windows(2).position(|w| w[1] - w[0] != 1.0));
    }
    #[test]
    fn edges_are_soft_and_turn_without_a_jump() {
        for secs in [PAUSE.0, PAUSE.1, TURN.0, TURN.1] {
            let mut e = Edge { at: 0.0 }; let mut n = 0; let mut last = 0.0f32; while e.at < 1.0 { let g = e.step(true, secs); assert!(g >= last && g - last < 1.6 / (secs * 48000.0)); last = g; n += 1; }
            assert!((n as f32 - secs * 48000.0).abs() < 40.0, "{n}"); assert_eq!(e.gain(), 1.0);
        }
        // turned around on the way, again and again
        let mut e = Edge { at: 1.0 }; let mut last = 1.0f32; for i in 0..60000 { let up = i / 3000 % 2 == 1; let g = e.step(up, if up { PAUSE.1 } else { PAUSE.0 }); assert!((g - last).abs() < 1.6 / (0.3 * 48000.0)); last = g; }
        while e.at > 0.0 { e.step(false, PAUSE.0); } assert_eq!(e.gain(), 0.0);
    }
    #[test]
    fn a_new_song_comes_last_and_only_once() {
        let s = Songs::new(vec!["/m/a.mp3".into(), "/m/b.mp3".into()]); let other = s.clone();
        assert!(s.add("/m/new/A.m4a".into()) && !s.add("/m/b.mp3".into()) && !s.add("/m/new/A.m4a".into()));
        assert_eq!((other.len(), other.get(0), other.get(1), other.get(2)), (3, "/m/a.mp3", "/m/b.mp3", "/m/new/A.m4a"));
    }
    #[test]
    fn repeat_and_shuffle() {
        let sh = Shared::default(); let all: Vec<u32> = (0..40).collect(); let sorted = |v: &[u32]| { let mut v = v.to_vec(); v.sort(); v }; let order = || sh.order.lock().unwrap().clone();
        sh.queue(all.clone(), Some(0)); assert_eq!(order(), all);
        // off: it ends after the last one; all: the first again; one: itself
        assert_eq!((sh.follow(4, 40), sh.follow(39, 40), sh.round(39)), (Some(5), None, 0));
        sh.repeat.store(1, Relaxed); assert_eq!((sh.follow(4, 40), sh.follow(39, 40)), (Some(5), Some(0)));
        sh.repeat.store(2, Relaxed); assert_eq!((sh.follow(4, 40), sh.follow(39, 40)), (Some(4), Some(39)));
        // shuffled: the song that plays is the first, every song is there once, and the list keeps its numbers
        sh.shuffle.store(true, Relaxed); sh.queue(all.clone(), Some(7)); let a = order();
        assert!(a[0] == 7 && a != all && sorted(&a) == all && *sh.list.lock().unwrap() == all);
        // another order of the list changes nothing, other songs do
        let back: Vec<u32> = all.iter().rev().copied().collect(); sh.queue(back.clone(), None); assert_eq!((order(), sh.list.lock().unwrap().clone()), (a.clone(), back)); sh.song.store(9, Relaxed); sh.queue((0..30).collect(), None); assert_eq!((order()[0], order().len()), (9, 30));
        // at the end of a round a new one, and asked twice it says the same
        sh.queue(all.clone(), Some(9)); sh.repeat.store(1, Relaxed); let l = *order().last().unwrap() as i32; let m = sh.follow(l, 40); assert!(m.is_some() && m != Some(l) && sh.follow(l, 40) == m); assert_eq!(sorted(&order()), all);
        sh.repeat.store(0, Relaxed); let l = *order().last().unwrap() as i32; assert_eq!(sh.follow(l, 40), None); let f = sh.round(l); assert!(f as i32 != l && order()[0] == f && *order().last().unwrap() as i32 == l && sorted(&order()) == all);
        // back from the first one: a song before it, and all others are still to come
        let mut o = order(); let (f, l) = (o[0], o[39]); sh.around(&mut o, f as i32, -1); assert_eq!((step(&o, f as i32, -1, 40), o[0], o[1]), (l as i32, l, f));
        // off again: the list as it is
        sh.shuffle.store(false, Relaxed); sh.queue(all.clone(), None); assert_eq!(order(), all);
        // a single song
        sh.queue(vec![3], Some(3)); assert_eq!((sh.follow(3, 40), sh.round(3)), (None, 3)); sh.repeat.store(1, Relaxed); sh.shuffle.store(true, Relaxed); assert_eq!(sh.follow(3, 40), Some(3));
    }
    #[test]
    fn a_song_that_left_the_list_plays_on_and_the_one_after_it_follows() {
        let sh = Shared::default(); let order = || sh.order.lock().unwrap().clone(); let go = |n: i32, by: i32| { let m = { let mut o = sh.order.lock().unwrap(); sh.around(&mut o, n, by); step(&o, n, by, 40) }; sh.prune(m); sh.song.store(m as u32, Relaxed); m };
        // taken out while it plays, the list is read again, and it is gone once another one plays
        sh.queue(vec![5, 9, 2, 7], Some(9)); sh.song.store(9, Relaxed); sh.change(vec![5, 2, 7]); sh.queue(vec![5, 2, 7], None); assert_eq!((order(), sh.list.lock().unwrap().clone()), (vec![5, 9, 2, 7], vec![5, 2, 7]));
        assert_eq!((sh.follow(9, 40), go(9, 1), order()), (Some(2), 2, vec![5, 2, 7])); assert_eq!(go(2, -1), 5);
        // the last one, then the one after it too, and another order in between
        sh.song.store(7, Relaxed); sh.change(vec![5, 2]); assert_eq!((order(), sh.follow(7, 40)), (vec![5, 2, 7], None)); sh.repeat.store(1, Relaxed); assert_eq!(sh.follow(7, 40), Some(5));
        sh.queue(vec![1, 2, 3, 4], Some(2)); sh.song.store(2, Relaxed); sh.change(vec![1, 3, 4]); sh.change(vec![1, 4]); sh.queue(vec![4, 1], None); assert_eq!((order(), go(2, 1), order()), (vec![2, 4, 1], 4, vec![4, 1]));
        // back into the list, and other songs too
        sh.change(vec![4, 1, 8]); assert_eq!((order(), go(1, 1)), (vec![4, 1, 8], 8));
        // shuffled: the others keep their order, a new one comes after the one that plays
        sh.shuffle.store(true, Relaxed); let all: Vec<u32> = (0..20).collect(); sh.queue(all.clone(), Some(3)); sh.song.store(3, Relaxed); go(3, 1); let n = go(sh.song.load(Relaxed) as i32, 1) as u32; let was = order(); let rest: Vec<u32> = all.iter().copied().filter(|s| *s != n).collect();
        sh.change(rest.clone()); assert_eq!(order(), was); sh.queue(rest.clone(), None); assert_eq!(order(), was); sh.change(rest.iter().copied().chain([30]).collect()); let o = order(); assert!(o.iter().position(|s| *s == 30) > o.iter().position(|s| *s == n) && o.len() == 21);
        assert_eq!(go(n as i32, 1) as u32, o[3]); assert!(!order().contains(&n) && order().len() == 20);
        // a whole library instead of a list that is empty now
        sh.change((0..40).collect()); assert_eq!((order().len(), order()[0]), (40, sh.song.load(Relaxed)));
    }
    #[test]
    fn next_and_back_follow_the_order() {
        let o = [4, 2, 0];
        assert_eq!([step(&o, 4, 1, 5), step(&o, 0, 1, 5), step(&o, 4, -1, 5), step(&o, 3, 1, 5), step(&[], 4, 1, 5)], [2, 4, 0, 4, 0]);
    }
    #[test]
    fn speed_moves_the_pitch_and_plain_speed_moves_nothing() {
        let d: Vec<u8> = (0..48000).flat_map(|i| { let b = ((i as f32 * 0.05).sin() * 0.61035).to_le_bytes(); [b, b].concat() }).collect();
        for rate in [1.0f32, 0.8, 1.25] {
            let (mut r, mut s, mut o) = (Resample::default(), &d[..], vec![]);
            let mut x = [[0.0; 2]; B]; while r.fill(&mut x, rate, &mut s) { o.extend(x); }
            assert!((o.len() as f32 - 48000.0 / rate).abs() < 1100.0);
            for (i, v) in o[..o.len() - 9].iter().enumerate().step_by(77) { let w = ((i as f64 * rate as f64 + 1.0) as f32 * 0.05).sin() * 0.61035; assert!((v[0] - w).abs() < 2e-3, "{rate} {i} {} {w}", v[0]); }
        }
    }
}
