//! The fourth look: the cover of the song fills the screen, the song's place stands at the left edge and the volume at the
//! right one. Finds and reads covers, draws a picture for songs without one, and lays letters on a photo so that they can
//! be read on anything.
//!
//! A cover is read by pic.rs or a small ffmpeg in a thread, one at a time, and only while this look is on the screen. In memory are
//! the cover that shows, the one of the next song, and while one fades into the other the picture from before.
use crate::gfx::*;
use crate::ui::{self, View};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Instant;

type Photo = Vec<Rgb>;
const SIZE: usize = (W * H) as usize;

// ---------- finding and reading

/// Pictures beside the songs, the best name first.
const NAMES: [&str; 3] = ["cover", "folder", "front"];
const KINDS: [&str; 3] = ["jpg", "jpeg", "png"];
/// The picture that lies in the folder of the song.
pub fn beside(song: &Path) -> Option<PathBuf> {
    let place = |p: &Path| { let is = |s: Option<&std::ffi::OsStr>, l: &[&str]| s.and_then(|s| l.iter().position(|n| s.eq_ignore_ascii_case(n))); Some((is(p.file_stem(), &NAMES)?, is(p.extension(), &KINDS)?)) };
    std::fs::read_dir(song.parent()?).ok()?.flatten().map(|e| e.path()).filter_map(|p| Some((place(&p)?, p))).filter(|p| p.1.is_file()).min().map(|p| p.1)
}
/// The picture in a song, or a picture that lies there `alone`, as large as the screen. Covers are square and the screen is wide: it is as wide as the
/// screen, and of what is too high one part goes above and two below, as faces and names stand in the upper half.
fn read(f: &Path, alone: bool) -> Option<Photo> {
    match crate::pic::ask(f, alone) { crate::pic::Found::Some(p) => return Some(p), crate::pic::Found::None => return None, crate::pic::Found::Unknown => {} }
    use std::os::unix::process::CommandExt;
    let mut c = Command::new("nice");
    // a file whose name begins with a dash or looks like an address is still a file
    let mut name = std::ffi::OsString::from("file:"); name.push(f); let mut from = Stdio::null();
    // a picture comes through a pipe: in its name a % would count pictures, and its kind is seen by what is in it
    if alone { name = "pipe:0".into(); from = std::fs::File::open(f).ok()?.into(); }
    c.args(["-n", "10", "timeout", "-k", "1", "8", "ffmpeg", "-v", "error", "-nostdin", "-threads", "1", "-filter_threads", "1", "-i"]).arg(name)
        .args(["-map", "0:v:0", "-frames:v", "1", "-vf", "scale=320:170:force_original_aspect_ratio=increase,crop=320:170:(iw-ow)/2:(ih-oh)/3", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"])
        .stdin(from).stderr(Stdio::null());
    // SAFETY: prctl is async-signal-safe. The thread that starts it waits for it, so it ends early only with the app.
    unsafe { c.pre_exec(|| { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM); Ok(()) }); }
    let o = c.output().ok()?; let (p, rest) = o.stdout.as_chunks::<3>(); (p.len() == SIZE && rest.is_empty()).then(|| p.to_vec())
}
/// What belongs to a song: its file, empty if it has none here, and a name that stays the same for the drawn picture.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Song { pub path: String, pub name: String }
/// The picture in the file, else the one beside it, else a drawn one.
pub fn load(s: &Song) -> Photo {
    // a link has no cover here, and nothing is fetched for one
    let f = Some(Path::new(&s.path)).filter(|_| s.path.starts_with('/'));
    f.and_then(|f| read(f, false)).or_else(|| read(&beside(f?)?, true)).unwrap_or_else(|| drawn(&s.name))
}

// ---------- the drawn picture

/// Red, green and blue light in one of three forms, after the looks: rings, waves, or rays. Which one, where and how is up to the name.
pub fn drawn(name: &str) -> Photo {
    let mut s = name.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    let mut r = |a: f32, b: f32| { s ^= s << 13; s ^= s >> 7; s ^= s << 17; a + (b - a) * ((s >> 40) as f32 / (1u64 << 24) as f32) };
    for _ in 0..4 { r(0.0, 1.0); }
    let kind = r(0.0, 3.0) as usize; let (x, y) = (if r(0.0, 1.0) < 0.5 { r(40.0, 120.0) } else { r(200.0, 280.0) }, r(45.0, 115.0));
    let bend: [(f32, f32, f32); 3] = std::array::from_fn(|i| ((2.0 + i as f32 + r(0.0, 2.0)).floor(), r(0.0, std::f32::consts::TAU), r(0.05, 0.13) / (1.0 + i as f32 * 0.6)));
    let (step, part, thick) = (r(15.0, 24.0), r(2.0, 3.6) * if r(0.0, 1.0) < 0.5 { 1.0 } else { -1.0 }, r(0.22, 0.4));
    // how long each ray is
    let rays: [f32; 64] = std::array::from_fn(|_| r(0.0, 1.0).powi(2)); let edge = |d: f32| (d.clamp(-0.5, 0.5) + 0.5).clamp(0.0, 1.0);
    let light = |i: f32, j: f32, k: f32| -> f32 {
        match kind {
            0 => {
                let (dx, dy) = (i - x - k * part, j - y); let a = dy.atan2(dx) + k * 0.03; let q = dx.hypot(dy) / (1.0 + bend.iter().map(|b| b.2 * (b.0 * a + b.1).sin()).sum::<f32>()) - k * 1.2;
                let n = (q / step).floor(); if n < 1.0 { return 0.0; } let m = q - n * step; let w = step * thick * (1.25 - 0.1 * n).max(0.25);
                edge(m).min(edge(w - m))
            }
            1 => {
                // each row a wave, high around the middle x and flat far from it
                let mut v = 0f32;
                for n in 0..9 { let q = 24.0 + n as f32 * 17.0; let u = i / 320.0 * std::f32::consts::TAU; let far = (i - x) / 95.0; let h = (-far * far).exp() * 26.0;
                    let w = bend.iter().enumerate().map(|(m, b)| ((b.0 + 1.5 * m as f32) * u + b.1 * (1.0 + 0.7 * n as f32) + k * 0.16).sin()).sum::<f32>() / 3.0 * h - h * 0.35;
                    v = v.max(edge(1.3 - (j - q - w).abs())); }
                v
            }
            _ => {
                let (dx, dy) = (i - x, j - y); let a = (dy.atan2(dx) / std::f32::consts::TAU + 1.0 + k * 0.0035) * 64.0; let q = dx.hypot(dy); let n = a as usize % 64;
                let long = 34.0 + 230.0 * rays[n]; let across = ((a.fract() - 0.5).abs() * 2.0 - 0.62 * (1.0 - (q - 28.0) / long)) * q * 0.05;
                edge(-across).min(edge(q - 28.0))
            }
        }
    };
    (0..SIZE).map(|n| { let (i, j) = ((n % W as usize) as f32 + 0.5, (n / W as usize) as f32 + 0.5); std::array::from_fn(|k| (light(i, j, k as f32 - 1.0) * 255.0) as u8) }).collect()
}

// ---------- the covers of this song and the next

#[derive(Default)]
struct Covers { on: Option<(Song, Photo)>, next: Option<(Song, Photo)>, job: Option<(Song, Receiver<Photo>)>, /** The song asked for last. */ asked: Song }
impl Covers {
    /// What plays, and what comes after it. Never waits. True: another picture shows.
    fn want(&mut self, s: &Song, then: impl Fn() -> Option<Song>) -> bool {
        if let Some((of, rx)) = &self.job {
            let p = match rx.try_recv() { Ok(p) => Some(p), Err(TryRecvError::Empty) => None, Err(TryRecvError::Disconnected) => Some(drawn(&of.name)) };
            if let Some(p) = p { let (of, _) = self.job.take().unwrap(); if of == *s { self.on = Some((of, p)); return true; } self.next = Some((of, p)); }
        }
        if self.on.as_ref().is_none_or(|o| o.0 != *s) {
            if self.next.as_ref().is_some_and(|n| n.0 == *s) { self.on = self.next.take(); return true; }
            // the old one stays until the new one is there
            if self.job.is_none() { self.start(s.clone()); }
        } else if self.job.is_none() && let Some(n) = then() && n != *s && self.next.as_ref().is_none_or(|o| o.0 != n) { self.start(n); }
        false
    }
    fn start(&mut self, s: Song) {
        // the one it takes the place of goes first
        self.next = None; let (tx, rx) = channel(); let of = s.clone();
        // no thread: the closed channel gives the drawn picture
        let _ = std::thread::Builder::new().name("cover".into()).spawn(move || { let t = Instant::now(); let p = load(&s); eprintln!("cover: {} ms", t.elapsed().as_millis()); let _ = tx.send(p); }); self.job = Some((of, rx));
    }
}

// ---------- letters on a photo

/// Lays what is drawn on black in o over the picture, each letter with a black edge, so white can be read on white. k: how much of it is there.
fn lay(cv: &mut Canvas, o: &Canvas, k: u32) {
    if k == 0 { return; }
    let w = W as usize; let rows: Vec<[bool; W as usize]> = o.px.chunks_exact(w).map(|r| { let mut b = [false; W as usize]; for (x, p) in r.iter().enumerate() { if *p != BLACK { b[x.saturating_sub(1)..(x + 2).min(w)].fill(true); } } b }).collect();
    for y in 0..H as usize {
        let (a, b) = (&rows[y.saturating_sub(1)], &rows[(y + 1).min(H as usize - 1)]);
        for x in 0..w { if rows[y][x] || a[x] || b[x] { let n = y * w + x; cv.px[n] = blend(cv.px[n], o.px[n], k); } }
    }
}
/// From p to q, k of 256.
fn blend(p: Rgb, q: Rgb, k: u32) -> Rgb { std::array::from_fn(|i| ((p[i] as u32 * (256 - k) + q[i] as u32 * k) >> 8) as u8) }
/// The picture gets darker towards the edge where the letters stand.
fn shade(cv: &mut Canvas, k: u32) {
    for (y, r) in cv.px.chunks_exact_mut(W as usize).enumerate() {
        let y = y as f32; let d = (1.0 - y / 34.0).max((y - 104.0) / 40.0).clamp(0.0, 1.0); if d == 0.0 { continue; }
        let m = 256 - (120.0 * d * k as f32 / 256.0) as u32; for p in r { *p = p.map(|v| ((v as u32 * m) >> 8) as u8); }
    }
}

/// How long the letters stand after a key or a new song, and how long they take to go.
const STAND: f32 = 4.5; const GO: f32 = 0.4;
const FADE: f32 = 0.3;
/// Everything that is seen on this look. Two of them are the same picture.
#[derive(PartialEq)]
struct Seen { v: View, bar: i32, letters: u32, run: i32, photo: u32 }
pub struct Face { covers: Covers, photo: u32, /** The picture from before, and since when it goes. */ fade: Option<(Photo, f32)>, /** The letters are there since. */ since: Instant, /** Since when the song loads. */ loads: Option<Instant>, seen: Option<Seen>, /** No letters: a window covers their middle. */ pub bare: bool, /** Another look or page, or the dark, was there since the last picture. */ gone: bool }
impl Default for Face { fn default() -> Face { Face { covers: Covers::default(), photo: 0, fade: None, since: Instant::now(), loads: None, seen: None, bare: false, gone: false } } }
impl Face {
    /// The letters come back.
    pub fn wake(&mut self) { self.since = Instant::now(); }
    /// Another look or picture begins: what is on the screen now goes softly.
    pub fn fade(&mut self, cv: &Canvas) { let mut f = self.fade.take().map_or_else(Vec::new, |f| f.0); f.clear(); f.extend_from_slice(&cv.px); self.fade = Some((f, 0.0)); }
    pub fn cut(&mut self) { self.fade = None; }
    /// Something else is on the screen: the next picture is drawn in any case.
    pub fn lost(&mut self) { self.seen = None; }
    /// This look is not wanted now.
    pub fn away(&mut self) { self.gone = true; }
    /// Looks for the covers. Call it only while this look is wanted. cv: what is on the screen, if that is this look.
    pub fn want(&mut self, s: &Song, then: impl Fn() -> Option<Song>, cv: Option<&Canvas>) {
        if self.covers.asked != *s { self.covers.asked = s.clone(); self.wake(); }
        // back again with another song: rather black for a moment than the cover of the song from before
        if std::mem::take(&mut self.gone) && self.covers.on.as_ref().is_some_and(|o| o.0 != *s) { self.covers.on = None; self.photo += 1; }
        if self.covers.want(s, then) { self.photo += 1; if let Some(cv) = cv { self.fade(cv); } }
    }
    /// Draws the whole look into cv; top is a sheet to draw on. False: nothing is new since last time, and cv still holds it.
    pub fn draw(&mut self, cv: &mut Canvas, top: &mut Canvas, v: &View) -> bool {
        self.loads = if v.loading && !v.dead { self.loads.or_else(|| Some(Instant::now())) } else { None };
        // a song that is there at once shows no sign
        let run = self.loads.map_or(0, |t| { let t = t.elapsed().as_secs_f32(); if t < 0.12 { 0 } else { 1 + (t * 15.0) as i32 % ui::RUNS } });
        let k = if self.bare { 0.0 } else if v.dead || v.hint || v.tip { 1.0 } else { 1.0 - ((self.since.elapsed().as_secs_f32() - STAND) / GO).clamp(0.0, 1.0) };
        let now = Seen { v: ui::still(v, k > 0.0), bar: ui::high(v), letters: (k * 8.0).ceil() as u32 * 32, run, photo: self.photo };
        if self.fade.is_none() && self.seen.as_ref() == Some(&now) { return false; }
        self.paint(cv, top, v, now.letters, run); self.seen = Some(now); true
    }
    /// The same at once, with all the letters or none.
    pub fn paint(&self, cv: &mut Canvas, top: &mut Canvas, v: &View, letters: u32, run: i32) {
        match &self.covers.on { Some(p) => cv.px.copy_from_slice(&p.1), None => cv.px.fill(BLACK) }
        if letters > 0 { shade(cv, letters); ui::cover_text(top, v); lay(cv, top, letters); }
        ui::cover_bars(top, v, run); lay(cv, top, 256);
    }
    /// After any look was drawn: the one from before on top of it, less and less.
    pub fn mix(&mut self, cv: &mut Canvas, dt: f32) {
        let Some((f, t)) = &mut self.fade else { return }; *t += dt.min(0.05); if *t >= FADE { self.fade = None; return; }
        let k = (*t / FADE * 256.0) as u32; for (p, q) in cv.px.iter_mut().zip(f.iter()) { *p = blend(*q, *p, k); }
    }
    pub fn mixes(&self) -> bool { self.fade.is_some() }
    /// Milliseconds until there may be something new. ms: how far into the song it is; calm: paused, and nobody is there.
    pub fn rest(&self, playing: bool, ms: u32, calm: bool) -> i32 {
        let t = self.since.elapsed().as_secs_f32() - STAND;
        if self.fade.is_some() || (0.0..GO + 0.05).contains(&t) { 33 } else if self.loads.is_some() || self.covers.job.is_some() { 66 } else if calm { 1000 } else if playing { (1005 - ms % 1000).min(250) as i32 } else { 250 }
    }
    #[cfg(test)]
    fn holds(&self) -> usize { [&self.covers.on, &self.covers.next].iter().filter(|p| p.is_some()).count() }
    /// For pictures of this look without a player.
    pub fn with(p: Photo) -> Face { let mut f = Face::default(); f.covers.on = Some((Song::default(), p)); f }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dir(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("sin-cover-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
    fn ffmpeg(a: &[&str], out: &Path) { assert!(Command::new("ffmpeg").args(["-v", "error", "-nostdin", "-y"]).args(a).arg(out).status().unwrap().success()); }
    fn colour(p: &Path, c: &str, size: &str) { ffmpeg(&["-f", "lavfi", "-i", &format!("color={c}:s={size}"), "-frames:v", "1"], p); }
    fn song(p: &Path) -> Song { Song { path: p.to_str().unwrap().into(), name: "x".into() } }
    fn near(p: Rgb, q: Rgb) -> bool { (0..3).all(|i| p[i].abs_diff(q[i]) < 12) }
    #[test]
    fn the_best_picture_in_the_folder_is_found() {
        let d = dir("find"); let s = d.join("a song.mp3"); let put = |n: &str| std::fs::write(d.join(n), "x").unwrap();
        for n in ["a song.mp3", "back.jpg", "cover.txt", "mycover.jpg"] { put(n); } std::fs::create_dir(d.join("cover.jpg")).unwrap(); assert_eq!(beside(&s), None);
        for n in ["front.png", "Front.jpg", "folder.png", "FOLDER.JPG", "cover.png", "Cover.jpeg"] { put(n); assert_eq!(beside(&s), Some(d.join(n)), "{n}"); }
        assert_eq!(beside(Path::new("/nowhere/at/all.mp3")), None); let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn the_picture_in_the_song_comes_first_then_the_folder_then_a_drawn_one() {
        let d = dir("read").join("100% %03d"); std::fs::create_dir(&d).unwrap(); let (plain, full, red) = (d.join("-plain: 1%.mp3"), d.join("full.mp3"), d.join("red.png"));
        ffmpeg(&["-f", "lavfi", "-i", "sine=d=0.3", "-f", "mp3"], &plain); colour(&red, "red", "64x64");
        ffmpeg(&["-i", plain.to_str().unwrap(), "-i", red.to_str().unwrap(), "-map", "0", "-map", "1", "-c", "copy", "-disposition:v", "attached_pic"], &full);
        assert!(load(&song(&plain)) == drawn("x")); colour(&d.join("cover.jpg"), "blue", "90x40");
        for (f, c) in [(&plain, [0, 0, 255]), (&full, [255, 0, 0])] { let p = load(&song(f)); assert!(p.len() == SIZE && p.iter().all(|p| near(*p, c)), "{f:?} {:?}", p[0]); }
        // broken pictures, no file at all, and a link
        std::fs::write(d.join("cover.jpg"), "no picture").unwrap(); assert!(load(&song(&plain)) == drawn("x"));
        for p in ["", "https://x/y.m4a", "/nowhere/z.mp3"] { assert!(load(&Song { path: p.into(), name: "x".into() }) == drawn("x")); }
        // a PNG that is called jpg
        std::fs::copy(&red, d.join("cover.jpg")).unwrap(); assert!(near(load(&song(&plain))[0], [255, 0, 0])); let _ = std::fs::remove_dir_all(d.parent().unwrap());
    }
    #[test]
    fn any_shape_fills_the_screen() {
        let d = dir("shape");
        for s in ["1x1", "500x500", "300x900", "1600x200", "333x177", "320x170"] { let f = d.join("p.png"); colour(&f, "lime", s); assert!([true, false].iter().all(|a| read(&f, *a).is_some_and(|p| p.iter().all(|p| near(*p, [0, 255, 0])))), "{s}"); }
        // of a square 50 rows go above and 100 below
        ffmpeg(&["-f", "lavfi", "-i", "color=black:s=320x320", "-frames:v", "1", "-vf", "drawbox=0:50:320:170:white:fill"], &d.join("q.png")); let p = read(&d.join("q.png"), true).unwrap(); assert!(near(p[0], [255; 3]) && near(p[SIZE - 1], [255; 3]));
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn drawn_pictures_differ_and_are_not_empty() {
        let all: Vec<_> = (0..24).map(|i| drawn(&format!("song {i}"))).collect(); assert!(all[3] == drawn("song 3"));
        for (i, p) in all.iter().enumerate() { let n = p.iter().filter(|p| **p != BLACK).count(); assert!((2000..SIZE * 4 / 5).contains(&n), "{i}: {n}"); for q in &all[..i] { assert!(p != q, "{i}"); } }
    }
    #[test]
    fn one_cover_is_read_at_a_time_and_two_are_kept() {
        let s = |n: i32| Song { path: String::new(), name: n.to_string() }; let mut f = Face::default(); let cv = Canvas::new();
        let until = |f: &mut Face, n: i32, next: i32| { let from = Instant::now(); while f.covers.on.as_ref().is_none_or(|o| o.0 != s(n)) || f.covers.next.as_ref().is_none_or(|o| o.0 != s(next)) { f.want(&s(n), || Some(s(next)), Some(&cv)); assert!(f.holds() <= 2 && from.elapsed().as_secs() < 20); std::thread::sleep(std::time::Duration::from_millis(2)); } };
        until(&mut f, 1, 2); assert_eq!(f.photo, 1); f.cut();
        // the next one is there at once, and the old one goes softly
        f.want(&s(2), || None, Some(&cv)); assert!(f.photo == 2 && f.covers.on.as_ref().unwrap().1 == drawn("2") && f.mixes() && f.covers.job.is_none());
        // many songs quickly in a row: only the last one is shown
        for n in 3..9 { f.want(&s(n), || None, None); } until(&mut f, 9, 10); assert!(f.covers.on.as_ref().unwrap().1 == drawn("9"));
        // from another look with another song: never the cover from before; with the same song it is still there
        f.away(); f.want(&s(9), || None, None); assert!(f.covers.on.as_ref().unwrap().0 == s(9)); f.want(&s(20), || None, None); assert!(f.covers.on.is_some()); f.away(); f.want(&s(20), || None, None); assert!(f.covers.on.as_ref().is_none_or(|o| o.0 == s(20)));
        until(&mut f, 9, 10);
        // the same song again and again needs nothing new
        f.want(&s(9), || Some(s(9)), None); assert!(f.covers.job.is_none());
    }
    #[test]
    fn white_letters_can_be_read_on_white() {
        let (mut c, mut o) = (Canvas::new(), Canvas::new()); c.px.fill(TEXT); o.rect(10, 10, 2, 2, TEXT); lay(&mut c, &o, 256);
        assert_eq!(c.px.iter().filter(|p| **p == BLACK).count(), 12); lay(&mut c, &o, 0); let n = (10 * W + 10) as usize; assert!(c.px[n] == TEXT && c.px[n - 1] == BLACK && c.px[n - 2] == TEXT);
    }
}
