//! What played last, so it is there again when the app is opened, ready to go on.
use std::path::{Path, PathBuf};

/// Another file than those of the library, with its title, its artist and its place in ms.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Guest { pub path: String, pub title: String, pub artist: String, pub at: u32, pub long: u32 }
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Last {
    /// The song of the library, its place in ms and its length in seconds (0: not known), the song after it, the folder it was played from.
    pub path: String, pub at: u32, pub long: u32, pub next: String, pub folder: String,
    pub guest: Option<Guest>,
}
/// Where to go on: a song's number and its place in ms.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Place { pub song: u32, pub at: u32 }
/// This close to its end a song counts as heard.
const REST: u32 = 5000;
fn over(at: u32, long: u32) -> bool { long > 0 && at + REST > long * 1000 }
impl Guest { pub fn over(&self) -> bool { over(self.at, self.long) } }
impl Last {
    pub fn text(&self) -> String {
        let mut o = format!("song {}\nat {}\nlong {}\nnext {}\nfolder {}\n", self.path, self.at, self.long, self.next, self.folder);
        if let Some(g) = &self.guest { o += &format!("guest {}\ntitle {}\nartist {}\nguest-at {}\nguest-long {}\n", g.path, g.title, g.artist, g.at, g.long); }
        o
    }
    /// Nothing if there is no song in it.
    pub fn read(t: &str) -> Option<Last> {
        let mut l = Last::default(); let mut g = Guest::default();
        for (k, v) in t.lines().filter_map(|l| l.split_once(' ')) {
            let n = || v.parse().unwrap_or(0); let s = || v.to_string();
            match k { "song" => l.path = s(), "at" => l.at = n(), "long" => l.long = n(), "next" => l.next = s(), "folder" => l.folder = s(), "guest" => g.path = s(), "title" => g.title = s(), "artist" => g.artist = s(), "guest-at" => g.at = n(), "guest-long" => g.long = n(), _ => {} }
        }
        if !g.path.is_empty() { l.guest = Some(g); }
        (!l.path.is_empty()).then_some(l)
    }
    /// `order`: the songs of its folder as they play, `find`: the number of a file. A song that is gone gives way to the one
    /// after it.
    pub fn place(&self, order: &[u32], find: impl Fn(&str) -> Option<u32>) -> Place {
        let first = order.first().copied().unwrap_or(0); let has = |p: &str| find(p).filter(|n| order.contains(n));
        match has(&self.path) {
            Some(n) if over(self.at, self.long) => Place { song: crate::player::step(order, n as i32, 1, order.len().max(1) as i32) as u32, at: 0 },
            Some(n) => Place { song: n, at: self.at },
            None => Place { song: has(&self.next).unwrap_or(first), at: 0 },
        }
    }
}
/// Writes it, but only what is new, and beside the app: a slow card never holds up a picture. The old file stays whole until
/// the new one is there.
pub struct Pen { file: PathBuf, had: String, work: Option<std::thread::JoinHandle<()>> }
fn put(file: &Path, t: &str) { let new = file.with_extension("new"); if std::fs::write(&new, t).is_ok() { let _ = std::fs::rename(&new, file); } }
impl Pen {
    pub fn new(file: PathBuf, had: String) -> Pen { Pen { file, had, work: None } }
    pub fn write(&mut self, l: &Last) {
        let t = l.text(); if t == self.had || self.work.as_ref().is_some_and(|w| !w.is_finished()) { return; }
        self.had = t.clone(); let f = self.file.clone(); self.work = Some(std::thread::spawn(move || put(&f, &t)));
    }
    /// The last word, before the app ends.
    pub fn close(&mut self, l: &Last) { if let Some(w) = self.work.take() { let _ = w.join(); } let t = l.text(); if t != self.had { put(&self.file, &t); self.had = t; } }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn last() -> Last { Last { path: "/m/a b/two.mp3".into(), at: 83_500, long: 200, next: "/m/a b/three.mp3".into(), folder: "a b".into(), guest: None } }
    #[test]
    fn it_reads_what_it_wrote() {
        let mut l = last(); assert_eq!(Last::read(&l.text()), Some(l.clone()));
        l.guest = Some(Guest { path: "/c/x.m4a".into(), title: "A  title".into(), artist: String::new(), at: 9, long: 0 }); l.folder.clear(); assert_eq!(Last::read(&l.text()), Some(l));
        for t in ["", "song \nat 5\n", "nonsense", "at x"] { assert_eq!(Last::read(t), None); }
        assert_eq!(Last::read("song /m/a.mp3\nat -4\nlong\n").unwrap(), Last { path: "/m/a.mp3".into(), ..Last::default() });
    }
    #[test]
    fn where_it_goes_on() {
        let all = ["/m/a b/one.mp3", "/m/a b/two.mp3", "/m/a b/three.mp3", "/m/c/four.mp3"]; let find = |p: &str| all.iter().position(|a| *a == p).map(|i| i as u32); let order = [0, 1, 2]; let mut l = last();
        assert_eq!(l.place(&order, find), Place { song: 1, at: 83_500 });
        // close to its end: the next one, from the last to the first too
        l.at = 195_100; assert_eq!(l.place(&order, find), Place { song: 2, at: 0 }); l.at = 194_900; assert_eq!(l.place(&order, find).at, 194_900); l.long = 0; l.at = 400_000; assert_eq!(l.place(&order, find).at, 400_000);
        assert_eq!(Last { path: all[2].into(), at: 199_000, long: 200, ..last() }.place(&order, find).song, 0);
        // gone: the one after it; that one gone too, or in another folder: the first
        l = Last { path: "/m/a b/old.mp3".into(), ..last() }; assert_eq!(l.place(&order, find), Place { song: 2, at: 0 }); l.next = all[3].into(); assert_eq!(l.place(&order, find), Place { song: 0, at: 0 });
        assert_eq!(l.place(&[0, 1, 2, 3], find).song, 3);
    }
    #[test]
    fn the_file_is_written_only_when_something_changed() {
        let f = std::env::temp_dir().join(format!("sin-last-{}", std::process::id())); let mut p = Pen::new(f.clone(), String::new()); let mut l = last();
        p.write(&l); p.close(&l); assert_eq!(Last::read(&std::fs::read_to_string(&f).unwrap()), Some(l.clone()));
        std::fs::remove_file(&f).unwrap(); p.write(&l); p.close(&l); assert!(!f.exists()); l.at += 1; p.close(&l); assert_eq!(Last::read(&std::fs::read_to_string(&f).unwrap()), Some(l)); let _ = std::fs::remove_file(&f);
    }
}
