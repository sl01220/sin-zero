//! Which screen is open, what each key does there, and what the app has to do about it. No files, no clock, no drawing:
//! the app gives it keys (evdev numbers) and time, and draws the page it names with ui.rs.
//!
//! One rule everywhere: the arrows follow the picture. In a list, up and down pick and left and right change. Where the
//! amounts stand upright (EQ), left and right pick and up and down change.
use crate::find::{Find, Shelves};
use crate::fx::*;
use crate::gfx::*;
use crate::looks::Look;
use crate::mind;
use crate::tone::TESTS;
use crate::ui::{self, Ink, NAMES, PART, SHIFT, SIZE, Slide, TABS, line, next, silent, tab_rows, unused};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page { Player, Menu, Songs, Settings, Tests, Endless, Help, Credits }
/// What the app has to do. Settings and the ENDLESS mixer are changed right here, as both can be changed by anyone.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Do {
    /// Repeat: off, all, this one. Shuffle: on or off.
    Repeat, Shuffle,
    /// The next whole sound; the next time after which the music stops.
    Preset, Sleep,
    /// The turntable on or off.
    Dj, Nothing, /** Play or pause. */ Play, /** Songs forward or back. */ Skip(i32), /** Seconds. */ Seek(i32),
    /// One step louder or softer; while a test sounds, not above 50.
    Volume(i32),
    /// Off, Room, Spin; a room size up or down, 0: the usual one.
    Mode(usize), Size(i32),
    /// Sound off or on; the light one step brighter or darker.
    Mute, Light(i32),
    /// Play this place of the list; the next or the last order of the list.
    Pick(usize), Sort(i32),
    /// The list has to show the folder `shelf`, with the playing song picked; the search needs its songs.
    Shelf, Find,
    /// Start a sound test (again); stop it; "I hear it"; a higher or lower tone.
    /// The song at this place of the folder it plays from, from 0.
    Jump(usize),
    Test(usize), Stop, Heard, Tone(i32),
    /// Start a program of ENDLESS, or go back to the songs.
    Mind(usize), Songs,
    /// Show the intro of the very first start once more.
    Intro }
/// What the keys need to know.
pub struct Now<'a> { /** There is a motion sensor for the turntable. */ pub deck: bool, /** It is on: the record stands there instead of the look. */ pub spins: bool, pub set: &'a Sets, pub mind: &'a mind::Mix, /** How many songs the list has. */ pub songs: usize, /** And how many the folder that plays. */ pub queue: usize, pub shelves: &'a Shelves, /** The playing song's folder. */ pub shelf: usize,
    /// A test sounds; the hearing test shows its result.
    pub test: bool, pub done: bool, /** The 3D sound: off, Room, Spin. */ pub mode: usize, /** The brightness from before the app was opened: R goes back to it. */ pub bright: i32 }
const LOOKS: [Look; 3] = [Look::Ring, Look::Disc, Look::Lines];
/// Where an entry of the menu leads.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum To { Page(Page), /** A page of settings, by its tab. */ Tab(usize), /** Another set of names, by its place in MENUS, or SHELF. */ Folder(usize), Back }
/// The folders of the songs are the third set of names. They are not in MENUS, as each user has his own.
pub const SHELF: usize = 2;
/// Opens the search in the songs: G.
const SEARCH: u16 = 34;
/// The main menu and its folders. BACK stands last, and as the wheel has no end that is right above the first name.
pub const MENUS: [&[(&str, To)]; 2] = [
    &[("SONGS", To::Folder(SHELF)), ("ENDLESS", To::Page(Page::Endless)), ("AUDIO", To::Folder(1)), (NAMES[6], To::Tab(6)), ("HELP", To::Page(Page::Help)), ("CREDITS", To::Page(Page::Credits))],
    &[(NAMES[1], To::Tab(1)), (NAMES[0], To::Tab(0)), (NAMES[2], To::Tab(2)), (NAMES[3], To::Tab(3)), (NAMES[5], To::Tab(5)), (NAMES[4], To::Tab(4)), ("SOUND TESTS", To::Page(Page::Tests)), ("BACK", To::Back)]];
/// The folder and the place an entry has.
fn find(to: To) -> Option<(usize, usize)> { MENUS.iter().enumerate().find_map(|(f, m)| Some((f, m.iter().position(|e| e.1 == to)?))) }
/// How long the keys show on the player, in seconds.
const TIP: f32 = 2.0;
/// Tab held longer than this is no short press any more: it belongs to the system. Esc has no such end: held, it closes the
/// app, and until that begins, letting it go is a step back. From then on the app gives no more keys to `up`.
const SHORT: f32 = 1.5;

/// No key: the time to type another digit is over.
pub const DUE: u16 = 907;
/// The number of a song, typed on the player or in a list of songs. The song is taken on ENTER, at once when no digit could
/// follow, or a while after the last one. All times in seconds.
#[derive(Default)]
pub struct Dial { on: bool, text: String, /** Since it opened, and since the last digit. */ age: f32, rest: f32, /** A digit fitted no song: how long that still shows. */ no: f32, /** It closes; below 0 it still stands. */ gone: Option<f32> }
impl Dial {
    const WAIT: f32 = 1.5; const SLIDE: f32 = 0.1; const STAND: f32 = 0.5; const NO: f32 = 0.7;
    pub fn open(&self) -> bool { self.on && self.gone.is_none() }
    pub fn text(&self) -> &str { &self.text }
    /// The number, 0 for none.
    pub fn value(&self) -> usize { self.text.parse().unwrap_or(0) }
    pub fn no(&self) -> bool { self.no > 0.0 }
    /// How far it is out, 0 to 1. None: it is not there.
    pub fn out(&self) -> Option<f32> { let k = match self.gone { Some(g) => 1.0 - g.max(0.0) / Dial::SLIDE, None => self.age / Dial::SLIDE }; self.on.then(|| 1.0 - (1.0 - k.clamp(0.0, 1.0)).powi(2)) }
    /// The song was taken without ENTER and the number still shows.
    fn stands(&self) -> bool { self.gone.is_some_and(|g| g < 0.0) }
    /// One of n songs. True: no other digit could follow.
    fn digit(&mut self, d: usize, n: usize) -> bool {
        // the last digit of a number that was taken at once: more of them belong to no new one
        if self.stands() { return false; }
        if !self.open() { *self = Dial { on: true, age: 0.03, ..Dial::default() }; }
        let v = self.value() * 10 + d; self.rest = 0.0;
        if v == 0 || v > n { self.no = Dial::NO; return false; }
        self.no = 0.0; self.text = v.to_string(); v * 10 > n
    }
    fn back(&mut self) { if self.text.pop().is_none() { self.close(false); } self.rest = 0.0; self.no = 0.0; }
    fn close(&mut self, stand: bool) { if self.open() || self.stands() { self.gone = Some(if stand { -Dial::STAND } else { 0.0 }); self.no = 0.0; } }
    fn tick(&mut self, dt: f32) { self.age += dt; self.rest += dt; self.no = (self.no - dt).max(0.0); if let Some(g) = &mut self.gone { *g += dt; if *g >= Dial::SLIDE { *self = Dial::default(); } } }
    fn moving(&self) -> bool { self.on && (self.age < Dial::SLIDE + 0.05 || self.no > 0.0 || self.gone.is_some()) }
    /// Seconds until it takes the song by itself.
    pub fn left(&self) -> Option<f32> { self.open().then(|| (Dial::WAIT - self.rest).max(0.0)) }
    pub fn due(&self) -> bool { self.left() == Some(0.0) }
}

pub struct Nav { /** The credits show the address for donations. */ pub coin: bool, pub page: Page, /** The picked entry of the menu, and how far the wheel still has to turn, in entries. */ pub wheel: usize, pub turn: f32,
    /// The open folder, 0 for the main menu, and the names that are just leaving: folder, picked entry, 1 into a folder or -1 back, seconds.
    pub folder: usize, gone: Option<(usize, usize, i32, f32)>,
    /// The page was opened from the menu, so Esc goes back there. How long Tab has been down.
    inner: bool, tabbed: Option<f32>,
    pub look: Look, pub tab: usize, /** The picked setting of each tab, by its number. */ picks: [usize; TABS.len()], pub song: usize, /** The folder in the list of songs, 0 for all of them. */ pub shelf: usize, /** The number that is being typed. */ pub dial: Dial, /** On the row above the songs, which leads back to the folders. */ out: bool, pub find: Find, pub test: usize, pub row: usize, /** The program picked last on ENDLESS, and its sliders on their way. */ card: usize, pub slide: Slide,
    /// The light is off. The app switches it.
    pub dark: bool,
    /** Seconds since the app started, since something was picked, since any key. */ pub born: f32, moved: f32, idle: f32,
    /// How long Esc has been down, how long ago the hint about it came, and which way the pick went: -1, 0 or 1.
    esc: Option<f32>, hint: f32, way: i32 }
impl Default for Nav { fn default() -> Nav { Nav { coin: false, page: Page::Player, wheel: 0, turn: 0.0, folder: 0, gone: None, inner: false, tabbed: None, look: Look::Ring, tab: 0, picks: std::array::from_fn(|t| tab_rows(t).start), song: 0, shelf: 0, dial: Dial::default(), out: false, find: Find::default(), test: 0, row: 0, card: 0, slide: Slide::default(), dark: false, born: 0.0, moved: 9.0, idle: 0.0, esc: None, hint: 9.0, way: 0 } } }
impl Nav {
    /// The number of the picked setting.
    pub fn pick(&self) -> usize { self.picks[self.tab] }
    pub fn ink(&self, s: &Sets) -> Ink { Ink { accent: ACCENTS[s.get(Id::Accent) as usize % ACCENTS.len()].1, part: (1.0 - self.moved / PART).max(0.0), way: self.way } }
    /// Esc is down.
    pub fn leaving(&self) -> bool { self.esc.is_some() }
    /// The player says how to close the app.
    pub fn hint(&self) -> bool { self.hint < 1.6 }
    /// The player shows its keys for a moment, once, when the app starts.
    pub fn tip(&self) -> bool { self.born < TIP }
    /// The sliders of ENDLESS, the wheel, the names of the menu or the window for a number are on their way.
    pub fn moving(&self) -> bool { self.slide.busy() || self.turn != 0.0 || self.gone.is_some() || self.dial.moving() }
    /// Something still moves by itself, so the picture has to be drawn again.
    pub fn busy(&self) -> bool { self.moved < PART + 0.05 || self.moving() || self.born < TIP + 0.1 }
    /// Time goes by. `test`: a test sounds, so the light stays on. Call it right before `key` and `up` too: the wait before a
    /// press must not count as time that Esc or Tab was down.
    pub fn tick(&mut self, dt: f32, s: &Sets, test: bool) {
        self.born += dt; self.idle = if test { 0.0 } else { self.idle + dt };
        self.hint += dt; self.moved += dt; self.slide.tick(dt); self.dial.tick(dt); if let Some(g) = &mut self.gone { g.3 += dt; if g.3 > SHIFT + 0.03 { self.gone = None; } } for t in [&mut self.tabbed, &mut self.esc].into_iter().flatten() { *t += dt; }
        self.turn *= (-22.0 * dt).exp(); if self.turn.abs() < 0.02 { self.turn = 0.0; }
        let wait = [0.0, 15.0, 30.0, 60.0, 300.0][s.get(Id::Dark) as usize % 5];
        if wait > 0.0 && self.idle >= wait { self.dark = true; }
    }
    /// A number that changes with everything a key can change here.
    pub fn print(&self) -> u64 {
        use std::hash::{Hash, Hasher}; let mut h = std::hash::DefaultHasher::new();
        format!("{:?}", (self.page, self.folder, self.wheel, self.shelf, self.song, self.tab, self.look, self.test, self.dark, (self.out, self.coin), self.picks)).hash(&mut h); (self.row, self.card, self.dial.text(), self.dial.open(), self.find.on, self.find.pick, (self.hint == 0.0, self.esc.is_some(), self.tabbed.is_some())).hash(&mut h); h.finish()
    }
    pub fn go(&mut self, p: Page) { self.coin = false; self.find = Find::default(); self.out = false; if self.page != p { self.page = p; self.moved = 9.0; self.dial = Dial::default(); } self.inner = false; self.turn = 0.0; self.gone = None; }
    /// One step back: to the menu if the page came from there, or else to the player.
    fn back(&mut self) { if self.inner { self.menu(); } else { self.go(Page::Player); } }
    /// The menu stands at the page that was open. From the player it is the main menu, where it was last.
    fn menu(&mut self) {
        if self.page == Page::Songs { (self.folder, self.wheel) = (SHELF, if self.find.on && self.find.home { self.wheel } else { self.shelf }); return self.go(Page::Menu); }
        let to = if self.page == Page::Settings { To::Tab(self.tab) } else { To::Page(self.page) };
        if let Some((f, i)) = find(to) { (self.folder, self.wheel) = (f, i); } else if self.folder > 0 { (self.folder, self.wheel) = (0, self.above()); } self.go(Page::Menu);
    }
    /// The place of the open folder in the main menu.
    fn above(&self) -> usize { find(To::Folder(self.folder)).map_or(0, |p| p.1) }
    /// Other names on the wheel; the present ones leave.
    fn shift(&mut self, folder: usize, wheel: usize) { self.gone = Some((self.folder, self.wheel, if folder > 0 { 1 } else { -1 }, 0.0)); (self.folder, self.wheel, self.turn) = (folder, wheel, 0.0); }
    /// One step up in the menu: out of the folder, or to the player.
    fn leave(&mut self) { if self.folder > 0 { self.shift(0, self.above()); } else { self.go(Page::Player); } }
    /// The name of the open folder, empty in the main menu.
    pub fn place(&self) -> &'static str { if self.folder > 0 { MENUS[0][self.above()].0 } else { "" } }
    /// Where Esc leads from a page of settings, as a word for its title.
    pub fn outer(&self) -> &'static str { match find(To::Tab(self.tab)) { Some((1, _)) => "audio", _ => "menu" } }
    /// The menu as ui.rs draws it.
    pub fn wheel(&self, come: f32, time: (u8, u8), power: Option<(u8, bool)>, run: u8, shelves: &Shelves, shelf: Option<usize>) -> ui::Menu {
        let plain = |t: &str| ui::Name { text: t.into(), songs: None, plays: false };
        let names = |f: usize| if f == SHELF { shelves.list.iter().enumerate().map(|(i, e)| ui::Name { text: F.clean(&e.0).to_uppercase(), songs: Some(e.1), plays: shelf == Some(i) }).chain([plain("BACK")]).collect() } else { MENUS[f].iter().map(|e| plain(e.0)).collect() };
        ui::Menu { names: names(self.folder), pick: self.wheel, turn: self.turn, come, folder: self.place(), gone: self.gone.map(|(f, i, w, t)| (names(f), i, w, t)), time, power, run }
    }
    /// How many names the wheel has.
    fn size(&self, now: &Now) -> usize { if self.folder == SHELF { now.shelves.list.len() + 1 } else { MENUS[self.folder].len() } }
    /// Letters go into the search, so no key does its usual job.
    pub fn typing(&self) -> bool { self.page == Page::Songs && self.find.on }
    /// The place in the list of the picked song. None: the search finds nothing, or the way back is picked.
    pub fn at(&self) -> Option<usize> { if self.find.on { self.find.at() } else { (!self.out).then_some(self.song) } }
    /// The row ".." is picked: the way back to the folders. It is none of the songs.
    pub fn out(&self) -> bool { self.out }
    /// The folders are others now: `to` gives the new number of an old one.
    pub fn reshelve(&mut self, to: impl Fn(usize) -> usize) { let old = self.shelf; self.shelf = to(old); if self.folder == SHELF { self.wheel = to(self.wheel); } }
    /// A page by its own key: from the menu it is as if it was picked there.
    fn open(&mut self, p: Page) { let from = self.page == Page::Menu; self.go(p); self.inner = from; }
    /// The pick goes from one place to another: the box glides to the next one, and jumps over the ends.
    fn step(&mut self, from: usize, to: usize) { self.moved = 0.0; self.way = match to as i32 - from as i32 { d @ (-1 | 1) => d, _ => 0 }; }
    fn put(&mut self, n: usize) { self.picks[self.tab] = n; self.moved = 0.0; }
    /// `held`: the key repeats by itself.
    pub fn key(&mut self, code: u16, held: bool, now: &Now) -> Do {
        // Esc counts when it is let go: held down, it closes the app
        if code == 1 && !self.dark { self.idle = 0.0; if !held { if self.dial.on { self.dial.close(false); } else { self.esc = Some(0.0); } } return Do::Nothing; }
        // so does Tab: a long press belongs to the system
        if code == 15 && !self.dark { self.idle = 0.0; if !held { self.dial.close(false); self.tabbed = Some(0.0); } return Do::Nothing; }
        self.way = 0; self.press(code, held, now)
    }
    /// Esc or Tab, if it is still down while this new key comes: fingers overlap when they are quick. It was meant first, so
    /// the app gives its release to `up` before the new key.
    pub fn under(&self, code: u16) -> Option<u16> { if code != 1 && self.esc.is_some() { Some(1) } else if code != 15 && self.tabbed.is_some() { Some(15) } else { None } }
    /// A key was let go.
    pub fn up(&mut self, code: u16, now: &Now) -> Do { let t = match code { 1 => self.esc.take(), 15 => self.tabbed.take(), _ => None }; if t.is_some_and(|t| code == 1 || t < SHORT) { self.way = 0; self.press(code, false, now) } else { Do::Nothing } }
    fn press(&mut self, code: u16, held: bool, now: &Now) -> Do {
        const ESC: u16 = 1; const TAB: u16 = 15; const ENTER: u16 = 28; const SPACE: u16 = 57;
        const UP: u16 = 103; const DOWN: u16 = 108; const LEFT: u16 = 105; const RIGHT: u16 = 106;
        const BACK: u16 = 25; const NEXT: u16 = 49; const MUTE: u16 = 900; const QUIET: u16 = 901; const LOUD: u16 = 902; const DARKER: u16 = 903; const BRIGHTER: u16 = 904; const HOME: u16 = 905; const HELP: u16 = 906;
        let raw = code;
        // what is printed on the keys, without Fn; and with Fn where the launcher doesn't do it itself (113-115, 224, 225)
        let code = match code { 96 => ENTER, 33 => UP, 44 => LEFT, 45 => DOWN, 46 => RIGHT, 16 | 164 => SPACE, 17 | 165 => BACK, 18 | 163 => NEXT, 30 => MUTE, 31 => QUIET, 32 => LOUD, 22 => DARKER, 23 => BRIGHTER, 37 | 102 => HOME, 35 | 138 => HELP, c => c };
        self.idle = 0.0;
        // play, back, next and volume work in the dark; any other key only brings the light back
        if self.dark { self.dark = false; if matches!(raw, 25 | 49) || self.page != Page::Player || !matches!(code, SPACE | BACK | NEXT | UP | DOWN | MUTE | QUIET | LOUD) { return Do::Nothing; } }
        if self.typing() && !matches!(code, ESC | TAB) {
            match raw {
                103 | 108 => { let (from, by) = (self.find.pick, if raw == 103 { -1 } else { 1 }); self.find.go(by); self.step(from, self.find.pick); }
                28 | 96 if !held => if let Some(i) = self.find.at() { self.go(Page::Player); return Do::Pick(i); },
                14 => { self.find.key(None, self.song); self.moved = 9.0; }
                _ if !held => if let Some(c) = crate::keys::typed(raw) { self.find.key(Some(c), self.song); self.moved = 9.0; },
                _ => {}
            }
            return Do::Nothing;
        }
        // digits are the number of a song where its place is shown; any other key closes the window and does its work
        if code == DUE { return if self.dial.due() { self.dialed(true) } else { Do::Nothing }; }
        let n = match self.page { Page::Player if now.mind.on().is_none() => now.queue, Page::Songs => now.songs, _ => 0 };
        if n > 0 && matches!(code, 2..=11) {
            // the keys at the start stand where the number does
            if !held { if self.page == Page::Player { (self.born, self.hint) = (9.0, 9.0); } if self.dial.digit((code as usize - 1) % 10, n) { return self.dialed(true); } }
            return Do::Nothing;
        }
        if self.dial.open() { match code { ENTER => return if held { Do::Nothing } else { self.dialed(false) }, 14 => { self.dial.back(); return Do::Nothing; } _ => self.dial.close(false) } }
        // it was taken at once, and ENTER still follows by habit: that is not play or pause
        if code == ENTER && self.page == Page::Player && self.dial.stands() { return Do::Nothing; }
        let way = match code { UP | LEFT => -1i32, DOWN | RIGHT => 1, _ => 0 };
        let (tall, wide) = (matches!(code, UP | DOWN), matches!(code, LEFT | RIGHT));
        match code { QUIET => return Do::Volume(-1), LOUD => return Do::Volume(1), DARKER => return Do::Light(-1), BRIGHTER => return Do::Light(1), _ => {} }
        if held && way == 0 { return Do::Nothing; }
        match code {
            MUTE => return Do::Mute,
            HOME => { let on = self.page == Page::Tests; self.go(Page::Player); return if on { Do::Stop } else { Do::Nothing }; }
            TAB => { let on = self.page == Page::Tests; if self.page == Page::Menu { self.go(Page::Player); } else { self.menu(); } return if on { Do::Stop } else { Do::Nothing }; }
            HELP => { let on = self.page == Page::Tests; if self.page == Page::Help { self.back(); } else { self.open(Page::Help); } return if on { Do::Stop } else { Do::Nothing }; }
            _ => {}
        }
        let turn = |v: usize, n: usize| (v as i32 + way).rem_euclid(n.max(1) as i32) as usize;
        if code == 24 { self.dark = true; return Do::Nothing; }
        if code == 20 { if self.page == Page::Tests { self.back(); } else { self.open(Page::Tests); } return Do::Stop; }
        match self.page {
            Page::Tests => {
                return match code {
                    ESC | ENTER if now.test && !now.done => Do::Stop,
                    ESC if now.done => Do::Stop,
                    ESC => { self.back(); Do::Nothing }
                    ENTER => Do::Test(self.test), SPACE => Do::Heard,
                    _ if tall && now.test && !now.done => Do::Volume(-way),
                    _ if tall && !now.done => { let to = turn(self.test, TESTS.len()); self.step(self.test, to); self.test = to; Do::Nothing }
                    _ if wide => Do::Tone(way), BACK => Do::Skip(-1), NEXT => Do::Skip(1), _ => Do::Nothing };
            }
            Page::Songs => match code {
                ESC if self.find.on && !self.find.home => { self.find = Find::default(); return Do::Nothing; }
                ESC => { self.menu(); return Do::Nothing; }
                38 => { self.go(Page::Player); return Do::Nothing; }
                SEARCH => { self.out = false; self.find.on = true; return Do::Find; }
                ENTER if self.out => { self.menu(); return Do::Nothing; }
                ENTER => { self.go(Page::Player); return Do::Pick(self.song); }
                // the way back is the row above the first song
                _ if tall => { let from = if self.out { 0 } else { self.song + 1 }; let to = turn(from, now.songs + 1); self.step(from, to); self.out = to == 0; if to > 0 { self.song = to - 1; } return Do::Nothing; }
                _ if wide => { if held { return Do::Nothing; } self.out = false; self.song = 0; self.moved = 0.0; return Do::Sort(way); }
                _ => {}
            },
            Page::Settings => match code {
                ESC => { self.back(); return Do::Nothing; }
                19 => { let p = self.pick(); if p == SIZE { self.moved = 0.0; return Do::Size(0); } if p == Id::Bright as usize { now.set.put(p, now.bright); } else { now.set.reset(p); } self.moved = 0.0; return Do::Nothing; }
                _ if way != 0 => {
                    let (r, p) = (tab_rows(self.tab), self.pick());
                    if TABS[self.tab] == "EQ" {
                        // the preset lies flat above the bands: left from the first band goes back to it
                        if p == r.start { if wide { now.set.step(p, way); } else { self.put(r.start + 1); } }
                        else if wide { let to = (p as i32 + way).min(r.end as i32 - 1) as usize; self.put(to); self.step(p, to); } else { now.set.step(p, -way); self.moved = 0.0; }
                    } else if tall { let to = next(self.tab, p, way); self.put(to); self.step(p, to); } else if unused(now.mind, now.mode, p).is_some() { return Do::Nothing; } else if p == SIZE { self.moved = 0.0; return Do::Size(way); } else { now.set.step(p, way); self.moved = 0.0; }
                    return Do::Nothing;
                }
                _ => {}
            },
            Page::Endless => {
                let n = mind::PROGRAMS.len(); self.slide.hush();
                match code {
                    ESC | 50 => { self.back(); return Do::Nothing; }
                    ENTER => return if self.row >= n {
                        // on the sliders: the own mix, if no preset is on
                        match now.mind.on() { Some(mind::OWN) => Do::Songs, None if !now.mind.empty() => Do::Mind(mind::OWN), None => { self.slide.tell(); Do::Nothing } _ => Do::Nothing }
                    } else { self.slide.start(now.mind); if now.mind.on() == Some(self.row) { Do::Songs } else { Do::Mind(self.row) } },
                    19 => { self.slide.start(now.mind); now.mind.reset(); self.moved = 0.0; return Do::Nothing; }
                    // the programs are the first line, the sliders lie below it
                    _ if wide => { if self.row < n { let to = (self.row as i32 + way).clamp(0, n as i32 - 1) as usize; self.step(self.row, to); self.row = to; } else { if silent(now.mind, line(self.row)).is_none() { now.mind.step(line(self.row), way); self.moved = 0.0; } } return Do::Nothing; }
                    _ if tall => {
                        let to = if self.row < n { if way < 0 { return Do::Nothing; } self.card = self.row; n } else if self.row == n && way < 0 { self.card } else { (self.row as i32 + way).min(mind::ROWS as i32 - 1) as usize };
                        if self.row < n || to < n { self.moved = 0.0; } else { self.step(self.row, to); } self.row = to; return Do::Nothing;
                    }
                    _ => {}
                }
            }
            Page::Help => match code { ESC => { self.back(); return Do::Nothing; } ENTER => return Do::Intro, _ => {} },
            Page::Credits => match code { ESC => { self.back(); return Do::Nothing; } ENTER => { if !held { self.coin = !self.coin; } return Do::Nothing; } _ => {} },
            Page::Menu => match code {
                ESC | LEFT => { if !held { self.leave(); } return Do::Nothing; }
                ENTER | RIGHT => {
                    if held { return Do::Nothing; }
                    if self.folder == SHELF { if self.wheel == now.shelves.list.len() { self.leave(); return Do::Nothing; } self.shelf = self.wheel; self.open(Page::Songs); return Do::Shelf; }
                    match MENUS[self.folder][self.wheel].1 {
                        To::Folder(f) => self.shift(f, if f == SHELF { self.shelf } else { 0 }), To::Back => self.leave(),
                        To::Tab(t) => { self.tab = t; self.open(Page::Settings); }
                        To::Page(p) => self.open(p),
                    }
                    return Do::Nothing;
                }
                SEARCH if self.folder == SHELF => { self.shelf = 0; self.open(Page::Songs); (self.find.on, self.find.home) = (true, true); return Do::Shelf; }
                _ if tall => { self.wheel = turn(self.wheel, self.size(now)); self.turn = (self.turn + way as f32).clamp(-1.6, 1.6); return Do::Nothing; }
                _ => {}
            },
            Page::Player => match code {
                ESC => { self.hint = 0.0; return Do::Nothing; }
                ENTER => return Do::Play,
                // V does the same as B, its neighbour: a worn key must not cost the looks
                47 | 48 if now.spins => return Do::Nothing,
                47 | 48 => { let i = LOOKS.iter().position(|l| *l == self.look).unwrap_or(0); self.look = LOOKS[(i + 1) % 3]; self.dial = Dial::default(); return Do::Nothing; }
                _ if raw == 25 => return if now.deck && now.mind.on().is_none() { Do::Dj } else { Do::Nothing },
                _ if raw == 49 => return if held || now.mind.on().is_some() { Do::Nothing } else { Do::Preset },
                34 => return if held { Do::Nothing } else { Do::Sleep },
                19 if now.mind.on().is_none() => return Do::Repeat, 36 if now.mind.on().is_none() => return Do::Shuffle,
                _ if tall => return Do::Volume(-way), _ if wide => return Do::Seek(way * 10),
                _ => {}
            },
        }
        match code {
            38 => { self.shelf = now.shelf; self.open(Page::Songs); Do::Shelf }
            50 => { self.open(Page::Endless); Do::Nothing }
            SPACE => Do::Play, BACK => Do::Skip(-1), NEXT => Do::Skip(1),
            // the cards of 3D SOUND carry the numbers 1 to 3 themselves
            2..=4 if self.page == Page::Settings && TABS[self.tab] == "3D" => Do::Mode(code as usize - 2),
            _ => Do::Nothing,
        }
    }
    /// The typed song: in a list the pick goes there, on the player it is played. `stand`: nobody pressed ENTER, so the number is seen a moment longer.
    fn dialed(&mut self, stand: bool) -> Do {
        let v = self.dial.value(); self.dial.close(stand && v > 0); if v == 0 { return Do::Nothing; } if self.page != Page::Songs { return Do::Jump(v - 1); }
        self.step(if self.out { 0 } else { self.song + 1 }, v); (self.out, self.song) = (false, v - 1); Do::Nothing
    }
    pub fn save(&self) -> String { format!("{:?} {} {}", self.look, self.tab, self.test) }
    pub fn load(&mut self, t: &str) {
        let mut w = t.split(' ');
        if let Some(l) = w.next().and_then(|n| LOOKS.into_iter().find(|l| format!("{l:?}") == n)) { self.look = l; }
        let mut n = |m: usize| w.next().and_then(|v| v.parse::<usize>().ok()).filter(|v| *v < m).unwrap_or(0);
        (self.tab, self.test) = (n(TABS.len()), n(TESTS.len()));
    }
}
/// Where a page lies around the player: songs left, settings right, ENDLESS below, the tests and the help above.
fn place(p: Page) -> (i32, i32) { match p { Page::Menu | Page::Player => (0, 0), Page::Songs => (-1, 0), Page::Settings => (1, 0), Page::Endless => (0, 1), Page::Tests | Page::Help | Page::Credits => (0, -1) } }
/// The way from one page to the next.
pub fn way(from: Page, to: Page) -> (i32, i32) {
    // what the menu opens comes from the right, where its names are
    if from == Page::Menu { return (1, 0); } if to == Page::Menu { return (-1, 0); }
    let (a, b) = (place(from), place(to)); if to == Page::Player { (-a.0, -a.1) } else { b } }
