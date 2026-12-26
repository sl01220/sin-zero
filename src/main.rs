//! Sin Zero: a music player with 3D sound for headphones.
#![allow(dead_code)]
mod dsp; mod find; mod fx; mod gfx; mod keys; mod mind; mod mixer; mod moves; mod nav; mod player; mod radio; mod rank; mod screen; mod start;
mod status; mod tone; mod ui;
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
fn speaker() -> bool { pactl(&["get-default-sink"]).zip(pactl(&["list", "sinks"])).is_some_and(|(d, all)| on_speaker(d.trim(), &all)) }
fn on_speaker(name: &str, all: &str) -> bool { all.split("Sink #").find(|s| s.lines().any(|l| l.trim() == format!("Name: {name}"))).and_then(|s| s.lines().find_map(|l| l.trim().strip_prefix("Active Port: "))).is_some_and(|p| p.to_lowercase().contains("speaker")) }
fn find(dir: &std::path::Path, out: &mut Vec<String>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if e.file_type().is_ok_and(|t| t.is_dir()) { find(&p, out); }
        else if p.extension().is_some_and(|x| ["mp3", "m4a", "opus", "flac", "ogg", "wav", "webm", "aac"].iter().any(|k| x.eq_ignore_ascii_case(k))) { out.push(p.to_string_lossy().into_owned()); }
    }
}
/// Everything known about the music when the player opens.
struct Library { songs: player::Songs, /** The folder each one is in. */ folders: Vec<String>, dates: Vec<Option<std::time::SystemTime>>, known: Known }
type Known = Arc<std::sync::Mutex<std::collections::HashMap<String, rank::Info>>>;
/// The name of the folder a song is in.
fn folder(s: &str) -> String { std::path::Path::new(s).parent().and_then(|p| p.file_name()).map_or(String::new(), |f| f.to_string_lossy().into_owned()) }
/// Reads it, and tells how far it is: 0 to 1000.
fn library(home: &std::path::Path, keep: &std::path::Path, done: &AtomicU32) -> Library {
    let mut songs = vec![];
    find(&home.join("Music"), &mut songs);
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
    if args.len() == 3 && args[1] == "--shots" { shots(&args[2]); return; }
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
    if args.len() < 3 { app(sh, &home, &keep, args.get(1).is_some_and(|a| a == "--endless")); return; }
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
    let mut sc = match Screen::open() { Ok(s) => s, Err(e) => die(&e) };
    let Some(kb) = open(&env_paths(&["LV_LINUX_KEYBOARD_DEVICE"], &["/dev/input/cardputer-zero-internal", "/dev/input/by-path/platform-3f804000.i2c-event"]), libc::O_RDONLY | libc::O_NONBLOCK) else { die("no keyboard") };
    // the look and the colours come before the songs: the loading picture needs them
    if let Ok(t) = std::fs::read_to_string(keep.join("settings")) { sh.set.load(&t); }
    let was = std::fs::read_to_string(keep.join("look")).unwrap_or_default();
    let mut was = was.split_whitespace();
    let look = match was.next() { Some("disc") => looks::Look::Disc, Some("lines") => looks::Look::Lines, _ => looks::Look::Ring };
    if let Some(m) = was.next().and_then(|v| v.parse::<u32>().ok()) { sh.mode.store(m % 3, Relaxed); }
    if let Some(s) = was.next().and_then(|v| v.parse::<u32>().ok()) { sh.size.store(s % 3, Relaxed); }
    let mut last = |n: usize| was.next().and_then(|v| v.parse::<usize>().ok()).filter(|v| *v < n).unwrap_or(0);
    let (tab, test) = (last(ui::TABS.len()), last(tone::TESTS.len()));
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
    let look_of = |l: looks::Look| match l { looks::Look::Ring => start::Look::Ring, looks::Look::Disc => start::Look::Disc, looks::Look::Lines => start::Look::Lines };
    let mut open = (!endless).then(start::Start::new);
    // when each picture was shown, to see whether it runs smoothly
    let mut film = vec![];
    // keys pressed while the songs are read: they end the animation, and do their work as soon as there are songs
    let (mut board, mut early) = (keys::Board::default(), vec![]);
    while !reader.is_finished() && !STOP.load(Relaxed) {
        let (t, mut wait) = (born.elapsed().as_secs_f32(), 0.02);
        let load = start::Load { ready_at: None, progress: Some(done.load(Relaxed) as f32 / 1000.0), look: look_of(look) };
        if let Some(s) = &mut open { s.draw(t, &load, &mut cv.px); sc.show(&cv); film.push(t); wait = (s.pace(t, &load) - (born.elapsed().as_secs_f32() - t)).max(0.001); }
        let Some(k) = keys(kb, &mut board, (wait * 1000.0) as i32) else { break };
        if k.iter().any(|k| k.1 == 1) && let Some(s) = &mut open { s.key(t, &load); }
        early.extend(k.into_iter().filter(|k| k.1 != 2));
    }
    let ready_at = born.elapsed().as_secs_f32();
    let Ok((Library { songs, folders, dates, known }, (before, was_mute))) = reader.join() else { die("can't read the music") };
    lap("songs read");
    let root = home.join("Music/").to_string_lossy().into_owned();
    let accent = || ACCENTS[sh.set.get(fx::Id::Accent) as usize % ACCENTS.len()].1;
    if songs.len() == 0 {
        ui::empty(&mut cv, ui::Ink { accent: accent(), part: 0.0, way: 0 }); sc.show(&cv);
        while !STOP.load(Relaxed) { if keys(kb, &mut board, 1000).is_none_or(|k| k.iter().any(|k| *k == (1, 1))) { break; } }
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
    let group = |from: &str| find::Shelves::new(&(0..songs.len()).map(|i| find::Shelves::top(key(i))).collect::<Vec<_>>(), from);
    #[allow(unused_mut)] let mut shelves = group(std::fs::read_to_string(keep.join("folder")).unwrap_or_default().trim_end_matches('\n'));
    let search = |nav: &mut nav::Nav, order: &[u32], rows: &[(String, String)]| nav.find.fill(order.iter().zip(rows).map(|(&s, r)| find::Entry::new(&r.0, &artist(s as usize), key(s as usize).rsplit_once('/').map_or("", |p| p.0))).collect(), nav.song);
    let (mut order, mut rows) = shelves.only(shelves.from, arrange(rank::SORTS[sort].0));
    *sh.order.lock().unwrap() = order.clone();
    sh.song.store(order[0], Relaxed);
    let worker = { let (s, l) = (sh.clone(), songs.clone()); std::thread::spawn(move || player::run(s, l, None)) };
    let mut nav = nav::Nav::default(); (nav.look, nav.tab, nav.test, nav.shelf) = (look, tab, test, shelves.from); if endless { nav.page = Page::Endless; }
    let mut seen = 0u32;
    // while something is typed, every key is typing
    #[allow(unused_mut)] let mut typing = false;
    let mut mute = was_mute;
    let mixer = Mixer::new();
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
    while !STOP.load(Relaxed) && !quit {
        let f = fresh.load(Relaxed);
        if f != seen && (f >= seen + 10 || nav.page == Page::Songs) {
            // new songs were checked: the list moves, the chosen song stays chosen
            seen = f; let on = order.get(nav.song).copied();
            (order, rows) = shelves.only(nav.shelf, arrange(rank::SORTS[sort].0));
            nav.song = order.iter().position(|&s| Some(s) == on).unwrap_or(0);
            *sh.order.lock().unwrap() = shelves.only(shelves.from, arrange(rank::SORTS[sort].0)).0;
            if nav.typing() { search(&mut nav, &order, &rows); }
        }
        if reread.is_some_and(|t| t.elapsed().as_millis() >= 250) {
            reread = None; mixer.ask(Ask::Read);
            if let Some((was, by)) = fn_light.take() { if light.percent() == Some(was) { light.set(was + by); } if let Some(p) = light.percent() { sun = Some((ui::Sign::Light(p), Instant::now())); } }
            if let Some(p) = light.percent() && !light.dark() { sh.set.put(fx::Id::Bright as usize, p); }
        }
        if let Some((v, m)) = mixer.got() { vol = v.unwrap_or(vol); mute = m; }
        // the hearing test once more: the old one has to end first
        if again { again = false; std::thread::sleep(std::time::Duration::from_millis(150)); asked = Some(nav.test); mixer.ask(Ask::Port); }
        // a test starts once it is known where it will be heard
        if let Some(s) = mixer.port() { sh.speaker.store(s, Relaxed); if let Some(i) = asked.take().filter(|_| nav.page == Page::Tests) { sh.stage.store(0, Relaxed); sh.test.store(i as u32 + 1, Relaxed); } }
        let dt = drawn.elapsed().as_secs_f32(); drawn = Instant::now();
        let t = std::mem::replace(&mut ticked, drawn); if open.is_none() { nav.tick((drawn - t).as_secs_f32(), &sh.set, sh.test.load(Relaxed) != 0); }
        if !light.can() { nav.dark = false; }
        if nav.dark { waking = None; }
        if nav.dark && !light.dark() && falling.is_none() { falling = Some((start::Fall::new(cv.px.clone()), Instant::now())); (close, turn, glide) = (None, None, None); slide.stop(); }
        if let Some((f, from)) = &mut falling {
            let t = from.elapsed().as_secs_f32();
            f.draw(t, &mut cv.px); sc.show(&cv);
            if start::Fall::over(t) { sc.wait(0); falling = None; if !light.off() { nav.dark = false; } }
        }
        let dark = nav.dark;
        radios.tick(light.dark() && !typing && sh.set.get(fx::Id::Saver) == 1, status::power);
        let ink = nav.ink(&sh.set);
        let playing = sh.playing.load(Relaxed);
        // while a song loads the look runs in a loop, unless there is no sound at all
        forms.busy = playing && sh.loading.load(Relaxed) && !sh.dead.load(Relaxed);
        // clock and battery; while it charges, a light runs along its line for a second and rests for one
        if !dark { status.tick(); }
        let clock = status.now; let run = (born.elapsed().as_secs_f32() % 2.1 * 15.0) as u8;
        let run = if clock.charging && clock.battery.is_some_and(|b| b.0 < 100) && run <= ui::RUN { run } else { 0 };
        // the folder of the song that plays, for its sign in the menu
        let shelf = || (sh.mind.on().is_none() && sh.guest.lock().unwrap().is_none()).then(|| shelves.of(sh.song.load(Relaxed) as usize));
        let facts = |kick: bool, tip: bool, grow: f32, nav: &nav::Nav| ui::View { hint: nav.hint(), grow, time: clock.clock, power: clock.battery, run, ..view(&sh, &songs, &folders, |n| known.lock().unwrap().get(key(n)).map_or_else(Default::default, |i| (i.title.clone(), i.artist.clone(), i.secs)), vol, mute, kick, tip, nav.look) };
        // every page but the player
        let paint = |cv: &mut Canvas| {
            match nav.page {
                Page::Player => {}
                Page::Menu => menu(cv, ink, &nav, clock, run, 1.0, &shelves, shelf()),
                Page::Songs => { let k = { let k = known.lock().unwrap(); if k.len() >= songs.len() { order.len() } else { order.iter().filter(|&&i| k.contains_key(key(i as usize))).count() } }; let on = nav.at().map(|i| order[i] as usize); let a = on.map_or(String::new(), &artist); let p = sh.song.load(Relaxed); ui::songs(cv, ink, &ui::Songs { sort: rank::SORTS[sort].1, rows: &rows, pick: nav.song, playing: order.iter().position(|&s| s == p).filter(|_| sh.mind.on().is_none() && sh.guest.lock().unwrap().is_none()), checked: k, artist: &a, folder: on.map_or("", |i| &folders[i]), shelf: shelves.name(nav.shelf), find: nav.find.on.then_some(&nav.find), tops: &|i| shelves.name(shelves.of(order[i] as usize)).into() }); }
                Page::Settings => ui::settings(cv, ink, &sh.set, &sh.mind, nav.tab, nav.pick(), sh.mode.load(Relaxed) as usize, sh.size.load(Relaxed) as usize, nav.outer()),
                Page::Tests => { let t = sh.test.load(Relaxed) != 0; let stage = if nav.test == 0 && t { sh.stage.load(Relaxed) } else { 0 }; ui::tests(cv, ink, &ui::Testing { pick: nav.test, on: t && stage != 2, hz: sh.hz.load(Relaxed), stage, low: sh.low.load(Relaxed), high: sh.high.load(Relaxed), speaker: sh.speaker.load(Relaxed), loud: !mute && vol > 0 }); }
                Page::Endless => ui::mind(cv, ink, &sh.mind, nav.row, &nav.slide, playing),
                Page::Help => ui::help(cv, ink),
            }
        };
        let player = nav.page == Page::Player && !typing;
        // half of the ring stands in the menu, and moves with the music there too
        let hub = nav.page == Page::Menu && !typing;
        let mut pace = None;
        if let Some(mut s) = open.take() {
            let (t, load) = (born.elapsed().as_secs_f32(), start::Load { ready_at: Some(ready_at), progress: Some(1.0), look: look_of(nav.look) });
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
                if on && nav.look == looks::Look::Lines { ui::player(&mut top, &v); cv.over(&top); }
                pace = Some(s.pace(t, &load)); open = Some(s);
            }
            sc.show(&cv); film.push(t);
            pace = Some((pace.unwrap_or(0.033) - (born.elapsed().as_secs_f32() - t)).max(0.001));
            if open.is_none() {
                let gap = film.windows(2).map(|w| ((w[1] - w[0]) * 1000.0) as u32).max().unwrap_or(0);
                eprintln!("start: animation {} pictures in {:.2} s, longest gap {gap} ms, songs ready at {:.2} s", film.len(), t, ready_at);
            }
        } else if !dark {
            // the spectrum rests while another page is open
            if player || hub { spec.update(&sh.tap, AHEAD, dt); }
            if let Some((c, from)) = &mut close {
                let t = from.elapsed().as_secs_f32();
                if c.shows_app(t) {
                    if !player { paint(&mut cv); if hub { forms.update(&spec, dt); forms.ring_at(&mut cv.px, ui::HUB.0, ui::HUB.1); } }
                    else if c.sure(t) { ui::player(&mut cv, &facts(false, false, c.player(t), &nav)); }
                    else { stand(&mut cv, &mut top, &mut forms, &low(&spec, c.height(t)), dt, &facts(spec.kick > 0.5, nav.tip(), 1.0, &nav)); }
                    slide.draw(&mut cv.px, dt);
                }
                shown = None;
                c.draw(t, &mut cv.px); sh.hush.store(1000 - (c.volume(t) * 1000.0) as u32, Relaxed);
                quit = c.over(t);
                if c.sure(t) { end = (end.0 + 1, end.1.max(if end.0 > 0 { dt } else { 0.0 })); }
            } else if let Some(t) = glide.filter(|_| player || hub) {
                let t = (t + dt.min(0.05) / 0.24).min(1.0); glide = (t < 1.0).then_some(t); (turn, shown) = (None, None);
                let u = 1.0 - (1.0 - t).powi(3); let s = if hub { u } else { 1.0 - u };
                let ring = nav.look == looks::Look::Ring; forms.update(&spec, dt);
                if s < 0.5 {
                    // the player opens from the middle, or closes to it
                    let g = 1.0 - 2.0 * s; ui::player(&mut cv, &facts(spec.kick > 0.5, nav.tip(), g, &nav));
                    if !ring { forms.draw(&mut top.px, nav.look, &spec); let w = (160.0 * (1.3 * g).min(1.0)) as usize; for r in top.px.chunks_exact_mut(W as usize) { r[w..W as usize - w].fill(BLACK); } cv.over(&top); }
                } else { menu(&mut cv, ink, &nav, clock, run, 2.0 * s - 1.0, &shelves, shelf()); }
                // the other looks have no ring to roll away: it comes in from outside
                let ((x, y), size) = ui::HUB; let from = if ring { (159.5, 77.5, 1.0) } else { (-125.0, y, size) }; let mix = |a: f32, b: f32| a + (b - a) * s;
                forms.ring_at(&mut cv.px, (mix(from.0, x), mix(from.1, y)), mix(from.2, size));
            } else if let Some((was, t)) = turn.filter(|_| player) {
                // the old look turns into the ring, and the ring into the new one
                let (t, long) = (t + dt.min(0.05), if was != looks::Look::Ring && nav.look != looks::Look::Ring { 0.26 } else { 0.2 }); let k = t / long;
                turn = (t < long + 0.12).then_some((was, t)); shown = None;
                let v = facts(false, nav.tip(), (0.5 + 0.5 * k).min(1.0), &nav);
                if k >= 1.0 { stand(&mut cv, &mut top, &mut forms, &low(&spec, ((t - long) / 0.12).min(1.0)), dt, &v); }
                else {
                    let (l, u) = if was == looks::Look::Ring { (nav.look, k) } else if nav.look == looks::Look::Ring { (was, 1.0 - k) } else if k < 0.5 { (was, 1.0 - 2.0 * k) } else { (nav.look, 2.0 * k - 1.0) };
                    top.px.fill(BLACK); morph.draw(1.69 + 0.288 * u, &start::Load { ready_at: Some(1.57), progress: None, look: look_of(l) }, &mut top.px);
                    // twice, so that its past is quiet too
                    forms.update(&low(&spec, 0.0), 2.0 * dt); ui::player(&mut cv, &v); cv.over(&top);
                }
            } else {
                if player {
                    let v = facts(spec.kick > 0.5, nav.tip(), 1.0, &nav); forms.update(&spec, dt);
                    // the letters and lines are drawn again only when they say something new
                    if shown.as_ref() != Some(&v) { ui::player(&mut top, &v); shown = Some(v); }
                    forms.draw(&mut cv.px, nav.look, &spec); cv.over(&top);
                } else { paint(&mut cv); if hub { forms.update(&spec, dt); forms.ring_at(&mut cv.px, ui::HUB.0, ui::HUB.1); } }
                slide.draw(&mut cv.px, dt);
                sun = sun.filter(|s| s.1.elapsed().as_millis() < 1000);
                if let Some((sign, _)) = sun && !typing {
                    // where the page shows it itself, there is no sign
                    let shown = match sign { ui::Sign::Light(_) => nav.page == Page::Settings && ui::TABS[nav.tab] == "SCREEN", _ => player };
                    if !shown { ui::sign(&mut cv, ink, sign, if player { ui::Where::Player(nav.look) } else if hub { ui::Where::Menu } else { ui::Where::Page }); }
                }
            }
            if let Some((w, from)) = &mut waking {
                let lit = !light.dark(); let t = if lit { from.elapsed().as_secs_f32() } else { 0.0 };
                w.draw(t, &mut cv.px);
                // still dark: this picture first has to be on the panel, then the light
                if !lit { sc.show(&cv); sc.wait(0); light.on(); *from = Instant::now(); }
                if start::Wake::over(t) { waking = None; }
            }
            sc.show(&cv);
            if first { first = false; lap("first picture"); }
        }
        if told.elapsed().as_secs() >= 5 { told = Instant::now(); eprintln!("song {} {:?} size {} vol {vol} playing {playing} dark {dark} longest block {} us", sh.song.load(Relaxed), MODES[sh.mode.load(Relaxed) as usize], sh.size.load(Relaxed), sh.work.swap(0, Relaxed)); }
        let wait = if quit || !early.is_empty() { 0 } else if falling.is_some() { 25 } else if let Some(p) = pace { (p * 1000.0) as i32 }
            else if !dark && (slide.on() || turn.is_some() || glide.is_some() || nav.moving() || close.is_some() || waking.is_some() || ink.part > 0.0 && !player) { ((0.033 - drawn.elapsed().as_secs_f32()) * 1000.0).max(1.0) as i32 }
            else if asked.is_some() || again { 10 } else if reread.is_some() { 60 } else if dark { 1000 } else if typing { 150 } else { match nav.page {
            Page::Player | Page::Menu => if playing || !forms.idle(&spec) { 33 } else { 66 /* silent: the picture only breathes */ },
            Page::Tests => if sh.test.load(Relaxed) != 0 { 60 } else { 400 },
            _ => if sun.is_some() { 100 } else { 400 },
        } };
        let Some(pressed) = keys(kb, &mut board, wait) else { break };
        // the wait before a key is over when the key comes: Esc and the pick count from there
        if !pressed.is_empty() && open.is_none() { let n = Instant::now(); nav.tick((n - std::mem::replace(&mut ticked, n)).as_secs_f32(), &sh.set, sh.test.load(Relaxed) != 0); }
        let mut todo: std::collections::VecDeque<_> = std::mem::take(&mut early).into_iter().chain(pressed).collect();
        while let Some((code, val)) = todo.pop_front() {
            let code = if typing || nav.typing() { code } else { keys::plain(code) };
            // while the start runs, any key skips it, and does its work too
            if open.is_some() { if val != 1 { continue; } open = None; }
            // on the way out, any key ends it at once
            if close.as_ref().is_some_and(|(c, t)| c.sure(t.elapsed().as_secs_f32())) { quit |= val == 1; continue; }
            if val == 0 && (!matches!(code, 1 | 15) || typing) { continue; }
            // Esc or Tab is still down under a new key: it was meant first, so it is let go first
            if val == 1 && !typing && let Some(k) = nav.under(code) { todo.push_front((code, 1)); todo.push_front((k, 0)); continue; }
            let was = (nav.page, nav.tab, nav.look, nav.dark, sh.set.get(fx::Id::Bright));
            let (test, place) = (sh.test.load(Relaxed), sh.song.load(Relaxed));
            let now = nav::Now { set: &sh.set, mind: &sh.mind, songs: order.len(), shelves: &shelves, shelf: shelves.of(place as usize), test: test != 0, done: test == 1 && sh.stage.load(Relaxed) == 2, mode: sh.mode.load(Relaxed) as usize, bright: bright.unwrap_or(75) };
            // the launcher does volume and light with Fn itself; here such a key only counts as a sign of life, and so does typing
            let own = !typing && !matches!(code, 113..=115 | 224 | 225);
            let what = if val == 0 { if code == 1 { close = None; } nav.up(code, &now) } else { nav.key(if own { code } else { 0 }, val == 2, &now) };
            // a key cuts it short, but not before the light is on
            if val == 1 && !light.dark() { waking = None; }
            if was.3 && !nav.dark {
                // the light comes on with the first picture. If the screen was still falling, it opens from there
                let at = falling.take().map_or(0.0, |(_, t)| start::Wake::after(t.elapsed().as_secs_f32()));
                waking = Some((start::Wake::new(), Instant::now() - std::time::Duration::from_secs_f32(at))); drawn = Instant::now(); if !own { continue; } }
            if matches!(code, 113..=115 | 224 | 225) { reread = Some(Instant::now()); if code >= 224 && fn_light.is_none() { fn_light = light.percent().map(|p| (p, if code == 225 { 5 } else { -5 })); } continue; }
            if code == 1 && val == 1 && nav.leaving() { close = Some((start::Close::new((nav.page == Page::Player).then_some(look_of(nav.look))), Instant::now())); turn = None; }
            if nav.page != was.0 {
                turn = None;
                if was.3 { glide = None; }
                else if matches!((was.0, nav.page), (Page::Player, Page::Menu) | (Page::Menu, Page::Player)) { slide.stop(); glide = Some(glide.map_or(0.0, |t| 1.0 - t)); }
                else { glide = None; slide.start(&cv.px, nav::way(was.0, nav.page), 0); }
            }
            if nav.look != was.2 { slide.stop(); turn = Some((was.2, 0.0)); }
            if nav.page == Page::Settings && bright.is_some() && sh.set.get(fx::Id::Bright) != was.4 { light.set(sh.set.get(fx::Id::Bright)); }
            match what {
                Do::Nothing => {}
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
                Do::Mode(m) => sh.mode.store(m as u32, Relaxed),
                Do::Size(n) => sh.size.store(if n == 0 { 2 } else { (sh.size.load(Relaxed) as i32 + n).rem_euclid(3) as u32 }, Relaxed),
                Do::Pick(i) => { shelves.from = nav.shelf; *sh.order.lock().unwrap() = order.clone(); sh.pick.store(order[i] + 1, Relaxed); sh.playing.store(true, Relaxed); }
                Do::Sort(n) => {
                    sort = (sort as i32 + n).rem_euclid(rank::SORTS.len() as i32) as usize;
                    (order, rows) = shelves.only(nav.shelf, arrange(rank::SORTS[sort].0));
                    *sh.order.lock().unwrap() = shelves.only(shelves.from, arrange(rank::SORTS[sort].0)).0;
                    let _ = std::fs::write(keep.join("sort"), rank::SORTS[sort].1);
                }
                Do::Shelf => {
                    (order, rows) = shelves.only(nav.shelf, arrange(rank::SORTS[sort].0)); let p = sh.song.load(Relaxed); nav.song = order.iter().position(|&s| s == p).unwrap_or(0);
                    if nav.typing() { search(&mut nav, &order, &rows); }
                }
                Do::Find => search(&mut nav, &order, &rows),
                Do::Test(i) => if sh.test.swap(0, Relaxed) == 0 { asked = Some(i); mixer.ask(Ask::Port); } else { again = true; },
                Do::Stop => { asked = None; sh.test.store(0, Relaxed); sh.stage.store(0, Relaxed); }
                Do::Heard => sh.heard.store(true, Relaxed),
                Do::Tone(n) => { let t = sh.tone.load(Relaxed) as f32; sh.tone.store((t * if n > 0 { 1.0595 } else { 1.0 / 1.0595 }).round().clamp(20.0, 20000.0) as u32, Relaxed); }
                Do::Mind(i) => { sh.mind.start(i); sh.playing.store(true, Relaxed); }
                Do::Songs => { sh.mind.kind.store(0, Relaxed); sh.playing.store(false, Relaxed); }
            }
        }
    }
    if end.0 > 0 { eprintln!("end: {} pictures, longest gap {:.0} ms", end.0, end.1 * 1000.0); }
    light.on();
    let _ = std::fs::write(keep.join("settings"), sh.set.save());
    let _ = std::fs::write(keep.join("folder"), shelves.name(shelves.from));
    let _ = std::fs::write(keep.join("mind"), sh.mind.save());
    let _ = std::fs::write(keep.join("look"), format!("{} {} {} {} {}", match nav.look { looks::Look::Ring => "ring", looks::Look::Disc => "disc", looks::Look::Lines => "lines" }, sh.mode.load(Relaxed), sh.size.load(Relaxed), nav.tab, nav.test));
    sh.stop.store(true, Relaxed);
    let _ = worker.join();
    drop(mixer);
    if let Some(v) = before { set_volume(v); }
    if mute != was_mute { set_mute(was_mute); }
    cv.px.fill(BLACK); sc.show(&cv);
}
/// The spectrum at a part of its height, its past too.
fn low(s: &spectrum::Spectrum, k: f32) -> spectrum::Spectrum { let mut m = s.clone(); if k < 1.0 { for v in m.bars.iter_mut().chain(&mut m.fine).chain(&mut m.lines) { *v *= k; } m.bass *= k; m.kick *= k; m.caps.fill(1.0); } m }
/// The player with this spectrum.
fn stand(cv: &mut Canvas, top: &mut Canvas, forms: &mut looks::Looks, m: &spectrum::Spectrum, dt: f32, v: &ui::View) { forms.update(m, dt); ui::player(top, v); forms.draw(&mut cv.px, v.look, m); cv.over(top); }
/// The menu without its ring; the names come in from the right, 0 to 1.
#[allow(clippy::too_many_arguments)]
fn menu(cv: &mut Canvas, ink: ui::Ink, nav: &nav::Nav, now: status::Now, run: u8, come: f32, shelves: &find::Shelves, shelf: Option<usize>) { ui::menu(cv, ink, &nav.wheel(come, now.clock, now.battery, run, shelves, shelf)); }
/// The keys pressed, held or let go within `wait` milliseconds, as (code, 1, 2 or 0). None: the keyboard is gone.
fn keys(kb: i32, board: &mut keys::Board, wait: i32) -> Option<Vec<(u16, i32)>> {
    let mut p = libc::pollfd { fd: kb, events: libc::POLLIN, revents: 0 };
    let mut b = [0u8; 24 * 64];
    // SAFETY: one valid pollfd, then a read into our buffer.
    unsafe { libc::poll(&mut p, 1, wait); }
    if p.revents & (libc::POLLHUP | libc::POLLERR | libc::POLLNVAL) != 0 { return None; }
    if p.revents == 0 { return Some(vec![]); }
    // SAFETY: as above.
    let n = unsafe { libc::read(kb, b.as_mut_ptr().cast(), b.len()) }.max(0) as usize;
    Some(board.read(&b[..n]))
}
#[allow(clippy::too_many_arguments)]
fn view(sh: &Shared, songs: &player::Songs, folders: &[String], tags: impl Fn(usize) -> (String, String, u32), volume: u32, mute: bool, kick: bool, tip: bool, look: looks::Look) -> ui::View {
    let n = sh.song.load(Relaxed) as usize;
    let (mut t, mut a, mut long) = tags(n);
    let mut folder = folders[n].clone();
    if let Some(g) = sh.guest.lock().unwrap().as_ref() { (t, a, long) = (g.1.clone(), g.2.clone(), 0); folder = String::new(); }
    if t.is_empty() { t = title(songs.get(n)).to_string(); }
    // the place in the folder it plays from, in the order of now: next counts up by one
    let (number, count) = { let o = sh.order.lock().unwrap(); (o.iter().position(|&s| s as usize == n).map_or(1, |p| p + 1), o.len()) };
    let on = sh.mind.on();
    if let Some(i) = on { (t, a) = (mind::program(i).1.into(), "made right now, never repeats".into()); }
    ui::View { title: F.clean(&t), artist: F.clean(&a), folder: F.clean(&folder), number, count, secs: sh.at.load(Relaxed) / 1000, length: if on.is_some() { 0 } else { match sh.length.load(Relaxed) { 0 => long, l => l } }, volume,
        playing: sh.playing.load(Relaxed), loading: sh.loading.load(Relaxed) && sh.playing.load(Relaxed), dead: sh.dead.load(Relaxed), kick, tip, hint: false, endless: on.is_some(), timer: sh.mind.timer.load(Relaxed), left: sh.mind.left.load(Relaxed), mute, look, accent: ACCENTS[sh.set.get(fx::Id::Accent) as usize % ACCENTS.len()].1, grow: 1.0, time: (0, 0), power: None, run: 0 }
}
/// Every screen as a picture, in the states of art/ui.py, to compare with its pictures.
fn shots(dir: &str) {
    use fx::Id; use looks::Look;
    let mut c = Canvas::new(); let s = fx::Sets::default(); let i = ui::Ink { accent: ACCENTS[3].1, part: 1.0, way: 0 };
    let save = |c: &Canvas, n: &str| shot(c, format!("{dir}/{n}.ppm"));
    let v = ui::View { title: F.clean("KEYGEN FUNK (Slowed + Reverb)"), artist: "Prey".into(), folder: "phonk".into(), number: 486, count: 1028, secs: 52, length: 139, volume: 45, playing: true, loading: false, dead: false, kick: true, hint: false, tip: false, endless: false, timer: 0, left: 0, mute: false, look: Look::Ring, accent: i.accent, grow: 1.0, time: (14, 22), power: Some((76, false)), run: 0 };
    for (n, l) in [("ring", Look::Ring), ("disc", Look::Disc), ("lines", Look::Lines)] { ui::player(&mut c, &ui::View { look: l, ..v.clone() }); save(&c, n); }
    for k in 0..12 { ui::player(&mut c, &ui::View { kick: false, ..v.clone() }); let mut f = start::Fall::new(c.px.clone()); f.draw(k as f32 * 0.05, &mut c.px); save(&c, &format!("y-end-{k:02}")); }
    ui::player(&mut c, &ui::View { tip: true, ..v.clone() }); save(&c, "ring-keys");
    ui::player(&mut c, &ui::View { title: "VOCE NA MIRA JUMPSTYLE (Slowed)".into(), artist: "".into(), number: 990, playing: false, secs: 101, length: 163, kick: false, look: Look::Disc, ..v.clone() }); save(&c, "disc-paused");
    ui::player(&mut c, &ui::View { title: "Focus".into(), artist: "made right now, never repeats".into(), endless: true, secs: 754, length: 0, timer: 30, left: 1440, kick: false, ..v.clone() }); save(&c, "endless-ring");
    ui::player(&mut c, &ui::View { dead: true, loading: true, volume: 100, ..v.clone() }); save(&c, "x-dead");
    for (n, l) in [("x-mute-ring", Look::Ring), ("x-mute-disc", Look::Disc), ("x-mute-lines", Look::Lines)] { ui::player(&mut c, &ui::View { mute: true, look: l, ..v.clone() }); save(&c, n); }
    ui::player(&mut c, &ui::View { secs: 35999, length: 36000, title: "W".repeat(40), artist: "W".repeat(30), volume: 100, look: Look::Disc, ..v.clone() }); save(&c, "x-long");
    let r: Vec<(String, String)> = [("Unstoppable - Sia (Lyrics)", "96"), ("TheFatRat - Fly Away (Lyrics)", "95"), ("INFINITY FUNK (Super Slowed)", "94"), ("KEYGEN FUNK (Slowed + Reverb)", "93"), ("SETAM (Slowed)", "92"), ("夜に駆ける and a very long name after it", "91"), ("Last one", "...")].map(|(a, b)| (a.into(), b.into())).into();
    ui::songs(&mut c, i, &ui::Songs { sort: "Best sound", rows: &r, pick: 2, playing: Some(3), checked: 9, artist: "Prey", folder: "phonk", shelf: "phonk", find: None, tops: &|_| String::new() }); save(&c, "songs");
    ui::songs(&mut c, i, &ui::Songs { sort: "Most dynamic", rows: &r, pick: 6, playing: None, checked: 3, artist: "", folder: "phonk", shelf: "phonk", find: None, tops: &|_| String::new() }); save(&c, "x-songs-end");
    for (k, x) in [(Id::Warm, 50), (Id::Bass, 6), (Id::Treble, 2), (Id::Shine, 20), (Id::Width, 120), (Id::Cross, 30), (Id::Preset, 2), (Id::Speed, 90), (Id::Pitch, -3), (Id::Link, 0), (Id::Night, 40), (Id::Even, 1), (Id::Gain, 3)] { s.put(k as usize, x); }
    for (n, t, k) in [("set-3d", 0, Id::Amount), ("set-eq", 1, Id::E8k), ("set-preset", 1, Id::Preset), ("set-tone", 2, Id::Warm), ("set-speed", 3, Id::Pitch), ("set-ears", 4, Id::Width), ("set-level", 5, Id::Gain), ("set-screen", 6, Id::Bright), ("set-accent", 6, Id::Accent), ("set-off", 6, Id::Dark)] { ui::settings(&mut c, i, &s, &mind::Mix::default(), t, k as usize, 2, 1, if t == 6 { "menu" } else { "audio" }); save(&c, n); }
    let t = |pick, on, hz, stage| ui::Testing { pick, on, hz, stage, low: 24, high: 17800, speaker: pick == 1, loud: pick != 3 };
    for (n, t) in [("tests", t(1, false, 0, 0)), ("test-sweep", t(1, true, 1240, 0)), ("test-hearing", t(0, true, 0, 0)), ("test-result", t(0, false, 0, 2)), ("test-result-speaker", ui::Testing { low: 0, speaker: true, ..t(0, false, 0, 2) }), ("test-bass-speaker", ui::Testing { speaker: true, ..t(3, true, 420, 0) })] { ui::tests(&mut c, i, &t); save(&c, n); }
    let m = mind::Mix::default(); m.load(&["60 6 0 3 0 0 0 0 2 6 3 1"; 6].join(";")); m.kind.store(2, Relaxed); m.timer.store(30, Relaxed); m.left.store(1440, Relaxed);
    let still = ui::Slide::default(); ui::mind(&mut c, i, &m, 8, &still, true); save(&c, "endless"); ui::mind(&mut c, i, &m, 1, &still, true); save(&c, "endless-program"); ui::mind(&mut c, i, &m, mind::ROWS - 1, &still, false); save(&c, "endless-timer");
    ui::help(&mut c, i); save(&c, "help"); ui::player(&mut c, &ui::View { hint: true, ..v.clone() }); ui::sign(&mut c, i, ui::Sign::Light(60), ui::Where::Player(Look::Ring)); save(&c, "x-light");
    let mut l = looks::Looks::new(); l.update(&spectrum::Spectrum::new(), 0.03);
    for (n, wheel, b) in [("menu", 2, (76, false)), ("menu-low", 0, (12, false)), ("menu-charging", 3, (50, true)), ("menu-folder", 10, (76, false)), ("menu-songs", 21, (76, false))] { let mut nav = nav::Nav::default(); (nav.folder, nav.wheel) = (wheel / 10, wheel % 10); menu(&mut c, i, &nav, status::Now { clock: (14, 22), battery: Some(b), charging: b.1 }, 8 * b.1 as u8, 1.0, &find::Shelves::new(&["phonk", "phonk", "nightcore"], ""), Some(1)); l.ring_at(&mut c.px, ui::HUB.0, ui::HUB.1); save(&c, n); }
    ui::settings(&mut c, i, &s, &mind::Mix::default(), 0, ui::SIZE, 2, 1, "audio"); save(&c, "set-size"); ui::player(&mut c, &ui::View { hint: true, look: Look::Lines, ..v.clone() }); save(&c, "x-hint-lines");
    ui::empty(&mut c, i); save(&c, "x-empty"); c.px.fill(BLACK); ui::loading(&mut c, 0.42); save(&c, "x-loading");
}

#[cfg(test)]
mod tests {
    use super::*;
    static SHELVES: std::sync::LazyLock<find::Shelves> = std::sync::LazyLock::new(|| find::Shelves::new(&["b", "b", "a", "b", ""], ""));
    #[test]
    fn keys_do_what_is_printed_on_them() {
        let (set, mind) = (fx::Sets::default(), mind::Mix::default()); let now = nav::Now { set: &set, mind: &mind, songs: 9, shelves: &SHELVES, shelf: 1, test: false, done: false, mode: 1, bright: 75 };
        let mut n = nav::Nav::default();
        assert_eq!([16, 17, 18, 30, 31, 32, 22, 23, 28, 33, 44, 46, 0].map(|k| n.key(k, false, &now)), [Do::Play, Do::Skip(-1), Do::Skip(1), Do::Mute, Do::Volume(-1), Do::Volume(1), Do::Light(-1), Do::Light(1), Do::Play, Do::Volume(1), Do::Seek(-10), Do::Seek(10), Do::Nothing]);
        // S is quieter on the 3D tab too, and the size is a setting
        n.key(15, false, &now); n.up(15, &now); assert!(n.page == Page::Menu); for k in [45, 45, 28, 45, 28] { n.key(k, false, &now); } assert!(n.page == Page::Settings && n.tab == 0 && n.key(31, false, &now) == Do::Volume(-1)); n.key(33, false, &now); assert!(n.pick() == ui::SIZE && n.key(46, false, &now) == Do::Size(1));
        n.key(38, false, &now); assert!(n.page == Page::Songs && n.shelf == 1); n.key(35, false, &now); assert!(n.page == Page::Help); n.key(37, false, &now); assert!(n.page == Page::Player);
    }
    #[test]
    fn enter_on_a_slider_starts_the_own_mix() {
        let (set, mind) = (fx::Sets::default(), mind::Mix::default()); mind.load(""); let now = nav::Now { set: &set, mind: &mind, songs: 9, shelves: &SHELVES, shelf: 1, test: false, done: false, mode: 1, bright: 75 };
        let mut n = nav::Nav::default(); n.key(50, false, &now); n.key(108, false, &now); n.key(108, false, &now);
        // nothing is up: nothing starts. A slider alone starts nothing either
        assert_eq!(n.key(28, false, &now), nav::Do::Nothing); assert_eq!(n.key(106, false, &now), nav::Do::Nothing); assert!(mind.on().is_none() && !mind.empty());
        assert_eq!(n.key(28, false, &now), nav::Do::Mind(mind::OWN)); mind.start(mind::OWN); assert_eq!(n.key(28, false, &now), nav::Do::Songs); mind.start(2); assert_eq!(n.key(28, false, &now), nav::Do::Nothing);
    }
    #[test]
    fn endless_is_a_list_below_its_programs() {
        let (set, mind) = (fx::Sets::default(), mind::Mix::default()); mind.load(""); let now = nav::Now { set: &set, mind: &mind, songs: 9, shelves: &SHELVES, shelf: 1, test: false, done: false, mode: 1, bright: 75 };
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
        let (set, mind) = (fx::Sets::default(), mind::Mix::default()); mind.load(""); let now = |mode| nav::Now { set: &set, mind: &mind, songs: 9, shelves: &SHELVES, shelf: 1, test: false, done: false, mode, bright: 75 };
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
        let (set, mind) = (fx::Sets::default(), mind::Mix::default()); let now = nav::Now { set: &set, mind: &mind, songs: 3, shelves: &SHELVES, shelf: 1, test: false, done: false, mode: 1, bright: 75 };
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
        let (set, mind) = (fx::Sets::default(), mind::Mix::default()); let now = nav::Now { set: &set, mind: &mind, songs: 9, shelves: &SHELVES, shelf: 1, test: false, done: false, mode: 1, bright: 75 };
        let mut n = nav::Nav::default(); n.key(50, false, &now); n.key(1, false, &now); assert!(n.leaving() && n.page == Page::Endless); n.tick(0.1, &set, false); n.up(1, &now); assert!(!n.leaving() && n.page == Page::Player && !n.hint());
        n.key(1, false, &now); n.up(1, &now); assert!(n.hint()); n.key(50, false, &now); n.key(1, false, &now); n.tick(0.7, &set, false); n.up(1, &now); assert!(n.page == Page::Player); n.key(1, false, &now); n.tick(0.5, &set, false); n.up(1, &now); assert!(n.page == Page::Player); n.key(50, false, &now);
        n.key(24, false, &now); assert!(n.dark); n.key(1, false, &now); assert!(!n.dark && !n.leaving() && n.page == Page::Endless); n.key(24, false, &now); n.key(0, false, &now); assert!(!n.dark);
    }
    #[test]
    fn the_menu_and_keys_over_each_other() {
        let (set, mind) = (fx::Sets::default(), mind::Mix::default()); let now = nav::Now { set: &set, mind: &mind, songs: 9, shelves: &SHELVES, shelf: 1, test: false, done: false, mode: 1, bright: 75 };
        // every entry opens its page, and Esc goes back to the same entry
        let mut n = nav::Nav::default(); n.key(15, false, &now); n.up(15, &now);
        let mut to = vec![];
        for (i, m) in nav::MENUS[0].iter().enumerate() {
            assert!(n.page == Page::Menu && n.folder == 0 && n.wheel == i, "{i}"); n.key(28, false, &now);
            let mut page = |n: &mut nav::Nav, m: &(&str, nav::To)| { assert!(match m.1 { nav::To::Page(p) => n.page == p, nav::To::Tab(t) => n.page == Page::Settings && n.tab == t, _ => false }, "{}", m.0); to.push(m.1); n.key(1, false, &now); n.up(1, &now); };
            if m.1 == nav::To::Folder(nav::SHELF) {
                // the folders of the songs: each opens its list, Esc comes back to it, and BACK is above the first one
                assert!(n.folder == nav::SHELF && n.wheel == 0 && n.place() == m.0); for k in 0..SHELVES.list.len() { assert_eq!(n.key(28, false, &now), Do::Shelf); assert!(n.page == Page::Songs && n.shelf == k); n.key(1, false, &now); n.up(1, &now); assert_eq!((n.page, n.folder, n.wheel), (Page::Menu, nav::SHELF, k)); n.key(45, false, &now); }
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
        for p in [Page::Endless, Page::Tests, Page::Help] { assert_eq!(to.iter().filter(|e| **e == nav::To::Page(p)).count(), 1, "{p:?}"); }
        // a long Tab is none; Tab again closes
        n.key(15, false, &now); n.tick(0.7, &set, false); n.up(15, &now); assert!(n.page == Page::Menu); n.key(15, false, &now); n.up(15, &now); assert!(n.page == Page::Player);
        // the next key comes before Tab or Esc is up
        n.key(15, false, &now); assert_eq!((n.under(45), n.under(15)), (Some(15), None)); n.up(15, &now); assert!(n.page == Page::Menu && n.under(45).is_none()); n.key(28, false, &now); n.key(1, false, &now); assert_eq!(n.under(45), Some(1)); n.up(1, &now); n.up(1, &now); assert!(n.page == Page::Menu);
    }
    #[test]
    fn speaker_or_headphones() {
        let all = "Sink #54\n\tName: hdmi\n\tActive Port: hdmi-output-0\nSink #56\n\tName: alsa.x\n\tPorts:\n\t\tanalog-output-speaker: Speakers (type: Speaker)\n\t\tanalog-output-headphones: Headphones\n\tActive Port: analog-output-speaker\n";
        assert!(on_speaker("alsa.x", all) && !on_speaker("hdmi", all) && !on_speaker("bluez.1", all) && !on_speaker("alsa.x", &all.replace("Port: analog-output-speaker", "Port: analog-output-headphones")));
    }
    #[test]
    fn every_screen_draws() { let d = std::env::temp_dir().join(format!("sin-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); shots(d.to_str().unwrap()); assert!(std::fs::read_dir(&d).unwrap().count() > 25); let _ = std::fs::remove_dir_all(&d); }
    #[test]
    fn old_settings_move_along_once() {
        let d = std::env::temp_dir().join(format!("sinmove-{}", std::process::id())); let (a, b) = (d.join("old"), d.join("new"));
        std::fs::create_dir_all(&a).unwrap(); std::fs::write(a.join("settings"), "bass 5").unwrap();
        moved(&a, &b); assert_eq!(std::fs::read_to_string(b.join("settings")).unwrap(), "bass 5"); assert!(!a.exists());
        std::fs::create_dir_all(&a).unwrap(); moved(&a, &b); assert!(b.join("settings").exists() && a.exists()); let _ = std::fs::remove_dir_all(&d);
    }
}
