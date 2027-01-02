//! Sin Zero: a music player with 3D sound for headphones.
#![allow(dead_code)]
mod buds; mod cover; mod dj; mod dsp; mod ear; mod find; mod fx; mod gfx; mod intro; mod keylog; mod keys; mod link; mod last; mod lists; mod locks; mod mind; mod mixer; mod moves; mod nav; mod phones; mod pic; mod player; mod radio; mod rank; mod screen; mod start; mod wire;
mod station; mod status; mod tone; mod ui;
mod tube;
#[path = "../spectrum/src/spectrum.rs"] mod spectrum;
#[path = "../spectrum/src/looks.rs"] mod looks;
use gfx::*; use player::*; use screen::*;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

/// Frames written that are not heard yet: the pipe and what pacat and the sound server hold.
pub const AHEAD: usize = 5500;
static STOP: AtomicBool = AtomicBool::new(false);
extern "C" fn on_signal(_: i32) { STOP.store(true, Relaxed); }
fn pactl(a: &[&str]) -> Option<String> {
    let o = Command::new("timeout").args(["2", "pactl"]).args(a).env("LC_ALL", "C").stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}
fn volume() -> Option<u32> { pactl(&["get-sink-volume", "@DEFAULT_SINK@"])?.split_whitespace().find(|w| w.ends_with('%'))?.trim_end_matches('%').parse().ok() }
fn muted() -> bool { pactl(&["get-sink-mute", "@DEFAULT_SINK@"]).is_some_and(|t| t.contains("yes")) }
fn set_mute(on: bool) { pactl(&["set-sink-mute", "@DEFAULT_SINK@", if on { "1" } else { "0" }]); }
fn set_volume(v: u32) { pactl(&["set-sink-volume", "@DEFAULT_SINK@", &format!("{v}%")]); }
/// Is the default output the built-in speaker? Anything else counts as something in the ears.
fn speaker() -> bool { !plugged() && pactl(&["get-default-sink"]).zip(pactl(&["list", "sinks"])).is_some_and(|(d, all)| on_speaker(d.trim(), &all)) }
/// Headphones in the jack. The sound server of the CardputerZero only knows a speaker, but the kernel has a switch for it.
fn plugged() -> bool {
    static JACK: std::sync::OnceLock<Option<i32>> = std::sync::OnceLock::new();
    let jack = JACK.get_or_init(|| {
        let all = std::fs::read_dir("/sys/class/input").ok()?.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("event"));
        let d = all.into_iter().find(|e| std::fs::read_to_string(e.path().join("device/name")).is_ok_and(|n| is_jack(&n)))?;
        open(&[format!("/dev/input/{}", d.file_name().to_string_lossy())], libc::O_RDONLY | libc::O_NONBLOCK)
    });
    let mut b = [0u8; 8];
    // SAFETY: EVIOCGSW writes at most the 8 bytes it is given.
    jack.is_some_and(|f| unsafe { libc::ioctl(f, 0x8008_451bu32 as _, b.as_mut_ptr()) } >= 0 && b[0] & 4 != 0)
}
fn is_jack(name: &str) -> bool { name.contains("Headphone") }
fn on_speaker(name: &str, all: &str) -> bool { all.split("Sink #").find(|s| s.lines().any(|l| l.trim() == format!("Name: {name}"))).and_then(|s| s.lines().find_map(|l| l.trim().strip_prefix("Active Port: "))).is_some_and(|p| p.to_lowercase().contains("speaker")) }
fn find(dir: &std::path::Path, out: &mut Vec<String>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        // hidden ones are no songs: a Mac leaves one of a few bytes beside each file it copies, ._Name.mp3
        let p = e.path(); if e.file_name().as_encoded_bytes().starts_with(b".") { continue; }
        if e.file_type().is_ok_and(|t| t.is_dir()) { locks::open(&p, true); find(&p, out); }
        // a locked one stays in the list, and says so when it is picked
        else if is_kind(&p) && (!locks::open(&p, false) || is_music(&p)) { out.push(p.to_string_lossy().into_owned()); }
    }
}
/// The files that ffmpeg on the device can play. An mp4 only without a picture: with one it is a film.
const KINDS: [&str; 22] = ["mp3", "m4a", "opus", "flac", "ogg", "wav", "webm", "aac", "aiff", "aif", "wma", "ape", "wv", "tta", "mpc", "dsf", "dff", "oga", "m4b", "mka", "ac3", "mp4"];
fn is_kind(p: &std::path::Path) -> bool { p.extension().is_some_and(|x| KINDS.iter().any(|k| x.eq_ignore_ascii_case(k))) }
fn is_music(p: &std::path::Path) -> bool { p.extension().and_then(|x| KINDS.iter().find(|k| x.eq_ignore_ascii_case(k))).is_some_and(|k| *k != "mp4" || only_sound(p) == Some(true)) }
/// Goes through the boxes of an mp4 and looks at what its tracks are. Only the table of contents is read, not the sound.
fn only_sound(p: &std::path::Path) -> Option<bool> {
    use std::io::{Read, Seek, SeekFrom}; let mut f = std::fs::File::open(p).ok()?; let mut at = 0u64;
    for _ in 0..1000 {
        let mut h = [0u8; 16]; f.seek(SeekFrom::Start(at)).ok()?; f.read_exact(&mut h).ok()?;
        let n = match u32::from_be_bytes(h[..4].try_into().unwrap()) { 1 => u64::from_be_bytes(h[8..].try_into().unwrap()), 0 => u64::MAX, n => n as u64 };
        if &h[4..8] == b"moov" {
            let mut b = vec![]; f.seek(SeekFrom::Start(at)).ok()?; f.take(n.min(16 << 20)).read_to_end(&mut b).ok()?;
            // hdlr, version and flags, 4 bytes, then the kind of track
            let has = |k: &[u8]| b.windows(16).any(|w| &w[..4] == b"hdlr" && &w[12..] == k); return Some(has(b"soun") && !has(b"vide"));
        }
        if n < 8 { return None; } at = at.checked_add(n)?;
    }
    None
}
/// Everything known about the music when the player opens.
struct Library { songs: player::Songs, /** The folder each one is in. */ folders: Vec<String>, dates: Vec<Option<std::time::SystemTime>>, known: Known }
type Known = Arc<std::sync::Mutex<std::collections::HashMap<String, rank::Info>>>;
/// The name of the folder a song is in.
fn folder(s: &str) -> String { std::path::Path::new(s).parent().and_then(|p| p.file_name()).map_or(String::new(), |f| f.to_string_lossy().into_owned()) }
/// Reads it, and tells how far it is: 0 to 1000.
fn library(home: &std::path::Path, keep: &std::path::Path, done: &AtomicU32) -> Library {
    let mut songs = vec![];
    locks::open(&home.join("Music"), true); find(&home.join("Music"), &mut songs);
    songs.sort_by_cached_key(|s| s.to_lowercase());
    done.store(250, Relaxed);
    let known = std::fs::read_to_string(keep.join("songs.tsv")).map_or_else(|_| Default::default(), |t| rank::load(&t));
    done.store(400, Relaxed);
    let n = songs.len().max(1);
    let dates = songs.iter().enumerate().map(|(i, s)| { done.store(400 + (600 * i / n) as u32, Relaxed); std::fs::metadata(s).and_then(|m| m.modified()).ok() }).collect();
    let folders = songs.iter().map(|s| folder(s)).collect();
    done.store(1000, Relaxed);
    Library { songs: player::Songs::new(songs), folders, dates, known: Arc::new(std::sync::Mutex::new(known)) }
}
/// The app was called zero-3d: its settings, ranking and choices move along, once.
fn moved(old: &std::path::Path, new: &std::path::Path) { if old.is_dir() && !new.exists() { let _ = std::fs::rename(old, new); } }
fn title(p: &str) -> &str { std::path::Path::new(p).file_stem().and_then(|s| s.to_str()).unwrap_or("?") }
fn shot(cv: &Canvas, p: String) { let mut o = format!("P6 {W} {H} 255\n").into_bytes(); o.extend(cv.px.iter().flatten()); let _ = std::fs::write(p, o); }

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|a| a == "--cover") { std::process::exit(pic::run(&args[2..])); }
    let sh = Arc::new(Shared::default());
    sh.size.store(2, Relaxed);
    if args.len() == 6 && args[1] == "--render" {
        // --render IN OUT MODE SIZE: raw 48 kHz stereo s16 through a mode, for checks
        let (mut r, m, mut o) = (dsp::Room::new(), args[4].parse::<usize>().unwrap(), vec![]);
        let d = std::fs::read(&args[2]).unwrap();
        for (n, b) in d.chunks_exact(dsp::B * 4).enumerate() {
            let x = std::array::from_fn(|i| std::array::from_fn(|e| i16::from_le_bytes([b[i * 4 + e * 2], b[i * 4 + e * 2 + 1]]) as f32 / 32768.0));
            let y = r.run(&x, match MODES[m] { Mode::Off => None, Mode::Spin => Some((n as f32 * dsp::B as f32 / 48000.0 * 6.0) as usize), _ => Some(0) }.map(|y| y % 72 + 72 * args[5].parse::<usize>().unwrap()));
            for v in y { for e in v { o.extend(((dsp::level(e) * 32767.0) as i16).to_le_bytes()); } }
        }
        std::fs::write(&args[3], o).unwrap();
        return;
    }
    if args.len() == 4 && args[1] == "--scan" {
        // --scan MUSIC_FOLDER OUT: checks every song on a faster computer, as the app does by itself
        let (mut l, next, out) = (vec![], std::sync::atomic::AtomicUsize::new(0), std::sync::Mutex::new(vec![]));
        find(std::path::Path::new(&args[2]), &mut l);
        std::thread::scope(|s| { for _ in 0..8 { s.spawn(|| while let Some(p) = l.get(next.fetch_add(1, Relaxed)) { let r = p[args[2].trim_end_matches('/').len() + 1..].to_string(); match rank::check(p) { Some(i) => out.lock().unwrap().push(i.save(&r)), None => println!("no sound: {r}") } }); } });
        let mut o = out.into_inner().unwrap(); o.sort();
        println!("{} of {} songs", o.len(), l.len());
        std::fs::write(&args[3], o.concat()).unwrap();
        return;
    }
    if args.len() >= 3 && args[1] == "--shots" { shots(&args[2], &args[3..]); return; }
    let home = std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let keep = home.join(".local/share/sin-zero");
    moved(&home.join(".local/share/zero-3d"), &keep); moved(&home.join(".cache/zero-3d"), &home.join(".cache/sin-zero"));
    if args.len() == 3 && args[1] == "--search" {
        // --search WORDS: how long the list of songs takes to open for the search, and each letter
        let l = library(&home, &keep, &AtomicU32::new(0)); let root = home.join("Music/").to_string_lossy().into_owned(); let t = std::time::Instant::now();
        let all = (0..l.songs.len()).map(|i| { let p = l.songs.get(i); let r = p.strip_prefix(root.as_str()).unwrap_or(""); let k = l.known.lock().unwrap(); let k = k.get(r); find::Entry::new(k.filter(|k| !k.title.is_empty()).map_or(title(p), |k| &k.title), k.map_or("", |k| &k.artist), r.rsplit_once('/').map_or("", |p| p.0)) }).collect();
        let mut f = find::Find::default(); f.fill(all, 0); println!("{} songs, opens in {:.1} ms", l.songs.len(), t.elapsed().as_secs_f32() * 1000.0);
        for c in args[2].chars() { let t = std::time::Instant::now(); f.key(Some(c), 0); println!("{c}: {:.2} ms, {} found", t.elapsed().as_secs_f32() * 1000.0, f.hits.len()); }
        return;
    }
    let _ = std::fs::create_dir_all(&keep);
    let die = |m: &str| -> ! { eprintln!("sin-zero: {m}"); std::process::exit(1) };
    if args.len() < 3 { link::LINK.door(&home.to_string_lossy()); app(sh, &home, &keep, args.get(1).is_some_and(|a| a == "--endless")); return; }
    let Library { songs, .. } = library(&home, &keep, &AtomicU32::new(0));
    if songs.len() == 0 { die("no music in ~/Music"); }
    if args.len() == 5 && args[1] == "--steady" {
        // --steady SECONDS MODE SINK: one mode, one song, to measure what playing costs
        let (s, k, l) = (sh.clone(), args[4].clone(), songs.clone());
        sh.mode.store(args[3].parse().unwrap_or(0), Relaxed); sh.playing.store(true, Relaxed);
        let t = std::thread::Builder::new().name("sound".into()).spawn(move || player::run(s, l, Some(k))).unwrap();
        std::thread::sleep(std::time::Duration::from_secs(args[2].parse().unwrap_or(10)));
        sh.stop.store(true, Relaxed); let _ = t.join();
        return;
    }
    if args.len() == 5 && args[1] == "--compose" {
        // --compose PROGRAM SECONDS OUT: music and drums as raw 48 kHz stereo f32, for listening on a computer
        let i: usize = args[2].parse().unwrap(); let mut c = mind::Composer::new(mind::PROGRAMS[i].0, std::process::id()); let mut o = vec![];
        for _ in 0..args[3].parse::<usize>().unwrap() * 48000 / dsp::B { let m = c.fill(); for (m, h) in m.iter().zip(&c.hits) { for e in 0..2 { o.extend(dsp::level(m[e] * 1.4 + h[e] * 0.68).to_le_bytes()); } } }
        std::fs::write(&args[4], o).unwrap();
        return;
    }
    if args.len() == 4 && args[1] == "--mind" {
        // --mind SECONDS SINK: each program, then with every sound on, to a named sink
        let (s, k, l) = (sh.clone(), args[3].clone(), songs.clone());
        sh.mind.load(""); sh.mode.store(1, Relaxed); sh.playing.store(true, Relaxed);
        let t = std::thread::spawn(move || player::run(s, l, Some(k)));
        // a song, and the own mix with every slider up
        for all in [false, true] {
            if all { for r in mind::PROGRAMS.len()..mind::ROWS - 1 { for _ in 0..5 { sh.mind.step(r, 1); } } sh.mind.start(mind::OWN); }
            std::thread::sleep(std::time::Duration::from_millis(900)); sh.work.store(0, Relaxed); std::thread::sleep(std::time::Duration::from_secs(args[2].parse().unwrap_or(8)));
            println!("{}: longest block {} us of 10667, level {}", if all { "own mix" } else { "song" }, sh.work.swap(0, Relaxed), sh.level.swap(0, Relaxed));
        }
        for i in [1, 2, 3, 4, 5, 2] {
            if i == 5 { sh.mind.load(&["60 5 5 5 5 5 5 5 5 6 4 0"; 6].join(";")); }
            sh.mind.start(i as usize - 1); std::thread::sleep(std::time::Duration::from_millis(400)); sh.work.store(0, Relaxed);
            std::thread::sleep(std::time::Duration::from_secs(args[2].parse().unwrap_or(8)));
            println!("{} sounds {}: longest block {} us of 10667, level {}", mind::PROGRAMS[i as usize - 1].1, sh.mind.levels(i).sounds[0], sh.work.swap(0, Relaxed), sh.level.swap(0, Relaxed));
        }
        sh.stop.store(true, Relaxed); let _ = t.join();
        return;
    }
    if args.len() == 4 && args[1] == "--tests" {
        // --tests SECONDS SINK: each test sound in turn, to a named sink
        let (s, k, l) = (sh.clone(), args[3].clone(), songs.clone());
        sh.tone.store(1000, Relaxed); sh.speaker.store(std::env::var_os("SPEAKER").is_some(), Relaxed);
        let t = std::thread::spawn(move || player::run(s, l, Some(k)));
        for i in 1..=tone::TESTS.len() as u32 { sh.test.store(i, Relaxed); std::thread::sleep(std::time::Duration::from_millis(args[2].parse::<u64>().unwrap_or(3) * 1000)); println!("{} {} Hz, longest block {} us, level {}", tone::TESTS[i as usize - 1].name, sh.hz.load(Relaxed), sh.work.swap(0, Relaxed), sh.level.swap(0, Relaxed)); }
        sh.stop.store(true, Relaxed); let _ = t.join();
        return;
    }
    if args.len() == 4 && args[1] == "--tube" {
        // --tube WORDS SINK: searches and plays the first song to a named sink
        let (s, k, l) = (sh.clone(), args[3].clone(), songs.clone());
        let w = std::thread::spawn(move || player::run(s, l, Some(k)));
        let (mut t, from, mut step) = (tube::Tube::default(), std::time::Instant::now(), 0);
        t.words = args[2].clone(); t.open(); t.enter();
        while from.elapsed().as_secs() < 100 && step < 4 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            let g = t.poll();
            if step == 2 && sh.lost.swap(false, Relaxed) { println!("refused"); t.lost(); step = 1; }
            let say = |m: String| println!("{:.1} s: {m}", from.elapsed().as_secs_f32());
            if step == 0 && !t.busy { say(format!("{} songs, first {:?}, note '{}'", t.hits.len(), t.hits.first(), t.note)); if t.hits.is_empty() { break; } t.enter(); step = 1; }
            else if let Some(g) = g { say(format!("{g:?}")); *sh.guest.lock().unwrap() = Some(g); sh.pick.store(GUEST, Relaxed); sh.playing.store(true, Relaxed); step = 2; }
            else if step == 1 && !t.busy { say(t.note.clone()); break; }
            else if step == 2 && sh.at.load(Relaxed) > 3000 { say(format!("plays, level {}, {} s long", sh.level.load(Relaxed), sh.length.load(Relaxed))); 
                step = 3; }
            else if step == 3 && !t.busy { say(t.note.clone()); step = 4; }
        }
        sh.stop.store(true, Relaxed); let _ = w.join();
        return;
    }
    if args.len() == 5 && args[1] == "--radio" {
        // --radio WORDS|ADDRESS SECONDS SINK: searches stations and plays the first one to a named sink; pauses in the middle
        let (s, k, l) = (sh.clone(), args[4].clone(), songs.clone()); let from = std::time::Instant::now(); let nap = |ms| std::thread::sleep(std::time::Duration::from_millis(ms)); let say = |m: String| println!("{:.1} s: {m}", from.elapsed().as_secs_f32());
        let w = std::thread::spawn(move || player::run(s, l, Some(k))); let mut r = station::Radio::default(); let mut g = Some((format!("radio:{}", args[2]), "?".to_string(), String::new()));
        if !args[2].contains("://") {
            r.tick(true, None); while r.busy() { r.tick(true, None); nap(50); } say(format!("{} popular, '{}'", r.rows.len(), r.note()));
            r.words = args[2].clone(); r.key(28); while r.busy() { r.tick(true, None); nap(50); } say(format!("{} found, '{}'", r.rows.len(), r.note())); for s in r.rows.iter().take(6) { println!("  {s:?}"); } g = r.row(28).map(|s| s.guest());
        }
        let Some(g) = g else { return }; say(format!("{g:?}")); *sh.guest.lock().unwrap() = Some(g); sh.pick.store(GUEST, Relaxed); sh.playing.store(true, Relaxed); let mut had = String::new(); let secs = args[3].parse::<u64>().unwrap_or(10); let mut dressed = view(&sh, &songs, &vec![String::new(); songs.len()], |_| Default::default(), 0, false, false, false, looks::Look::Ring);
        for n in 0..secs * 10 {
            if n == secs * 5 { sh.playing.store(false, Relaxed); } if n == secs * 5 + 20 { sh.playing.store(true, Relaxed); } nap(100); r.tick(false, on_air(&sh).then(|| sh.at.load(Relaxed)));
            (dressed.artist, dressed.playing) = (String::new(), sh.playing.load(Relaxed)); r.dress(&mut dressed, &sh.air); let now = format!("playing {} loading {} '{}'", dressed.playing, sh.loading.load(Relaxed), dressed.artist); if now != had { say(format!("{now} at {} ms, level {}", sh.at.load(Relaxed), sh.level.swap(0, Relaxed))); had = now; }
        }
        say(format!("end at {} ms, level {}", sh.at.load(Relaxed), sh.level.load(Relaxed))); sh.stop.store(true, Relaxed); let _ = w.join();
        return;
    }
    if args.len() == 4 && args[1] == "--film" { film(args[2] == "all", &args[3]); return; }
    if args.len() == 4 && args[1] == "--first" {
        // --first late|open SINK: from play to the first sound, the song opened then or before
        let (s, k, l) = (sh.clone(), args[3].clone(), songs.clone());
        sh.late.store(args[2] == "late", Relaxed);
        let t = std::thread::spawn(move || player::run(s, l, Some(k)));
        let nap = |ms| std::thread::sleep(std::time::Duration::from_millis(ms));
        nap(2500); sh.playing.store(true, Relaxed); nap(1500);
        // the change to the next song
        let long = sh.length.load(Relaxed) as i32; let was = sh.song.load(Relaxed);
        sh.press.store(true, Relaxed); sh.jump.store(long - 5 - sh.at.load(Relaxed) as i32 / 1000, Relaxed); sh.work.store(0, Relaxed);
        let (mut at, mut stuck, mut longest) = (0, std::time::Instant::now(), 0);
        for _ in 0..1000 { nap(8); let a = sh.at.load(Relaxed); if a != at { if sh.song.load(Relaxed) != was { longest = longest.max(stuck.elapsed().as_millis()); } (at, stuck) = (a, std::time::Instant::now()); } }
        println!("{}: next song {} after {}, the longest stop around the change {longest} ms (115 ms are in the buffer)", args[2], sh.song.load(Relaxed), was);
        sh.stop.store(true, Relaxed); let _ = t.join();
        return;
    }
    if args.len() == 3 && args[1] == "--press" {
        // --press SINK: next song and jumps, one at a time and quickly in a row; the player says how long each took
        let (s, k, l) = (sh.clone(), args[2].clone(), songs.clone());
        let t = std::thread::spawn(move || player::run(s, l, Some(k)));
        let nap = |ms| std::thread::sleep(std::time::Duration::from_millis(ms));
        nap(2500); sh.playing.store(true, Relaxed); nap(3000);
        eprintln!("next, one at a time"); for _ in 0..5 { sh.skip.fetch_add(1, Relaxed); nap(3500); }
        eprintln!("next, 5 times quickly, twice"); for _ in 0..2 { for _ in 0..5 { sh.skip.fetch_add(1, Relaxed); nap(150); } nap(3500); }
        eprintln!("10 seconds on, one at a time"); for _ in 0..3 { sh.jump.fetch_add(10, Relaxed); nap(3500); }
        eprintln!("longest block {} us of 10667", sh.work.load(Relaxed));
        sh.stop.store(true, Relaxed); let _ = t.join();
        return;
    }
    if args.len() == 3 && args[1] == "--seek" {
        // --seek SINK: jumps past both ends, paused and playing, with the key held as a keyboard repeats it
        let (s, k, l) = (sh.clone(), args[2].clone(), songs.clone());
        let t = std::thread::spawn(move || player::run(s, l, Some(k)));
        let nap = |ms| std::thread::sleep(std::time::Duration::from_millis(ms));
        let hold = |by: i32, n: u32| { sh.press.store(true, Relaxed); for _ in 0..n { sh.jump.fetch_add(by, Relaxed); nap(35); } nap(700); };
        let say = |m: &str| println!("{m}: song {} at {:.1} of {} s", sh.song.load(Relaxed), sh.at.load(Relaxed) as f32 / 1000.0, sh.length.load(Relaxed));
        hold(10, 60); say("paused, held forward before the length is known"); hold(-10, 60); say("paused, held back"); hold(10, 3); say("paused, 3 times forward"); hold(10, 60); say("paused, held forward");
        sh.playing.store(true, Relaxed); nap(1500); say("play from the end"); hold(10, 80); nap(1000); say("playing, held forward: one song further"); hold(10, 2); say("pressed again"); sh.skip.store(-1, Relaxed); nap(1500); say("back");
        sh.stop.store(true, Relaxed); let _ = t.join();
        return;
    }
    if args.len() == 4 && args[1] == "--probe" {
        // --probe SECONDS SINK: every mode in turn, to a named sink
        let (s, k, l) = (sh.clone(), args[3].clone(), songs.clone());
        sh.playing.store(true, Relaxed);
        let t = std::thread::spawn(move || player::run(s, l, Some(k)));
        for i in 0..args[2].parse::<u32>().unwrap_or(8) { sh.mode.store(i / 2 % 3, Relaxed); if i == 6 { sh.pick.store(4, Relaxed); } if i == 4 { for (k, v) in [(fx::Id::Speed, 80), (fx::Id::Preset, 2), (fx::Id::Warm, 50), (fx::Id::Shine, 50), (fx::Id::Night, 50), (fx::Id::Bass, 6)] { sh.set.put(k as usize, v); } } std::thread::sleep(std::time::Duration::from_secs(1)); println!("song {} of {} s, {:?} at {} ms, longest block {} us, level {}, head {}, dead {}", sh.song.load(Relaxed), sh.length.load(Relaxed), MODES[(i / 2 % 3) as usize], sh.at.load(Relaxed), sh.work.swap(0, Relaxed), sh.level.swap(0, Relaxed), sh.yaw.load(Relaxed), sh.dead.load(Relaxed)); }
        sh.stop.store(true, Relaxed); let _ = t.join();
        return;
    }
    die("what is that?");
}

use nav::{Do, Page};
use mixer::{Ask, Mixer};
use std::time::Instant;

fn app(sh: Arc<Shared>, home: &std::path::Path, keep: &std::path::Path, endless: bool) {
    let die = |m: &str| -> ! { eprintln!("sin-zero: {m}"); std::process::exit(1) };
    let born = std::time::Instant::now();
    let lap = |what: &str| eprintln!("start: {what} at {} ms", born.elapsed().as_millis());
    // SAFETY: the handler only sets a flag.
    unsafe { for s in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] { libc::signal(s, on_signal as *const () as usize); } }
    link::LINK.start();
    let mut sc = match Screen::open() { Ok(s) => s, Err(e) => die(&e) };
    let board_of = || open(&env_paths(&["LV_LINUX_KEYBOARD_DEVICE"], &["/dev/input/cardputer-zero-internal", "/dev/input/by-path/platform-3f804000.i2c-event"]), libc::O_RDONLY | libc::O_NONBLOCK);
    let Some(mut kb) = board_of() else { die("no keyboard") };
    // the look and the colours come before the songs: the loading picture needs them
    if let Ok(t) = std::fs::read_to_string(keep.join("settings")) { sh.set.load(&t); }
    let was = std::fs::read_to_string(keep.join("look")).unwrap_or_default();
    let mut was = was.split_whitespace();
    let look = look_named(was.next());
    if let Some(m) = was.next().and_then(|v| v.parse::<u32>().ok()) { sh.mode.store(m % 3, Relaxed); }
    if let Some(s) = was.next().and_then(|v| v.parse::<u32>().ok()) { sh.size.store(s % 3, Relaxed); }
    let mut last = |n: usize| was.next().and_then(|v| v.parse::<usize>().ok()).filter(|v| *v < n).unwrap_or(0);
    let (tab, test) = (last(ui::TABS.len()), last(tone::TESTS.len()));
    sh.repeat.store(last(3) as u32, Relaxed); sh.shuffle.store(last(2) == 1, Relaxed);
    if sh.shuffle.load(Relaxed) { sh.repeat.store(0, Relaxed); }
    let mut whole = fx::Presets::new(&sh.set, sh.mode.load(Relaxed), sh.size.load(Relaxed), &std::fs::read_to_string(keep.join("preset")).unwrap_or_default());
    // what N and Y just did, in the place of the title for a moment
    let mut told_of: Option<(String, String, Instant)> = None;
    let mut light = Light::find();
    let bright = light.percent();
    sh.set.put(fx::Id::Bright as usize, bright.unwrap_or(75));
    let mut vol = 35u32;
    let (mut cv, mut top, mut spec, mut forms) = (Canvas::new(), Canvas::new(), spectrum::Spectrum::new(), looks::Looks::new());
    let mut status = status::Status::new();
    lap("screen open");

    // ---- the start animation runs while the songs are read, and goes on in the main loop
    let done = Arc::new(AtomicU32::new(0));
    let reader = { let (h, k, d) = (home.to_path_buf(), keep.to_path_buf(), done.clone()); std::thread::spawn(move || { let v = std::thread::spawn(move || { let b = (volume(), muted()); set_volume(vol); b }); (library(&h, &k, &d), v.join().unwrap_or_default()) }) };
    let look_of = |l: looks::Look| match l { looks::Look::Ring => start::Look::Ring, looks::Look::Disc => start::Look::Disc, looks::Look::Lines => start::Look::Lines,
        // the start and the way out know no cover: it comes softly out of the ring
        looks::Look::Cover => start::Look::Ring };
    let mut open = (!endless).then(start::Start::new);
    // when the clock of the start began
    let mut zero = born;
    // when each picture was shown, to see whether it runs smoothly
    let mut film = vec![];
    // keys pressed while the songs are read: they end the animation, and do their work as soon as there are songs
    let (mut board, mut early) = (keys::Board::default(), vec![]);
    // the very first time the intro comes before it, and goes on as the start. The songs are read behind it
    let accent = || ACCENTS[sh.set.get(fx::Id::Accent) as usize % ACCENTS.len()].1;
    let seen_intro = keep.join("intro"); let (mut played, mut silent, mixer) = (false, false, Mixer::new());
    if !endless && !seen_intro.exists() {
        mixer.ask(Ask::Read);
        let (s, z) = show_intro(&mut sc, kb, &mut board, &mut cv, accent(), &sh, &mixer, &mut vol, &mut silent); (open, zero, played) = (Some(s), z, true);
        if !STOP.load(Relaxed) { let _ = std::fs::write(&seen_intro, ""); } lap("intro over");
    }
    // the songs were read behind the intro: no number, straight to the player
    let at_once = played && reader.is_finished();
    while !reader.is_finished() && !STOP.load(Relaxed) {
        let (t, mut wait) = (zero.elapsed().as_secs_f32(), 0.02);
        let load = start::Load { ready_at: None, progress: Some(done.load(Relaxed) as f32 / 1000.0), look: look_of(look) };
        if let Some(s) = &mut open { s.draw(t, &load, &mut cv.px); sc.show(&cv); film.push(t); wait = (s.pace(t, &load) - (zero.elapsed().as_secs_f32() - t)).max(0.001); }
        let Some(k) = keys(kb, &mut board, (wait * 1000.0) as i32, [-1; 3]) else { break };
        if k.iter().any(|k| k.1 == 1) && let Some(s) = &mut open { s.key(t, &load); }
        early.extend(k.into_iter().filter(|k| k.1 != 2));
    }
    let mut ready_at = if at_once { 0.0 } else { zero.elapsed().as_secs_f32() };
    let Ok((Library { songs, folders, dates, known }, (before, was_mute))) = reader.join() else { die("can't read the music") };
    lap("songs read");
    let root = home.join("Music/").to_string_lossy().into_owned();
    // songs that belong to somebody else: a script for the user, and a page that tells of it once the player stands there
    let shut = (locks::SONGS.load(Relaxed), locks::FOLDERS.load(Relaxed)); let mut tell = shut != (0, 0); let mut script = tell && locks::write(home); if !tell { locks::tidy(home); }
    if songs.len() == 0 {
        let ink = ui::Ink { accent: accent(), part: 0.0, way: 0 }; if tell { ui::locked(&mut cv, ink, shut, script); } else { ui::empty(&mut cv, ink); } sc.show(&cv);
        while !STOP.load(Relaxed) { if keys(kb, &mut board, 1000, [-1; 3]).is_none_or(|k| k.iter().any(|k| *k == (1, 1))) { break; } }
        if let Some(v) = before { set_volume(v); }
        return;
    }

    let mut folders = folders; let dates = std::cell::RefCell::new(dates);
    let key = |i: usize| songs.get(i).strip_prefix(root.as_str()).unwrap_or("");
    // best first; songs that are not checked yet come last
    let arrange = |by: rank::Sort| -> (Vec<u32>, Vec<(String, String)>) {
        let k = known.lock().unwrap();
        let mut v: Vec<u32> = (0..songs.len() as u32).collect();
        let name = |i: u32| k.get(key(i as usize)).filter(|x| !x.title.is_empty()).map_or_else(|| title(songs.get(i as usize)).to_string(), |x| x.title.clone());
        match by {
            // songs saved while the app runs are at the end of the numbers
            rank::Sort::File => v.sort_by_cached_key(|&i| songs.get(i as usize).to_lowercase()),
            rank::Sort::Title => v.sort_by_cached_key(|&i| name(i).to_lowercase()),
            rank::Sort::Newest => v.sort_by(|&a, &b| dates.borrow()[b as usize].cmp(&dates.borrow()[a as usize])),
            _ => { let val: Vec<f32> = (0..songs.len()).map(|i| rank::value(by, k.get(key(i))).0).collect(); v.sort_by(|&a, &b| val[b as usize].total_cmp(&val[a as usize])) }
        }
        let rows = v.iter().map(|&i| (name(i), rank::value(by, k.get(key(i as usize))).1)).collect();
        (v, rows)
    };
    let artist = |i: usize| known.lock().unwrap().get(key(i)).map_or(String::new(), |k| F.clean(&k.artist));

    sh.mind.load(&std::fs::read_to_string(keep.join("mind")).unwrap_or_default());
    sh.tone.store(1000, Relaxed);
    let fresh = Arc::new(AtomicU32::new(0));
    let check = || { let (k, f, r, s, p) = (known.clone(), fresh.clone(), root.clone(), songs.clone(), keep.join("songs.tsv")); std::thread::spawn(move || rank::keep(k, f, r, s, p, &STOP)) };
    #[allow(unused_mut, unused_variables)] let mut checker = check();
    // a song was saved and has to be checked too, once the checker is free
    let mut sort = std::fs::read_to_string(keep.join("sort")).map_or(0, |t| rank::saved(&t));
    // a song belongs to the folder right in the music folder, however deep it lies
    let home_of = |i: usize, f: &str| Some(find::Shelves::top(key(i))).filter(|t| !t.is_empty()).unwrap_or(f).to_string();
    for (i, f) in folders.iter_mut().enumerate() { *f = home_of(i, f); }
    // the folders of the songs: `order` and `rows` are the open one, the music plays from `shelves.from`
    let mut lists = lists::Lists::load(keep.join("playlists"), &root);
    let group = |from: &str, lists: &lists::Lists| find::Shelves::new(&(0..songs.len()).map(|i| find::Shelves::top(key(i))).collect::<Vec<_>>(), from).with(lists.songs(&(0..songs.len()).map(|i| (key(i), i as u32)).collect()), lists.bad(), from);
    // the songs of a shelf as they are shown
    let shown_of = |s: &find::Shelves, shelf: usize, sort: usize| s.only(shelf, rank::SORTS[sort].0 == rank::Sort::File, arrange(rank::SORTS[sort].0));
    // what played last goes on
    let had = std::fs::read_to_string(keep.join("last")).unwrap_or_default(); let mut last = last::Last::read(&had);
    let mut pen = last::Pen::new(keep.join("last"), had);
    let mut shelves = group(last.as_ref().map_or_else(|| std::fs::read_to_string(keep.join("folder")).unwrap_or_default().trim_end_matches('\n').to_string(), |l| l.folder.clone()).as_str(), &lists);
    let search = |nav: &mut nav::Nav, order: &[u32], rows: &[(String, String)]| nav.find.fill(order.iter().zip(rows).map(|(&s, r)| find::Entry::new(&r.0, &artist(s as usize), key(s as usize).rsplit_once('/').map_or("", |p| p.0))).collect(), nav.song);
    let (mut order, mut rows) = shown_of(&shelves, shelves.from, sort);
    // a playlist without songs can't play
    if order.is_empty() { shelves.from = 0; (order, rows) = shown_of(&shelves, 0, sort); }
    sh.song.store(order[0], Relaxed);
    // it waits there, open already, until the user presses play
    if let Some(l) = &last {
        let p = l.place(&order, |f| (0..songs.len()).find(|&i| songs.get(i) == f).map(|i| i as u32));
        #[allow(unused_mut)] let mut to = p;
        // the one that repeats is never over
        if sh.repeat.load(Relaxed) == 2 && let Some(&i) = order.iter().find(|&&i| songs.get(i as usize) == l.path) && i != p.song { to = last::Place { song: i, at: 0 }; }
        // a song that was not saved goes on if its file is still there
        if let Some(g) = l.guest.as_ref().filter(|g| std::path::Path::new(&g.path).is_file() || station::live(&g.path)) {
            if g.over() { to = last::Place { song: player::step(&order, p.song as i32, 1, songs.len() as i32) as u32, at: 0 }; }
            else { to.at = g.at; *sh.guest.lock().unwrap() = Some((g.path.clone(), g.title.clone(), g.artist.clone())); }
        }
        sh.song.store(to.song, Relaxed); sh.spot.store(to.at, Relaxed); sh.at.store(to.at, Relaxed);
        eprintln!("start: song {} waits at {:.1} s", to.song, to.at as f32 / 1000.0);
    }
    sh.queue(order.clone(), Some(sh.song.load(Relaxed)));
    // what of it was seen last, and when it is written
    let (mut mark, mut due, mut spot) = (None, None::<Instant>, sh.spot.load(Relaxed));
    let mut phones = phones::Phones::load(keep.join("phones")); *sh.tuning.lock().unwrap() = phones.tuning(); if phones.on.is_some() { sh.tunings.store(1, Relaxed); }
    let tuned = |t: Option<Arc<phones::Tuning>>| { *sh.tuning.lock().unwrap() = t; sh.tunings.fetch_add(1, Relaxed); };
    // a tuning is made by ear
    let mut ear = None::<ear::Ear>;
    let worker = { let (s, l) = (sh.clone(), songs.clone()); std::thread::spawn(move || player::run(s, l, None)) };
    let mut nav = nav::Nav::default(); (nav.look, nav.tab, nav.test, nav.shelf) = (look, tab, test, shelves.from); if endless { nav.page = Page::Endless; }
    let mut seen = 0u32;
    // the page for YouTube lies over the others: there, every key is typing
    #[allow(unused_mut)] let mut typing = false;
    let mut mute = if played { silent } else { was_mute };
    if early.iter().any(|k| k.1 == 1) { open = None; }
    // the launcher changed the volume: read it again once it is done
    let mut reread = None::<Instant>;
    // Fn with the light keys: how bright it was, and which way. Done here only if no launcher did it
    let mut fn_light = None::<(i32, i32)>;
    let now = Instant::now();
    let (mut told, mut drawn, mut ticked) = (now, now, now);
    // since when the player shows in the start animation, and how far it has come in
    let (mut from, mut grow) = (None::<f32>, 0f32);
    // the test that is about to start
    let mut asked = None::<usize>;
    let (mut again, mut shown, mut first) = (false, None::<ui::View>, true);
    let mut tube = tube::Tube::default();
    let mut radio = station::Radio::load(keep.join("stations.m3u8")); if let Some(g) = sh.guest.lock().unwrap().as_ref().filter(|g| station::live(&g.0)) { radio.adopt(g); }
    lap("ready");
    let mut radios = radio::Radios::new(keep.join("radios-off"));
    let mut quit = false;
    // what moves: one page pushes the other; a look on its way to the next, from which and for how long; the way out, since Esc went down
    let (mut slide, mut turn, mut morph) = (moves::Move::default(), None::<(looks::Look, f32)>, start::Start::new());
    // the way between the player and the menu, 0 to 1: the ring rolls to the edge of the screen and back
    let mut glide = None::<f32>;
    let mut close = None::<(start::Close, Instant)>;
    // the screen is about to go dark: its last picture falls into a line first
    let mut falling = None::<(start::Fall, Instant)>;
    // the screen comes back: a line lights up and opens into the picture. The time counts from the light on
    let mut waking = None::<(start::Wake, Instant)>;
    // the sign for light or volume, and since when it shows
    let mut sun = None::<(ui::Sign, Instant)>;
    // pictures of the way out and the longest gap, to see whether it runs smoothly
    let mut end = (0u32, 0f32);
    let can_dj = dj::can();
    // how far the record has come in
    let mut vinyl = 0f32;
    // the look with the cover of the song
    let mut face = cover::Face::default();
    let mut rub = keys::Rub::default();
    // since when nothing happens: paused, and no key
    let mut calm = Instant::now();
    // the volume can be changed on the headphones themselves: then it is read again now and then, for the picture
    let (mut buds, mut asked_vol) = (buds::Buds::new(), Instant::now());
    // the one on the wire: also for a while after the music was paused, so that it can start it again
    let (mut wire, mut sang) = (wire::Wire::new(&keep), None::<Instant>);
    let (mut eyed, mut ring) = (nav.look, Canvas::new());
    let mut log = keylog::Log::new(); let mut over = false;
    // the name stood still while the songs were put in order: it goes on from there
    if at_once { zero = Instant::now() - std::time::Duration::from_secs_f32(start::INTRO); }
    // The playlists were changed: the shelves are made anew, every place is found again, and what plays goes on. A list that
    // plays and has no songs any more, or is gone, gives way to all songs. Named: a list has another name now, the old one first.
    macro_rules! relist { ($named:expr) => {{
        let (named, new): (Option<(String, String)>, _) = ($named, group("", &lists));
        let to = |i: usize| { let n = shelves.name(i); new.named(named.as_ref().filter(|m| m.0 == n).map_or(n, |m| &m.1)) };
        let (own, from) = (shelves.playlist(shelves.from).is_some(), to(shelves.from)); nav.reshelve(&shelves, &new, to); shelves = new; shelves.from = from;
        if own { let mut l = shown_of(&shelves, from, sort).0; if l.is_empty() { shelves.from = 0; l = shown_of(&shelves, 0, sort).0; } sh.change(l); due = Some(Instant::now() + std::time::Duration::from_secs(1)); }
    }} }
    // a station plays: instead of a song, of ENDLESS and of the turntable
    macro_rules! tune { ($s:expr) => {{ sh.dj.store(false, Relaxed); *sh.guest.lock().unwrap() = Some($s.guest()); sh.pick.store(GUEST, Relaxed); }} }
    // the name of a song as the pages show it
    let named = |s: usize| known.lock().unwrap().get(key(s)).map(|k| k.title.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| title(songs.get(s)).to_string());
    // another app is in front: the music plays on
    let mut behind = false;
    // since when it is silent there
    let mut hush = Instant::now();
    while !STOP.load(Relaxed) && (!quit || link::LINK.go()) {
        quit = false;
        link::LINK.stays(sh.playing.load(Relaxed) && sh.set.get(fx::Id::Stay) == 1);
        // nobody can see it: paused for as long as the headset button works, it ends by itself
        if !link::LINK.alone() || sh.playing.load(Relaxed) { hush = Instant::now(); } else if hush.elapsed().as_secs() >= 600 { break; }
        if link::LINK.behind() != behind {
            behind = !behind; eprintln!("{}", if behind { "behind another app" } else { "in front again" });
            if behind {
                // the light belongs to the other app now
                light.on(); (open, falling, waking, close, turn, glide, asked) = (None, None, None, None, None, None, None); slide.stop(); sh.test.store(0, Relaxed);
                // SAFETY: ours, and used nowhere else.
                unsafe { libc::close(kb); } kb = -1; nav.forget(); sh.hush.store(0, Relaxed);
            } else {
                kb = board_of().unwrap_or(-1); board = keys::Board::default(); (sc.all, shown) = (true, None); face.lost(); calm = Instant::now(); mixer.ask(Ask::Read);
            }
        }
        if behind { nav.dark = false; }
        let f = fresh.load(Relaxed);
        if f != seen && (f >= seen + 10 || nav.page == Page::Songs) {
            // new songs were checked: the list moves, the chosen song stays chosen
            seen = f; let on = order.get(nav.song).copied();
            (order, rows) = shown_of(&shelves, nav.shelf, sort);
            nav.song = order.iter().position(|&s| Some(s) == on).unwrap_or(0); nav.settle(order.len());
            sh.queue(shown_of(&shelves, shelves.from, sort).0, None);
            if nav.find.on { search(&mut nav, &order, &rows); }
        }
        if reread.is_some_and(|t| t.elapsed().as_millis() >= 250) {
            reread = None; mixer.ask(Ask::Read);
            if let Some((was, by)) = fn_light.take() { if light.percent() == Some(was) { light.set(was + by); } if let Some(p) = light.percent() { sun = Some((ui::Sign::Light(p), Instant::now())); } }
            if let Some(p) = light.percent() && !light.dark() { sh.set.put(fx::Id::Bright as usize, p); }
        }
        if buds.on() && !nav.dark && !behind && asked_vol.elapsed().as_secs() >= 5 && reread.is_none() { asked_vol = Instant::now(); mixer.ask(Ask::Read); }
        if let Some((v, m)) = mixer.got() { vol = v.unwrap_or(vol); mute = m; }
        // the hearing test once more: the old one has to end first
        if again { again = false; std::thread::sleep(std::time::Duration::from_millis(150)); asked = Some(nav.test); mixer.ask(Ask::Port); }
        // a test starts once it is known where it will be heard
        if let Some(s) = mixer.port() { sh.speaker.store(s, Relaxed); if let Some(i) = asked.take().filter(|_| nav.page == Page::Tests) { sh.stage.store(0, Relaxed); sh.test.store(i as u32 + 1, Relaxed); } }
        let dt = drawn.elapsed().as_secs_f32(); drawn = Instant::now();
        // paused for a while the picture stands still: moving it for nobody costs as much as drawing a song
        let rests = !sh.playing.load(Relaxed) && vinyl == 0.0 && calm.elapsed().as_secs() >= 10 && forms.idle(&spec); let dt = if rests { 0.0 } else { dt };
        let t = std::mem::replace(&mut ticked, drawn); if open.is_none() && !behind { nav.tick((drawn - t).as_secs_f32(), &sh.set, sh.test.load(Relaxed) != 0); }
        if !light.can() { nav.dark = false; }
        if nav.dark { waking = None; }
        if nav.dark && !light.dark() && falling.is_none() { falling = Some((start::Fall::new(cv.px.clone()), Instant::now())); (close, turn, glide) = (None, None, None); slide.stop(); }
        if let Some((f, from)) = &mut falling {
            let t = from.elapsed().as_secs_f32();
            f.draw(t, &mut cv.px); sc.show(&cv);
            if start::Fall::over(t) { sc.wait(0); falling = None; if !light.off() { nav.dark = false; } }
        }
        let dark = nav.dark || behind;
        // in a pocket or on another page a turn is no scratch
        sh.deaf.store(dark || nav.page != Page::Player || nav.window.is_some() || typing || open.is_some(), Relaxed);
        let far = sh.playing.load(Relaxed) && sh.guest.lock().unwrap().as_ref().is_some_and(|g| player::net(&g.0));
        if sh.playing.load(Relaxed) { sang = Some(Instant::now()); }
        if nav.page == Page::Headset { wire.begin(); if wire.setup.as_ref().is_some_and(|s| s.done()) { sh.set.put(fx::Id::Wire as usize, 1); } } else { wire.leave(); }
        wire.tick(sh.set.get(fx::Id::Wire) == 1 && sh.test.load(Relaxed) == 0 && sang.is_some_and(|t| t.elapsed().as_secs() < 600), sh.playing.load(Relaxed));
        radios.tick(light.dark() && !typing && !far && sh.set.get(fx::Id::Saver) == 1, status::power);
        radio.tick(nav.page == Page::Radio && !typing, (far && sh.mind.on().is_none() && on_air(&sh)).then(|| sh.at.load(Relaxed)));
        if behind && nav.page == Page::Ear { nav.beside(Page::Phones); }
        if nav.page != Page::Ear && ear.take().is_some() { tuned(phones.tuning()); }
        if nav.page == Page::Phones { phones.open(); }
        nav.found = if nav.page == Page::Phones { phones.found() } else { radio.found() };
        if let Some(g) = tube.poll() { *sh.guest.lock().unwrap() = Some(g); sh.pick.store(GUEST, Relaxed); sh.playing.store(true, Relaxed); nav.go(Page::Player); glide = None; typing = false; tube.close(); }
        // a link that gave no sound: back to its page, which says so
        if sh.lost.swap(false, Relaxed) && !typing { nav.go(Page::Player); glide = None; typing = true; tube.lost(); }
        // the song that plays from a link is on the disk now: a jump and the next start need no network
        if !sh.dj.load(Relaxed) && let Some((l, f)) = tube.done.take() && let Some(g) = sh.guest.lock().unwrap().as_mut() && g.0 == l { g.0 = f; }
        let ink = nav.ink(&sh.set);
        let playing = sh.playing.load(Relaxed);
        // the song and its place: a second after a change or a jump, and every 15 s while it plays
        let on = Some((sh.song.load(Relaxed), playing, shelves.from, sh.guest.lock().unwrap().as_ref().map(|g| g.0.clone())));
        let old = std::mem::replace(&mut spot, sh.spot.load(Relaxed));
        if on != mark || spot.abs_diff(old) > 2500 { (mark, due) = (on, Some(Instant::now() + std::time::Duration::from_secs(1))); }
        else if playing && due.is_none() { due = Some(Instant::now() + std::time::Duration::from_secs(15)); }
        if due.is_some_and(|d| Instant::now() >= d) { due = None; if last.is_some() || playing { last = Some(now_on(&sh, &songs, &shelves, last.take())); pen.write(last.as_ref().unwrap()); } }
        if lists.failed.swap(false, Relaxed) { nav.say("the playlist could not be saved".into()); told_of = Some(("NOT SAVED".into(), "the playlist".into(), Instant::now())); }
        // a song without sound says why, a little longer than other messages; which one it is stands on the screen or is named
        if let Some((n, w)) = sh.bad.lock().unwrap().take() { if w == player::LOCKED && n == sh.song.load(Relaxed) && !playing { tell = true; script = locks::write(home); } told_of = Some((if n == sh.song.load(Relaxed) && !playing { "CAN'T PLAY".into() } else { "SKIPPED ONE".into() }, w.into(), Instant::now() + std::time::Duration::from_millis(3200))); }
        if tell && !dark && !typing && !nav.typing() && open.is_none() && close.is_none() { tell = false; nav.go(Page::Locked); }
        sh.mute.store(mute, Relaxed);
        // while a song loads the look runs in a loop, unless there is no sound at all
        forms.busy = playing && sh.loading.load(Relaxed) && !sh.dead.load(Relaxed);
        // clock and battery; while it charges, a light runs along its line for a second and rests for one
        if !dark { status.tick(); }
        let clock = status.now; let run = (born.elapsed().as_secs_f32() % 2.1 * 15.0) as u8;
        let run = if clock.charging && clock.battery.is_some_and(|b| b.0 < 100) && run <= ui::RUN { run } else { 0 };
        // the folder of the song that plays, or the playlist it plays from, for its sign in the menu
        let shelf = || (sh.mind.on().is_none() && sh.guest.lock().unwrap().is_none()).then(|| shelves.on(sh.song.load(Relaxed) as usize));
        told_of = told_of.filter(|t| t.2.elapsed().as_millis() < 1800);
        // the look that stands there: the record comes out of the ring, so the others turn into that first
        let spins = sh.dj.load(Relaxed) && sh.mind.on().is_none(); let eye = if spins || vinyl > 0.0 || open.is_some() && nav.look == looks::Look::Cover { looks::Look::Ring } else { nav.look };
        if eye != eyed && turn.is_none() { if nav.page == Page::Player && !dark && glide.is_none() && open.is_none() && close.is_none() { turn = Some((eyed, 0.0)); } eyed = eye; }
        let facts = |kick: bool, tip: bool, grow: f32, nav: &nav::Nav| { let mut v = ui::View { preset: whole.at > 0, record: false, dj: can_dj.then(|| sh.dj.load(Relaxed)), hint: nav.hint(), grow, time: clock.clock, power: clock.battery, run, ..view(&sh, &songs, &folders, |n| known.lock().unwrap().get(key(n)).map_or_else(Default::default, |i| (i.title.clone(), i.artist.clone(), i.secs)), vol, mute, kick, tip, eyed) }; if v.live { radio.dress(&mut v, &sh.air); } if let Some((t, a, _)) = &told_of { (v.title, v.artist, v.hint) = (t.clone(), a.clone(), false); } v };
        // every page but the player
        let paint = |cv: &mut Canvas| {
            if typing { return ui::youtube(cv, ink, &tube); }
            match nav.page {
                Page::Player => {}
                Page::Menu => menu(cv, ink, &nav, clock, run, 1.0, &shelves, shelf()),
                Page::Songs => { let k = { let k = known.lock().unwrap(); if k.len() >= songs.len() { order.len() } else { order.iter().filter(|&&i| k.contains_key(key(i as usize))).count() } }; let on = nav.at().and_then(|i| order.get(i)).map(|&s| s as usize); let list = shelves.playlist(nav.shelf).is_some();
                    let to = nav.adding.and_then(|s| shelves.playlist(s)); let name = to.map_or(String::new(), |k| lists::label(shelves.title(shelves.shelf(k)))); let has = |i: usize| to.is_some_and(|k| shelves.has(k, order[i])); let kind = if to.is_some() { ui::Kind::Adding(&name, &has) } else if list { ui::Kind::List } else { ui::Kind::Folder }; let a = on.map_or(String::new(), &artist); let p = sh.song.load(Relaxed); ui::songs(cv, ink, &ui::Songs { kind, said: nav.said(), sort: if list && rank::SORTS[sort].0 == rank::Sort::File { "As added" } else { rank::SORTS[sort].1 }, rows: &rows, pick: nav.song, playing: order.iter().position(|&s| s == p).filter(|_| sh.mind.on().is_none() && sh.guest.lock().unwrap().is_none()), checked: k, artist: &a, folder: on.map_or("", |i| &folders[i]), shelf: shelves.title(nav.shelf), find: nav.find.on.then_some(&nav.find), out: nav.out(), tops: &|i| shelves.name(shelves.of(order[i] as usize)).into() }); }
                Page::Name => { let song = if let nav::Why::Song(s) = nav.naming.why { F.clean(&named(s as usize)) } else { String::new() }; ui::naming(cv, ink, &ui::Naming { words: &nav.naming.words, song: &song, rename: matches!(nav.naming.why, nav::Why::Rename(_)), wrong: nav.naming.wrong }); }
                Page::Radio => { let g = sh.guest.lock().unwrap(); ui::radio(cv, ink, &radio, g.as_ref().filter(|_| playing && sh.mind.on().is_none()).and_then(|g| g.0.strip_prefix("radio:")).unwrap_or("")); }
                Page::Settings => ui::settings(cv, ink, &sh.set, &sh.mind, nav.tab, nav.pick(), sh.mode.load(Relaxed) as usize, sh.size.load(Relaxed) as usize, nav.outer()),
                Page::Tests => { let t = sh.test.load(Relaxed) != 0; let stage = if nav.test == 0 && t { sh.stage.load(Relaxed) } else { 0 }; ui::tests(cv, ink, &ui::Testing { pick: nav.test, on: t && stage != 2, hz: sh.hz.load(Relaxed), stage, low: sh.low.load(Relaxed), high: sh.high.load(Relaxed), speaker: sh.speaker.load(Relaxed), loud: !mute && vol > 0 }); }
                Page::Endless => ui::mind(cv, ink, &sh.mind, nav.row, &nav.slide, playing),
                Page::Help => ui::help(cv, ink),
                Page::Locked => ui::locked(cv, ink, shut, script),
                Page::Headset => ui::headset(cv, ink, wire.setup.as_ref(), wire.on()),
                Page::Phones => ui::phones(cv, ink, &phones),
                Page::Ear => if let Some(e) = &ear { ui::ear(cv, ink, e, playing); },
                Page::Credits => ui::credits(cv, ink, nav.coin),
            }
        };
        let player = nav.page == Page::Player && !typing;
        // half of the ring stands in the menu, and moves with the music there too
        let hub = nav.page == Page::Menu && !typing;
        let mut pace = None;
        // the cover: read only while it is wanted, and the picture stands still while nothing on it changes
        let photo = player && eyed == looks::Look::Cover; let mut same = false;
        if turn.is_some_and(|t| photo || t.0 == looks::Look::Cover) { turn = None; if !dark { face.fade(&cv); face.wake(); } }
        if dark || !player || glide.is_some() || close.is_some() { face.cut(); }
        if !dark && (photo || player && open.is_some() && nav.look == looks::Look::Cover) {
            let of = |n: u32| { let p = songs.get(n as usize).to_string(); cover::Song { name: title(&p).into(), path: p } }; let n = sh.song.load(Relaxed);
            let guest = sh.guest.lock().unwrap().as_ref().map(|g| cover::Song { path: g.0.clone(), name: format!("{} {}", g.1, g.2) }); let own = sh.mind.on().map(|i| cover::Song { path: String::new(), name: mind::program(i).1.into() });
            let lone = own.is_some() || guest.is_some(); let then = || { let o = sh.order.lock().unwrap(); (!lone && o.last() != Some(&n)).then(|| of(player::step(&o, n as i32, 1, songs.len() as i32) as u32)) };
            face.want(&own.or(guest).unwrap_or_else(|| of(n)), then, (photo && close.is_none() && glide.is_none()).then_some(&cv));
        } else { face.away(); }
        if !photo || dark || open.is_some() || close.is_some() || glide.is_some() { face.lost(); }
        if let Some(mut s) = open.take() {
            let (t, load) = (zero.elapsed().as_secs_f32(), start::Load { ready_at: Some(ready_at), progress: Some(1.0), look: look_of(eyed) });
            let (on, over) = (s.shows_player(t, &load), s.over(t, &load));
            if on || over {
                // the bars and letters come in from the first picture with the player on, and stand when the spectrum has risen
                let a = *from.get_or_insert(t - 0.033); let mut b = t; while s.rise(b, &load) < 1.0 && b < t + 2.0 { b += 1.0 / 60.0; }
                grow = if s.rise(t, &load) >= 1.0 { 1.0 } else { (1.0 - (1.0 - ((t - a) / (b - a).max(0.01)).clamp(0.0, 1.0)).powi(3)).max(grow) };
            }
            let v = facts(false, true, grow, &nav);
            spec.update(&sh.tap, AHEAD, dt);
            if over {
                // the look stands flat: the spectrum grows out of it
                let up = s.rise(t, &load); stand(&mut cv, &mut top, &mut forms, &low(&spec, up), dt, &v);
                if up < 1.0 { open = Some(s); }
            } else {
                if on { ui::player(&mut cv, &v); }
                s.draw(t, &load, &mut cv.px);
                if on && eyed == looks::Look::Lines { ui::player(&mut top, &v); cv.over(&top); }
                pace = Some(s.pace(t, &load)); open = Some(s);
            }
            sc.show(&cv); film.push(t);
            pace = Some((pace.unwrap_or(0.033) - (zero.elapsed().as_secs_f32() - t)).max(0.001));
            if open.is_none() {
                let gap = film.windows(2).map(|w| ((w[1] - w[0]) * 1000.0) as u32).max().unwrap_or(0);
                eprintln!("start: animation {} pictures in {:.2} s, longest gap {gap} ms, songs ready at {:.2} s", film.len(), t, ready_at);
            }
        } else if !dark {
            // the spectrum rests while another page is open
            if player && !photo || hub { spec.update(&sh.tap, AHEAD, dt); }
            if let Some((c, from)) = &mut close {
                let t = from.elapsed().as_secs_f32();
                if c.shows_app(t) {
                    if !player { paint(&mut cv); if hub { forms.update(&spec, dt); forms.ring_at(&mut cv.px, ui::HUB.0, ui::HUB.1); } }
                    else if photo { face.paint(&mut cv, &mut top, &facts(false, false, 1.0, &nav), 256, 0); }
                    else if c.sure(t) { ui::player(&mut cv, &facts(false, false, c.player(t), &nav)); }
                    else { stand(&mut cv, &mut top, &mut forms, &low(&spec, c.height(t)), dt, &facts(spec.kick > 0.5, nav.tip(), 1.0, &nav)); }
                    slide.draw(&mut cv.px, dt);
                }
                shown = None;
                c.draw(t, &mut cv.px); sh.hush.store(if link::LINK.plays_on() { 0 } else { 1000 - (c.volume(t) * 1000.0) as u32 }, Relaxed);
                quit = c.over(t);
                if c.sure(t) { end = (end.0 + 1, end.1.max(if end.0 > 0 { dt } else { 0.0 })); }
            } else if let Some(t) = glide.filter(|_| player || hub) {
                vinyl = 0.0;
                let t = (t + dt.min(0.05) / 0.24).min(1.0); glide = (t < 1.0).then_some(t); (turn, shown) = (None, None);
                let u = 1.0 - (1.0 - t).powi(3); let s = if hub { u } else { 1.0 - u };
                let ring = eyed == looks::Look::Ring; forms.update(&spec, dt);
                if s < 0.5 {
                    // the player opens from the middle, or closes to it
                    let g = 1.0 - 2.0 * s;
                    if photo || hub && eyed == looks::Look::Cover { face.paint(&mut cv, &mut top, &facts(false, nav.tip(), 1.0, &nav), 256, 0); let w = (160.0 * g) as usize; for r in cv.px.chunks_exact_mut(W as usize) { r[w..W as usize - w].fill(BLACK); } }
                    else { ui::player(&mut cv, &facts(spec.kick > 0.5, nav.tip(), g, &nav)); }
                    if !ring && eyed != looks::Look::Cover { forms.draw(&mut top.px, eyed, &spec); let w = (160.0 * (1.3 * g).min(1.0)) as usize; for r in top.px.chunks_exact_mut(W as usize) { r[w..W as usize - w].fill(BLACK); } cv.over(&top); }
                } else { menu(&mut cv, ink, &nav, clock, run, 2.0 * s - 1.0, &shelves, shelf()); }
                // the other looks have no ring to roll away: it comes in from outside
                let ((x, y), size) = ui::HUB; let from = if ring { (159.5, 77.5, 1.0) } else { (-125.0, y, size) }; let mix = |a: f32, b: f32| a + (b - a) * s;
                forms.ring_at(&mut cv.px, (mix(from.0, x), mix(from.1, y)), mix(from.2, size));
            } else if let Some((was, t)) = turn.filter(|_| player) {
                // the old look turns into the ring, and the ring into the new one
                let (t, long) = (t + dt.min(0.05), if was != looks::Look::Ring && eyed != looks::Look::Ring { 0.26 } else { 0.2 }); let k = t / long;
                turn = (t < long + 0.12).then_some((was, t)); shown = None;
                let v = facts(false, nav.tip(), (0.5 + 0.5 * k).min(1.0), &nav);
                if k >= 1.0 { stand(&mut cv, &mut top, &mut forms, &low(&spec, ((t - long) / 0.12).min(1.0)), dt, &v); }
                else {
                    let (l, u) = if was == looks::Look::Ring { (eyed, k) } else if eyed == looks::Look::Ring { (was, 1.0 - k) } else if k < 0.5 { (was, 1.0 - 2.0 * k) } else { (eyed, 2.0 * k - 1.0) };
                    top.px.fill(BLACK); morph.draw(1.69 + 0.288 * u, &start::Load { ready_at: Some(1.57), progress: None, look: look_of(l) }, &mut top.px);
                    // twice, so that its past is quiet too
                    forms.update(&low(&spec, 0.0), 2.0 * dt); ui::player(&mut cv, &v); cv.over(&top);
                }
            } else {
                if player { vinyl = (vinyl + dt.min(0.05) / if spins { 0.36 } else { -0.3 }).clamp(0.0, 1.0); }
                if player && vinyl > 0.0 {
                    let v = ui::View { record: vinyl >= 1.0, look: looks::Look::Ring, ..facts(spec.kick > 0.5, nav.tip(), 1.0, &nav) }; let at = sh.at.load(Relaxed); let u = vinyl * vinyl * (3.0 - 2.0 * vinyl);
                    let s = ui::Spin { angle: (at as f64 * 0.2 % 360.0) as f32, v: f32::from_bits(sh.speed.load(Relaxed)), held: sh.held.load(Relaxed), ready: sh.ready.load(Relaxed) || !spins, playing, secs: at / 1000, length: v.length, size: u };
                    if shown.as_ref() != Some(&v) { ui::player(&mut top, &v); shown = Some(v); }
                    cv.px.fill(BLACK); ui::record(&mut cv, &s);
                    if u < 1.0 {
                        // the ring calms down, widens to the edge of the record and goes out there
                        forms.update(&low(&spec, 1.0 - u), dt); ring.px.fill(BLACK); forms.ring_at(&mut ring.px, (159.5, 77.5), 1.0 + ui::WIDER * u);
                        let k = (256.0 * (2.0 - 2.0 * u).min(1.0)) as u16; if k < 256 { for p in ring.px.iter_mut() { *p = p.map(|v| (v as u16 * k >> 8) as u8); } } cv.over(&ring);
                    } else { forms.update(&spec, dt); }
                    cv.over(&top); ui::label(&mut cv, &s, accent());
                } else if photo {
                    // what lies on top of it, or is just over, needs it new each time
                    let lies = slide.on() || waking.is_some() || sun.is_some() || nav.dial.out().is_some() || nav.window.is_some() || nav.asks().is_some();
                    if lies || over { face.lost(); } over = lies; face.bare = nav.window.is_some();
                    let v = facts(false, nav.tip(), 1.0, &nav); same = !face.draw(&mut cv, &mut top, &v); shown = Some(v);
                } else if player {
                    let v = facts(spec.kick > 0.5, nav.tip(), 1.0, &nav); forms.update(&spec, dt);
                    // the letters and lines are drawn again only when they say something new
                    if shown.as_ref() != Some(&v) { ui::player(&mut top, &v); shown = Some(v); }
                    forms.draw(&mut cv.px, eyed, &spec); room(&mut cv, eyed); cv.over(&top);
                } else { vinyl = 0.0; paint(&mut cv); if hub { forms.update(&spec, dt); forms.ring_at(&mut cv.px, ui::HUB.0, ui::HUB.1); } }
                face.mix(&mut cv, dt); slide.draw(&mut cv.px, dt);
                sun = sun.filter(|s| s.1.elapsed().as_millis() < 1000);
                if let Some((sign, _)) = sun && !typing {
                    // where the page shows it itself, there is no sign
                    let shown = match sign { ui::Sign::Light(_) => nav.page == Page::Settings && ui::TABS[nav.tab] == "SCREEN", _ => player };
                    if !shown { ui::sign(&mut cv, ink, sign, if player { ui::Where::Player(eyed) } else if hub { ui::Where::Menu } else { ui::Where::Page }); }
                }
                // the playlists over the player, and the question before one of them goes
                if let Some(w) = nav.window.as_ref().filter(|_| player) {
                    let l: Vec<_> = shelves.lists.iter().enumerate().map(|(k, l)| (lists::label(&l.0[1..]), l.1.len(), shelves.has(k, w.song))).collect(); ui::window(&mut cv, ink, &ui::Window { song: &F.clean(&named(w.song as usize)), lists: &l, pick: w.pick, said: nav.said() });
                }
                if let Some(k) = nav.asks().filter(|k| !typing && *k < shelves.lists.len()) { ui::question(&mut cv, ink, &lists::label(shelves.title(shelves.shelf(k)))); }
                // a number that is being typed, with the name of its song
                if let Some(out) = nav.dial.out().filter(|_| !typing) {
                    let i = nav.dial.value(); let q = sh.list.lock().unwrap(); let q = if player { &q } else { &order };
                    let at = if player { shown.as_ref().map_or((2, 23), ui::under) } else { ui::UNDER };
                    ui::dial(&mut cv, ink, &ui::Dial { text: nav.dial.text(), title: i.checked_sub(1).and_then(|i| q.get(i)).map_or(String::new(), |&s| named(s as usize)), count: q.len(), no: nav.dial.no(), out }, at);
                }
            }
            if let Some((w, from)) = &mut waking {
                let lit = !light.dark(); let t = if lit { from.elapsed().as_secs_f32() } else { 0.0 };
                w.draw(t, &mut cv.px);
                // still dark: this picture first has to be on the panel, then the light
                if !lit { sc.show(&cv); sc.wait(0); light.on(); *from = Instant::now(); }
                if start::Wake::over(t) { waking = None; }
            }
            if !same { sc.show(&cv); } log.shown();
            if first { first = false; lap("first picture"); }
        }
        if told.elapsed().as_secs() >= 5 { told = Instant::now(); eprintln!("song {} {:?} size {} vol {vol} playing {playing} dark {dark} longest block {} us", sh.song.load(Relaxed), MODES[sh.mode.load(Relaxed) as usize], sh.size.load(Relaxed), sh.work.swap(0, Relaxed)); }
        let wait = if quit || !early.is_empty() { 0 } else if falling.is_some() { 25 } else if let Some(p) = pace { (p * 1000.0) as i32 }
            else if !dark && (slide.on() || turn.is_some() || glide.is_some() || nav.moving() || close.is_some() || waking.is_some() || ink.part > 0.0 && !player) { ((0.033 - drawn.elapsed().as_secs_f32()) * 1000.0).max(1.0) as i32 }
            else if asked.is_some() || again { 10 } else if reread.is_some() { 60 } else if dark { 1000 } else if typing { 150 } else { match nav.page {
            Page::Player if face.mixes() || photo && nav.window.is_some() && ink.part > 0.0 => 33,
            Page::Player if photo => { let ms = face.rest(playing, sh.at.load(Relaxed), !playing && calm.elapsed().as_secs() >= 10); if sun.is_some() { ms.min(100) } else { ms } }
            Page::Player if vinyl > 0.0 && (sh.held.load(Relaxed) || vinyl < 1.0) => 16,
            Page::Player if vinyl > 0.0 && f32::from_bits(sh.speed.load(Relaxed)).abs() > 0.01 => 25,
            Page::Player | Page::Menu => if playing || !forms.idle(&spec) { 33 } else if rests { 1000 } else { 66 /* silent: the picture only breathes */ },
            Page::Radio if radio.busy() => 150,
            Page::Tests => if sh.test.load(Relaxed) != 0 { 60 } else { 400 },
            _ => if sun.is_some() { 100 } else { 400 },
        } };
        // a typed number takes its song on time
        let wait = nav.dial.left().filter(|_| open.is_none()).map_or(wait, |s| wait.min((s * 1000.0) as i32 + 1));
        let now = |b: &Instant| b.elapsed().as_secs_f64() * 1000.0; if !(typing || nav.typing()) { rub.stop(); } let wait = rub.left(now(&born)).map_or(wait, |w| wait.min(w));
        log.save();
        let Some(mut pressed) = keys(kb, &mut board, wait, [buds.wait()[0], buds.wait()[1], wire.fd()]) else { break };
        // the buttons of the headphones: they work on every page and with the screen off, and leave it as it is
        for c in buds.read().into_iter().chain(wire.read()) {
            if sh.test.load(Relaxed) != 0 || open.is_some() || close.is_some() { continue; }
            let what = buds::act(c, sh.playing.load(Relaxed)); eprintln!("headphones: button {c}, {what:?}"); calm = Instant::now();
            match what {
                Do::Play => { sh.playing.fetch_xor(true, Relaxed); }
                Do::Skip(n) if on_air(&sh) => if let Some(s) = radio.next(n) { tune!(s); },
                Do::Skip(n) => { if sh.mind.kind.swap(0, Relaxed) != 0 { sh.playing.store(true, Relaxed); } sh.skip.fetch_add(n, Relaxed); }
                Do::Volume(n) => { vol = vol.saturating_add_signed(5 * n).min(100); mixer.ask(Ask::Volume(vol)); }
                _ => {}
            }
        }
        if !pressed.is_empty() { face.wake(); log.read(&board.seen, typing || nav.typing()); }
        rub.see(&mut pressed, now(&born)); if !pressed.is_empty() || playing { calm = Instant::now(); }
        // the wait before a key is over when the key comes: Esc and the pick count from there
        if !pressed.is_empty() && open.is_none() { let n = Instant::now(); nav.tick((n - std::mem::replace(&mut ticked, n)).as_secs_f32(), &sh.set, sh.test.load(Relaxed) != 0); }
        let mut todo: std::collections::VecDeque<_> = std::mem::take(&mut early).into_iter().map(|k| (k.0, k.1, false)).chain(pressed.into_iter().map(|k| (k.0, k.1, true))).collect();
        if open.is_none() && nav.dial.due() { todo.push_front((nav::DUE, 1, false)); }
        if (typing || nav.typing()) && rub.due(now(&born)) { todo.push_back((14, 2, false)); }
        while let Some((code, val, fresh)) = todo.pop_front() {
            if fresh && val != 2 {
                let on = [(open.is_some(), "start"), (close.is_some(), "closing"), (waking.is_some(), "waking"), (falling.is_some(), "screen off"), (slide.on() || glide.is_some(), "page"), (turn.is_some(), "look"), (nav.moving(), "menu"), (sh.loading.load(Relaxed), "song loads")];
                log.take(format!("{:?}", nav.page), on.iter().filter(|o| o.0).map(|o| o.1).collect::<Vec<_>>().join(", ")); if val == 0 { log.did("up"); }
            }
            let code = if typing || nav.typing() { code } else { keys::plain(code) };
            // while the start runs, any key skips it, and does its work too
            if open.is_some() { if val != 1 { continue; } open = None; }
            let print = (nav.print(), sh.set.save(), sh.mind.save());
            // on the way out, any key ends it at once
            if close.as_ref().is_some_and(|(c, t)| c.sure(t.elapsed().as_secs_f32())) { quit |= val == 1; log.did("closes at once"); continue; }
            if val == 0 && (!matches!(code, 1 | 15) || typing) { continue; }
            // Esc or Tab is still down under a new key: it was meant first, so it is let go first
            if val == 1 && !typing && let Some(k) = nav.under(code) { todo.push_front((code, 1, false)); todo.push_front((k, 0, false)); continue; }
            let was = (nav.page, nav.tab, nav.look, nav.dark, sh.set.get(fx::Id::Bright));
            let (test, place) = (sh.test.load(Relaxed), sh.song.load(Relaxed));
            let live = on_air(&sh);
            let now = nav::Now { deck: can_dj && !live, spins: sh.dj.load(Relaxed) && sh.mind.on().is_none(), set: &sh.set, mind: &sh.mind, songs: order.len(), queue: if live { 0 } else { sh.list.lock().unwrap().len() }, shelves: &shelves, shelf: shelves.on(place as usize), test: test != 0, done: test == 1 && sh.stage.load(Relaxed) == 2, mode: sh.mode.load(Relaxed) as usize, bright: bright.unwrap_or(75) };
            // the launcher does volume and light with Fn itself; here such a key only counts as a sign of life, and so does typing
            let own = !typing && !matches!(code, 113..=115 | 224 | 225);
            let what = if val == 0 { if code == 1 { close = None; } nav.up(code, &now) } else { nav.key(if own { code } else { 0 }, val == 2, &now) };
            // a key cuts it short, but not before the light is on
            if val == 1 && !light.dark() { waking = None; }
            if was.3 && !nav.dark {
                // the light comes on with the first picture. If the screen was still falling, it opens from there
                let at = falling.take().map_or(0.0, |(_, t)| start::Wake::after(t.elapsed().as_secs_f32()));
                waking = Some((start::Wake::new().of(nav.page == Page::Player && eyed == looks::Look::Cover), Instant::now() - std::time::Duration::from_secs_f32(at))); drawn = Instant::now(); log.did(if what == Do::Nothing { "wakes the screen".into() } else { format!("wakes the screen, {what:?}") }); if !own { continue; } }
            if matches!(code, 113..=115 | 224 | 225) { reread = Some(Instant::now()); if code >= 224 && fn_light.is_none() { fn_light = light.percent().map(|p| (p, if code == 225 { 5 } else { -5 })); } log.did("left to the launcher"); continue; }
            if typing {
                match (code, val) { (1, 1) => { slide.start(&cv.px, (0, -1), 0); typing = false; tube.close(); } (28 | 96, 1) => { tube.open(); tube.enter(); } (103, _) => tube.go(-1), (108, _) => tube.go(1), _ => tube.key(code) } log.did("typing");
                continue;
            }
            if code == 21 && val == 1 && !nav.typing() && nav.page != Page::Tests && !was.3 { nav.go(Page::Player); glide = None; slide.start(&cv.px, (0, 1), 0); typing = true; tube.open(); log.did("YouTube"); continue; }
            if code == 1 && val == 1 && nav.leaving() { let photo = nav.page == Page::Player && eyed == looks::Look::Cover;
                // a cover leaves like a page, each layer after the other
                close = Some((start::Close::new((nav.page == Page::Player && !photo).then_some(look_of(nav.look))).of(photo), Instant::now())); turn = None; }
            if nav.page != was.0 {
                turn = None;
                if was.3 { glide = None; }
                else if matches!((was.0, nav.page), (Page::Player, Page::Menu) | (Page::Menu, Page::Player)) { slide.stop(); glide = Some(glide.map_or(0.0, |t| 1.0 - t)); }
                else { glide = None; slide.start(&cv.px, nav::way(was.0, nav.page), 0); }
            }
            if nav.look != was.2 { slide.stop(); turn = Some((was.2, 0.0)); eyed = nav.look; }
            if nav.page == Page::Settings && bright.is_some() && sh.set.get(fx::Id::Bright) != was.4 { light.set(sh.set.get(fx::Id::Bright)); }
            // what became of it, for the log; the numbers of a search stay out
            if val == 1 && !was.3 && code != nav::DUE {
                let now = (nav.print(), sh.set.save(), sh.mind.save());
                log.did(if nav.typing() { "search".into() } else if what != Do::Nothing { format!("{what:?}") } else if matches!(code, 1 | 15) { "counts when it is let go".into() } else if now != print { format!("moves on {:?}", nav.page) } else { "NOTHING".into() });
            } else if val == 0 && matches!(code, 1 | 15) { log.did(if what != Do::Nothing { format!("up: {what:?}") } else if nav.print() != print.0 { format!("up: to {:?}", nav.page) } else { "up: NOTHING".into() }); }
            match what {
                Do::Nothing => {}
                // a station has no order and no place; next and back go through the stations, and DEL saves it
                Do::Repeat | Do::Shuffle | Do::Dj | Do::Seek(_) if live => {}
                Do::Skip(n) if live => if let Some(s) = radio.next(n) { tune!(s); },
                Do::Window if live => { let (t, a) = radio.keep_on(); told_of = Some((t, a, Instant::now())); }
                Do::Headset => if wire.skip() { nav.beside(Page::Settings); },
                Do::Tune(k) => radio.key(k),
                Do::Phones(k) => { phones.open(); if phones.key(k) { tuned(phones.tuning()); } if std::mem::take(&mut phones.ask) { let e = ear::Ear::new(Instant::now().duration_since(born).as_nanos() as u32); tuned(Some(e.tuning())); ear = Some(e); nav.beside(Page::Ear); } }
                Do::Ear(k) => if let Some(e) = &mut ear {
                    if e.done() && matches!(k, 28 | 96) { if !e.flat() { phones.made(*e.vals()); } nav.beside(Page::Phones); } else if e.key(k, sh.playing.load(Relaxed)) { tuned(Some(e.tuning())); }
                },
                Do::Station(k) => if let Some(s) = radio.row(k) {
                    // the one that is heard already goes on
                    if !(live && sh.playing.load(Relaxed) && sh.guest.lock().unwrap().as_ref().is_some_and(|g| *g == s.guest())) { sh.mind.kind.store(0, Relaxed); tune!(s); sh.playing.store(true, Relaxed); }
                    nav.go(Page::Player); (glide, turn) = (None, None); slide.start(&cv.px, nav::way(Page::Radio, Page::Player), 0);
                },
                // paused stays paused, as with next and back; the song that is on goes on
                Do::Jump(i) => { let s = sh.list.lock().unwrap().get(i).copied(); if let Some(s) = s && (s != sh.song.load(Relaxed) || sh.guest.lock().unwrap().is_some()) { let l = sh.list.lock().unwrap().clone(); sh.queue(l, Some(s)); sh.pick.store(s + 1, Relaxed); } }
                Do::Play => { sh.playing.fetch_xor(true, Relaxed); }
                // they add up: a quick second press counts
                // a song takes over from the endless music
                Do::Skip(n) => { if sh.mind.kind.swap(0, Relaxed) != 0 { sh.playing.store(true, Relaxed); } sh.skip.fetch_add(n, Relaxed); }
                Do::Seek(n) => { if val == 1 { sh.press.store(true, Relaxed); } sh.jump.fetch_add(n, Relaxed); }
                Do::Volume(n) => {
                    if mute { mute = false; mixer.ask(Ask::Mute(false)); }
                    // a tone nobody hears can still be too loud
                    let top = if test != 0 { vol.max(50) } else { 100 };
                    vol = vol.saturating_add_signed(5 * n).min(top); mixer.ask(Ask::Volume(vol)); sun = Some((ui::Sign::Volume(vol, false), Instant::now()));
                }
                Do::Mute => { mute = !mute; mixer.ask(Ask::Mute(mute)); sun = Some((ui::Sign::Volume(vol, mute), Instant::now())); }
                Do::Light(n) => if let Some(p) = light.percent() { let p = (p + 5 * n).clamp(10, 100); light.set(p); sh.set.put(fx::Id::Bright as usize, p); sun = Some((ui::Sign::Light(p), Instant::now())); },
                // only one of the two is on
                Do::Repeat => { sh.repeat.store((sh.repeat.load(Relaxed) + 1) % 3, Relaxed); if sh.shuffle.swap(false, Relaxed) { let l = sh.list.lock().unwrap().clone(); sh.queue(l, Some(sh.song.load(Relaxed))); } }
                Do::Preset => {
                    let (m, z) = whole.next(&sh.set, sh.mode.load(Relaxed), sh.size.load(Relaxed)); sh.mode.store(m, Relaxed); sh.size.store(z, Relaxed);
                    let (t, a) = if whole.at == 0 { ("PRESETS OFF", "your own sound") } else { let w = &fx::WHOLE[whole.at - 1]; (w.name, w.says) }; told_of = Some((t.into(), a.into(), Instant::now()));
                }
                Do::Sleep => {
                    let m = match sh.mind.timer.load(Relaxed) { 0 => 15, m if m < 30 => 30, m if m < 60 => 60, _ => 0 }; sh.mind.timer.store(m, Relaxed); sh.mind.left.store(m * 60, Relaxed);
                    told_of = Some(("SLEEP TIMER".into(), if m == 0 { "off".into() } else { format!("stops after {m} min") }, Instant::now()));
                }
                // the song that plays goes on, and the others follow it in the new order
                Do::Shuffle => { if !sh.shuffle.fetch_xor(true, Relaxed) { sh.repeat.store(0, Relaxed); } let l = sh.list.lock().unwrap().clone(); sh.queue(l, Some(sh.song.load(Relaxed))); }
                Do::Dj => { sh.dj.fetch_xor(true, Relaxed); }
                Do::Mode(m) => sh.mode.store(m as u32, Relaxed),
                Do::Size(n) => sh.size.store(if n == 0 { 2 } else { (sh.size.load(Relaxed) as i32 + n).rem_euclid(3) as u32 }, Relaxed),
                Do::Pick(i) => if let Some(&s) = order.get(i) { shelves.from = nav.shelf; sh.queue(order.clone(), Some(s)); sh.pick.store(s + 1, Relaxed); sh.playing.store(true, Relaxed); },
                // only what lies in the music folder can be in a playlist; a song from YouTube that is saved there by now is one of them
                Do::Window => {
                    let song = match sh.guest.lock().unwrap().as_ref() { _ if sh.mind.on().is_some() => None, None => Some(place), Some(g) => (0..songs.len()).find(|&i| songs.get(i) == g.0).map(|i| i as u32) };
                    if let Some(s) = song { nav.over(s, shelves.lists.len()); if nav.page != Page::Player { (glide, turn) = (None, None); slide.start(&cv.px, nav::way(Page::Player, nav.page), 0); } }
                    else { told_of = Some(("ONLY SONGS ON THE CARD".into(), "can be added".into(), Instant::now())); }
                }
                Do::Into(k) => if let Some(s) = nav.window.as_ref().map(|w| w.song) {
                    let r = lists.put(k, key(s as usize)); relist!(None); let n = lists::label(shelves.title(shelves.shelf(k)));
                    nav.say(match r { Some(true) => format!("added to {n}"), Some(false) => format!("taken out of {n}"), None => "this file name can't be in a playlist".into() });
                },
                Do::Put(i) => if let Some((k, &s)) = nav.adding.and_then(|a| shelves.playlist(a)).zip(order.get(i)) { if lists.put(k, key(s as usize)).is_none() { nav.say("this file name can't be in a playlist".into()); } relist!(None); },
                // the pick stays at its place, where the next song is now
                Do::Out(i) => if let Some((k, &s)) = shelves.playlist(nav.shelf).zip(order.get(i)) {
                    lists.put(k, key(s as usize)); relist!(None); (order, rows) = shown_of(&shelves, nav.shelf, sort); nav.settle(order.len()); nav.say(format!("taken out: {}", F.clean(&named(s as usize))));
                },
                Do::Delete(k) => { lists.remove(k); relist!(None); }
                Do::Named => {
                    let n = nav.naming.words.clone();
                    match nav.naming.why {
                        nav::Why::Rename(k) => { let was = shelves.lists[k].0.clone(); let k = lists.rename(k, &n); relist!(Some((was, format!("/{n}")))); nav.wheel = k; }
                        nav::Why::New => { let k = lists.add(&n); relist!(None); nav.shelf = shelves.shelf(k); (order, rows) = shown_of(&shelves, nav.shelf, sort); nav.settle(order.len()); }
                        nav::Why::Song(s) => { let k = lists.add(&n); let r = lists.put(k, key(s as usize)); relist!(None); told_of = Some((if r.is_some() { "ADDED TO" } else { "NOT ADDED TO" }.into(), lists::label(&n), Instant::now())); }
                    }
                }
                Do::Sort(n) => {
                    sort = (sort as i32 + n).rem_euclid(rank::SORTS.len() as i32) as usize;
                    (order, rows) = shown_of(&shelves, nav.shelf, sort); nav.settle(order.len());
                    sh.queue(shown_of(&shelves, shelves.from, sort).0, None);
                    let _ = std::fs::write(keep.join("sort"), rank::SORTS[sort].1);
                }
                Do::Shelf => {
                    (order, rows) = shown_of(&shelves, nav.shelf, sort); let p = sh.song.load(Relaxed); nav.song = order.iter().position(|&s| s == p).unwrap_or(0); nav.settle(order.len());
                    if nav.find.on { search(&mut nav, &order, &rows); }
                }
                Do::Find => search(&mut nav, &order, &rows),
                Do::Test(i) => if sh.test.swap(0, Relaxed) == 0 { asked = Some(i); mixer.ask(Ask::Port); } else { again = true; },
                Do::Stop => { asked = None; sh.test.store(0, Relaxed); sh.stage.store(0, Relaxed); }
                Do::Heard => sh.heard.store(true, Relaxed),
                Do::Tone(n) => { let t = sh.tone.load(Relaxed) as f32; sh.tone.store((t * if n > 0 { 1.0595 } else { 1.0 / 1.0595 }).round().clamp(20.0, 20000.0) as u32, Relaxed); }
                Do::Intro => {
                    // as at the first start: then the player comes
                    sh.playing.store(false, Relaxed);
                    let (s, z) = show_intro(&mut sc, kb, &mut board, &mut cv, accent(), &sh, &mixer, &mut vol, &mut mute); (open, zero, ready_at) = (Some(s), z, 0.0);
                    nav.go(Page::Player); (from, grow, shown, glide, turn) = (None, 0.0, None, None, None); slide.stop(); film.clear();
                    (drawn, ticked) = (Instant::now(), Instant::now());
                }
                Do::Mind(i) => { sh.mind.start(i); sh.playing.store(true, Relaxed); }
                Do::Songs => { sh.mind.kind.store(0, Relaxed); sh.playing.store(false, Relaxed); }
            }
            whole.tuned(&sh.set, sh.mode.load(Relaxed), sh.size.load(Relaxed));
        }
    }
    if end.0 > 0 { eprintln!("end: {} pictures, longest gap {:.0} ms", end.0, end.1 * 1000.0); }
    light.on(); lists.close(); radio.close();
    if last.is_some() || sh.playing.load(Relaxed) { last = Some(now_on(&sh, &songs, &shelves, last.take())); pen.close(last.as_ref().unwrap()); }
    let _ = std::fs::write(keep.join("settings"), sh.set.save());
    let _ = std::fs::write(keep.join("preset"), whole.save());
    let _ = std::fs::write(keep.join("folder"), shelves.name(shelves.from));
    let _ = std::fs::write(keep.join("mind"), sh.mind.save());
    let _ = std::fs::write(keep.join("look"), format!("{} {} {} {} {} {} {}", look_name(nav.look), sh.mode.load(Relaxed), sh.size.load(Relaxed), nav.tab, nav.test, sh.repeat.load(Relaxed), sh.shuffle.load(Relaxed) as u8));
    sh.stop.store(true, Relaxed);
    let _ = worker.join();
    drop(mixer);
    // left long ago: the volume is what was set since
    if !link::LINK.alone() { if let Some(v) = before { set_volume(v); } if mute != was_mute { set_mute(was_mute); } }
    cv.px.fill(BLACK); sc.show(&cv); link::LINK.home();
}
/// The looks in the file `look`. Older versions take a word they don't know for the ring, and so does this one.
fn look_name(l: looks::Look) -> &'static str { match l { looks::Look::Ring => "ring", looks::Look::Disc => "disc", looks::Look::Lines => "lines", looks::Look::Cover => "cover" } }
fn look_named(w: Option<&str>) -> looks::Look { nav::LOOKS.into_iter().find(|l| Some(look_name(*l)) == w).unwrap_or(looks::Look::Ring) }
/// What plays now, to go on with it another day. Endless music leaves the song and its place as they were.
fn now_on(sh: &player::Shared, songs: &player::Songs, shelves: &find::Shelves, old: Option<last::Last>) -> last::Last {
    let n = sh.song.load(Relaxed); let path = songs.get(n as usize).to_string(); let (at, long) = (sh.spot.load(Relaxed), sh.length.load(Relaxed));
    let next = songs.get(player::step(&sh.order.lock().unwrap(), n as i32, 1, songs.len() as i32) as usize).to_string();
    let l = last::Last { path, at, long, next, folder: shelves.name(shelves.from).to_string(), guest: None };
    match sh.guest.lock().unwrap().as_ref() {
        None => l,
        // the song of the library stays where it was
        Some(g) => { let (at, long) = old.filter(|o| o.path == l.path).map_or((0, 0), |o| (o.at, o.long)); last::Last { guest: Some(last::Guest { path: g.0.clone(), title: g.1.clone(), artist: g.2.clone(), at: l.at, long: l.long }), at, long, ..l } }
    }
}
/// The intro of the very first start. A key goes to the next scene, Esc to the logo; A, S and D are for the sound as always. Gives back the usual start, which goes on
/// from there, and when its clock began.
#[allow(clippy::too_many_arguments)]
fn show_intro(sc: &mut Screen, kb: i32, board: &mut keys::Board, cv: &mut Canvas, accent: gfx::Rgb, sh: &Arc<Shared>, mixer: &Mixer, vol: &mut u32, mute: &mut bool) -> (start::Start, Instant) {
    let mut i = intro::Intro::new(accent); let mut spec = spectrum::Spectrum::new(); let mut drawn = Instant::now(); let (mut n, mut gap) = (0, 0f32);
    let (zero, tap, stop) = (Arc::new(std::sync::Mutex::new(drawn)), Arc::new(spectrum::Tap::default()), Arc::new(std::sync::atomic::AtomicBool::new(false)));
    { let (z, t, s, h) = (zero.clone(), tap.clone(), stop.clone(), sh.clone()); std::thread::spawn(move || player::intro(&z, &t, &s, &h.mute)); }
    let mut sun = None::<(ui::Sign, Instant)>;
    let time = || zero.lock().unwrap().elapsed().as_secs_f32();
    loop {
        let t = time(); if i.over(t) || STOP.load(Relaxed) { break; }
        let dt = drawn.elapsed().as_secs_f32(); drawn = Instant::now(); if n > 0 { gap = gap.max(dt); } n += 1;
        spec.update(&tap, AHEAD, dt); i.draw(t, &spec, dt, cv);
        if let Some((_, m)) = mixer.got() { *mute = m; } sh.mute.store(*mute, Relaxed);
        sun = sun.filter(|s| s.1.elapsed().as_millis() < 1000); if let Some((s, _)) = sun { ui::sign(cv, ui::Ink { accent, part: 0.0, way: 0 }, s, ui::Where::Page); }
        sc.show(cv);
        let Some(k) = keys(kb, board, ((0.033 - drawn.elapsed().as_secs_f32()) * 1000.0).max(1.0) as i32, [-1; 3]) else { break };
        // volume and light belong to the launcher and skip nothing
        for (code, val) in k.into_iter().filter(|k| k.1 != 0 && !matches!(k.0, 113..=115 | 224 | 225)) {
            match code {
                30 => { if val == 1 { *mute = !*mute; mixer.ask(Ask::Mute(*mute)); sun = Some((ui::Sign::Volume(*vol, *mute), Instant::now())); } continue; }
                31 | 32 => { if *mute { *mute = false; mixer.ask(Ask::Mute(false)); } *vol = vol.saturating_add_signed(if code == 32 { 5 } else { -5 }).min(100); mixer.ask(Ask::Volume(*vol)); sun = Some((ui::Sign::Volume(*vol, false), Instant::now())); continue; }
                _ => if val != 1 { continue; },
            }
            let t = time(); let to = if code == 1 { i.skip(t) } else { i.next(t) };
            *zero.lock().unwrap() = Instant::now() - std::time::Duration::from_secs_f32(to);
        }
    }
    // the last chord may ring out, unless a key ended it
    let t = time(); if !(t >= intro::END) { stop.store(true, Relaxed); }
    eprintln!("intro: {n} pictures, longest gap {:.0} ms", gap * 1000.0);
    let (s, at) = i.done(t); (s, Instant::now() - std::time::Duration::from_secs_f32(at))
}
/// The spectrum at a part of its height, its past too.
fn low(s: &spectrum::Spectrum, k: f32) -> spectrum::Spectrum { let mut m = s.clone(); if k < 1.0 { for v in m.bars.iter_mut().chain(&mut m.fine).chain(&mut m.lines) { *v *= k; } m.bass *= k; m.kick *= k; m.caps.fill(1.0); } m }
/// The player with this spectrum.
fn stand(cv: &mut Canvas, top: &mut Canvas, forms: &mut looks::Looks, m: &spectrum::Spectrum, dt: f32, v: &ui::View) { forms.update(m, dt); ui::player(top, v); forms.draw(&mut cv.px, v.look, m); room(cv, v.look); cv.over(top); }
/// The highest waves of Lines end under the row of icons.
fn room(cv: &mut Canvas, l: looks::Look) { if l == looks::Look::Lines { cv.px[..(ui::WAVES * W) as usize].fill(BLACK); } }
/// The menu without its ring; the names come in from the right, 0 to 1.
#[allow(clippy::too_many_arguments)]
fn menu(cv: &mut Canvas, ink: ui::Ink, nav: &nav::Nav, now: status::Now, run: u8, come: f32, shelves: &find::Shelves, shelf: Option<usize>) { ui::menu(cv, ink, &nav.wheel(come, now.clock, now.battery, run, shelves, shelf)); }
/// The keys pressed, held or let go within `wait` milliseconds, as (code, 1, 2 or 0). None: the keyboard is gone.
/// `also`: what else may end the wait, -1 for nothing.
fn keys(kb: i32, board: &mut keys::Board, wait: i32, also: [i32; 3]) -> Option<Vec<(u16, i32)>> {
    let mut p = [kb, also[0], also[1], also[2], link::LINK.wait()].map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 });
    let mut b = [0u8; 24 * 64];
    // SAFETY: five valid pollfds, then a read into our buffer.
    unsafe { libc::poll(p.as_mut_ptr(), 5, wait); } if p[4].revents != 0 { link::LINK.heard(); } let p = p[0];
    if p.revents & (libc::POLLHUP | libc::POLLERR | libc::POLLNVAL) != 0 { return None; }
    if p.revents == 0 { return Some(vec![]); }
    // SAFETY: as above.
    let n = unsafe { libc::read(kb, b.as_mut_ptr().cast(), b.len()) }.max(0) as usize;
    let k = board.read(&b[..n]);
    // typed for the app in front
    Some(if link::LINK.behind() { vec![] } else { k })
}
#[allow(clippy::too_many_arguments)]
fn view(sh: &Shared, songs: &player::Songs, folders: &[String], tags: impl Fn(usize) -> (String, String, u32), volume: u32, mute: bool, kick: bool, tip: bool, look: looks::Look) -> ui::View {
    let n = sh.song.load(Relaxed) as usize;
    let (mut t, mut a, mut long) = tags(n);
    let mut folder = folders[n].clone();
    if let Some(g) = sh.guest.lock().unwrap().as_ref() { (t, a, long) = (g.1.clone(), g.2.clone(), 0); folder = "YouTube".into(); } let live = on_air(sh);
    if t.is_empty() { t = title(songs.get(n)).to_string(); }
    // its place in the list of the folder it plays from, shuffled or not
    let (number, count) = { let o = sh.list.lock().unwrap(); (o.iter().position(|&s| s as usize == n), o.len()) };
    // a song that left its playlist while it plays shows the place it had
    let number = number.or_else(|| sh.order.lock().unwrap().iter().position(|&s| s as usize == n)).map_or(1, |p| (p + 1).min(count.max(1)));
    let on = sh.mind.on();
    if let Some(i) = on { (t, a) = (mind::program(i).1.into(), "made right now, never repeats".into()); }
    ui::View { preset: false, sleep: sh.mind.timer.load(Relaxed) > 0, record: false, dj: None, repeat: sh.repeat.load(Relaxed) as u8, shuffle: sh.shuffle.load(Relaxed), title: F.clean(&t), artist: F.clean(&a), folder: F.clean(&folder), number, count, secs: sh.at.load(Relaxed) / 1000, length: if on.is_some() { 0 } else { match sh.length.load(Relaxed) { 0 => long, l => l } }, volume,
        playing: sh.playing.load(Relaxed), loading: sh.loading.load(Relaxed) && sh.playing.load(Relaxed), dead: sh.dead.load(Relaxed), kick, tip, hint: false, endless: on.is_some(), live, timer: sh.mind.timer.load(Relaxed), left: sh.mind.left.load(Relaxed), mute, look, accent: ACCENTS[sh.set.get(fx::Id::Accent) as usize % ACCENTS.len()].1, grow: 1.0, time: (0, 0), power: None, run: 0 }
}
/// A station is what plays now, or waits.
fn on_air(sh: &Shared) -> bool { sh.mind.on().is_none() && sh.guest.lock().unwrap().as_ref().is_some_and(|g| station::live(&g.0)) }
/// The look with the cover, on a bright, a dark and a busy picture, on drawn ones, and on the covers of these songs.
fn covers(v: &ui::View, songs: &[String], save: &dyn Fn(&Canvas, &str)) {
    let v = ui::View { look: looks::Look::Cover, kick: false, ..v.clone() }; let (mut c, mut top) = (Canvas::new(), Canvas::new());
    let make = |f: &dyn Fn(i32, i32) -> [i32; 3]| cover::Face::with((0..W * H).map(|n| f(n % W, n / W).map(|v| v.clamp(0, 255) as u8)).collect());
    let bright = make(&|x, y| { let d = (((x - 215) * (x - 215) + (y - 75) * (y - 75)) as f32).sqrt() as i32; if d < 48 { [255, 214, 90 + d] } else { [255 - y / 8, 250 - y / 5, 238 - y / 3] } });
    let dark = make(&|x, y| { let d = (((x - 100) * (x - 100) + (y - 150) * (y - 150)) as f32).sqrt() as i32; [34 - d / 9, 16 - d / 12, 52 - d / 6] });
    let busy = make(&|x, y| { let n = ((x / 5 * 7919 + y / 5 * 104_729) as u32).wrapping_mul(2_654_435_761); if (x / 9 + y / 7) % 3 == 0 { [255; 3] } else { [(n >> 24) as i32, (n >> 16 & 255) as i32, (n >> 8 & 255) as i32] } });
    let none = cover::Face::with(cover::drawn(&v.title));
    let long = ui::View { title: "VOCE NA MIRA JUMPSTYLE AND A VERY LONG NAME (Slowed + Reverb)".into(), artist: "Somebody feat. Everybody Else".into(), secs: 3725, length: 7384, volume: 100, ..v.clone() };
    let paused = ui::View { playing: false, ..v.clone() }; let on = ui::View { repeat: 2, shuffle: true, dj: Some(true), preset: true, sleep: true, ..v.clone() }; let mute = ui::View { mute: true, ..v.clone() };
    let mut one = |f: &cover::Face, v: &ui::View, k: u32, run: i32, n: &str| { f.paint(&mut c, &mut top, v, k, run); save(&c, n); };
    for (n, f) in [("bright", &bright), ("dark", &dark), ("busy", &busy), ("none", &none)] {
        one(f, &v, 256, 0, &format!("cover-{n}")); one(f, &v, 0, 0, &format!("cover-{n}-later")); one(f, &paused, 256, 0, &format!("cover-{n}-paused")); one(f, &long, 256, 0, &format!("cover-{n}-long")); one(f, &on, 256, 0, &format!("cover-{n}-icons")); one(f, &mute, 256, 0, &format!("cover-{n}-mute"));
    }
    one(&busy, &ui::View { mute: true, playing: false, ..v.clone() }, 0, 0, "cover-paused-mute-later"); one(&dark, &ui::View { secs: 0, loading: true, ..v.clone() }, 256, 7, "cover-loads"); one(&bright, &ui::View { dead: true, ..v.clone() }, 256, 0, "cover-dead");
    one(&bright, &ui::View { hint: true, ..v.clone() }, 256, 0, "cover-hint"); one(&bright, &ui::View { tip: true, ..v.clone() }, 256, 0, "cover-keys"); one(&none, &ui::View { title: "Focus".into(), artist: "made right now, never repeats".into(), endless: true, secs: 754, length: 0, timer: 30, left: 1440, ..v.clone() }, 256, 0, "cover-endless");
    for (n, k) in [("red", 0), ("blue", 2)] { let a = ACCENTS[k].1; one(&busy, &ui::View { accent: a, ..on.clone() }, 256, 0, &format!("cover-busy-{n}")); one(&bright, &ui::View { accent: a, ..on.clone() }, 256, 0, &format!("cover-bright-{n}")); }
    for i in 0..9 { one(&cover::Face::with(cover::drawn(&format!("song {i}"))), &v, 0, 0, &format!("cover-drawn-{i}")); }
    let i = ui::Ink { accent: v.accent, part: 0.0, way: 0 };
    bright.paint(&mut c, &mut top, &v, 256, 0); ui::dial(&mut c, i, &ui::Dial { text: "48", title: "SETAM (Slowed)".into(), count: 1028, no: false, out: 1.0 }, ui::under(&v)); save(&c, "cover-number"); busy.paint(&mut c, &mut top, &v, 256, 0); ui::sign(&mut c, i, ui::Sign::Light(60), ui::Where::Player(looks::Look::Cover)); save(&c, "cover-light");
    for (k, s) in songs.iter().enumerate() { let f = cover::Face::with(cover::load(&cover::Song { path: s.clone(), name: title(s).into() })); let v = ui::View { title: F.clean(title(s)), artist: String::new(), folder: F.clean(&folder(s)), ..v.clone() }; for (n, l) in [("", 256), ("-later", 0)] { f.paint(&mut c, &mut top, &v, l, 0); save(&c, &format!("cover-own-{k}{n}")); } }
}
/// Every screen as a picture, in the states of art/ui.py, to compare with its pictures.
/// songs: files whose own covers are shown too.
/// The start as a film, 60 pictures a second as raw rgb to the standard output, and its sound as f32 stereo into a file. `all`: with the intro of the very first start.
fn film(all: bool, sound: &str) {
    use std::io::Write; const FPS: f32 = 60.0; let accent = ACCENTS[3].1; let (dt, mut o) = (1.0 / FPS, std::io::BufWriter::new(std::io::stdout().lock()));
    let v = ui::View { preset: false, sleep: false, record: false, dj: Some(false), repeat: 0, shuffle: false, title: "Night Drive".into(), artist: "Sin Zero".into(), folder: "Sin Zero".into(), number: 1, count: 3, secs: 0, length: 139, volume: 45, playing: true, loading: false, dead: false, kick: false, hint: false, tip: false, endless: false, live: false, timer: 0, left: 0, mute: false, look: looks::Look::Ring, accent, grow: 1.0, time: (14, 22), power: Some((100, false)), run: 0 };
    let (tap, mut spec, mut s, mut pcm, mut n) = (spectrum::Tap::default(), spectrum::Spectrum::new(), intro::Sound::new(), Vec::<u8>::new(), 0usize); let (mut cv, mut top, mut forms) = (Canvas::new(), Canvas::new(), looks::Looks::default());
    // the logo has its place in the music of the intro: the short film begins there
    let zero = if all { 0.0 } else { intro::SCENES[6] + 0.12 }; let mut hear = |t: f32, tap: &spectrum::Tap| while (n as f32) < (t - zero) * 48000.0 + AHEAD as f32 { let at = zero + n as f32 / 48000.0; let mut y = if at < intro::QUIET { s.fill(at) } else { [[0.0; 2]; dsp::B] }; for e in y.iter_mut().flatten() { *e = dsp::level(*e); } tap.push(&y); pcm.extend(y.iter().flatten().flat_map(|e| e.to_le_bytes())); n += dsp::B; };
    let (mut start, mut at, mut t) = (start::Start::new(), 0.0, zero);
    if all { let mut i = intro::Intro::new(accent); let mut k = 0; while !i.over(k as f32 * dt) { t = k as f32 * dt; hear(t, &tap); spec.update(&tap, AHEAD, dt); i.draw(t, &spec, dt, &mut cv); let _ = o.write_all(cv.px.as_flattened()); k += 1; } t = k as f32 * dt; (start, at) = i.done(t); }
    let load = start::Load { ready_at: Some(0.3), progress: Some(1.0), look: start::Look::Ring }; let (began, mut from) = (at, None); let mut stood = 0.0;
    for k in 0.. {
        let c = began + k as f32 * dt; hear(t + k as f32 * dt, &tap); spec.update(&tap, AHEAD, dt); let (on, over) = (start.shows_player(c, &load), start.over(c, &load)); let a = *from.get_or_insert(if on { c - 0.033 } else { f32::MAX }); if a == f32::MAX { from = None; }
        let v = ui::View { grow: if over { 1.0 } else { 1.0 - (1.0 - ((c - a) / 0.4).clamp(0.0, 1.0)).powi(3) }, secs: stood as u32, ..v.clone() };
        if over { stand(&mut cv, &mut top, &mut forms, &low(&spec, start.rise(c, &load)), dt, &v); stood += dt; } else { if on { ui::player(&mut cv, &v); } start.draw(c, &load, &mut cv.px); }
        let _ = o.write_all(cv.px.as_flattened()); if stood > 1.6 { break; }
    }
    let _ = std::fs::write(sound, pcm);
}
fn shots(dir: &str, songs: &[String]) {
    use fx::Id; use looks::Look;
    let mut c = Canvas::new(); let s = fx::Sets::default(); let i = ui::Ink { accent: ACCENTS[3].1, part: 1.0, way: 0 };
    let save = |c: &Canvas, n: &str| shot(c, format!("{dir}/{n}.ppm"));
    let v = ui::View { preset: false, sleep: false, record: false, dj: Some(false), repeat: 0, shuffle: false, title: F.clean("KEYGEN FUNK (Slowed + Reverb)"), artist: "Prey".into(), folder: "phonk".into(), number: 486, count: 1028, secs: 52, length: 139, volume: 45, playing: true, loading: false, dead: false, kick: true, hint: false, tip: false, endless: false, live: false, timer: 0, left: 0, mute: false, look: Look::Ring, accent: i.accent, grow: 1.0, time: (14, 22), power: Some((76, false)), run: 0 };
    for (n, l) in [("ring", Look::Ring), ("disc", Look::Disc), ("lines", Look::Lines)] { ui::player(&mut c, &ui::View { look: l, ..v.clone() }); save(&c, n); }
    for (n, l) in [("ring", Look::Ring), ("disc", Look::Disc), ("lines", Look::Lines)] { for (r, s) in [(1, false), (2, true)] { ui::player(&mut c, &ui::View { look: l, repeat: r, shuffle: s, dj: Some(s), ..v.clone() }); save(&c, &format!("repeat-{r}-{n}")); } }
    for (n, held, ready, sp) in [("dj", false, true, 1.0), ("dj-back", true, true, -1.6), ("dj-loads", false, false, 1.0)] { let w = ui::View { record: true, dj: Some(true), ..v.clone() }; let mut t = Canvas::new(); ui::player(&mut t, &w); c.px.fill(BLACK); ui::record(&mut c, &ui::Spin { angle: 40.0, v: sp, held, ready, playing: true, secs: 52, length: 139, size: 1.0 }); c.over(&t); ui::label(&mut c, &ui::Spin { angle: 40.0, v: sp, held, ready, playing: true, secs: 52, length: 139, size: 1.0 }, i.accent); save(&c, n); }
    for k in 0..12 { ui::player(&mut c, &ui::View { kick: false, ..v.clone() }); let mut f = start::Fall::new(c.px.clone()); f.draw(k as f32 * 0.05, &mut c.px); save(&c, &format!("y-end-{k:02}")); }
    ui::player(&mut c, &ui::View { tip: true, ..v.clone() }); save(&c, "ring-keys");
    for (n, l) in [("bad-ring", Look::Ring), ("bad-disc", Look::Disc), ("bad-lines", Look::Lines)] { ui::player(&mut c, &ui::View { title: F.clean("CAN'T PLAY"), artist: "not a music file".into(), playing: false, kick: false, secs: 0, length: 0, look: l, ..v.clone() }); save(&c, n); }
    ui::player(&mut c, &ui::View { playing: false, kick: false, ..v.clone() }); save(&c, "bad-x-ring-paused");
    ui::player(&mut c, &ui::View { title: "VOCE NA MIRA JUMPSTYLE (Slowed)".into(), artist: "".into(), number: 990, playing: false, secs: 101, length: 163, kick: false, look: Look::Disc, ..v.clone() }); save(&c, "disc-paused");
    ui::player(&mut c, &ui::View { title: "Focus".into(), artist: "made right now, never repeats".into(), endless: true, secs: 754, length: 0, timer: 30, left: 1440, kick: false, ..v.clone() }); save(&c, "endless-ring");
    ui::player(&mut c, &ui::View { dead: true, loading: true, volume: 100, ..v.clone() }); save(&c, "x-dead");
    for (n, l) in [("x-mute-ring", Look::Ring), ("x-mute-disc", Look::Disc), ("x-mute-lines", Look::Lines)] { ui::player(&mut c, &ui::View { mute: true, look: l, ..v.clone() }); save(&c, n); }
    ui::player(&mut c, &ui::View { secs: 35999, length: 36000, title: "W".repeat(40), artist: "W".repeat(30), volume: 100, look: Look::Disc, ..v.clone() }); save(&c, "x-long");
    covers(&v, songs, &save);
    let r: Vec<(String, String)> = [("Unstoppable - Sia (Lyrics)", "96"), ("TheFatRat - Fly Away (Lyrics)", "95"), ("INFINITY FUNK (Super Slowed)", "94"), ("KEYGEN FUNK (Slowed + Reverb)", "93"), ("SETAM (Slowed)", "92"), ("夜に駆ける and a very long name after it", "91"), ("Last one", "...")].map(|(a, b)| (a.into(), b.into())).into();
    ui::songs(&mut c, i, &ui::Songs { sort: "Best sound", rows: &r, pick: 2, playing: Some(3), checked: 9, artist: "Prey", folder: "phonk", shelf: "phonk", kind: ui::Kind::Folder, said: None, find: None, out: false, tops: &|_| String::new() }); save(&c, "songs");
    ui::songs(&mut c, i, &ui::Songs { sort: "Most dynamic", rows: &r, pick: 6, playing: None, checked: 3, artist: "", folder: "phonk", shelf: "phonk", kind: ui::Kind::Folder, said: None, find: None, out: false, tops: &|_| String::new() }); save(&c, "x-songs-end");
    ui::songs(&mut c, i, &ui::Songs { sort: "Album order", rows: &r, pick: 0, playing: Some(1), checked: 9, artist: "", folder: "", shelf: "phonk", kind: ui::Kind::Folder, said: None, find: None, out: true, tops: &|_| String::new() }); save(&c, "songs-out");
    for (k, x) in [(Id::Warm, 50), (Id::Bass, 6), (Id::Treble, 2), (Id::Shine, 20), (Id::Width, 120), (Id::Cross, 30), (Id::Preset, 2), (Id::Speed, 90), (Id::Pitch, -3), (Id::Link, 0), (Id::Night, 40), (Id::Even, 1), (Id::Gain, 3)] { s.put(k as usize, x); }
    for (n, t, k) in [("set-3d", 0, Id::Amount), ("set-eq", 1, Id::E8k), ("set-preset", 1, Id::Preset), ("set-tone", 2, Id::Warm), ("set-speed", 3, Id::Pitch), ("set-ears", 4, Id::Width), ("set-level", 5, Id::Gain), ("set-screen", 6, Id::Bright), ("set-accent", 6, Id::Accent), ("set-off", 6, Id::Dark), ("set-wire", 6, Id::Wire), ("set-stay", 6, Id::Stay), ("set-blend", 7, Id::Blend), ("set-trim", 7, Id::Trim)] { ui::settings(&mut c, i, &s, &mind::Mix::default(), t, k as usize, 2, 1, if t == 6 { "menu" } else { "audio" }); save(&c, n); }
    for (n, s, on) in [("headset-plug", wire::Setup::show(0, [0; 3], None, ""), false), ("headset-middle", wire::Setup::show(0, [0; 3], None, ""), true), ("headset-other", wire::Setup::show(0, [0; 3], None, "Trying the other kind of plug"), true), ("headset-half", wire::Setup::show(1, [0, 15755, 0], Some(1), ""), true), ("headset-same", wire::Setup::show(2, [0, 15755, 0], None, "Same as one before. Try the other one"), true), ("headset-done", wire::Setup::show(3, [15310, 15755, 12010], None, ""), true), ("headset-one", wire::Setup::show(3, [0, 15755, 0], None, ""), true)] { ui::headset(&mut c, i, Some(&s), on); save(&c, n); }
    { let mut e = ear::Ear::new(4); ui::ear(&mut c, i, &e, false); save(&c, "ear-quiet"); ui::ear(&mut c, i, &e, true); save(&c, "ear-start"); e.key(28, true); ui::ear(&mut c, i, &e, true); save(&c, "ear-a"); e.key(48, true); ui::ear(&mut c, i, &e, true); save(&c, "ear-b"); for _ in 0..7 { e.key(48, true); e.key(28, true); } e.key(48, true); ui::ear(&mut c, i, &e, true); save(&c, "ear-last"); e.key(28, true); ui::ear(&mut c, i, &e, true); save(&c, "ear-check"); while !e.done() { e.key(48, true); e.key(28, true); } ui::ear(&mut c, i, &e, true); save(&c, "ear-done"); let mut e = ear::Ear::new(4); e.key(28, true); while !e.done() { e.key(48, true); e.key(49, true); } ui::ear(&mut c, i, &e, true); save(&c, "ear-flat"); }
    let mut p = phones::Phones::default(); p.open(); ui::phones(&mut c, i, &p); save(&c, "phones"); p.key(34); ui::phones(&mut c, i, &p); save(&c, "phones-find"); for k in [31, 24, 49, 21, 57, 17, 35] { p.key(k); } ui::phones(&mut c, i, &p); save(&c, "phones-typed"); p.key(108); p.key(108); p.key(28); ui::phones(&mut c, i, &p); save(&c, "phones-on"); p.key(1); ui::phones(&mut c, i, &p); save(&c, "phones-used"); p.key(34); for k in [44, 44, 16] { p.key(k); } ui::phones(&mut c, i, &p); save(&c, "phones-none");
    let t = |pick, on, hz, stage| ui::Testing { pick, on, hz, stage, low: 24, high: 17800, speaker: pick == 1, loud: pick != 3 };
    for (n, t) in [("tests", t(1, false, 0, 0)), ("test-sweep", t(1, true, 1240, 0)), ("test-hearing", t(0, true, 0, 0)), ("test-result", t(0, false, 0, 2)), ("test-result-speaker", ui::Testing { low: 0, speaker: true, ..t(0, false, 0, 2) }), ("test-bass-speaker", ui::Testing { speaker: true, ..t(3, true, 420, 0) })] { ui::tests(&mut c, i, &t); save(&c, n); }
    let m = mind::Mix::default(); m.load(&["60 6 0 3 0 0 0 0 2 6 3 1"; 6].join(";")); m.kind.store(2, Relaxed); m.timer.store(30, Relaxed); m.left.store(1440, Relaxed);
    let still = ui::Slide::default(); ui::mind(&mut c, i, &m, 8, &still, true); save(&c, "endless"); ui::mind(&mut c, i, &m, 1, &still, true); save(&c, "endless-program"); ui::mind(&mut c, i, &m, mind::ROWS - 1, &still, false); save(&c, "endless-timer");
    ui::help(&mut c, i); save(&c, "help"); ui::credits(&mut c, i, false); save(&c, "credits"); ui::credits(&mut c, i, true); save(&c, "credits-coin"); ui::player(&mut c, &ui::View { hint: true, ..v.clone() }); ui::sign(&mut c, i, ui::Sign::Light(60), ui::Where::Player(Look::Ring)); save(&c, "x-light");
    let mut l = looks::Looks::new(); l.update(&spectrum::Spectrum::new(), 0.03);
    for (n, wheel, b) in [("menu", 3, (76, false)), ("menu-low", 0, (12, false)), ("menu-charging", 4, (50, true)), ("menu-radio", 2, (76, false)), ("menu-last", 6, (76, false)), ("menu-folder", 10, (76, false)), ("menu-songs", 21, (76, false))] { let mut nav = nav::Nav::default(); (nav.folder, nav.wheel) = (wheel / 10, wheel % 10); menu(&mut c, i, &nav, status::Now { clock: (14, 22), battery: Some(b), charging: b.1 }, 8 * b.1 as u8, 1.0, &find::Shelves::new(&["phonk", "phonk", "nightcore"], ""), Some(1)); l.ring_at(&mut c.px, ui::HUB.0, ui::HUB.1); save(&c, n); }
    ui::settings(&mut c, i, &s, &mind::Mix::default(), 0, ui::SIZE, 2, 1, "audio"); save(&c, "set-size"); ui::player(&mut c, &ui::View { hint: true, look: Look::Lines, ..v.clone() }); save(&c, "x-hint-lines");
    shot_lists(&mut c, i, &v, &r, &save, &mut l);
    shot_radio(&mut c, i, &v, &save);
    assert!(F.j10.width("Type your password, then reopen Sin Zero.") < 304); for (n, s, f) in [("locked", (13, 0), true), ("locked-one", (1, 0), false), ("locked-folder", (0, 2), true)] { ui::locked(&mut c, i, s, f); save(&c, n); }
    ui::empty(&mut c, i); save(&c, "x-empty"); c.px.fill(BLACK); ui::loading(&mut c, 0.42); save(&c, "x-loading");
}
/// The radio: its page, and a station on the player in each look.
fn shot_radio(c: &mut Canvas, i: ui::Ink, v: &ui::View, save: &dyn Fn(&Canvas, &str)) {
    let st = |n: &str, land: &str, about: &str| station::Station { id: n.into(), name: n.into(), url: format!("http://x.org/{n}"), land: land.into(), about: about.into() }; let i = ui::Ink { part: 0.0, ..i };
    let saved = vec![st("Groove Salad", "USA", "ambient, chillout, downtempo - MP3 128"), st("ICRT 台北國際社區廣播電台", "Taiwan", "pop - AAC 64")];
    let hot = vec![st("Classic Vinyl HD", "USA", "1930, 1940, 1950, 1960 - MP3 320"), st("A station with a very long name that goes on and on", "Bosnia and Herzegovina", "pop, rock, news, talk, and many more words about what it plays - AAC+ 64"), st("Radio Paradise", "UK", "rock - FLAC 900"), st("FIP", "", "")];
    let found = vec![st("Jazz24", "USA", "jazz - MP3 128"), saved[0].clone(), st("Radio Swiss Jazz", "Switzerland", "jazz, swing, soul - AAC 192"), st("Jazz FM", "Romania", "jazz - MP3 128"), st("Smooth Jazz Florida", "USA", "smooth jazz - MP3 320")];
    let show = |w: &str, f: Option<Vec<station::Station>>, wrong: bool, pick: usize| station::Radio::show(saved.clone(), hot.clone(), w, f, wrong, pick);
    for (n, r, plays) in [("radio-saved", show("", None, false, 0), ""), ("radio-popular", show("", None, false, 3), "http://x.org/ICRT 台北國際社區廣播電台"), ("radio-end", show("", None, false, 5), ""), ("radio-typed", show("jazz ", None, false, 1), ""), ("radio-found", show("jazz", Some(found.clone()), false, 2), "http://x.org/Groove Salad"), ("radio-long", show("mmmmmmmmmmwwwwwwwwwwmmmmmmmmmmwwwwwwwwww", Some(found.clone()), false, 0), ""), ("radio-nothing", show("qqqq", Some(vec![]), false, 0), ""), ("radio-no-network", station::Radio::show(vec![], vec![], "", None, true, 0), ""), ("radio-no-network-saved", station::Radio::show(saved.clone(), vec![], "", None, true, 1), "")] { ui::radio(c, i, &r, plays); save(c, n); }
    let v = ui::View { live: true, title: "Groove Salad".into(), artist: "State Azure - Morning Mist".into(), folder: "Radio".into(), number: 2, count: 6, secs: 0, length: 0, dj: None, kick: false, ..v.clone() }; let face = cover::Face::with(cover::drawn("Groove Salad")); let mut top = Canvas::new();
    for look in nav::LOOKS { for (n, v) in [("", ui::View { ..v.clone() }), ("-paused", ui::View { playing: false, artist: "USA".into(), ..v.clone() }), ("-loads", ui::View { loading: true, artist: "no network, trying".into(), ..v.clone() }), ("-long", ui::View { title: "Groove Salad: a nicely chilled plate of ambient beats".into(), artist: "Somebody feat. Everybody Else - A Very Long Song (Slowed)".into(), preset: true, sleep: true, volume: 100, ..v.clone() }), ("-gone", ui::View { playing: false, artist: "no sound, press Q".into(), ..v.clone() }), ("-keys", ui::View { tip: true, ..v.clone() })] {
        let v = ui::View { look, ..v }; if look == looks::Look::Cover { face.paint(c, &mut top, &v, 256, 0); } else { ui::player(c, &v); } save(c, &format!("live-{look:?}{n}").to_lowercase());
    } }
}
/// The playlists: the menu, a new name, the songs, and the window over the player.
fn shot_lists(c: &mut Canvas, i: ui::Ink, v: &ui::View, r: &[(String, String)], save: &dyn Fn(&Canvas, &str), l: &mut looks::Looks) {
    let shelves = find::Shelves::new(&["phonk", "phonk", "nightcore"], "").with([("chill", 2), ("night drive with friends", 1), ("training", 3)].map(|(n, k)| (format!("/{n}"), (0..k).collect())).into(), vec![], "/chill");
    for (n, folder, wheel) in [("lists-menu", nav::SHELF, 1), ("lists-menu-all", nav::SHELF, 0), ("lists-wheel", nav::LISTS, 0), ("lists-wheel-long", nav::LISTS, 1), ("lists-wheel-new", nav::LISTS, 3), ("lists-delete", nav::LISTS, 0)] {
        let mut nav = nav::Nav::default(); (nav.folder, nav.wheel) = (folder, wheel); menu(c, ui::Ink { part: 0.0, ..i }, &nav, status::Now { clock: (14, 22), battery: Some((76, false)), charging: false }, 0, 1.0, &shelves, Some(shelves.on(0))); l.ring_at(&mut c.px, ui::HUB.0, ui::HUB.1); if n == "lists-delete" { ui::question(c, i, "CHILL"); } save(c, n);
    }
    let i = ui::Ink { part: 0.0, ..i }; let name = |words, song, rename, wrong| ui::Naming { words, song, rename, wrong };
    for (n, w) in [("lists-name", name("", "", false, "")), ("lists-name-typed", name("night drive ", "KEYGEN FUNK (Slowed + Reverb)", false, "")), ("lists-name-long", name("mmmmmmmmmmmmwwwwwwwwwwww", "", true, "")), ("lists-name-taken", name("chill", "", false, "there is one with this name"))] { ui::naming(c, i, &w); save(c, n); }
    let page = ui::Songs { kind: ui::Kind::List, said: None, sort: "As added", rows: r, pick: 1, playing: Some(3), checked: 9, artist: "TheFatRat", folder: "phonk", shelf: "night drive with friends", find: None, out: false, tops: &|_| "phonk".into() };
    for (n, s) in [("lists-songs", ui::Songs { ..page }), ("lists-songs-wide", ui::Songs { sort: "Most dynamic", shelf: "chill", ..page }), ("lists-songs-ask", ui::Songs { said: Some("DEL again = take it out"), ..page }), ("lists-songs-said", ui::Songs { said: Some("taken out: TheFatRat - Fly Away (Lyrics) and more of it"), ..page }), ("lists-songs-empty", ui::Songs { rows: &[], pick: 0, playing: None, checked: 0, out: true, shelf: "chill", ..page }), ("lists-songs-out", ui::Songs { pick: 0, out: true, ..page })] { ui::songs(c, i, &s); save(c, n); }
    let mut f = find::Find::default(); f.on = true; f.fill(r.iter().map(|r| find::Entry::new(&r.0, "", "")).collect(), 1); let has = |i: usize| i % 2 == 1;
    for (n, to, w, p) in [("lists-add", "CHILL", "", 1), ("lists-add-long", "NIGHT DRIVE WITH FRIENDS", "", 2), ("lists-add-found", "CHILL", "funk", 0)] { for k in w.chars() { f.key(Some(k), 0); } f.pick = p; ui::songs(c, i, &ui::Songs { kind: ui::Kind::Adding(to, &has), shelf: "", find: Some(&f), ..page }); save(c, n); }
    let l: Vec<(String, usize, bool)> = [("CHILL", 12, false), ("NIGHT DRIVE WITH FRIENDS", 1028, true), ("TRAINING", 3, false), ("WWWWWWWWWWWWWWWWWWWWWWWW", 7, true)].map(|l| (l.0.into(), l.1, l.2)).into();
    for (n, look, pick, said) in [("lists-window", looks::Look::Ring, 0, None), ("lists-window-in", looks::Look::Disc, 1, Some("added to NIGHT DRIVE WITH FRIENDS")), ("lists-window-new", looks::Look::Lines, 4, None), ("lists-window-out", looks::Look::Ring, 3, None)] { ui::player(c, &ui::View { look, ..v.clone() }); ui::window(c, i, &ui::Window { song: &v.title, lists: &l, pick, said }); save(c, n); }
    ui::player(c, &ui::View { title: "ONLY SONGS ON THE CARD".into(), artist: "can be added".into(), endless: true, length: 0, ..v.clone() }); save(c, "lists-no"); for look in [looks::Look::Disc, looks::Look::Lines] { ui::player(c, &ui::View { tip: true, look, ..v.clone() }); save(c, &format!("keys-{look:?}").to_lowercase()); }
}

#[cfg(test)]
mod tests {
    use super::*;
    static SHELVES: std::sync::LazyLock<find::Shelves> = std::sync::LazyLock::new(|| find::Shelves::new(&["b", "b", "a", "b", ""], ""));
    #[test]
    fn keys_do_what_is_printed_on_them() {
        let (set, mind) = (fx::Sets::default(), mind::Mix::default()); let now = nav::Now { deck: true, spins: false, set: &set, mind: &mind, songs: 9, queue: 9, shelves: &SHELVES, shelf: 1, test: false, done: false, mode: 1, bright: 75 };
        let mut n = nav::Nav::default();
        assert_eq!([16, 17, 18, 30, 31, 32, 22, 23, 28, 33, 44, 46, 0].map(|k| n.key(k, false, &now)), [Do::Play, Do::Skip(-1), Do::Skip(1), Do::Mute, Do::Volume(-1), Do::Volume(1), Do::Light(-1), Do::Light(1), Do::Play, Do::Volume(1), Do::Seek(-10), Do::Seek(10), Do::Nothing]);
        // S is quieter on the 3D tab too, and the size is a setting
        n.key(15, false, &now); n.up(15, &now); assert!(n.page == Page::Menu); for k in [45, 45, 45, 28, 45, 28] { n.key(k, false, &now); } assert!(n.page == Page::Settings && n.tab == 0 && n.key(31, false, &now) == Do::Volume(-1)); n.key(33, false, &now); assert!(n.pick() == ui::SIZE && n.key(46, false, &now) == Do::Size(1));
        n.key(38, false, &now); assert!(n.page == Page::Songs && n.shelf == 1); n.key(35, false, &now); assert!(n.page == Page::Help); n.key(37, false, &now); assert!(n.page == Page::Player);
    }
    #[test]
    fn enter_on_a_slider_starts_the_own_mix() {
        let (set, mind) = (fx::Sets::default(), mind::Mix::default()); mind.load(""); let now = nav::Now { deck: true, spins: false, set: &set, mind: &mind, songs: 9, queue: 9, shelves: &SHELVES, shelf: 1, test: false, done: false, mode: 1, bright: 75 };
        let mut n = nav::Nav::default(); n.key(50, false, &now); n.key(108, false, &now); n.key(108, false, &now);
        // nothing is up: nothing starts. A slider alone starts nothing either
        assert_eq!(n.key(28, false, &now), nav::Do::Nothing); assert_eq!(n.key(106, false, &now), nav::Do::Nothing); assert!(mind.on().is_none() && !mind.empty());
        assert_eq!(n.key(28, false, &now), nav::Do::Mind(mind::OWN)); mind.start(mind::OWN); assert_eq!(n.key(28, false, &now), nav::Do::Songs); mind.start(2); assert_eq!(n.key(28, false, &now), nav::Do::Nothing);
    }
    #[test]
    fn the_first_row_of_a_folder_leads_out() {
        let (set, mind) = (fx::Sets::default(), mind::Mix::default()); let now = nav::Now { deck: true, spins: false, set: &set, mind: &mind, songs: 3, queue: 3, shelves: &SHELVES, shelf: 1, test: false, done: false, mode: 1, bright: 75 };
        let mut n = nav::Nav::default(); let at = |n: &mut nav::Nav, k: u16| { n.key(k, false, &now); (n.out(), n.at()) };
        assert_eq!(at(&mut n, 38), (false, Some(0))); assert_eq!([103, 103, 103, 108, 108, 108, 103].map(|k| at(&mut n, k)), [(true, None), (false, Some(2)), (false, Some(1)), (false, Some(2)), (true, None), (false, Some(0)), (true, None)]);
        // the search and another order leave it, the next opening too; ENTER goes back like Esc
        assert_eq!(at(&mut n, 34), (false, None)); n.key(1, false, &now); n.up(1, &now); assert_eq!(at(&mut n, 103), (true, None)); assert_eq!(at(&mut n, 106), (false, Some(0))); at(&mut n, 103);
        assert!(n.key(28, false, &now) == nav::Do::Nothing && n.page == Page::Menu && n.folder == nav::SHELF && n.wheel == 2 && !n.out()); at(&mut n, 38); assert_eq!(n.at(), Some(0));
    }
    #[test]
    fn enter_on_the_sliders_is_the_own_mix() {
        let (set, mind) = (fx::Sets::default(), mind::Mix::default()); mind.load(""); let now = nav::Now { deck: true, spins: false, set: &set, mind: &mind, songs: 9, queue: 9, shelves: &SHELVES, shelf: 1, test: false, done: false, mode: 1, bright: 75 };
        let mut n = nav::Nav::default(); n.key(50, false, &now); n.key(108, false, &now); n.tick(9.0, &set, false); assert!(!n.slide.none());
        // all off, and the pulse alone makes no sound: a word instead
        assert_eq!(n.key(28, false, &now), nav::Do::Nothing); assert!(n.slide.none() && n.moving()); n.key(106, false, &now); assert!(!n.slide.none()); assert_eq!(n.key(28, false, &now), nav::Do::Nothing); assert!(n.slide.none());
        n.tick(2.0, &set, false); assert!(!n.slide.none()); n.tick(0.1, &set, false); assert!(!n.moving());
        // moving a slider starts nothing, ENTER does
        n.key(108, false, &now); assert_eq!(n.key(106, false, &now), nav::Do::Nothing); assert_eq!(n.key(28, false, &now), nav::Do::Mind(mind::OWN)); mind.start(mind::OWN);
        for r in mind::PROGRAMS.len()..mind::ROWS { assert!(ui::silent(&mind, r).is_none(), "{r}"); }
        assert_eq!(n.key(28, false, &now), nav::Do::Songs); mind.start(1); assert_eq!(n.key(28, false, &now), nav::Do::Nothing); assert!(!n.slide.none());
    }
    #[test]
    fn endless_is_a_list_below_its_programs() {
        let (set, mind) = (fx::Sets::default(), mind::Mix::default()); mind.load(""); let now = nav::Now { deck: true, spins: false, set: &set, mind: &mind, songs: 9, queue: 9, shelves: &SHELVES, shelf: 1, test: false, done: false, mode: 1, bright: 75 };
        let p = mind::PROGRAMS.len(); let mut seen: Vec<_> = (p..mind::ROWS).map(ui::line).collect(); seen.sort(); assert_eq!(seen, (p..mind::ROWS).collect::<Vec<_>>());
        // each program moves something that is seen without scrolling
        let top = || (p..p + 5).map(|r| mind.row(ui::line(r)).1).collect::<Vec<_>>(); let songs = top(); for i in 0..p { mind.start(i); assert_ne!(top(), songs, "{i}"); } mind.kind.store(0, Relaxed);
        let mut n = nav::Nav::default(); n.key(50, false, &now); n.key(106, false, &now); assert_eq!((n.page, n.row), (Page::Endless, 1)); assert!(matches!(n.key(28, false, &now), nav::Do::Mind(1)) && n.slide.busy()); mind.start(1);
        // down to the first slider, change it, ENTER does nothing there, up is back on the same program
        n.key(103, false, &now); assert_eq!(n.row, 1); n.key(108, false, &now); assert_eq!(n.row, p); assert!(ui::silent(&mind, ui::line(p)).is_some()); let was = mind.row(ui::line(p)).1; n.key(106, false, &now); assert_eq!(mind.row(ui::line(p)).1, was); n.key(108, false, &now); let p1 = ui::line(p + 1); let was = mind.row(p1).1; n.key(106, false, &now); assert_ne!(mind.row(p1).1, was); assert!(matches!(n.key(28, false, &now), nav::Do::Nothing));
        n.key(19, false, &now); assert_eq!(mind.row(p1).1, was); n.key(103, false, &now); n.key(103, false, &now); assert_eq!(n.row, 1); for _ in 0..40 { n.key(108, true, &now); } assert_eq!(n.row, mind::ROWS - 1);
        n.tick(1.0, &set, false); assert!(!n.slide.busy());
    }
    #[test]
    fn what_does_nothing_is_not_changed() {
        let (set, mind) = (fx::Sets::default(), mind::Mix::default()); mind.load(""); let now = |mode| nav::Now { deck: true, spins: false, set: &set, mind: &mind, songs: 9, queue: 9, shelves: &SHELVES, shelf: 1, test: false, done: false, mode, bright: 75 };
        let mut n = nav::Nav::default(); n.page = Page::Settings;
        for (tab, id, mode, works) in [(0, ui::SIZE, 0, false), (0, ui::SIZE, 1, true), (0, fx::Id::Echo as usize, 0, false), (0, fx::Id::Echo as usize, 1, true), (0, fx::Id::Spin as usize, 1, false), (0, fx::Id::Way as usize, 2, true), (4, fx::Id::Cross as usize, 2, false), (4, fx::Id::Cross as usize, 0, true), (4, fx::Id::Width as usize, 0, true)] {
            n.tab = tab; for _ in 0..20 { if n.pick() == id { break; } n.key(108, false, &now(mode)); } assert_eq!(n.pick(), id);
            let was = set.save(); let d = n.key(106, false, &now(mode)); assert_eq!(d != Do::Nothing || set.save() != was, works, "{id} in {mode}");
        }
        assert!(ui::unused(&mind, 0, fx::Id::Speed as usize).is_none()); for r in p0()..mind::ROWS { assert!(ui::silent(&mind, r).is_none(), "{r} with the songs"); }
        mind.start(3); assert!(ui::unused(&mind, 0, fx::Id::Speed as usize).is_some()); let idle = |m: &mind::Mix| (p0()..mind::ROWS).filter(|r| ui::silent(m, *r).is_some()).count(); assert_eq!(idle(&mind), 4); mind.start(2); assert_eq!(idle(&mind), 2); mind.step(p0(), 1); assert_eq!(idle(&mind), 1);
        fn p0() -> usize { mind::PROGRAMS.len() }
    }
    #[test]
    fn while_searching_keys_only_type() {
        let (set, mind) = (fx::Sets::default(), mind::Mix::default()); let now = nav::Now { deck: true, spins: false, set: &set, mind: &mind, songs: 3, queue: 3, shelves: &SHELVES, shelf: 1, test: false, done: false, mode: 1, bright: 75 };
        let fill = |n: &mut nav::Nav| n.find.fill(["Sweet Home", "Kites", "Home"].iter().map(|t| find::Entry::new(t, "", "")).collect(), n.song);
        let mut n = nav::Nav::default(); assert_eq!(n.key(38, false, &now), Do::Shelf); n.song = 1; assert_eq!(n.key(34, false, &now), Do::Find); fill(&mut n); assert!(n.typing() && n.at() == Some(1));
        // H, O, M, E are help, screen off, ENDLESS and next elsewhere; a held letter comes once
        for k in [35, 24, 50, 18, 57] { assert_eq!(n.key(k, false, &now), Do::Nothing); assert_eq!(n.key(k, true, &now), Do::Nothing); } assert!(n.typing() && !n.dark && n.find.words == "home " && n.at() == Some(2));
        n.key(108, false, &now); assert_eq!(n.at(), Some(0)); for k in [2, 30, 31, 32] { assert_eq!(n.key(k, false, &now), Do::Nothing); } assert_eq!(n.find.words, "home 1asd"); assert_eq!((n.at(), n.key(28, false, &now)), (None, Do::Nothing));
        // Esc: the whole list, on the song from before
        n.key(1, false, &now); n.up(1, &now); assert!(n.page == Page::Songs && !n.typing() && n.at() == Some(1));
        n.key(34, false, &now); fill(&mut n); n.key(37, false, &now); assert_eq!(n.key(28, false, &now), Do::Pick(1)); assert!(n.page == Page::Player && !n.typing());
        // from the folders: in all songs, and Esc goes back to the same folder
        n.key(15, false, &now); n.up(15, &now); n.wheel = 0; n.key(28, false, &now); n.wheel = 2; assert_eq!(n.key(34, false, &now), Do::Shelf); assert!(n.typing() && n.shelf == 0); n.key(1, false, &now); n.up(1, &now); assert_eq!((n.page, n.folder, n.wheel), (Page::Menu, nav::SHELF, 2));
        assert_eq!([2u16, 11, 16, 25, 30, 38, 44, 50, 57, 1, 12, 15, 26, 28, 43, 51, 103].map(keys::letter), [Some('1'), Some('0'), Some('q'), Some('p'), Some('a'), Some('l'), Some('z'), Some('m'), Some(' '), None, None, None, None, None, None, None, None]);
    }
    #[test]
    fn esc_steps_back_when_short_and_the_dark_wakes() {
        let (set, mind) = (fx::Sets::default(), mind::Mix::default()); let now = nav::Now { deck: true, spins: false, set: &set, mind: &mind, songs: 9, queue: 9, shelves: &SHELVES, shelf: 1, test: false, done: false, mode: 1, bright: 75 };
        let mut n = nav::Nav::default(); n.key(50, false, &now); n.key(1, false, &now); assert!(n.leaving() && n.page == Page::Endless); n.tick(0.1, &set, false); n.up(1, &now); assert!(!n.leaving() && n.page == Page::Player && !n.hint());
        n.key(1, false, &now); n.up(1, &now); assert!(n.hint()); n.key(50, false, &now); n.key(1, false, &now); n.tick(0.7, &set, false); n.up(1, &now); assert!(n.page == Page::Player); n.key(1, false, &now); n.tick(0.7, &set, false); n.up(1, &now); assert!(n.page == Page::Player); n.key(50, false, &now);
        n.key(24, false, &now); assert!(n.dark); n.key(1, false, &now); assert!(!n.dark && !n.leaving() && n.page == Page::Endless); n.key(24, false, &now); n.key(0, false, &now); assert!(!n.dark);
    }
    #[test]
    fn v_changes_the_look_like_b() {
        let (set, mind) = (fx::Sets::default(), mind::Mix::default()); let now = nav::Now { deck: true, spins: false, set: &set, mind: &mind, songs: 9, queue: 9, shelves: &SHELVES, shelf: 1, test: false, done: false, mode: 1, bright: 75 };
        // all four, one after the other, and around
        let mut n = nav::Nav::default(); let mut all = vec![n.look]; for k in [48, 47, 48, 47] { n.key(k, false, &now); all.push(n.look); } { use looks::Look::*; assert_eq!(all, [Ring, Disc, Lines, Cover, Ring]); }
        // while the record turns there is only the record
        n.look = looks::Look::Cover; n.key(48, false, &nav::Now { spins: true, deck: true, set: &set, mind: &mind, songs: 9, queue: 9, shelves: &SHELVES, shelf: 1, test: false, done: false, mode: 1, bright: 75 }); assert!(n.look == looks::Look::Cover);
        // plain and Sym; Fn gives V the plain code
        for v in [47, 90] { let (mut a, mut b) = (nav::Nav::default(), nav::Nav::default()); for _ in 0..5 { a.key(keys::plain(v), false, &now); b.key(48, false, &now); assert!(a.look == b.look); } }
    }
    #[test]
    fn digits_are_the_number_of_a_song() {
        let (set, mind) = (fx::Sets::default(), mind::Mix::default()); let now = |songs, queue| nav::Now { deck: true, spins: false, set: &set, mind: &mind, songs, queue, shelves: &SHELVES, shelf: 1, test: false, done: false, mode: 1, bright: 75 };
        let digits = |n: &mut nav::Nav, q: usize, t: &str| t.bytes().map(|b| n.key(if b == b'0' { 11 } else { b as u16 - 47 }, false, &now(q, q))).collect::<Vec<_>>();
        let mut n = nav::Nav::default(); let on = |n: &nav::Nav| (n.dial.text().to_string(), n.dial.open());
        // no digit can follow: at once. More digits right behind it are no new number
        assert_eq!(digits(&mut n, 9, "4"), [Do::Jump(3)]); assert!(!n.dial.open() && n.dial.out() > Some(0.0)); assert_eq!(digits(&mut n, 9, "5"), [Do::Nothing]); n.tick(0.7, &set, false); assert_eq!(n.dial.out(), None);
        assert_eq!(digits(&mut n, 62, "1234"), [Do::Nothing, Do::Jump(11), Do::Nothing, Do::Nothing]); n.tick(0.7, &set, false); assert_eq!(digits(&mut n, 1, "1"), [Do::Jump(0)]); n.tick(0.7, &set, false);
        // too big, and a 0 first, are not taken
        assert_eq!(digits(&mut n, 62, "0"), [Do::Nothing]); assert_eq!(on(&n), ("".into(), true)); assert!(n.dial.no()); digits(&mut n, 62, "69"); assert_eq!(on(&n), ("6".into(), true)); assert!(n.dial.no());
        // ENTER by habit after it was taken at once does not pause
        digits(&mut n, 62, "2"); n.dial = nav::Dial::default(); assert_eq!(digits(&mut n, 62, "23")[1], Do::Jump(22)); assert_eq!(n.key(28, false, &now(62, 62)), Do::Nothing); n.tick(0.7, &set, false); assert_eq!(n.key(28, false, &now(62, 62)), Do::Play); digits(&mut n, 62, "6");
        // it waits after the last digit, then takes it; without a number it only closes
        n.tick(1.4, &set, false); assert!(!n.dial.due() && n.key(nav::DUE, false, &now(62, 62)) == Do::Nothing && n.dial.open()); n.tick(0.2, &set, false); assert!(n.dial.due() && n.key(nav::DUE, false, &now(62, 62)) == Do::Jump(5)); n.tick(0.7, &set, false);
        digits(&mut n, 62, "0"); n.tick(1.6, &set, false); assert!(n.key(nav::DUE, false, &now(62, 62)) == Do::Nothing && !n.dial.open()); n.tick(0.7, &set, false);
        // ENTER at once, Backspace, and every other key closes it and does its work
        digits(&mut n, 1028, "102"); assert_eq!(n.key(28, false, &now(9, 1028)), Do::Jump(101)); n.tick(0.7, &set, false); assert_eq!(n.key(28, false, &now(9, 1028)), Do::Play);
        digits(&mut n, 1028, "10"); n.key(14, false, &now(9, 1028)); assert_eq!(on(&n), ("1".into(), true)); n.key(14, false, &now(9, 1028)); n.key(14, false, &now(9, 1028)); assert!(!n.dial.open());
        digits(&mut n, 1028, "10"); assert_eq!(n.key(18, false, &now(9, 1028)), Do::Skip(1)); assert!(!n.dial.open());
        // Esc only closes it, and does not begin to close the app
        digits(&mut n, 1028, "10"); n.key(1, false, &now(9, 1028)); assert!(!n.leaving() && !n.dial.open()); assert!(n.up(1, &now(9, 1028)) == Do::Nothing && !n.hint());
        // in a list only the pick goes there, also from the row above it
        n.key(38, false, &now(62, 9)); n.key(103, false, &now(62, 9)); assert!(n.out()); assert_eq!(digits(&mut n, 62, "12"), [Do::Nothing; 2]); assert!(!n.out() && n.song == 11 && n.page == Page::Songs); assert_eq!(n.key(28, false, &now(62, 9)), Do::Pick(11));
        // the cards keep 1 to 3; ENDLESS has no numbers, nor has the player while it plays
        n.go(Page::Settings); n.tab = 0; assert_eq!([2, 4, 5].map(|k| n.key(k, false, &now(9, 9))), [Do::Mode(0), Do::Mode(2), Do::Nothing]); n.go(Page::Endless); assert_eq!(digits(&mut n, 9, "4"), [Do::Nothing]); mind.start(1); n.go(Page::Player); assert_eq!(digits(&mut n, 9, "4"), [Do::Nothing]); assert!(!n.dial.open());
        // the three tables
        assert_eq!([3, 60, 27].map(keys::plain), [3; 3]); assert_eq!([11, 68, 94].map(keys::plain), [11; 3]);
    }
    #[test]
    fn the_menu_and_keys_over_each_other() {
        let (set, mind) = (fx::Sets::default(), mind::Mix::default()); let now = nav::Now { deck: true, spins: false, set: &set, mind: &mind, songs: 9, queue: 9, shelves: &SHELVES, shelf: 1, test: false, done: false, mode: 1, bright: 75 };
        // every entry opens its page, and Esc goes back to the same entry
        let mut n = nav::Nav::default(); n.key(15, false, &now); n.up(15, &now);
        let mut to = vec![];
        for (i, m) in nav::MENUS[0].iter().enumerate() {
            assert!(n.page == Page::Menu && n.folder == 0 && n.wheel == i, "{i}"); n.key(28, false, &now);
            let mut page = |n: &mut nav::Nav, m: &(&str, nav::To)| { assert!(match m.1 { nav::To::Page(p) => n.page == p, nav::To::Tab(t) => n.page == Page::Settings && n.tab == t, _ => false }, "{}", m.0); to.push(m.1); n.key(1, false, &now); n.up(1, &now); };
            if m.1 == nav::To::Folder(nav::SHELF) {
                // the folders of the songs: each opens its list, Esc comes back to it, and BACK is above the first one
                assert!(n.folder == nav::SHELF && n.wheel == 0 && n.place() == m.0); for k in 0..SHELVES.list.len() { assert_eq!(n.key(28, false, &now), Do::Shelf); assert!(n.page == Page::Songs && n.shelf == k); n.key(1, false, &now); n.up(1, &now); assert_eq!((n.page, n.folder, n.wheel), (Page::Menu, nav::SHELF, k + (k > 0) as usize)); n.key(45, false, &now); if k == 0 { assert!(n.wheel == 1); n.key(45, false, &now); } }
                n.key(28, false, &now); assert_eq!((n.folder, n.wheel), (0, i));
            } else if let nav::To::Folder(f) = m.1 {
                // a folder opens on its first name, each page comes back to its own, and BACK is above the first one
                assert!(n.page == Page::Menu && n.folder == f && n.wheel == 0 && n.moving() && n.place() == m.0); let all = nav::MENUS[f]; assert_eq!(all.last().unwrap().1, nav::To::Back);
                for (k, e) in all[..all.len() - 1].iter().enumerate() { assert_eq!((n.folder, n.wheel), (f, k)); n.key(46, false, &now); page(&mut n, e); n.key(45, false, &now); }
                n.key(28, false, &now); assert_eq!((n.folder, n.wheel), (0, i)); n.key(28, false, &now); n.key(33, false, &now); assert_eq!(all[n.wheel].1, nav::To::Back); n.key(44, false, &now); assert_eq!((n.folder, n.wheel), (0, i));
                n.key(28, false, &now); n.key(15, false, &now); n.up(15, &now); assert!(n.page == Page::Player); n.key(15, false, &now); n.up(15, &now);
            } else { page(&mut n, m); }
            n.key(45, false, &now);
        }
        // every page of settings is there once, and every setting is on one of them
        for t in 0..ui::TABS.len() { assert_eq!(to.iter().filter(|e| **e == nav::To::Tab(t)).count(), 1, "{}", ui::TABS[t]); } let mut all: Vec<_> = (0..ui::TABS.len()).flat_map(ui::tab_rows).collect(); all.sort(); assert_eq!(all, (0..fx::SET.len()).collect::<Vec<_>>());
        for p in [Page::Endless, Page::Radio, Page::Tests, Page::Help, Page::Credits] { assert_eq!(to.iter().filter(|e| **e == nav::To::Page(p)).count(), 1, "{p:?}"); }
        // the credits: Enter shows the other code, and they open with the first one again
        n.go(Page::Credits); for on in [true, false, true] { n.key(28, false, &now); assert_eq!((n.page, n.coin), (Page::Credits, on)); } n.key(28, true, &now); assert!(n.coin); n.key(1, false, &now); n.up(1, &now); n.go(Page::Credits); assert!(!n.coin); n.go(Page::Menu);
        // a long Tab is none; Tab again closes
        n.key(15, false, &now); n.tick(1.6, &set, false); n.up(15, &now); assert!(n.page == Page::Menu); n.key(15, false, &now); n.tick(1.4, &set, false); n.up(15, &now); assert!(n.page == Page::Player);
        // the next key comes before Tab or Esc is up
        n.key(15, false, &now); assert_eq!((n.under(45), n.under(15)), (Some(15), None)); n.up(15, &now); assert!(n.page == Page::Menu && n.under(45).is_none()); n.key(28, false, &now); n.key(1, false, &now); assert_eq!(n.under(45), Some(1)); n.up(1, &now); n.up(1, &now); assert!(n.page == Page::Menu);
    }
    #[test]
    fn an_mp4_with_a_picture_is_no_song() {
        let d = std::env::temp_dir().join(format!("sin-mp4-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap();
        let bx = |k: &[u8], b: &[u8]| [&(b.len() as u32 + 8).to_be_bytes()[..], k, b].concat(); let track = |k: &[u8]| bx(b"trak", &bx(b"mdia", &bx(b"hdlr", &[&[0u8; 8][..], k, &[0; 13]].concat())));
        let ask = |n: &str, b: Vec<u8>| { let p = d.join(n); std::fs::write(&p, b).unwrap(); is_music(&p) }; let head = [bx(b"ftyp", b"isom0000"), bx(b"mdat", &[7; 5000])].concat();
        assert!(ask("a.MP4", [head.clone(), bx(b"moov", &track(b"soun"))].concat())); assert!(!ask("b.mp4", [head.clone(), bx(b"moov", &[track(b"vide"), track(b"soun")].concat())].concat()));
        for b in [vec![], head.clone(), vec![0; 40], [head, bx(b"moov", b"")].concat()] { assert!(!ask("c.mp4", b)); }
        assert!(ask("x.FLAC", vec![]) && ask("x.dsf", vec![]) && !ask("x.txt", vec![]) && !ask("x", vec![])); let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn the_time_of_endless_music_stands_where_a_songs_does() {
        // what changes from one time to another is where the numbers stand; so early in a song its bar doesn't move yet
        let v = ui::View { preset: false, sleep: false, record: false, dj: Some(false), repeat: 0, shuffle: false, title: "x".into(), artist: String::new(), folder: String::new(), number: 1, count: 1, secs: 0, length: 599, volume: 35, playing: true, loading: false, dead: false, kick: false, hint: false, tip: false, endless: false, live: false, timer: 0, left: 0, mute: false, look: looks::Look::Ring, accent: ACCENTS[0].1, grow: 1.0, time: (14, 22), power: None, run: 0 };
        for look in nav::LOOKS { for (a, b) in [(2, 8), (5, 31)] {
            let draw = |endless: bool, secs: u32| { let mut c = Canvas::new(); ui::player(&mut c, &ui::View { endless, secs, length: if endless { 0 } else { 599 }, look, ..v.clone() }); c.px };
            let changed = |e: bool| { let (p, q) = (draw(e, a), draw(e, b)); (0..p.len()).filter(|&i| p[i] != q[i]).map(|i| (i, p[i])).collect::<Vec<_>>() };
            let s = changed(false); assert!(s.len() > 20); assert!(s == changed(true), "{a} s");
        } }
    }
    #[test]
    fn the_look_is_kept_and_old_files_still_load() {
        use looks::Look::*; for l in nav::LOOKS { assert_eq!(look_named(Some(look_name(l))), l); }
        // the files of older versions, and nonsense
        assert_eq!(["ring 1 2 0 3 0 0", "disc 1", "lines", "cover 0 1 2 3 1 0", "", "Cover", "x"].map(|t| look_named(t.split_whitespace().next())), [Ring, Disc, Lines, Cover, Ring, Ring, Ring]);
        let mut n = nav::Nav::default(); n.look = Cover; let t = n.save(); n.look = Ring; n.load(&t); assert_eq!(n.look, Cover); n.load("Disc 1 1"); assert_eq!(n.look, Disc);
    }
    #[test]
    fn a_cover_that_stands_still_is_not_drawn() {
        let v = ui::View { preset: false, sleep: false, record: false, dj: Some(false), repeat: 0, shuffle: false, title: "x".into(), artist: String::new(), folder: String::new(), number: 1, count: 1, secs: 60, length: 599, volume: 35, playing: true, loading: false, dead: false, kick: false, hint: false, tip: false, endless: false, live: false, timer: 0, left: 0, mute: false, look: looks::Look::Cover, accent: ACCENTS[0].1, grow: 1.0, time: (14, 22), power: None, run: 0 };
        let mut f = cover::Face::with(cover::drawn("x")); let (mut c, mut t) = (Canvas::new(), Canvas::new());
        assert!(f.draw(&mut c, &mut t, &v) && !f.draw(&mut c, &mut t, &v)); assert!(!f.draw(&mut c, &mut t, &ui::View { kick: true, run: 5, ..v.clone() })); assert!(f.draw(&mut c, &mut t, &ui::View { volume: 40, ..v.clone() }));
        // without the letters a second is no news until the bar grows
        for (secs, new) in [(61, false), (70, true)] { assert_eq!(ui::still(&v, false) != ui::still(&ui::View { secs, ..v.clone() }, false) || ui::high(&v) != ui::high(&ui::View { secs, ..v.clone() }), new); }
        f.lost(); assert!(f.draw(&mut c, &mut t, &v)); f.fade(&c); assert!(f.draw(&mut c, &mut t, &v) && f.draw(&mut c, &mut t, &v)); f.mix(&mut c, 0.05); assert!(f.mixes()); for _ in 0..9 { f.mix(&mut c, 0.05); } assert!(!f.mixes());
        // it stays on the picture, and the ends of the song and of the volume can be seen on any
        let white = cover::Face::with(vec![TEXT; (W * H) as usize]); white.paint(&mut c, &mut t, &v, 0, 0); let at = |x: i32, y: i32| c.px[(y * W + x) as usize]; assert!(at(160, 85) == TEXT && at(4, 157) == BLACK && at(5, 157) == TEXT && at(315, 157) == BLACK && at(5, 60) == TEXT && at(6, 60) == BLACK && at(7, 60) == TEXT);
    }
    #[test]
    fn speaker_or_headphones() {
        let all = "Sink #54\n\tName: hdmi\n\tActive Port: hdmi-output-0\nSink #56\n\tName: alsa.x\n\tPorts:\n\t\tanalog-output-speaker: Speakers (type: Speaker)\n\t\tanalog-output-headphones: Headphones\n\tActive Port: analog-output-speaker\n";
        assert!(is_jack("ES8389-Audio Headphones\n") && !is_jack("vc4-hdmi HDMI Jack\n")); assert!(on_speaker("alsa.x", all) && !on_speaker("hdmi", all) && !on_speaker("bluez.1", all) && !on_speaker("alsa.x", &all.replace("Port: analog-output-speaker", "Port: analog-output-headphones")));
    }
    #[test]
    fn hidden_files_are_no_songs() {
        let d = std::env::temp_dir().join(format!("sin-find-{}", std::process::id())); std::fs::create_dir_all(d.join(".Trash")).unwrap(); for f in ["a.mp3", "._a.mp3", ".Trash/b.mp3", "...c.MP3", "d.txt"] { std::fs::write(d.join(f), "x").unwrap(); }
        let mut v = vec![]; find(&d, &mut v); assert_eq!(v, [d.join("a.mp3").to_str().unwrap()]); std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn every_screen_draws() { let d = std::env::temp_dir().join(format!("sin-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); shots(d.to_str().unwrap(), &[]); assert!(std::fs::read_dir(&d).unwrap().count() > 25); let _ = std::fs::remove_dir_all(&d); }
    #[test]
    fn old_settings_move_along_once() {
        let d = std::env::temp_dir().join(format!("sinmove-{}", std::process::id())); let (a, b) = (d.join("old"), d.join("new"));
        std::fs::create_dir_all(&a).unwrap(); std::fs::write(a.join("settings"), "bass 5").unwrap();
        moved(&a, &b); assert_eq!(std::fs::read_to_string(b.join("settings")).unwrap(), "bass 5"); assert!(!a.exists());
        std::fs::create_dir_all(&a).unwrap(); moved(&a, &b); assert!(b.join("settings").exists() && a.exists()); let _ = std::fs::remove_dir_all(&d);
    }
}
