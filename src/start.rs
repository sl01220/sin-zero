//! The start of SIN ZERO: a flat line, the sound, the name, the ring with the loading number, the player's look.
//! One file, no dependencies.
//!
//!     let mut start = Start::new();
//!     let mut load = Load { ready_at: None, progress: None, look: Look::Ring }; // the look the user chose last
//!     loop {
//!         let t = seconds since the start;
//!         // progress: 0.0 to 1.0 as soon as the app knows it. ready_at: t when all is loaded
//!         if a key was pressed && start.key(t, &load) || start.over(t, &load) { break; }
//!         if start.shows_player(t, &load) { draw the player WITHOUT its spectrum into px }
//!         let rows = start.draw(t, &load, &mut px); // send px; only these rows can differ from the last picture
//!         wait until start.pace(t, &load) seconds after this picture began, or until the app is ready
//!     }
//!     // from here on the app draws its look. For the first moments: height of the spectrum times start.rise(t, &load)
//!
//! Intro: fixed, up to the finished name. Move: the letters leave, the ring goes to its place. Hold: the ring and the
//! number, as long as the app loads. End: the number leaves and the ring turns into the chosen look, flat as in
//! silence. Ready before the intro ends: no hold and no number.
//!
//! Everything is three layers of light, red, green and blue. They run the same way a moment apart, so what moves
//! has colours and what rests is white. No pixel is grey.
use std::f32::consts::{PI, TAU};
use std::ops::Range;

pub const W: usize = 320;
pub const H: usize = 170;
pub type Rgb = [u8; 3];
pub type P = (f32, f32);

/// What the ring turns into.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Look { Ring, Disc, Lines }
/// What the app tells before each picture.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Load { pub ready_at: Option<f32>, pub progress: Option<f32>, pub look: Look }

/// Seconds between the layers: most of a picture.
pub const LAG: f32 = 0.024;
/// The blow, the end of the intro, and how long the ring takes to the middle.
pub const HIT: f32 = 0.78;
pub const INTRO: f32 = 1.16;
const MOVE: f32 = 0.40;
/// When the number comes, the ring is almost there.
const COUNT: f32 = INTRO + 0.27;
/// At the end: the number leaves first, then the ring changes.
const LEAD: f32 = 0.12;
const CHANGE: f32 = 0.24;
/// From this part of the change on the disc is thin spikes.
const CUT: f32 = 0.72;
/// Seconds in which the spectrum grows from flat to its real height.
const RISE: f32 = 0.15;

/// The player's looks in silence, from looks.rs. The ring: its middle, and from 44 to 50 pixels.
pub const HOME: P = (160.0, 78.0);
/// The disc: its middle, size, sine and cosine of its tilt, how many spikes, where they stand and how long they are,
/// and how far its layers are apart.
const DISC: P = (160.5, 80.5);
const DISC_SIZE: f32 = 370.0;
const TILT_DISC: P = (0.40776, 0.91309);
const SPIKES: usize = 96;
const SPIKE: P = (0.56, 0.06);
const SPIKE_APART: f32 = 0.022;
/// The lines: the row they rest on and half their thickness.
const LINE: P = (85.0, 0.75);

/// Where the name stands (logo/name.svg at 300 pixels): the I, the O, and their size.
const I: P = (64.9, 85.4);
const O: P = (277.7, 85.8);
const F: f32 = 0.3856;
/// The O against the player's ring.
const SMALL: f32 = 64.0 / 65.0 * F;
/// The rows of the hold.
const CALM_ROWS: Range<usize> = 17..139;
/// The three waves of the I: width, turns, start.
const WAVES: [(f32, f32, f32); 3] = [(19.0, 1.25, 0.0), (-15.0, 1.75, 0.4), (10.0, 1.0, 1.4)];
/// The ring of the logo: twelve points down both sides, for each layer.
const RING: [[f32; 12]; 3] = [[1.0, 0.97, 0.86, 0.66, 0.47, 0.40, 0.44, 0.40, 0.28, 0.17, 0.10, 0.08], [0.94, 0.93, 0.84, 0.68, 0.52, 0.44, 0.42, 0.36, 0.27, 0.18, 0.12, 0.09], [0.84, 0.86, 0.82, 0.71, 0.58, 0.49, 0.41, 0.33, 0.25, 0.19, 0.14, 0.11]];
const TILT: f32 = 38.0 / 360.0;
/// Directions around the ring.
const ROUND: usize = 160;
/// S N Z E R as outlines, 16 units to a pixel, from bake.py.
const LETTERS: [&[&[(i16, i16)]]; 5] = [
    &[&[(626, 1683), (584, 1687), (543, 1687), (487, 1683), (451, 1677), (416, 1669), (367, 1653), (325, 1634), (302, 1620), (359, 1491), (392, 1510), (416, 1521), (442, 1530), (469, 1539), (496, 1545), (536, 1550), (580, 1551), (609, 1548), (621, 1545), (636, 1540), (647, 1533), (655, 1525), (661, 1512), (663, 1496), (658, 1483), (648, 1471), (628, 1459), (594, 1448), (507, 1428), (460, 1415), (423, 1402), (390, 1385), (367, 1369), (348, 1350), (332, 1327), (323, 1310), (318, 1291), (314, 1269), (313, 1245), (315, 1219), (320, 1193), (325, 1181), (336, 1157), (343, 1145), (360, 1124), (370, 1114), (381, 1105), (406, 1088), (434, 1073), (450, 1067), (484, 1057), (522, 1050), (564, 1046), (616, 1047), (661, 1051), (705, 1059), (747, 1072), (773, 1082), (809, 1100), (756, 1229), (723, 1213), (679, 1197), (637, 1186), (595, 1182), (576, 1182), (552, 1184), (539, 1186), (521, 1191), (512, 1196), (501, 1203), (493, 1212), (488, 1222), (485, 1233), (486, 1242), (490, 1255), (500, 1266), (515, 1275), (547, 1287), (651, 1310), (698, 1324), (734, 1338), (766, 1355), (788, 1372), (806, 1392), (821, 1416), (828, 1434), (833, 1454), (835, 1476), (835, 1501), (831, 1527), (824, 1552), (818, 1564), (805, 1587), (797, 1598), (788, 1609), (767, 1628), (755, 1637), (729, 1653), (698, 1666), (682, 1672), (664, 1677)]],
    &[&[(1729, 1675), (1457, 1346), (1457, 1675), (1286, 1675), (1286, 1058), (1429, 1058), (1701, 1387), (1701, 1058), (1872, 1058), (1872, 1675)]],
    &[&[(2428, 1537), (2752, 1537), (2752, 1675), (2200, 1675), (2200, 1566), (2511, 1197), (2208, 1197), (2208, 1058), (2739, 1058), (2739, 1168)]],
    &[&[(3276, 1427), (3001, 1427), (3001, 1540), (3324, 1540), (3324, 1675), (2829, 1675), (2829, 1058), (3312, 1058), (3312, 1193), (3001, 1193), (3001, 1297), (3276, 1297)]],
    &[&[(3856, 1481), (3990, 1675), (3803, 1675), (3691, 1511), (3596, 1511), (3596, 1675), (3421, 1675), (3421, 1058), (3697, 1058), (3730, 1059), (3760, 1062), (3789, 1067), (3816, 1073), (3841, 1082), (3865, 1093), (3886, 1105), (3905, 1119), (3922, 1135), (3937, 1153), (3949, 1171), (3959, 1192), (3967, 1213), (3973, 1236), (3976, 1260), (3977, 1303), (3973, 1336), (3964, 1366), (3959, 1380), (3952, 1394), (3935, 1419), (3915, 1441), (3904, 1451), (3878, 1469)], &[(3730, 1199), (3718, 1197), (3693, 1196), (3596, 1196), (3596, 1377), (3693, 1377), (3718, 1375), (3730, 1373), (3740, 1371), (3759, 1363), (3774, 1352), (3786, 1339), (3795, 1324), (3798, 1315), (3801, 1297), (3801, 1276), (3798, 1257), (3795, 1248), (3791, 1240), (3781, 1226), (3767, 1214), (3750, 1205)]],
];
/// 0 to 9: width and 25 rows, the lowest bit is the left pixel. Jersey 25 (OFL) at its own size, as in the player.
const DIGITS: [(i32, [u32; 25]); 10] = [
(15, [0x7f0, 0x1ffc, 0x3ffe, 0x3ffe, 0x7fff, 0x7e3f, 0x7c1f, 0x7c1f, 0x7c1f, 0x7c1f, 0x7c1f, 0x7c1f, 0x7c1f, 0x7c1f, 0x7c1f, 0x7c1f, 0x7c1f, 0x7c1f, 0x7c1f, 0x7e3f, 0x7fff, 0x3ffe, 0x3ffe, 0x1ffc, 0x7f0]),
    (9, [0x1ff, 0x1ff, 0x1ff, 0x1ff, 0x1ff, 0x1f0, 0x1f0, 0x1f0, 0x1f0, 0x1f0, 0x1f0, 0x1f0, 0x1f0, 0x1f0, 0x1f0, 0x1f0, 0x1f0, 0x1f0, 0x1f0, 0x1f0, 0x1f0, 0x1f0, 0x1f0, 0x1f0, 0x1f0]),
    (16, [0xff0, 0x3ffc, 0x7ffe, 0x7ffe, 0xffff, 0xfc3f, 0xf81f, 0xf800, 0xfc00, 0x7e00, 0x3f00, 0x1f80, 0xfc0, 0x7e0, 0x3f0, 0x1f8, 0xfc, 0x7e, 0x3f, 0x1f, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff]),
    (16, [0xff0, 0x3ffc, 0x7ffe, 0x7ffe, 0xffff, 0xfc3f, 0xf81f, 0xf800, 0xf800, 0xfc00, 0x7fe0, 0x3fe0, 0x3fe0, 0x7fe0, 0xfc00, 0xf800, 0xf800, 0xf800, 0xf81f, 0xfc3f, 0xffff, 0x7ffe, 0x7ffe, 0x3ffc, 0xff0]),
    (15, [0x7c00, 0x7e00, 0x7f00, 0x7f80, 0x7fc0, 0x7fe0, 0x7ff0, 0x7df8, 0x7cfc, 0x7c7e, 0x7c3f, 0x7c1f, 0x7c1f, 0x7c1f, 0x7c1f, 0x7fff, 0x7fff, 0x7fff, 0x7fff, 0x7fff, 0x7c00, 0x7c00, 0x7c00, 0x7c00, 0x7c00]),
    (16, [0xffff, 0xffff, 0xffff, 0xffff, 0xffff, 0x1f, 0x1f, 0x1f, 0x1f, 0xfff, 0x3fff, 0x7fff, 0x7fff, 0xffff, 0xfc00, 0xf800, 0xf800, 0xf800, 0xf81f, 0xfc3f, 0xffff, 0x7ffe, 0x7ffe, 0x3ffc, 0xff0]),
    (16, [0xff0, 0x3ffc, 0x7ffe, 0x7ffe, 0xffff, 0xfc3f, 0xf81f, 0x1f, 0x1f, 0xfff, 0x3fff, 0x7fff, 0x7fff, 0xffff, 0xfc3f, 0xf81f, 0xf81f, 0xf81f, 0xf81f, 0xfc3f, 0xffff, 0x7ffe, 0x7ffe, 0x3ffc, 0xff0]),
    (15, [0x7fff, 0x7fff, 0x7fff, 0x7fff, 0x7fff, 0x7e00, 0x7e00, 0x7e00, 0x7e00, 0x3f00, 0x3f00, 0x1f80, 0x1f80, 0xfc0, 0xfc0, 0x7e0, 0x7e0, 0x3e0, 0x3e0, 0x3e0, 0x3e0, 0x3e0, 0x3e0, 0x3e0, 0x3e0]),
    (16, [0xff0, 0x3ffc, 0x7ffe, 0x7ffe, 0xffff, 0xfc3f, 0xf81f, 0xf81f, 0xf81f, 0xfc3f, 0x7ffe, 0x3ffc, 0x3ffc, 0x7ffe, 0xfc3f, 0xf81f, 0xf81f, 0xf81f, 0xf81f, 0xfc3f, 0xffff, 0x7ffe, 0x7ffe, 0x3ffc, 0xff0]),
    (16, [0xff0, 0x3ffc, 0x7ffe, 0x7ffe, 0xffff, 0xfc3f, 0xf81f, 0xf81f, 0xf81f, 0xf81f, 0xfc3f, 0xffff, 0xfffe, 0xfffe, 0xfffc, 0xfff0, 0xf800, 0xf800, 0xf81f, 0xfc3f, 0xffff, 0x7ffe, 0x7ffe, 0x3ffc, 0xff0]),
];
/// From one digit to the next, the same for all, so nothing wobbles.
const STEP: i32 = 20;

pub fn span(t: f32, a: f32, b: f32) -> f32 { ((t - a) / (b - a)).clamp(0.0, 1.0) }
pub fn mix(a: f32, b: f32, k: f32) -> f32 { if k == 1.0 { b } else { a + (b - a) * k } }
pub fn mix2(a: P, b: P, k: f32) -> P { (mix(a.0, b.0, k), mix(a.1, b.1, k)) }
/// Quick, then settling.
pub fn out(u: f32) -> f32 { let k = 1.0 - u; 1.0 - k * k * k }
pub fn soft(u: f32) -> f32 { u * u * (3.0 - 2.0 * u) }
/// Quick, a little too far, then back.
pub fn back(u: f32, s: f32) -> f32 { let k = u - 1.0; 1.0 + (s + 1.0) * k * k * k + s * k * k }
/// What a blow leaves behind, q seconds after it.
pub fn kick(q: f32, fade: f32) -> f32 { if q < 0.0 { 0.0 } else { (-fade * q).exp() } }
/// How far the ring has turned: it starts softly when the name stands and goes on calmly.
fn roll(t: f32) -> f32 { let q = (t - INTRO + 0.2).max(0.0); 0.09 * q * q / (q + 0.4) }
/// How much of its wobble the ring keeps while the app loads. It breathes.
fn calm(t: f32) -> f32 { 0.34 + 0.07 * ((t - INTRO - MOVE).max(0.0) * 1.7).sin() }

/// One layer of the ring: size (1 is the player's), how much of its wobble, how thick, how far turned.
pub struct Hoop { pub at: P, pub size: f32, pub wild: f32, pub wall: f32, pub turn: f32 }
/// One layer of the waves: middle, direction, half length, swing, half thickness, where the waves are.
pub struct Wave { pub at: P, pub angle: f32, pub half: f32, pub swing: f32, pub thick: f32, pub run: f32 }
/// Where in the start it is; the seconds count from the beginning of that part.
#[derive(Clone, Copy, PartialEq)]
enum Part { Intro, Move(f32), Hold, End(f32) }
/// The number: what is told and shown, its digits, and when each last changed.
struct Count { told: f32, shown: f32, since: Option<f32>, digits: [Option<u8>; 3], changed: [f32; 3], at: f32 }

pub struct Start { jump: f32, left: Option<f32>, count: Count, calm: bool, /** The picture under the pen, for intro.rs. */ pub px: Vec<Rgb>, cover: Vec<f32>, reach: (usize, usize, usize, usize), ways: Vec<P>, edge: Vec<P> }
impl Default for Start { fn default() -> Start { Start::new() } }
impl Start {
    pub fn new() -> Start {
        Start {
            jump: 0.0, left: None, count: Count { told: 0.0, shown: 0.0, since: None, digits: [None; 3], changed: [-1.0; 3], at: 0.0 }, calm: false,
            px: vec![[0; 3]; W * H], cover: vec![0.0; (W + 2) * H], reach: (H, 0, W, 0),
            ways: (0..=ROUND).map(|i| (i as f32 / ROUND as f32 * TAU).sin_cos()).collect(), edge: vec![(0.0, 0.0); ROUND + 1],
        }
    }
    /// A key was pressed: true = go to the player now. Else the app still loads, and the ring with the number comes at once.
    pub fn key(&mut self, t: f32, load: &Load) -> bool {
        if load.ready_at.is_some_and(|r| r <= t) { self.left = Some(t); return true; }
        self.jump = self.jump.max(INTRO + MOVE + 0.001 - t); false
    }
    fn quick(&self, load: &Load) -> bool { load.ready_at.is_some_and(|r| r + self.jump <= INTRO) }
    fn part(&self, t: f32, load: &Load) -> Part {
        let t = t + self.jump;
        if t < INTRO { return Part::Intro; }
        if t < INTRO + MOVE { return Part::Move(t - INTRO); }
        match load.ready_at.map(|r| (r + self.jump).max(INTRO + MOVE)) { Some(r) if t >= r => Part::End(t - r), _ => Part::Hold }
    }
    /// Seconds from the end's beginning until the ring has become the look.
    fn change(&self, load: &Load) -> f32 {
        let lead = if self.quick(load) { 0.0 } else { LEAD };
        match load.look { Look::Ring if lead == 0.0 => 0.0, Look::Ring => 0.30, _ => lead + CHANGE + 2.0 * LAG }
    }
    /// The player shows behind the start: draw it without its spectrum before draw().
    pub fn shows_player(&self, t: f32, load: &Load) -> bool { match self.part(t, load) { Part::End(_) => true, Part::Move(_) => self.quick(load), _ => false } }
    /// The look stands, flat as in silence: the app draws it from now on.
    pub fn over(&self, t: f32, load: &Load) -> bool { self.left.is_some() || matches!(self.part(t, load), Part::End(l) if l >= self.change(load)) }
    /// Height of the spectrum after the start, 0 to 1.
    pub fn rise(&self, t: f32, load: &Load) -> f32 {
        if let Some(l) = self.left { return soft(span(t - l, 0.0, RISE)); }
        match self.part(t, load) { Part::End(l) => soft(span(l - self.change(load), 0.0, RISE)), _ => 0.0 }
    }
    /// The number is on the screen.
    pub fn shows_number(&self, t: f32, load: &Load) -> bool { self.count.since.is_some() && !matches!(self.part(t, load), Part::End(l) if l > 0.12) }
    /// Seconds from this picture to the next. While the app loads there are fewer, and fewer still if it takes long.
    pub fn pace(&self, t: f32, load: &Load) -> f32 { match self.part(t, load) { Part::Hold if t + self.jump > INTRO + MOVE + 1.0 => 0.1, Part::Hold => 1.0 / 15.0, _ => 1.0 / 30.0 } }
    /// Draws one picture and gives back the rows that can have changed. Where the player shows it draws over what is
    /// in px, else it fills px.
    pub fn draw(&mut self, t: f32, load: &Load, px: &mut [Rgb]) -> Range<usize> {
        assert!(px.len() == W * H);
        let t = if t.is_finite() { t.max(0.0) } else { 0.0 };
        let (part, quick) = (self.part(t, load), self.quick(load)); let t = t + self.jump;
        self.px.fill([0; 3]); self.tell(t, load);
        let still = part == Part::Hold && self.calm; self.calm = part == Part::Hold;
        match part {
            Part::Intro => { self.hit(t, 0.0, 0.0); self.finish(px, false, |_, _| false); }
            Part::Move(l) => {
                let wipe = self.hit(t, l, if quick { 0.0 } else { 1.0 }); self.number(t, 0.0);
                self.finish(px, false, |x, _| quick && x > wipe);
            }
            Part::Hold => { for k in 0..3 { self.ring(k, t - LAG * k as f32, 1.0); } self.number(t, 0.0); self.finish(px, false, |_, _| false); }
            Part::End(l) => {
                let (lead, all) = if quick { (0.0, 1e4) } else { (LEAD, if l < 0.165 { 0.0 } else { 38.0 + 322.0 * span(l, 0.165, 0.30) }) };
                for k in 0..3 { let l = l - LAG * k as f32; self.become_look(k, t - LAG * k as f32, l, span(l, lead, lead + CHANGE), if quick { 0.0 } else { 1.0 - soft(span(l, 0.0, LEAD)) }, load.look); }
                self.number(t, l);
                self.finish(px, load.look == Look::Disc && l > lead + CHANGE * CUT, |x, y| (x - HOME.0).powi(2) + (y - HOME.1).powi(2) < all * all);
            }
        }
        if still { CALM_ROWS } else { 0..H }
    }

    /// The intro, and for l > 0 the move to the middle; the ring keeps some of its wobble there. Gives back how far
    /// from the left the name still is.
    fn hit(&mut self, t: f32, l: f32, keep: f32) -> f32 {
        const GO: f32 = 0.33; let mut wipe = -100.0f32;
        for k in 0..3 {
            let t = t - LAG * k as f32; let l = l - LAG * k as f32;
            if t <= 0.0 { continue; }
            let q = t - HIT; let slam = span(t, HIT - 0.13, HIT).powf(2.4);
            // the way to the middle: one move towards the ring; the letters are thrown out of the picture
            let e = back(span(l, 0.0, GO).powf(1.4), 1.2); let zoom = mix(1.0, 1.0 / F, e); let c = mix2(O, HOME, e);
            let away = 230.0 * span(l, 0.0, GO).powi(2);
            let to = |x: f32, y: f32| (c.0 + (x - O.0) * zoom - away, c.1 + (y - O.1) * zoom);
            // the I and the O go to their places first, the letters land last
            let go = span(t, HIT - 0.20, HIT - 0.05).powi(2);
            // the line, the wave, the big I, the small I
            let s = soft(span(t, 0.27, 0.46)); let a = back(span(t, 0.27, 0.51), 1.5);
            let at = mix2(mix2((160.0, 85.0), (92.0, 85.0), s), I, go); let at = to(at.0, at.1);
            let blow = kick(q, 8.0) * (q * 34.0).cos(); let grow = back(span(t, 0.07, 0.22), 1.3);
            self.wave(k, &Wave {
                at, angle: a * PI / 2.0, half: mix(mix(160.0 * out(span(t, 0.0, 0.11)), 62.0, s), 50.0 * F, go) * zoom,
                swing: mix(mix(2.15 * grow, 1.24, s), F * (1.0 + 1.1 * blow), go) * zoom, thick: mix(mix(1.4 + 1.6 * span(t, 0.05, 0.16), 4.2, s), 3.4 * F, go) * zoom,
                run: -8.0 * (1.0 - out(span(t, 0.05, 0.75))) + 0.9 * (1.0 - ((t - INTRO + 0.2).max(0.0) * 2.2).cos()),
            });
            let p = span(t, 0.39, 0.57);
            if p > 0.0 {
                let still = span(l, 0.0, GO); let at = if l > 0.0 { c } else { mix2((224.0, 85.0), O, go) };
                self.hoop(&Hoop { at, size: mix(back(p, 2.2) * mix(1.02, SMALL, go) * (1.0 + 0.2 * kick(q, 9.0)), 1.0, e), wild: mix(1.0 + 0.8 * kick(q, 7.0), keep * calm(t), still), wall: mix(15.0, 6.0, still), turn: TILT + 0.35 * (1.0 - out(p)) + roll(t) }, k);
            }
            if slam > 0.06 && away < 229.0 {
                let far = 1.0 + 0.8 * (1.0 - slam) - 0.035 * kick(q, 11.0) * (q.max(0.0) * 36.0).sin();
                self.letters(|x, y| to(160.0 + (x - 160.0) * far, 85.4 + (y - 85.4) * far));
            }
            wipe = wipe.max(to(252.0, 0.0).0); self.pour(k);
        }
        wipe
    }
    /// The ring at its place. wild: how much of the calm wobble is left; 0 is the player's ring in silence.
    fn ring(&mut self, k: usize, t: f32, wild: f32) { self.hoop(&Hoop { at: HOME, size: 1.0, wild: wild * calm(t), wall: 6.0, turn: TILT + roll(t) }, k); self.pour(k); }
    /// The ring turns into the look. u: from 0 to 1.
    fn become_look(&mut self, k: usize, t: f32, l: f32, u: f32, wild: f32, look: Look) {
        if look == Look::Ring || l <= 0.0 || u == 0.0 { return self.ring(k, t, wild); }
        if look == Look::Lines {
            // it opens at the top and rolls out: the ring is almost as long as the screen is wide
            let b = 1.0 - back(u.powf(1.3), 0.9); let bend = TAU * b;
            let half = mix(47.0 * PI, 162.0, 1.0 - b); let at = mix2((HOME.0, HOME.1 + 47.0), (160.0, LINE.0), 1.0 - b);
            let mut p = [(0.0, 0.0); 64];
            for (i, p) in p.iter_mut().enumerate() {
                let v = i as f32 / 63.0 * 2.0 - 1.0;
                *p = if bend.abs() < 1e-3 { (at.0 + v * half, at.1) } else { let r = 2.0 * half / bend; let (s, c) = (v * bend / 2.0).sin_cos(); (at.0 + s * r, at.1 + c * r - r) };
            }
            self.stroke(&p, mix(3.0, LINE.1, 1.0 - b)); return self.pour(k);
        }
        // seen from above it is a ring; it tilts back, and on the way it is cut into the spikes
        let e = back(soft(u), 1.3); let end = u == 1.0; let from = PI / 2.0; let to = TILT_DISC.0.atan2(TILT_DISC.1);
        let (s, c) = if end { TILT_DISC } else { mix(from, to, e).sin_cos() }; let mid = mix2(HOME, DISC, e);
        let far = SPIKE.0 + (k as f32 - 1.0) * SPIKE_APART; let px = 3.0 / DISC_SIZE;
        let (n, o) = (mix(44.0 * px, far - SPIKE.1, e), mix(50.0 * px, far + SPIKE.1, e));
        let at = |r: f32, (x, z): P| { let k = DISC_SIZE / (3.0 - r * z * c); (mid.0 + r * x * k, mid.1 + r * z * s * k) };
        let wide = PI / SPIKES as f32 * mix(1.0, 0.45, span(u, 0.3, CUT));
        for i in 0..SPIKES {
            let a = (i as f32 + 0.5) / SPIKES as f32 * TAU; let way = |a: f32| { let (x, z) = a.sin_cos(); (x, -z) };
            if u >= CUT { let d = way(a); let (l, m, r) = (at(n, d), at(far, d), at(o, d)); self.thin(k, l, m); self.thin(k, m, r); continue; }
            let (d, g) = (way(a - wide), way(a + wide)); let q = [at(o, d), at(o, g), at(n, g), at(n, d)];
            for i in 0..4 { self.side(q[i], q[(i + 1) % 4]); }
        }
        self.pour(k);
    }

    /// Takes in what the app tells. The number glides there, never goes back, and is 100 only when all is ready.
    fn tell(&mut self, t: f32, load: &Load) {
        let c = &mut self.count; let dt = (t - c.at).clamp(0.0, 0.2); c.at = t;
        if let Some(p) = load.progress { if p.is_finite() { c.told = c.told.max(p.min(1.0)); } }
        if c.since.is_none() { c.shown = c.told; if t < COUNT || load.progress.is_none() || load.ready_at.is_some() { return; } c.since = Some(t); }
        c.shown += (c.told - c.shown) * (dt * 14.0).min(1.0); if c.told - c.shown < 0.004 { c.shown = c.told; }
        let n = if load.ready_at.is_some() { 100 } else { ((c.shown * 100.0 + 0.01) as u8).min(99) };
        let d = [(n > 99).then_some(1), (n > 9).then_some(n / 10 % 10), Some(n % 10)];
        for i in 0..3 { if d[i] != c.digits[i] { c.digits[i] = d[i]; c.changed[i] = t; } }
    }
    /// The number in the ring. A digit that has just changed is parted. l: seconds since the end began.
    fn number(&mut self, t: f32, l: f32) {
        let Some(since) = self.count.since else { return };
        for k in 0..3 {
            let lag = LAG * k as f32;
            // it opens from a flat line and closes to one
            let tall = out(span(t - since + 0.034 - lag, 0.0, 0.10)) * (1.0 - span(l - lag, 0.05, 0.12).powi(2)); if tall < 0.04 { continue; }
            // tens and ones have their cells around the middle; the 1 of 100 comes in front, and nothing moves
            let mut x0 = HOME.0 as i32 - 2 * STEP;
            for i in 0..3 {
                let Some(d) = self.count.digits[i] else { x0 += STEP; continue }; let (w, rows) = &DIGITS[d as usize];
                let apart = 2.4 * (1.0 - span(t - self.count.changed[i], 0.0, 0.13)); let x = x0 + (STEP - w) / 2 - ((k as f32 - 1.0) * apart).round() as i32; x0 += STEP;
                for y in -12..=12i32 {
                    let r = (y as f32 / tall).round() as i32 + 12; let Some(bits) = rows.get(r as usize) else { continue };
                    let o = (HOME.1 as i32 + y) as usize * W; for j in 0..*w { if bits >> j & 1 == 1 { self.px[o + (x + j) as usize][k] = 255; } }
                }
            }
        }
    }

    /// Three waves; they close to one straight line at both ends.
    pub fn wave(&mut self, k: usize, w: &Wave) {
        const N: usize = 56;
        if w.half < 0.5 { return; }
        let n = ((w.half * 0.6) as usize).clamp(20, N); let last = (n - 1) as f32; // points, no more than it needs
        let (sa, ca) = w.angle.sin_cos();
        // the swing dies away towards both ends
        let env: [f32; N] = std::array::from_fn(|i| { let v = (i as f32 / last).min(1.0) * 2.0 - 1.0; (PI / 2.0 * (v.abs() * 1.12).min(1.0)).cos().max(0.0).powf(1.1) });
        for (wide, turns, start) in WAVES {
            let mut p = [(0.0, 0.0); N];
            for (i, p) in p[..n].iter_mut().enumerate() {
                let v = i as f32 / last * 2.0 - 1.0; let x = v * w.half;
                let y = wide * w.swing * env[i] * (PI * turns * v + start + w.run + (k as f32 - 1.0) * 0.28).sin();
                *p = (w.at.0 + x * ca - y * sa, w.at.1 + x * sa + y * ca);
            }
            self.stroke(&p[..n], w.thick);
        }
    }
    /// A line of even thickness, as an outline: along one side and back along the other.
    pub fn stroke(&mut self, p: &[P], half: f32) {
        let n = p.len(); let mut was = None;
        let sides = |i: usize| { let (a, b) = (p[i.max(1) - 1], p[(i + 1).min(n - 1)]); let (x, y) = (b.0 - a.0, b.1 - a.1); let l = half / (x * x + y * y).sqrt().max(1e-3); let (x, y) = (-y * l, x * l); ((p[i].0 + x, p[i].1 + y), (p[i].0 - x, p[i].1 - y)) };
        for i in 0..n { let (a, b) = sides(i); if let Some((c, d)) = was { self.side(a, c); self.side(d, b); } else { self.side(a, b); } was = Some((a, b)); }
        if let Some((a, b)) = was { self.side(b, a); }
    }
    /// The ring of layer k: its outer edge one way, the inner one the other.
    pub fn hoop(&mut self, h: &Hoop, k: usize) {
        if h.size < 0.02 { return; }
        let p = &RING[k]; let mean = p.iter().sum::<f32>() / 12.0;
        let bump = |a: f32| { let a = a - a.floor(); let v = a.min(1.0 - a) * 22.0; let i = (v as usize).min(10); p[i] + (p[i + 1] - p[i]) * soft(v - i as f32) };
        for (i, e) in self.edge.iter_mut().enumerate() {
            if h.wild == 0.0 { *e = (50.0 - h.wall, 50.0); continue; }
            let a = i as f32 / ROUND as f32 + h.turn + (k as f32 - 1.0) * 14.0 / 360.0;
            *e = (50.0 - h.wall - 5.0 * h.wild * (bump(a + 0.5) - mean), (50.0 + h.wild * (2.0 * mean + 36.0 * (bump(a) - mean))).max(56.0 - h.wall));
        }
        if h.wild > 0.0 { self.round_off(); self.round_off(); }
        let at = |i: usize, r: f32| { let (s, c) = self.ways[i]; (h.at.0 + s * r * h.size, h.at.1 - c * r * h.size) };
        let e: Vec<(P, P)> = self.edge.iter().enumerate().map(|(i, e)| (at(i, e.0), at(i, e.1))).collect();
        for w in e.windows(2) { self.side(w[0].1, w[1].1); self.side(w[1].0, w[0].0); }
    }
    /// Takes the corners out of the ring's edges: each direction becomes the mean of the 11 degrees around it.
    fn round_off(&mut self) {
        const R: usize = 2; let e = &mut self.edge; let old: [P; ROUND + 2 * R] = std::array::from_fn(|i| e[(i + ROUND - R) % ROUND]);
        for i in 0..ROUND { let s = old[i..=i + 2 * R].iter().fold((0.0, 0.0), |s, p| (s.0 + p.0, s.1 + p.1)); e[i] = (s.0 / (2 * R + 1) as f32, s.1 / (2 * R + 1) as f32); }
        e[ROUND] = e[0];
    }
    /// The five letters, each point moved by the function.
    fn letters(&mut self, to: impl Fn(f32, f32) -> P) {
        for c in LETTERS.iter().flat_map(|l| l.iter()) {
            let at = |p: (i16, i16)| to(p.0 as f32 / 16.0, p.1 as f32 / 16.0); let mut a = at(c[c.len() - 1]);
            for b in c.iter() { let b = at(*b); self.side(a, b); a = b; }
        }
    }
    /// Adds one side of an outline: how much of each pixel lies right of it.
    pub fn side(&mut self, a: P, b: P) {
        let (dir, a, b) = if a.1 < b.1 { (1.0, a, b) } else { (-1.0, b, a) };
        let (y0, y1) = (a.1.max(0.0), b.1.min(H as f32)); if y1 <= y0 { return; }
        let slope = (b.0 - a.0) / (b.1 - a.1); let (r0, r1) = (y0 as usize, (y1.ceil() as usize).min(H));
        for y in r0..r1 {
            let (t, e) = (y0.max(y as f32), y1.min(y as f32 + 1.0)); let d = (e - t) * dir;
            let edge = |v: f32| (a.0 + (v - a.1) * slope).clamp(0.0, W as f32);
            let (p, q) = (edge(t), edge(e)); let (l, r) = (p.min(q), p.max(q)); let row = &mut self.cover[y * (W + 2)..(y + 1) * (W + 2)];
            let (i, j) = (l as usize, r as usize);
            if i == j { let m = (l + r) / 2.0 - i as f32; row[i] += d * (1.0 - m); row[i + 1] += d * m; }
            else {
                // spread over the pixels it crosses
                let per = d / (r - l); let mut before = 0.0;
                for x in i..=j { let (u, v) = (l.max(x as f32), r.min(x as f32 + 1.0)); let part = (v - u) * per; let m = (u + v) / 2.0 - x as f32; let now = before + part * (1.0 - m); row[x] += now; before = part * m; }
                row[j + 1] += before;
            }
        }
        let r = &mut self.reach; let (l, q) = (a.0.min(b.0).clamp(0.0, W as f32) as usize, a.0.max(b.0).clamp(0.0, W as f32) as usize);
        *r = (r.0.min(r0), r.1.max(r1), r.2.min(l), r.3.max(q));
    }
    /// Turns the outlines collected so far into layer k.
    pub fn pour(&mut self, k: usize) {
        let (top, end, l, r) = std::mem::replace(&mut self.reach, (H, 0, W, 0)); let r = (r + 2).min(W + 2); if top >= end { return; }
        for y in top..end {
            let mut sum = 0.0f32; let row = &mut self.cover[y * (W + 2) + l..y * (W + 2) + r];
            for (c, o) in row.iter_mut().zip(&mut self.px[y * W + l..(y + 1) * W]) { if *c == 0.0 && sum.abs() < 1e-3 { continue; } sum += *c; o[k] = o[k].max((sum.abs().min(1.0) * 255.5) as u8); }
            row.fill(0.0);
        }
    }
    /// The same, but it takes away what layer k has there.
    pub fn wipe(&mut self, k: usize) {
        let (top, end, l, r) = std::mem::replace(&mut self.reach, (H, 0, W, 0)); let r = (r + 2).min(W + 2); if top >= end { return; }
        for y in top..end {
            let mut sum = 0.0f32; let row = &mut self.cover[y * (W + 2) + l..y * (W + 2) + r];
            for (c, o) in row.iter_mut().zip(&mut self.px[y * W + l..(y + 1) * W]) { if *c == 0.0 && sum.abs() < 1e-3 { continue; } sum += *c; o[k] = o[k].min(((1.0 - sum.abs().min(1.0)) * 255.5) as u8); }
            row.fill(0.0);
        }
    }
    /// A thin line exactly as looks.rs draws it, for the last pictures of the disc.
    fn thin(&mut self, k: usize, a: P, b: P) {
        let (a, b) = ((a.0 - 0.5, a.1 - 0.5), (b.0 - 0.5, b.1 - 0.5)); let steep = (b.1 - a.1).abs() > (b.0 - a.0).abs();
        let (mut p, mut q) = if steep { ((a.1, a.0), (b.1, b.0)) } else { (a, b) };
        if p.0 > q.0 { std::mem::swap(&mut p, &mut q); }
        let g = if q.0 - p.0 < 1e-3 { 0.0 } else { (q.1 - p.1) / (q.0 - p.0) };
        for m in p.0.round() as i32..=q.0.round() as i32 {
            let v = p.1 + g * (m as f32 - p.0); let (n, f) = (v.floor() as i32, v - v.floor());
            for (o, c) in [(n, 1.0 - f), (n + 1, f)] {
                let (x, y) = if steep { (o, m) } else { (m, o) };
                if c > 0.06 && (0..W as i32).contains(&x) && (0..H as i32).contains(&y) { let p = &mut self.px[y as usize * W + x as usize][k]; *p = (*p).max((255.0 * c) as u8); }
            }
        }
    }
    /// Takes the grey out and lays the picture over what is there; where the player is not shown yet, it is black.
    /// plain: by the rule of looks.rs.
    pub fn finish(&self, px: &mut [Rgb], plain: bool, shown: impl Fn(f32, f32) -> bool) {
        for (y, (o, p)) in px.chunks_exact_mut(W).zip(self.px.chunks_exact(W)).enumerate() { for (x, (o, &p)) in o.iter_mut().zip(p).enumerate() {
            if *o != [0; 3] && !shown(x as f32 + 0.5, y as f32 + 0.5) { *o = [0; 3]; }
            if p == [0; 3] { continue; }
            let m = p[0].min(p[1]).min(p[2]);
            // all three: white, or nothing; else only the colour that is over
            let p = if m == 0 { p } else if m >= if plain { 120 } else { 128 } { [255; 3] } else if plain { p.map(|v| v - m) } else {
                let top = p[0].max(p[1]).max(p[2]); if top - m < 24 { [0; 3] } else { p.map(|v| ((v - m) as u32 * top as u32 / (top - m) as u32) as u8) }
            };
            if *o == [0; 3] || p == [255; 3] { *o = p; } else if p != [0; 3] { let s: Rgb = std::array::from_fn(|c| p[c].max(o[c])); if s[0].min(s[1]).min(s[2]) == 0 { *o = s; } }
        } }
    }
}

// ---------- the way out

/// Esc is held this long before the app closes.
pub const HELD: f32 = 0.8;
/// A press shorter than this shows nothing: Esc is also the way back from a list.
const SHORT: f32 = 0.15;
/// Seconds after that: until the look is the ring again, until the ring is the O and the name stands, when the name
/// falls and is flat, when the line starts to swing and is calm, when it starts to close and is gone, and black.
const CLOSE: [f32; 8] = [0.19, 0.43, 0.74, 0.82, 0.79, 1.03, 0.98, 1.12];
const GONE: f32 = 1.17;
/// How far the layers part while Esc is held, and how far the waves of Lines end from the edges (CLEAR in ui.rs).
const APART: f32 = 6.0;
const CLEAR: f32 = 0.0;

/// The end of SIN ZERO: the look turns back into the ring, the ring into the O, and the name falls into the flat line.
///
///     Esc goes down:  let mut close = Close::new(Some(Look::Ring)); // the look on the screen; None: a list, settings
///     each picture:   t = seconds since then
///         Esc is let go and !close.sure(t): drop it, all is as before
///         close.over(t), or any key goes down and close.sure(t): the app ends
///         the music's volume times close.volume(t)
///         if close.shows_app(t) { draw the screen into px as always. The player: the spectrum at close.height(t) of its
///             height, and from close.sure(t) on without spectrum, its bars and letters at grow = close.player(t) }
///         close.draw(t, &mut px);
///
/// So that the looks don't breathe instead of lying flat: while height() is below 1, the caps given to Looks are 1.
pub struct Close { s: Start, look: Option<Look>, row: Vec<Rgb>, /** The app shows a photo, which keeps its colours as they are. */ pub photo: bool }
impl Close {
    pub fn new(look: Option<Look>) -> Close { Close { s: Start::new(), look, row: vec![[0; 3]; W], photo: false } }
    pub fn of(mut self, photo: bool) -> Close { self.photo = photo; self }
    /// Esc was held long enough: there is no way back.
    pub fn sure(&self, t: f32) -> bool { t >= HELD }
    /// All is black.
    pub fn over(&self, t: f32) -> bool { t >= HELD + GONE }
    /// The app's own picture is still needed.
    pub fn shows_app(&self, t: f32) -> bool { t < HELD + CLOSE[0] + if self.look.is_none() { 2.0 * LAG } else { 0.0 } }
    /// Height of the spectrum: it calms down while Esc is held, and is flat before the app closes.
    pub fn height(&self, t: f32) -> f32 { 1.0 - soft(span(t, SHORT, 0.55)) }
    /// How much of the player's bars and letters is left.
    pub fn player(&self, t: f32) -> f32 { 1.0 - soft(span(t - HELD, 0.0, CLOSE[0])) }
    /// The music: full while Esc is held, then down to nothing when the line is calm.
    pub fn volume(&self, t: f32) -> f32 { let k = 1.0 - span(t - HELD, 0.0, CLOSE[5]); k * k }
    /// Draws one picture over the app's own one in px; when that isn't needed any more it fills px.
    pub fn draw(&mut self, t: f32, px: &mut [Rgb]) -> Range<usize> {
        assert!(px.len() == W * H);
        let t = if t.is_finite() { t.max(0.0) } else { 0.0 }; let q = t - HELD;
        let d = APART * if q < 0.0 { span(t, SHORT, HELD).powf(1.6) } else { (1.0 - span(q, 0.0, 0.12)).powi(2) };
        let far = |k: usize, more: f32| ((k as f32 - 1.0) * d - more).round() as i32;
        if q < 0.0 { self.shift(px, std::array::from_fn(|k| far(k, 0.0))); return 0..H; }
        if !self.shows_app(t) { px.fill([0; 3]); }
        // a list or the settings are thrown out to the left, one layer after the other
        else { let go = self.look.is_none() as u8 as f32 * 330.0; self.shift(px, std::array::from_fn(|k| far(k, go * span(q - LAG * k as f32, 0.0, 0.13).powi(2)))); }
        self.s.px.fill([0; 3]);
        for k in 0..3 { self.layer(k, q - LAG * k as f32); }
        if self.look == Some(Look::Lines) { let n = (CLEAR * self.player(t)) as usize; for r in self.s.px.chunks_exact_mut(W) { r[..n].fill([0; 3]); r[W - n..].fill([0; 3]); } }
        let mut own = std::mem::take(&mut self.s.px);
        // thin spikes: first as looks.rs cleans them, then parted
        if self.look == Some(Look::Disc) && q < CLOSE[0] * (1.0 - CUT) { for p in &mut own { let m = p[0].min(p[1]).min(p[2]); if m >= 120 { *p = [255; 3]; } else if m > 0 { *p = p.map(|v| v - m); } } }
        if d >= 0.5 { self.shift_raw(&mut own, std::array::from_fn(|k| far(k, 0.0))); } self.s.px = own;
        self.s.finish(px, false, |_, _| true);
        0..H
    }
    fn layer(&mut self, k: usize, q: f32) {
        let s = &mut self.s; let [ring, name, fall, flat, swing, calm, shut, gone] = CLOSE;
        if q < ring { return match self.look {
            Some(look) => s.become_look(k, 0.0, 1.0, 1.0 - span(q, 0.0, ring), 0.0, look),
            None => { let p = span(q, 0.115, ring); if p > 0.0 { s.hoop(&Hoop { at: HOME, size: back(p, 2.0), wild: 0.0, wall: mix(15.0, 6.0, p), turn: TILT }, k); s.pour(k); } }
        } }
        if q < flat {
            // the way of the start back: the ring goes to its place in the name, and the letters come in from the left
            let v = 1.0 - span(q, ring, name); let e = back(v.powf(1.4), 1.2); let zoom = mix(1.0, 1.0 / F, e); let c = mix2(O, HOME, e); let away = 230.0 * v * v;
            let to = |x: f32, y: f32| (c.0 + (x - O.0) * zoom - away, c.1 + (y - O.1) * zoom);
            s.wave(k, &Wave { at: to(I.0, I.1), angle: PI / 2.0, half: 50.0 * F * zoom, swing: F * zoom, thick: 3.4 * F * zoom, run: 0.9 * (1.0 - (q * 2.2).cos()) });
            s.hoop(&Hoop { at: c, size: mix(SMALL, 1.0, e), wild: 1.0 - v, wall: mix(15.0, 6.0, v), turn: TILT }, k);
            if away < 229.0 { s.letters(to); }
            s.pour(k);
            // it falls flat
            let tall = 1.0 - span(q, fall, flat).powi(2); if tall < 1.0 { s.press(k, tall); }
        }
        if q > swing {
            // the blow makes the line swing; then it is calm and closes, as it opened
            let x = q - swing; let left = 1.0 - span(q, swing, calm);
            s.wave(k, &Wave { at: (160.0, LINE.0), angle: 0.0, half: mix(136.0, 160.0, out(span(x, 0.0, 0.06))) * (1.0 - span(q, shut, gone).powi(2)), swing: 2.0 * (38.0 * x).sin() * left * left, thick: mix(1.4, 3.0, left), run: -4.0 * x });
            s.pour(k);
        }
    }
    /// Moves the layers of the app's picture sideways. What is new by that is a pure colour, white or nothing.
    fn shift(&mut self, px: &mut [Rgb], by: [i32; 3]) {
        if by == [0; 3] { return; }
        for r in px.chunks_exact_mut(W) {
            self.row.copy_from_slice(r); slide(&self.row, r, by);
            for (p, was) in r.iter_mut().zip(&self.row) {
                if p != was && !self.photo { *p = pure(*p); }
            }
        }
    }
    fn shift_raw(&mut self, px: &mut [Rgb], by: [i32; 3]) { for r in px.chunks_exact_mut(W) { self.row.copy_from_slice(r); slide(&self.row, r, by); } }
}
/// Each layer of a row moved by its own number of pixels.
fn slide(from: &[Rgb], to: &mut [Rgb], by: [i32; 3]) {
    for (k, by) in by.into_iter().enumerate() { let n = (by.unsigned_abs() as usize).min(W); let (a, b) = if by > 0 { (0, n) } else { (n, 0) };
        for p in to.iter_mut() { p[k] = 0; }
        for (o, p) in to[b..].iter_mut().zip(&from[a..W - b]) { o[k] = p[k]; } }
}
impl Start {
    /// Presses layer k together to this height, towards the flat line.
    fn press(&mut self, k: usize, tall: f32) {
        let mid = LINE.0 as i32;
        for down in [1, -1] { for j in 0..=mid {
            let (y, from) = (mid + down * j, mid + down * (j as f32 / tall.max(0.004)).round() as i32); if !(0..H as i32).contains(&y) { break; }
            for x in 0..W { self.px[y as usize * W + x][k] = if (0..H as i32).contains(&from) { self.px[from as usize * W + x][k] } else { 0 }; }
        } }
    }
}

/// The screen turns off to save power, the music goes on: whatever is on the screen falls into the flat line, the
/// line swings and closes from both sides, and all is black.
///
///     let mut fall = Fall::new(app); // the picture on the screen
///     fall.draw(t, &mut px) until Fall::over(t), then the light goes off
///     a key goes down before or after that: drop it and draw the app again at once
pub struct Fall { s: Start, app: Vec<Rgb> }
/// The picture is flat; its blow makes the line swing, it is calm, begins to close, is gone.
const FALL: [f32; 5] = [0.17, 0.165, 0.42, 0.40, 0.55];
impl Fall {
    pub fn new(app: Vec<Rgb>) -> Fall { assert!(app.len() == W * H); Fall { s: Start::new(), app } }
    pub fn over(t: f32) -> bool { t >= FALL[4] + 2.0 * LAG }
    /// Only for an end of the app. When the screen turns off the music stays as it is.
    pub fn volume(t: f32) -> f32 { let k = 1.0 - span(t, 0.0, FALL[2]); k * k }
    pub fn draw(&mut self, t: f32, px: &mut [Rgb]) {
        let t = if t.is_finite() { t.max(0.0) } else { 0.0 };
        if t == 0.0 { px.copy_from_slice(&self.app); return; }
        self.s.px.fill([0; 3]); px.fill([0; 3]);
        let [flat, swing, calm, shut, gone] = FALL;
        for k in 0..3 {
            let q = t - LAG * k as f32;
            if q < flat { self.s.fold(&self.app, k, 1.0 - span(q, 0.0, flat).powi(2)); }
            if q > swing {
                let x = q - swing; let left = 1.0 - span(q, swing, calm);
                self.s.wave(k, &Wave { at: (160.0, LINE.0), angle: 0.0, half: mix(152.0, 160.0, out(span(x, 0.0, 0.06))) * (1.0 - soft(span(q, shut, gone))), swing: 2.7 * (38.0 * x).sin() * left * left, thick: mix(1.4, 3.0, left), run: -4.0 * x });
                self.s.pour(k);
            }
        }
        self.s.finish(px, false, |_, _| true);
        for (p, o) in px.iter_mut().zip(&self.s.px) { if *o == OFF { *p = OFF; } }
    }
}

/// The one grey there is: settings that do nothing in this mode. It stays as it is.
const OFF: Rgb = [112; 3];
/// A pixel without other grey: a pure colour, white or nothing.
fn pure(p: Rgb) -> Rgb {
    let m = p[0].min(p[1]).min(p[2]); let top = p[0].max(p[1]).max(p[2]);
    if m == 0 || p == OFF { p } else if m >= 128 { [255; 3] } else if top - m < 24 { [0; 3] } else { p.map(|v| ((v - m) as u32 * top as u32 / (top - m) as u32) as u8) }
}
impl Start {
    /// Layer k of the app's picture, pressed together to this height. Rows that fall together add their light, so
    /// letters don't break up on the way and the picture gets denser the flatter it is.
    fn fold(&mut self, app: &[Rgb], k: usize, tall: f32) {
        let mid = LINE.0 as i32; let tall = tall.max(0.004); let row = |j: i32| (j as f32 / tall - 1e-3).ceil() as i32;
        for (down, first) in [(1, 0), (-1, 1)] { for j in first..=mid {
            let from = row(j); if !(0..H as i32).contains(&(mid + down * from)) { break; }
            let to = (mid + down * j) as usize * W;
            for f in from..row(j + 1).max(from + 1) {
                let f = mid + down * f; if !(0..H as i32).contains(&f) { break; } let f = f as usize * W;
                for (o, p) in self.px[to..to + W].iter_mut().zip(&app[f..f + W]) { o[k] = o[k].max(p[k]); }
            }
        } }
    }
}

/// The screen comes back, the counterpart of Fall: the white line lights up and opens into the picture of the app, red
/// first, and the layers meet to white.
///
///     a key goes down in the dark: let mut wake = Wake::new(); // not the light yet
///     first picture: draw the app into px, wake.draw(0.0, &mut px), show it, wait until it is sent, then the light on
///     from then on, t = seconds since the light: draw the app into px as always, wake.draw(t, &mut px), until Wake::over(t)
///     a key goes down during Fall, the light still on: the same, but t starts at Wake::after(t of Fall)
///
/// px is the app's live picture each time, so keys show at once. To cut it short, drop it. If the screen turns off again
/// in the middle, Fall::new(px) takes what is there.
pub struct Wake { s: Start, /** As in Close. */ pub photo: bool }
/// The line is as long as the screen, the picture begins to open, is open; the line is gone.
const WAKE: [f32; 4] = [0.06, 0.02, 0.235, 0.13];
/// The lifted blue of the app's letters. It is the one colour that is not pure, and stays as it is.
const LIFTED: Rgb = [80, 110, 255];
impl Default for Wake { fn default() -> Wake { Wake::new() } }
impl Wake {
    pub fn new() -> Wake { Wake { s: Start::new(), photo: false } }
    pub fn of(mut self, photo: bool) -> Wake { self.photo = photo; self }
    /// The app's picture stands as it is.
    pub fn over(t: f32) -> bool { t >= WAKE[2] + 2.0 * LAG }
    /// Where to begin when Fall was stopped at t: as far open as the picture still was.
    pub fn after(t: f32) -> f32 {
        let tall = 1.0 - span(t - LAG, 0.0, FALL[0]).powi(2); if tall <= 0.0 { return 0.0; }
        WAKE[1] + LAG + (WAKE[2] - WAKE[1]) * (1.0 - (1.0 - tall).cbrt())
    }
    /// Opens the picture in px as far as it is at t.
    pub fn draw(&mut self, t: f32, px: &mut [Rgb]) {
        assert!(px.len() == W * H);
        let t = if t.is_nan() { 0.0 } else { t.max(0.0) }; if Wake::over(t) { return; }
        let [long, open, wide, gone] = WAKE; self.s.px.fill([0; 3]);
        for k in 0..3 {
            let q = t - LAG * k as f32; if q > open { self.s.fold(px, k, out(span(q, open, wide))); }
            // the line is white from the first picture on: its layers don't wait for each other
            let left = 1.0 - span(t, 0.03, gone);
            if left > 0.2 { let half = mix(70.0, 161.0, out(span(t, 0.0, long))); let y = LINE.0; let th = 2.0 * left; self.s.stroke(&[(160.0 - half, y), (160.0 + half, y)], th); self.s.pour(k); }
        }
        for (p, o) in px.iter_mut().zip(&self.s.px) { if p != o { *p = if self.photo || *o == LIFTED { *o } else { pure(*o) }; } }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_short_end_starts_as_the_app_and_ends_black() {
        let app = screen(); let mut f = Fall::new(app.clone()); let mut px = new(); f.draw(0.0, &mut px); assert!(px == app); let mut last = 2.0;
        for i in 0..900 { let t = i as f32 * 0.0007; f.draw(t, &mut px); clean_or_blue(&px, t); let v = Fall::volume(t); assert!(v <= last && v >= 0.0); last = v; if t < 0.45 { assert!(px.iter().any(|p| *p != [0; 3]), "{t}"); } if Fall::over(t) { assert!(px.iter().all(|p| *p == [0; 3]), "{t}"); } }
        assert!(Fall::over(0.6) && last == 0.0); for t in [f32::NAN, f32::INFINITY, -1.0, 1e6] { f.draw(t, &mut px); }
    }
    #[test]
    fn settings_that_are_off_stay_grey() {
        let app = screen(); let grey = |px: &[Rgb]| px.iter().filter(|p| **p == OFF).count(); let all = grey(&app); let mut px = app.clone();
        Fall::new(app.clone()).draw(0.01, &mut px); assert!(grey(&px) * 2 > all, "fall {} of {all}", grey(&px));
        px.copy_from_slice(&app); Wake::new().draw(0.27, &mut px); assert!(grey(&px) * 2 > all, "wake {} of {all}", grey(&px));
    }
    fn clean_or_blue(px: &[Rgb], t: f32) { for p in px { let m = p[0].min(p[1]).min(p[2]); assert!(m == 0 || *p == [255; 3] || *p == [80, 110, 255] || *p == OFF, "grey {p:?} at {t}"); } }
    use super::*;
    const LOOKS: [Look; 3] = [Look::Ring, Look::Disc, Look::Lines];
    fn clean(px: &[Rgb], what: &str) { for (i, p) in px.iter().enumerate() { let m = p[0].min(p[1]).min(p[2]); assert!(m == 0 || *p == [255; 3], "grey {p:?} at {},{} {what}", i % W, i / W); } }
    fn apart(a: &[Rgb], b: &[Rgb]) -> usize { a.iter().zip(b).filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > 128)).count() }
    fn told(t: f32, long: f32, progress: bool, look: Look) -> Load { Load { ready_at: (t >= long).then_some(long), progress: progress.then_some(t / long.max(0.01)), look } }
    fn new() -> Vec<Rgb> { vec![[0; 3]; W * H] }
    #[test]
    fn starts_black_ends_on_each_look_and_has_no_grey() {
        for look in LOOKS { for long in [0.0, 1.0, 1.2, 1.4, 2.0, 5.03] { for progress in [true, false] {
            let mut s = Start::new(); let mut px = vec![[9; 3]; W * H]; let mut n = 0; let mut number = false; let mut l;
            loop {
                let t = n as f32 / 30.0; n += 1; l = told(t, long, progress, look); if s.shows_player(t, &l) { px.fill([0; 3]); }
                s.draw(t, &l, &mut px); clean(&px, &format!("{look:?} {long} {t}")); number |= s.shows_number(t, &l);
                if t == 0.0 { assert!(px.iter().all(|p| *p == [0; 3])); } else if t > 0.05 { assert!(px.iter().any(|p| *p != [0; 3]), "{look:?} {t}: empty"); }
                if s.over(t, &l) { break; }
            }
            let t = (n - 1) as f32 / 30.0; assert!(t < long.max(INTRO + MOVE) + 0.5, "{look:?} {long}: {t}"); assert_eq!(number, progress && long > 1.46, "{look:?} {long}");
            // the shapes of silence, as looks.rs has them
            for y in 0..H { for x in 0..W { let p = px[y * W + x]; let (dx, dy) = (x as f32 + 0.5 - 160.0, y as f32 + 0.5 - 78.0); match look {
                Look::Ring => { let r = dx.hypot(dy); if r > 45.0 && r < 49.0 { assert!(p == [255; 3], "hole at {x},{y}"); } else if !(43.0..51.0).contains(&r) { assert!(p == [0; 3], "left over at {x},{y}"); } }
                Look::Lines => assert_eq!(p, if y == 84 || y == 85 { [255; 3] } else { [0; 3] }, "{x},{y}"),
                Look::Disc => if dx.abs() > 84.0 || !(-30.0..46.0).contains(&dy) || dx.abs() < 40.0 && (-8.0..13.0).contains(&dy) { assert!(p == [0; 3], "left over at {x},{y}"); },
            } } }
            assert!(s.rise(t, &l) < 0.3 && s.rise(t + 0.3, &l) == 1.0);
        } } }
    }
    #[test]
    fn the_hold_is_calm_and_the_number_is_true() {
        // the picture without the number
        let ring = |p: &[Rgb]| p.iter().enumerate().map(|(i, p)| if (i % W).abs_diff(160) < 34 && (i / W).abs_diff(78) < 16 { [0; 3] } else { *p }).collect::<Vec<_>>();
        for long in [2.0, 5.0, 60.0] {
            let mut s = Start::new(); let (mut px, mut old) = (new(), new()); let (mut t, mut last, mut n) = (0.0, 0, 0);
            while t < long {
                let l = told(t, long, true, Look::Ring); let hold = s.part(t, &l) == Part::Hold; let rows = s.draw(t, &l, &mut px);
                if s.count.since.is_some() {
                    let d = s.count.digits.map(|d| d.map_or(0, |d| d as i32)); let now = d[0] * 100 + d[1] * 10 + d[2];
                    assert!(now >= last && now < 100 && now as f32 <= t / long * 100.0 + 0.1 && now as f32 > t / long * 100.0 - 12.0, "{t}: {now}"); last = now;
                }
                assert!((0..H).filter(|y| !rows.contains(y)).all(|y| px[y * W..(y + 1) * W] == old[y * W..(y + 1) * W]), "{t}: a row changed that was not named");
                if hold { n += 1; let d = apart(&ring(&px), &ring(&old)); assert!(d < 250, "{t}: {d} pixels of the ring jump"); }
                old.copy_from_slice(&px); t += s.pace(t, &l);
            }
            assert!((n as f32) < (long - 1.4) * 10.0 + 7.0);
            // ready: 100, and no jump in the ring
            s.draw(long, &told(long, long, true, Look::Ring), &mut px); assert_eq!(s.count.digits, [Some(1), Some(0), Some(0)]); assert!(apart(&ring(&px), &ring(&old)) < 250);
        }
        // it never goes back, whatever the app says
        let mut s = Start::new(); let mut px = new(); for (i, p) in [0.5, 0.2, f32::NAN, 7.0, -1.0].into_iter().enumerate() { s.draw(2.0 + i as f32 * 0.2, &Load { ready_at: None, progress: Some(p), look: Look::Ring }, &mut px); assert!(s.count.shown >= 0.5 && s.count.digits[0].is_none()); }
        // nothing known: only the ring
        let mut s = Start::new(); s.draw(3.0, &Load { ready_at: None, progress: None, look: Look::Ring }, &mut px); assert!((60..96).all(|y| px[y * W + 130..y * W + 190].iter().all(|p| *p == [0; 3])));
    }
    #[test]
    fn a_key_ends_it_or_goes_to_the_number() {
        let l = |r| Load { ready_at: r, progress: Some(0.42), look: Look::Disc };
        let mut s = Start::new(); assert!(s.key(0.3, &l(Some(0.2))) && s.over(0.3, &l(Some(0.2))) && s.rise(0.3, &l(Some(0.2))) == 0.0 && s.rise(0.5, &l(Some(0.2))) == 1.0);
        let mut s = Start::new(); let mut px = new(); assert!(!s.key(0.3, &l(None))); s.draw(0.3, &l(None), &mut px); assert!(s.part(0.3, &l(None)) == Part::Hold && s.shows_number(0.3, &l(None)));
        assert!(!s.key(0.4, &l(None)) && s.part(0.4, &l(None)) == Part::Hold && s.shows_player(0.5, &l(Some(0.5))));
    }
    #[test]
    fn the_player_shows_through_and_nothing_is_drawn_outside() {
        for look in LOOKS { for long in [0.0, 1.3, 1.7] {
            let mut s = Start::new(); let mut seen = 0; let mut px = vec![[0; 3]; W * H + 9]; px[W * H..].fill([7; 3]);
            // odd times: an index outside the picture would stop the test
            for i in 0..3500 { let t = i as f32 * 0.00071; let l = told(t, long, true, look); px[..W * H].fill([77, 0, 3]); s.draw(t, &l, &mut px[..W * H]); let g = px[..W * H].iter().filter(|p| **p == [77, 0, 3]).count(); if s.shows_player(t, &l) { seen = seen.max(g); } else { assert!(g < 9, "{t}: {g}"); } }
            assert!(px[W * H..].iter().all(|p| *p == [7; 3]) && seen > W * H * 9 / 10, "{look:?} {seen}");
            for t in [f32::NAN, f32::INFINITY, -1.0, 1e6] { s.draw(t, &told(0.0, 1.0, true, look), &mut px[..W * H]); }
        } }
    }
    /// A screen of the app: letters in white and colours.
    fn screen() -> Vec<Rgb> { (0..W * H).map(|i| { let (x, y) = (i % W, i / W); if y % 20 < 9 && x % 7 < 4 && x > 8 && x < 300 { [[255; 3], [0, 255, 255], [255, 255, 0], [80, 110, 255], OFF][y / 20 % 5] } else { [0; 3] } }).collect() }
    #[test]
    fn the_close_ends_black_and_has_no_grey() {
        for look in [Some(Look::Ring), Some(Look::Disc), Some(Look::Lines), None] {
            let mut c = Close::new(look); let app = screen(); let mut px = vec![[0; 3]; W * H + 9]; px[W * H..].fill([7; 3]); let mut last = (2.0, 2.0, 2.0);
            for i in 0..2900 {
                let t = i as f32 * 0.0007; if c.shows_app(t) { px[..W * H].copy_from_slice(&app); } c.draw(t, &mut px[..W * H]);
                if t < SHORT { assert!(px[..W * H] == app); }
                for (n, p) in px[..W * H].iter().enumerate() { let m = p[0].min(p[1]).min(p[2]); assert!(m == 0 || *p == [255; 3] || *p == [80, 110, 255] || *p == OFF, "{look:?} {t} {n}: {p:?}"); }
                if c.over(t) { assert!(px[..W * H].iter().all(|p| *p == [0; 3]), "{look:?} {t}"); } else if t < HELD + 1.05 { assert!(px[..W * H].iter().any(|p| *p != [0; 3]), "{look:?} {t}"); }
                // all three only go down, from 1 to 0
                let now = (c.volume(t), c.height(t), c.player(t)); assert!(now.0 <= last.0 && now.1 <= last.1 && now.2 <= last.2 && now.0 >= 0.0 && now.1 >= 0.0 && now.2 >= 0.0); if t < HELD { assert!(now.0 == 1.0 && now.2 == 1.0); } last = now;
            }
            assert!(last == (0.0, 0.0, 0.0) && c.over(HELD + 1.2) && px[W * H..].iter().all(|p| *p == [7; 3]));
            for t in [f32::NAN, f32::INFINITY, -1.0, 1e6] { c.draw(t, &mut px[..W * H]); }
        }
    }
    #[test]
    fn the_wake_shows_at_once_and_ends_as_the_app() {
        let app = screen(); let mut w = Wake::new(); let mut px = app.clone(); w.draw(0.0, &mut px);
        // the first picture: a white line on black, nothing else
        let lit = px.iter().filter(|p| **p != [0; 3]).count(); assert!(lit > 300 && lit < 1200 && px.iter().all(|p| *p == [0; 3] || *p == [255; 3]), "{lit}");
        let (mut open, mut n) = (0, 0);
        for i in 0..450 {
            let t = i as f32 * 0.0007; px.copy_from_slice(&app); w.draw(t, &mut px); clean_or_blue(&px, t);
            // it only opens, and what is not open yet is black
            let rows: Vec<usize> = (0..H).filter(|y| px[y * W..(y + 1) * W].iter().any(|p| *p != [0; 3])).collect(); let r = rows[rows.len() - 1] - rows[0]; assert!(r + 3 >= open, "{t}: {r} after {open}"); open = open.max(r);
            if Wake::over(t) { n += 1; assert!(px == app); }
        }
        assert!(n > 0 && Wake::over(0.3) && !Wake::over(0.2));
        for t in [f32::NAN, f32::INFINITY, -1.0, 1e6] { px.copy_from_slice(&app); w.draw(t, &mut px); }
        // a key during Fall: it goes on where the picture is
        for t in [0.03, 0.08, 0.12, 0.16] {
            let high = |p: &[Rgb]| (0..H).filter(|y| p[y * W..(y + 1) * W].iter().any(|p| p[1] > 0)).fold((H, 0), |a, y| (a.0.min(y), a.1.max(y)));
            let mut a = new(); Fall::new(app.clone()).draw(t, &mut a); let mut b = app.clone(); w.draw(Wake::after(t), &mut b); let (a, b) = (high(&a), high(&b)); assert!(a.0.abs_diff(b.0) < 6 && a.1.abs_diff(b.1) < 6, "{t}: {a:?} {b:?}");
        }
        assert!(Wake::after(0.3) == 0.0 && Wake::after(0.0) <= WAKE[2] + 2.0 * LAG);
        // and Fall takes over in the middle of it
        px.copy_from_slice(&app); w.draw(0.1, &mut px); let half = px.clone(); let mut f = Fall::new(px.clone()); f.draw(0.0, &mut px); assert!(px == half);
    }
}
