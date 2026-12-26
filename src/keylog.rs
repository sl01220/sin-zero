//! What became of the last keys, to find out why one seemed to do nothing. It lies in memory only (XDG_RUNTIME_DIR), holds
//! the last 400 keys and never says what was typed in a search.
use std::{collections::VecDeque, fmt::Write, time::{Instant, SystemTime, UNIX_EPOCH}};

const KEEP: usize = 400;
/// Times in ms: `at` by the kernel, `read` and `shown` after that. `irq`: how often the keyboard has called so far.
struct Key { at: f64, read: f32, shown: Option<f32>, code: u16, place: i32, down: bool, irq: u64, page: String, moves: String, did: String }
pub struct Log { keys: VecDeque<Key>, next: usize, now: Option<usize>, file: Option<std::path::PathBuf>, dirty: bool, wrote: Instant }
fn now() -> f64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64() * 1000.0) }
fn irqs() -> u64 { std::fs::read_to_string("/proc/interrupts").ok().and_then(|t| t.lines().find(|l| l.contains("tca8418")).map(|l| l.split_whitespace().skip(1).map_while(|w| w.parse::<u64>().ok()).sum())).unwrap_or(0) }
impl Log {
    pub fn new() -> Log { Log { keys: VecDeque::new(), next: 0, now: None, file: std::env::var_os("XDG_RUNTIME_DIR").map(|d| std::path::Path::new(&d).join("sin-zero-keys.tsv")), dirty: false, wrote: Instant::now() } }
    /// Keys as they were read: (code, 1 down or 0 up, kernel time in ms, place). Repeats stay out.
    pub fn read(&mut self, keys: &[(u16, i32, f64, i32)], typing: bool) {
        let t = now(); let mut irq = None;
        for &(code, val, at, place) in keys.iter().filter(|k| k.1 != 2) {
            let irq = *irq.get_or_insert_with(irqs); let at = if at > 0.0 { at } else { t }; let hide = typing && !matches!(code, 1 | 15 | 28);
            self.keys.push_back(Key { at, read: (t - at) as f32, shown: None, code: if hide { 0 } else { code }, place: if hide { -1 } else { place }, down: val == 1, irq, page: String::new(), moves: String::new(), did: String::new() });
        }
        while self.keys.len() > KEEP { self.keys.pop_front(); self.next = self.next.saturating_sub(1); }
        self.dirty = true;
    }
    /// The next key is being handled now. `moves`: what is on its way on the screen.
    pub fn take(&mut self, page: String, moves: String) { self.now = (self.next < self.keys.len()).then_some(self.next); if let Some(i) = self.now { self.next += 1; let k = &mut self.keys[i]; (k.page, k.moves) = (page, moves); } }
    pub fn did(&mut self, t: impl Into<String>) { if let Some(k) = self.now.and_then(|i| self.keys.get_mut(i)) { k.did = t.into(); } }
    /// A picture was sent to the screen.
    pub fn shown(&mut self) { let t = now(); for k in self.keys.iter_mut().take(self.next).rev().take_while(|k| k.shown.is_none()) { k.shown = Some((t - k.at) as f32); } }
    pub fn text(&self) -> String {
        let mut o = String::from("time ms\tread after\tshown after\tcode\tplace\t\tinterrupts\tpage\tmoving\tdid\n");
        for k in &self.keys { let _ = writeln!(o, "{:.0}\t{:.0}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}", k.at, k.read, k.shown.map_or("-".into(), |s| format!("{s:.0}")), k.code, k.place, if k.down { "down" } else { "up" }, k.irq, k.page, k.moves, k.did); }
        o
    }
    pub fn save(&mut self) { if self.dirty && self.wrote.elapsed().as_secs() >= 2 { (self.dirty, self.wrote) = (false, Instant::now()); if let Some(f) = &self.file { let _ = std::fs::write(f, self.text()); } } }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn says_what_became_of_a_key_but_not_what_was_typed() {
        let mut l = Log::new(); l.file = None; l.read(&[(18, 1, 0.0, 19), (18, 2, 0.0, 19), (18, 0, 0.0, 19)], false);
        l.take("Player".into(), "glide".into()); l.did("Skip(1)"); l.shown(); l.take("Player".into(), String::new()); l.did("up");
        l.read(&[(30, 1, 0.0, 33)], true); l.take("Songs".into(), String::new()); let t = l.text(); let r: Vec<_> = t.lines().collect();
        assert_eq!(r.len(), 4); assert!(r[1].contains("\t18\t19\tdown") && r[1].ends_with("glide\tSkip(1)") && r[3].contains("\t0\t-1\tdown"), "{t}");
        for _ in 0..500 { l.read(&[(18, 1, 0.0, 19)], false); l.take(String::new(), String::new()); l.did("x"); } assert_eq!(l.keys.len(), KEEP); assert!(l.keys.iter().all(|k| k.did == "x"));
    }
}
