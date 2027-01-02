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
pub enum Page { Player, Menu, Songs, /** A name for a playlist is typed. */ Name, /** Internet radio. */ Radio, /** The correction for the user's headphones. */ Phones, /** One is made by listening. */ Ear, Settings, /** The buttons of a headset are shown to the app. */ Headset, Tests, Endless, Help, /** Songs that belong to another user, and how to get them back. */ Locked, Credits }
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
    /// DEL on the player: the window with the playlists, if the song that plays can be in one. The song of that window into
    /// or out of this playlist.
    Window, Into(usize),
    /// The song at this place leaves the open playlist; while songs are added: it comes into that playlist, or leaves it.
    Out(usize), Put(usize),
    /// The typed name is good, `naming` says what for. The playlist goes, its songs stay on the card.
    Named, Delete(usize),
    /// Start a sound test (again); stop it; "I hear it"; a higher or lower tone.
    /// The song at this place of the folder it plays from, from 0.
    Jump(usize),
    Test(usize), Stop, Heard, Tone(i32),
    /// Start a program of ENDLESS, or go back to the songs.
    Mind(usize), Songs,
    /// A key in the search of the radio, which knows its stations itself; and one in its list: 28 play, 14 save, 34 search, 1 back, 103 up, 108 down.
    Tune(u16), Station(u16),
    /// A key on the page of the headphones, which knows them itself: the same numbers, and 105 and 106 a page up and down.
    Phones(u16),
    Ear(u16),
    /// The button that the setup of the headset asks for is not there; or it is done.
    Headset,
    /// Show the intro of the very first start once more.
    Intro }
/// What the keys need to know.
pub struct Now<'a> { /** There is a motion sensor for the turntable. */ pub deck: bool, /** It is on: the record stands there instead of the look. */ pub spins: bool, pub set: &'a Sets, pub mind: &'a mind::Mix, /** How many songs the list has. */ pub songs: usize, /** And how many the folder that plays. */ pub queue: usize, pub shelves: &'a Shelves, /** The playing song's folder. */ pub shelf: usize,
    /// A test sounds; the hearing test shows its result.
    pub test: bool, pub done: bool, /** The 3D sound: off, Room, Spin. */ pub mode: usize, /** The brightness from before the app was opened: R goes back to it. */ pub bright: i32 }
pub const LOOKS: [Look; 4] = [Look::Ring, Look::Disc, Look::Lines, Look::Cover];
/// Where an entry of the menu leads.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum To { Page(Page), /** A page of settings, by its tab. */ Tab(usize), /** Another set of names, by its place in MENUS, or SHELF, or LISTS. */ Folder(usize), Back }
/// The folders of the songs are the third set of names. They are not in MENUS, as each user has his own.
pub const SHELF: usize = 2;
/// The playlists are the fourth, one step further in: the second name among the folders leads there.
pub const LISTS: usize = 3;
/// What a name is typed for.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Why { New, /** A new playlist that gets this song at once. */ Song(u32), /** Another name for this playlist. */ Rename(usize) }
pub struct Naming { pub words: String, pub why: Why, /** Why the name can't be taken, or empty. */ pub wrong: &'static str }
/// The window over the player: the song it was opened for, also when another one plays by now, and the picked playlist. The
/// place behind the last one is a new playlist.
pub struct Window { pub song: u32, pub pick: usize }
/// How long a question waits for the second press, and how long it is said what happened, in seconds.
const ASK: f32 = 4.0;
const SAY: f32 = 2.5;
/// Opens the search in the songs: G.
const SEARCH: u16 = 34;
/// The main menu and its folders. BACK stands last, and as the wheel has no end that is right above the first name.
pub const MENUS: [&[(&str, To)]; 2] = [
    &[("SONGS", To::Folder(SHELF)), ("ENDLESS", To::Page(Page::Endless)), ("RADIO", To::Page(Page::Radio)), ("AUDIO", To::Folder(1)), (NAMES[6], To::Tab(6)), ("HELP", To::Page(Page::Help)), ("CREDITS", To::Page(Page::Credits))],
    &[(NAMES[1], To::Tab(1)), (NAMES[0], To::Tab(0)), (NAMES[2], To::Tab(2)), (NAMES[3], To::Tab(3)), (NAMES[5], To::Tab(5)), (NAMES[4], To::Tab(4)), ("HEADPHONES", To::Page(Page::Phones)), (NAMES[7], To::Tab(7)), ("SOUND TESTS", To::Page(Page::Tests)), ("BACK", To::Back)]];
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
    pub look: Look, pub tab: usize, /** The picked setting of each tab, by its number. */ picks: [usize; TABS.len()], pub song: usize, /** The folder in the list of songs, 0 for all of them. */ pub shelf: usize, /** The number that is being typed. */ pub dial: Dial, /** On the row above the songs, which leads back to the folders. */ out: bool, pub find: Find, /** The search of the radio is open; its list shows what one found. */ pub tune: bool, pub found: bool, pub test: usize, pub row: usize, /** The program picked last on ENDLESS, and its sliders on their way. */ card: usize, pub slide: Slide,
    /// The light is off. The app switches it.
    pub dark: bool,
    /** Seconds since the app started, since something was picked, since any key. */ pub born: f32, moved: f32, idle: f32,
    /// How long Esc has been down, how long ago the hint about it came, and which way the pick went: -1, 0 or 1.
    esc: Option<f32>, hint: f32, way: i32,
    /// How many shelves are folders, all songs among them: the playlists come behind. The playlist, as a shelf, that songs are added to.
    folders: usize, pub adding: Option<usize>, pub naming: Naming, pub window: Option<Window>,
    /// Backspace was pressed once, on this place; what just happened. And for how long both have been there.
    ask: Option<(usize, f32)>, said: Option<(String, f32)> }
impl Default for Nav { fn default() -> Nav { Nav { tune: false, found: false, coin: false, page: Page::Player, wheel: 0, turn: 0.0, folder: 0, gone: None, inner: false, tabbed: None, look: Look::Ring, tab: 0, picks: std::array::from_fn(|t| tab_rows(t).start), song: 0, shelf: 0, dial: Dial::default(), out: false, find: Find::default(), test: 0, row: 0, card: 0, slide: Slide::default(), dark: false, born: 0.0, moved: 9.0, idle: 0.0, esc: None, hint: 9.0, way: 0, folders: 1, adding: None, naming: Naming { words: String::new(), why: Why::New, wrong: "" }, window: None, ask: None, said: None } } }
impl Nav {
    /// The number of the picked setting.
    pub fn pick(&self) -> usize { self.picks[self.tab] }
    pub fn ink(&self, s: &Sets) -> Ink { Ink { accent: ACCENTS[s.get(Id::Accent) as usize % ACCENTS.len()].1, part: (1.0 - self.moved / PART).max(0.0), way: self.way } }
    /// Esc is down.
    pub fn leaving(&self) -> bool { self.esc.is_some() }
    /// The keys held now are let go somewhere else.
    pub fn forget(&mut self) { (self.esc, self.tabbed) = (None, None); }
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
        if let Some(a) = &mut self.ask { a.1 += dt; } self.ask = self.ask.filter(|a| a.1 < ASK); if let Some(s) = &mut self.said { s.1 += dt; if s.1 >= SAY { self.said = None; } }
        self.turn *= (-22.0 * dt).exp(); if self.turn.abs() < 0.02 { self.turn = 0.0; }
        let wait = [0.0, 15.0, 30.0, 60.0, 300.0][s.get(Id::Dark) as usize % 5];
        if wait > 0.0 && self.idle >= wait { self.dark = true; }
    }
    /// A number that changes with everything a key can change here.
    pub fn print(&self) -> u64 {
        use std::hash::{Hash, Hasher}; let mut h = std::hash::DefaultHasher::new();
        format!("{:?}", (self.page, self.folder, self.wheel, self.shelf, self.song, self.tab, self.look, self.test, self.dark, (self.out, self.coin), self.picks)).hash(&mut h); (self.row, self.card, self.dial.text(), self.dial.open(), self.find.on, self.find.pick, (self.hint == 0.0, self.esc.is_some(), self.tabbed.is_some()), (self.window.as_ref().map(|w| w.pick), self.adding, self.ask.map(|a| a.0), &self.naming.words, self.naming.wrong)).hash(&mut h); h.finish()
    }
    pub fn go(&mut self, p: Page) { self.coin = false; self.find = Find::default(); (self.out, self.tune) = (false, false); (self.window, self.adding, self.ask, self.said) = (None, None, None, None); if self.page != p { self.page = p; self.moved = 9.0; self.dial = Dial::default(); } self.inner = false; self.turn = 0.0; self.gone = None; }
    /// One step back: to the menu if the page came from there, or else to the player.
    fn back(&mut self) { if self.inner { self.menu(); } else { self.go(Page::Player); } }
    /// To the setup of the headset or back from it: the settings stay as they were.
    pub fn beside(&mut self, p: Page) { let inner = self.inner; self.go(p); self.inner = inner; }
    /// The menu stands at the page that was open. From the player it is the main menu, where it was last.
    fn menu(&mut self) {
        if self.page == Page::Songs { if let Some(s) = self.adding { self.shelf = s; } if !(self.find.on && self.find.home) { (self.folder, self.wheel) = self.seat(self.shelf); } return self.go(Page::Menu); }
        let to = if matches!(self.page, Page::Settings | Page::Headset) { To::Tab(self.tab) } else if self.page == Page::Ear { To::Page(Page::Phones) } else { To::Page(self.page) };
        if let Some((f, i)) = find(to) { (self.folder, self.wheel) = (f, i); } else if self.folder > 0 { (self.folder, self.wheel) = (0, self.above()); } self.go(Page::Menu);
    }
    /// The place of the open folder in the main menu.
    fn above(&self) -> usize { find(To::Folder(if self.folder == LISTS { SHELF } else { self.folder })).map_or(0, |p| p.1) }
    /// Where a shelf stands in the menu: the set of names and the place in it. The entry of the playlists stands behind all songs.
    fn seat(&self, shelf: usize) -> (usize, usize) { if shelf >= self.folders { (LISTS, shelf - self.folders) } else { (SHELF, shelf + (shelf > 0) as usize) } }
    /// Other names on the wheel; the present ones leave.
    fn shift(&mut self, folder: usize, wheel: usize) { self.gone = Some((self.folder, self.wheel, if folder > 0 && self.folder != LISTS { 1 } else { -1 }, 0.0)); (self.folder, self.wheel, self.turn) = (folder, wheel, 0.0); }
    /// One step up in the menu: out of the folder, or to the player.
    fn leave(&mut self) { if self.folder == LISTS { self.shift(SHELF, 1); } else if self.folder > 0 { self.shift(0, self.above()); } else { self.go(Page::Player); } }
    /// The name of the open folder, empty in the main menu.
    pub fn place(&self) -> &'static str { if self.folder == LISTS { "PLAYLISTS" } else if self.folder > 0 { MENUS[0][self.above()].0 } else { "" } }
    /// Where Esc leads from a page of settings, as a word for its title.
    pub fn outer(&self) -> &'static str { match find(To::Tab(self.tab)) { Some((1, _)) => "audio", _ => "menu" } }
    /// The menu as ui.rs draws it.
    pub fn wheel(&self, come: f32, time: (u8, u8), power: Option<(u8, bool)>, run: u8, shelves: &Shelves, shelf: Option<usize>) -> ui::Menu {
        let plain = |t: &str| ui::Name { text: t.into(), songs: None, plays: false };
        let lists = || ui::Name { text: "PLAYLISTS".into(), songs: Some((shelves.lists.len(), "playlist")), plays: shelf.is_some_and(|s| shelves.playlist(s).is_some()) };
        let names = |f: usize| if f == SHELF { let mut v: Vec<ui::Name> = shelves.list.iter().enumerate().map(|(i, e)| ui::Name { text: F.clean(&e.0).to_uppercase(), songs: Some((e.1, "song")), plays: shelf == Some(i) }).chain([plain("BACK")]).collect(); v.insert(1, lists()); v }
            else if f == LISTS { shelves.lists.iter().enumerate().map(|(k, e)| ui::Name { text: crate::lists::label(&e.0[1..]), songs: Some((e.1.len(), "song")), plays: shelf == Some(shelves.shelf(k)) }).chain([plain("NEW PLAYLIST"), plain("BACK")]).collect() } else { MENUS[f].iter().map(|e| plain(e.0)).collect() };
        let keys: &[_] = if self.folder == LISTS && self.wheel < shelves.lists.len() { &[("DEL", "delete"), ("R", "rename"), ("G", "find")] } else if matches!(self.folder, SHELF | LISTS) { &[("", ""), ("", ""), ("G", "find")] } else { &[] };
        ui::Menu { keys, names: names(self.folder), pick: self.wheel, turn: self.turn, come, folder: self.place(), gone: self.gone.map(|(f, i, w, t)| (names(f), i, w, t)), time, power, run }
    }
    /// How many names the wheel has.
    fn size(&self, now: &Now) -> usize { if self.folder == SHELF { now.shelves.list.len() + 2 } else if self.folder == LISTS { now.shelves.lists.len() + 2 } else { MENUS[self.folder].len() } }
    /// Letters go into the search, so no key does its usual job.
    pub fn typing(&self) -> bool { match self.page { Page::Songs => self.find.on, Page::Radio | Page::Phones => self.tune, p => p == Page::Name } }
    /// The place in the list of the picked song. None: the search finds nothing, or the way back is picked.
    pub fn at(&self) -> Option<usize> { if self.find.on { self.find.at() } else { (!self.out).then_some(self.song) } }
    /// The row ".." is picked: the way back to the folders. It is none of the songs.
    pub fn out(&self) -> bool { self.out }
    /// The folders or playlists are others now: `to` gives the new number of an old shelf, 0 if it is gone.
    pub fn reshelve(&mut self, old: &Shelves, new: &Shelves, to: impl Fn(usize) -> usize) {
        self.shelf = to(self.shelf); self.adding = self.adding.map(&to).filter(|s| new.playlist(*s).is_some()); self.folders = new.list.len(); self.gone = None;
        // the entries that are no shelf stay what they are; in the place of a playlist that is gone comes the next one
        if self.folder == SHELF && self.wheel > 1 { self.wheel = if self.wheel > old.list.len() { new.list.len() + 1 } else { self.seat(to(self.wheel - 1)).1 }; }
        if self.folder == LISTS { let (n, m) = (old.lists.len(), new.lists.len()); self.wheel = if self.wheel >= n { self.wheel - n + m } else { new.playlist(to(old.shelf(self.wheel))).unwrap_or(self.wheel.min(m)) }; }
    }
    /// The list of songs is another one, n long. Without a song only the way back can be picked.
    pub fn settle(&mut self, n: usize) { self.song = self.song.min(n.max(1) - 1); if n == 0 && !self.find.on { self.out = true; } }
    /// Says for a moment what happened, on the page of songs and in the window over the player.
    pub fn say(&mut self, t: String) { self.said = Some((t, 0.0)); }
    pub fn said(&self) -> Option<&str> { if self.page == Page::Songs && self.ask.is_some() { Some("DEL again = take it out") } else { self.said.as_ref().map(|s| s.0.as_str()) } }
    /// The playlist in the menu that goes if Backspace is pressed again.
    pub fn asks(&self) -> Option<usize> { self.ask.filter(|_| self.page == Page::Menu).map(|a| a.0) }
    /// The window over the player for this song. Without any playlist the first one gets its name at once.
    pub fn over(&mut self, song: u32, lists: usize) { if lists == 0 { self.name(Why::Song(song), String::new()); } else { self.moved = 9.0; self.window = Some(Window { song, pick: 0 }); } }
    fn name(&mut self, why: Why, words: String) { self.go(Page::Name); self.naming = Naming { words, why, wrong: "" }; }
    /// No name after all.
    fn unname(&mut self) { if matches!(self.naming.why, Why::Song(_)) { self.go(Page::Player); } else { self.go(Page::Menu); } }
    /// A key while a name is typed.
    fn letter(&mut self, raw: u16, held: bool, now: &Now) -> Do {
        let n = &mut self.naming;
        match raw {
            14 => { n.words.pop(); n.wrong = ""; }
            28 | 96 if !held => match now.shelves.fits(&n.words, if let Why::Rename(k) = n.why { Some(k) } else { None }) {
                Err(e) => n.wrong = e,
                // a new playlist opens, so that songs can be added
                Ok(t) => { n.words = t; match n.why { Why::New => { self.go(Page::Songs); self.inner = true; } _ => self.unname() } return Do::Named; }
            },
            _ if !held => if let Some(c) = crate::keys::typed(raw).filter(|c| n.words.chars().count() < crate::lists::LONG && (*c != ' ' || !n.words.is_empty() && !n.words.ends_with(' '))) { n.words.push(c); n.wrong = ""; },
            _ => {}
        }
        Do::Nothing
    }
    /// A key while the window is open. None: the key does its usual work, playing and pages go on.
    fn windowed(&mut self, code: u16, raw: u16, held: bool, now: &Now) -> Option<Do> {
        let (w, n) = (self.window.as_mut()?, now.shelves.lists.len());
        match code {
            103 | 108 => { let (from, to) = (w.pick, (w.pick as i32 + if code == 103 { -1 } else { 1 }).rem_euclid(n as i32 + 1) as usize); w.pick = to; self.said = None; self.step(from, to); }
            28 if held => {}
            28 if w.pick >= n => { let s = w.song; self.name(Why::Song(s), String::new()); }
            28 => return Some(Do::Into(w.pick)),
            _ if matches!(raw, 25 | 49) => {}
            // play, songs, sound, light and the pages
            57 | 25 | 49 | 900..=907 | 15 | 20 | 24 | 38 | 50 => return None,
            _ => {}
        }
        Some(Do::Nothing)
    }
    /// A page by its own key: from the menu it is as if it was picked there.
    fn open(&mut self, p: Page) { let from = self.page == Page::Menu; self.go(p); self.inner = from; }
    /// The pick goes from one place to another: the box glides to the next one, and jumps over the ends.
    fn step(&mut self, from: usize, to: usize) { self.moved = 0.0; self.way = match to as i32 - from as i32 { d @ (-1 | 1) => d, _ => 0 }; }
    fn put(&mut self, n: usize) { self.picks[self.tab] = n; self.moved = 0.0; }
    /// `held`: the key repeats by itself.
    pub fn key(&mut self, code: u16, held: bool, now: &Now) -> Do {
        // Esc counts when it is let go: held down, it closes the app
        if code == 1 && !self.dark { self.idle = 0.0; if !held { if self.dial.on { self.dial.close(false); } else if self.window.take().is_none() && self.ask.take().is_none() { self.esc = Some(0.0); } } return Do::Nothing; }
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
        let raw = code; self.folders = now.shelves.list.len();
        // what is printed on the keys, without Fn; and with Fn where the launcher doesn't do it itself (113-115, 224, 225)
        let code = match code { 96 => ENTER, 33 => UP, 44 => LEFT, 45 => DOWN, 46 => RIGHT, 16 | 164 => SPACE, 17 | 165 => BACK, 18 | 163 => NEXT, 30 => MUTE, 31 => QUIET, 32 => LOUD, 22 => DARKER, 23 => BRIGHTER, 37 | 102 => HOME, 35 | 138 => HELP, c => c };
        self.idle = 0.0;
        // play, back, next and volume work in the dark; any other key only brings the light back
        if self.dark { self.dark = false; if matches!(raw, 25 | 49) || self.page != Page::Player || self.window.is_some() || !matches!(code, SPACE | BACK | NEXT | UP | DOWN | MUTE | QUIET | LOUD) { return Do::Nothing; } }
        // A and B are heard, so A mutes nothing here; play, volume and light stay what they are
        if self.page == Page::Ear { match raw {
            ESC => { self.beside(Page::Phones); return Do::Nothing; }
            28 | 96 | 14 | 19 | 30 | 48 | 44 | 46 | 49 | 105 | 106 => return if held { Do::Nothing } else { self.moved = 0.0; Do::Ear(raw) },
            103 | 108 | 33 | 45 => return Do::Nothing,
            _ => {}
        } }
        if self.typing() && !matches!(code, ESC | TAB) {
            if self.page == Page::Name { return self.letter(raw, held, now); }
            if self.page == Page::Phones {
                // it finds while letters are typed, so the arrows already pick
                if held && !matches!(raw, 14 | 103 | 108) || raw == 0 { return Do::Nothing; } self.moved = if matches!(raw, 103 | 108) { 0.0 } else { 9.0 }; self.tune = !matches!(raw, 28 | 96); return Do::Phones(raw);
            }
            if self.page == Page::Radio {
                if held && raw != 14 || raw == 0 { return Do::Nothing; } self.moved = 9.0;
                // Enter searches; an arrow goes back into the list
                self.tune = !matches!(raw, 28 | 96 | 103 | 108); return if matches!(raw, 103 | 108) { self.moved = 0.0; Do::Station(raw) } else { Do::Tune(raw) };
            }
            match raw {
                103 | 108 => { let (from, by) = (self.find.pick, if raw == 103 { -1 } else { 1 }); self.find.go(by); self.step(from, self.find.pick); }
                28 | 96 if !held => if let Some(i) = self.find.at() { if self.adding.is_some() { return Do::Put(i); } self.go(Page::Player); return Do::Pick(i); },
                14 => { self.find.key(None, self.song); self.moved = 9.0; }
                _ if !held => if let Some(c) = crate::keys::typed(raw) { self.find.key(Some(c), self.song); self.moved = 9.0; },
                _ => {}
            }
            return Do::Nothing;
        }
        // digits are the number of a song where its place is shown; any other key closes the window and does its work
        if code == DUE { return if self.dial.due() { self.dialed(true) } else { Do::Nothing }; }
        if let Some(d) = self.windowed(code, raw, held, now) { return d; }
        // a question is over with the next key; ENTER is no answer to it
        let asked = if code == 0 { None } else { self.ask.take().map(|a| a.0) }; if asked.is_some() && code == ENTER { return Do::Nothing; }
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
            TAB if self.page == Page::Name => { self.unname(); return Do::Nothing; }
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
            Page::Name => { if code == ESC { self.unname(); } return Do::Nothing; }
            Page::Radio => match code {
                ESC if self.tune => { self.tune = false; return Do::Tune(ESC); }
                ESC if self.found => { self.moved = 9.0; return Do::Station(ESC); }
                ESC => { self.back(); return Do::Nothing; }
                SEARCH => { (self.tune, self.moved) = (true, 9.0); return Do::Station(SEARCH); }
                ENTER | 14 => return Do::Station(code),
                _ if tall => { self.moved = 0.0; return Do::Station(code); }
                _ if wide => return Do::Nothing,
                _ => {}
            },
            Page::Phones => match code {
                ESC if self.tune || self.found => { (self.tune, self.moved) = (false, 9.0); return Do::Phones(ESC); }
                ESC => { self.back(); return Do::Nothing; }
                SEARCH => { (self.tune, self.moved) = (true, 9.0); return Do::Phones(SEARCH); }
                ENTER => return if held { Do::Nothing } else { Do::Phones(ENTER) },
                _ if raw == 18 => return if held { Do::Nothing } else { Do::Phones(raw) },
                _ if tall || wide => { self.moved = if tall { 0.0 } else { 9.0 }; return Do::Phones(code); }
                _ => {}
            },
            Page::Ear => {}
            Page::Songs => match code {
                // back from all songs to the playlist they were added to
                ESC if self.adding.is_some() => { self.shelf = self.adding.take().unwrap_or(0); self.find = Find::default(); return Do::Shelf; }
                ESC if self.find.on && !self.find.home => { self.find = Find::default(); return Do::Nothing; }
                ESC => { self.menu(); return Do::Nothing; }
                38 => { self.go(Page::Player); return Do::Nothing; }
                // V does the same as B here too
                47 | 48 if now.shelves.playlist(self.shelf).is_some() => { (self.adding, self.shelf, self.out, self.find.on) = (Some(self.shelf), 0, false, true); self.moved = 9.0; return Do::Shelf; }
                14 if now.shelves.playlist(self.shelf).is_some() && !self.out && now.songs > 0 => { if asked == Some(self.song) { return Do::Out(self.song); } self.ask = Some((self.song, 0.0)); return Do::Nothing; }
                SEARCH => { self.out = false; self.find.on = true; return Do::Find; }
                ENTER if self.out || now.songs == 0 => { self.menu(); return Do::Nothing; }
                ENTER => { self.go(Page::Player); return Do::Pick(self.song); }
                // the way back is the row above the first song
                _ if tall => { let from = if self.out { 0 } else { self.song + 1 }; let to = turn(from, now.songs + 1); self.step(from, to); self.out = to == 0; if to > 0 { self.song = to - 1; } return Do::Nothing; }
                _ if wide => { if held || now.songs == 0 { return Do::Nothing; } self.out = false; self.song = 0; self.moved = 0.0; return Do::Sort(way); }
                _ => {}
            },
            Page::Headset => return match code { ESC => { self.beside(Page::Settings); Do::Nothing } ENTER => Do::Headset, _ => Do::Nothing },
            Page::Settings => match code {
                ENTER if self.pick() == Id::Wire as usize => { self.beside(Page::Headset); return Do::Nothing; }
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
            Page::Locked => if matches!(code, ESC | ENTER) { self.back(); return Do::Nothing; },
            Page::Credits => match code { ESC => { self.back(); return Do::Nothing; } ENTER => { if !held { self.coin = !self.coin; } return Do::Nothing; } _ => {} },
            Page::Menu => match code {
                ESC | LEFT => { if !held { self.leave(); } return Do::Nothing; }
                ENTER | RIGHT => {
                    if held { return Do::Nothing; }
                    let (all, lists) = (now.shelves.list.len(), now.shelves.lists.len());
                    if self.folder == SHELF { match self.wheel { w if w == all + 1 => self.leave(), 1 => self.shift(LISTS, self.shelf.checked_sub(all).filter(|k| *k < lists).unwrap_or(0)), w => { self.shelf = w - (w > 1) as usize; self.open(Page::Songs); return Do::Shelf; } } return Do::Nothing; }
                    if self.folder == LISTS { match self.wheel { w if w > lists => self.leave(), w if w == lists => self.name(Why::New, String::new()), w => { self.shelf = all + w; self.open(Page::Songs); return Do::Shelf; } } return Do::Nothing; }
                    match MENUS[self.folder][self.wheel].1 {
                        To::Folder(f) => self.shift(f, if f == SHELF { match self.seat(self.shelf) { (LISTS, _) => 1, (_, w) => w } } else { 0 }), To::Back => self.leave(),
                        To::Tab(t) => { self.tab = t; self.open(Page::Settings); }
                        To::Page(p) => self.open(p),
                    }
                    return Do::Nothing;
                }
                14 if self.folder == LISTS && self.wheel < now.shelves.lists.len() => { if asked == Some(self.wheel) { return Do::Delete(self.wheel); } self.ask = Some((self.wheel, 0.0)); return Do::Nothing; }
                19 if self.folder == LISTS && self.wheel < now.shelves.lists.len() => { let t = now.shelves.lists[self.wheel].0[1..].to_string(); self.name(Why::Rename(self.wheel), t); return Do::Nothing; }
                SEARCH if matches!(self.folder, SHELF | LISTS) => { self.shelf = 0; self.open(Page::Songs); (self.find.on, self.find.home) = (true, true); return Do::Shelf; }
                _ if tall => { self.wheel = turn(self.wheel, self.size(now)); self.turn = (self.turn + way as f32).clamp(-1.6, 1.6); return Do::Nothing; }
                _ => {}
            },
            Page::Player => match code {
                ESC => { self.hint = 0.0; return Do::Nothing; }
                ENTER => return if held { Do::Nothing } else { Do::Play },
                14 => return if held { Do::Nothing } else { Do::Window },
                // V does the same as B, its neighbour: a worn key must not cost the looks
                47 | 48 if now.spins => return Do::Nothing,
                47 | 48 => { let i = LOOKS.iter().position(|l| *l == self.look).unwrap_or(0); self.look = LOOKS[(i + 1) % LOOKS.len()]; self.dial = Dial::default(); return Do::Nothing; }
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
fn place(p: Page) -> (i32, i32) { match p { Page::Name | Page::Radio => (0, 1), Page::Phones => (1, 0), Page::Ear => (2, 0), Page::Menu | Page::Player => (0, 0), Page::Songs => (-1, 0), Page::Settings => (1, 0), Page::Headset => (2, 0), Page::Endless => (0, 1), Page::Tests | Page::Help | Page::Locked | Page::Credits => (0, -1) } }
/// The way from one page to the next.
pub fn way(from: Page, to: Page) -> (i32, i32) {
    // what the menu opens comes from the right, where its names are
    if from == Page::Menu { return (1, 0); } if to == Page::Menu { return (-1, 0); }
    let (a, b) = (place(from), place(to)); if to == Page::Player { (-a.0, -a.1) } else { b } }

#[cfg(test)]
mod tests {
    use super::*;
    /// A small app around the keys: folders b (songs 0, 1, 3) and a (2), song 4 in none, and the playlists p (3, 0) and q (none).
    struct App { n: Nav, set: Sets, mix: mind::Mix, s: Shelves, songs: usize, song: usize }
    impl App {
        fn new(from: &str) -> App { let s = Shelves::new(&["b", "b", "a", "b", ""], "").with(vec![("/p".into(), vec![3, 0]), ("/q".into(), vec![])], vec![], from); App { n: Nav { shelf: s.from, ..Nav::default() }, set: Sets::default(), mix: mind::Mix::default(), s, songs: 5, song: 0 } }
        fn with<T>(&mut self, f: impl Fn(&mut Nav, &Now) -> T) -> T { let now = Now { deck: true, spins: false, set: &self.set, mind: &self.mix, songs: self.songs, queue: 5, shelves: &self.s, shelf: self.s.on(self.song), test: false, done: false, mode: 0, bright: 75 }; f(&mut self.n, &now) }
        fn key(&mut self, code: u16) -> Do {
            let d = self.with(|n, now| { let d = n.key(code, false, now); let u = n.up(code, now); if u == Do::Nothing { d } else { u } });
            // what the app does about it
            if d == Do::Shelf { let l = self.list(); self.songs = l.len(); self.n.song = l.iter().position(|s| *s as usize == self.song).unwrap_or(0); self.n.settle(self.songs); if self.n.find.on { self.fill(); } } if d == Do::Find { self.fill(); } d
        }
        fn list(&self) -> Vec<u32> { let all = (0..5u32).collect::<Vec<_>>(); self.s.only(self.n.shelf, true, (all.clone(), all)).0 }
        fn fill(&mut self) { let l = self.list(); self.n.find.fill(l.iter().map(|s| crate::find::Entry::new(["zero", "one", "two", "three", "four"][*s as usize], "", "")).collect(), self.n.song); }
        fn keys(&mut self, k: &[u16]) -> Vec<Do> { k.iter().map(|k| self.key(*k)).collect() }
        fn at(&self) -> (Page, usize, usize) { (self.n.page, self.n.folder, self.n.wheel) }
        fn lists(&mut self, l: &[(&str, &[u32])], to: impl Fn(usize) -> usize) { let new = Shelves::new(&["b", "b", "a", "b", ""], "").with(l.iter().map(|l| (l.0.into(), l.1.to_vec())).collect(), vec![], ""); self.n.reshelve(&self.s, &new, to); self.s = new; }
    }
    const ENTER: u16 = 28; const DOWN: u16 = 45; const UP: u16 = 33; const LEFT: u16 = 44; const ESC: u16 = 1; const RUB: u16 = 14; const TAB: u16 = 15; const B: u16 = 48; const R: u16 = 19; const G: u16 = 34;
    #[test]
    fn the_playlists_are_one_step_behind_the_folders() {
        let mut a = App::new(""); a.keys(&[TAB, ENTER]); assert_eq!(a.at(), (Page::Menu, SHELF, 0)); a.key(DOWN); assert_eq!(a.key(ENTER), Do::Nothing); assert_eq!((a.at(), a.n.place()), ((Page::Menu, LISTS, 0), "PLAYLISTS"));
        // Esc, Left and BACK lead to the entry it came from, and from there to SONGS
        for k in [ESC, LEFT] { a.key(k); assert_eq!(a.at(), (Page::Menu, SHELF, 1)); a.key(ENTER); } a.key(UP); assert_eq!(a.n.wheel, 3); a.key(ENTER); assert_eq!(a.at(), (Page::Menu, SHELF, 1)); a.key(ESC); assert_eq!(a.at(), (Page::Menu, 0, 0));
        // names and signs: the playlist that plays, or the folder of the song
        let names = |a: &App, on: Option<usize>| a.n.wheel(1.0, (0, 0), None, 0, &a.s, on).names.into_iter().map(|n| (n.text, n.songs.map(|s| s.0), n.plays)).collect::<Vec<_>>(); let e = |t: &str, n: Option<usize>, p: bool| (t.to_string(), n, p);
        a.key(ENTER); a.n.wheel = 0; let list = a.s.shelf(0); assert_eq!(names(&a, Some(list)), [e("ALL SONGS", Some(5), false), e("PLAYLISTS", Some(2), true), e("B", Some(3), false), e("A", Some(1), false), e("BACK", None, false)]); assert_eq!(names(&a, Some(1))[1..3], [e("PLAYLISTS", Some(2), false), e("B", Some(3), true)]);
        a.keys(&[DOWN, ENTER]); assert_eq!(names(&a, Some(list)), [e("P", Some(2), true), e("Q", Some(0), false), e("NEW PLAYLIST", None, false), e("BACK", None, false)]);
        // into a playlist, and back to it; the folders are still behind
        assert_eq!(a.key(ENTER), Do::Shelf); assert_eq!((a.n.page, a.n.shelf, a.songs, a.n.song), (Page::Songs, 3 + 1 - 1, 2, 1)); a.key(ESC); assert_eq!(a.at(), (Page::Menu, LISTS, 0)); a.keys(&[ESC, DOWN]); assert_eq!(a.key(ENTER), Do::Shelf); assert_eq!((a.n.shelf, a.songs), (1, 3)); a.key(ESC); assert_eq!(a.at(), (Page::Menu, SHELF, 2));
        // all the way back from a list, with the row above its songs and with Tab
        a.keys(&[UP, ENTER, ENTER, UP, UP]); assert!(a.n.out()); a.key(ENTER); assert_eq!(a.at(), (Page::Menu, LISTS, 0)); a.keys(&[ENTER, TAB]); assert_eq!(a.at(), (Page::Menu, LISTS, 0));
        // G searches all songs and comes back to the same place; L opens the list that plays
        assert_eq!(a.key(G), Do::Shelf); assert!(a.n.typing() && a.n.shelf == 0); a.key(ESC); assert_eq!(a.at(), (Page::Menu, LISTS, 0)); let mut a = App::new("/p"); a.key(38); assert_eq!((a.n.page, a.n.shelf, a.n.song), (Page::Songs, 3, 1)); a.key(38); assert_eq!(a.n.page, Page::Player);
    }
    #[test]
    fn the_radio_page_is_a_list_with_a_search() {
        let mut a = App::new(""); a.keys(&[TAB, DOWN, DOWN]); assert_eq!(a.key(ENTER), Do::Nothing); assert!(a.n.page == Page::Radio && !a.n.typing());
        // in the list the keys do what they do everywhere, F and X move, Enter plays, DEL saves; held, only the way goes on
        assert_eq!(a.keys(&[33, 45, 103, 108, ENTER, RUB, 16, 18, 31, 30]), [Do::Station(103), Do::Station(108), Do::Station(103), Do::Station(108), Do::Station(28), Do::Station(14), Do::Play, Do::Skip(1), Do::Volume(-1), Do::Mute]);
        assert_eq!([ENTER, RUB, 108].map(|k| a.with(|n, now| n.key(k, true, now))), [Do::Nothing, Do::Nothing, Do::Station(108)]);
        // G opens the search: letters, digits and Space are typed, and no key does its usual work
        assert_eq!(a.key(G), Do::Station(G)); assert!(a.n.typing()); assert_eq!(a.keys(&[57, 16, 21, 24, 2, UP, RUB]), [57, 16, 21, 24, 2, UP, RUB].map(Do::Tune)); assert!(a.n.page == Page::Radio && !a.n.dark);
        assert_eq!([ENTER, 30, RUB, 0].map(|k| a.with(|n, now| n.key(k, true, now))), [Do::Nothing, Do::Nothing, Do::Tune(RUB), Do::Nothing]);
        // Enter searches and Esc gives up, both end in the list, and so does an arrow
        assert_eq!(a.key(ENTER), Do::Tune(ENTER)); assert!(!a.n.typing()); a.key(G); assert_eq!(a.key(ESC), Do::Tune(1)); assert!(!a.n.typing() && a.n.page == Page::Radio); a.key(G); assert_eq!(a.key(108), Do::Station(108)); assert!(!a.n.typing());
        // Esc goes from what was found to the first list, and then to its place in the menu
        a.n.found = true; assert_eq!(a.key(ESC), Do::Station(1)); assert_eq!(a.n.page, Page::Radio); a.n.found = false; assert_eq!(a.key(ESC), Do::Nothing); assert_eq!(a.at(), (Page::Menu, 0, 2)); assert_eq!(way(Page::Radio, Page::Player), (0, -1));
        // Tab opens the menu from the search too, and the search is closed when the page comes back
        a.key(ENTER); a.key(G); a.key(TAB); assert_eq!(a.n.page, Page::Menu); a.key(ENTER); assert!(a.n.page == Page::Radio && !a.n.typing());
    }
    #[test]
    fn the_headset_is_set_up_from_its_setting() {
        let mut a = App::new(""); a.keys(&[TAB, DOWN, DOWN, DOWN, DOWN, ENTER]); assert_eq!(a.n.page, Page::Settings); assert_eq!(a.key(ENTER), Do::Nothing); assert_eq!(a.n.page, Page::Settings);
        a.keys(&[DOWN; 4]); assert_eq!(a.n.pick(), Id::Wire as usize); a.key(ENTER); assert_eq!(a.n.page, Page::Headset); assert_eq!([a.key(16), a.key(ENTER)], [Do::Nothing, Do::Headset]);
        // back to the same setting, and from there to the menu
        a.key(ESC); assert_eq!((a.n.page, a.n.pick()), (Page::Settings, Id::Wire as usize)); a.key(ENTER); a.key(TAB); assert_eq!(a.at(), (Page::Menu, 0, 4)); a.keys(&[ENTER, ENTER, ESC, ESC]); assert_eq!(a.at(), (Page::Menu, 0, 4));
    }
    #[test]
    fn a_name_is_typed() {
        let mut a = App::new(""); a.keys(&[TAB, ENTER, DOWN, ENTER, UP, UP, ENTER]); assert_eq!((a.n.page, a.n.naming.why), (Page::Name, Why::New)); assert!(a.n.typing());
        // nothing yet, a name that is there, and no two spaces; keys only type
        assert_eq!((a.key(ENTER), a.n.naming.wrong.is_empty()), (Do::Nothing, false)); assert_eq!(a.keys(&[57, 25]), [Do::Nothing; 2]); assert_eq!((a.key(ENTER), a.n.naming.words.as_str(), a.n.naming.wrong.is_empty()), (Do::Nothing, "p", false)); a.keys(&[57, 57, 30, 24, 2]); assert_eq!((a.n.naming.words.as_str(), a.n.naming.wrong, a.n.dark), ("p ao1", "", false));
        // Backspace goes on while it is held, other keys come once
        assert_eq!(a.with(|n, now| { for _ in 0..3 { n.key(RUB, true, now); n.key(30, true, now); } n.naming.words.clone() }), "p "); assert_eq!(a.with(|n, now| { for _ in 0..40 { n.key(50, false, now); } n.naming.words.len() }), crate::lists::LONG);
        // a new one opens at once, and Esc is back in the playlists
        assert_eq!(a.key(ENTER), Do::Named); assert_eq!((a.n.page, a.n.naming.words.len()), (Page::Songs, 24)); a.lists(&[("/new", &[]), ("/p", &[3, 0]), ("/q", &[])], |s| if s >= 3 { s + 1 } else { s }); a.n.shelf = 3; a.songs = 0; a.n.settle(0); assert_eq!((a.n.out(), a.n.at()), (true, None)); a.key(ESC); assert_eq!(a.at(), (Page::Menu, LISTS, 0));
        // Esc and Tab make none
        for k in [ESC, TAB] { a.keys(&[UP, UP, ENTER, 30, k]); assert_eq!(a.at(), (Page::Menu, LISTS, 3)); a.keys(&[DOWN, DOWN]); }
        // another name: the old one stands there, and is allowed for itself
        a.keys(&[DOWN, R]); assert_eq!((a.n.page, a.n.naming.why, a.n.naming.words.as_str()), (Page::Name, Why::Rename(1), "p")); a.keys(&[RUB, 16]); assert_eq!(a.key(ENTER), Do::Nothing); a.keys(&[RUB, 25]); assert_eq!(a.key(ENTER), Do::Named); assert_eq!(a.at(), (Page::Menu, LISTS, 1)); a.keys(&[R, ESC]); assert_eq!(a.at(), (Page::Menu, LISTS, 1));
        // no list, no name to change
        a.n.wheel = 3; assert_eq!(a.keys(&[R, RUB, RUB]), [Do::Nothing; 3]); assert_eq!(a.n.page, Page::Menu);
    }
    #[test]
    fn a_playlist_goes_only_when_asked_twice() {
        let mut a = App::new("/p"); a.keys(&[TAB, ENTER, ENTER]); assert_eq!(a.at(), (Page::Menu, LISTS, 0)); assert_eq!(a.key(RUB), Do::Nothing); assert_eq!(a.n.asks(), Some(0));
        // another name, Esc, ENTER and time are no answer
        a.key(DOWN); assert_eq!((a.n.asks(), a.key(RUB)), (None, Do::Nothing)); a.key(ESC); assert_eq!((a.n.asks(), a.at(), a.n.leaving()), (None, (Page::Menu, LISTS, 1), false)); a.key(RUB); a.key(ENTER); assert_eq!((a.n.asks(), a.n.page), (None, Page::Menu)); a.key(RUB); let s = Sets::default(); a.n.tick(4.1, &s, false); assert_eq!(a.key(RUB), Do::Nothing); assert_eq!(a.key(RUB), Do::Delete(1));
        // the next name stands in its place, and is asked for anew
        a.lists(&[("/p", &[3, 0])], |s| if s == 4 { 0 } else { s }); assert_eq!((a.n.wheel, a.n.shelf), (1, 3)); a.key(UP); assert_eq!(a.keys(&[RUB, RUB]), [Do::Nothing, Do::Delete(0)]); a.lists(&[], |s| if s >= 3 { 0 } else { s }); assert_eq!((a.n.wheel, a.n.shelf), (0, 0)); a.keys(&[RUB, RUB]);
        // without any there are still two names
        a.key(ENTER); assert_eq!(a.n.page, Page::Name); a.keys(&[ESC, DOWN, ENTER]); assert_eq!(a.at(), (Page::Menu, SHELF, 1));
    }
    #[test]
    fn a_song_leaves_only_when_asked_twice() {
        let mut a = App::new("/p"); a.key(38); a.keys(&[UP]); assert_eq!(a.n.song, 0); assert_eq!(a.key(RUB), Do::Nothing); assert!(a.n.said().is_some_and(|t| t.contains("again")));
        // the pick moved, or time went by: asked again
        a.key(DOWN); assert!(a.n.said().is_none()); assert_eq!(a.keys(&[RUB, ESC, RUB]), [Do::Nothing; 3]); assert_eq!(a.n.page, Page::Songs); let s = Sets::default(); a.n.tick(5.0, &s, false); assert!(a.n.said().is_none()); a.key(UP); assert_eq!(a.keys(&[RUB, RUB]), [Do::Nothing, Do::Out(0)]);
        // the next song stands there now: a third press asks
        a.lists(&[("/p", &[0]), ("/q", &[])], |s| s); a.songs = 1; a.n.settle(1); a.n.say("out".into()); assert_eq!((a.key(RUB), a.key(RUB)), (Do::Nothing, Do::Out(0)));
        // the last one is out: only the way back is left, and no key finds a song
        a.lists(&[("/p", &[]), ("/q", &[])], |s| s); a.songs = 0; a.n.settle(0); assert_eq!((a.n.out(), a.n.at()), (true, None)); for k in [RUB, RUB, DOWN, UP, UP, LEFT, 46, 4, 11] { assert_eq!(a.key(k), Do::Nothing); assert_eq!(a.n.at(), None); } assert_eq!(a.keys(&[G, 30, ENTER, ESC])[2], Do::Nothing); a.n.settle(0); assert_eq!(a.key(ENTER), Do::Nothing); assert_eq!(a.at(), (Page::Menu, LISTS, 0));
        // in a folder, on the row above and in the search Backspace takes out nothing
        let mut a = App::new(""); a.key(38); assert_eq!(a.keys(&[RUB, RUB, B, 47]), [Do::Nothing; 4]); let mut a = App::new("/p"); a.keys(&[38, UP, UP]); assert_eq!(a.keys(&[RUB, RUB]), [Do::Nothing; 2]); a.keys(&[G, 20]); assert_eq!(a.keys(&[RUB, RUB, RUB]), [Do::Nothing; 3]); assert!(a.n.typing());
    }
    #[test]
    fn inside_a_playlist_songs_are_found_and_numbered() {
        let mut a = App::new("/p"); a.key(38); assert_eq!(a.keys(&[G, 18]), [Do::Find, Do::Nothing]); assert_eq!(a.n.find.hits.len(), 2); a.keys(&[RUB, 20, 35]); assert_eq!((a.n.at(), a.n.find.hits.len()), (Some(0), 1)); assert_eq!(a.key(ENTER), Do::Pick(0)); assert_eq!(a.n.page, Page::Player);
        // "two" is no song of it
        a.keys(&[38, G, 20, 17]); assert_eq!(a.key(ENTER), Do::Nothing); a.key(ESC); a.key(2); assert_eq!((a.n.song, a.n.page), (0, Page::Songs)); let s = Sets::default(); a.n.tick(3.0, &s, false); a.key(3); assert_eq!(a.n.song, 1); a.n.tick(3.0, &s, false); assert_eq!(a.key(4), Do::Nothing); assert!(a.n.dial.no()); a.key(ESC); a.n.tick(1.0, &s, false); assert_eq!(a.key(ENTER), Do::Pick(1));
    }
    #[test]
    fn songs_are_added_in_a_row() {
        for k in [B, 47] {
            let mut a = App::new("/p"); a.key(38); assert_eq!(a.key(k), Do::Shelf); assert_eq!((a.n.adding, a.n.shelf, a.songs, a.n.typing(), a.n.at()), (Some(3), 0, 5, true, Some(0)));
            // it stays, and the search too
            assert_eq!(a.key(ENTER), Do::Put(0)); a.keys(&[108, 108]); assert_eq!(a.key(ENTER), Do::Put(2)); a.keys(&[24, 49]); assert_eq!((a.key(ENTER), a.n.find.words.as_str()), (Do::Put(1), "on"));
            // a folder came in between: it is still this playlist
            let new = Shelves::new(&["b", "b", "a", "b", "c"], "").with(a.s.lists.clone(), vec![], ""); a.n.reshelve(&a.s, &new, |s| new.named(a.s.name(s))); a.s = new; assert_eq!(a.n.adding, Some(4));
            assert_eq!(a.key(ESC), Do::Shelf); assert_eq!((a.n.page, a.n.shelf, a.n.adding, a.n.typing(), a.songs), (Page::Songs, 4, None, false, 2)); a.key(k); a.key(TAB); assert_eq!(a.at(), (Page::Menu, LISTS, 0));
        }
        // from an empty one
        let mut a = App::new("/p"); a.keys(&[TAB, ENTER, ENTER, DOWN, ENTER]); assert_eq!((a.songs, a.n.out()), (0, true)); a.key(B); assert_eq!((a.n.at(), a.n.out()), (Some(0), false)); a.key(ESC); assert_eq!((a.n.shelf, a.n.out()), (4, true));
    }
    #[test]
    fn a_and_b_have_their_keys_and_volume_stays() {
        let mut a = App::new("/p"); a.n.go(Page::Phones); assert_eq!(a.key(18), Do::Phones(18)); a.n.beside(Page::Ear);
        for k in [28, 14, 19, 30, 48, 105, 106, 49] { assert_eq!(a.key(k), Do::Ear(k)); } assert_eq!(a.key(DOWN), Do::Nothing); assert!(matches!(a.key(31), Do::Volume(-1)) && matches!(a.key(16), Do::Play) && a.n.page == Page::Ear);
        a.key(ESC); assert_eq!(a.n.page, Page::Phones);
    }
    #[test]
    fn the_window_over_the_player() {
        let mut a = App::new(""); for k in [ENTER, RUB] { assert_eq!(a.with(|n, now| n.key(k, true, now)), Do::Nothing); } assert_eq!((a.key(ENTER), a.key(RUB)), (Do::Play, Do::Window)); a.n.over(4, 2); let at = |a: &App| a.n.window.as_ref().map(|w| (w.song, w.pick)); assert_eq!(at(&a), Some((4, 0)));
        assert_eq!(a.keys(&[ENTER, DOWN, 96]), [Do::Into(0), Do::Nothing, Do::Into(1)]); assert_eq!(a.with(|n, now| n.key(ENTER, true, now)), Do::Nothing); a.n.say("x".into()); assert!(a.n.said().is_some()); a.keys(&[DOWN, DOWN]); assert_eq!((at(&a), a.n.said()), (Some((4, 0)), None));
        // sound and songs go on, what would change the picture under it does not, and digits are no song
        assert_eq!(a.keys(&[16, 17, 18, 57, 30, 31, 32]), [Do::Play, Do::Skip(-1), Do::Skip(1), Do::Play, Do::Mute, Do::Volume(-1), Do::Volume(1)]); assert_eq!(a.keys(&[B, 47, 25, 49, G, R, 36, LEFT, 46, 3, 11, RUB]), [Do::Nothing; 12]); assert!(at(&a) == Some((4, 0)) && a.n.look == Look::Ring && !a.n.dial.open());
        // Esc only closes it; the next one is for the player
        a.key(ESC); assert!(at(&a).is_none() && !a.n.hint() && a.n.page == Page::Player); a.key(ESC); assert!(a.n.hint());
        // in the dark a key only brings the light back; other pages close it
        a.n.over(4, 2); a.key(24); assert!(a.n.dark); a.key(DOWN); assert!(!a.n.dark && at(&a) == Some((4, 0))); for (k, p) in [(38, Page::Songs), (50, Page::Endless), (35, Page::Help), (TAB, Page::Menu), (37, Page::Player), (20, Page::Tests)] { a.n.go(Page::Player); a.n.over(4, 2); a.key(k); assert!(a.n.page == p && at(&a).is_none(), "{k}"); }
        // a new one from there: back on the player with it, or without
        a.n.go(Page::Player); a.n.over(4, 2); a.keys(&[UP, ENTER]); assert_eq!((a.n.page, a.n.naming.why), (Page::Name, Why::Song(4))); a.key(ESC); assert_eq!(a.n.page, Page::Player); a.n.over(2, 0); assert_eq!((a.n.page, a.n.naming.why), (Page::Name, Why::Song(2))); a.key(30); assert_eq!((a.key(ENTER), a.n.page), (Do::Named, Page::Player));
        // a number that was typed still goes first
        a.n.go(Page::Player); assert_eq!(a.keys(&[2, ENTER]), [Do::Jump(0), Do::Nothing]); assert!(at(&a).is_none());
    }
}
