//! The cover in a song, read without ffmpeg, which takes most of a second only to start on the CardputerZero. Knows JPEG in MP3,
//! M4A and FLAC, and pictures that lie there alone; whatever else there is goes the slow way. It runs in a process of its own
//! (the app started again with --cover), so a broken picture ends that one and not the music.
use crate::gfx::*;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// None: there surely is no picture. Unknown: ask ffmpeg.
#[derive(PartialEq, Debug)]
pub enum Found<T> { Some(T), None, Unknown }
/// More than this is no cover, or too much for the memory here.
const BIG: u64 = 24 << 20; const WIDE: usize = 3200;

fn be(b: &[u8]) -> usize { b.iter().fold(0, |n, b| n << 8 | *b as usize) }
/// Seven bits in each byte.
fn seven(b: &[u8]) -> usize { b.iter().fold(0, |n, b| n << 7 | (*b & 127) as usize) }
/// Takes out the zero that was put behind each 255.
fn plain(b: &[u8]) -> Vec<u8> { let mut o = Vec::with_capacity(b.len()); let mut last = 0; for &c in b { if !(last == 255 && c == 0) { o.push(c); } last = c; } o }
fn take(f: &mut File, n: usize) -> Option<Vec<u8>> { if n as u64 > BIG { return None; } let mut v = vec![]; f.take(n as u64).read_to_end(&mut v).ok()?; (v.len() == n).then_some(v) }

/// The picture frame of an ID3 tag, from behind its head.
fn id3(t: &[u8], version: u8, flags: u8) -> Found<Vec<u8>> {
    let whole; let t = if flags & 0x80 != 0 && version < 4 { whole = plain(t); &whole[..] } else { t };
    let mut at = 0; if flags & 0x40 != 0 { let Some(b) = t.get(..4) else { return Found::Unknown }; at = match version { 3 => be(b) + 4, 4 => seven(b), _ => return Found::Unknown }; }
    let (name, head) = if version == 2 { (3, 6) } else { (4, 10) };
    while let Some(h) = t.get(at..at + head) {
        if h[0] == 0 { break; }
        let n = match version { 2 => be(&h[3..6]), 3 => be(&h[4..8]), _ => seven(&h[4..8]) }; let Some(b) = t.get(at + head..at + head + n) else { return Found::Unknown }; at += head + n;
        if !matches!(&h[..name], b"APIC" | b"PIC") { continue; }
        let mut b = b.to_vec();
        if version == 3 && h[9] != 0 || version == 4 && h[9] & 0x4c != 0 { return Found::Unknown; }
        if version == 4 { if h[9] & 1 != 0 { b.drain(..4.min(b.len())); } if h[9] & 2 != 0 || flags & 0x80 != 0 { b = plain(&b); } }
        return picture(b, version == 2).map_or(Found::Unknown, Found::Some);
    }
    Found::None
}
/// What stands before the picture in its frame: how the text is written, the kind of file, the kind of picture, a remark.
fn picture(b: Vec<u8>, short: bool) -> Option<Vec<u8>> {
    let text = *b.first()?; let mut i = if short { 4 } else { 1 + b.get(1..)?.iter().position(|c| *c == 0)? + 1 }; i += 1;
    if matches!(text, 1 | 2) { while *b.get(i)? != 0 || *b.get(i + 1)? != 0 { i += 2; } i += 2; } else { i += b.get(i..)?.iter().position(|c| *c == 0)? + 1; }
    Some(b.get(i..)?.to_vec())
}
fn flac(f: &mut File) -> Option<Found<Vec<u8>>> {
    f.seek(SeekFrom::Start(4)).ok()?;
    loop {
        let h = take(f, 4)?; let n = be(&h[1..]);
        if h[0] & 127 == 6 { let b = take(f, n)?; let mut i = 4; for _ in 0..2 { i += 4 + be(b.get(i..i + 4)?); } i += 16; let n = be(b.get(i..i + 4)?); return Some(Found::Some(b.get(i + 4..i + 4 + n)?.to_vec())); }
        if h[0] & 128 != 0 { return Some(Found::None); }
        f.seek(SeekFrom::Current(n as i64)).ok()?;
    }
}
/// Follows the boxes of an M4A file down to its cover.
fn m4a(f: &mut File, end: u64) -> Option<Vec<u8>> {
    let mut end = end; let mut at = 0; let mut way = [&b"moov"[..], b"udta", b"meta", b"ilst", b"covr", b"data"].into_iter(); let mut want = way.next()?;
    while at + 8 <= end {
        f.seek(SeekFrom::Start(at)).ok()?; let h = take(f, 8)?; let (mut n, mut head) = (be(&h[..4]) as u64, 8);
        if n == 1 { n = be(&take(f, 8)?) as u64; head = 16; } else if n == 0 { n = end - at; }
        if n < head || n > end - at { return None; }
        if &h[4..] != want { at += n; continue; }
        end = at + n; at += head; if want == b"meta" { at += 4; } if want == b"data" { at += 8; f.seek(SeekFrom::Start(at)).ok()?; return take(f, end.checked_sub(at)? as usize); }
        want = way.next()?;
    }
    None
}
/// The bytes of the picture in a song, or of a picture that lies there alone.
fn find(p: &Path, alone: bool) -> Option<Found<Vec<u8>>> {
    let mut f = File::open(p).ok()?; let long = f.metadata().ok()?.len();
    if alone { return take(&mut f, long as usize).map(Found::Some); }
    let h = take(&mut f, 10)?; let mp3 = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("mp3"));
    if &h[4..8] == b"ftyp" { return m4a(&mut f, long).map(Found::Some); } if &h[..4] == b"fLaC" { return flac(&mut f); }
    let r = if &h[..3] == b"ID3" { let t = take(&mut f, seven(&h[6..10]))?; id3(&t, h[3], h[5]) } else if mp3 { Found::None } else { return None };
    // another kind of tag, at the end, may have one
    if r == Found::None { f.seek(SeekFrom::Start(long.saturating_sub(160))).ok()?; let mut e = vec![]; f.read_to_end(&mut e).ok()?; if !mp3 || e.windows(8).any(|w| w == b"APETAGEX") { return None; } }
    Some(r)
}
/// The picture as large as the screen, as cover::read says.
pub fn read(p: &Path, alone: bool) -> Found<Vec<Rgb>> {
    use zune_jpeg::{JpegDecoder, zune_core::{colorspace::ColorSpace, options::DecoderOptions}};
    let b = match find(p, alone) { Some(Found::Some(b)) => b, Some(Found::None) => return Found::None, _ => return Found::Unknown };
    if !b.starts_with(&[255, 216]) { return Found::Unknown; }
    let o = DecoderOptions::default().set_max_width(WIDE).set_max_height(WIDE).jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut d = JpegDecoder::new_with_options(&b[..], o); let Ok(px) = d.decode() else { return Found::Unknown }; let Some((w, h)) = d.dimensions() else { return Found::Unknown };
    if w == 0 || h == 0 || px.len() != w * h * 3 { return Found::Unknown; }
    Found::Some(fit(&px, w, h))
}
/// For each place on the screen the places in the picture it is made of, and how much of each: a smooth curve over four of them, the same one ffmpeg uses, or over more when it gets smaller.
fn parts(from: usize, to: usize, off: usize, n: usize) -> Vec<(usize, Vec<f32>)> {
    let step = from as f32 / to as f32; let wide = step.max(1.0);
    (0..n).map(|i| {
        let mid = ((i + off) as f32 + 0.5) * step; let a = (mid - 2.0 * wide).floor().max(0.0) as usize; let b = ((mid + 2.0 * wide).ceil() as usize).clamp(a + 1, from).max(a + 1); let a = a.min(from - 1);
        let mut k: Vec<f32> = (a..b.min(from)).map(|j| { let x = ((j as f32 + 0.5 - mid) / wide).abs(); if x < 1.0 { (1.4 * x - 2.4) * x * x + 1.0 } else if x < 2.0 { ((-0.6 * x + 3.0) * x - 4.8) * x + 2.4 } else { 0.0 } }).collect();
        let all: f32 = k.iter().sum(); for v in &mut k { *v /= all; } (a, k)
    }).collect()
}
/// Fills the screen: in the middle from side to side, and of what is too high one part goes above and two below.
fn fit(px: &[u8], w: usize, h: usize) -> Vec<Rgb> {
    let (sw, sh) = (W as usize, H as usize); let k = (sw as f32 / w as f32).max(sh as f32 / h as f32); let (tw, th) = (((w as f32 * k).round() as usize).max(sw), ((h as f32 * k).round() as usize).max(sh));
    let (xs, ys) = (parts(w, tw, (tw - sw) / 2, sw), parts(h, th, (th - sh) / 3, sh));
    // the rows that are needed, narrow already
    let (top, end) = (ys[0].0, ys.iter().map(|y| y.0 + y.1.len()).max().unwrap_or(h));
    let rows: Vec<[f32; 3]> = (top..end).flat_map(|y| { let r = &px[y * w * 3..(y + 1) * w * 3]; xs.iter().map(move |(a, k)| { let mut o = [0f32; 3]; for (p, k) in r[a * 3..].as_chunks::<3>().0.iter().zip(k) { for c in 0..3 { o[c] += p[c] as f32 * k; } } o }) }).collect();
    let mut out = Vec::with_capacity(sw * sh);
    for (a, k) in &ys { let mut line = vec![[0f32; 3]; sw]; for (j, k) in k.iter().enumerate() { let r = &rows[(a - top + j) * sw..][..sw]; for (o, p) in line.iter_mut().zip(r) { for c in 0..3 { o[c] += p[c] * k; } } } out.extend(line.iter().map(|p| p.map(|v| (v + 0.5) as u8))); }
    out
}
/// The process of its own: --cover, "song" or "alone", the file. Its answer is the picture, or how it ends: 3 there is none, 4 ask ffmpeg.
pub fn run(a: &[String]) -> i32 {
    use std::io::Write; let [how, p] = a else { return 4 };
    match read(Path::new(p), how == "alone") { Found::Some(p) => if std::io::stdout().write_all(p.as_flattened()).is_ok() { 0 } else { 4 }, Found::None => 3, Found::Unknown => 4 }
}
/// Asks that process.
pub fn ask(p: &Path, alone: bool) -> Found<Vec<Rgb>> {
    // the tests are another program
    if cfg!(test) { return read(p, alone); }
    use std::os::unix::process::CommandExt; use std::process::{Command, Stdio};
    let mut c = Command::new("/proc/self/exe"); c.args(["--cover", if alone { "alone" } else { "song" }]).arg(p).stdin(Stdio::null()).stderr(Stdio::null());
    // SAFETY: these are async-signal-safe. It goes with the app, behind the music, and never runs or grows without end.
    unsafe { c.pre_exec(|| { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL); libc::setpriority(libc::PRIO_PROCESS, 0, 10); let l = |n| libc::rlimit { rlim_cur: n, rlim_max: n }; libc::setrlimit(libc::RLIMIT_CPU, &l(6)); libc::setrlimit(libc::RLIMIT_AS, &l(160 << 20)); libc::setrlimit(libc::RLIMIT_CORE, &l(0)); Ok(()) }); }
    let Ok(o) = c.output() else { return Found::Unknown }; let (p, rest) = o.stdout.as_chunks::<3>();
    match o.status.code() { Some(0) if rest.is_empty() && p.len() == (W * H) as usize => Found::Some(p.to_vec()), Some(3) => Found::None, _ => Found::Unknown }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;
    fn ffmpeg(a: &[&str]) { assert!(Command::new("ffmpeg").args(["-v", "error", "-nostdin", "-y"]).args(a).status().unwrap().success(), "{a:?}"); }
    #[test]
    fn covers_are_found_as_ffmpeg_finds_them() {
        let d = std::env::temp_dir().join(format!("sin-pic-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); let at = |n: &str| d.join(n).to_str().unwrap().to_string();
        ffmpeg(&["-f", "lavfi", "-i", "testsrc2=s=640x640", "-frames:v", "1", "-q:v", "2", &at("c.jpg")]); ffmpeg(&["-f", "lavfi", "-i", "sine=d=0.5", &at("s.wav")]);
        let near = |a: &[Rgb], b: &[Rgb]| a.iter().zip(b).map(|(a, b)| (0..3).map(|c| a[c].abs_diff(b[c]) as u64).sum::<u64>()).sum::<u64>() as f32 / (a.len() * 3) as f32;
        let old = |f: &str| { let o = Command::new("ffmpeg").args(["-v", "error", "-i", f, "-map", "0:v:0", "-frames:v", "1", "-vf", "scale=320:170:force_original_aspect_ratio=increase,crop=320:170:(iw-ow)/2:(ih-oh)/3", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"]).output().unwrap().stdout; o.as_chunks::<3>().0.to_vec() };
        for (n, more) in [("3.mp3", &["-id3v2_version", "3"][..]), ("4.mp3", &["-id3v2_version", "4"]), ("a.m4a", &[]), ("a.flac", &[])] {
            let f = at(n); let mut a = vec!["-i", "", "-i", "", "-map", "0", "-map", "1", "-c:v", "copy", "-disposition:v", "attached_pic", "-metadata", "title=Größe", "-metadata:s:v", "title=Größe"]; let (s, c) = (at("s.wav"), at("c.jpg")); (a[1], a[3]) = (&s, &c); a.extend(more); a.push(&f); ffmpeg(&a);
            let Found::Some(p) = read(Path::new(&f), false) else { panic!("{n}") }; let e = near(&p, &old(&f)); assert!(p.len() == (W * H) as usize && e < 4.0, "{n}: {e}");
            // cut off anywhere it only says no
            let b = std::fs::read(&f).unwrap(); for k in [0, 5, 12, 60, 300, 2000] { std::fs::write(at("cut").as_str().to_owned() + n, &b[..k.min(b.len())]).unwrap(); let _ = read(Path::new(&(at("cut") + n)), false); }
        }
        ffmpeg(&["-i", &at("s.wav"), &at("no.mp3")]); assert_eq!(read(Path::new(&at("no.mp3")), false), Found::None); ffmpeg(&["-i", &at("s.wav"), &at("no.flac")]); assert_eq!(read(Path::new(&at("no.flac")), false), Found::None);
        assert_eq!(read(Path::new(&at("s.wav")), false), Found::Unknown); assert_eq!(read(Path::new("/no/such"), true), Found::Unknown); std::fs::write(at("x.jpg"), [255, 216, 255, 1, 2, 3]).unwrap(); assert_eq!(read(Path::new(&at("x.jpg")), true), Found::Unknown);
        // remarks in two bytes each, the oldest kind of tag, and a 255 with its zero
        let mut b = vec![1]; b.extend(b"image/jpeg\0\x03\xff\xfeA\0\0\0XY"); assert_eq!(picture(b, false).unwrap(), b"XY"); assert_eq!(picture(b"\0JPG\x03\0XY".to_vec(), true).unwrap(), b"XY"); assert_eq!(plain(&[255, 0, 216, 255, 0, 0]), [255, 216, 255, 0]);
        std::fs::remove_dir_all(d).unwrap();
    }
}
