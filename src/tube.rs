//! The YouTube page: words typed, songs found, one played from its link. Nothing is saved.
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::Instant;

const HELPER: &str = concat!(include_str!("yt.py"), "\nrun()\n");

#[derive(Clone, Debug, PartialEq)]
pub struct Hit { pub id: String, pub title: String, pub channel: String, pub secs: u32 }
#[derive(Debug, PartialEq)]
pub enum Said { Ready, Hit(Hit), End, File { path: String, title: String, artist: String }, Kept(String), Part(u32), Wrong(String), Done(String, String), Note(String), Tell(String), Gone }
fn parse(l: &str) -> Option<Said> {
    let v: Vec<&str> = l.trim_end_matches(['\n', '\r']).split('\t').collect();
    Some(match (v[0], v.len()) {
        ("I", _) => Said::Ready, ("E", _) => Said::End, ("K", 3) => Said::Kept(v[2].into()),
        ("R", 5) => Said::Hit(Hit { id: v[1].into(), title: v[2].into(), channel: v[3].into(), secs: v[4].parse().ok()? }),
        ("F", 4..) => Said::File { path: v[2].into(), title: v[3].into(), artist: v.get(4).unwrap_or(&"").to_string() },
        ("D", 4) => Said::Done(v[2].into(), v[3].into()), ("N", 2) => Said::Note(v[1].into()), ("T", 2) => Said::Tell(v[1].into()), ("P", 2) => Said::Part(v[1].parse().ok()?), ("X", 2) => Said::Wrong(v[1].into()), _ => return None,
    })
}
#[derive(Default)]
#[allow(dead_code)]
pub struct Tube { pub words: String, asked: String, pub hits: Vec<Hit>, pub pick: usize, pub note: String, pub busy: bool, /** A song just saved: its file. */ pub kept: Option<String>, kid: Option<(Child, Receiver<Said>)>, ready: bool, wait: Option<String>,
    /** A song that plays from a link is on the disk now: the link and the file. */ pub done: Option<(String, String)>, /** Since when the page is closed; the helper stays a while. */ shut: Option<Instant>, loads: bool, /** The chosen song rests since then; looked up already. */ rest: Option<Instant>, seen: Vec<String>, /** The song asked for last, and that it got a second link already. */ last: String, again: bool }
impl Tube {
    /// Starts the helper; it needs some seconds, meanwhile the user types.
    pub fn open(&mut self) {
        self.shut = None; if self.kid.is_some() { return; }
        use std::os::unix::process::CommandExt;
        let mut c = Command::new("nice");
        // SAFETY: prctl is async-signal-safe. The helper must not outlive the app.
        unsafe { c.pre_exec(|| { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL); Ok(()) }); }
        let Ok(mut k) = c.args(["-n", "10", "python3", "-u", "-c", HELPER]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { self.note = "python3 is missing".into(); return };
        let (tx, rx) = channel();
        let o = BufReader::new(k.stdout.take().unwrap());
        std::thread::spawn(move || { for l in o.lines().map_while(Result::ok) { if let Some(s) = parse(&l) { if tx.send(s).is_err() { return; } } } let _ = tx.send(Said::Gone); });
        self.kid = Some((k, rx)); self.ready = false; self.note = "Getting ready...".into();
    }
    /// The page closes. The helper stays: a song may still load, and the next search starts at once.
    pub fn close(&mut self) { if self.kid.is_none() || !self.ready { self.end(); return; } self.shut = Some(Instant::now()); (self.busy, self.rest) = (false, None); self.note.clear(); }
    /// The link of the song gave no sound. A new one often does: asked for once, then it is up to the user.
    pub fn lost(&mut self) {
        self.open();
        if self.again || self.last.is_empty() { self.note = "YouTube refused this song. Try later".into(); return; }
        self.again = true; let l = format!("G {}", self.last); self.ask(l, "Trying a new link...");
    }
    fn end(&mut self) { if let Some((mut k, _)) = self.kid.take() { let _ = k.kill(); let _ = k.wait(); } (self.busy, self.ready, self.wait, self.loads, self.shut, self.rest) = (false, false, None, false, None, None); self.note.clear(); }
    fn ask(&mut self, l: String, note: &str) {
        self.note = note.into(); self.busy = true;
        if !self.ready { self.wait = Some(l); return; }
        self.tell(l);
    }
    fn tell(&mut self, l: String) { if let Some((k, _)) = &mut self.kid { let _ = k.stdin.as_mut().unwrap().write_all((l + "\n").as_bytes()); } }
    /// Enter: searches new words, or fetches the chosen song.
    pub fn enter(&mut self) {
        let w = self.words.trim().to_string();
        if self.busy || w.is_empty() { return; }
        if w != self.asked { self.asked = w.clone(); self.hits.clear(); self.seen.clear(); self.pick = 0; self.ask(format!("S {w}"), "Searching..."); }
        else if let Some(h) = self.hits.get(self.pick) { (self.last, self.again) = (h.id.clone(), false); let l = format!("G {}", h.id); self.ask(l, "Starting..."); }
    }
    pub fn go(&mut self, by: i32) { if !self.hits.is_empty() { self.pick = (self.pick as i32 + by).rem_euclid(self.hits.len() as i32) as usize; self.rest = Some(Instant::now()); } }
    pub fn key(&mut self, code: u16) {
        if code == 14 { self.words.pop(); }
        if let Some(c) = crate::keys::letter(code) && self.words.len() < 60 { self.words.push(c); }
    }
    /// What the helper said since last time. A song to play, with title and artist.
    pub fn poll(&mut self) -> Option<(String, String, String)> {
        if self.shut.is_some_and(|t| t.elapsed().as_secs() > if self.loads { 900 } else { 120 }) { self.end(); return None; }
        // the song somebody points at is looked up already: Enter then only has to play it
        if self.rest.is_some_and(|t| t.elapsed().as_millis() > 500) && !self.busy && self.shut.is_none() {
            self.rest = None; if let Some(h) = self.hits.get(self.pick) && !self.seen.contains(&h.id) && self.seen.len() < 6 { let i = h.id.clone(); self.seen.push(i.clone()); self.tell(format!("W {i}")); }
        }
        loop {
            let s = self.kid.as_ref()?.1.try_recv().ok()?;
            match s {
                Said::Ready => { self.ready = true; self.note.clear(); if let Some(l) = self.wait.take() { let n = if l.starts_with('S') { "Searching..." } else { "Fetching..." }; self.ask(l, n); } }
                Said::Hit(h) => self.hits.push(h),
                Said::End => { self.busy = false; self.rest = Some(Instant::now()); self.note = if self.hits.is_empty() { "Nothing found".into() } else { String::new() }; }
                Said::Part(p) => if self.shut.is_none() { self.note = if p > 99 { "Finishing...".into() } else { format!("Saving {p}%") } },
                Said::Done(l, f) => { self.loads = false; if !f.is_empty() { self.done = Some((l, f)); } }
                Said::Tell(m) => if self.shut.is_none() { self.note = m; },
                Said::Note(m) => eprintln!("tube: {m}"),
                Said::Kept(p) => { self.busy = false; self.kept = Some(p); self.note = "Saved to Music/YouTube".into(); }
                Said::Wrong(m) => { self.busy = false; self.asked.clear(); if self.shut.is_none() { self.note = m; } }
                Said::Gone => { let (open, began, said) = (self.shut.is_none(), self.ready, std::mem::take(&mut self.note)); self.end(); self.asked.clear();
                    // why it never began was said already
                    if open { self.note = if began || said.is_empty() || said.ends_with("...") { "YouTube helper stopped".into() } else { said }; } return None; }
                Said::File { path, title, artist } => { self.loads = true; if self.shut.is_some() { continue; } self.busy = false; self.note.clear(); return Some((path, title, artist)); }
            }
        }
    }
}
impl Drop for Tube { fn drop(&mut self) { self.end(); } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn typing_and_lines() {
        let mut t = Tube::default();
        for c in [37, 24, 19, 32, 57, 2, 11, 50, 14, 59, 200] { t.key(c); }
        assert_eq!(t.words, "kord 10");
        assert_eq!(parse("R\tab\tSong\tWho\t61\n"), Some(Said::Hit(Hit { id: "ab".into(), title: "Song".into(), channel: "Who".into(), secs: 61 })));
        assert_eq!(parse("F\tab\t/x/ab.m4a\tSong\t"), Some(Said::File { path: "/x/ab.m4a".into(), title: "Song".into(), artist: "".into() }));
        assert_eq!((parse("junk"), parse("R\tab"), parse("P\tx")), (None, None, None));
        assert_eq!(parse("K\tab\t/m/YouTube/A [ab].m4a\n"), Some(Said::Kept("/m/YouTube/A [ab].m4a".into())));
        assert_eq!((parse("D\tab\thttps://x\t/c/ab.m4a"), parse("D\tab\t\t"), parse("N\toh")), (Some(Said::Done("https://x".into(), "/c/ab.m4a".into())), Some(Said::Done(String::new(), String::new())), Some(Said::Note("oh".into()))));
        assert_eq!(parse("T\tGetting it\n"), Some(Said::Tell("Getting it".into())));
        t.enter(); t.go(1);
        assert!(t.poll().is_none());
    }
    #[test]
    fn a_refused_song_gets_one_new_link() {
        // a helper that is still starting: what is asked waits
        let mut k = Command::new("cat").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap(); let _ = k.stdout.take();
        let mut t = Tube::default(); t.kid = Some((k, channel().1)); t.last = "ab".into();
        t.lost(); assert_eq!((t.busy, t.wait.take().as_deref(), t.note.as_str()), (true, Some("G ab"), "Trying a new link..."));
        t.busy = false; t.lost(); assert_eq!((t.busy, t.wait.is_none()), (false, true)); assert!(t.note.contains("refused"));
    }
}
