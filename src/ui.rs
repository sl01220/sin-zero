//! The screens of Sin Zero, after art/ui.py: three layers of light, red in front and blue behind. They part where
//! something moves or was just picked, and close to white. No grey anywhere.
use crate::fx::*;
use crate::gfx::*;
use crate::looks::Look;
use crate::tone::TESTS;

/// What a screen needs besides its own content: the user's accent colour, and how far the layers are apart
/// where something was just picked: 1, then down to 0 in PART seconds.
#[derive(Clone, Copy)]
pub struct Ink { pub accent: Rgb, pub part: f32, /** Which way the pick just went, -1 or 1; 0: it stayed. */ pub way: i32 }
impl Ink {
    /// How far the box around the pick still is from its place, when the places are `step` apart, and how far its layers are apart.
    fn glide(&self, step: i32) -> (i32, f32) { ((-self.way as f32 * step as f32 * self.part.powi(3)).round() as i32, if self.way == 0 { 2.0 * self.part } else { -(self.way as f32) * 4.0 * self.part }) }
}
pub const PART: f32 = 0.16;

pub fn clock(s: u32) -> String { if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) } }
/// A block of light, its layers parted by dx, dy.
fn part(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, r: f32, dx: f32, dy: f32) { c.light(|q, k| q.rr(x as f32 - (k - 1) as f32 * dx, y as f32 - (k - 1) as f32 * dy, w as f32, h as f32, r, TEXT)); }
/// The frame around what is picked. Its layers never reach the lower edge of the screen.
fn rim(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, r: f32, dx: f32, dy: f32) { c.light(|q, k| q.frame(x as f32 - (k - 1) as f32 * dx, (y as f32 - (k - 1) as f32 * dy).min((168 - h) as f32), w as f32, h as f32, r, 2.0, TEXT)); }
fn boxed(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32) { c.frame(x as f32, y as f32, w as f32, h as f32, 4.0, 1.0, TEXT); }
/// A card: a thin outline, or filled with the accent when it is the chosen one. What stands in it: a key and a name, or only a name.
fn card(c: &mut Canvas, i: Ink, x: i32, w: i32, on: bool) { if on { c.rr(x as f32, 28.0, w as f32, 19.0, 4.0, i.accent); } else { boxed(c, x, 28, w, 19); } }
fn named(c: &mut Canvas, i: Ink, x: i32, w: i32, key: &str, t: &str, on: bool) {
    // black is easier to read than white on every accent, 5 to 1 on blue and red
    let gap = if key.is_empty() { 0 } else { F.j10.width(key) + 6 }; let y = 28 + (19 - F.j10.cap) / 2; let x = x + (w - gap - F.j10.width(t)) / 2;
    c.text(&F.j10, key, x, y, if on { BLACK } else { i.accent }); c.text(&F.j10, t, x + gap, y, if on { BLACK } else { TEXT });
}
fn cap(c: &mut Canvas, k: &str, x: i32, y: i32) -> i32 { let w = F.j10.width(k) + 8; c.frame(x as f32, y as f32, w as f32, 16.0, 3.0, 1.0, TEXT); c.text(&F.j10, k, x + 4, y + 3, TEXT); x + w }
/// Small keys with what they do, from the left and from the right.
fn keys(c: &mut Canvas, y: i32, left: &[(&str, &str)], right: &[(&str, &str)]) { keys_in(c, (8, 311), y, left, right); }
fn keys_in(c: &mut Canvas, (from, to): (i32, i32), y: i32, left: &[(&str, &str)], right: &[(&str, &str)]) {
    let mut x = from;
    for (k, t) in left { let e = cap(c, k, x, y); x = c.text(&F.j10, t, e + 4, y + 3, TEXT) + 12; }
    let mut x = to;
    for (k, t) in right { x -= F.j10.width(t); c.text(&F.j10, t, x, y + 3, TEXT); x -= F.j10.width(k) + 12; cap(c, k, x, y); x -= 12; }
}
/// The only grey: a setting that does nothing with what is on now. It keeps its value and its place, but Z and C don't change it.
const DULL: Rgb = [112; 3];
/// The one way to show an amount: a thin line, thick from a to k, its layers parted at the moving end.
fn bar(c: &mut Canvas, x: i32, y: i32, w: i32, k: f32, a: f32) {
    c.rect(x, y, w, 1, TEXT);
    let at = |v: f32| x + (w as f32 * v.clamp(0.0, 1.0)).round() as i32;
    let (p, q) = (at(a.min(k)), at(a.max(k)));
    if q > p { c.light(|z, i| z.rect(p + if k < a { 3 * i } else { 0 }, y - 1, (q - p - 3 * i).max(0), 3, TEXT)); }
}
/// The same for a setting that does nothing now.
fn dull(c: &mut Canvas, x: i32, y: i32, w: i32, k: f32, a: f32) {
    c.rect(x, y, w, 1, DULL); let at = |v: f32| x + (w as f32 * v.clamp(0.0, 1.0)).round() as i32; let (p, q) = (at(a.min(k)), at(a.max(k))); c.rect(p, y - 1, q - p, 3, DULL);
}
fn folder(c: &mut Canvas, x: i32, y: i32, k: Rgb) { c.rect(x, y, 5, 2, k); c.rect(x, y + 1, 11, 8, k); }
/// Big letters whose layers are d apart, their middle at x.
fn loud(c: &mut Canvas, f: &Font, t: &str, x: f32, y: i32, d: i32) { c.light(|q, k| q.mid(f, t, x + ((k - 1) * d) as f32, y, TEXT)); }
/// Numbers that count stand still: every digit has a cell as wide as the widest one, and the cells are laid out by a
/// form, the longest text that can come. What isn't needed yet stays empty on the left.
fn cell(f: &Font, k: char) -> i32 {
    let w = |k: char| f.width(k.encode_utf8(&mut [0; 4]));
    if k.is_ascii_digit() { ('0'..='9').map(w).max().unwrap_or(0) } else { w(k) }
}
/// Between two letters.
fn air(f: &Font) -> i32 { f.width("00") - 2 * f.width("0") }
fn spread(f: &Font, form: &str) -> i32 { form.chars().map(|k| cell(f, k) + air(f)).sum::<i32>() - air(f) }
fn count(c: &mut Canvas, f: &Font, t: &str, form: &str, x: i32, y: i32, h: Rgb) {
    let mut x = x + spread(f, form) + air(f); let mut to = form.chars().rev();
    for k in t.chars().rev() { let w = cell(f, to.next().unwrap_or(k)); x -= w + air(f); let s = k.to_string(); c.text(f, &s, x + (w - f.width(&s)) / 2, y, h); }
}
/// The form for the time of a song this long. Not known: up to an hour.
fn form(secs: u32) -> &'static str { match secs { 0..600 => "0:00", 600..3600 => "00:00", 3600..36000 => "0:00:00", _ => "00:00:00" } }
/// The first font in which the form is narrower than w, or the last.
fn big<'a>(t: &str, w: i32, f: &[&'a Font]) -> &'a Font { f.iter().find(|q| spread(q, t) < w).unwrap_or(&f[f.len() - 1]) }

// ---------- the player

/// Where a song stands: how many there are, a backslash and its place. The first number never changes in a folder, so it is
/// plain text at the left edge; the place grows to the right, its digits in cells of one width. No place: only how many.
fn spot(c: &mut Canvas, n: Option<usize>, all: usize, x: i32, y: i32, h: Rgb) {
    let f = &F.j10; let e = c.text(f, &all.to_string(), x, y, h); let Some(n) = n else { return }; let n = n.to_string(); let e = e + SLASH.0;
    for j in 0..f.cap { c.rect(e + j * (SLASH.1 - 2) / (f.cap - 1), y + j, 2, 1, h); }
    // a narrow 1 in front moves the place to the backslash, not away from it
    let slack = (cell(f, '0') - f.width(&n[..1])) / 2; count(c, f, &n, &"0".repeat(n.len()), e + SLASH.1 + SLASH.0 - slack, y, h);
}
/// Room beside the backslash, and its width.
const SLASH: (i32, i32) = (2, 6);
fn spot_wide(n: usize, all: usize) -> i32 { F.j10.width(&all.to_string()) + 2 * SLASH.0 + SLASH.1 + spread(&F.j10, &"0".repeat(n.to_string().len())) }
#[derive(Clone, PartialEq)]
pub struct View { /** A whole preset is on; the music stops by itself. */ pub preset: bool, pub sleep: bool, /** The record stands in the middle, and the time on it. */ pub record: bool, /** The turntable is on; None: it needs a motion sensor. */ pub dj: Option<bool>, /** 0 off, 1 all, 2 this song. */ pub repeat: u8, pub shuffle: bool, pub title: String, pub artist: String, pub folder: String, /** From 1. */ pub number: usize, pub count: usize,
    /// Length in seconds, 0 while unknown. Volume in percent.
    pub secs: u32, pub length: u32, pub volume: u32,
    /// Loading: asked for, no sound yet. Kick: right now. Tip: show the keys instead of the position.
    pub playing: bool, pub loading: bool, pub dead: bool, pub kick: bool, pub tip: bool, /** Say how to close the app. */ pub hint: bool,
    /// The time of day, and the battery: percent and charging. None: it can't be read, and is left out.
    pub time: (u8, u8), pub power: Option<(u8, bool)>, /** Where the light on the battery line is while it charges, 1 to RUN; 0: nowhere. */ pub run: u8,
    /// ENDLESS plays: minutes asked for on the stop timer, and seconds left of them.
    pub endless: bool, /** A station plays: there is no time, only LIVE. */ pub live: bool, pub timer: u32, pub left: u32, /** No sound at all until it is let on again. */ pub mute: bool, pub look: Look, pub accent: Rgb,
    /// 1. At the start of the app 0 to 1: how far the bars and the letters have come in.
    pub grow: f32 }
/// Where the letters of the bottom row stand; the ring's middle; the disc's line.
const BASE: i32 = 163;
const RING: (f32, f32) = (160.0, 78.0);
const BOWL: (f32, f32, f32, f32) = (160.0, 76.0, 122.0, 68.0);

/// The letters keep this far from the left edge, and end here on the right.
const LEFT: i32 = 10;
const RIGHT: i32 = 310;
/// On a cover the bars stand at the edges, so the letters begin beside them.
fn ends(l: Look) -> (i32, i32) { if l == Look::Cover { (20, 300) } else { (LEFT, RIGHT) } }
/// In Lines the bars run from the middle to both sides: their row, half the gap between them, how long they get, and
/// where the letters under them stand.
const FLAT: (i32, i32, i32) = (145, 4, 146);
const LOW: i32 = 165;

/// The head line: how wide the name of the song may be, the text on the right and where it begins, how much room the sign
/// of a folder takes before it, and where the place in the list stands in Lines.
fn sides(v: &View) -> (i32, String, i32, i32, i32) {
    let a = if v.artist.is_empty() { &v.folder } else { &v.artist }; let lines = v.look == Look::Lines;
    let s = if v.artist.is_empty() && !a.is_empty() && !v.dead { 15 } else { 0 };
    let lead = if !lines { 0 } else { 13 + if v.endless { 17 } else { spot_wide(v.count, v.count) } };
    // both in one size. If they don't fit, the longer one is cut first, and each keeps at least half; in Lines the name of the song is cut first
    let (gap, (from, to)) = (14, ends(v.look)); let all = to - from; let room = all - gap - s - lead; let w = F.j10.width(&v.title);
    let a = if v.dead { "NO SOUND" } else if v.endless && F.j10.width(a) + w > room { "never repeats" } else { a };
    let n = F.j10.width(a); let half = if lines { room * 3 / 5 } else { room / 2 };
    let (w, n) = if w + n <= room { (w, n) } else if n <= half { (room - n, n) } else if w <= room - half { (w, room - w) } else { (room - half, half) };
    let b = F.j10.fit(a, n); let x = to - F.j10.width(&b); (w, b, x, s, x - s - 13 - spot_wide(v.number, v.count))
}
/// Name on the left, artist or folder on the right, on one line. In Lines the place in the list stands before the artist.
fn headline(c: &mut Canvas, v: &View, base: i32) {
    let (w, b, x, s, at) = sides(v); let (y, lines) = (base - F.j10.cap, v.look == Look::Lines);
    if v.dead { c.rect(x - 2, y - 2, F.j10.width(&b) + 3, F.j10.cap + 4, HOT);
        // on a cover black is where the picture shows
        c.text(&F.j10, &b, x, y, if v.look == Look::Cover { [1; 3] } else { BLACK }); }
    else { c.text(&F.j10, &b, x, y, v.accent); if s > 0 { folder(c, x - 15, y, v.accent); } }
    if lines { let x = x - s - 7; c.rect(x, y - 1, 1, F.j10.cap + 2, TEXT); if v.endless { endless(c, x - 23, y, v.accent); } else { spot(c, Some(v.number), v.count, at, y, v.accent); } }
    c.text(&F.j10, &F.j10.fit(&v.title, w), ends(v.look).0, y, TEXT);
}
/// The sign of ENDLESS.
fn endless(c: &mut Canvas, x: i32, y: i32, k: Rgb) { for q in [4, 12] { c.arc((x + q) as f32, y as f32 + 5.0, 4.6, 2.0, 0.0, 360.0, H, k); } }
/// 24 hours, as the launcher shows it.
fn hours(t: (u8, u8)) -> String { format!("{}:{:02}", t.0, t.1) }
/// How long the light on the line takes, in steps of about a fifteenth of a second, and how long it rests after that.
pub const RUN: u8 = 16;
/// Clock and battery as one group, w wide: the number right beside the clock, and the charge as a line under both,
/// thick as far as it is charged. White; red from 20 % down; green on the plug, and there a spot of white light runs
/// along it (run: 1 to RUN, 0: none). The clock always has the accent.
/// The row where it stands in the top right corner, on the player and in the menu alike.
const STATUS: i32 = 8;
fn group(f: &Font) -> i32 { spread(f, "00:00") + 5 + spread(f, "000") }
fn status(c: &mut Canvas, f: &Font, time: (u8, u8), p: Option<(u8, bool)>, run: u8, x: i32, y: i32, a: Rgb) {
    let k = spread(f, "00:00"); let Some((n, on)) = p else { count(c, f, &hours(time), "00:00", x + group(f) - k, y, a); return };
    let n = n.min(100); let h = if on { LAMP } else if n <= 20 { HOT } else { TEXT };
    count(c, f, &hours(time), "00:00", x, y, a);
    let t = n.to_string(); count(c, f, &t, &"000"[..t.len()], x + k + 5, y, h);
    let (w, y) = (group(f), y + f.cap + 3); let full = (w * n as i32 + 50) / 100;
    c.rect(x, y + 1, w, 1, h); c.rect(x, y, full.max(1), 3, h);
    if on && run > 0 { let at = x + (w + 7) * run as i32 / RUN as i32 - 7; for i in at.max(x)..(at + 7).min(x + w) { if i < x + full { c.rect(i, y, 1, 3, TEXT); } else { c.rect(i, y + 1, 1, 1, TEXT); } } }
}
fn volume(c: &mut Canvas, v: &View, base: i32) {
    let right = ends(v.look).1; if v.mute { c.right(&F.j15, "MUTE", right, base - F.j15.cap, v.accent); return; }
    let x = right - spread(&F.j15, "000"); let t = v.volume.to_string(); count(c, &F.j15, &t, &"000"[..t.len().min(3)], x, base - F.j15.cap, TEXT); c.right(&F.j10, "VOL", x - 4, base - F.j10.cap, v.accent); }
/// A bar under the disc, from the middle up to b (1: the top), t thick.
fn bowl(c: &mut Canvas, side: f32, b: f32, t: f32) {
    if b <= 0.0 { return; }
    let (x, y, w, h) = BOWL;
    let e = |q: f32, i: usize| { let u = (3.5 + 86.5 * b * i as f32 / 40.0).to_radians(); (x + side * (w + q) * u.sin(), y + (h + q) * u.cos()) };
    let p: Vec<_> = (0..=40).map(|i| e(t / 2.0, i)).chain((0..=40).rev().map(|i| e(-t / 2.0, i))).collect();
    c.poly(&p, TEXT);
}
/// A small picture of dots.
fn dotted(c: &mut Canvas, p: &[&str], x: i32, y: i32, k: Rgb) { for (j, r) in p.iter().enumerate() { for (i, b) in r.bytes().enumerate() { if b == b'#' { c.rect(x + i as i32, y + j as i32, 1, 1, k); } } } }
const REPEAT: [&str; 11] = [".........#...", "..#########..", ".#.......#...", "#...........#", "#...........#", "#...........#", "#...........#", "#...........#", "...#.......#.", "..#########..", "...#........."];
const ONE: [&str; 5] = [".#", "##", ".#", ".#", ".#"];
const SHUFFLE: [&str; 9] = ["..........#..", "###.....####.", "...#...#..#..", "....#.#......", ".....#.......", "....#.#......", "...#...#..#..", "###.....####.", "..........#.."];
const RECORD: [&str; 11] = ["...#####...", "..#.....#..", ".#..###..#.", "#..#...#..#", "#.#.....#.#", "#.#..#..#.#", "#.#.....#.#", "#..#...#..#", ".#..###..#.", "..#.....#..", "...#####..."];
const FADERS: [&str; 11] = ["..#...#...#", "..#...#...#", ".###..#...#", ".###..#...#", "..#...#..##", "..#...#..##", "..#..###..#", "..#..###..#", "..#...#...#", "..#...#...#", "..#...#...#"];
const MOON: [&str; 11] = ["....###....", "..##.#.....", ".#..#......", ".#..#......", "#...#......", "#...#......", "#....#....#", ".#....####.", ".#.......#.", "..##...##..", "....###...."];
/// From this row on Lines may draw.
pub const WAVES: i32 = 38;
/// Repeat, shuffle and the turntable, small under the song's number: grey while they are off. Each has its key beside it.
fn ways(c: &mut Canvas, v: &View) {
    // on a cover lines this thin are lost in a colour: white is on, and what is off is a light grey
    let cover = v.look == Look::Cover; let k = |on: bool| if on { if cover { TEXT } else { v.accent } } else if cover { [184; 3] } else { DULL };
    let left = if cover { ends(v.look).0 } else { LEFT };
    // the picture, how far it stands in and down, its key
    let all = [(!v.live).then_some((&REPEAT[..], 0, 0, "R", v.repeat > 0)), (!v.live).then_some((&SHUFFLE[..], 0, 1, "J", v.shuffle)), v.dj.map(|on| (&RECORD[..], 1, 0, "P", on)), Some((&FADERS[..], 1, 0, "N", v.preset)), Some((&MOON[..], 1, 0, "G", v.sleep))];
    let n = all.iter().flatten().count() as i32;
    for (i, (p, a, b, t, on)) in all.into_iter().flatten().enumerate() {
        // the waves of Lines run from edge to edge, so there they stand in a row above them; else under each other
        let (x, y) = if v.look == Look::Lines { (LEFT + i as i32 * (276 / (n - 1).max(3)), 25) } else { (left, 26 + i as i32 * 17 - (i == 1) as i32) };
        dotted(c, p, x + a, y + b, k(on)); if i == 0 && v.repeat == 2 { dotted(c, &ONE, x + 5, y + 3, k(true)); } c.text(&F.j10, t, x + 16, y + 1, if !cover { DULL } else if on { v.accent } else { k(false) });
    }
}
/// The bars on a cover: how far from the edge, their first row, how long.
const SIDE: (i32, i32, i32) = (5, 9, 152);
/// In how many steps a light runs up the left one while a song loads.
pub const RUNS: i32 = 18;
/// How far the song is, 0 to 1; below 0: nobody knows.
fn done(v: &View) -> f32 { if v.endless { if v.timer > 0 { v.left as f32 / 60.0 / v.timer as f32 } else { -1.0 } } else if v.length > 0 { v.secs as f32 / v.length as f32 } else { -1.0 } }
/// The rows the bar for that fills on a cover.
pub fn high(v: &View) -> i32 { let k = done(v); if k < 0.0 { 0 } else { (SIDE.2 as f32 * k.clamp(0.07, 1.0)).round() as i32 } }
/// What of this can be seen on a cover, with its letters or without: as long as that is the same, nothing is drawn.
pub fn still(v: &View, letters: bool) -> View {
    let v = View { kick: false, run: 0, left: 0, loading: false, ..v.clone() }; if letters { return v; }
    let secs = if v.playing { 0 } else { v.secs }; View { title: String::new(), artist: String::new(), folder: String::new(), number: 0, count: 0, repeat: 0, shuffle: false, preset: false, sleep: false, time: (0, 0), power: None, secs, ..v }
}
/// The time and how long the song is, in the lower corner; paused, its sign before them.
fn passed(c: &mut Canvas, v: &View) {
    let mut x = ends(v.look).0; if !v.playing { c.pause(x, LOW - 10, 10); x += 15; }
    if v.live { c.text(&F.j15, "LIVE", x, LOW - F.j15.cap, TEXT); return; }
    let form = form(if v.endless { v.secs } else { v.length.max(v.secs) }); let f = big(form, 56, &[&F.j15, &F.j10]); count(c, f, &clock(v.secs), form, x, LOW - f.cap, TEXT);
    let end = if v.endless || v.length == 0 { return } else { clock(v.length) }; c.text(&F.j10, &end, x + spread(f, form) + 5, LOW - F.j10.cap, v.accent);
}
/// The letters on a cover, on black. They go after a while, so what has to stay is drawn by cover_bars.
pub fn cover_text(c: &mut Canvas, v: &View) {
    c.px.fill(BLACK); let (l, r) = ends(v.look); let a = v.accent;
    if v.hint { keys_in(c, (l, r), 5, &[("ESC", "HOLD TO CLOSE")], &[]); } else if v.tip { keys_in(c, (l, r), 5, &[("B", "RING"), ("DEL", if v.live { "SAVE" } else { "PLAYLIST" })], &[("TAB", "MENU")]); } else {
        let mut x = l + if v.endless { endless(c, l, 8, a); 18 } else { spot(c, Some(v.number), v.count, l, 8, a); spot_wide(v.number, v.count) } + 11;
        // in endless music there is no column of keys: only what is on stands here
        if v.endless { for (p, on) in [(&RECORD[..], v.dj == Some(true)), (&FADERS[..], v.preset), (&MOON[..], v.sleep)] { if on { dotted(c, p, x, 6, TEXT); x += 18; } } }
        status(c, &F.j10, v.time, v.power, 0, r - group(&F.j10), STATUS, a);
    }
    if !v.endless { ways(c, v); }
    headline(c, v, 144); if v.playing { passed(c, v); } if !v.mute { volume(c, v, LOW); }
}
/// The bars at both sides of a cover, on black: the song on the left, the volume on the right. Paused and muted stand there too. run: 1 to RUNS while the song loads.
pub fn cover_bars(c: &mut Canvas, v: &View, run: i32) {
    c.px.fill(BLACK); let (x, y, h) = SIDE; let loud = if v.volume > 0 && !v.mute { (h as f32 * (v.volume.min(100) as f32 / 100.0).max(0.07)).round() as i32 } else { 0 };
    for (x, n) in [(x, high(v)), (W - x - 6, loud)] {
        c.rect(x + 2, y, 2, h, TEXT); if n == 0 { continue; }
        // the layers part at the top, on black
        c.rect(x, y + h - n, 6, n, BLACK); c.light(|c, k| c.rect(x, y + h - n + 3 * k, 6, n - 3 * k, TEXT));
    }
    if run > 0 { let at = y + h - (h + 24) * run / RUNS; let (a, b) = (at.max(y), (at + 24).min(y + h)); c.rect(x, a, 6, b - a, BLACK); c.light(|c, k| { let (a, b) = ((at + 3 * k).max(y), (at + 18 + 3 * k).min(y + h)); c.rect(x, a, 6, b - a, TEXT); }); }
    if !v.playing { passed(c, v); } if v.mute { volume(c, v, LOW); }
}
/// Everything of the player but the ring, disc or lines themselves, on black. The two bars are the position on the
/// left and the volume on the right.
pub fn player(c: &mut Canvas, v: &View) {
    let a = v.accent;
    if v.look == Look::Cover { let mut t = Canvas::new(); cover_text(&mut t, v); cover_bars(c, v, 0); return c.over(&t); }
    c.px.fill(BLACK);
    headline(c, v, if v.look == Look::Lines { 21 } else { BASE });
    let k = done(v);
    let t = clock(v.secs);
    // the size is chosen by the length of the song, not by the time now
    // endless music has no length: its time grows like the one of a song
    let form = form(if v.endless { v.secs } else { v.length.max(v.secs) }); let d = if v.kick { 2 } else { 0 };
    let now = |c: &mut Canvas, f: &Font, x: i32, y: i32, d: i32| if v.live { c.light(|c, k| { c.text(f, "LIVE", x + (spread(f, form) - f.width("LIVE")) * (v.look == Look::Ring) as i32 / 2 + (k - 1) * d, y, TEXT); }) } else { c.light(|c, k| count(c, f, &t, form, x + (k - 1) * d, y, TEXT)) };
    let end = if v.endless || v.live { String::new() } else if v.length > 0 { clock(v.length) } else if v.loading { String::new() } else { "-:--".into() };
    let place = |c: &mut Canvas, x: i32, y: i32| if v.endless { endless(c, x, y, a); } else { spot(c, Some(v.number), v.count, x, y, a); };
    let (key, y) = (match v.look { Look::Lines => "COVER", Look::Ring => "DISC", _ => "LINES" }, if v.look == Look::Lines { 151 } else { 5 });
    if v.hint { keys(c, y, &[("ESC", "HOLD TO CLOSE")], &[]); } else if v.tip { keys(c, y, &[("B", key), ("DEL", if v.live { "SAVE" } else { "PLAYLIST" })], &[("TAB", "MENU")]); } else if v.look != Look::Lines { place(c, LEFT, 8); status(c, &F.j10, v.time, v.power, v.run, RIGHT - group(&F.j10), STATUS, a); }
    if !v.endless { ways(c, v); }
    match v.look {
        Look::Ring => {
            let (x, y) = RING;
            volume(c, v, 143);
            if !v.record { let f = big(form, 74, &[&F.j20, &F.j15, &F.j10]); now(c, f, x as i32 - spread(f, form) / 2, y as i32 - f.cap / 2 - 3, d); c.mid(&F.j10, &end, x, y as i32 + 10, a);
            if !v.playing { c.pause(x as i32 - 4, y as i32 - 25, 8); } }
        }
        Look::Disc => {
            volume(c, v, 142);
            let f = big(form, 68, &[&F.j20, &F.j15, &F.j10]);
            let x = c.text(&F.j10, &end, LEFT, 109, a); now(c, f, LEFT, 141 - f.cap, 0);
            // beside the length: above it stands the sleep timer
            if !v.playing { c.pause(x + 5, 109, 8); }
        }
        Look::Lines if !v.tip && !v.hint => {
            volume(c, v, LOW); status(c, &F.j10, v.time, v.power, v.run, 163 - group(&F.j10) / 2, LOW - F.j10.cap - 3, a);
            let f = big(form, 56, &[&F.j15, &F.j10]); now(c, f, LEFT, LOW - f.cap, 0); let x = c.text(&F.j10, &end, LEFT + spread(f, form) + 5, LOW - F.j10.cap, a);
            if !v.playing { c.pause(x + 5, LOW - 10, 10); }
        }
        Look::Lines | Look::Cover => {}
    }
    // at the start the letters come in from both sides
    if v.grow < 1.0 { let w = (W as f32 / 2.0 * (1.3 * v.grow).min(1.0)) as usize; for r in c.px.chunks_exact_mut(W as usize) { r[w..W as usize - w].fill(BLACK); } }
    // a thin line on each side, which the bar fills: upwards, and in Lines from the middle to the side. At the start the lines are drawn first
    let (thin, fill) = ((2.0 * v.grow).min(1.0), ((v.grow - 0.35) / 0.65).max(0.0));
    let arc = |c: &mut Canvas, left: bool, u: f32, r: f32, t: f32| { let (p, q) = if left { (217.0, 221.0 + 88.0 * u) } else { (139.0 - 88.0 * u, 143.0) }; c.arc(RING.0, RING.1, r, t, p, q, 148, TEXT); };
    for left in [true, false] { if thin > 0.0 { match v.look {
        Look::Ring => { arc(c, left, thin, 92.0, 1.4); let n = (91.0 * thin) as i32; c.rect(if left { 101 - n } else { 219 }, 147, n, 1, TEXT); }
        Look::Disc => bowl(c, if left { -1.0 } else { 1.0 }, thin, 1.4),
        Look::Lines => { let n = (FLAT.2 as f32 * thin) as i32; c.rect(if left { 160 - FLAT.1 - n } else { 160 + FLAT.1 }, FLAT.0, n, 1, TEXT); }
        Look::Cover => {}
    } } }
    for (left, q) in [(true, k), (false, if v.volume > 0 && !v.mute { v.volume as f32 / 100.0 } else { -1.0 })] {
        if q < 0.0 { continue; }
        // the smallest one is still seen; the layers part at the top, and more while the bar grows
        let (q, far) = (q.clamp(0.07, 1.0) * fill, 0.022 + 0.09 * (1.0 - fill));
        c.light(|c, i| { let u = q - far * i as f32; if u > 0.0 { match v.look {
            Look::Ring => arc(c, left, u, 96.0, 6.0),
            Look::Disc => bowl(c, if left { -1.0 } else { 1.0 }, u, 6.0),
            Look::Lines => { let n = (FLAT.2 as f32 * u).round() as i32; c.rect(if left { 160 - FLAT.1 - n } else { 160 + FLAT.1 }, FLAT.0 - 3, n, 6, TEXT); }
            Look::Cover => {}
        } } });
    }
}
/// The record of the turntable. `angle` in degrees, `v`: its speed, `size`: 0 to 1 while it comes.
pub struct Spin { pub angle: f32, pub v: f32, pub held: bool, /** The song lies on it. */ pub ready: bool, pub playing: bool, pub secs: u32, pub length: u32, pub size: f32 }
pub fn record(c: &mut Canvas, s: &Spin) {
    // it comes out of the ring: as wide as that at first, and dark
    let ((x, y), u) = (RING, s.size); let r = DISC - (DISC - ROUND) * (1.0 - u); let z = r / DISC; let k = |v: u8| [(v as f32 * u) as u8; 3];
    c.disc(x, y, r, k(36)); for q in [61.0, 54.0, 47.0, 40.0] { c.arc(x, y, q * z, 1.0, 0.0, 360.0, H, k(88)); }
    // the light on it: its three colours part with the speed, and swap sides when it runs back; it opens like a fan
    let g = 9.0 * u; if g < 1.0 { return; }
    c.light(|c, k| for o in [0.0, 180.0] {
        let d = s.angle + o + (k - 1) as f32 * s.v.clamp(-4.0, 4.0) * 7.0 * u; let e = |r: f32, g: f32| { let q = (d + g).to_radians(); (x + r * z * q.sin(), y - r * z * q.cos()) };
        c.poly(&[e(30.0, -g), e(64.0, -g), e(65.0, 0.0), e(64.0, g), e(30.0, g)], TEXT);
    });
}
/// How wide the record is, and the ring it comes out of.
const DISC: f32 = 66.0;
const ROUND: f32 = 50.0;
pub const WIDER: f32 = DISC / ROUND - 1.0;
/// Its label with the time. While it comes it opens from the middle, over the time that stood there.
pub fn label(c: &mut Canvas, s: &Spin, a: Rgb) {
    let (x, y) = RING; let under = (s.size < 1.0).then(|| c.px.clone());
    c.disc(x, y, 31.0, if s.held { a } else if s.ready { TEXT } else { [150; 3] });
    let q = s.angle.to_radians(); c.disc(x + 26.0 * q.sin(), y - 26.0 * q.cos(), 2.6, BLACK);
    let t = clock(s.secs); let w = form(s.length.max(s.secs)); let f = big(w, 46, &[&F.j15, &F.j10]); count(c, f, &t, w, x as i32 - 1 - spread(f, w) / 2, y as i32 - f.cap / 2, BLACK);
    let ty = y as i32 + 12; if s.held { c.mid(&F.j10, &format!("{:.1}x", s.v), x, ty, BLACK); } else if !s.ready { c.mid(&F.j10, "loads", x, ty, BLACK); } else if !s.playing { c.rect(x as i32 - 4, ty, 3, 8, BLACK); c.rect(x as i32 + 2, ty, 3, 8, BLACK); }
    if let Some(under) = under { let r = 31.0 * s.size; for j in y as i32 - 33..y as i32 + 33 { for i in x as i32 - 33..x as i32 + 33 { if (i as f32 + 0.5 - x).powi(2) + (j as f32 + 0.5 - y).powi(2) > r * r { let n = (j * W + i) as usize; c.px[n] = under[n]; } } } }
}
/// A short sign while the light or, away from the player, the volume is changed. On the player it stands in for the
/// time, on the other pages for the head line, in Lines under the names and in the menu beside them.
#[derive(Clone, Copy, PartialEq)]
pub enum Sign { Light(i32), Volume(u32, bool) }
#[derive(Clone, Copy, PartialEq)]
pub enum Where { Player(Look), Menu, Page }
pub fn sign(c: &mut Canvas, i: Ink, s: Sign, on: Where) {
    let (x, y) = match on { Where::Player(Look::Lines) => (96, 28), Where::Player(Look::Cover) => (170, 6), Where::Player(_) => (182, 3), Where::Menu => (182, 36), Where::Page => (96, 3) };
    if on == Where::Page { c.rect(0, 1, 320, 22, BLACK); } else { c.rect(x - 2, y - 2, 132, 22, BLACK); } boxed(c, x, y, 128, 18);
    let (k, m) = (x + 12, y + 9);
    let n = match s {
        Sign::Light(n) => { c.disc(k as f32, m as f32, 2.6, i.accent); for (a, b) in [(0, -6), (0, 5), (-6, 0), (5, 0), (-4, -4), (3, -4), (-4, 3), (3, 3)] { c.rect(k + a, m + b, 1, 1, i.accent); } n }
        Sign::Volume(n, mute) => {
            c.rect(k - 5, m - 2, 3, 4, i.accent); for j in 0..4 { c.rect(k - 2 + j, m - 2 - j, 1, 4 + 2 * j, i.accent); }
            if mute { c.text(&F.j10, "MUTE", x + 26, y + 4, i.accent); return; }
            c.rect(k + 4, m - 2, 1, 4, i.accent); c.rect(k + 6, m - 4, 1, 8, i.accent); n as i32
        }
    };
    bar(c, x + 26, m, 66, n as f32 / 100.0, 0.0); count(c, &F.j10, &n.to_string(), "000", x + 121 - spread(&F.j10, "000"), y + 4, TEXT);
}
/// The number of a song while it is typed: a small window that comes out under the place of the song that plays or is picked.
pub struct Dial<'a> { pub text: &'a str, /** The song it points to. */ pub title: String, /** How many there are. */ pub count: usize, /** The last digit fitted none. */ pub no: bool, /** How far it is out, 0 to 1. */ pub out: f32 }
const DIAL: (i32, i32) = (104, 60);
/// Where it stands: on the player, and in a list of songs.
pub fn under(v: &View) -> (i32, i32) { if v.look == Look::Lines { ((sides(v).4 - 8).min(314 - DIAL.0), 23) } else if v.look == Look::Cover { (18, 23) } else { (2, 23) } }
pub const UNDER: (i32, i32) = (304 - DIAL.0, 20);
/// A text in two lines, the second one cut.
fn two(f: &Font, t: &str, w: i32) -> [String; 2] {
    if f.width(t) <= w { return [t.into(), String::new()]; }
    let cut = |i: &usize| f.width(t[..*i].trim_end()) <= w;
    let i = t.match_indices(' ').map(|m| m.0).filter(cut).last().filter(|i| *i > 0).unwrap_or_else(|| t.char_indices().map(|c| c.0).filter(cut).last().unwrap_or(0));
    [t[..i].trim_end().into(), f.fit(t[i..].trim_start(), w)]
}
pub fn dial(c: &mut Canvas, i: Ink, d: &Dial, (x, y): (i32, i32)) {
    let (w, h) = DIAL; let shut = ((1.0 - d.out) * h as f32).round() as i32; if shut >= h { return; }
    // it comes out from under the number like a drawer
    let old = (shut > 0).then(|| c.px.clone());
    // no crumbs of the arc above it, nor of the text of a row below it
    let (up, down) = if x < 10 { (4, 2) } else if (x, y) == UNDER { (1, 6) } else { (1, 2) };
    c.rr((x - 2) as f32, (y - up) as f32, (w + 4) as f32, (h + up + down) as f32, 6.0, BLACK); c.frame(x as f32, y as f32, w as f32, h as f32, 5.0, 2.0, if d.no { i.accent } else { TEXT });
    // the next digit goes to the right, so those before it stay
    let (f, l) = (&F.j20, x + 8); let e = c.text(f, d.text, l, y + 7, TEXT) + if d.text.is_empty() { 0 } else { 2 };
    c.rect(e, y + 7, 2, f.cap, i.accent);
    let t = if d.no || d.text.is_empty() { format!("1 to {}", d.count) } else { F.clean(&d.title) };
    for (k, t) in two(&F.j10, &t, w - 12).iter().enumerate() { c.text(&F.j10, t, l, y + 7 + f.cap + 5 + k as i32 * 12, i.accent); }
    if let Some(old) = old {
        let new = std::mem::replace(&mut c.px, old);
        for r in 0..h + down - shut { let (a, b) = (((y + r) * W) as usize, ((y + r + shut) * W) as usize); if b + W as usize <= new.len() { let (l, r) = ((x - 2).max(0) as usize, (x + w + 2).min(W) as usize); c.px[a + l..a + r].copy_from_slice(&new[b + l..b + r]); } }
    }
}
/// While the songs are being read: the number alone, 0 to 100, where the ring opens.
pub fn loading(c: &mut Canvas, k: f32) { let t = ((k * 100.0) as u32).min(100).to_string(); count(c, &F.j20, &t, "00", RING.0 as i32 - spread(&F.j20, "00") / 2, RING.1 as i32 - F.j20.cap / 2, TEXT); }
/// No songs at all.
pub fn empty(c: &mut Canvas, i: Ink) {
    c.px.fill(BLACK);
    loud(c, &F.j25, "NO SONGS", 160.0, 44, 2);
    c.mid(&F.t14, "Put songs in the Music folder", 160.0, 92, TEXT); c.mid(&F.t14, "of your CardputerZero", 160.0, 110, TEXT);
    c.mid(&F.j10, "ESC to close", 160.0, 148, i.accent);
}

/// Songs that belong to another user: how many songs and folders, and what to run once. File: the script was written.
pub fn locked(c: &mut Canvas, i: Ink, (songs, folders): (usize, usize), file: bool) {
    title(c, i, "LOCKED SONGS", &[("ESC", "close")]);
    let one = songs == 1 && folders == 0; let n = if folders > 0 || songs == 0 { "Some songs".into() } else if one { "1 song".into() } else { format!("{songs} songs") };
    c.text(&F.t14, &format!("{n} {} to another user,", if one { "belongs" } else { "belong" }), 8, 31, TEXT); c.text(&F.t14, if one { "so Sin Zero can't open it." } else { "so Sin Zero can't open them." }, 8, 47, TEXT);
    let mut line = |y: i32, t: &str, run: &str| { c.text(&F.j10, t, 9, y, i.accent); boxed(c, 8, y + 12, 304, 23); c.text(&F.t14, run, 16, y + 12 + (23 - F.t14.cap) / 2, LIT); };
    if file { line(69, "Run this once in the Terminal", &format!("sh ~/{}", crate::locks::FILE)); }
    line(if file { 110 } else { 80 }, if file { "or type this" } else { "Type this once in the Terminal" }, "sudo chown -R $USER: ~/Music/");
    c.text(&F.j10, "Type your password, then reopen Sin Zero.", 9, if file { 153 } else { 126 }, TEXT);
}

// ---------- the main menu

/// A name on the wheel. A folder of songs has their number below its name, and a sign while one of them plays. The word says
/// what there are so many of: "song".
pub struct Name { pub text: String, pub songs: Option<(usize, &'static str)>, pub plays: bool }
/// What the wheel shows: its names, the picked one, how far the wheel still is from standing (in names), and how far
/// the letters have come in, 0 to 1. Folder: the name of the folder they are in, empty in the main menu.
pub struct Menu { pub names: Vec<Name>, pub pick: usize, pub turn: f32, pub come: f32, pub folder: &'static str, /** Keys for the picked name, in three rows. */ pub keys: &'static [(&'static str, &'static str)],
    /// The names that are just leaving and the one that was picked, which way (1: into a folder), and for how long, in seconds.
    pub gone: Option<(Vec<Name>, usize, i32, f32)>,
    pub time: (u8, u8), pub power: Option<(u8, bool)>, pub run: u8 }
/// How long it takes from one set of names to the next.
pub const SHIFT: f32 = 0.2;
/// Where the ring stands: its middle on the edge of the screen, so that half of it is seen, and its size. For Looks::ring_at.
pub const HUB: ((f32, f32), f32) = ((0.0, 85.0), 1.35);
/// The names go round the ring, this far from its middle and this many degrees apart.
const REACH: f32 = 113.0;
const TURN: f32 = 34.0;
/// Everything of the menu but the ring, on black.
pub fn menu(c: &mut Canvas, i: Ink, m: &Menu) {
    c.px.fill(BLACK);
    let away = (1.0 - m.come) * 210.0;
    // into a folder the old names go into the ring and the new ones come from the right; back it is the other way round
    let far = |t: f32| { let u = 1.0 - (t / SHIFT).clamp(0.0, 1.0); 230.0 * u * u * u };
    if let Some((old, pick, way, t)) = &m.gone {
        names(c, i, old, *pick, 0.0, &|lag| *way as f32 * (far(t - lag) - 230.0));
        names(c, i, &m.names, m.pick, m.turn, &|lag| *way as f32 * far(t - lag));
        c.disc(HUB.0.0, HUB.0.1, REACH - 6.0, BLACK);
    } else { names(c, i, &m.names, m.pick, m.turn, &|_| away); }
    // the clock and the name of the folder stay in front of what comes by
    let x = RIGHT - group(&F.j10); if m.gone.is_some() { c.rect(x - 5, 0, W - x + 5, 25, BLACK); let w = F.j10.width(m.folder); if w > 0 { c.rect(RIGHT - w - 5, 151, W, 19, BLACK); } }
    status(c, &F.j10, m.time, m.power, m.run, x, STATUS, i.accent); c.right(&F.j10, m.folder, RIGHT, 155, TEXT);
    if m.gone.is_none() { for (n, (k, t)) in m.keys.iter().enumerate().filter(|e| !e.1.0.is_empty()) { let (y, w) = (116 + n as i32 * 13, F.j10.width(t)); c.text(&F.j10, t, RIGHT - w, y, i.accent); c.right(&F.j10, k, RIGHT - w - 5, y, TEXT); } }
}
/// The sign of what plays, standing on y.
fn bars(c: &mut Canvas, x: i32, y: i32) { for (j, h) in [(0, 5), (3, 9), (6, 7)] { c.rect(x + j, y - h, 2, h, LIT); } }
/// The names around the ring. `off`: how far they are to the right of their place, some seconds ago.
fn names(c: &mut Canvas, i: Ink, all: &[Name], pick: usize, turn: f32, off: &dyn Fn(f32) -> f32) {
    let n = all.len() as i32; let going = off(0.0) != off(0.03);
    for k in -3..=3 {
        let name = &all[(pick as i32 + k).rem_euclid(n) as usize]; let at = k as f32 + turn;
        // the one in the middle is large and has the accent; a name changes as it passes half way
        let on = at.abs() < 0.5; let f = if on { &F.j20 } else { &F.j15 };
        let put = |c: &mut Canvas, late: f32, lag: f32, h: Rgb| {
            let a = ((k as f32 + turn * late) * TURN).to_radians(); if a.abs() > 1.1 { return; }
            let (x, y) = ((HUB.0.0 + REACH * a.cos()).round() as i32 + off(lag).round() as i32, (HUB.0.1 + REACH * a.sin()).round() as i32); if x > W { return; }
            let Some((n, word)) = name.songs else { c.text(f, &name.text, x, y - f.cap / 2, h); return; };
            // a long name ends at the edge, the ones above and below before the clock and the name of the menu
            let y = y - f.cap / 2 - 6; let room = if on { RIGHT - 113 } else { 148 }; let f = if f.width(&name.text) <= room { f } else if on { &F.j15 } else { &F.j10 }; c.text(f, &f.fit(&name.text, room), x, y, h);
            let below = y + f.cap + 5; let e = c.text(&F.j10, &format!("{n} {word}{}", if n == 1 { "" } else { "s" }), x + 1, below, if h == i.accent { TEXT } else { h });
            if name.plays { bars(c, e + 7, below + F.j10.cap); }
        };
        // while it turns or slides, the layers of the white ones follow each other: red first
        if on { put(c, 1.0, 0.0, i.accent); } else if turn != 0.0 || going { c.light(|c, l| put(c, [0.8, 1.0, 1.2][l as usize], [0.0, 0.006, 0.012][l as usize], TEXT)); } else { put(c, 1.0, 0.0, TEXT); }
    }
}

// ---------- songs

/// The picked song has its artist, or its folder, on a second line. Shelf: the open folder, empty for all songs. Tops: the
/// folder of each row, for the results of a search in all songs.
pub struct Songs<'a> { pub sort: &'a str, pub rows: &'a [(String, String)], pub pick: usize, pub playing: Option<usize>, pub checked: usize, pub artist: &'a str, pub folder: &'a str,
    pub shelf: &'a str, pub find: Option<&'a crate::find::Find>, /** The row that leads back to the folders is picked. */ pub out: bool, pub tops: &'a dyn Fn(usize) -> String, pub kind: Kind<'a>, /** What just happened, in the place of the title. */ pub said: Option<&'a str> }
/// Whose songs they are: those of a folder, of a playlist, or all of them to be added to a playlist, with its name and whether a row is in it.
#[derive(Clone, Copy)]
pub enum Kind<'a> { Folder, List, Adding(&'a str, &'a dyn Fn(usize) -> bool) }
/// A box, with a hook in it for what is in a playlist.
fn hook(c: &mut Canvas, x: i32, y: i32, on: bool) { c.frame(x as f32, y as f32, 11.0, 11.0, 2.0, 1.0, TEXT); if on { for (j, k) in [(2, 5), (3, 6), (4, 7), (5, 6), (6, 5), (7, 4), (8, 3)] { c.rect(x + j, y + k - 1, 1, 2, LIT); } } }
/// The two points of the row that leads one folder up.
fn dots(c: &mut Canvas, x: i32, y: i32, d: i32) { for k in 0..2 { c.rect(x + k * (d + 4), y, d, d, TEXT); } }
pub fn songs(c: &mut Canvas, i: Ink, s: &Songs) {
    c.px.fill(BLACK);
    let hits = s.find.map(|f| (&f.hits, f.pick)); let (n, pick) = hits.map_or((s.rows.len(), s.pick), |(h, p)| (h.len(), p));
    if let Some(f) = s.find {
        // a magnifying glass, the words, and where the next letter goes
        c.frame(8.0, 4.0, 10.0, 10.0, 5.0, 1.6, i.accent); for k in 0..5 { c.rect(15 + k, 12 + k, 2, 2, i.accent); }
        let t = if n == 0 { "0 of 0".into() } else { format!("{} of {n}", pick + 1) }; c.right(&F.t14, &t, 302, 5, i.accent);
        let mut w = f.words.as_str(); while F.t14.width(w) > 176 { w = &w[1..]; }
        let x = c.text(&F.t14, w, 26, 5, TEXT) + 1 + if w.ends_with(' ') { 0 } else { 1 }; c.rect(x, 3, 2, 15, LIT);
        if let Kind::Adding(to, _) = s.kind && w.is_empty() { let e = c.text(&F.j10, "type to find, for", x + 7, 6, TEXT) + 5; c.text(&F.j10, &F.j10.fit(to, 302 - F.t14.width(&t) - 10 - e), e, 6, i.accent); }
        if n == 0 { c.mid(&F.t16, "no songs found", 160.0, 74, TEXT); let w = F.j10.width("ESC back"); let x = c.text(&F.j10, "ESC", 160 - w / 2, 98, TEXT); c.text(&F.j10, "back", x + 5, 98, i.accent); return; }
    } else {
        // from the right: the place in fixed cells, the order between its keys in the room of the longest name, and the folder in what is left
        let busy = s.checked < s.rows.len(); let name = if busy { "CHECKING".into() } else if s.shelf.is_empty() { "ALL SONGS".into() } else { F.clean(s.shelf).to_uppercase() };
        let x = 302 - spot_wide(n, n); spot(c, if busy { Some(s.checked) } else { (!s.out).then_some(pick + 1) }, n, x, 5, if busy { LIT } else { TEXT });
        let w = F.j10.width("Most dynamic"); let x = x - 12 - (w + F.j10.width("ZC") + 28); let e = cap(c, "Z", x, 2) + 6; c.text(&F.j10, s.sort, e + (w - F.j10.width(s.sort)) / 2, 5, TEXT); cap(c, "C", e + w + 6, 2);
        // the key that adds songs to a playlist stands before the order
        let x = if matches!(s.kind, Kind::List) { let x = x - 12 - (F.j10.width("B") + 12 + F.j10.width("add")); let e = cap(c, "B", x, 2); c.text(&F.j10, "add", e + 4, 5, i.accent); x + 8 } else { x };
        c.text(&F.j10, &F.j10.fit(&name, x - 20), 8, 5, if busy { LIT } else { i.accent });
    }
    if let Some(t) = s.said { c.rect(0, 0, W, 20, BLACK); boxed(c, 4, 1, 300, 18); c.mid(&F.j10, &F.j10.fit(t, 286), 154.0, 6, i.accent); }
    let up = if matches!(s.kind, Kind::List) { "back to the playlists" } else { "back to the folders" };
    if s.rows.is_empty() && s.find.is_none() { c.mid(&F.t16, "no songs in it", 154.0, 84, TEXT); for (k, (a, b)) in [("B", "add songs"), ("ENTER", "on the player adds the one that plays")].iter().enumerate() { let y = 114 + 16 * k as i32; let e = c.text(&F.j10, a, 154 - (F.j10.width(a) + 5 + F.j10.width(b)) / 2, y, TEXT); c.text(&F.j10, b, e + 5, y, i.accent); } }
    // above the songs, but not above what the search found, stands the way back to the folders
    let o = s.find.is_none() as usize; let (n, pick) = (n + o, if s.out { 0 } else { pick + o });
    let (first, mut y) = (pick.saturating_sub(2).min(n.saturating_sub(5)), 21);
    // the results of a search in all songs say which folder they are from
    let far = s.find.is_some() && s.shelf.is_empty();
    for k in first..n.min(first + 5) {
        if k < o {
            if s.out { let (g, d) = i.glide(8); rim(c, 4, y + 2 + g, 300, 43, 5.0, 0.0, d); dots(c, 13, y + 17, 3); c.text(&F.t14, up, 12, y + 27, i.accent); c.right(&F.t14, "ENTER", 296, y + 27, TEXT); y += 47; }
            else { dots(c, 9, y + 14, 2); c.text(&F.t14, up, 26, y + 6, i.accent); y += 24; }
            continue;
        }
        let place = hits.map_or(k - o, |(h, _)| h[k] as usize); let (name, value) = &s.rows[place]; let name = F.clean(name);
        let top = if far { F.j10.fit(&F.clean(&(s.tops)(place)), 96) } else { String::new() }; let value = if far { "" } else { value.as_str() };
        // while songs are added, a box in front says whether a song is in the playlist
        let has = if let Kind::Adding(_, f) = s.kind { Some(f(place)) } else { None }; let l = if has.is_some() { 18 } else { 0 };
        if k == pick {
            let (g, d) = i.glide(8); rim(c, 4, y + 2 + g, 300, 43, 5.0, 0.0, d); if let Some(on) = has { hook(c, 12, y + 9, on); }
            let w = if far { c.right(&F.j10, &top, 296, y + 10, i.accent); F.j10.width(&top) } else if value.is_empty() { -8 } else { F.t16.width(value) };
            c.right(&F.t16, value, 296, y + 9, TEXT); c.text(&F.t16, &F.t16.fit(&name, 276 - w - l), 12 + l, y + 9, TEXT);
            let does = match has { None => "ENTER play", Some(false) => "ENTER add", Some(true) => "ENTER take out" }; let q = 296 - F.t14.width(does); c.text(&F.t14, does, q, y + 27, TEXT);
            let (b, x) = if s.artist.is_empty() { folder(c, 12, y + 27, i.accent); (s.folder, 16) } else { (s.artist, 0) };
            c.text(&F.t14, &F.t14.fit(b, q - 22 - x), 12 + x, y + 27, i.accent);
            y += 47;
        } else {
            let w = if far { c.right(&F.j10, &top, 302, y + 7, i.accent); F.j10.width(&top) } else if value.is_empty() { -8 } else { F.t14.width(value) };
            c.right(&F.t14, value, 302, y + 6, TEXT);
            let x = if let Some(on) = has { hook(c, 9, y + 6, on); 26 } else if s.playing == Some(place) { bars(c, 9, y + 16); 22 } else { 8 };
            c.text(&F.t14, &F.t14.fit(&name, 292 - x - w), x, y + 6, TEXT);
            y += 24;
        }
    }
    c.rect(313, 24, 1, 142, TEXT); c.rr(311.0, 24.0 + 128.0 * pick as f32 / n.saturating_sub(1).max(1) as f32, 5.0, 14.0, 2.0, LIT);
}

// ---------- playlists

/// The name of a playlist while it is typed. For: the song that goes into it at once, or empty. Wrong: why it can't be taken, or empty.
pub struct Naming<'a> { pub words: &'a str, pub song: &'a str, pub rename: bool, pub wrong: &'a str }
pub fn naming(c: &mut Canvas, i: Ink, n: &Naming) {
    title(c, i, if n.rename { "RENAME PLAYLIST" } else { "NEW PLAYLIST" }, &[("ESC", "cancel"), ("ENTER", if n.rename { "save" } else { "make" })]);
    // as it will stand in the menu, in the largest letters in which all of it can be seen
    let t = n.words.to_uppercase(); let (f, mut w) = (if F.j20.width(&t) < 288 { &F.j20 } else { &F.j15 }, t.as_str()); while f.width(w) > 288 { w = &w[w.chars().next().map_or(0, char::len_utf8)..]; }
    boxed(c, 8, 52, 304, 34); let e = c.text(f, w, 16, 69 - f.cap / 2, TEXT); let e = if w.ends_with(' ') { 16 + f.width(&format!("{w}I")) - f.width("I") } else { e }; c.rect(e + if w.is_empty() { 0 } else { 3 }, 59, 2, 20, LIT);
    let k = format!("{} of {}", n.words.chars().count(), crate::lists::LONG); c.right(&F.j10, &k, 311, 92, i.accent);
    c.text(&F.j10, if n.words.is_empty() && n.wrong.is_empty() { "type a name" } else { n.wrong }, 9, 92, if n.wrong.is_empty() { TEXT } else { LIT });
    if !n.song.is_empty() { let e = c.text(&F.j10, "gets the song", 9, 152, i.accent) + 6; c.text(&F.j10, &F.j10.fit(n.song, 311 - e), e, 152, TEXT); }
}
/// The window over the player that puts the song into playlists. Lists: name, how many songs, and whether this one is in it.
pub struct Window<'a> { pub song: &'a str, pub lists: &'a [(String, usize, bool)], pub pick: usize, pub said: Option<&'a str> }
pub fn window(c: &mut Canvas, i: Ink, w: &Window) {
    let (x, y, wide, high) = (36, 9, 248, 152); c.rect(x - 4, 0, wide + 8, H, BLACK); c.frame(x as f32, y as f32, wide as f32, high as f32, 5.0, 2.0, TEXT);
    let (l, r) = (x + 10, x + wide - 10); c.text(&F.j10, "ADD TO PLAYLIST", l, y + 8, i.accent); if w.pick < w.lists.len() { c.right(&F.j10, &format!("{} of {}", w.pick + 1, w.lists.len()), r, y + 8, i.accent); }
    c.text(&F.t14, &F.t14.fit(w.song, r - l), l, y + 23, TEXT); c.rect(x + 2, y + 40, wide - 4, 1, TEXT);
    let n = w.lists.len() + 1; let first = w.pick.saturating_sub(1).min(n.saturating_sub(4));
    for k in first..n.min(first + 4) {
        let y = y + 43 + (k - first) as i32 * 22; if k == w.pick { let (g, d) = i.glide(6); rim(c, x + 5, y + g, wide - 10, 22, 5.0, 0.0, d); }
        if let Some((name, songs, on)) = w.lists.get(k) { hook(c, l + 2, y + 5, *on); let t = songs.to_string(); c.right(&F.t14, &t, r - 4, y + 6, if *on { LIT } else { TEXT }); c.text(&F.t14, &F.t14.fit(name, r - l - 34 - F.t14.width(&t)), l + 20, y + 6, TEXT); }
        else { c.rect(l + 3, y + 10, 9, 1, i.accent); c.rect(l + 7, y + 6, 1, 9, i.accent); c.text(&F.t14, "NEW PLAYLIST", l + 20, y + 6, i.accent); }
    }
    let y = y + high - 15;
    if let Some(t) = w.said { c.mid(&F.j10, &F.j10.fit(t, r - l), (x + wide / 2) as f32, y, LIT); return; }
    let does = match w.lists.get(w.pick) { None => "new", Some(l) if l.2 => "take out", _ => "add" }; let e = c.text(&F.j10, "ENTER", l, y, TEXT); c.text(&F.j10, does, e + 5, y, i.accent);
    c.right(&F.j10, "close", r, y, i.accent); c.right(&F.j10, "ESC", r - F.j10.width("close") - 5, y, TEXT);
}
/// Before a playlist goes.
pub fn question(c: &mut Canvas, i: Ink, name: &str) {
    let (x, y, w, h) = (36, 36, 248, 74); c.rr((x - 3) as f32, (y - 3) as f32, (w + 6) as f32, (h + 6) as f32, 7.0, BLACK); c.frame(x as f32, y as f32, w as f32, h as f32, 5.0, 2.0, TEXT);
    c.mid(&F.j15, &F.j15.fit(&format!("DELETE {name}?"), w - 20), 160.0, y + 10, TEXT); c.mid(&F.j10, "its songs stay on the card", 160.0, y + 31, i.accent);
    let e = c.text(&F.j10, "DEL", x + 12, y + 53, TEXT); c.text(&F.j10, "again = yes", e + 5, y + 53, i.accent); let r = x + w - 12; c.right(&F.j10, "keep it", r, y + 53, i.accent); c.right(&F.j10, "ESC", r - F.j10.width("keep it") - 5, y + 53, TEXT);
}

// ---------- settings

/// The room size has no number of its own among the settings: this one stands for it on the 3D tab.
pub const SIZE: usize = SET.len();
/// The setting above or below on a tab, around the ends. The 3D tab begins with the room size.
pub fn next(tab: usize, pick: usize, by: i32) -> usize {
    let r = tab_rows(tab); if tab != 0 { return r.start + (pick as i32 - r.start as i32 + by).rem_euclid(r.len() as i32) as usize; }
    let n = r.len() as i32 + 1; let at = if pick == SIZE { 0 } else { pick as i32 + 1 }; match (at + by).rem_euclid(n) { 0 => SIZE, k => k as usize - 1 }
}
/// The groups of the settings as the menu and the pages call them.
pub const NAMES: [&str; 8] = ["3D SOUND", "EQ", "TONE", "SPEED", "STEREO", "LOUDNESS", "SETTINGS", "SONG CHANGE"];
pub const TABS: [&str; 8] = ["3D", "EQ", "TONE", "SPEED", "EARS", "LEVEL", "SCREEN", "NEXT"];
/// The settings of a tab, by number.
pub fn tab_rows(tab: usize) -> std::ops::Range<usize> { let a = SET.iter().position(|s| s.group == TABS[tab]).unwrap_or(0); a..a + SET.iter().filter(|s| s.group == TABS[tab]).count() }
/// A choice as a text of fixed cells: the number before the unit, so that both stay in their place.
fn slot(t: &str) -> String { match t.split_once(' ') { Some((n, e)) if n.parse::<u32>().is_ok() => format!("{n:>2} {e:<3}"), _ => t.into() } }
/// One of several words. The arrows stand as far apart as the longest one needs, w, and the word in the middle of that.
/// The picked one shows the keys that change it. All of it ends at `right`.
fn choice(c: &mut Canvas, t: &str, w: i32, right: i32, y: i32, k: Rgb) {
    // in the middle between its two keys
    let (a, b) = (F.j10.width("Z") + 8, F.j10.width("C") + 8); let end = right - b - 4; let x = end - w - 4 - a;
    c.text(&F.t14, t, end - w + (w - F.t14.width(t)) / 2, y, k);
    if k == LIT { cap(c, "C", end + 4, y - 3); cap(c, "Z", x, y - 3); } else { c.tri(end + 9, y, 9, k, true); c.tri(x + 5, y, 9, k, false); }
}
/// The width of the longest of them.
fn widest<'a>(all: impl Iterator<Item = &'a str>) -> i32 { all.map(|t| F.t14.width(&slot(t))).max().unwrap_or(0) }
/// Why a setting does nothing now. The room size is not among the settings: it goes with the 3D amount.
pub fn unused(m: &crate::mind::Mix, mode: usize, id: usize) -> Option<&'static str> {
    let (mode, i) = (crate::player::MODES[mode % 3], if id == SIZE { Id::Amount as usize } else { id });
    if heard(i, mode, m.on().is_some()) { return None; }
    Some(match SET[i].group { "3D" => if mode == crate::player::Mode::Off { "3D is off" } else { "only with SPIN" }, "SPEED" => "songs only", _ => "only with 3D off" })
}
/// `pick` is the number of the setting. Mode and size: the 3D sound. Up: where Esc leads.
#[allow(clippy::too_many_arguments)]
pub fn settings(c: &mut Canvas, i: Ink, s: &Sets, mix: &crate::mind::Mix, tab: usize, pick: usize, mode: usize, size: usize, up: &str) {
    if TABS[tab] == "EQ" { eq(c, i, s, pick, up); return; }
    title(c, i, NAMES[tab], &[("ESC", up), ("R", "normal")]);
    let rows = tab_rows(tab); let few = rows.len() < 5; let step = if few { 28 } else if rows.len() > 5 { 19 } else { 23 };
    let mut y = 30;
    if tab == 0 {
        for (k, n) in ["OFF", "ROOM", "SPIN"].iter().enumerate() {
            let x = 6 + k as i32 * 64;
            card(c, i, x, 62, k == mode); named(c, i, x, 62, &(k + 1).to_string(), n, k == mode);
        }
        let (on, t) = (pick == SIZE, ["SMALL", "BIG", "HUGE"][size % 3]); let idle = unused(mix, mode, SIZE).is_some(); let k = if idle { DULL } else if on { LIT } else { TEXT };
        if on { let (_, d) = i.glide(23); rim(c, 204, 28, 112, 19, 4.0, 0.0, d); }
        let w = ["SMALL", "BIG", "HUGE"].iter().map(|t| F.j10.width(t)).max().unwrap_or(0);
        c.text(&F.j10, "SIZE", 211, 33, if idle { DULL } else { i.accent }); c.tri(301, 34, 9, k, true); c.text(&F.j10, t, 297 - w + (w - F.j10.width(t)) / 2, 33, k); c.tri(285 - w, 34, 9, k, false); y = 52;
    }
    for n in rows {
        let (e, on, v, m) = (&SET[n], n == pick, s.raw(n), y + step / 2); let t = m - F.t14.cap / 2;
        if on { let (g, d) = i.glide(step); rim(c, 4, y + g, 312, step, 5.0, 0.0, d); }
        let idle = unused(mix, mode, n); c.text(&F.t14, e.name, 12, t, if idle.is_some() { DULL } else { TEXT });
        let k = if idle.is_some() { DULL } else if on { LIT } else { TEXT };
        // the picked one says why, in the place of its line
        let why = idle.filter(|_| on); if let Some(w) = why { c.right(&F.j10, w, if e.unit.contains('|') { 281 - F.j10.width("ZC") - widest(e.unit.split('|')) } else { 240 }, t, i.accent); }
        if n == Id::Accent as usize {
            for (k, (_, h)) in ACCENTS.iter().enumerate() { let x = 128 + k as i32 * 30; if k as i32 == v { rim(c, x - 3, m - 9, 28, 18, 4.0, 0.0, 0.0); } c.rect(x + 1, m - 5, 20, 10, *h); }
        } else if e.unit.contains('|') { choice(c, &s.shown(n), widest(e.unit.split('|')), 310, t, k); }
        else {
            let z = |q: i32| (q - e.min.min(0)) as f32 / (e.max - e.min.min(0)) as f32;
            let z = |q: i32| if e.min > 0 && n != Id::Bright as usize { (q - e.min) as f32 / (e.max - e.min) as f32 } else { z(q) };
            if why.is_none() { (if idle.is_some() { dull } else { bar })(c, 128, m, 104, z(v), if e.min < 0 { z(0) } else { 0.0 }); }
            // the digits are all as wide, and what follows them stands at the right edge
            let t2 = if n == Id::Balance as usize && v != 0 { format!("{} {:>3}%", if v > 0 { "R" } else { "L" }, v.abs()) } else { s.shown(n) };
            let t2 = if t2.len() < 9 { &t2 } else { t2.split(' ').next().unwrap_or("") };
            c.right(&F.t14, t2, 306, t, k);
        }
        y += step;
    }
    if TABS[tab] == "NEXT" {
        let t = if pick == Id::Trim as usize { ["Cuts silence where a song starts or ends,", "if it is long. Never in the middle."] } else { ["The next song fades in as this one ends.", "Off: one right after the other."] };
        for (k, t) in t.iter().enumerate() { c.text(&F.j10, t, 12, 104 + k as i32 * 14, i.accent); }
    }
    if TABS[tab] == "SCREEN" {
        if pick == Id::Wire as usize { keys(c, 149, &[("ENTER", "set up")], &[]); c.right(&F.j10, "uses the mic, keeps no sound", 311, 152, i.accent); }
        if pick == Id::Stay as usize { c.text(&F.j10, "hold ESC while a song plays: it plays on", 12, 152, i.accent); }
        if pick == Id::Dark as usize { keys(c, 149, &[], &[("O", "off now")]); }
        if pick == Id::Saver as usize { c.right(&F.j10, "unused Wi-Fi, Bluetooth rest in the dark", 311, 152, i.accent); }
        if pick == Id::Bright as usize { c.right(&F.j10, "for the whole CPZ", 311, 152, i.accent); } else if pick == Id::Accent as usize { c.right(&F.j10, "for this app", 311, 152, i.accent); }
    }
}
fn eq(c: &mut Canvas, i: Ink, s: &Sets, pick: usize, up: &str) {
    title(c, i, NAMES[1], &[("ESC", up), ("R", "normal")]);
    let first = Id::E31 as usize; let name = s.shown(Id::Preset as usize);
    if pick < first { rim(c, 4, 29, 312, 24, 5.0, 0.0, 2.0 * i.part); c.text(&F.t14, "EQ preset", 12, 36, TEXT); choice(c, &name, widest(SET[pick].unit.split('|')), 310, 36, LIT); }
    else { c.text(&F.t14, SET[pick].name, 12, 36, TEXT); c.right(&F.t14, &s.shown(pick), 128, 36, LIT); let x = 306 - widest(SET[Id::Preset as usize].unit.split('|')); c.right(&F.t14, "EQ preset", x - 8, 36, i.accent); c.text(&F.t14, &name, x, 36, i.accent); }
    c.rect(8, 104, 304, 1, TEXT);
    for (k, l) in ["31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"].iter().enumerate() {
        let (x, on, b) = (25 + k as i32 * 30, first + k == pick, s.raw(first + k)); let y = 104 - b * 3;
        if on { let (g, d) = i.glide(30); rim(c, x - 14 + g, 58, 29, 109, 5.0, if i.way == 0 { 0.0 } else { d }, if i.way == 0 { d } else { 0.0 }); }
        c.rect(x, 66, 1, 77, TEXT); if b != 0 { c.rect(x - 1, y.min(104), 3, b.abs() * 3 + 1, if b > 0 { LIT } else { i.accent }); }
        c.rect(x - 9, y - 5, 19, 11, BLACK); part(c, x - 8, y - 4, 17, 9, 2.0, 0.0, if on { -2.0 * i.part } else { 0.0 });
        c.mid(&F.j10, l, x as f32 + 0.5, 151, TEXT);
    }
}

// ---------- sound tests

/// `on`: this one is playing. Hearing: stage 0 low, 1 high, 2 the result.
pub struct Testing { pub pick: usize, pub on: bool, pub hz: u32, pub stage: u32, pub low: u32, pub high: u32, /** It comes out of the built-in speaker: tone::note says what that means for the test. */ pub speaker: bool, /** Something can be heard: not muted, and not turned down to nothing. */ pub loud: bool }
/// A pitch: fixed cells for the digits from x on, then the unit. The cells in front that aren't needed stay empty.
fn hz(c: &mut Canvas, i: Ink, f: &Font, v: u32, form: &str, x: i32, y: i32) {
    c.light(|q, k| count(q, f, &v.to_string(), form, x + k - 1, y, TEXT)); c.text(&F.j15, "Hz", x + spread(f, form) + 8, y + f.cap - F.j15.cap, i.accent);
}
/// The top line of a page: its name, and keys with what they do.
fn title(c: &mut Canvas, i: Ink, t: &str, right: &[(&str, &str)]) {
    c.px.fill(BLACK); c.text(&F.t14, t, 8, 6, TEXT); c.rect(4, 23, 312, 1, TEXT);
    let mut x = 312;
    for (k, n) in right { x -= F.j10.width(n); c.text(&F.j10, n, x, 6, i.accent); x -= F.j10.width(k) + 5; c.text(&F.j10, k, x, 6, TEXT); x -= 12; }
}
/// From `low` to 20 kHz, filled from a to b.
fn scale(c: &mut Canvas, i: Ink, y: i32, low: f32, a: f32, b: f32, mark: Option<f32>) {
    let z = |f: f32| ((f / low).max(1e-3).ln() / (20000.0 / low).ln()).clamp(0.0, 1.0);
    bar(c, 18, y, 284, z(b), z(a));
    for (f, s) in [(20.0, "20"), (100.0, "100"), (1000.0, "1k"), (10000.0, "10k"), (20000.0, "20k")].into_iter().filter(|m| m.0 >= low) {
        let (x, w) = (18.0 + 284.0 * z(f), F.j10.width(s) as f32);
        c.rect(x.round() as i32, y + 5, 1, 4, i.accent); c.text(&F.j10, s, (x - w / 2.0).max(10.0).min(310.0 - w).round() as i32, y + 12, i.accent);
    }
    if let Some(m) = mark { c.light(|q, k| q.disc(18.0 + 284.0 * z(m) + ((1 - k) * 2) as f32, y as f32 + 0.5, 5.0, TEXT)); }
}
/// The tests that make no sense on the built-in speaker.
const EARS: [usize; 4] = [0, 4, 5, 7];
pub fn tests(c: &mut Canvas, i: Ink, t: &Testing) {
    let hearing = t.pick == 0 && (t.on || t.stage == 2);
    if !t.on && !hearing {
        title(c, i, "SOUND TESTS", &[("T", "close"), ("ENTER", "start")]);
        for (k, e) in TESTS.iter().enumerate() { let y = 27 + k as i32 * 17; if k == t.pick { let (g, d) = i.glide(17); rim(c, 4, y + g, 312, 17, 5.0, 0.0, d); } c.text(&F.t14, e.name, 12, y + 3, TEXT); if EARS.contains(&k) { c.right(&F.j10, "headphones", 306, y + 4, i.accent); } }
        return;
    }
    let done = hearing && t.stage == 2;
    title(c, i, TESTS[t.pick].name, if done { &[("ESC", "back"), ("ENTER", "again")] } else { &[("ENTER", "stop")] });
    // the sign of a sound, right now; without its waves when nothing can be heard
    if t.on {
        let (x, y) = (F.t14.width(TESTS[t.pick].name) + 20, 11);
        c.rect(x, y - 2, 3, 4, i.accent); for j in 0..4 { c.rect(x + 3 + j, y - 2 - j, 1, 4 + 2 * j, i.accent); }
        if t.loud { for (a, h) in [(9, 2), (11, 4), (13, 6)] { c.rect(x + a, y - h, 1, 2 * h, i.accent); } } else { c.text(&F.j10, "OFF", x + 11, y - 5, TEXT); }
    }
    // the speaker plays nothing low, so the scale begins higher
    let low = if t.speaker { 100.0 } else { 20.0 };
    if done {
        // the lowest one never needs a fifth digit
        for (x, n, v, form) in [(18, "LOWEST", t.low, "0000"), (170, "HIGHEST", t.high, "00000")] {
            c.text(&F.j10, n, x, 34, i.accent);
            if v > 0 { hz(c, i, &F.j20, v, form, x, 50); } else { let s = if t.speaker && x == 18 { "headphones" } else { "not heard" }; c.light(|q, k| { q.text(&F.j15, s, x + k - 1, 52, TEXT); }); }
        }
        if t.low > 0 && t.high > 0 { scale(c, i, 88, low, t.low as f32, t.high as f32, None); } else { scale(c, i, 88, low, low, low, (t.high > 0).then_some(t.high as f32)); }
    } else if hearing { loud(c, &F.j25, if t.stage == 0 { "LOW..." } else { "HIGH..." }, 160.0, 46, 1); c.mid(&F.j10, "the pitch stays secret", 160.0, 84, i.accent); }
    else if t.hz > 0 { // in a sweep the last digits would only flicker
        let v = if t.pick == 2 || t.hz < 1000 { t.hz } else if t.hz < 10000 { t.hz / 10 * 10 } else { t.hz / 100 * 100 };
        hz(c, i, &F.j25, v, "00000", 160 - (spread(&F.j25, "00000") + 8 + F.j15.width("Hz")) / 2, 38); let low = if t.pick == 2 { 20.0 } else { low };
        scale(c, i, 82, low, low, t.hz as f32, Some(t.hz as f32)); }
    else { loud(c, &F.j25, "PLAYING", 160.0, 58, 1); }
    c.text(&F.t14, if done { "For fun, not a medical test" } else { TESTS[t.pick].hint }, 10, 126, TEXT);
    if t.speaker { c.text(&F.j10, crate::tone::note(t.pick), 10, 150, i.accent); } else if !done { c.text(&F.j10, "Don't turn it up for high tones", 10, 150, i.accent); }
}

// ---------- ENDLESS

/// Sliders that fit under the programs; the others scroll.
const FIT: usize = 5;
/// The lines of the page that are no program.
pub const LINES: usize = crate::mind::ROWS - crate::mind::PROGRAMS.len();
/// The order on the screen, by the number of the line in mind.rs: each program moves at least one of the first five, so that
/// it can be seen without scrolling. The timer is the last.
const ORDER: [usize; LINES] = [11, 10, 3, 6, 0, 1, 2, 7, 5, 4, 8, 9, 12];
/// The row of mind.rs for a row of the page. The programs are the same in both.
pub fn line(row: usize) -> usize { let n = crate::mind::PROGRAMS.len(); if row < n { row } else { n + ORDER[row - n] } }
/// Why a row of mind.rs does nothing with what is on now: of the programs only Focus has the pulse, Sleep has no drums, and
/// while drums and hi-hat are off their sound is idle too. In the own mix everything works.
pub fn silent(m: &crate::mind::Mix, row: usize) -> Option<&'static str> {
    let n = crate::mind::PROGRAMS.len(); let off = |r: usize| m.strip(r).1 == 0.0;
    if crate::mind::heard(m.on(), row) { (m.on().is_some_and(|i| i < n) && row == n + 2 && off(n) && off(n + 1)).then_some("drums are off") } else if row == n + 11 { Some("only with FOCUS") } else { Some("not with SLEEP") }
}
/// How far a slider is, 0 to 1.
fn level(m: &crate::mind::Mix, row: usize) -> f32 { m.strip(row).1 }
/// Where the sliders stood when a program was started or put back, and for how long they have been on their way since.
/// They glide to their new places, all at once; the numbers are there at once.
#[derive(Clone, Copy)]
pub struct Slide { from: [f32; LINES], t: f32, /** How long the word that every slider is off still stands. */ none: f32 }
impl Default for Slide { fn default() -> Slide { Slide { from: [0.0; LINES], t: 9.0, none: 0.0 } } }
impl Slide {
    const TIME: f32 = 0.25;
    /// To be called before the values change.
    pub fn start(&mut self, m: &crate::mind::Mix) { *self = Slide { from: std::array::from_fn(|k| self.at(m, k)), t: 0.0, none: 0.0 }; }
    pub fn tick(&mut self, dt: f32) { self.t += dt; if self.none > 0.0 { self.none = (self.none - dt).max(-0.01); } else { self.none = 0.0; } }
    pub fn busy(&self) -> bool { self.t < Slide::TIME + 0.05 || self.none != 0.0 }
    /// ENTER found nothing to play: a word says so for a while, or until the next key.
    pub fn tell(&mut self) { self.none = 1.5; }
    pub fn hush(&mut self) { self.none = 0.0; }
    pub fn none(&self) -> bool { self.none > 0.0 }
    fn at(&self, m: &crate::mind::Mix, k: usize) -> f32 {
        let to = level(m, crate::mind::PROGRAMS.len() + k); let u = 1.0 - (self.t / Slide::TIME).min(1.0); if u == 0.0 { to } else { to + (self.from[k] - to) * u * u * u }
    }
}
pub fn mind(c: &mut Canvas, i: Ink, m: &crate::mind::Mix, pick: usize, slide: &Slide, playing: bool) {
    use crate::mind::{KITS, PROGRAMS, TIMES};
    let n = PROGRAMS.len();
    // beside the title: how to close, what ENTER does with a program, and the usual places of the sliders
    let mut keys = vec![("M", "close"), ("R", "normal")]; if pick < n { keys.push(("ENTER", if m.on() == Some(pick) { "stop" } else { "play" })); }
    else if m.on() == Some(crate::mind::OWN) { keys.push(("ENTER", "stop")); } else if m.on().is_none() && !m.empty() { keys.push(("ENTER", "play")); }
    // the own mix has no card: while it is on, its name stands filled in the place of the title
    let own = m.on() == Some(crate::mind::OWN); title(c, i, if own { "" } else { "ENDLESS" }, &keys);
    if own { c.rr(5.0, 3.0, 61.0, 17.0, 4.0, i.accent); c.text(&F.j10, "OWN MIX", 5 + (61 - F.j10.width("OWN MIX")) / 2, 3 + (17 - F.j10.cap) / 2, BLACK); }
    if m.on().is_some() && !playing { c.pause(70, 6, 10); }
    // filled: it plays; the thick frame: it is picked
    let all = ["FOCUS", "LO-FI", "CALM", "SLEEP", "NATURE"]; let at = |k: usize| 5 + k as i32 * 62;
    for k in 0..all.len() { if k != pick || m.on() == Some(k) { card(c, i, at(k), 61, m.on() == Some(k)); } }
    if pick < n && m.on() == Some(pick) { c.frame(at(pick) as f32 + 1.0, 29.0, 59.0, 17.0, 3.0, 2.0, BLACK); }
    if pick < n { let (g, d) = i.glide(62); rim(c, at(pick) + g, 28, 61, 19, 4.0, d, 0.0); }
    for (k, t) in all.iter().enumerate() { named(c, i, at(k), 61, "", t, m.on() == Some(k)); }
    // the list: name, slider, value; how much of it is seen, and where, on the right
    let first = pick.saturating_sub(n + FIT / 2).min(LINES - FIT); let (top, high) = (52, 115);
    c.rect(313, top, 1, high, TEXT); c.rr(311.0, (top + high * first as i32 / LINES as i32) as f32, 5.0, (high * FIT as i32 / LINES as i32) as f32, 2.0, LIT);
    for k in 0..FIT {
        let place = n + first + k; let row = line(place); let (name, value, _) = m.row(row); let (on, y) = (place == pick, top + k as i32 * 23); let (mid, t) = (y + 11, y + 11 - F.t14.cap / 2);
        if on { let (g, d) = i.glide(23); rim(c, 4, y + g, 300, 23, 5.0, 0.0, d); }
        let why = silent(m, row); let idle = why.is_some(); let none = on && slide.none(); let why = if none { Some("all sliders off") } else { why }; let h = if idle { DULL } else if on { LIT } else { TEXT }; c.text(&F.t14, name, 12, t, if idle { DULL } else { TEXT });
        if on && let Some(w) = why { c.right(&F.j10, w, if row == n + 2 { 200 } else { 258 }, t, i.accent); }
        if row == n + 2 { choice(c, &value, widest(KITS.into_iter()), 298, t, h); }
        else if row + 1 == n + LINES { choice(c, &value, F.t14.width("never").max(F.t14.width(&slot(&format!("{} min", TIMES[TIMES.len() - 1])))), 298, t, h); }
        else { if why.is_none() || !on { (if idle { dull } else { bar })(c, 112, mid, 144, slide.at(m, row - n), 0.0); } c.right(&F.t14, &value, 296, t, h); }
    }
}

// ---------- help

/// All keys, in groups.
const HELP: [[&[(&str, &str)]; 3]; 2] = [
    [&[("MUSIC", ""), ("Q  W E", "play, back, next"), ("DEL", "playlist, station"), ("Z  C", "10 seconds"), ("0 - 9", "song number"), ("R  J", "repeat, shuffle"), ("P  N", "DJ, presets")], &[("SOUND", ""), ("S D A", "volume, mute")], &[("LISTS", ""), ("F Z X C", "move, change"), ("ENTER", "choose")]],
    [&[("SCREEN", ""), ("B  V", "next look"), ("U  I", "darker, brighter"), ("O", "off"), ("G", "sleep timer")], &[("PAGES", ""), ("TAB", "main menu, radio"), ("L", "songs, G: find"), ("M  Y", "endless, youtube"), ("T", "sound tests"), ("K", "player"), ("ESC", "back, hold: close")], &[]]];
pub fn help(c: &mut Canvas, i: Ink) {
    title(c, i, "KEYS", &[("H", "close"), ("ENTER", "intro")]);
    for (x, to, side) in [(8, 56, 0), (166, 202, 1)].map(|(x, to, s)| (x, to, HELP[s])) {
        for (n, (k, t)) in side.into_iter().flatten().enumerate() { let y = 26 + n as i32 * 12; c.text(&F.j10, k, x, y, if t.is_empty() { i.accent } else { TEXT }); c.text(&F.j10, t, to, y, TEXT); }
    }
}

/// Who made it, as in the other apps.
pub fn credits(c: &mut Canvas, i: Ink, coin: bool) {
    title(c, i, "CREDITS", &[("ESC", "menu"), ("ENTER", if coin { "github" } else { "bitcoin" })]);
    c.light(|q, k| q.eye(12.0 + (k - 1) as f32 * 2.0, 36.0, 48.0, TEXT)); c.text(&F.j20, "sl01220", 72, 42, TEXT);
    for (n, (k, t)) in [("FROM", "Taiwan"), ("SCHOOL", "High school, year 1"), ("INSTA", "@sl01220"), ("REDDIT", "u/sl01220"), ("FONTS", "Jersey, Terminus"), ("EARS", "MIT KEMAR")].iter().enumerate() {
        let y = 76 + n as i32 * 15; c.text(&F.j10, k, 12, y, i.accent); c.text(&F.j10, t, 65, y, TEXT);
    }
    c.qr(191, 30, 121, coin); c.mid(&F.j10, if coin { "Donate Bitcoin" } else { "github.com/sl01220" }, 251.5, 156, TEXT);
}

// ---------- YouTube

pub fn youtube(c: &mut Canvas, i: Ink, t: &crate::tube::Tube) {
    c.px.fill(BLACK);
    let mut x = c.text(&F.j10, "YOUTUBE", 8, 9, i.accent) + 10; c.rect(4, 29, 312, 1, TEXT);
    let mut w = t.words.as_str();
    while F.t16.width(w) > 300 - x { w = &w[1..]; }
    if !w.is_empty() { x = c.text(&F.t16, w, x, 8, TEXT); if w.ends_with(' ') { x += 1; } }
    c.rect(x + 2, 7, 2, 13, LIT);
    let first = t.pick.saturating_sub(2).min(t.hits.len().saturating_sub(4));
    for (k, h) in t.hits.iter().enumerate().skip(first).take(4) {
        let (y, s) = (34 + (k - first) as i32 * 26, clock(h.secs));
        if k == t.pick { rim(c, 4, y, 312, 25, 5.0, 0.0, 2.0 * i.part); }
        c.right(&F.t14, &s, 306, y + 8, TEXT); c.text(&F.t14, &F.t14.fit(&F.clean(&h.title), 282 - F.t14.width(&s)), 12, y + 8, TEXT);
    }
    if t.hits.is_empty() && t.note.is_empty() { c.mid(&F.t14, "Type, then ENTER", 160.0, 82, i.accent); }
    if !t.note.is_empty() {
        if let Some((w, k)) = t.note.strip_suffix('%').and_then(|n| n.rsplit_once(' ')).and_then(|(w, k)| Some((w, k.parse::<u32>().ok()?))) {
            let e = c.text(&F.j10, w, 8, 152, TEXT) + 6; count(c, &F.j10, &k.to_string(), "000", e, 152, TEXT);
            let e = c.text(&F.j10, "%", e + spread(&F.j10, "000") + 1, 152, TEXT) + 12; bar(c, e, 157, 311 - e, k as f32 / 100.0, 0.0);
        } else { c.text(&F.j10, &F.j10.fit(&t.note, 303), 8, 152, TEXT); }
    } else if t.hits.is_empty() { keys(c, 149, &[("ENTER", "search"), ("ESC", "back")], &[]); } else {
        #[allow(unused_mut)] let mut k = vec![("ENTER", "play"), ("ESC", "back")];
        keys(c, 149, &k, &[]);
    }
}

// ---------- radio

const STAR: [&str; 9] = ["....#....", "....#....", "...###...", "#########", ".#######.", "..#####..", "..#####..", ".###.###.", ".#.....#."];
/// The stations: the saved ones have a star. Plays: the one that is heard, or none.
/// The setup of a headset: its three buttons in a row, and the one that is asked for has the rim.
pub fn headset(c: &mut Canvas, i: Ink, s: Option<&crate::wire::Setup>, on: bool) {
    title(c, i, "HEADSET BUTTONS", &[("ESC", if s.is_some_and(|s| s.done()) { "settings" } else { "cancel" })]); let Some(s) = s else { return };
    if !on && !s.done() { c.mid(&F.j15, "Plug in your headphones", 160.0, 70, TEXT); c.mid(&F.j10, "with the round plug", 160.0, 92, i.accent); return; }
    let one = s.done() && s.got[0] == 0 && s.got[2] == 0; let ask = crate::wire::Setup::ORDER.get(s.step).copied();
    let t = match ask { Some(k) => format!("{} the {} button", if s.half() { "Once more" } else { "Press" }, ["TOP", "MIDDLE", "BOTTOM"][k]), None => "All set".into() }; c.mid(&F.j15, &t, 160.0, 37, TEXT);
    for k in 0..3 {
        let x = 16 + k as i32 * 98; let asked = ask == Some(k); let known = s.got[k] > 0; if asked { rim(c, x, 64, 92, 50, 7.0, 0.0, 2.0); } else { c.frame(x as f32, 64.0, 92.0, 50.0, 7.0, 1.0, if known { i.accent } else { DULL }); }
        let ink = if asked { LIT } else if known { TEXT } else { DULL }; let mid = x as f32 + 46.0; c.mid(&F.j10, ["TOP", "MIDDLE", "BOTTOM"][k], mid, 71, ink);
        c.mid(&F.j15, if asked { if s.half() { "1 of 2" } else { "0 of 2" } } else if known { ["Back", "Play", "Next"][k] } else if s.done() || ask != Some(1) && k == 0 { "none" } else { "..." }, mid, 89, ink);
    }
    if one { c.mid(&F.j10, "press twice: next song, three times: back", 160.0, 125, i.accent); } else if !s.note.is_empty() { c.mid(&F.j10, s.note, 160.0, 125, LIT); }
    if s.done() { keys(c, 149, &[("ENTER", "done")], &[]); } else if s.step > 0 { keys(c, 149, &[("ENTER", "it has none")], &[]); }
}
/// A and B in turn, with the song that plays.
pub fn ear(c: &mut Canvas, i: Ink, e: &crate::ear::Ear, plays: bool) {
    use crate::ear::{CHECKS, PARTS, ROUNDS};
    title(c, i, "TUNE BY EAR", &[("ESC", "cancel")]);
    if !e.begun {
        c.mid(&F.j15, if plays { "Use a song you know well" } else { "Play a song first" }, 160.0, 38, TEXT);
        for (k, t) in ["You hear it in two ways, A and B.", "Pick the one that sounds better.", "It takes about 3 minutes."].iter().enumerate() { c.mid(&F.t14, t, 160.0, 66 + k as i32 * 21, TEXT); }
        return if plays { keys(c, 149, &[("ENTER", "start"), ("S", ""), ("D", "volume")], &[]) } else { keys(c, 149, &[("Q", "play")], &[]) };
    }
    if e.done() {
        let (won, lost) = e.score();
        if e.flat() { c.mid(&F.j15, "No change needed", 160.0, 58, TEXT); c.mid(&F.t14, "You heard no difference.", 160.0, 86, TEXT); return keys(c, 149, &[("ENTER", "done"), ("R", "again")], &[]); }
        for (k, (n, v)) in PARTS.iter().zip(e.vals()).enumerate() {
            let y = 34 + k as i32 * 21; c.text(&F.t14, n, 12, y, TEXT); c.rect(90, y + 5, 150, 1, DULL); c.rect(165, y, 1, 11, TEXT); let w = (v.abs() * 12.0) as i32;
            if w > 0 { c.rr(if *v > 0.0 { 166.0 } else { (165 - w) as f32 }, y as f32 + 1.0, w as f32, 9.0, 2.0, i.accent); } c.right(&F.t14, &if *v == 0.0 { "0".to_string() } else { format!("{v:+.0} dB") }, 308, y, TEXT);
        }
        let t = if won == CHECKS { "Blind check: you picked it every time".to_string() } else if won > lost { format!("Blind check: you picked it {won} of {CHECKS} times") } else if lost > won { "Blind check: you liked it better without".into() } else { "Blind check: no clear winner".into() };
        c.text(&F.j10, &t, 12, 124, if won > lost { i.accent } else { LIT }); return keys(c, 149, &[("ENTER", "keep it"), ("R", "again")], &[]);
    }
    let (t, n) = match e.check() { Some(k) => ("Blind check".to_string(), format!("{} of {CHECKS}", k + 1)), None => (format!("Listen to the {}", PARTS[e.part()].to_lowercase()), format!("{} of {ROUNDS}", e.step() + 1)) };
    c.text(&F.j15, &t, 12, 35, TEXT); c.right(&F.j10, &n, 308, 38, i.accent);
    for k in 0..2 {
        let (x, on) = (30 + k as i32 * 136, e.side == k); let mid = x as f32 + 62.0; if on { rim(c, x, 58, 124, 56, 7.0, 0.0, 2.0); } else { c.frame(x as f32, 58.0, 124.0, 56.0, 7.0, 1.0, if e.heard[k] { TEXT } else { i.accent }); }
        c.mid(&F.j15, ["A", "B"][k], mid, 68, if on { LIT } else { TEXT }); c.mid(&F.j10, if on { if plays { "you hear this" } else { "paused" } } else if e.heard[k] { "heard" } else { "press to hear" }, mid, 93, if on { LIT } else { i.accent });
    }
    if e.both() { c.mid(&F.j10, "Is the one you hear now better?", 160.0, 125, TEXT); keys(c, 149, &[("ENTER", "better"), ("N", "same")], &[("DEL", "back")]); } else { c.mid(&F.j10, if e.side == 0 { "Now press B" } else { "Now press A" }, 160.0, 125, TEXT); keys(c, 149, &[("A", ""), ("B", "hear")], &[("DEL", "back")]); }
}
/// The correction for the user's headphones: which one is on, and all there are.
pub fn phones(c: &mut Canvas, i: Ink, p: &crate::phones::Phones) {
    c.px.fill(BLACK); c.rect(4, 26, 312, 1, TEXT); let n = p.rows.len();
    let x = c.text(&F.j10, "HEADPHONES", 8, 8, i.accent) + 10; let place = if n > 0 { format!("{} of {n}", p.pick + 1) } else { String::new() }; c.right(&F.j10, &place, 311, 8, i.accent);
    let end = 301 - F.j10.width("0000 of 0000"); let mut w = p.words.as_str(); while F.t16.width(w) > end - x - 6 { w = &w[1..]; }
    let e = if w.is_empty() { x - 2 } else { c.text(&F.t16, w, x, 7, TEXT) + w.ends_with(' ') as i32 }; if p.seek { c.rect(e + 2, 5, 2, 15, LIT); if w.is_empty() { c.text(&F.j10, "type the name", e + 10, 8, TEXT); } }
    let first = p.pick.saturating_sub(2).min(n.saturating_sub(5));
    for k in first..(first + 5).min(n) {
        let y = 29 + (k - first) as i32 * 21; if k == p.pick { let (g, d) = i.glide(if n > 5 { 0 } else { 21 }); rim(c, 4, y + g, 301, 20, 5.0, 0.0, d); }
        let on = p.is_on(k); if on { dotted(c, &STAR, 12, y + 5, LIT); } c.text(&F.t14, &F.t14.fit(&F.clean(p.name(k)), 297 - 28), 28, y + 5, if on { LIT } else { TEXT });
    }
    if n > 0 { c.rect(313, 31, 1, 100, TEXT); c.rr(311.0, 31.0 + 86.0 * p.pick as f32 / (n - 1).max(1) as f32, 5.0, 14.0, 2.0, LIT); } else { c.mid(&F.t14, "Not in the list", 160.0, 76, TEXT); }
    let t = if n == 0 { "Try fewer letters, or only the number" } else if p.is_on(p.pick) && p.on.is_some() { "On. ENTER turns it off, to hear the difference" } else if p.ear(p.pick) == Some(false) { "For headphones that are not in the list" } else { "Evens out the sound of your headphones" }; c.text(&F.j10, &F.j10.fit(t, 303), 8, 137, i.accent);
    let mut k = vec![]; if n > 0 { k.push(("ENTER", if p.ear(p.pick) == Some(false) { "start" } else if p.is_on(p.pick) && p.on.is_some() { "off" } else { "use" })); } if !p.seek { k.push(("G", "find")); if p.ear(p.pick) != Some(false) { k.push(("E", "by ear")); } } keys(c, 151, &k, &[("ESC", if p.seek || p.found() { "all" } else { "back" })]);
}
pub fn radio(c: &mut Canvas, i: Ink, r: &crate::station::Radio, plays: &str) {
    c.px.fill(BLACK); c.rect(4, 26, 312, 1, TEXT); let n = r.rows.len();
    let x = c.text(&F.j10, "RADIO", 8, 8, i.accent) + 10; let place = if n > 0 { format!("{} of {n}", r.pick + 1) } else { String::new() }; c.right(&F.j10, &place, 311, 8, i.accent);
    let end = 301 - F.j10.width("00 of 00"); let mut w = if r.seek { r.words.as_str() } else { r.asked() }; while F.t16.width(w) > end - x - 6 { w = &w[w.chars().next().map_or(0, char::len_utf8)..]; }
    let e = if w.is_empty() { x - 2 } else { c.text(&F.t16, w, x, 7, TEXT) + w.ends_with(' ') as i32 }; if r.seek { c.rect(e + 2, 5, 2, 15, LIT); }
    if w.is_empty() { c.text(&F.j10, if r.seek { "name, genre or country" } else { "saved and popular" }, if r.seek { e + 10 } else { x }, 8, TEXT); }
    let first = r.pick.saturating_sub(1).min(n.saturating_sub(4));
    for (k, s) in r.rows.iter().enumerate().skip(first).take(4) {
        let y = 29 + (k - first) as i32 * 26; if k == r.pick { rim(c, 4, y, 301, 25, 5.0, 0.0, 2.0 * i.part); }
        if s.url == plays { bars(c, 12, y + 17); } else if r.saved(s) { dotted(c, &STAR, 12, y + 8, LIT); }
        let land = F.j10.fit(&F.clean(&s.land), 84); c.right(&F.j10, &land, 297, y + 9, i.accent); c.text(&F.t14, &F.t14.fit(&F.clean(&s.name), 297 - 28 - if land.is_empty() { 0 } else { F.j10.width(&land) + 10 }), 28, y + 8, TEXT);
    }
    if n > 0 { c.rect(313, 31, 1, 100, TEXT); c.rr(311.0, 31.0 + 86.0 * r.pick as f32 / (n - 1).max(1) as f32, 5.0, 14.0, 2.0, LIT); }
    // what goes on, or else what the picked one plays
    let note = r.note(); if n == 0 { c.mid(&F.t14, if note.is_empty() { "No stations yet" } else { note }, 160.0, 76, TEXT); } else if !note.is_empty() { c.text(&F.j10, note, 8, 137, LIT); } else if let Some(s) = r.picked() { c.text(&F.j10, &F.j10.fit(&F.clean(&s.about), 303), 8, 137, i.accent); }
    if r.seek { return keys(c, 151, &[("ENTER", "search")], &[("ESC", "cancel")]); }
    let mut k = vec![]; if let Some(s) = r.picked() { k = vec![("ENTER", "play"), ("DEL", if r.saved(s) { "remove" } else { "save" })]; } else if !r.busy() && !r.found() { k.push(("ENTER", "try again")); } k.push(("G", "find")); keys(c, 151, &k, &[("ESC", "back")]);
}
