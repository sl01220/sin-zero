//! The button on headphones with a wire. The jack says nothing about it, but the button joins the line of the headset's microphone
//! to ground, and that is a jump no voice makes: up to the end of the scale, a fall without any sound in it, and silence while it
//! is held. Only the lowest and highest value of every 10 ms are looked at. No sound is kept or sent anywhere.
use std::{io::Read, path::{Path, PathBuf}, os::fd::{AsRawFd, FromRawFd, OwnedFd}, process::{Child, Command, Stdio}, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::Relaxed}}, time::{Duration, Instant}};

#[derive(Default, Clone, Copy, PartialEq, Debug)]
enum At { #[default] Open, /** It jumped up: blocks since then, and whether the fall was seen. */ Down(u32, bool), /** Held, for so many blocks. */ Held(u32), /** Let go: the jump back takes a moment. */ Up(u32) }
/** One button of the three on the wire. */ #[derive(Clone, Copy, PartialEq, Debug)]
pub enum Button { Top, Middle, Bottom }
/// How far the jump back goes when the upper, the middle and the lower button is let go: every button has its own resistor. 0: the headset has no such button.
pub type Marks = [i32; 3];
/// The three marks, and after them which of the two kinds of plug it is (the microphone on the ring next to the cable, or on the one before), as the switch of the jack has it.
pub fn marks(t: &str) -> Option<(Marks, Option<bool>)> {
    let w: Vec<&str> = t.split_whitespace().collect(); let v: Vec<i32> = w.iter().take(3).filter_map(|w| w.parse().ok()).filter(|v| *v == 0 || (3000..32767).contains(v)).collect();
    let m: Marks = v.try_into().ok()?; (m[1] > 0).then_some((m, w.get(3).and_then(|w| match *w { "on" => Some(true), "off" => Some(false), _ => None })))
}
/// Within so many thousandths of each other.
fn near(a: i32, b: i32, k: i32) -> bool { (a - b).abs() * 1000 <= a.max(b) * k }

/// The page where the buttons are shown to the app: each is pressed twice, the middle one first, because every headset with a button has that.
pub struct Setup { /** Which one is asked for, 3: all are known. */ pub step: usize, pub got: Marks, last: Option<i32>, pub note: &'static str, since: Instant, /** The other kind of plug is tried. */ pub other: bool, tried: u32 }
impl Setup {
    pub const ORDER: [usize; 3] = [1, 0, 2];
    fn new() -> Setup { Setup { step: 0, got: [0; 3], last: None, note: "", since: Instant::now(), other: false, tried: 0 } }
    /// For the pictures.
    pub fn show(step: usize, got: Marks, last: Option<i32>, note: &'static str) -> Setup { Setup { step, got, last, note, ..Setup::new() } }
    /// Of the one that is asked for the first press was seen.
    pub fn half(&self) -> bool { self.last.is_some() }
    pub fn done(&self) -> bool { self.step >= 3 }
    fn hear(&mut self, d: i32) {
        if self.done() { return; } (self.since, self.note) = (Instant::now(), "");
        // over one per cent apart they were never mixed up, and the same button stays within two of itself
        if self.got.iter().any(|g| *g > 0 && near(*g, d, 12)) { self.last = None; self.note = "Same as one before. Try the other one"; return; }
        match self.last { Some(l) if near(l, d, 25) => { self.got[Self::ORDER[self.step]] = (l + d) / 2; self.last = None; self.step += 1; } Some(_) => { self.last = Some(d); self.note = "Not clear yet. Press it once more"; } None => self.last = Some(d) }
    }
    /// It has no such button. The middle one can't be left out.
    fn skip(&mut self) { if (1..3).contains(&self.step) { self.step += 1; (self.last, self.note) = (None, ""); } }
    /// Nothing came for a while: is it time to try the other kind of plug?
    fn turn(&mut self) -> bool {
        if self.step > 0 || self.last.is_some() || self.since.elapsed().as_secs() < 8 { return false; } self.since = Instant::now(); self.tried += 1;
        if self.tried > 2 { return false; } self.other = !self.other; self.note = if self.other { "Trying the other kind of plug" } else { "No button seen. It needs a microphone" }; true
    }
}
#[derive(Default)]
pub struct Press { at: At, clicks: u32, since: u32, /** The microphone is set low, so the jumps stay on the scale and tell which button it was. */ low: bool, marks: Option<Marks>, deep: i16, /** A click that is over in a moment. */ due: bool }
impl Press {
    const QUIET: i16 = 400;
    pub fn low(m: Option<Marks>) -> Press { Press { low: true, marks: m, ..Press::default() } }
    /// Longer than this is no click: it is held, or the plug was pulled.
    const LONG: u32 = 80;
    /// So long after a click another one may follow.
    const NEXT: u32 = 45;
    /// The same without counting: how far it jumped when a button was let go, at once.
    fn jump(&mut self, lo: i16, hi: i16) -> Option<i32> { self.step(lo, hi); self.clicks = 0; if !self.due || self.at != At::Up(2) { return None; } self.due = false; Some(-(self.deep as i32)) }
    /// Where the buttons can be told apart: the one that was let go.
    pub fn which(&mut self, lo: i16, hi: i16) -> Option<Button> {
        let d = self.jump(lo, hi)?;
        // set high every jump goes to the end of the scale: then it is a button, and no more is known
        let Some(m) = self.marks.filter(|_| self.low) else { return Some(Button::Middle) }; let k = (0..3).filter(|k| m[*k] > 0).min_by_key(|k| (m[*k] - d).abs())?;
        Some(if near(m[k], d, 80) { [Button::Top, Button::Middle, Button::Bottom][k] } else { Button::Middle })
    }
    /// The next 10 ms. Gives how many clicks came one after the other, when no more follow.
    pub fn step(&mut self, lo: i16, hi: i16) -> Option<u32> {
        // so high the line jumps when a button goes down, and so low when it is let go
        let least = self.marks.and_then(|m| m.into_iter().filter(|v| *v > 0).min()).unwrap_or(8000);
        let (top, end) = if self.low { ((least * 9 / 10) as i16, -(least * 3 / 4) as i16) } else { (32000, -32000) };
        let quiet = lo > -Self::QUIET && hi < Self::QUIET;
        self.at = match self.at {
            At::Open if hi >= top && lo > end => At::Down(0, false),
            // let go after it was held for long
            At::Open if lo <= end => At::Up(0),
            At::Open => At::Open,
            At::Down(_, true) if quiet => At::Held(0),
            At::Down(n, _) if n >= 12 || lo <= end => At::Open,
            At::Down(n, fell) => At::Down(n + 1, fell || hi < 0),
            At::Held(n) if lo <= end => { if (2..=Self::LONG).contains(&n) { self.clicks += 1; self.since = 0; (self.due, self.deep) = (true, lo); } At::Up(0) }
            At::Held(_) if hi >= top => At::Down(0, false),
            At::Held(n) if n > Self::LONG || lo < -4000 || hi > 4000 => At::Open,
            At::Held(n) => At::Held(n + 1),
            At::Up(n) if n < 2 => { self.deep = self.deep.min(lo); At::Up(n + 1) }
            At::Up(n) if n >= 5 => At::Open,
            At::Up(n) => At::Up(n + 1),
        };
        if self.clicks == 0 || matches!(self.at, At::Down(..) | At::Held(_)) { return None; }
        self.since += 1; if self.since < Self::NEXT { return None; }
        Some(std::mem::take(&mut self.clicks))
    }
}
/// As the button of a phone: once plays and pauses, twice is the next song, three times the one before. The numbers are those of the keys that Bluetooth headphones send.
fn code(clicks: u32) -> Option<u8> { match clicks { 1 => Some(164), 2 => Some(163), 3 => Some(165), _ => None } }

fn key(b: Button) -> u8 { match b { Button::Top => 165, Button::Middle => 164, Button::Bottom => 163 } }

/// How strong the microphone of the headset is made. It belongs to the whole device, so what it was is written down first and put back.
struct Gain { note: PathBuf, card: String }
impl Gain {
    const NAME: &str = "name=ADCL PGA Volume"; const PLUG: &str = "name=Mic Jack Switch";
    fn plug(&self) -> Option<bool> { let t = self.amixer(&["cget", Self::PLUG])?; Some(t.split(": values=").nth(1)?.trim_start().starts_with("on")) }
    fn set_plug(&self, on: bool) { self.amixer(&["cset", Self::PLUG, if on { "on" } else { "off" }]); }
    fn new(note: PathBuf) -> Option<Gain> { let t = std::fs::read_to_string("/proc/asound/cards").ok()?; let card = t.lines().find(|l| l.contains("ES8389") && l.contains('['))?.split_whitespace().next()?.to_string(); Some(Gain { note, card }) }
    fn amixer(&self, a: &[&str]) -> Option<String> { let o = Command::new("timeout").args(["3", "amixer", "-c", &self.card]).args(a).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?; o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned()) }
    /// True: it is low now.
    fn lower(&self) -> bool {
        let Some(v) = self.amixer(&["cget", Self::NAME]).and_then(|t| t.split(": values=").nth(1)?.split_whitespace().next()?.parse::<u32>().ok()) else { return false };
        // a note from before stands for the true one: the app was killed, and this is still the low one
        if !self.note.exists() && std::fs::write(&self.note, v.to_string()).is_err() { return false; } self.amixer(&["cset", Self::NAME, "0"]).is_some()
    }
    fn back(&self) { if let Ok(v) = std::fs::read_to_string(&self.note) && self.amixer(&["cset", Self::NAME, v.trim()]).is_some() { let _ = std::fs::remove_file(&self.note); } }
}
/// Is something in the jack? None: there is no such jack.
fn plugged() -> Option<bool> {
    let d = std::fs::read_dir("/sys/class/input").ok()?.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("event")).find(|e| std::fs::read_to_string(e.path().join("device/name")).is_ok_and(|n| n.trim_end().ends_with("Audio Headphones")))?;
    let f = std::fs::File::open(format!("/dev/input/{}", d.file_name().to_string_lossy())).ok()?; let mut b = [0u8; 8];
    // SAFETY: EVIOCGSW(8) writes at most 8 bytes into our buffer. Bit 2 is SW_HEADPHONE_INSERT.
    (unsafe { libc::ioctl(f.as_raw_fd(), 0x8008_451b_u32 as _, b.as_mut_ptr()) } >= 0).then_some(b[0] & 4 != 0)
}
pub struct Wire { ear: Option<(Child, Arc<AtomicBool>, std::thread::JoinHandle<()>)>, /** Music plays. */ sings: Arc<AtomicBool>, marks: Option<Marks>, /** The kind of plug of this headset, if it is known. */ plug: Option<bool>, note: PathBuf, file: PathBuf, pub setup: Option<Setup>, /** The jumps that were heard for it. */ heard: Arc<Mutex<Vec<i32>>>, looked: Option<Instant>, /** Clicks come out here. */ pub out: Option<OwnedFd>, into: Option<Arc<OwnedFd>> }
impl Wire {
    /// `keep`: the folder of the app. The file "headset" in it has the marks of the three buttons; without it every button is the same one.
    pub fn new(keep: &Path) -> Wire {
        let mut p = [0i32; 2];
        // SAFETY: a new pipe, and both ends are ours alone.
        let ends = unsafe { if libc::pipe2(p.as_mut_ptr(), libc::O_NONBLOCK | libc::O_CLOEXEC) == 0 { Some((OwnedFd::from_raw_fd(p[0]), OwnedFd::from_raw_fd(p[1]))) } else { None } };
        let (out, into) = ends.map_or((None, None), |(a, b)| (Some(a), Some(Arc::new(b)))); let note = keep.join("mic-was"); if note.exists() && let Some(g) = Gain::new(note.clone()) { g.back(); }
        let file = keep.join("headset"); let known = std::fs::read_to_string(&file).ok().and_then(|t| marks(&t));
        Wire { ear: None, sings: Arc::default(), marks: known.map(|k| k.0), plug: known.and_then(|k| k.1), note, file, setup: None, heard: Arc::default(), looked: None, out, into }
    }
    /// The page of the setup is open: it hears every press until it is left.
    pub fn begin(&mut self) { if self.setup.is_none() { self.stop(); self.looked = None; self.heard.lock().unwrap().clear(); self.setup = Some(Setup::new()); } }
    pub fn leave(&mut self) { if let Some(s) = self.setup.take() { self.stop(); self.looked = None; if s.other && !s.done() { self.swap(); } } }
    /// The switch of the jack to the other kind of plug.
    fn swap(&self) -> Option<bool> { let g = Gain::new(self.note.clone())?; let to = !g.plug()?; g.set_plug(to); Some(to) }
    /// The button that is asked for is not there. True: all was known already, the page can go.
    pub fn skip(&mut self) -> bool { let Some(s) = &mut self.setup else { return true }; if s.done() { return true; } s.skip(); if s.done() { self.learn(); } false }
    fn learn(&mut self) {
        let Some(s) = &self.setup else { return }; let plug = Gain::new(self.note.clone()).and_then(|g| g.plug()); let [a, b, c] = s.got; (self.marks, self.plug) = (Some(s.got), plug);
        let t = format!("{a} {b} {c}{}\n", match plug { Some(true) => " on", Some(false) => " off", None => "" }); eprintln!("headphones: set up, {}", t.trim()); let new = self.file.with_extension("new"); let _ = std::fs::write(&new, t).and_then(|_| std::fs::rename(&new, &self.file));
    }
    /// Something is in the jack and is listened to.
    pub fn on(&self) -> bool { self.ear.is_some() }
    /// Listens to the line while it is wanted and something is in the jack. Looks at the jack every two seconds.
    pub fn tick(&mut self, want: bool, sings: bool) {
        self.sings.store(sings, Relaxed);
        if let Some(s) = &mut self.setup {
            let was = s.done(); for d in std::mem::take(&mut *self.heard.lock().unwrap()) { s.hear(d); } if self.ear.is_none() { s.since = Instant::now(); }
            let (now, turn) = (s.done(), s.turn()); if now && !was { self.learn(); } if turn { self.swap(); }
        }
        if !want && self.setup.is_none() { self.stop(); self.looked = None; return; }
        if self.looked.is_some_and(|t| t.elapsed() < Duration::from_secs(2)) { return; } self.looked = Some(Instant::now());
        if self.ear.as_mut().is_some_and(|e| e.0.try_wait().is_ok_and(|s| s.is_some())) { self.stop(); }
        match (plugged() == Some(true), self.ear.is_some()) { (true, false) => self.start(), (false, true) => self.stop(), _ => {} }
    }
    fn start(&mut self) {
        let Some(into) = self.into.clone() else { return };
        // both sides: the line of the headset is the left one, the right one is empty
        let mut c = Command::new("parec"); c.args(["--raw", "--format=s16le", "--rate=16000", "--channels=2", "--latency-msec=100", "--client-name=Sin Zero"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()); crate::station::bound(&mut c);
        let Ok(mut c) = c.spawn() else { return }; let Some(mut o) = c.stdout.take() else { return }; let on = Arc::new(AtomicBool::new(true)); let teach = self.setup.is_some(); if !teach && let (Some(p), Some(g)) = (self.plug, Gain::new(self.note.clone())) && g.plug() == Some(!p) { g.set_plug(p); }
        // with one button only there is nothing to tell apart: that one is counted
        let (run, sings, heard, note, marks) = (on.clone(), self.sings.clone(), self.heard.clone(), self.note.clone(), self.marks.filter(|m| !teach && (m[0] > 0 || m[2] > 0))); eprintln!("headphones: listening for the button on the wire");
        let h = std::thread::spawn(move || {
            let gain = if teach || marks.is_some() { Gain::new(note) } else { None }; let (mut b, mut p, mut low, mut skip) = ([0u8; 640], Press::default(), false, 0);
            while run.load(Relaxed) && o.read_exact(&mut b).is_ok() {
                // low only while music plays: paused, somebody may want to record a voice
                if let Some(g) = &gain && (teach || sings.load(Relaxed)) != low { low = !low; p = if low { if g.lower() { Press::low(marks) } else { Press::default() } } else { g.back(); Press::default() }; skip = 30; }
                if skip > 0 { skip -= 1; continue; }
                let (lo, hi) = b.chunks_exact(4).map(|s| i16::from_le_bytes([s[0], s[1]])).fold((i16::MAX, i16::MIN), |(l, h), v| (l.min(v), h.max(v)));
                let k = if teach { p.jump(lo, hi).map(|d| { eprintln!("headphones: setup hears {d}"); heard.lock().unwrap().push(d); 0 }) } else if marks.is_some() { p.which(lo, hi).map(|b| { eprintln!("headphones: {b:?}, {}", p.deep); key(b) }) } else { p.step(lo, hi).and_then(code) };
                // SAFETY: one byte from our own memory into our own pipe, which does not block.
                if let Some(k) = k && run.load(Relaxed) { unsafe { libc::write(into.as_raw_fd(), [k].as_ptr().cast(), 1); } }
            }
            if let Some(g) = &gain { g.back(); }
        });
        self.ear = Some((c, on, h));
    }
    fn stop(&mut self) { if let Some((mut c, on, h)) = self.ear.take() { on.store(false, Relaxed); let _ = c.kill(); let _ = c.wait(); let _ = h.join(); eprintln!("headphones: no longer listening"); } }
    pub fn fd(&self) -> i32 { self.out.as_ref().map_or(-1, |f| f.as_raw_fd()) }
    pub fn read(&self) -> Vec<u16> {
        let mut b = [0u8; 16];
        // SAFETY: reads into our buffer, from our own pipe, which does not block.
        let n = if self.out.is_some() { unsafe { libc::read(self.fd(), b.as_mut_ptr().cast(), b.len()) } } else { 0 }; b[..n.max(0) as usize].iter().filter(|c| **c > 0).map(|c| *c as u16).collect()
    }
}
impl Drop for Wire { fn drop(&mut self) { self.stop(); } }

#[cfg(test)]
mod tests {
    use super::*;
    /// Lowest and highest of every 10 ms, measured on a CardputerZero while a song played: seven clicks, and hard blowing into the microphone between them.
    fn real() -> Vec<(i16, i16)> { include_str!("wire-test.txt").lines().map(|l| { let (a, b) = l.split_once(' ').unwrap(); (a.parse().unwrap(), b.parse().unwrap()) }).collect() }
    fn all(v: &[(i16, i16)]) -> Vec<u32> { let mut p = Press::default(); v.iter().chain(&[(-60, 60); 60]).filter_map(|x| p.step(x.0, x.1)).collect() }
    /// One real click of so many blocks: down, held, up and the way back.
    fn click(held: usize) -> Vec<(i16, i16)> { let mut v = vec![(-17482, 32767), (-3914, -2044), (-1994, -806), (-808, -323), (-336, -117), (-166, -22)]; v.extend(vec![(-60, 60); held]); v.extend([(-32768, 18411), (-3750, 18583), (-2620, 32767), (-2840, -716), (-1300, -500), (-500, -170), (-220, -60)]); v }
    #[test]
    fn real_clicks_and_no_others() { let v = real(); assert_eq!(all(&v), [1; 7]); assert!(all(&v[..150]).is_empty()); }
    /// The same with the microphone set low: five times the upper button, the middle one, the lower one.
    const THREE: Marks = [15310, 15755, 12010];
    #[test]
    fn three_buttons() {
        let v: Vec<(i16, i16)> = include_str!("wire-test3.txt").lines().map(|l| { let (a, b) = l.split_once(' ').unwrap(); (a.parse().unwrap(), b.parse().unwrap()) }).collect();
        let mut p = Press::low(Some(THREE)); let got: Vec<_> = v.iter().filter_map(|x| p.which(x.0, x.1)).collect(); assert_eq!(got, [[Button::Top; 5], [Button::Middle; 5], [Button::Bottom; 5]].concat());
        // set high it is only known that it was a button; blowing is none, at a fifth of the strength neither
        let mut p = Press::default(); assert_eq!(real().iter().filter_map(|x| p.which(x.0, x.1)).collect::<Vec<_>>(), [Button::Middle; 7]);
        let mut p = Press::low(Some(THREE)); assert_eq!(real().iter().filter(|x| x.0 > -32000 && x.1 < 32000).filter_map(|x| p.which(x.0 / 4, x.1 / 4)).count(), 0);
        assert_eq!([marks("15310 15755 12010\n"), marks("15310 15755 12010 off"), marks("0 15755 0 on"), marks("15755 0 0"), marks("1 2 3"), marks("15310 15755"), marks("")], [Some((THREE, None)), Some((THREE, Some(false))), Some(([0, 15755, 0], Some(true))), None, None, None, None]); assert_eq!([Button::Top, Button::Middle, Button::Bottom].map(key), [165, 164, 163]);
    }
    #[test]
    fn the_setup_learns_a_headset() {
        // the real presses, as if they were made for it: middle, upper, lower
        let v: Vec<(i16, i16)> = include_str!("wire-test3.txt").lines().map(|l| { let (a, b) = l.split_once(' ').unwrap(); (a.parse().unwrap(), b.parse().unwrap()) }).collect(); let mut p = Press::low(None); let d: Vec<i32> = v.iter().filter_map(|x| p.jump(x.0, x.1)).collect(); assert_eq!(d.len(), 15);
        for k in 0..4 { let mut s = Setup::new(); for i in [5 + k, 6 + k, k, 1 + k, 10 + k, 11 + k] { assert!(!s.done()); s.hear(d[i]); } assert!(s.done() && s.note.is_empty()); let mut p = Press::low(Some(s.got)); assert_eq!(v.iter().filter_map(|x| p.which(x.0, x.1)).collect::<Vec<_>>(), [[Button::Top; 5], [Button::Middle; 5], [Button::Bottom; 5]].concat()); }
        // the middle one again is no other button; one that is not there is left out, but never the middle one
        let mut s = Setup::new(); s.skip(); assert_eq!(s.step, 0); s.hear(d[5]); assert!(s.half()); s.hear(d[6]); assert_eq!(s.step, 1); s.hear(d[7]); assert!(!s.half() && s.note.starts_with("Same")); s.skip(); s.skip(); assert!(s.done() && s.got[0] == 0 && s.got[1] > 15000 && s.got[2] == 0);
        // two that differ: once more
        let mut s = Setup::new(); s.hear(15000); s.hear(12000); assert!(s.half() && s.note.starts_with("Not clear")); s.hear(12050); assert_eq!((s.step, s.got[1]), (1, 12025));
        // silence: the other kind of plug, back again, and then it stays
        let mut s = Setup::new(); assert!(!s.turn()); let mut o = vec![]; for _ in 0..4 { s.since = Instant::now() - Duration::from_secs(9); o.push((s.turn(), s.other)); } assert_eq!(o, [(true, true), (true, false), (false, false), (false, false)]);
    }
    #[test]
    fn once_twice_three_times() {
        let gap = |n| vec![(-60i16, 60i16); n];
        assert_eq!(all(&click(12)), [1]); assert_eq!(all(&[click(8), gap(12), click(8)].concat()), [2]); assert_eq!(all(&[click(8), gap(12), click(8), gap(20), click(10)].concat()), [3]); assert_eq!(all(&[click(8), gap(80), click(8)].concat()), [1, 1]);
        assert_eq!([1, 2, 3, 4].map(code), [Some(164), Some(163), Some(165), None]);
    }
    #[test]
    fn held_or_pulled_out_is_no_click() {
        assert!(all(&click(200)).is_empty()); assert_eq!(all(&[click(200), vec![(-60, 60); 30], click(9)].concat()), [1]);
        // the plug pulled: a jump and then nothing. A shout that reaches the end of the scale. Silence. The end of the scale all the time
        let mut v = click(5); v.truncate(6); v.extend(vec![(-3, 3); 300]); assert!(all(&v).is_empty()); assert!(all(&[(-32768, 32767); 300]).is_empty()); assert!(all(&[(-20000, 32767), (-32768, 30000), (-9000, 8000), (-60, 60), (-32768, 32767), (-60, 60)]).is_empty()); assert!(all(&[(-60, 60); 300]).is_empty());
    }
}
