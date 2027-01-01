//! The correction for the user's headphones: what each of them does wrong was measured by others, and AutoEq made filters from
//! it. All of them lie in the app, packed by tools/phones.py, so this needs no network. The page finds one by its name.
use crate::ear::Heard;
use crate::fx::{Bi, Block};
use std::path::PathBuf;
use std::sync::Arc;

static DATA: &[u8] = include_bytes!("../assets/phones.bin");
/// Bell, low shelf or high shelf; Hz; dB; how narrow.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Filter { pub kind: u8, pub hz: f32, pub db: f32, pub q: f32 }
#[derive(Clone, PartialEq, Debug)]
pub struct Tuning { pub name: &'static str, /** Room for what the filters lift, in dB. */ pre: f32, all: Vec<Filter>, /** For A and B: as loud as the song without it. */ even: bool }
impl Tuning {
    pub fn even(all: Vec<Filter>) -> Tuning { Tuning { name: crate::ear::NAME, pre: 0.0, all, even: true } }
    /// The one that was made by ear, for good.
    fn own(v: &crate::ear::Vals) -> Tuning { let t = Tuning::even(crate::ear::filters(v)); let g = Heard::default().even(&t.bis()); Tuning { pre: (20.0 * g.log10() / 0.6).min(0.0), even: false, ..t } }
    fn bis(&self) -> Vec<Bi> { self.all.iter().map(|f| { let mut b = Bi::default(); b.set(f.kind, f.hz, f.q, f.db); b }).collect() }
}
/// Where the entry at i keeps its numbers, and where the next one begins.
fn parts(i: usize) -> (&'static str, usize, usize) { let n = DATA[i] as usize; let p = i + 1 + n; (std::str::from_utf8(&DATA[i + 1..p]).unwrap_or(""), p, p + 3 + 7 * DATA[p + 2] as usize) }
fn read(i: usize) -> Tuning {
    let (name, p, end) = parts(i); let two = |k: usize| i16::from_le_bytes([DATA[k], DATA[k + 1]]) as f32;
    // a few measurements ask for more than any small driver can give
    Tuning { name, pre: two(p) / 100.0, all: DATA[p + 3..end].chunks_exact(7).enumerate().map(|(k, f)| { let at = p + 3 + 7 * k; Filter { kind: f[0], hz: u16::from_le_bytes([f[1], f[2]]) as f32, db: (two(at + 3) / 100.0).clamp(-12.0, 12.0), q: (two(at + 5) / 100.0).max(0.1) } }).filter(|f| f.hz < 22000.0).collect(), even: false }
}
/// All of them, by name: where each lies.
fn index() -> Vec<(&'static str, usize)> { let (mut v, mut i) = (Vec::with_capacity(6100), 0); while i < DATA.len() { let (n, _, end) = parts(i); v.push((n, i)); i = end; } v }

/// The filters at work. A change comes in softly.
#[derive(Default)]
pub struct Tune { seen: u32, now: Option<Set>, was: Option<Set>, /** How far the change is, 1: done. */ k: f32, heard: Heard, /** A and B are compared. */ even: bool }
struct Set { gain: f32, all: Vec<Bi> }
impl Set {
    /// A and B get 3 dB of room, both the same, so that none of them runs into the limiter.
    fn new(t: &Tuning, h: &mut Heard) -> Set { let all = t.bis(); Set { gain: if t.even { 0.708 * h.even(&all) } else { 10f32.powf(t.pre.min(0.0) * 0.6 / 20.0) }, all } }
    fn run(&mut self, x: &mut Block) { let g = self.gain; for v in x.iter_mut() { *v = v.map(|e| e * g); } for b in &mut self.all { b.go(x); } }
}
impl Tune {
    const SOFT: f32 = 0.1;
    pub fn run(&mut self, x: &mut Block, count: u32, get: impl Fn() -> Option<Arc<Tuning>>) {
        if count != self.seen { self.seen = count; self.was = self.now.take(); let t = get(); self.even = t.as_ref().is_some_and(|t| t.even); self.now = t.map(|t| Set::new(&t, &mut self.heard)); self.k = 0.0; }
        if self.even { self.heard.listen(x); }
        if self.k >= 1.0 || self.now.is_none() && self.was.is_none() { if let Some(s) = &mut self.now { s.run(x); } return; }
        let mut old = *x; if let Some(s) = &mut self.was { s.run(&mut old); } if let Some(s) = &mut self.now { s.run(x); }
        for (v, o) in x.iter_mut().zip(old) { self.k = (self.k + 1.0 / (Tune::SOFT * 48000.0)).min(1.0); let k = self.k; for e in 0..2 { v[e] = o[e] + (v[e] - o[e]) * k; } }
        if self.k >= 1.0 { self.was = None; }
    }
}

/// The page: no correction, those used before, and then all of them; or what a search found.
#[derive(Default)]
pub struct Phones { file: PathBuf, all: Vec<(&'static str, usize)>, folded: Vec<String>, pub on: Option<&'static str>, /** Made by ear. */ own: Option<crate::ear::Vals>, /** It shall be made now. */ pub ask: bool, used: Vec<&'static str>, pub words: String, /** Letters are typed. */ pub seek: bool, /** Rows: none for "no correction", or the place in all. */ pub rows: Vec<Option<usize>>, pub pick: usize }
const USED: usize = 5;
/// The row for the one made by ear.
const OWN: usize = usize::MAX;
impl Phones {
    /// The file: the one that is on, or an empty line, then those used before.
    pub fn load(file: PathBuf) -> Phones {
        let t = std::fs::read_to_string(&file).unwrap_or_default(); let own = std::fs::read_to_string(file.with_extension("ear")).ok().and_then(|t| crate::ear::load(&t)); let mut p = Phones { file, own, ..Phones::default() }; if t.is_empty() { return p; }
        p.open(); let find = |n: &str| p.all.iter().find(|a| a.0 == n).map(|a| a.0); let mut l = t.lines(); let on = l.next().and_then(|n| if n == crate::ear::NAME { p.own.map(|_| crate::ear::NAME) } else { find(n) }); let used = l.filter_map(find).take(USED).collect(); (p.on, p.used) = (on, used); p.home(); p
    }
    /// The names are read when they are needed first.
    pub fn open(&mut self) { if self.all.is_empty() { self.all = index(); self.folded = self.all.iter().map(|a| crate::find::fold(a.0)).collect(); self.home(); } }
    pub fn tuning(&self) -> Option<Arc<Tuning>> { let n = self.on?; if n == crate::ear::NAME { return self.own.as_ref().map(|v| Arc::new(Tuning::own(v))); } self.all.iter().find(|a| a.0 == n).map(|a| Arc::new(read(a.1))) }
    fn home(&mut self) {
        self.words.clear(); let place = |n: &str| self.all.iter().position(|a| a.0 == n); let used: Vec<usize> = self.used.iter().filter_map(|n| place(n)).collect();
        self.rows = [None, Some(OWN)].into_iter().chain(used.iter().map(|&i| Some(i))).chain((0..self.all.len()).filter(|i| !used.contains(i)).map(Some)).collect();
        self.pick = self.on.and_then(|n| if n == crate::ear::NAME { Some(OWN) } else { place(n) }).and_then(|i| self.rows.iter().position(|r| *r == Some(i))).unwrap_or(0);
    }
    /// Every word begins a word of the name; a name that begins with all of it comes first.
    fn look(&mut self) {
        let w = crate::find::fold(&self.words); if w.is_empty() { let t = std::mem::take(&mut self.words); self.home(); self.words = t; return; }
        let begins = |t: &str, w: &str| t.match_indices(w).any(|(i, _)| i == 0 || t.as_bytes()[i - 1] == b' '); let mut v: Vec<(u8, usize)> = vec![];
        // "wh1000xm4" is meant too, whatever the signs between
        let tight: String = w.split(' ').collect();
        for (i, t) in self.folded.iter().enumerate() { if t.starts_with(&w) { v.push((0, i)); } else if w.split(' ').all(|w| begins(t, w)) { v.push((1, i)); } else if tight.len() > 2 { let t = t.replace(' ', ""); if w.split(' ').all(|w| t.contains(w)) || t.contains(&tight) { v.push((2, i)); } } }
        v.sort(); self.rows = v.into_iter().map(|e| Some(e.1)).collect(); self.pick = 0;
    }
    pub fn name(&self, row: usize) -> &'static str { self.rows.get(row).copied().flatten().map_or("No tuning", |i| self.label(i)) }
    fn label(&self, i: usize) -> &'static str { if i != OWN { self.all[i].0 } else if self.own.is_some() { crate::ear::NAME } else { "Tune by ear" } }
    /// The row of the one made by ear, and whether there is one yet.
    pub fn ear(&self, row: usize) -> Option<bool> { (self.rows.get(row) == Some(&Some(OWN))).then_some(self.own.is_some()) }
    /// Made just now: it is kept, and on.
    pub fn made(&mut self, v: crate::ear::Vals) { self.own = Some(v); self.on = Some(crate::ear::NAME); if !self.file.as_os_str().is_empty() { let f = self.file.with_extension("ear"); let new = self.file.with_extension("ear-new"); if std::fs::write(&new, crate::ear::save(&v)).is_ok() { let _ = std::fs::rename(new, f); } } self.save(); self.home(); }
    /// This row is what is heard now.
    pub fn is_on(&self, row: usize) -> bool { self.rows.get(row).is_some_and(|r| r.map(|i| self.label(i)) == self.on) }
    pub fn found(&self) -> bool { !self.words.is_empty() }
    pub fn count(&self) -> usize { self.all.len() }
    /// A key of the page, as evdev has it. True: another correction is on.
    pub fn key(&mut self, raw: u16) -> bool {
        match raw {
            103 | 108 => { let n = self.rows.len() as i32; if n > 0 { self.pick = (self.pick as i32 + if raw == 103 { -1 } else { 1 }).rem_euclid(n) as usize; } }
            105 | 106 => { let n = self.rows.len(); if n > 0 { self.pick = if raw == 105 { self.pick.saturating_sub(20) } else { (self.pick + 20).min(n - 1) }; } }
            // once more on the one that is on: off, so both can be heard in turn
            28 | 96 => { self.seek = false; let Some(&r) = self.rows.get(self.pick) else { return false }; if r == Some(OWN) && self.own.is_none() { self.ask = true; return false; } let n = r.map(|i| self.label(i)); self.on = if self.on == n { None } else { n };
                if let Some(n) = n.filter(|_| r != Some(OWN)) { self.used.retain(|u| *u != n); self.used.insert(0, n); self.used.truncate(USED); } self.save(); return true; }
            1 => { self.seek = false; self.home(); }
            34 if !self.seek => { self.seek = true; self.home(); }
            18 if !self.seek => self.ask = true,
            14 if self.seek => { self.words.pop(); self.look(); }
            _ if self.seek => if let Some(c) = crate::keys::typed(raw).filter(|c| self.words.len() < 40 && (*c != ' ' || !self.words.is_empty() && !self.words.ends_with(' '))) { self.words.push(c); self.look(); },
            _ => {}
        }
        false
    }
    fn save(&self) {
        let t = std::iter::once(self.on.unwrap_or("")).chain(self.used.iter().copied()).fold(String::new(), |t, n| t + n + "\n"); let new = self.file.with_extension("new");
        if self.file.as_os_str().is_empty() { return; } if std::fs::write(&new, t).is_ok() { let _ = std::fs::rename(&new, &self.file); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::B;
    fn typed(p: &mut Phones, t: &str) { p.key(34); for c in t.chars() { let k = (1..120).find(|k| crate::keys::typed(*k) == Some(c)).unwrap(); p.key(k); } }
    #[test]
    fn every_entry_can_be_read_and_stays_in_bounds() {
        let all = index(); assert!(all.len() > 6000, "{}", all.len());
        for (n, i) in &all {
            let t = read(*i); assert!(!n.is_empty() && !t.all.is_empty() && (-40.0..=3.0).contains(&t.pre), "{n} {}", t.pre);
            // every filter is stable, or it would howl
            for b in Set::new(&t, &mut Heard::default()).all { let c = b.poles(); assert!(c[1].abs() < 1.0 && c[0].abs() < 1.0 + c[1], "{n} {c:?}"); }
        }
    }
    #[test]
    fn the_filters_do_what_the_file_says() {
        let i = index().into_iter().find(|a| a.0 == "Sony WH-1000XM4").unwrap().1; let t = read(i); assert!(t.all.len() == 10 && t.all[0].kind == 1);
        // loudness of a tone against the sum of the curves
        let heard = |hz: f32| { let mut s = Set::new(&t, &mut Heard::default()); let (mut e, mut n) = (0f32, 0); for k in 0..200 { let mut x: Block = std::array::from_fn(|i| [0.1 * (std::f32::consts::TAU * hz * (k * B + i) as f32 / 48000.0).sin(); 2]); s.run(&mut x); if k > 100 { e += x.iter().map(|v| v[0] * v[0]).sum::<f32>(); n += B; } } 20.0 * ((e / n as f32 * 2.0).sqrt() / 0.1).log10() - t.pre * 0.6 };
        let near = |hz: f32| t.all.iter().filter(|f| f.kind == 0 && (f.hz / hz).log2().abs() < 0.05).map(|f| f.db).sum::<f32>();
        for f in t.all.iter().filter(|f| f.kind == 0 && f.db.abs() > 5.0) { assert!((heard(f.hz) - near(f.hz)).abs() < 3.5, "{} Hz: {} for {}", f.hz, heard(f.hz), f.db); }
    }
    #[test]
    fn a_change_is_soft_and_off_is_untouched() {
        let t = Arc::new(read(index()[100].1)); let mut u = Tune::default(); let mut last = 0f32; let mut worst = 0f32; let tone = |k: usize| -> Block { std::array::from_fn(|i| [0.5 * (0.02 * (k * B + i) as f32).sin(); 2]) };
        let mut x = tone(0); u.run(&mut x, 0, || None); assert_eq!(x, tone(0));
        for k in 1..400 { let c = (k / 60) as u32; let mut x = tone(k); if k == 1 { last = x[0][0]; } u.run(&mut x, c, || (c % 2 == 1).then(|| t.clone())); for v in x { worst = worst.max((v[0] - last).abs()); last = v[0]; } }
        assert!(worst < 0.05, "{worst}"); for k in 400..500 { let mut x = tone(k); u.run(&mut x, 8, || None); if k > 420 { assert_eq!(x, tone(k)); } }
    }
    #[test]
    fn found_by_name_kept_and_heard_in_turn() {
        let f = std::env::temp_dir().join(format!("sin-phones-{}", std::process::id())); let _ = std::fs::remove_file(&f); let mut p = Phones::load(f.clone()); assert!(p.on.is_none()); p.open(); assert!(p.name(0) == "No tuning" && p.is_on(0) && p.rows.len() == p.count() + 2);
        typed(&mut p, "sony wh1000xm4"); assert!(p.name(0).starts_with("Sony WH-1000XM4"), "{}", p.name(0)); typed(&mut p, ""); p.key(1); typed(&mut p, "xm4 sony"); assert!(p.rows.len() > 1 && p.found());
        typed(&mut p, ""); p.key(1); typed(&mut p, "zzzzqq"); assert!(p.rows.is_empty() && !p.key(28)); p.key(1); assert!(!p.found());
        typed(&mut p, "sennheiser hd 600"); assert_eq!(p.name(0), "Sennheiser HD 600"); assert!(p.key(28) && p.is_on(0) && p.tuning().unwrap().name == "Sennheiser HD 600");
        assert!(p.key(28) && p.on.is_none() && p.tuning().is_none()); assert!(p.key(28)); p.key(1); assert_eq!((p.name(2), p.pick), ("Sennheiser HD 600", 2));
        let q = Phones::load(f.clone()); assert_eq!((q.on, q.name(2), q.pick), (Some("Sennheiser HD 600"), "Sennheiser HD 600", 2));
        // the one made by ear
        let mut p = q; assert_eq!((p.name(1), p.ear(1), p.ear(2)), ("Tune by ear", Some(false), None)); p.key(103); assert!(!p.key(28) && std::mem::take(&mut p.ask)); p.key(18); assert!(p.ask); p.made([3.6, 0.0, -0.8, 5.0]); assert!(p.is_on(1) && p.pick == 1 && p.ear(1) == Some(true));
        let mut q = Phones::load(f.clone()); assert_eq!((q.on, q.name(1), q.name(2)), (Some("Tuned by ear"), "Tuned by ear", "Sennheiser HD 600")); let t = q.tuning().unwrap(); assert!(t.all.len() == 3 && t.pre <= 0.0 && !t.even); assert!(q.key(28) && q.on.is_none() && q.key(28) && q.is_on(1));
        let _ = std::fs::remove_file(f.with_extension("ear")); let _ = std::fs::remove_file(f);
    }
}
