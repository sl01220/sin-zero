//! The keyboard. The device has three tables for the same keys: plain, Fn and Sym, and Fn and Sym can stay on. Where
//! nothing is typed, a key does what its place says, whichever table is on.
use std::collections::HashMap;

/// A code of the Fn or the Sym table back to the plain key. The codes that Fn is meant for (arrows, playback, volume,
/// light, home, help) stay.
pub fn plain(code: u16) -> u16 {
    match code {
        59..=67 => code - 57, 68 => 11, 87 => 24, 88 => 25, 99 => 36, 104 => 38, 110 => 48, 107 => 49, 109 => 50,
        26 => 2, 27 => 3, 39 => 4, 40 => 5, 41 => 6, 43 => 7, 51 => 8, 52 => 9, 53 => 10, 94 => 11,
        55 => 16, 69..=77 => code - 52, 79..=81 => code - 49, 82 => 34, 83 => 35, 85 => 36, 86 => 37, 89 => 38, 90..=93 => code - 43,
        c => c,
    }
}
/// What a key types: a small letter, a digit or a space.
pub fn letter(code: u16) -> Option<char> {
    const ROWS: [(u16, &str); 4] = [(2, "1234567890"), (16, "qwertyuiop"), (30, "asdfghjkl"), (44, "zxcvbnm")];
    if code == 57 { Some(' ') } else { ROWS.iter().find_map(|(f, r)| r.chars().nth(code.checked_sub(*f)? as usize)) }
}
/// The same while Fn is locked: those keys mean nothing in a text, so they type what stands on them. The signs of the Sym
/// table are left out: who types a bracket wants no 1.
pub fn typed(code: u16) -> Option<char> { letter(code).or_else(|| if matches!(code, 59..=68 | 87 | 88 | 99 | 104 | 107 | 109 | 110) { letter(plain(code)) } else { None }) }
/// F, Z, X and C have no code at all in the Sym table: only their place on the board arrives (row * 16 + column).
fn bare(place: i32) -> Option<u16> { match place { 35 => Some(33), 50 => Some(44), 51 => Some(45), 52 => Some(46), _ => None } }

/// Backspace held down in a text. The keyboard of the CPZ repeats nothing by itself, so this does.
#[derive(Default)]
pub struct Rub { next: Option<f64>, n: u32 }
impl Rub {
    /// What was pressed at `t` ms. Any other key, or letting go, ends it. A repeat of the kernel's own is taken out: one is enough.
    pub fn see(&mut self, keys: &mut Vec<(u16, i32)>, t: f64) {
        keys.retain(|k| *k != (14, 2)); for k in keys.iter() { if *k == (14, 1) { *self = Rub { next: Some(t + 400.0), n: 0 }; } else if k.1 == 1 || k.0 == 14 { self.next = None; } }
    }
    /// How long until the next letter goes, in ms.
    pub fn left(&self, t: f64) -> Option<i32> { self.next.map(|n| (n - t).max(0.0).ceil() as i32) }
    /// A letter goes now: slowly at first, then faster.
    pub fn due(&mut self, t: f64) -> bool { if self.next.is_none_or(|n| t < n) { return false; } self.n += 1; self.next = Some(t + if self.n < 8 { 70.0 } else { 35.0 }); true }
    pub fn stop(&mut self) { self.next = None; }
}

#[derive(Default)]
pub struct Board { down: HashMap<i32, f64>, place: Option<i32>, key: bool, /** The same keys with the kernel's time in ms and their place. */ pub seen: Vec<(u16, i32, f64, i32)> }
/// Two events of a place without a code that lie further apart than this are two presses, not down and up. So a lost event
/// turns such a key around for one press at most.
const APART: f64 = 1200.0;
impl Board {
    /// Raw events of the keyboard to (code, 1 down, 2 held, 0 let go).
    pub fn read(&mut self, b: &[u8]) -> Vec<(u16, i32)> {
        let mut o = vec![]; self.seen.clear();
        for e in b.chunks_exact(24) {
            let n = |i: usize| i64::from_ne_bytes(e[i..i + 8].try_into().unwrap()) as f64; let at = n(0) * 1000.0 + n(8) / 1000.0;
            let (ty, code, val) = (u16::from_ne_bytes([e[16], e[17]]), u16::from_ne_bytes([e[18], e[19]]), i32::from_ne_bytes(e[20..24].try_into().unwrap()));
            match (ty, code) {
                (4, 4) => { self.end(&mut o, at); self.place = Some(val); }
                (1, _) => { self.key = true; if let Some(p) = self.place { if val == 0 { self.down.remove(&p); } else { self.down.insert(p, at); } } o.push((code, val)); self.seen.push((code, val, at, self.place.unwrap_or(-1))); }
                (0, 0) => self.end(&mut o, at),
                // the kernel threw events away: nothing counts as held any more, Esc least of all
                (0, 3) => { let seen = std::mem::take(&mut self.seen); *self = Board { seen, ..Board::default() }; o.push((1, 0)); self.seen.push((1, 0, at, -2)); }
                _ => {}
            }
        }
        o
    }
    /// A place without a code: down if it was up, and the other way round.
    fn end(&mut self, o: &mut Vec<(u16, i32)>, at: f64) {
        if let Some(p) = self.place.take().filter(|_| !self.key) { let up = self.down.remove(&p).is_some_and(|t| at - t < APART); if !up { self.down.insert(p, at); } if let Some(c) = bare(p) { o.push((c, !up as i32)); self.seen.push((c, !up as i32, at, p)); } }
        self.key = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ev(ty: u16, code: u16, val: i32) -> Vec<u8> { let mut b = vec![0u8; 16]; b.extend(ty.to_ne_bytes()); b.extend(code.to_ne_bytes()); b.extend(val.to_ne_bytes()); b }
    #[test]
    fn typing_works_with_fn_locked() { assert_eq!([30, 57, 11, 59, 68, 104, 110, 107, 109].map(typed), ['a', ' ', '0', '1', '0', 'l', 'b', 'n', 'm'].map(Some)); assert_eq!([26, 14, 28, 103, 113].map(typed), [None; 5]); }
    #[test]
    fn backspace_repeats_while_it_is_held() {
        let mut r = Rub::default(); let mut k = vec![(30, 1), (14, 1), (14, 2)]; r.see(&mut k, 0.0); assert_eq!(k, [(30, 1), (14, 1)]); assert_eq!((r.left(100.0), r.due(399.0)), (Some(300), false));
        let gone = (0..2000).filter(|t| r.due(*t as f64)).count(); assert!((30..45).contains(&gone), "{gone}");
        r.see(&mut vec![(30, 0)], 2000.0); assert!(r.left(2000.0).is_some()); r.see(&mut vec![(14, 0)], 2000.0); assert!(r.left(2000.0).is_none() && !r.due(9000.0));
        r.see(&mut vec![(14, 1)], 0.0); r.see(&mut vec![(31, 1)], 100.0); assert!(!r.due(900.0));
    }
    #[test]
    fn every_table_gives_the_same_keys() {
        // the tables of the device, in the same order: digits, then the letter rows
        let base = [2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 30, 31, 32, 34, 35, 36, 37, 38, 47, 48, 49, 50];
        let sym = [26, 27, 39, 40, 41, 43, 51, 52, 53, 94, 55, 69, 70, 71, 72, 73, 74, 75, 76, 77, 79, 80, 81, 82, 83, 85, 86, 89, 90, 91, 92, 93];
        let func = [59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 164, 165, 163, 19, 20, 21, 224, 225, 87, 88, 113, 114, 115, 34, 138, 99, 102, 104, 47, 110, 107, 109];
        assert_eq!(sym.map(plain), base); assert_eq!(base.map(plain), base);
        for (f, b) in func.into_iter().zip(base) { if !matches!(f, 164 | 165 | 163 | 224 | 225 | 113..=115 | 138 | 102) { assert_eq!(plain(f), b); } else { assert_eq!(plain(f), f); } }
        assert_eq!([1, 15, 28, 57, 103, 105, 106, 108, 14, 96, 33, 44, 45, 46].map(plain), [1, 15, 28, 57, 103, 105, 106, 108, 14, 96, 33, 44, 45, 46]);
    }
    #[test]
    fn keys_without_a_code_and_lost_events() {
        let mut b = Board::default(); let syn = || ev(0, 0, 0);
        assert_eq!(b.read(&[ev(4, 4, 35), syn()].concat()), [(33, 1)]); assert_eq!(b.read(&[ev(4, 4, 35), syn()].concat()), [(33, 0)]);
        // down in the plain table, let go in the Sym one
        assert_eq!(b.read(&[ev(4, 4, 50), ev(1, 44, 1), syn(), ev(1, 44, 2), syn(), ev(4, 4, 50), syn()].concat()), [(44, 1), (44, 2), (44, 0)]);
        assert_eq!(b.read(&[ev(4, 4, 50), syn()].concat()), [(44, 1)]);
        // several in one read, a plain key, and one that has no meaning
        assert_eq!(b.read(&[ev(1, 16, 1), syn(), ev(1, 16, 0), syn(), ev(4, 4, 99), syn()].concat()), [(16, 1), (16, 0)]);
        assert_eq!(b.read(&ev(0, 3, 0)), [(1, 0)]);
    }
    #[test]
    fn a_key_without_a_code_finds_back_after_a_lost_event() {
        let ev = |ms: i64, ty: u16, code: u16, val: i32| { let mut b = (ms / 1000).to_ne_bytes().to_vec(); b.extend((ms % 1000 * 1000).to_ne_bytes()); b.extend(ty.to_ne_bytes()); b.extend(code.to_ne_bytes()); b.extend(val.to_ne_bytes()); b };
        let tap = |ms: i64| [ev(ms, 4, 4, 35), ev(ms, 0, 0, 0)].concat(); let mut b = Board::default();
        assert_eq!((b.read(&tap(1000)), b.read(&tap(1090))), (vec![(33, 1)], vec![(33, 0)]));
        // its release gets lost: the next press counts all the same
        assert_eq!(b.read(&tap(3000)), [(33, 1)]); assert_eq!(b.read(&tap(5000)), [(33, 1)]); assert_eq!(b.read(&tap(5080)), [(33, 0)]); assert_eq!(b.read(&tap(5300)), [(33, 1)]);
        assert_eq!(b.seen, [(33, 1, 5300.0, 35)]);
    }
}
