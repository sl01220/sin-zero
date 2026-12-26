//! The keyboard. The device has three tables for the same keys: plain, Fn and Sym, and Fn and Sym can stay on. Where
//! nothing is typed, a key does what its place says, whichever table is on.
use std::collections::HashSet;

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

#[derive(Default)]
pub struct Board { down: HashSet<i32>, place: Option<i32>, key: bool }
impl Board {
    /// Raw events of the keyboard to (code, 1 down, 2 held, 0 let go).
    pub fn read(&mut self, b: &[u8]) -> Vec<(u16, i32)> {
        let mut o = vec![];
        for e in b.chunks_exact(24) {
            let (ty, code, val) = (u16::from_ne_bytes([e[16], e[17]]), u16::from_ne_bytes([e[18], e[19]]), i32::from_ne_bytes(e[20..24].try_into().unwrap()));
            match (ty, code) {
                (4, 4) => { self.end(&mut o); self.place = Some(val); }
                (1, _) => { self.key = true; if let Some(p) = self.place { if val == 0 { self.down.remove(&p); } else { self.down.insert(p); } } o.push((code, val)); }
                (0, 0) => self.end(&mut o),
                // the kernel threw events away: nothing counts as held any more, Esc least of all
                (0, 3) => { *self = Board::default(); o.push((1, 0)); }
                _ => {}
            }
        }
        o
    }
    /// A place without a code: down if it was up, and the other way round.
    fn end(&mut self, o: &mut Vec<(u16, i32)>) {
        if let Some(p) = self.place.take().filter(|_| !self.key) { let was = self.down.remove(&p); if !was { self.down.insert(p); } if let Some(c) = bare(p) { o.push((c, !was as i32)); } }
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
}
