//! Lo-fi drums that write themselves: kick, snare, and a hi-hat for those who want one.
//!
//! Every bar is put together from hand-written halves and has to pass good() before it is played. The plan:
//! a groove stays 16 bars, now and then 8 or 24; every 8 bars a small part of it changes for sure, and inside the 8 bars
//! two of them are a little different; bars 2, 4, 6 answer bars 1, 3, 5; the 8th leads on, weaker or stronger each time.
//! Choosing happens at the start of a bar only. Nothing here can loop without end: see pick().
use super::Rng;

pub const KITS: [&str; 4] = ["Dusty", "Soft", "Tape", "Room"];
/// How loud kick, snare and hat of each kit are, so that all kits sound about as loud: Dusty was 5 to 6 dB above the others.
const LEVEL: [[f32; 3]; KITS.len()] = [[0.53, 0.6, 1.0], [1.0; 3], [1.0; 3], [1.0; 3]];
struct Hit { sound: usize, at: usize, amp: f32, wait: usize }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Part { /** Snare on 2 and 4. */ Plain, /** One snare, on 3. */ Half, Fill, Break }
/// One bar. Bit i is step i of 16; soft is a light extra snare, ghost one that is felt more than heard.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Bar { part: Part, kick: u16, main: u16, soft: u16, ghost: u16, hat: u16 }

/// How loud each kind of snare is. The hand moves every hit between HAND and 1.
const MAIN: f32 = 0.9;
const SOFT: f32 = 0.32;
const GHOST: f32 = 0.16;
const HAND: f32 = 0.86;
/// The light snares of a fill grow towards the next 1.
const fn grow(i: usize) -> f32 { MAIN * (0.35 + 0.015 * i as f32) }
// a ghost is never as loud as a light snare, and nothing is as loud as the main one
const _: () = assert!(GHOST < SOFT * HAND && SOFT < MAIN * HAND && grow(15) < MAIN * HAND);

const fn m(s: &str) -> u16 { let (b, mut v, mut i) = (s.as_bytes(), 0, 0); while i < b.len() { if b[i] == b'x' { v |= 1 << i; } i += 1; } v }
const BEATS: u16 = m("x...x...x...x...");
const OFFS: u16 = m("..x...x...x...x.");
const TWO_FOUR: u16 = m("....x.......x...");
const THREE: u16 = m("........x.......");
const LAST: u16 = m("..............xx");
const ODD: u16 = m(".x.x.x.x.x.x.x.x");

/// Kicks of the first half: all start on the 1. The snare falls on the 5th place.
const FRONT: [u16; 11] = [m("x.x...x."), m("x......."), m("x......."), m("x.....x."), m("x......x"), m("x..x...."), m("x.x....."), m("x..x...x"), m("x..x..x."), m("x.x....x"), m("x.....xx")];
/// Kicks of the second half: the snare falls on the 5th place here too.
const BACK: [u16; 28] = [m("......x."), m(".......x"), m("...x...x"), m("..xx..x."), m("x..x..x."), m(".xx...x."), m("x..x...x"), m("xx....x."), m("..x....."), m("x......."), m("x.x....."), m(".x......"), m("..xx...."), m("..x...x."), m("..x....x"), m(".x....x."), m(".x.....x"), m("x.....x."), m("x......x"), m("x..x...."), m("...x...."), m("........"), m("xx......"), m(".xx....."), m("x.x...x."), m("x.x....x"), m("...x..x."), m(".x.x....")];
/// Kicks under one snare on 3.
const HALF: [u16; 9] = [m("x.....x........."), m("x......x........"), m("x..x............"), m("x.........x....."), m("x..x......x....."), m("x......x..x....."), m("x..........x...."), m("x.....x.......x."), m("x..x..........x.")];
/// A light extra snare just before or after a main one, or none.
const EXTRA: [u16; 7] = [m("...x"), m("......x"), m(".......x"), m("..........x"), m("...........x"), m("..............x"), m("...............x")];
const GHOSTS: [u16; 14] = [0, m(".......x"), m(".........x"), m("...............x"), m("..x"), m("..........x"), m("...........x"), m(".......x.x"), m(".......x.......x"), m(".........x.....x"), m("..x.......x"), m("..x............x"), m(".......x...x"), m(".......x.x.....x")];
/// The hi-hat: eighths, eighths with a step more or less, sixteenths with gaps, off-beat, sparse.
const HATS: [u16; 14] = [m("x.x.x.x.x.x.x.x."), m("x.x.x.x.x.x.x.x."), m("x.x.x.xxx.x.x.x."), m("x.x.x.x.x.x.x.xx"), m("x.xxx.x.x.xxx.x."), m("x.x...x.x.x...x."), m("x.x.x.x.x.x.x..."),
    m("x.xxx.xxx.xxx.xx"), m("xxx.xxx.xxx.xxx."), m("x.xxx.xxx.x.x.xx"), m("..x...x...x...x."), m("..x...x...x..xx."), m("x...x...x...x..."), m("x...x...x...x.x.")];
/// k kick, X main snare, s light snare, g ghost. For the last beat, the last two, and the whole bar.
const FILL1: [&str; 6] = ["X.ss", "X.s.", "X..s", "Xs.s", "X.gs", "X.sk"];
const FILL2: [&str; 12] = ["k.s.X.ss", "k..sX.s.", "..ssX.ss", "k.ssX.ss", "s.s.X.s.", "k.ksX.ss", "..s.X.ss", "k.gsX.sk", "..ksX.s.", "k.s.X..s", "s..sX.ss", ".ks.X.ss"];
const FILL4: [&str; 10] = ["k..kX.s.k.s.X.ss", "k...X.s.s.k.X.ss", "k.k.X..s..s.X.ss", "k...X...k.ssX.s.", "k..kX..k..ssX.ss", "k...X.ss..ksX.s.", "k.s.X.s.k.s.X.s.", "k..sX..sk..sX.ss", "k.k.X.s..ks.X.ss", "k...X.sk..s.X..s"];
/// The drums hold their breath for a bar, and most of them call the next one in.
const BREAKS: [&str; 11] = ["....X.......X...", "....X.......X.ss", "....X..g....X..s", "....X.....s.X...", "k...X.........ss", "k...X..........s", "k..kX.........ss", "k.k.X.........s.", "k...X.....k...s.", "k...X...k.....ss", "k..kX..k......ss"];
/// Which bar comes when: the call 0, its answer 1, another answer 2. The 8th is a fill or a break.
const FORMS: [[usize; 7]; 5] = [[0, 1, 0, 1, 0, 1, 0], [0, 0, 0, 1, 0, 0, 0], [0, 1, 0, 2, 0, 1, 0], [0, 1, 2, 1, 0, 1, 0], [0, 0, 1, 0, 0, 0, 2]];

/// What is played when nothing else passed: plain and proven.
const fn safe(kick: &str) -> Bar { Bar { part: Part::Plain, kick: m(kick), main: TWO_FOUR, soft: 0, ghost: 0, hat: HATS[0] } }
const SAFE: [Bar; 4] = [safe("x.........x....."), safe("x......x..x....."), safe("x.....x...x....."), safe("x......xx.......")];
const SAFE_FILL: Bar = Bar { part: Part::Fill, soft: LAST, ..SAFE[0] };
/// How often it chooses again before it takes the safe one.
const TRIES: usize = 48;
/// How many grooves it remembers, and for how many of them the same kicks stay away.
const KEEP: usize = 128;
const KICKS: usize = 80;
/// How an 8th bar can lead on: 0 a light touch, 1, 2 or 4 beats of fill, 5 a break. At the end of a groove it is clearer.
const ENDS: [&[usize]; 2] = [&[0, 0, 0, 1, 1, 1, 1, 2, 2, 5], &[1, 1, 2, 2, 2, 2, 4, 4, 5, 5]];

/// The most steps from one hit to the next, around the end of the bar.
fn gap(x: u16) -> u32 { let (mut y, mut n) = (x, 1); while y != 0xffff && n < 16 { y |= x.rotate_left(n); n += 1; } n }
/// Is this bar one that works? Every bar that is played has passed this, fills and breaks too. The rules look
/// around the end of the bar (rotate), so any good bar can follow any other.
fn good(b: &Bar) -> bool {
    let Bar { part, kick: k, main: s, soft, ghost, hat } = *b;
    let all = k | s | soft | ghost; let n = |x: u16| x.count_ones();
    // one drum at a time: a kick under the snare takes its crack away, a ghost under anything is not heard
    if n(k) + n(s) + n(soft) + n(ghost) != n(all) { return false; }
    // no kick right after the 1 or right after a main snare: it sounds like a mistake
    if k & (0b10 | s.rotate_left(1)) != 0 { return false; }
    // one pair of kicks on neighbouring steps at most, so three in a row can't happen either
    if n(k & k.rotate_left(1)) > 1 { return false; }
    // more than two kicks between the eighths and the beat can't be counted any more
    if n(k & ODD) > 2 { return false; }
    // crowded: four hits on four steps is a drum roll, not a beat
    if (0..16).any(|i| n(all.rotate_right(i) & 15) > 3) { return false; }
    // ghosts: few, never on a beat, never in the tail of the main snare
    if n(ghost) > 3 || ghost & (BEATS | s.rotate_left(1)) != 0 { return false; }
    // hats: never four steps in a row, that is a machine gun at this tempo
    if hat & hat.rotate_left(1) & hat.rotate_left(2) & hat.rotate_left(3) != 0 { return false; }
    // they keep the time: on at least three beats or three off-beats
    let time = (3..=12).contains(&n(hat)) && (n(hat & BEATS) > 2 || n(hat & OFFS) > 2);
    let one = k & 1 != 0;
    match part {
        // 2 and 4 are holy. One kick is too empty, six are too many; more than 6 steps without a drum is a hole
        Part::Plain => one && s == TWO_FOUR && (2..=5).contains(&n(k)) && n(soft) < 2 && n(all) < 10 && gap(k | s) < 7 && time,
        Part::Half => one && s == THREE && (2..=3).contains(&n(k)) && n(soft) < 2 && n(all) < 8 && gap(k | s) < 9 && time,
        // a fill keeps 1, 2 and 4, has light snares, and its last hit is right before the next 1
        Part::Fill => one && s == TWO_FOUR && n(k) < 6 && (1..=6).contains(&n(soft)) && (k | soft) & LAST != 0 && gap(k | s | soft) < 7,
        // the one bar that may leave out the kick, but then 2 and 4 stay. It never just stops: something leads on
        Part::Break => (one || k == 0 && s == TWO_FOUR) && s & !TWO_FOUR == 0 && s & 16 != 0 && (2..7).contains(&n(k | s | soft)) && gap(k | s | soft) < 12 && (s & 1 << 12 != 0 || (k | soft) & LAST != 0),
    }
}
/// Not busy: 8 hits at most. Only fills may have more.
fn calm(b: &Bar) -> bool { (b.kick | b.main | b.soft | b.ghost).count_ones() < 9 }
/// Chooses until it is good and wanted, but not for ever: then it takes the safe one.
fn pick(r: &mut Rng, safe: Bar, mut make: impl FnMut(&mut Rng) -> Bar, want: impl Fn(&Bar) -> bool) -> Bar {
    for _ in 0..TRIES { let b = make(r); if good(&b) && want(&b) { return b; } }
    safe
}
/// A fill or a break as it is written, from step from on.
fn read(b: &mut Bar, t: &str, from: usize) {
    let keep = (1u32 << from) as u16; let keep = keep.wrapping_sub(1);
    for x in [&mut b.kick, &mut b.main, &mut b.soft, &mut b.ghost] { *x &= keep; }
    for (i, c) in t.bytes().enumerate() { let x = 1 << (from + i); match c { b'k' => b.kick |= x, b'X' => b.main |= x, b's' => b.soft |= x, b'g' => b.ghost |= x, _ => {} } }
}
/// One of these that was not played lately. The lists are all longer than the memory.
fn unlike(r: &mut Rng, of: &[&'static str], last: &[&'static str; 4]) -> &'static str { let k = r.n(of.len()); (0..of.len()).map(|i| of[(k + i) % of.len()]).find(|t| !last.contains(t)).unwrap_or(of[k]) }
/// One step of the hi-hat more or less, between the beats. Its last try goes through all of them, so it always finds one.
fn nudge(r: &mut Rng, fig: u16) -> u16 { let k = r.n(8); (0..8).map(|i| fig ^ 1 << [3, 6, 11, 2, 7, 10, 15, 14][(k + i) % 8]).find(|h| [*h, h | BEATS].iter().all(|h| good(&Bar { hat: *h, ..SAFE[0] }))).unwrap_or(fig) }
fn one<T: Copy>(r: &mut Rng, of: &[T]) -> T { of[r.n(of.len())] }
/// Two halves, a light extra now and then, and ghosts where there is room.
fn make(r: &mut Rng, front: u16, back: u16, ghost: u16, hat: u16) -> Bar {
    let kick = front | back << 8; let soft = if r.yes(0.3) { one(r, &EXTRA) } else { 0 };
    Bar { part: Part::Plain, kick, main: TWO_FOUR, soft, ghost: ghost & !(kick | soft), hat }
}
fn name(b: &Bar) -> u32 { b.kick as u32 | (b.soft as u32) << 16 }

pub struct Beat { rng: Rng, sound: Vec<Vec<f32>>, pub kit: usize, /** How loud the hi-hat is, and the rest. */ pub hat: f32, pub drum: f32,
    /// The call and its two answers, their hi-hat, how late every second step is, and the order of the bars.
    call: [Bar; 3], fig: u16, swing: f32, form: usize, bars: [Bar; 8], ready: bool, last: [u32; KEEP], count: usize, hits: Vec<Hit>,
    /// The hi-hat of each bar without room for fills, how many blocks of 8 bars the groove still has, how the last 8th bar led on, and the last fills.
    ticks: [u16; 8], left: usize, end: usize, fills: [&'static str; 4] }
impl Beat {
    pub(super) fn new(seed: u32) -> Beat {
        let mut t = &include_bytes!("../assets/drums.bin")[..]; let mut sound = vec![];
        while t.len() > 4 { let n = u32::from_le_bytes(t[..4].try_into().unwrap()) as usize * 2; sound.push(t[4..4 + n].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0 * LEVEL[sound.len() / 3 % KITS.len()][sound.len() % 3]).collect()); t = &t[4 + n..]; }
        Beat { rng: Rng::new(seed), sound, kit: 0, hat: 0.0, drum: 1.0, call: [SAFE[0]; 3], fig: HATS[0], swing: 0.24, form: 0, bars: [SAFE[0]; 8], ready: false, last: [0; KEEP], count: 0, hits: Vec::with_capacity(24), ticks: [HATS[0]; 8], left: 0, end: 9, fills: [""; 4] }
    }
    /// The hi-hat when kick and snare are off: it plays on through fills and breaks, and never without the beats,
    /// or an off-beat figure would sound like a beat in the wrong place.
    fn alone(&self, n: usize) -> u16 { let x = self.ticks[n] | BEATS; if good(&Bar { hat: x, ..SAFE[0] }) { x } else { self.ticks[n] } }
    /// How late every second step comes, in samples. The music asks too, so both lean the same way.
    pub(super) fn late(&self, len: usize) -> usize { (len as f32 * self.swing).min(2880.0) as usize }
    /// A new groove, none of the last KEEP.
    fn fresh(&mut self, len: usize) {
        let (r, last, count) = (&mut self.rng, &self.last, self.count);
        // slow programs get a kick more: their gaps last longer
        let most = if len > 11000 { 1 + r.n(2) } else { r.n(3) } as u32 + 3;
        // the old hi-hat may go on, with one step changed: that ties the grooves together
        self.fig = if count > 0 && r.yes(0.35) { nudge(r, self.fig) } else { one(r, &HATS) }; let fig = self.fig;
        let u = r.u(); self.left = if u < 0.15 { 1 } else if u < 0.35 { 3 } else { 2 };
        let new = |b: &Bar| (0..count.min(KEEP)).all(|i| { let o = last[(count - 1 - i) % KEEP]; o != name(b) && (i >= KICKS || o as u16 != b.kick) });
        let spare = SAFE.into_iter().find(new).or(SAFE.into_iter().find(|b| count == 0 || b.kick != last[(count - 1) % KEEP] as u16)).unwrap_or(SAFE[0]);
        let any = |r: &mut Rng| { let (f, b, g) = (one(r, &FRONT), one(r, &BACK), one(r, &GHOSTS)); make(r, f, b, g, fig) };
        // if nothing of this density is new, any density will do; only then the safe ones
        let spare = pick(r, Bar { hat: fig, ..spare }, any, |b| calm(b) && new(b));
        self.call[0] = pick(r, spare, any, |b| (most - 1..=most).contains(&b.kick.count_ones()) && calm(b) && new(b));
        self.last[count % KEEP] = name(&self.call[0]); self.count += 1;
        // many hats want to be straighter
        let old = self.swing;
        // and the swing never jumps far
        for _ in 0..8 { self.swing = if fig.count_ones() > 9 { one(r, &[0.12, 0.16, 0.2]) } else { one(r, &[0.16, 0.2, 0.24, 0.27, 0.3]) }; if count == 0 || (self.swing - old).abs() < 0.09 { break; } }
        self.form = r.n(FORMS.len()); self.answers();
    }
    /// The answers keep one half of the call and change the other.
    fn answers(&mut self) {
        let (r, a, fig) = (&mut self.rng, self.call[0], self.fig); let (front, back) = (a.kick & 255, a.kick >> 8);
        self.call[1] = pick(r, a, |r| { let (b, g) = (one(r, &BACK), if r.yes(0.5) { a.ghost } else { one(r, &GHOSTS) }); make(r, front, b, g, fig) }, |b| b.kick != a.kick && calm(b));
        let b1 = self.call[1];
        self.call[2] = pick(r, b1, |r| { let (f, b) = if r.yes(0.4) { (one(r, &FRONT), back) } else { (front, one(r, &BACK)) }; make(r, f, b, a.ghost, fig) }, |b| b.kick != a.kick && b.kick != b1.kick && calm(b));
    }
    /// One small change for the drums and one step of the hi-hat, so it is heard with either of them alone. The kicks of the call stay.
    fn vary(&mut self) {
        self.fig = nudge(&mut self.rng, self.fig); let fig = self.fig; for b in &mut self.call { b.hat = fig; }
        let k = self.rng.n(3);
        for i in 0..3 {
            let (r, a, old) = (&mut self.rng, self.call[0], self.call);
            match (k + i) % 3 {
                0 => self.call[0] = pick(r, a, |r| Bar { ghost: one(r, &GHOSTS) & !(a.kick | a.soft), ..a }, |b| b.ghost != a.ghost && calm(b)),
                1 => self.call[0] = pick(r, a, |r| { let soft = if a.soft != 0 { 0 } else { one(r, &EXTRA) }; Bar { soft, ghost: a.ghost & !soft, ..a } }, |b| *b != a && calm(b)),
                _ => self.answers(),
            }
            if self.call[0] != old[0] || self.call[1].kick != old[1].kick { return; }
        }
    }
    /// The bar b with a detail changed: a ghost note, a light snare or, in an answer, one kick moved or left out.
    fn detail(r: &mut Rng, b: Bar, call: u16) -> Bar {
        // only the half that differs from the call is touched, the other one ties them together
        let half = if (b.kick ^ call) & 255 != 0 { 0x00fe } else { 0xff00 };
        pick(r, b, |r| match r.n(if b.kick == call { 2 } else { 4 }) {
            0 => Bar { ghost: one(r, &GHOSTS) & !(b.kick | b.soft), ..b },
            1 => { let soft = if b.soft != 0 { 0 } else { one(r, &EXTRA) }; Bar { soft, ghost: b.ghost & !soft, ..b } }
            _ => { let k = 1 << r.n(16) & b.kick & half; let to = [k << 1, k >> 1, 0][r.n(3)] & half; let kick = b.kick & !k | to; Bar { kick, ghost: b.ghost & !kick, soft: b.soft & !kick, ..b } }
        }, |x| *x != b && calm(x) && (x.kick != call || x.kick == b.kick))
    }
    /// A fill of 1, 2 or 4 beats over the bar b.
    fn fill(r: &mut Rng, b: Bar, beats: usize, last: &mut [&'static str; 4], not: Bar) -> Bar {
        let from = 16 - beats * 4; let b = Bar { part: Part::Fill, soft: 0, ..b }; let mut t = "";
        let thin = beats > 1 && r.yes(0.5);
        let x = pick(r, Bar { hat: b.hat, ..SAFE_FILL }, |r| {
            let mut x = b; t = unlike(r, match beats { 1 => &FILL1, 2 => &FILL2, _ => &FILL4 }, last); read(&mut x, t, from);
            // the hat makes room for a long fill
            if thin { x.hat &= BEATS | OFFS; if beats == 2 { x.hat &= 0x0fff; } } x
        }, |x| *x != not);
        last.rotate_right(1); last[0] = t; x
    }
    /// The next 8 bars, all of them good.
    fn block(&mut self) {
        let (old, was) = (self.bars, self.ticks); let f = FORMS[self.form]; let c = self.call; let (r, last) = (&mut self.rng, &mut self.fills);
        // now and then the 4th bar is different: half the time, or a small fill
        let p = r.u(); let b = c[f[3]];
        let fourth = if p < 0.1 { pick(r, b, |r| { let kick = one(r, &HALF); Bar { part: Part::Half, kick, main: THREE, soft: 0, ghost: c[0].ghost & !(kick | THREE), hat: b.hat } }, |_| true) }
            else if p < 0.3 { Beat::fill(r, b, 1, last, old[7]) } else { b };
        let drums = |b: &Bar| [b.kick, b.main, b.soft, b.ghost];
        // details: one bar of 3 and 4 or of 5 and 6 gets one in the drums, the other two get one in the hat. Never the same 8 bars again
        for _ in 0..TRIES {
            for i in 0..7 { self.bars[i] = c[f[i]]; self.ticks[i] = self.fig; } self.bars[3] = fourth; self.ticks[7] = self.fig;
            let pair = 2 + 2 * r.n(2); let mut i = pair + r.n(2); if self.bars[i].part != Part::Plain { i = pair; }
            self.bars[i] = Beat::detail(r, self.bars[i], c[0].kick);
            let i = 6 - pair + r.n(2); self.ticks[i] = nudge(r, self.fig); self.bars[i].hat = self.ticks[i];
            if (0..7).any(|i| drums(&self.bars[i]) != drums(&old[i])) && (0..7).any(|i| self.ticks[i] | BEATS != was[i] | BEATS) { break; }
        }
        // the 8th bar, never as strong as the one before
        let a = c[f[6]]; let of = ENDS[(self.left == 1) as usize]; let k = r.n(of.len());
        let mut how = (0..of.len()).map(|i| of[(k + i) % of.len()]).find(|e| *e != self.end).unwrap_or(1);
        if how == 0 {
            // a light touch: one soft snare or a kick runs up to the next 1
            self.bars[7] = pick(r, a, |r| { let mut x = Bar { soft: 0, ..a }; let i = 14 + r.n(2); if r.yes(0.6) { x.soft = 1 << i; } else { x.kick |= 1 << i; } x.ghost &= !(x.soft | x.kick); x }, |x| *x != a && *x != old[7] && calm(x));
            if self.bars[7] == a { how = if self.end == 1 { 2 } else { 1 }; }
        }
        if how == 5 {
            let hat = [a.hat, a.hat & 0x00ff, 0][r.n(3)]; let mut t = "";
            self.bars[7] = pick(r, Bar { hat: a.hat, ..SAFE_FILL }, |r| { let mut x = Bar { part: Part::Break, hat, ..a }; t = unlike(r, &BREAKS, last); read(&mut x, t, 0); x }, |x| *x != old[7]);
            last.rotate_right(1); last[0] = t;
        } else if how > 0 { self.bars[7] = Beat::fill(r, a, how, last, old[7]); }
        self.end = how;
        // the last gate: nothing gets past it
        for b in &mut self.bars { if !good(b) { *b = SAFE[0]; } }
    }
    pub(super) fn step(&mut self, s: u64, len: usize) {
        let (i, n) = ((s % 16) as usize, s / 16);
        if !self.ready || i == 0 && n % 8 == 0 {
            if self.left < 2 { self.fresh(len); self.ready = true; } else { self.left -= 1; self.vary(); }
            self.block();
        }
        let b = self.bars[(n % 8) as usize]; let on = |x: u16| x >> i & 1 != 0;
        // played by a relaxed hand: late off-beats, snare a touch behind
        let late = if i % 2 == 1 { self.late(len) as f32 } else { 0.0 };
        // a kick right before another one is a run-up, so it is softer
        let up = b.kick & b.kick.rotate_right(1);
        let snare = if on(b.main) { MAIN } else if on(b.soft) { if b.part == Part::Plain { SOFT } else { grow(i) } } else if on(b.ghost) { GHOST } else { 0.0 };
        let ticks = if self.drum == 0.0 { self.alone((n % 8) as usize) } else { b.hat };
        let hat = if self.hat == 0.0 || !on(ticks) { 0.0 } else if on(ODD) { 0.42 } else if i % 4 == 0 { 0.8 } else if ticks & BEATS == 0 { 0.7 } else { 0.55 };
        for (sound, amp, drag) in [(0, if !on(b.kick) { 0.0 } else if i == 0 { 1.0 } else if on(up) { 0.7 } else { 0.85 }, 0.0), (1, snare, if on(b.main) { 0.012 } else { 0.008 }), (2, hat, 0.004)] {
            let (hand, wait) = (HAND + (1.0 - HAND) * self.rng.u(), late + (drag + 0.005 * self.rng.u()) * 48000.0);
            if amp > 0.0 && self.hits.len() < 24 { self.hits.push(Hit { sound, at: 0, amp: amp * hand, wait: wait as usize }); }
        }
    }
    pub(super) fn run(&mut self, out: &mut [[f32; 2]]) {
        for h in &mut self.hits {
            let s = &self.sound[self.kit % KITS.len() * 3 + h.sound];
            let skip = h.wait.min(out.len()); h.wait -= skip;
            let (l, r) = if h.sound == 2 { (0.75 * self.hat, self.hat) } else { (self.drum, self.drum) };
            for (o, v) in out[skip..].iter_mut().zip(s.get(h.at..).unwrap_or(&[])) { o[0] += v * h.amp * l; o[1] += v * h.amp * r; }
            h.at += out.len() - skip;
        }
        let (s, k) = (&self.sound, self.kit % KITS.len() * 3); self.hits.retain(|h| h.at < s[k + h.sound].len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const LENS: [usize; 3] = [9474, 12000, 6000 * 2];
    /// A bar from text, to try the rules: k X s g.
    fn bar(part: Part, t: &str) -> Bar { let mut b = Bar { part, kick: 0, main: 0, soft: 0, ghost: 0, hat: HATS[0] }; read(&mut b, t, 0); b }
    #[test]
    fn a_million_bars_are_all_good() {
        let (mut bars, mut parts, mut fell) = (0, [0; 4], 0);
        for seed in 0..500 {
            let mut b = Beat::new(seed); let len = LENS[seed as usize % 3];
            for n in 0..2048u64 {
                // the hits themselves are not needed here: only the choosing, once a bar
                b.step(n * 16, len); b.hits.clear();
                let x = b.bars[(n % 8) as usize]; assert!(good(&x) && (calm(&x) || x.part != Part::Plain), "seed {seed} bar {n}: {x:?}");
                assert!((0.12..=0.3).contains(&b.swing) && b.late(len) <= 2880);
                parts[x.part as usize] += 1; fell += (x == SAFE[0] && x.ghost == 0) as usize; bars += 1;
            }
        }
        println!("{bars} bars: {} plain, {} half-time, {} fills, {} breaks; {fell} look like the safe bar", parts[0], parts[1], parts[2], parts[3]);
        assert!(bars >= 1_000_000 && parts.iter().all(|p| *p > 1000));
    }
    #[test]
    fn what_is_played_is_what_was_checked() {
        for seed in 0..40 { let mut b = Beat::new(seed); b.hat = 0.5; for s in 0..16 * 256u64 {
            b.step(s, 9474); let x = b.bars[(s / 16 % 8) as usize]; let i = s % 16; let on = |v: u16| v >> i & 1 != 0; let has = |k: usize| b.hits.iter().filter(|h| h.sound == k).collect::<Vec<_>>();
            assert_eq!([has(0).len(), has(1).len(), has(2).len()], [on(x.kick), on(x.main | x.soft | x.ghost), on(x.hat)].map(|v| v as usize));
            if on(x.ghost) { assert!(has(1)[0].amp <= GHOST); } if on(x.main) { assert!(has(1)[0].amp >= MAIN * HAND); } b.hits.clear();
        } }
    }
    #[test]
    fn drums_and_hat_can_each_play_alone() {
        for seed in 0..200 {
            let [mut both, mut drums, mut hat] = [(1.0, 0.5), (1.0, 0.0), (0.0, 0.5)].map(|(d, h)| { let mut b = Beat::new(seed); (b.drum, b.hat) = (d, h); b }); let mut quiet = 0;
            for s in 0..16 * 128u64 {
                for b in [&mut both, &mut drums, &mut hat] { b.hits.clear(); b.step(s, 9474); }
                let of = |b: &Beat, hat: bool| b.hits.iter().filter(|h| (h.sound == 2) == hat).map(|h| (h.sound, h.wait, h.amp.to_bits())).collect::<Vec<_>>();
                // turning one off leaves the other as it was, to the sample
                assert_eq!(of(&both, false), of(&drums, false)); assert!(of(&drums, true).is_empty()); assert_eq!(both.bars, hat.bars);
                quiet = if of(&hat, true).is_empty() { quiet + 1 } else { 0 }; assert!(quiet < 4, "seed {seed} step {s}: the hat stops");
                if s % 16 == 0 { let n = (s / 16 % 8) as usize; let x = hat.alone(n); assert!(good(&Bar { hat: x, ..SAFE[0] }) && (x & BEATS == BEATS || x == hat.ticks[n])); }
            }
        }
    }
    #[test]
    fn bad_beats_are_blocked() {
        use Part::*;
        for (p, t, why) in [(Plain, "k...X.....k.X...", ""), (Plain, "k..kX..k..k.X...", ""), (Half, "k.....k.X.......", ""), (Fill, "k...X.....k.X.ss", ""), (Break, "....X.......X...", ""),
            (Plain, "....X.....k.X...", "no 1"), (Plain, "k.........k.X...", "no 2"), (Plain, "k...X...........", "no 4"), (Plain, "k...X.......X...", "one kick, a hole"), (Plain, "k.k.X.k.k.k.X.k.", "six kicks"),
            (Plain, "k...Xk....k.X...", "right after the snare"), (Plain, "kk..X.....k.X...", "right after the 1"), (Plain, "k...X.kkk...X...", "three in a row"), (Plain, "k...X.kk....X..k", "two pairs"),
            (Plain, "k..kX..k.k..X...", "three odd kicks"), (Plain, "k...X.kgks..X...", "crowded"), (Plain, "k...X......kX...", "a hole"), (Plain, "k...Xg....k.X...", "ghost in the tail"), (Plain, "k...X...g.k.X...", "ghost on a beat"),
            (Plain, "k.g.X.gg.gk.X..g", "too many ghosts"), (Plain, "k.....k.X.......", "half-time as plain"), (Fill, "k...X.....ksX...", "leads nowhere"), (Fill, "k...X.....k.X..g", "a fill without a snare"),
            (Break, "k...X...........", "just stops"), (Break, "k.............ss", "no beat left"), (Break, "....X.........ss", "neither 1 nor 4")] { assert_eq!(good(&bar(p, t)), why.is_empty(), "{t} {why}"); }
        // two drums on one step, and hats that rattle or lose the time
        let b = bar(Plain, "k...X.....k.X..."); for x in [Bar { kick: b.kick | 16, ..b }, Bar { ghost: 1 << 12, ..b }, Bar { hat: 0xffff, ..b }, Bar { hat: 0, ..b }, Bar { hat: ODD, ..b }] { assert!(!good(&x), "{x:?}"); }
    }
    #[test]
    fn parts_that_are_known_are_good() {
        assert!(SAFE.iter().chain([&SAFE_FILL]).all(good));
        let h = |hat| Bar { hat, ..SAFE[0] }; assert!(HATS.iter().all(|x| good(&h(*x))), "hat");
        for k in HALF { assert!(good(&Bar { part: Part::Half, kick: k, main: THREE, ..SAFE[0] }), "{k:016b}"); }
        for t in FILL4 { assert!(good(&bar(Part::Fill, t)), "{t}"); }
        for t in BREAKS { assert!(good(&bar(Part::Break, t)), "{t}"); }
        // every written piece can be heard somewhere
        for f in FRONT { assert!(BACK.iter().any(|b| good(&Bar { kick: f | b << 8, ..SAFE[0] })), "{f:b}"); }
        for b in BACK { assert!(FRONT.iter().any(|f| good(&Bar { kick: f | b << 8, ..SAFE[0] })), "{b:b}"); }
        for (l, from) in [(&FILL1[..], 12), (&FILL2[..], 8)] { for t in l { assert!(FRONT.iter().any(|f| { let mut x = Bar { part: Part::Fill, kick: *f | 1 << 10, ..SAFE[0] }; read(&mut x, t, from); good(&x) }), "{t}"); } }
        for g in GHOSTS { assert!(good(&Bar { ghost: g & !SAFE[1].kick, ..SAFE[1] }), "{g:b}"); }
    }
    #[test]
    fn any_good_bar_can_follow_any_other() {
        let mut all = vec![]; for f in FRONT { for b in BACK { let x = Bar { kick: f | b << 8, ..SAFE[0] }; if good(&x) { all.push(x); } } }
        for a in &all { for b in &all { let k = a.kick as u32 | (b.kick as u32) << 16; assert_eq!(k & k >> 1 & k >> 2, 0); assert!((0..29).all(|i| (k >> i & 15).count_ones() < 4)); } }
    }
    #[test]
    fn it_gives_up_and_plays_something_known() {
        let mut n = 0; let bad = Bar { kick: 0xffff, ..SAFE[0] };
        assert_eq!(pick(&mut Rng::new(1), SAFE[2], |_| { n += 1; bad }, |_| true), SAFE[2]); assert_eq!(n, TRIES);
        // good, but never wanted
        assert_eq!(pick(&mut Rng::new(1), SAFE[1], |_| SAFE[0], |_| false), SAFE[1]);
        // the gate at the end holds even if a bad bar got into the groove, and the memory is full of the safe ones
        let mut b = Beat::new(5); b.step(0, 9474); b.call = [bad; 3]; b.block(); assert!(b.bars.iter().all(good));
        for (i, l) in b.last.iter_mut().enumerate() { *l = name(&SAFE[i % 4]); } b.count = KEEP; b.fresh(9474); assert!(good(&b.call[0]) && name(&b.call[0]) != name(&SAFE[3]));
    }
    #[test]
    fn a_groove_stays_a_while_and_does_not_come_back_soon() {
        let mut long = [0; 4];
        for seed in 0..60 {
            let mut b = Beat::new(seed); let (mut seen, mut from) = (Vec::<u32>::new(), 0);
            for n in 0..800u64 {
                let (kick, count) = (b.call[0].kick, b.count); b.step(n * 128, LENS[seed as usize % 3]); b.hits.clear();
                if b.count != count {
                    let k = name(&b.call[0]); if n > 0 { long[(n - from) as usize] += 1; } from = n;
                    assert!(!seen.iter().rev().take(KEEP).any(|o| *o == k), "seed {seed} block {n}"); assert!(!seen.iter().rev().take(KICKS).any(|o| *o as u16 == k as u16)); seen.push(k);
                } else { assert_eq!(b.call[0].kick, kick); }
                let kick = b.call[0].kick; assert!(b.bars[0].kick == kick && (b.bars[4].kick == kick || FORMS[b.form][4] != 0));
                // an answer keeps half of the call, but for one kick that ran over
                for x in &b.bars[..7] { if x.part == Part::Plain { assert!(x.kick & 255 == kick & 255 || x.kick >> 8 == kick >> 8); } }
            }
        }
        println!("grooves of 8, 16, 24 bars: {:?}", &long[1..]); assert!(long[2] > long[1] + long[3] && long[1] > 0 && long[3] > 0);
    }
    /// How much changes from each 8 bars to the next: hits, bar by bar, for the drums and for the hat alone.
    #[test]
    fn every_8_bars_something_changes_but_never_all_of_it() {
        let drums = |b: &Bar| [b.kick, b.main, b.soft, b.ghost]; let far = |a: &Bar, b: &Bar| drums(a).iter().zip(drums(b)).map(|(x, y)| (x ^ y).count_ones()).sum::<u32>() as usize;
        let (mut sum, mut n, mut most) = ([[0; 2]; 2], [0; 2], 0);
        for seed in 0..500 {
            let mut b = Beat::new(seed); b.step(0, 9474);
            for k in 1..260u64 {
                let (old, call, fig, end, count, fills, ticks) = (b.bars, b.call, b.fig, b.end, b.count, b.fills, [0, 1, 2, 3, 4, 5, 6, 7].map(|i| b.alone(i))); b.step(k * 128, LENS[seed as usize % 3]); b.hits.clear();
                let new = (b.count != count) as usize; n[new] += 1;
                let d: usize = (0..7).map(|i| far(&old[i], &b.bars[i])).sum(); let h: usize = (0..8).map(|i| (ticks[i] ^ b.alone(i)).count_ones() as usize).sum(); sum[new][0] += d; sum[new][1] += h;
                // never the same 8 bars, also without the 8th, and also for the hat alone
                assert!(d > 0 && h > 0, "seed {seed} block {k}: {d} {h}");
                assert_ne!(b.end, end, "led on in the same way twice"); assert!(b.fills[0].is_empty() || b.fills == fills || !fills[..3].contains(&b.fills[0]), "the same fill again");
                // inside the 8 bars the pairs are no copies, for the drums and for the hat
                let p = |i: usize| [drums(&b.bars[i]), drums(&b.bars[i + 1])]; assert!((2..8).step_by(2).any(|i| p(i) != p(0)));
                let t = |i: usize| [b.alone(i), b.alone(i + 1)]; assert!((2..8).step_by(2).any(|i| t(i) != t(0)));
                if new == 0 {
                    // the call keeps its kicks and at most one kind of snare hit changes in it, the hat moves by one step
                    assert_eq!(call[0].kick, b.call[0].kick); assert_eq!((fig ^ b.fig).count_ones(), 1); most = most.max(far(&call[0], &b.call[0]));
                    assert!(call[0] == Bar { hat: call[0].hat, ..b.call[0] } || call[1].kick == b.call[1].kick);
                }
            }
        }
        for (i, w) in ["inside a groove", "to a new groove"].iter().enumerate() { println!("{w}: {} times, {:.1} drum hits in bars 1 to 7 and {:.1} hat hits in 8 bars differ", n[i], sum[i][0] as f32 / n[i] as f32, sum[i][1] as f32 / n[i] as f32); }
        println!("most hits changed in the call: {most}"); assert!(most < 6 && sum[0][0] * n[1] < sum[1][0] * n[0]);
    }
    #[test]
    fn the_kits_are_about_as_loud() {
        let l: Vec<f32> = (0..KITS.len()).map(|kit| { let mut b = Beat::new(7); b.kit = kit; let mut e = 0.0; let mut x = vec![[0.0; 2]; 9474]; for s in 0..16 * 64 { b.step(s, 9474); x.fill([0.0; 2]); b.run(&mut x); e += x.iter().map(|v| v[0] * v[0]).sum::<f32>() / (9474.0 * 1024.0); } 10.0 * e.log10() }).collect();
        println!("kits: {l:.1?} dB"); let (lo, hi) = (l.iter().cloned().fold(0.0, f32::min), l.iter().cloned().fold(-99.0, f32::max)); assert!(hi - lo < 1.5);
    }
    #[test]
    fn it_can_start_anywhere() { let mut b = Beat::new(3); b.step(77, 9474); assert!(b.count == 1 && b.bars.iter().all(good)); }
}
