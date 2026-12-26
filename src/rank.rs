//! Listens to a few pieces of every song and tells how good it will sound, and how well the room suits it.
use crate::dsp::{spectra, FRAME};
use std::collections::HashMap;
use std::process::{Command, Stdio};

/// What is known of a song. `top`: where a coder cut the treble, in Hz (20000: nothing missing).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info { pub size: u64, pub kbps: u32, pub secs: u32, pub top: u32, pub clip: f32, pub crest: f32, pub loud: f32, pub range: f32, pub side: f32, pub alike: f32, pub bass: f32, pub codec: String,
    /// From the tags, empty if there are none.
    pub title: String, pub artist: String }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sort { File, Sound, Room, Rate, Moves, Bass, Loud, Length, Newest, Title }
pub const SORTS: [(Sort, &str); 10] = [(Sort::File, "Album order"), (Sort::Sound, "Best sound"), (Sort::Room, "Best in 3D"), (Sort::Rate, "Bit rate"), (Sort::Moves, "Most dynamic"), (Sort::Bass, "Most bass"), (Sort::Loud, "Loudest"), (Sort::Length, "Longest"), (Sort::Newest, "Newest"), (Sort::Title, "A to Z")];

/// Straight lines through points.
fn line(v: f32, p: &[(f32, f32)]) -> f32 {
    if v <= p[0].0 { return p[0].1; }
    for w in p.windows(2) { if v <= w[1].0 { return w[0].1 + (w[1].1 - w[0].1) * (v - w[0].0) / (w[1].0 - w[0].0); } }
    p[p.len() - 1].1
}
impl Info {
    /// A bit rate as an MP3 would need it: newer coders do more with less.
    pub fn fair_rate(&self) -> f32 { self.kbps as f32 * match self.codec.as_str() { "opus" => 1.7, "aac" | "vorbis" => 1.3, "flac" | "alac" => 9.0, c if c.starts_with("pcm") => 9.0, _ => 1.0 } }
    /// 0 to 100: treble that is still there, not squashed into the ceiling, room between loud and soft, bit rate.
    pub fn sound(&self) -> u32 {
        (0.45 * line(self.top as f32, &[(11000.0, 0.0), (15000.0, 40.0), (16000.0, 55.0), (18000.0, 78.0), (19000.0, 92.0), (20000.0, 100.0)]) + 0.25 * line(self.clip, &[(0.01, 100.0), (0.3, 85.0), (2.0, 55.0), (6.0, 25.0), (12.0, 0.0)])
            + 0.18 * line(self.crest, &[(3.0, 0.0), (6.0, 35.0), (9.0, 75.0), (12.0, 100.0)]) + 0.12 * line(self.fair_rate(), &[(64.0, 0.0), (128.0, 45.0), (192.0, 75.0), (256.0, 92.0), (320.0, 100.0)])).round() as u32
    }
    /// 0 to 100: how much is on the sides, how different left and right are, how it moves, and is it clean.
    pub fn room(&self) -> u32 {
        (0.4 * line(self.side, &[(0.01, 0.0), (0.1, 35.0), (0.2, 65.0), (0.35, 100.0)]) + 0.3 * line(self.alike, &[(0.35, 100.0), (0.6, 65.0), (0.85, 20.0), (0.98, 0.0)]) + 0.12 * line(self.range, &[(3.0, 0.0), (8.0, 60.0), (15.0, 100.0)]) + 0.18 * self.sound() as f32).round() as u32
    }
    pub fn save(&self, path: &str) -> String { format!("{path}\t{}\t{}\t{}\t{}\t{:.3}\t{:.1}\t{:.1}\t{:.1}\t{:.3}\t{:.3}\t{:.3}\t{}\t{}\t{}\n", self.size, self.kbps, self.secs, self.top, self.clip, self.crest, self.loud, self.range, self.side, self.alike, self.bass, self.codec, self.title, self.artist) }
}
/// Songs by their path below the music folder.
pub fn load(t: &str) -> HashMap<String, Info> {
    t.lines().filter_map(|l| {
        let v: Vec<&str> = l.split('\t').collect();
        if v.len() != 15 { return None; }
        let f = |i: usize| v[i].parse::<f32>().ok().filter(|x| x.is_finite());
        Some((v[0].to_string(), Info { size: v[1].parse().ok()?, kbps: v[2].parse().ok()?, secs: v[3].parse().ok()?, top: v[4].parse().ok()?, clip: f(5)?, crest: f(6)?, loud: f(7)?, range: f(8)?, side: f(9)?, alike: f(10)?, bass: f(11)?, codec: v[12].into(), title: v[13].into(), artist: v[14].into() }))
    }).collect()
}
fn tool(c: &str, a: &[&str]) -> Option<Vec<u8>> {
    {
    use std::os::unix::process::CommandExt;
    let mut k = Command::new("timeout");
    // SAFETY: prctl is async-signal-safe. `timeout` passes the signal on, so nothing outlives the app.
    unsafe { k.pre_exec(|| { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM); Ok(()) }); }
    k.args(["30", "nice", "-n", "15", c]).args(a).stdin(Stdio::null()).stderr(Stdio::null()).output()
}.ok().map(|o| o.stdout) }

pub fn check(path: &str) -> Option<Info> {
    let o = String::from_utf8_lossy(&tool("ffprobe", &["-v", "error", "-select_streams", "a:0", "-show_entries", "stream=codec_name,bit_rate:stream_tags=title,artist:format=duration,bit_rate:format_tags=title,artist", "-of", "default=nw=1", path])?).into_owned();
    // the stream's own rate comes first; a cover would count into the file's
    let get = |k: &str| o.lines().filter_map(|l| l.strip_prefix(k)).find(|v| *v != "N/A").unwrap_or("").to_string();
    let tag = |k: &str| o.lines().filter_map(|l| l.strip_prefix("TAG:")).find(|l| l.len() >= k.len() && l.is_char_boundary(k.len()) && l[..k.len()].eq_ignore_ascii_case(k)).map_or("", |l| &l[k.len()..]).replace('\t', " ");
    let secs: f32 = get("duration=").parse().ok()?;
    let mut i = Info { size: std::fs::metadata(path).ok()?.len(), kbps: get("bit_rate=").parse::<u32>().unwrap_or(0) / 1000, secs: secs.round() as u32, codec: get("codec_name="), title: tag("title="), artist: tag("artist="), ..Default::default() };
    let mut x: Vec<[f32; 2]> = vec![];
    for k in 0..4 {
        let (at, len) = if secs < 48.0 { (secs * k as f32 / 4.0, secs / 4.0) } else { (secs * (0.15 + 0.2 * k as f32), 12.0) };
        let b = tool("ffmpeg", &["-v", "error", "-nostdin", "-threads", "1", "-ss", &format!("{at:.1}"), "-t", &format!("{len:.1}"), "-i", path, "-vn", "-f", "s16le", "-ac", "2", "-ar", "48000", "-"])?;
        x.extend(b.chunks_exact(4).map(|b| [i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0, i16::from_le_bytes([b[2], b[3]]) as f32 / 32768.0]));
    }
    hear(&x, &mut i).then_some(i)
}
/// The numbers from the samples at 48 kHz. False: no sound in them.
fn hear(x: &[[f32; 2]], out: &mut Info) -> bool {
    const K: usize = FRAME / 2;
    let (mut db, mut crest, mut rows, mut bass) = (vec![], vec![], vec![vec![]; 20], [0f32; 2]);
    let (mut mid, mut sid, mut clip, mut all) = (0f32, 0f32, 0usize, 0f32);
    let mut lr = vec![(0f32, 0f32, 0f32, 0f32); K];
    let hz = |f: f32| (f * FRAME as f32 / 48000.0) as usize;
    for b in x.chunks_exact(FRAME) {
        let e = (b.iter().map(|v| v[0] * v[0] + v[1] * v[1]).sum::<f32>() / (2 * FRAME) as f32).sqrt();
        clip += b.iter().filter(|v| v[0].abs().max(v[1].abs()) >= 0.998).count();
        if e < 0.003 { continue; }
        all += e * e; db.push(20.0 * e.log10());
        crest.push(20.0 * (b.iter().fold(0f32, |a, v| a.max(v[0].abs()).max(v[1].abs())) / e).log10());
        let [l, r] = spectra(b.try_into().unwrap());
        for k in hz(200.0)..hz(10000.0) {
            let ((a, b), (c, d)) = (l[k], r[k]);
            mid += ((a + c) / 2.0).powi(2) + ((b + d) / 2.0).powi(2); sid += ((a - c) / 2.0).powi(2) + ((b - d) / 2.0).powi(2);
            let q = &mut lr[k]; q.0 += a * c + b * d; q.1 += b * c - a * d; q.2 += a * a + b * b; q.3 += c * c + d * d;
        }
        let p = |a: f32, b: f32| (hz(a)..hz(b)).map(|k| l[k].0.powi(2) + l[k].1.powi(2) + r[k].0.powi(2) + r[k].1.powi(2)).sum::<f32>();
        bass[0] += p(47.0, 150.0); bass[1] += p(47.0, 10000.0);
        // half-kilohertz steps from 11 kHz, and the loudest of 1 to 8 kHz to compare with
        for (j, row) in rows.iter_mut().enumerate() { row.push(if j == 19 { p(1000.0, 8000.0) / 14.0 } else { p(11000.0 + 500.0 * j as f32, 11500.0 + 500.0 * j as f32) }); }
    }
    if db.len() < 20 { return false; }
    let mid_of = |v: &mut Vec<f32>, q: f32| { v.sort_by(f32::total_cmp); v[((v.len() - 1) as f32 * q) as usize] };
    let s: Vec<f32> = rows.iter_mut().map(|r| 10.0 * (mid_of(r, 0.5) + 1e-12).log10()).collect();
    // a coder leaves a cliff; music fades out slowly
    let cut = (0..17).find(|&j| s[j] - s[j + 1].max(s[19] - 75.0) > 11.0 || (s[j] - s[j + 2] > 17.0 && s[j + 1] > s[19] - 75.0));
    out.top = cut.map_or(20000, |j| 11500 + 500 * j as u32);
    out.clip = clip as f32 * 100.0 / x.len() as f32;
    out.loud = 10.0 * (all / db.len() as f32).log10();
    out.crest = mid_of(&mut crest, 0.5);
    out.range = mid_of(&mut db, 0.95) - mid_of(&mut db, 0.2);
    out.side = sid / (mid + sid).max(1e-12);
    out.alike = lr.iter().map(|q| (q.0 * q.0 + q.1 * q.1).sqrt()).sum::<f32>() / lr.iter().map(|q| (q.2 * q.3).sqrt()).sum::<f32>().max(1e-12);
    out.bass = bass[0] / bass[1].max(1e-12);
    true
}
/// Keeps every song checked and saves it. One at a time, at the lowest priority: it takes a while, once.
pub fn keep(all: std::sync::Arc<std::sync::Mutex<HashMap<String, Info>>>, fresh: std::sync::Arc<std::sync::atomic::AtomicU32>, root: String, songs: crate::player::Songs, file: std::path::PathBuf, stop: &'static std::sync::atomic::AtomicBool) {
    use std::sync::atomic::Ordering::Relaxed;
    // SAFETY: only this thread gets the lowest priority.
    unsafe { libc::setpriority(libc::PRIO_PROCESS as _, libc::syscall(libc::SYS_gettid) as _, 19); }
    let save = || { let mut o: Vec<String> = all.lock().unwrap().iter().map(|(k, i)| i.save(k)).collect(); o.sort(); let t = file.with_extension("new"); if std::fs::write(&t, o.concat()).is_ok() { let _ = std::fs::rename(t, &file); } };
    let mut new = 0;
    let mut n = 0;
    while n < songs.len() {
        let p = songs.get(n); n += 1;
        if stop.load(Relaxed) { break; }
        let Some(r) = p.strip_prefix(&root) else { continue };
        let size = std::fs::metadata(p).map_or(0, |m| m.len());
        if all.lock().unwrap().get(r).is_some_and(|i| i.size == size) { continue; }
        // a song without sound is remembered too, or it would be tried each time
        let i = check(p).unwrap_or(Info { size, ..Default::default() });
        if stop.load(Relaxed) { break; }
        all.lock().unwrap().insert(r.to_string(), i); new += 1; fresh.fetch_add(1, Relaxed);
        if new % 10 == 0 { save(); }
    }
    if new % 10 != 0 { save(); }
}
/// The order that was saved. The first one was called Folder until 0.3.7 and File name until 0.3.11, the last one Title.
pub fn saved(t: &str) -> usize { let t = t.trim(); SORTS.iter().position(|s| s.1 == t || matches!(t, "Folder" | "File name") && s.0 == Sort::File || t == "Title" && s.0 == Sort::Title).unwrap_or(0) }
/// The value a list shows for a song, and the number it is sorted by (bigger first).
pub fn value(s: Sort, i: Option<&Info>) -> (f32, String) {
    let Some(i) = i.filter(|i| i.secs > 0) else { return (-1e9, "...".into()) };
    match s {
        Sort::Sound => (i.sound() as f32, i.sound().to_string()), Sort::Room => (i.room() as f32, i.room().to_string()),
        Sort::Rate => (i.kbps as f32, format!("{} kbps", i.kbps)), Sort::Moves => (i.range + i.crest, format!("{:.0} dB", i.range + i.crest)),
        Sort::Bass => (i.bass, format!("{:.0}%", i.bass * 100.0)), Sort::Loud => (i.loud, format!("{:.0} dB", i.loud)),
        Sort::Length => (i.secs as f32, format!("{}:{:02}", i.secs / 60, i.secs % 60)), _ => (0.0, String::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn noise(cut: Option<f32>, wide: bool, gain: f32) -> Info {
        let (mut r, mut z) = (1u32, [[0f32; 8]; 2]);
        let mut rnd = || { r ^= r << 13; r ^= r >> 17; r ^= r << 5; (r >> 8) as f32 / 8388608.0 - 1.0 };
        // the cliff: noise with everything above `cut` taken out, by a long windowed filter
        let taps: Vec<f32> = cut.map_or(vec![1.0], |c| (0..255).map(|n| { let (t, w) = (n as f32 - 127.0, 2.0 * c / 48000.0); (if t == 0.0 { w } else { (std::f32::consts::PI * w * t).sin() / (std::f32::consts::PI * t) }) * (0.42 - 0.5 * (std::f32::consts::TAU * n as f32 / 254.0).cos() + 0.08 * (2.0 * std::f32::consts::TAU * n as f32 / 254.0).cos()) }).collect());
        let raw: Vec<[f32; 2]> = (0..60000).map(|_| { let a = rnd(); [a, if wide { rnd() } else { a }] }).collect();
        let _ = &mut z;
        let x: Vec<[f32; 2]> = (taps.len()..raw.len()).map(|n| std::array::from_fn(|e| (taps.iter().enumerate().map(|(k, t)| raw[n - k][e] * t).sum::<f32>() * gain).clamp(-1.0, 1.0))).collect();
        let mut i = Info { kbps: 320, secs: 1, title: "Ein Lied".into(), ..Default::default() };
        assert!(hear(&x, &mut i)); i
    }
    #[test]
    fn a_saved_order_is_found_again() { assert_eq!(SORTS[saved("Folder\n")].0, Sort::File); for (i, s) in SORTS.iter().enumerate() { assert_eq!(saved(s.1), i); } assert_eq!(saved("gone"), 0); }
    #[test]
    fn finds_the_cut_the_width_and_the_squash() {
        for c in [13000.0, 16000.0, 18000.0] { let i = noise(Some(c), false, 0.3); assert!((i.top as f32 - c).abs() <= 500.0, "{c}: {}", i.top); }
        let (full, wide, loud) = (noise(None, false, 0.3), noise(None, true, 0.3), noise(None, false, 4.0));
        assert_eq!(full.top, 20000);
        assert!(full.side < 0.01 && full.alike > 0.99 && wide.side > 0.4 && wide.alike < 0.3);
        assert!(loud.clip > 20.0 && loud.sound() + 20 < full.sound() && wide.room() > full.room() + 50);
    }
    #[test]
    fn old_words_for_the_order_still_work() {
        for (t, s) in [("Folder", Sort::File), ("File name\n", Sort::File), ("Title", Sort::Title), ("Newest", Sort::Newest), ("", Sort::File)] { assert!(SORTS[saved(t)].0 == s, "{t}"); }
        for (i, s) in SORTS.iter().enumerate() { assert_eq!(saved(s.1), i); }
    }
    #[test]
    fn saved_and_loaded() {
        let i = noise(Some(16000.0), true, 0.5);
        let t = load(&(i.save("a/b c.mp3") + "broken\tline\n"));
        assert_eq!(t.len(), 1); assert_eq!((t["a/b c.mp3"].top, &t["a/b c.mp3"].title), (i.top, &i.title)); assert_eq!(value(Sort::Rate, Some(&t["a/b c.mp3"])).1, "320 kbps"); assert!(value(Sort::Sound, None).0 < 0.0); assert_eq!(t["a/b c.mp3"].sound(), i.sound());
    }
}
