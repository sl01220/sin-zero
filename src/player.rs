//! Plays a list of files: ffmpeg opens them, the room turns them, pacat plays them.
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
    pub order: Mutex<Vec<u32>>, pub tap: crate::spectrum::Tap,
    /// The test sound: which (0 none), the pitch asked for, the pitch heard now, "I hear it", the stage and
    /// the results in Hz (0: not heard).
    pub test: AtomicU32, pub tone: AtomicU32, pub hz: AtomicU32, pub heard: AtomicBool, pub stage: AtomicU32, pub low: AtomicU32, pub high: AtomicU32,
    pub mind: mind::Mix,
    pub set: Sets, pub playing: AtomicBool, pub stop: AtomicBool, pub song: AtomicU32,
    /// Asked for: +1 next, -1 back, and seconds to jump.
    pub skip: AtomicI32, pub jump: AtomicI32,
    /// The jump key went down just now; false while it is only held.
    pub press: AtomicBool,
    /// The sound comes out of the built-in speaker. Read before each test.
    pub speaker: AtomicBool,
    /// The app closes: how much of the sound is gone, 0 to 1000. For checks: open no song before it plays.
    pub hush: AtomicU32, pub late: AtomicBool,
    /// Milliseconds into the song; how far the head is turned left, in degrees.
    pub at: AtomicU32,
    /// Seconds the song lasts at normal speed, 0 while unknown; a song asked for by number, plus 1.
    pub length: AtomicU32, pub pick: AtomicU32, pub yaw: AtomicI32, pub level: AtomicU32, pub dead: AtomicBool,
    /// A song was asked for and no sound of it has come yet.
    pub loading: AtomicBool,
    /// Played instead of a song from the list: file, title, artist.
    pub guest: Mutex<Option<(String, String, String)>>,
    /// Longest time one block took, in microseconds; a block lasts 10667.
    pub work: AtomicU32,
}

impl Shared {
    /// The file that plays now.
    pub fn path(&self, songs: &Songs) -> String { self.guest.lock().unwrap().as_ref().map_or_else(|| songs.get(self.song.load(Relaxed) as usize).to_string(), |g| g.0.clone()) }
}
/// Asks for the guest instead of a number.
pub const GUEST: u32 = u32::MAX;
fn child(c: &mut Command) -> Option<Child> {
    // SAFETY: prctl is async-signal-safe. The tool must not outlive the app, even a killed one.
    unsafe { c.pre_exec(|| { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL); Ok(()) }); }
    c.stderr(Stdio::null()).spawn().ok()
}
fn decode(f: &str, from: f32, stretch: f32) -> Option<Child> {
    // Songs at 48 kHz pass untouched; soxr brings the rest there with errors near -150 dB. The stretcher
    // costs three times as much as the decoding and leaves errors at -67 dB: only when it is needed.
    let mut chain = String::from("aresample=48000:resampler=soxr:precision=24");
    if (stretch - 1.0).abs() > 1e-4 { chain += &format!(",atempo={0:.5},atempo={0:.5}", stretch.sqrt()); }
    child(Command::new("ffmpeg").args(["-v", "error", "-nostdin", "-threads", "1", "-filter_threads", "1", "-ss", &format!("{from:.2}"), "-i", f, "-vn", "-af", &chain, "-f", "f32le", "-ac", "2", "-ar", "48000", "-"]).stdin(Stdio::null()).stdout(Stdio::piped()))
}
/// Plays samples faster or slower, which also moves the pitch. Smooth curve through four samples.
#[derive(Default)]
pub struct Resample { have: Vec<[f32; 2]>, at: f64, odd: Vec<u8>, eof: bool }
impl Resample {
    /// Fills a block; false when the song is over.
    pub fn fill(&mut self, x: &mut [[f32; 2]; B], rate: f32, from: &mut impl Read) -> bool {
        let need = (self.at + rate as f64 * B as f64) as usize + 4;
        let mut b = [0u8; 8192];
        while self.have.len() < need && !self.eof {
            match from.read(&mut b) { Ok(n) if n > 0 => self.odd.extend_from_slice(&b[..n]), _ => self.eof = true }
            let k = self.odd.len() / 8 * 8;
            self.have.extend(self.odd[..k].chunks_exact(8).map(|b| [f32::from_le_bytes([b[0], b[1], b[2], b[3]]), f32::from_le_bytes([b[4], b[5], b[6], b[7]])]));
            self.odd.drain(..k);
        }
        let over = self.have.len() < need;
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
/// The song `by` places further in the order.
fn step(order: &[u32], n: i32, by: i32, count: i32) -> i32 {
    match order.iter().position(|&s| s as i32 == n) { Some(p) => order[(p as i32 + by).rem_euclid(order.len() as i32) as usize] as i32, None => (n + by).rem_euclid(count) }
}
fn end(c: Option<Child>) { if let Some(mut c) = c { let _ = c.kill(); let _ = c.wait(); } }

/// ffprobe tells how long each new song is.
fn measure(sh: Arc<Shared>, songs: Songs) {
    let (mut known, mut long) = (String::new(), 0);
    while !sh.stop.load(Relaxed) {
        let n = sh.path(&songs);
        if n != known {
            known = n; sh.length.store(0, Relaxed);
            let o = Command::new("timeout").args(["5", "ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", &known]).stdin(Stdio::null()).stderr(Stdio::null()).output();
            let secs = o.ok().and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<f32>().ok()).unwrap_or(0.0);
            long = secs.round() as u32;
        }
        // the player sets it to 0 at every change, also when the same song comes back
        if sh.length.load(Relaxed) == 0 && sh.path(&songs) == known { sh.length.store(long, Relaxed); }
        std::thread::sleep(Duration::from_millis(500));
    }
}
/// Another song: nothing is known of it yet.
fn new_song(sh: &Shared) { sh.jump.store(0, Relaxed); sh.length.store(0, Relaxed); sh.at.store(0, Relaxed); }
/// Where a jump leads: never before the start, nor behind the end once the length is known (0: not yet).
fn seek(secs: f64, jump: i32, length: u32) -> f64 { let t = (secs + jump as f64).max(0.0); if length > 0 { t.min(length as f64) } else { t } }
pub fn run(sh: Arc<Shared>, songs: Songs, sink: Option<String>) {
    { let (s, l) = (sh.clone(), songs.clone()); std::thread::spawn(move || measure(s, l)); }
    let mut c = Command::new("pacat");
    c.args(["--playback", "--raw", "--format=float32le", "--rate=48000", "--channels=2", "--latency-msec=60", "--client-name=Sin Zero"]).stdin(Stdio::piped()).stdout(Stdio::null());
    if let Some(s) = sink { c.arg(format!("--device={s}")); }
    let Some(mut out) = child(&mut c) else { sh.dead.store(true, Relaxed); return };
    let mut pipe = out.stdin.take().unwrap();
    // SAFETY: our own pipe. A short one, so keys and head turns are heard at once.
    unsafe { libc::fcntl(pipe.as_raw_fd(), libc::F_SETPIPE_SZ, 8192); }
    let (mut room, mut dec, mut secs, mut turn, mut fade) = (Room::new(), None::<Child>, 0f64, 0f32, 0f32);
    let (mut before, mut after, mut res, mut stretch) = (Before::new(), After::new(), Resample::default(), 1f32);
    let (mut moved, mut failed, mut asked, mut played) = (std::time::Instant::now(), String::new(), None::<std::time::Instant>, false);
    // the next song, open already: its file, its stretch
    let mut next = None::<(String, f32, Child)>;
    let (mut still, mut tests, mut ended, mut blind) = (0, 0u32, false, false);
    let mut gen_ = Gen::new(0, 1, false);
    let seed = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_micros() as u32);
    // the endless music, the pulse in it, the weather, and which of it plays
    let (mut band, mut pulse, mut sky, mut made, mut since, mut quiet, mut drums) = (None::<mind::Composer>, mind::Pulse::new(), mind::Weather::new(seed()), 0u32, 0f64, 0f64, [0f32; 2]);
    let mut limit = mind::Limit::new();
    while !sh.stop.load(Relaxed) {
        let skip = sh.skip.swap(0, Relaxed);
        let mut n = sh.song.load(Relaxed) as i32;
        if skip != 0 { *sh.guest.lock().unwrap() = None; n = step(&sh.order.lock().unwrap(), n, skip, songs.len() as i32); sh.song.store(n as u32, Relaxed); secs = 0.0; new_song(&sh); end(dec.take()); }
        let pick = sh.pick.swap(0, Relaxed) as usize;
        if pick == GUEST as usize { secs = 0.0; new_song(&sh); end(dec.take()); }
        if (1..=songs.len()).contains(&pick) { *sh.guest.lock().unwrap() = None; n = pick as i32 - 1; sh.song.store(n as u32, Relaxed); secs = 0.0; new_song(&sh); end(dec.take()); }
        let mut jump = sh.jump.swap(0, Relaxed);
        // held at the end of a song, the key would run through the next ones too: it has to be pressed again
        if sh.press.swap(false, Relaxed) { ended = false; }
        if ended && jump > 0 { jump = 0; }
        if pick != 0 { sh.mind.kind.store(0, Relaxed); }
        if made == 0 {
            // a jump made before the length was known is put right once it is. Never without a jump:
            // some files play longer than they say
            let long = sh.length.load(Relaxed);
            let to = seek(secs, jump, long);
            let late = blind && long > 0;
            if jump != 0 || late && to < secs { blind = long == 0; secs = to; sh.at.store((secs * 1000.0) as u32, Relaxed); end(dec.take()); }
            if late { blind = false; }
        }
        // a test sound takes the place of the music once that has faded out, and gives it back the same way
        let test = sh.test.load(Relaxed);
        if gen_.kind != test && fade == 0.0 { tests += 1; gen_ = Gen::new(test, std::process::id().wrapping_mul(2654435761).wrapping_add(tests * 7919), sh.speaker.load(Relaxed)); sh.heard.store(false, Relaxed); }
        if sh.heard.swap(false, Relaxed) { gen_.heard(); }
        let testing = gen_.kind != 0;
        // the same way between songs and endless music
        let want = sh.mind.kind.load(Relaxed);
        if want != made && fade == 0.0 {
            made = want; since = 0.0; end(dec.take());
            band = (made as usize).checked_sub(1).map(|i| mind::Composer::new(mind::program(i).0, seed()));
            // nothing of the last one goes on in this one
            (pulse, sky, limit, drums) = (mind::Pulse::new(), mind::Weather::new(seed()), mind::Limit::new(), mind::drum_gain(&sh.mind.levels(made)));
        }
        let play = if testing { gen_.kind == test } else { test == 0 && made == want && sh.playing.load(Relaxed) };
        // the song on the screen is open before anyone presses play, once the user has stopped jumping in it
        if jump != 0 { moved = std::time::Instant::now(); }
        if dec.is_none() && !play && !testing && made == 0 && want == 0 && !sh.late.load(Relaxed) && failed != sh.path(&songs) && (secs == 0.0 || moved.elapsed().as_millis() > 300) {
            stretch = sh.set.rates().1; let path = sh.path(&songs);
            dec = decode(&path, secs as f32, stretch); res = Resample::default();
            if dec.is_none() { failed = path; }
        }
        // from the key to the sound, for the log
        if play && !played { asked = Some(std::time::Instant::now()); }
        played = play;
        // paused, and the echo has died away: nothing to compute
        still = if play || fade > 0.0 { 0 } else { still + 1 };
        if still > 150 { std::thread::sleep(Duration::from_millis(40)); continue; }
        let mut x = [[0f32; 2]; B];
        if testing {
            x = gen_.fill(sh.tone.load(Relaxed));
            sh.hz.store(gen_.heard_hz(sh.tone.load(Relaxed)) as u32, Relaxed);
            sh.stage.store(gen_.stage, Relaxed); sh.low.store(gen_.low as u32, Relaxed); sh.high.store(gen_.high as u32, Relaxed);
            if gen_.over() { let _ = sh.test.compare_exchange(gen_.kind, 0, Relaxed, Relaxed); }
        } else if let Some(c) = &mut band && (play || fade > 0.0) {
            c.beat.kit = sh.mind.levels(made).kit; [c.beat.drum, c.beat.hat] = drums;
            x = c.fill(); for v in &mut x { *v = v.map(|e| e * 1.4); }
            sh.loading.store(false, Relaxed);
            since += B as f64 / 48000.0; sh.at.store((since * 1000.0) as u32, Relaxed);
        } else if play || fade > 0.0 {
            let (rate, st) = sh.set.rates();
            // a new stretch needs ffmpeg to start again from here
            if st != stretch { stretch = st; end(dec.take()); }
            // near the end the next one gets ready, so there is no gap
            let long = sh.length.load(Relaxed) as f64;
            if next.is_none() && long > 20.0 && secs > long - 8.0 && secs < long - 1.0 && !sh.late.load(Relaxed) && sh.guest.lock().unwrap().is_none() {
                let p = songs.get(step(&sh.order.lock().unwrap(), n, 1, songs.len() as i32) as usize).to_string();
                if let Some(c) = decode(&p, 0.0, stretch) { next = Some((p, stretch, c)); }
            }
            if dec.is_none() && secs == 0.0 && let Some((p, s, c)) = next.take() { if p == sh.path(&songs) && s == stretch { dec = Some(c); res = Resample::default(); } else { end(Some(c)); } }
            if dec.is_none() { sh.loading.store(true, Relaxed); dec = decode(&sh.path(&songs), secs as f32, stretch); res = Resample::default(); }
            let mut over = dec.is_none();
            if let Some(d) = &mut dec { let o = d.stdout.as_mut().unwrap(); over = !res.fill(&mut x, rate, o); }
            sh.loading.store(false, Relaxed);
            if over { ended = true; end(dec.take()); if secs == 0.0 { std::thread::sleep(Duration::from_millis(200)); } sh.skip.fetch_add(1, Relaxed); }
            secs += B as f64 / 48000.0 * (rate * stretch) as f64;
            sh.at.store((secs * 1000.0) as u32, Relaxed);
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
        if !testing && (play || fade > 0.0) {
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
        if !testing { after.run(&mut y, &sh.set, yaw.is_none()); }
        let left = sh.mind.left.load(Relaxed);
        let to = if !play { 0.0 } else if testing || left == 0 || left >= 60 { 1.0 } else { ((left as f64 - quiet).max(0.0) / 60.0) as f32 } * (1.0 - sh.hush.load(Relaxed).min(1000) as f32 / 1000.0);
        let (mut o, mut top) = (Vec::with_capacity(B * 8), 0f32);
        for (i, v) in y.iter().enumerate() { let k = fade + (to - fade) * i as f32 / B as f32; for e in v { let s = level(*e) * k; top = top.max(s.abs()); o.extend(s.to_le_bytes()); } }
        for (i, v) in y.iter_mut().enumerate() { let k = fade + (to - fade) * i as f32 / B as f32; *v = v.map(|e| level(e) * k); }
        sh.tap.push(&y);
        fade = to;
        sh.level.fetch_max((top * 1000.0) as u32, Relaxed);
        sh.work.fetch_max(t.elapsed().as_micros() as u32, Relaxed);
        if top > 0.001 && let Some(t) = asked.take() { eprintln!("play: first sound made after {} ms", t.elapsed().as_millis()); }
        if pipe.write_all(&o).is_err() { sh.dead.store(true, Relaxed); break; }
    }
    end(dec); end(next.map(|n| n.2)); drop(pipe); end(Some(out));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn jumps_stay_inside_the_song() { assert_eq!([seek(5.0, -10, 100), seek(95.0, 10, 100), seek(95.0, 10, 0), seek(50.0, 10, 100), seek(500.0, 0, 100)], [0.0, 100.0, 105.0, 60.0, 100.0]); }
    #[test]
    fn a_new_song_comes_last_and_only_once() {
        let s = Songs::new(vec!["/m/a.mp3".into(), "/m/b.mp3".into()]); let other = s.clone();
        assert!(s.add("/m/new/A.m4a".into()) && !s.add("/m/b.mp3".into()) && !s.add("/m/new/A.m4a".into()));
        assert_eq!((other.len(), other.get(0), other.get(1), other.get(2)), (3, "/m/a.mp3", "/m/b.mp3", "/m/new/A.m4a"));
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
