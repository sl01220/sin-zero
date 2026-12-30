//! Internet radio: the stations of radio-browser.info, the ones the user saved, and what a live stream needs from the player.
//! A station that plays is a guest like a song from a link; its address has "radio:" in front, so everybody sees that it is live.
//! (radio.rs is something else: it rests the Wi-Fi of the device.)
use crate::gfx::F;
use crate::ui::View;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const LIVE: &str = "radio:";
/// Is this file of a guest a station?
pub fn live(f: &str) -> bool { f.starts_with(LIVE) }
fn address(f: &str) -> &str { f.strip_prefix(LIVE).unwrap_or(f) }

// ---------- stations

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Station { /** Its id at radio-browser.info; empty for one the user wrote into the file. */ pub id: String, pub name: String, pub url: String, pub land: String, /** What it plays, and the kind of its sound. */ pub about: String }
/// One line, whatever stands in it.
fn line(t: &str) -> String { t.split(|c: char| c.is_whitespace() || c.is_control()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ") }
impl Station {
    pub fn guest(&self) -> (String, String, String) { (format!("{LIVE}{}", self.url), self.name.clone(), self.land.clone()) }
    fn same(&self, o: &Station) -> bool { self.url == o.url || !self.id.is_empty() && self.id == o.id }
}
/// "The United States Of America" is too long for a row.
fn country(t: &str) -> String { let t = t.strip_prefix("The ").unwrap_or(t); match t.split([',', '(']).next().unwrap_or("").split(" Of ").next().unwrap_or("").trim() { "United States" => "USA", "United Kingdom" => "UK", "Russian Federation" => "Russia", t => t }.into() }
/// An address that may be played: a web address, and none in the user's own network, as anybody can write a station into the list.
fn good(url: &str) -> bool {
    let Some(r) = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")) else { return false };
    if url.len() > 1500 || url.chars().any(|c| c.is_whitespace() || c.is_control()) { return false; }
    let host = r.split(['/', '?', '#']).next().unwrap_or(""); let host = host.rsplit('@').next().unwrap_or("");
    if let Some(ip) = host.strip_prefix('[') { return ip.split(']').next().and_then(|i| i.parse::<std::net::Ipv6Addr>().ok()).is_some_and(|i| i.segments()[0] & 0xe000 == 0x2000); }
    let host = host.split(':').next().unwrap_or("").trim_end_matches('.').to_lowercase();
    if let Ok(i) = host.parse::<std::net::Ipv4Addr>() { return !(i.is_private() || i.is_loopback() || i.is_link_local() || i.is_unspecified() || i.is_broadcast() || i.is_multicast()); }
    // a number alone is an address too, written in another way
    host.contains('.') && !host.ends_with(".local") && !host.ends_with(".localhost") && host.rsplit('.').next().is_some_and(|e| e.starts_with(|c: char| c.is_alphabetic()))
}
#[derive(Default, Debug)]
struct Answer { all: Vec<Station>, server: String, /** Why there is none: no network, or their server. */ wrong: Option<&'static str> }
/// A station from a line of station.py. None: it doesn't work now, is a film, its certificate is bad, or its address may not be played.
fn heard(l: &str) -> Option<Station> {
    let v: Vec<&str> = l.split('\t').collect(); let [_, id, name, url, land, tags, codec, rate, works, bad] = v[..] else { return None };
    let kind = codec.to_uppercase(); if works != "1" || bad == "1" || kind.contains(',') || ["H.26", "FLV", "VP8", "VP9", "THEORA"].iter().any(|k| kind.contains(k)) || !good(url) { return None; }
    let name = line(name); if F.clean(&name).is_empty() { return None; }
    let tags = tags.split(',').map(str::trim).filter(|t| !t.is_empty()).take(4).collect::<Vec<_>>().join(", ");
    // some write bits, most write thousands of them
    let rate = match rate.parse::<u32>().unwrap_or(0) { r @ 8000.. => r / 1000, r => r };
    let sound = [if kind == "UNKNOWN" { "" } else { &kind }.to_string(), if rate > 0 { rate.to_string() } else { String::new() }].join(" "); let sound = sound.trim();
    Some(Station { id: id.into(), name, url: url.into(), land: country(land), about: line(&[tags.as_str(), sound].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" - ")) })
}
fn answer(t: &str) -> Answer {
    let mut a = Answer { wrong: Some(DOWN), ..Answer::default() };
    for l in t.lines() { match l.split_once('\t').unwrap_or((l, "")) { ("S", s) => a.server = s.into(), ("R", _) => if let Some(s) = heard(l) && !a.all.iter().any(|o| o.same(&s)) { a.all.push(s); }, ("E", _) => a.wrong = None, ("X", "net") => a.wrong = Some(AWAY), _ => {} } }
    a
}
const AWAY: &str = "No network. Check the Wi-Fi";
const DOWN: &str = "The list of stations does not answer. Try later";
const SCRIPT: &str = include_str!("station.py");
/// Asks once, in a thread and a tool that ends by itself after 25 s.
fn ask(server: &str, what: &str, words: &str) -> Receiver<Answer> {
    let (tx, rx) = channel(); let a = [server, what, words].map(String::from);
    let _ = std::thread::Builder::new().name("stations".into()).spawn(move || {
        let mut c = Command::new("nice"); c.args(["-n", "10", "python3", "-I", "-c", SCRIPT, concat!("sin-zero/", env!("CARGO_PKG_VERSION"))]).args(a).stdin(Stdio::null()).stderr(Stdio::null()); bound(&mut c);
        let _ = tx.send(c.output().map_or_else(|_| Answer { wrong: Some("python3 is missing"), ..Answer::default() }, |o| answer(&String::from_utf8_lossy(&o.stdout))));
    });
    rx
}
pub fn bound(c: &mut Command) {
    use std::os::unix::process::CommandExt;
    // SAFETY: prctl is async-signal-safe. The tool must not outlive the app, even a killed one.
    unsafe { c.pre_exec(|| { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL); Ok(()) }); }
}

// ---------- the saved ones

/// The file is a playlist as other players know it, so a station can be written into it by hand: its name and its address are enough.
fn text(all: &[Station]) -> String { all.iter().fold("#EXTM3U\n".into(), |t, s| format!("{t}#EXTINF:-1,{}\n#STATION:{}\t{}\t{}\n{}\n", s.name, s.id, s.land, s.about, s.url)) }
fn read(t: &str) -> Vec<Station> {
    let (mut all, mut s) = (Vec::<Station>::new(), Station::default());
    for l in t.trim_start_matches('\u{feff}').lines().map(str::trim) {
        if let Some(n) = l.strip_prefix("#EXTINF:") { s.name = line(n.split_once(',').map_or("", |n| n.1)); }
        else if let Some(m) = l.strip_prefix("#STATION:") { let mut m = m.split('\t').map(line); let mut n = || m.next().unwrap_or_default(); (s.id, s.land, s.about) = (n(), n(), n()); }
        else if !l.is_empty() && !l.starts_with('#') {
            // the user may well have a station at home: here only the kind of address counts
            let mut s = std::mem::take(&mut s); s.url = l.into(); if s.name.is_empty() { s.name = l.split('/').nth(2).unwrap_or(l).into(); }
            if (l.starts_with("http://") || l.starts_with("https://")) && !l.contains(char::is_whitespace) && !all.iter().any(|o| o.same(&s)) { all.push(s); }
        }
    }
    all
}

// ---------- the page

/// What the page says about the last request: which one it was.
struct Job { rx: Receiver<Answer>, from: Instant }
#[derive(Default)]
pub struct Radio {
    file: PathBuf, pub saved: Vec<Station>, /** The file is there but can't be read: it is left alone. */ locked: bool, pen: Option<(std::sync::mpsc::Sender<String>, std::thread::JoinHandle<()>)>, failed: Arc<AtomicBool>,
    pub words: String, /** The search is open: letters are typed. */ pub seek: bool, /** What the rows are the answer to; empty: the saved and the popular ones. */ asked: String,
    pub rows: Vec<Station>, pub pick: usize, hot: Vec<Station>, hot_at: Option<Instant>, hot_job: Option<Job>, find_job: Option<Job>, server: String, wrong: &'static str, /** When it tries again by itself, and how often it did. */ again: Option<Instant>, fails: u32,
    open: bool, /** The rows from which the station was picked, and its place: next and back go there. */ list: Vec<Station>, on: usize, /** Counted already since the app was opened. */ counted: Vec<String>,
}
/// So long the popular ones stay as they are.
const FRESH: Duration = Duration::from_secs(3600);
const LONG: usize = 40;
impl Radio {
    pub fn load(file: PathBuf) -> Radio {
        let t = std::fs::read(&file); let locked = t.as_ref().is_err_and(|e| e.kind() != std::io::ErrorKind::NotFound);
        let saved = t.map_or_else(|_| vec![], |b| read(&String::from_utf8_lossy(&b))); let mut r = Radio { file, saved, locked, ..Radio::default() }; r.home(); r
    }
    /// The saved ones, then the popular ones. The pick stays on its station.
    fn home(&mut self) {
        let was = self.rows.get(self.pick).cloned().filter(|_| self.asked.is_empty()); self.asked.clear();
        self.rows = self.saved.iter().chain(self.hot.iter().filter(|h| !self.saved(h))).cloned().collect(); self.pick = was.and_then(|w| self.rows.iter().position(|r| r.same(&w))).unwrap_or(0);
    }
    pub fn saved(&self, s: &Station) -> bool { self.saved.iter().any(|o| o.same(s)) }
    pub fn picked(&self) -> Option<&Station> { self.rows.get(self.pick) }
    /// The rows are what a search found, or will be.
    pub fn found(&self) -> bool { !self.asked.is_empty() }
    pub fn asked(&self) -> &str { &self.asked }
    pub fn busy(&self) -> bool { self.hot_job.is_some() || self.find_job.is_some() }
    /// What is going on, or what went wrong. Empty: nothing.
    pub fn note(&self) -> &'static str {
        if self.failed.load(Relaxed) { "The station could not be saved" } else if self.find_job.is_some() { "Searching..." } else if self.hot_job.is_some() && self.asked.is_empty() { "Getting popular stations..." }
        else if !self.wrong.is_empty() { self.wrong } else if self.rows.is_empty() && !self.asked.is_empty() { "No station found. Try one word" } else { "" }
    }
    /// With every turn of the loop. `on`: the page is open. `plays`: the station that is heard, and for how many ms.
    pub fn tick(&mut self, on: bool, plays: Option<u32>) {
        if on && !self.open { (self.words, self.seek, self.fails, self.wrong) = (String::new(), false, 0, ""); self.failed.store(false, Relaxed); self.asked.clear(); self.rows.clear(); self.home(); self.pick = self.list.get(self.on).and_then(|s| self.rows.iter().position(|r| r.same(s))).unwrap_or(0); self.find_job = None; self.again = None; if self.hot_at.is_none_or(|t| t.elapsed() > FRESH) { self.popular(); } }
        self.open = on;
        if on && self.again.is_some_and(|t| Instant::now() >= t) { self.again = None; self.popular(); }
        if let Some(a) = got(&mut self.hot_job) {
            if a.wrong.is_none() { (self.hot, self.hot_at, self.server, self.fails, self.wrong) = (a.all, Some(Instant::now()), a.server, 0, ""); if self.asked.is_empty() { self.home(); } }
            // the Wi-Fi may just be on its way back: a few times more
            else { if self.asked.is_empty() { self.wrong = a.wrong.unwrap_or(""); } self.server.clear(); self.fails += 1; self.again = (self.fails < 4).then(|| Instant::now() + Duration::from_secs(8)); }
        }
        if let Some(a) = got(&mut self.find_job) {
            match a.wrong { None => { (self.rows, self.pick, self.server, self.wrong) = (a.all, 0, a.server, ""); } Some(w) => { self.wrong = w; self.server.clear(); self.home(); } }
        }
        // the site counts who is heard, by the id of the station alone: once, and not while somebody only goes through the list
        if plays.is_some_and(|ms| ms > 8000) && let Some(id) = self.list.get(self.on).map(|s| s.id.clone()).filter(|i| i.len() == 36 && i.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') && !self.counted.contains(i)) { drop(ask(&self.server, "count", &id)); self.counted.push(id); }
    }
    fn popular(&mut self) { if self.hot_job.is_none() { self.hot_job = Some(Job { rx: ask(&self.server, "top", ""), from: Instant::now() }); } }
    /// A key while the search is open: letters, Enter to search, Esc to leave it as it was. Without words Enter brings the first list back.
    pub fn key(&mut self, raw: u16) {
        match raw {
            1 => self.seek = false,
            28 | 96 => { self.seek = false; let w = self.words.trim().to_string(); self.wrong = ""; self.find_job = None; if w.is_empty() { self.home(); } else { self.asked = w; self.find_job = Some(Job { rx: ask(&self.server, "find", &self.asked), from: Instant::now() }); } }
            14 => { self.words.pop(); }
            _ => if let Some(c) = crate::keys::typed(raw).filter(|c| self.words.len() < LONG && (*c != ' ' || !self.words.is_empty() && !self.words.ends_with(' '))) { self.words.push(c); },
        }
    }
    /// A key in the list: 103 and 108 up and down, 28 play, 14 save or remove, 34 search, 1 back from what was found. Gives back the station to play.
    pub fn row(&mut self, key: u16) -> Option<Station> {
        self.seek = key == 34;
        match key {
            34 => self.words.clear(),
            1 => { self.find_job = None; self.wrong = ""; self.home(); }
            103 | 108 => { let n = self.rows.len() as i32; if n > 0 { self.pick = (self.pick as i32 + if key == 103 { -1 } else { 1 }).rem_euclid(n) as usize; } }
            14 => if let Some(s) = self.picked().cloned() { self.keep(&s); },
            // while it searches these are still the old rows
            28 if self.find_job.is_none() => {
                if let Some(s) = self.picked().cloned() { (self.list, self.on) = (self.rows.clone(), self.pick); return Some(s); }
                if !self.found() { self.fails = 0; self.popular(); }
            }
            _ => {}
        }
        None
    }
    /// Saves a station or takes it out. In the open list it stays where it is, so the same key brings it back. True: it is saved now.
    fn keep(&mut self, s: &Station) -> bool {
        let n = self.saved.len(); self.saved.retain(|o| !o.same(s)); let new = self.saved.len() == n; if new { self.saved.push(s.clone()); }
        if self.locked { self.failed.store(true, Relaxed); return new; } self.failed.store(false, Relaxed);
        let (f, bad) = (self.file.clone(), self.failed.clone());
        let (pen, _) = self.pen.get_or_insert_with(|| { let (send, all) = channel::<String>(); (send, std::thread::spawn(move || for t in all { if let Err(e) = crate::lists::put(&f, t.as_bytes()) { eprintln!("stations: {e}"); bad.store(true, Relaxed); } })) });
        let _ = pen.send(text(&self.saved)); new
    }
    /// The one that plays: saved now, or not any more.
    pub fn keep_on(&mut self) -> (String, String) { let Some(s) = self.list.get(self.on).cloned() else { return ("NOT SAVED".into(), String::new()) }; (if self.keep(&s) { "STATION SAVED" } else { "STATION REMOVED" }.into(), s.name) }
    /// The one `by` places further in the list that was open.
    pub fn next(&mut self, by: i32) -> Option<Station> { if self.list.is_empty() { return None; } self.on = (self.on as i32 + by).rem_euclid(self.list.len() as i32) as usize; Some(self.list[self.on].clone()) }
    /// A station from the last time: it stands among the saved ones.
    pub fn adopt(&mut self, g: &(String, String, String)) {
        let s = Station { name: g.1.clone(), url: address(&g.0).into(), land: g.2.clone(), ..Station::default() }; self.list = self.saved.clone();
        self.on = self.list.iter().position(|o| o.same(&s)).unwrap_or_else(|| { self.list.insert(0, s); 0 });
    }
    /// The player shows a station: no song's place, time or order, but what it says it plays.
    pub fn dress(&self, v: &mut View, air: &Air) {
        (v.number, v.count, v.secs, v.length, v.repeat, v.shuffle, v.dj, v.folder) = (self.on + 1, self.list.len().max(1), 0, 0, 0, false, None, "Radio".into());
        let n = *air.note.lock().unwrap(); let t = air.title.lock().unwrap(); if !n.is_empty() && n.contains("press") != v.playing { v.artist = n.into(); } else if v.playing && !t.is_empty() { v.artist = t.clone(); }
    }
    /// Waits until everything is on the card, before the app ends.
    pub fn close(&mut self) { if let Some((send, work)) = self.pen.take() { drop(send); let _ = work.join(); } }
    /// As the pictures of the pages need it.
    pub fn show(saved: Vec<Station>, hot: Vec<Station>, words: &str, found: Option<Vec<Station>>, wrong: bool, pick: usize) -> Radio {
        let mut r = Radio { saved, hot, words: words.into(), seek: !words.is_empty() && found.is_none(), wrong: if wrong { AWAY } else { "" }, ..Radio::default() }; r.home();
        if let Some(f) = found { (r.rows, r.asked) = (f, words.into()); } r.pick = pick; r.on = 1; r.list = r.rows.clone(); r
    }
}
fn got(j: &mut Option<Job>) -> Option<Answer> {
    let a = match j.as_ref()?.rx.try_recv() { Ok(a) => a, Err(TryRecvError::Empty) if j.as_ref()?.from.elapsed().as_secs() < 40 => return None, Err(_) => Answer { wrong: Some(DOWN), ..Answer::default() } };
    *j = None; Some(a)
}

// ---------- the stream, for the player

/// What the stream says while it plays. Written by the player and a small thread beside each ffmpeg, read by the screen.
#[derive(Default)]
pub struct Air { /** The song, if the station tells. */ title: Mutex<String>, note: Mutex<&'static str>, /** Counts the streams, so that an old one says nothing any more. */ turn: AtomicU32, /** The last one failed for want of a network. */ away: AtomicBool }
/// The song in a line of ffmpeg.
fn song(l: &[u8]) -> Option<String> {
    let k = b"Metadata update for StreamTitle: "; let i = l.windows(k.len()).position(|w| w == k)? + k.len(); let t = &l[i..];
    // old stations write Latin letters in one byte
    let t = std::str::from_utf8(t).map_or_else(|_| t.iter().map(|b| *b as char).collect(), String::from);
    Some(F.clean(&line(&t))).map(|t| if t.chars().any(char::is_alphanumeric) { t.chars().take(120).collect() } else { String::new() })
}
impl Air {
    /// The sound of a station as ffmpeg makes it. It never asks again by itself: how often, the player decides.
    pub fn open(self: &Arc<Air>, f: &str) -> Option<Child> {
        let url = address(f); let me = self.turn.fetch_add(1, Relaxed) + 1; self.away.store(false, Relaxed); self.title.lock().unwrap().clear();
        let mut c = Command::new("ffmpeg"); c.args(["-v", "verbose", "-nostats", "-hide_banner", "-nostdin", "-threads", "1", "-filter_threads", "1", "-rw_timeout", "12000000", "-analyzeduration", "300000", "-probesize", "32768", "-protocol_whitelist", "http,https,tcp,tls,crypto,data,httpproxy"]);
        // it listens only a moment to find out what comes: with more a station takes twice as long to start
        // ffmpeg looks at certificates only when it is told to, and for a plain http address it would stop at the word. The pieces of an HLS stream it never looks at
        if url.starts_with("https://") { c.args(["-tls_verify", "1", "-ca_file", "/etc/ssl/certs/ca-certificates.crt"]); }
        // up to eleven seconds wait ready, 4 MB: the pieces of an HLS stream come in one by one, and Wi-Fi has holes
        c.args(["-i", url, "-vn", "-af", "aresample=48000:resampler=soxr:precision=20", "-f", "f32le", "-ac", "2", "-ar", "48000", "-thread_queue_size", "512", "-"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()); bound(&mut c);
        let mut c = c.spawn().ok()?; let (e, air) = (c.stderr.take()?, self.clone());
        std::thread::spawn(move || for l in BufReader::new(e).split(b'\n').map_while(Result::ok) {
            if air.turn.load(Relaxed) != me { continue; }
            if let Some(t) = song(&l) { *air.title.lock().unwrap() = t; continue; }
            let has = |t: &str| l.windows(t.len()).any(|w| w == t.as_bytes()); if has("Temporary failure in name") || has("unreachable") || has("No route to host") { air.away.store(true, Relaxed); }
        });
        Some(c)
    }
    pub fn say(&self, t: &'static str) { *self.note.lock().unwrap() = t; }
    pub fn note(&self) -> &'static str { *self.note.lock().unwrap() }
}
/// How a station is doing. A stream that breaks off is asked for again a few times, further and further apart, and then given up.
#[derive(Default)]
pub struct Tuner { tries: u32, /** Where the sound began after the last break. */ from: f64, silent: Option<Instant>, full: Option<Instant>, /** It ran dry before: more is kept from now on. */ dry: bool }
impl Tuner {
    const TRIES: u32 = 4;
    /// There is sound. True: enough of it has come in to bridge a small gap in the network.
    pub fn ready(&mut self) -> bool { self.silent = None; self.full.get_or_insert_with(Instant::now).elapsed() >= Duration::from_millis(if self.dry { 2000 } else { 600 }) }
    /// Nothing comes. True: for so long that nothing will.
    pub fn stuck(&mut self) -> bool { self.full = None; self.silent.get_or_insert_with(Instant::now).elapsed().as_secs() >= 20 }
    pub fn plays(&mut self, air: &Air) { if self.full.take().is_some() { air.say(""); } self.silent = None; }
    pub fn late(&mut self) { self.dry = true; }
    /// It broke off after so many seconds. When to try again; None: it is given up, and the screen says why.
    pub fn broke(&mut self, secs: f64, air: &Air) -> Option<Duration> {
        if secs > self.from + 30.0 { self.tries = 0; } (self.from, self.silent, self.full) = (secs, None, None); self.tries += 1; let away = air.away.load(Relaxed);
        if self.tries > Self::TRIES { eprintln!("radio: given up"); air.say(if away { "no network, press Q" } else { "no sound, press Q" }); return None; }
        eprintln!("radio: broke off at {secs:.0} s, try {}", self.tries); air.say(if away { "no network, trying" } else { "trying again" }); Some(Duration::from_secs(1 << (self.tries - 1)))
    }
}
/// Nothing at all waits in the pipe: a read would stand still.
pub fn dry(c: &Child) -> bool {
    use std::os::fd::AsRawFd; let mut n: libc::c_int = 0;
    // SAFETY: our own pipe, and memory that outlives the call.
    c.stdout.as_ref().is_none_or(|o| unsafe { libc::ioctl(o.as_raw_fd(), libc::FIONREAD, &mut n) } == 0 && n == 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::{GUEST, Shared, Songs, run};
    use std::io::{Read, Write};
    fn st(n: &str) -> Station { Station { id: format!("{n}-id"), name: n.into(), url: format!("http://x.org/{n}"), land: "Taiwan".into(), about: "jazz - MP3 128".into() } }
    fn dir(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("sin-station-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
    fn names(r: &[Station]) -> Vec<&str> { r.iter().map(|s| s.name.as_str()).collect() }
    fn done(a: Answer) -> Option<Job> { let (tx, rx) = channel(); tx.send(a).unwrap(); Some(Job { rx, from: Instant::now() }) }
    fn all(v: &[&str]) -> Answer { Answer { all: v.iter().map(|n| st(n)).collect(), server: "de1".into(), wrong: None } }
    #[test]
    fn only_what_plays_is_listed() {
        let l = |url: &str, codec: &str, rate: &str, works: &str, bad: &str| heard(&format!("R\tab\t Jazz   24 \t{url}\tThe United States Of America\tjazz,, smooth ,a,b,c\t{codec}\t{rate}\t{works}\t{bad}"));
        assert_eq!(l("https://x.org/a", "MP3", "128", "1", "0"), Some(Station { id: "ab".into(), name: "Jazz 24".into(), url: "https://x.org/a".into(), land: "USA".into(), about: "jazz, smooth, a, b - MP3 128".into() }));
        assert_eq!(l("http://x.org/a.m3u8", "UNKNOWN", "0", "1", "0").unwrap().about, "jazz, smooth, a, b"); assert!(l("http://x.org/a", "aac+", "64000", "1", "0").unwrap().about.ends_with("AAC+ 64"));
        // broken, a bad certificate, films, no web address
        for (u, c, w, b) in [("https://x.org/a", "MP3", "0", "0"), ("https://x.org/a", "MP3", "1", "1"), ("https://x.org/a", "AAC,H.264", "1", "0"), ("https://x.org/a", "FLV", "1", "0"), ("file:///etc/passwd", "MP3", "1", "0")] { assert_eq!(l(u, c, "1", w, b), None, "{u} {c}"); }
        assert_eq!(["The United Kingdom Of Great Britain And Northern Ireland", "Taiwan, Republic Of China", "Germany", "Iran (Islamic Republic Of)", ""].map(country), ["UK", "Taiwan", "Germany", "Iran", ""]);
        for u in ["http://1.2.3.4:8000/a", "https://a.b.org:8443/x?y=1#z", "http://u:p@x.org/", "http://[2a01:4f8::1]:80/"] { assert!(good(u), "{u}"); }
        for u in ["", "radio:http://x.org", "ftp://x.org/a", "concat:http://x.org/a", "http://", "http:///a", "http://localhost/a", "http://127.0.0.1/a", "http://192.168.0.1/a", "http://10.1.1.1:80/", "http://x@172.16.0.1/", "http://169.254.169.254/", "http://[::1]/", "http://[fe80::1]/", "http://2130706433/", "http://0x7f.1/", "http://nas.local/a", "http://x.org/a b", "http://x.org/a\n-i", &format!("http://x.org/{}", "a".repeat(1600))] { assert!(!good(u), "{u}"); }
    }
    #[test]
    fn answers_and_what_goes_wrong() {
        let r = "R\tab\tA\thttp://x.org/a\tGermany\t\tMP3\t128\t1\t0\n"; let a = answer(&format!("S\tde1.api.radio-browser.info\n{r}{r}R\tshort\nE\n")); assert_eq!((a.all.len(), a.server.as_str(), a.wrong), (1, "de1.api.radio-browser.info", None));
        // cut off in the middle, no network, and nothing at all
        assert_eq!([answer(&format!("S\tx\n{r}")).wrong, answer("X\tnet\n").wrong, answer("X\tserver\n").wrong, answer("").wrong], [Some(DOWN), Some(AWAY), Some(DOWN), Some(DOWN)]);
    }
    #[test]
    fn the_song_a_station_tells() {
        let l = |t: &[u8]| song(&[b"[http @ 0x5d] Metadata update for StreamTitle: ", t].concat());
        assert_eq!((l(b"Ann - One  two"), l(b" - "), l(b""), l("夜".as_bytes()), l(b"Caf\xe9")), (Some("Ann - One two".into()), Some(String::new()), Some(String::new()), Some("夜".into()), Some("Café".into())));
        assert_eq!((song(b"[http @ 0x5d] Metadata update for StreamUrl: x"), song(b"")), (None, None)); assert_eq!(l(&[b'a'; 4000]).unwrap().len(), 120);
    }
    #[test]
    fn saved_ones_come_back_and_can_be_written_by_hand() {
        let d = dir("save"); let f = d.join("stations.m3u8"); let mut r = Radio::load(f.clone()); assert!(r.rows.is_empty() && !r.locked);
        assert!(r.keep(&st("a")) && r.keep(&st("b")) && !r.keep(&st("a")) && r.keep(&st("c"))); r.close(); let mut r = Radio::load(f.clone()); assert_eq!(r.saved, [st("b"), st("c")]); assert_eq!(names(&r.rows), ["b", "c"]);
        assert!(!r.keep(&st("b"))); r.close(); assert!(!r.failed.load(Relaxed)); assert_eq!(Radio::load(f.clone()).saved, [st("c")]); assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
        std::fs::write(&f, "\u{feff}#EXTM3U\r\n#EXTINF:-1 x=\"1\",My  station\r\nhttp://192.168.0.5:8000/live\r\n\r\nhttps://y.org/b\r\nhttps://y.org/b\r\n/etc/passwd\r\nfile:///x\r\nhttp://a b\r\n").unwrap(); let r = Radio::load(f.clone()); assert_eq!(names(&r.saved), ["My station", "y.org"]);
        // what can't be read is not written over, and it is said
        std::fs::remove_file(&f).unwrap(); std::fs::create_dir(&f).unwrap(); let mut r = Radio::load(f.clone()); r.keep(&st("a")); r.close(); assert!(r.locked && r.note().contains("could not be saved") && f.is_dir()); let _ = std::fs::remove_dir_all(d);
    }
    #[test]
    fn the_page_from_opening_to_a_station() {
        let d = dir("page"); let mut r = Radio::load(d.join("s")); r.hot_at = Some(Instant::now()); r.keep(&st("mine")); r.tick(true, None); assert_eq!(names(&r.rows), ["mine"]);
        // the popular ones come in behind the saved, and the pick stays where it is
        r.hot_job = done(all(&["x", "mine", "y"])); assert!(r.note().starts_with("Getting")); r.tick(true, None); assert_eq!((names(&r.rows), r.note()), (vec!["mine", "x", "y"], ""));
        r.row(108); assert_eq!(r.picked().unwrap().name, "x"); r.row(14); assert_eq!(names(&r.saved), ["mine", "x"]); r.row(14); assert_eq!((names(&r.saved), r.rows.len()), (vec!["mine"], 3));
        // G opens the search: typing, no two spaces. Esc leaves the list as it was, and so does Enter without a word
        r.row(34); for k in [57, 36, 30, 57, 57, 44, 14] { r.key(k); } assert_eq!((r.words.as_str(), r.seek, r.rows.len()), ("ja ", true, 3)); r.key(1); assert!(!r.seek && !r.found() && r.rows.len() == 3); r.row(34); assert!(r.words.is_empty()); r.key(28); assert!(!r.seek && !r.busy() && r.rows.len() == 3);
        // while it searches Enter plays nothing
        r.asked = "ja".into(); r.find_job = done(all(&["b", "a"])); assert_eq!((r.row(28), r.note()), (None, "Searching...")); r.tick(true, None); assert_eq!((names(&r.rows), r.pick, r.found()), (vec!["b", "a"], 0, true));
        // a step in the list, and Enter plays; next and back stay in the list that was open, also when it is another one now
        r.row(103); assert_eq!(r.row(28), Some(st("a"))); r.row(1); assert_eq!((r.found(), names(&r.rows)), (false, vec!["mine", "x", "y"])); assert_eq!([1, 1, -1, -1].map(|n| r.next(n).unwrap().name), ["b", "a", "b", "a"]);
        // nothing found; no network: it is said, the saved ones are there, and it is tried again only a few times
        (r.asked, r.find_job) = ("zz".into(), done(all(&[]))); r.tick(true, None); assert!(r.note().starts_with("No station")); r.tick(false, None); r.tick(true, None); assert_eq!((r.rows.len(), r.note()), (3, ""));
        for n in 1..=4 { r.hot_job = done(Answer { wrong: Some(AWAY), ..Answer::default() }); r.tick(true, None); assert_eq!((r.note(), r.again.is_some(), r.rows.len()), (AWAY, n < 4, 3)); r.again = None; }
        // the one that plays is saved from the player, and what was saved is opened first
        assert_eq!(r.keep_on(), ("STATION SAVED".into(), "a".into())); assert_eq!(r.keep_on().0, "STATION REMOVED"); let mut o = Radio::load(d.join("none")); assert_eq!(o.next(1), None); o.adopt(&st("q").guest()); assert_eq!(o.next(1).unwrap().guest(), st("q").guest()); r.close(); let _ = std::fs::remove_dir_all(d);
    }
    #[test]
    fn a_break_is_tried_again_and_then_given_up() {
        let (mut t, a) = (Tuner::default(), Air::default()); assert_eq!([0.0, 0.0, 3.0, 3.0].map(|s| t.broke(s, &a).map(|d| d.as_secs())), [1, 2, 4, 8].map(Some)); assert_eq!(t.broke(5.0, &a), None); assert!(a.note().starts_with("no sound"));
        // half a minute of sound, and it counts from the start; without a network that is what it says
        let mut t = Tuner::default(); for s in [0.0, 1.0, 2.0] { t.broke(s, &a); } a.away.store(true, Relaxed); assert_eq!(t.broke(40.0, &a).map(|d| d.as_secs()), Some(1)); assert_eq!(a.note(), "no network, trying");
        // sound has to stand for a moment first, and ends the words
        assert!(!t.ready()); t.full = Some(Instant::now() - Duration::from_millis(700)); assert!(t.ready()); t.plays(&a); assert_eq!(a.note(), ""); t.late(); t.full = Some(Instant::now() - Duration::from_millis(700)); assert!(!t.ready());
        assert!(!t.stuck()); t.silent = Some(Instant::now() - Duration::from_secs(21)); assert!(t.stuck());
    }
    /// A small station with a song title in its stream. `secs`: it hangs up after so much sound. Gives its address, how often it was asked and how many listen now.
    fn station(secs: f32) -> (String, Arc<AtomicU32>, Arc<AtomicU32>) {
        let o = Command::new("ffmpeg").args(["-v", "error", "-f", "lavfi", "-i", "sine=f=300:d=4", "-b:a", "128k", "-f", "mp3", "-"]).output().unwrap().stdout; assert!(o.len() > 50_000);
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); let url = format!("{LIVE}http://{}/live", l.local_addr().unwrap()); let (asked, on) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicU32::new(0))); let (a, n) = (asked.clone(), on.clone());
        std::thread::spawn(move || for s in l.incoming() {
            let (mut s, o, n) = (s.unwrap(), o.clone(), n.clone()); a.fetch_add(1, Relaxed);
            std::thread::spawn(move || {
                let mut b = [0u8; 2000]; let _ = s.read(&mut b); n.fetch_add(1, Relaxed); let _ = s.write_all(b"HTTP/1.0 200 OK\r\nContent-Type: audio/mpeg\r\nicy-name: Test\r\nicy-metaint: 8000\r\n\r\n");
                let mut meta = b"\x02StreamTitle='Ann - One';".to_vec(); meta.resize(33, 0); let mut left = secs;
                for (k, c) in o.chunks_exact(8000).cycle().enumerate() { if left <= 0.0 { break; } left -= 0.5; if s.write_all(c).and_then(|_| s.write_all(if k == 0 { &meta } else { &[0] })).is_err() { break; } std::thread::sleep(Duration::from_millis(if k < 4 { 10 } else { 250 })); }
                n.fetch_sub(1, Relaxed);
            });
        });
        (url, asked, on)
    }
    fn play(url: &str) -> (Arc<Shared>, std::thread::JoinHandle<()>) {
        let sh = Arc::new(Shared::default()); sh.queue(vec![0], Some(0)); sh.repeat.store(1, Relaxed); *sh.guest.lock().unwrap() = Some((url.into(), "Test".into(), String::new())); sh.pick.store(GUEST, Relaxed); sh.playing.store(true, Relaxed);
        let s = sh.clone(); (sh, std::thread::spawn(move || run(s, Songs::new(vec!["/none/a.mp3".into()]), None)))
    }
    fn until(what: &str, secs: u64, f: impl Fn() -> bool) { let t = Instant::now(); while !f() { assert!(t.elapsed().as_secs() < secs, "not in time: {what}"); std::thread::sleep(Duration::from_millis(20)); } }
    #[test]
    fn a_station_is_live() {
        let (url, asked, on) = station(1e9); let (sh, h) = play(&url);
        until("sound", 15, || sh.at.load(Relaxed) > 500 && sh.level.load(Relaxed) > 20); until("title", 5, || *sh.air.title.lock().unwrap() == "Ann - One");
        // it has no end and no place, and jumps do nothing
        sh.jump.store(10, Relaxed); sh.dj.store(true, Relaxed); std::thread::sleep(Duration::from_millis(1500)); assert_eq!((sh.length.load(Relaxed), sh.spot.load(Relaxed), asked.load(Relaxed), sh.ready.load(Relaxed)), (0, 0, 1, false)); sh.dj.store(false, Relaxed);
        // paused, nothing is loaded any more; play is a new connection
        sh.playing.store(false, Relaxed); until("let go", 8, || on.load(Relaxed) == 0); std::thread::sleep(Duration::from_millis(800)); assert_eq!(asked.load(Relaxed), 1);
        sh.playing.store(true, Relaxed); until("live again", 15, || asked.load(Relaxed) == 2 && sh.at.load(Relaxed) > 300);
        // the app ends: so does the connection
        sh.stop.store(true, Relaxed); h.join().unwrap(); until("closed", 8, || on.load(Relaxed) == 0);
    }
    #[test]
    fn a_station_that_breaks_off_is_given_up() {
        let (url, asked, _) = station(1.0); let (sh, h) = play(&url); until("given up", 90, || !sh.playing.load(Relaxed)); std::thread::sleep(Duration::from_secs(3));
        // it stays on the screen with a word about it, and no song starts instead
        assert_eq!((asked.load(Relaxed), sh.playing.load(Relaxed), sh.loading.load(Relaxed), sh.lost.load(Relaxed), sh.song.load(Relaxed)), (5, false, false, false, 0)); assert!(sh.guest.lock().unwrap().is_some() && sh.air.note().starts_with("no sound"));
        // Q asks once more
        sh.playing.store(true, Relaxed); until("asked again", 5, || asked.load(Relaxed) == 6); sh.stop.store(true, Relaxed); h.join().unwrap();
    }
}
