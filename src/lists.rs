//! The user's own playlists: a file for each one in the folder "playlists", NAME.m3u8, as other players know them too. The
//! name of a list is the name of its file. A song is a path below the music folder.
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// How many letters a typed name may have.
pub const LONG: usize = 24;
/// A bigger file is no playlist.
const BIG: u64 = 4 << 20;
/// A song as it stands in the file, with the remarks above it: a list from another player keeps what it had. The path is
/// the one below the music folder.
struct Entry { text: Vec<u8>, path: String }
struct List { name: String, file: PathBuf, all: Vec<Entry> }
/// What the thread beside the app has to do. One after the other, so a list never falls back to an older one.
enum Job { Write(PathBuf, Vec<u8>), Move(PathBuf, PathBuf), Gone(PathBuf) }
pub struct Lists { dir: PathBuf, root: String, all: Vec<List>, /** Names of files that are there but can't be read: no new list may take their place. */ bad: Vec<String>,
    pen: Option<(mpsc::Sender<Job>, std::thread::JoinHandle<()>)>, /** Something could not be written. */ pub failed: Arc<AtomicBool> }

/// A name as it may be typed or stand in a file, made fit for a file. Empty: there is nothing left of it.
pub fn safe(name: &str) -> String {
    let t: String = name.chars().map(|c| match c { '/' | '\\' => '-', c if c.is_control() => ' ', c => c }).collect();
    t.trim_start_matches(|c: char| c == '.' || c.is_whitespace()).chars().take(LONG).collect::<String>().trim_end().into()
}
/// A name as the pages show it. The x keeps clean() from taking a "nightcore" in front for a tag of a song.
pub fn label(name: &str) -> String { let t = crate::gfx::F.clean(&format!("x{name}")); t.strip_prefix('x').unwrap_or(&t).trim().to_uppercase() }
/// The path below the music folder. A path that leads elsewhere stays as it is, and fits no song.
fn inside(line: &str, root: &str) -> String { let mut l = line.strip_prefix(root).unwrap_or(line); while let Some(r) = l.strip_prefix("./") { l = r; } l.into() }
fn read(b: &[u8], root: &str) -> Vec<Entry> {
    let (mut all, mut text) = (vec![], vec![]);
    for l in b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(b).split(|c| *c == b'\n') {
        let l = l.strip_suffix(b"\r").unwrap_or(l); if l.trim_ascii().is_empty() || l.starts_with(b"#EXTM3U") { continue; }
        text.extend(l); text.push(b'\n'); if l[0] != b'#' { all.push(Entry { text: std::mem::take(&mut text), path: inside(&String::from_utf8_lossy(l), root) }); }
    }
    all
}
/// Beside the old file first, and on the card for sure before it takes its place: whenever the power goes, one of them is whole.
pub fn put(file: &Path, b: &[u8]) -> std::io::Result<()> {
    use std::io::Write; if let Some(d) = file.parent() { std::fs::create_dir_all(d)?; }
    let new = file.with_extension("new"); let mut f = std::fs::File::create(&new)?; f.write_all(b)?; f.sync_all()?; std::fs::rename(&new, file)?;
    if let Some(d) = file.parent().and_then(|d| std::fs::File::open(d).ok()) { let _ = d.sync_all(); } Ok(())
}
impl Lists {
    /// Reads all of them. What can't be read is left alone.
    pub fn load(dir: PathBuf, root: &str) -> Lists {
        let mut l = Lists { dir, root: root.into(), all: vec![], bad: vec![], pen: None, failed: Arc::default() };
        let mut files: Vec<PathBuf> = std::fs::read_dir(&l.dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("m3u8")) && !p.file_name().unwrap_or_default().to_string_lossy().starts_with('.')).collect(); files.sort();
        for file in files {
            let name: String = file.file_stem().unwrap_or_default().to_string_lossy().chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
            let text = std::fs::metadata(&file).ok().filter(|m| m.is_file() && m.len() <= BIG).and_then(|_| std::fs::read(&file).ok());
            match text { Some(b) if !l.all.iter().any(|a| a.name == name) => l.all.push(List { all: read(&b, root), name, file }), _ => { eprintln!("playlists: can't read {}", file.display()); l.bad.push(name); } }
        }
        l.sort(""); l
    }
    /// A to Z. Gives back the place of this one.
    fn sort(&mut self, name: &str) -> usize { self.all.sort_by_cached_key(|l| (l.name.to_lowercase(), l.name.clone())); self.all.iter().position(|l| l.name == name).unwrap_or(0) }
    pub fn bad(&self) -> Vec<String> { self.bad.clone() }
    /// The lists with their songs by number, in the order in which they came in, for Shelves. The name of a list begins with a
    /// slash there, which no folder can have. A song that is not on the card now is left out, and one that stands there twice is there once.
    pub fn songs(&self, number: &HashMap<&str, u32>) -> Vec<(String, Vec<u32>)> {
        self.all.iter().map(|l| { let mut had = HashSet::new(); (format!("/{}", l.name), l.all.iter().filter_map(|e| number.get(e.path.as_str()).copied()).filter(|n| had.insert(*n)).collect()) }).collect()
    }
    /// The next ones change the list and leave the file to the thread. The name was looked at by Shelves::fits.
    pub fn add(&mut self, name: &str) -> usize { self.all.push(List { name: name.into(), file: self.dir.join(format!("{name}.m3u8")), all: vec![] }); let k = self.sort(name); self.save(k); k }
    pub fn rename(&mut self, k: usize, name: &str) -> usize {
        let to = self.dir.join(format!("{name}.m3u8")); let l = &mut self.all[k]; if l.name == name { return k; }
        l.name = name.into(); let from = std::mem::replace(&mut l.file, to.clone()); self.job(Job::Move(from, to)); self.sort(name)
    }
    pub fn remove(&mut self, k: usize) { let f = self.all.remove(k).file; self.job(Job::Gone(f)); }
    /// The song comes into the list, or leaves it if it is there. Says whether it is in it now. None: its name can't stand in such a file.
    pub fn put(&mut self, k: usize, path: &str) -> Option<bool> {
        if path.contains(['\n', '\r']) { return None; }
        let l = &mut self.all[k].all; let n = l.len(); l.retain(|e| e.path != path); let new = l.len() == n;
        // a name that begins like a remark
        if new { l.push(Entry { text: format!("{}{path}\n", if path.starts_with('#') { "./" } else { "" }).into(), path: path.into() }); }
        self.save(k); Some(new)
    }
    fn save(&mut self, k: usize) { let l = &self.all[k]; let b = l.all.iter().fold(b"#EXTM3U\n".to_vec(), |mut b, e| { b.extend(&e.text); b }); let f = l.file.clone(); self.job(Job::Write(f, b)); }
    fn job(&mut self, j: Job) {
        let f = &self.failed; let (send, _) = self.pen.get_or_insert_with(|| { let (send, jobs) = mpsc::channel(); let f = f.clone(); (send, std::thread::spawn(move || for j in jobs {
            let r = match &j { Job::Write(f, b) => put(f, b), Job::Move(a, b) => std::fs::rename(a, b), Job::Gone(f) => std::fs::remove_file(f) }; if let Err(e) = r { eprintln!("playlists: {e}"); f.store(true, Relaxed); }
        })) }); let _ = send.send(j);
    }
    /// Waits until everything is on the card, before the app ends.
    pub fn close(&mut self) { if let Some((send, work)) = self.pen.take() { drop(send); let _ = work.join(); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::find::Shelves;
    const ALL: [&str; 5] = ["rock/a.mp3", "rock/b.mp3", "c.mp3", "#1 hit.mp3", "jazz/Ünï.mp3"];
    fn numbers() -> HashMap<&'static str, u32> { ALL.iter().enumerate().map(|(i, p)| (*p, i as u32)).collect() }
    fn dir(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("sin-lists-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); d }
    fn text(d: &Path, n: &str) -> String { std::fs::read_to_string(d.join(n)).unwrap() }
    #[test]
    fn what_is_written_comes_back_in_its_order() {
        let d = dir("order"); let mut l = Lists::load(d.clone(), "/m/"); assert!(l.songs(&numbers()).is_empty());
        assert_eq!((l.add("night"), l.add("car")), (0, 0)); for s in [4, 0, 3] { assert_eq!(l.put(0, ALL[s]), Some(true)); } assert_eq!(l.put(1, ALL[0]), Some(true)); assert_eq!(l.put(0, "a\nb.mp3"), None);
        l.close(); assert_eq!(text(&d, "car.m3u8"), "#EXTM3U\njazz/Ünï.mp3\nrock/a.mp3\n./#1 hit.mp3\n");
        let mut l = Lists::load(d.clone(), "/m/"); assert_eq!(l.songs(&numbers()), [("/car".to_string(), vec![4, 0, 3]), ("/night".into(), vec![0])]);
        // out again, another name, and gone
        assert_eq!(l.put(0, ALL[0]), Some(false)); assert_eq!(l.rename(0, "zoo"), 1); l.remove(0); l.close();
        assert_eq!(text(&d, "zoo.m3u8"), "#EXTM3U\njazz/Ünï.mp3\n./#1 hit.mp3\n"); assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1); assert!(!l.failed.load(Relaxed)); let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn lists_made_by_hand_and_broken_ones() {
        let d = dir("hand"); std::fs::create_dir_all(d.join("folder.m3u8")).unwrap();
        // absolute, from Windows, with remarks, twice the same, one song that is missing and one that lies elsewhere
        std::fs::write(d.join("Hand.m3u8"), "\u{feff}#EXTM3U\r\n#EXTINF:9,B\r\n/m/rock/b.mp3\r\n\r\ngone.mp3\r\n./c.mp3\r\n/x/a.mp3\r\nc.mp3\r\n").unwrap();
        std::fs::write(d.join("broken.m3u8"), [0u8, 255, 254, b'\n', 0, 7]).unwrap(); std::fs::write(d.join("empty.m3u8"), "").unwrap(); std::fs::write(d.join("half.new"), "c.mp3").unwrap(); std::fs::write(d.join("._Hand.m3u8"), "c.mp3").unwrap();
        let mut l = Lists::load(d.clone(), "/m/"); assert_eq!(l.songs(&numbers()), [("/broken".to_string(), vec![]), ("/empty".into(), vec![]), ("/Hand".into(), vec![1, 2])]); assert_eq!(l.bad(), ["folder"]);
        // what is missing or strange stays in the file
        l.put(2, ALL[0]); l.put(0, ALL[2]); l.close(); assert_eq!(text(&d, "Hand.m3u8"), "#EXTM3U\n#EXTINF:9,B\n/m/rock/b.mp3\ngone.mp3\n./c.mp3\n/x/a.mp3\nc.mp3\nrock/a.mp3\n"); assert!(std::fs::read(d.join("broken.m3u8")).unwrap().starts_with(b"#EXTM3U\n\0\xff\xfe\n"));
        // both of them leave, and the song that was missing is back
        l.put(2, ALL[2]); l.close(); assert!(!text(&d, "Hand.m3u8").contains("c.mp3\n/x")); let mut n = numbers(); n.insert("gone.mp3", 9); assert_eq!(l.songs(&n)[2].1, [1, 9, 0]);
        // no folder can be written there: it is said, and nothing stops
        std::fs::write(d.join("file"), "").unwrap(); let mut l = Lists::load(d.join("file"), "/m/"); l.add("x"); l.close(); assert!(l.failed.load(Relaxed)); let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn names_are_safe_and_there_only_once() {
        assert_eq!(["../a/b", " .. x ", "...", "", "a\tb ", &"w".repeat(30)].map(safe), ["-a-b", "x", "", "", "a b", &"w".repeat(24)]);
        assert_eq!((label("nightcore mix"), label("Ünï"), label("chill")), ("NIGHTCORE MIX".into(), "ÜNÏ".into(), "CHILL".into()));
        let s = Shelves::new(&["rock", "rock", ""], "").with(vec![("/Rock".into(), vec![2]), ("/x".into(), vec![])], vec!["Bad".into()], "/Rock");
        // the folder rock is no obstacle, a list of that name is; its own name in other letters is fine
        assert_eq!(s.fits("jazz ", None), Ok("jazz".into())); for n in ["rock", "X", "bad", " ", "."] { assert!(s.fits(n, None).is_err(), "{n}"); } assert_eq!(s.fits("ROCK", Some(0)), Ok("ROCK".into())); assert!(s.fits("x", Some(0)).is_err());
    }
    #[test]
    fn a_folder_of_the_same_name_is_another_one() {
        let s = |from: &str| Shelves::new(&["rock", "rock", "", "", "jazz"], from).with(vec![("/rock".into(), vec![4, 0])], vec![], from);
        // old files name a folder, and a list that is gone means all songs
        assert_eq!([("rock", 1), ("/rock", 3), ("", 0), ("/gone", 0), ("gone", 0)].map(|(n, i)| s(n).from == i), [true; 5]); let s = s("/rock"); assert_eq!((s.name(1), s.name(3), s.title(3)), ("rock", "/rock", "rock"));
        let all = || (vec![0, 1, 2, 3, 4], vec!["a", "b", "c", "d", "e"]); assert_eq!(s.only(1, true, all()), (vec![0, 1], vec!["a", "b"]));
        // as added, or in the order of the sort
        assert_eq!(s.only(3, true, all()), (vec![4, 0], vec!["e", "a"])); assert_eq!(s.only(3, false, all()).0, [0, 4]); assert!(s.only(9, true, all()).0.is_empty());
        assert_eq!((s.on(0), s.of(0), s.has(0, 4), s.has(0, 1), s.has(7, 1)), (3, 1, true, false, false));
    }
}
