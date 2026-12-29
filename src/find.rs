//! The search in the list of songs: typed words, and the songs that match them, best first. And the folders of the songs.

/// Small letters without accents; every sign is a gap, but an apostrophe is nothing. So "beyonce" finds "Beyoncé" and "dont" finds "Don't".
pub fn fold(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        let t = match c {
            'à'..='å' | 'ā' | 'ă' | 'ą' | 'ǎ' => "a", 'æ' => "ae", 'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => "c", 'ď' | 'đ' | 'ð' => "d", 'è'..='ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => "e",
            'ĝ' | 'ğ' | 'ġ' | 'ģ' => "g", 'ĥ' | 'ħ' => "h", 'ì'..='ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => "i", 'ĵ' => "j", 'ķ' => "k", 'ĺ' | 'ļ' | 'ľ' | 'ł' => "l", 'ñ' | 'ń' | 'ņ' | 'ň' => "n",
            'ò'..='ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => "o", 'œ' => "oe", 'ŕ' | 'ř' => "r", 'ś' | 'ŝ' | 'ş' | 'š' | 'ș' => "s", 'ß' => "ss", 'ţ' | 'ť' | 'ț' | 'þ' => "t",
            'ù'..='ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => "u", 'ŵ' => "w", 'ý' | 'ÿ' | 'ŷ' => "y", 'ź' | 'ż' | 'ž' => "z",
            '\'' | '’' | '‘' | '\u{60}' | '\u{300}'..='\u{36f}' => "",
            c if c.is_alphanumeric() => { o.push(c); continue; }
            _ => { if !o.ends_with(' ') && !o.is_empty() { o.push(' '); } continue; }
        };
        o.push_str(t);
    }
    o.truncate(o.trim_end().len()); o
}
/// One song as the search sees it: its name, and its artist and folder.
pub struct Entry { name: String, about: String }
impl Entry {
    pub fn new(name: &str, artist: &str, folder: &str) -> Entry { Entry { name: fold(name), about: fold(&format!("{artist} {folder}")) } }
    /// How good a match is, 0 the best; none if a word is missing. The name begins with it all, then every word begins a word
    /// of the name, of the artist or folder, then somewhere inside.
    fn rank(&self, all: &str) -> Option<u8> {
        if self.name.starts_with(all) { return Some(0); }
        let begins = |t: &str, w: &str| t.match_indices(w).any(|(i, _)| i == 0 || t.as_bytes()[i - 1] == b' ');
        let mut worst = 1;
        for w in all.split(' ') { worst = worst.max(if begins(&self.name, w) { 1 } else if begins(&self.about, w) { 2 } else if self.name.contains(w) { 3 } else if self.about.contains(w) { 4 } else { return None }); }
        Some(worst)
    }
}

/// `at`, here and below: the place in the list that was picked before the search.
#[derive(Default)]
pub struct Find { pub on: bool, /** Opened from the folders, so Esc goes back there. */ pub home: bool, pub words: String, /** Places in the list of songs, best first. */ pub hits: Vec<u32>, pub pick: usize, all: Vec<Entry> }
impl Find {
    /// The songs in the order of the list: when the search opens, and when that order changes.
    pub fn fill(&mut self, all: Vec<Entry>, at: usize) { let was = self.pick; self.all = all; self.look(at); if !self.words.is_empty() { self.pick = was.min(self.hits.len().max(1) - 1); } }
    /// The place in the list of the picked one.
    pub fn at(&self) -> Option<usize> { self.hits.get(self.pick).map(|h| *h as usize) }
    fn look(&mut self, at: usize) {
        let w = fold(&self.words); self.pick = 0;
        if w.is_empty() { self.hits = (0..self.all.len() as u32).collect(); self.pick = at; return; }
        let mut v: Vec<(u8, u32)> = self.all.iter().enumerate().filter_map(|(i, e)| Some((e.rank(&w)?, i as u32))).collect();
        v.sort(); self.hits = v.into_iter().map(|h| h.1).collect();
    }
    /// A letter, or none to take the last one away.
    pub fn key(&mut self, c: Option<char>, at: usize) {
        match c {
            Some(c) => { if self.words.len() >= 40 || c == ' ' && (self.words.is_empty() || self.words.ends_with(' ')) { return; } self.words.push(c); if c == ' ' { return; } }
            None => if self.words.pop().is_none_or(|c| c == ' ') { return; }
        }
        self.look(at);
    }
    pub fn go(&mut self, by: i32) { if !self.hits.is_empty() { self.pick = (self.pick as i32 + by).rem_euclid(self.hits.len() as i32) as usize; } }
}

/// The folders of the songs: a name and how many, all songs first, then the largest first. A song belongs to the folder right
/// in the music folder, however deep it lies; one that lies in none is only among all songs. The playlists are further
/// shelves behind the folders. Their names begin with a slash, so that a folder of the same name is never meant.
#[derive(Default)]
pub struct Shelves { pub list: Vec<(String, usize)>, of: Vec<usize>, /** Where the music plays from: next and back stay in it. */ pub from: usize, /** The playlists: name and songs, as they were added. */ pub lists: Vec<(String, Vec<u32>)>, bad: Vec<String> }
impl Shelves {
    /// The top folder of a song, from its path in the music folder.
    pub fn top(path: &str) -> &str { path.split_once('/').map_or("", |p| p.0) }
    pub fn new(tops: &[&str], from: &str) -> Shelves {
        let mut n = std::collections::BTreeMap::<&str, usize>::new(); for t in tops.iter().filter(|t| !t.is_empty()) { *n.entry(t).or_default() += 1; }
        let mut v: Vec<(&str, usize)> = n.into_iter().collect(); v.sort_by_key(|e| std::cmp::Reverse(e.1));
        let of = tops.iter().map(|t| v.iter().position(|e| e.0 == *t).map_or(0, |i| i + 1)).collect();
        let mut s = Shelves { list: std::iter::once(("All songs".into(), tops.len())).chain(v.into_iter().map(|e| (e.0.to_string(), e.1))).collect(), of, from: 0, lists: vec![], bad: vec![] };
        s.from = s.named(from); s
    }
    /// With the playlists. Bad: names that no new one may have.
    pub fn with(self, lists: Vec<(String, Vec<u32>)>, bad: Vec<String>, from: &str) -> Shelves { let mut s = Shelves { lists, bad, ..self }; s.from = s.named(from); s }
    /// Which playlist a shelf is, if it is one; and the other way round.
    pub fn playlist(&self, shelf: usize) -> Option<usize> { shelf.checked_sub(self.list.len()).filter(|k| *k < self.lists.len()) }
    pub fn shelf(&self, playlist: usize) -> usize { self.list.len() + playlist }
    pub fn has(&self, playlist: usize, song: u32) -> bool { self.lists.get(playlist).is_some_and(|l| l.1.contains(&song)) }
    /// The shelf that shows as the playing one: the playlist it plays from, or else the folder of the song.
    pub fn on(&self, song: usize) -> usize { if self.playlist(self.from).is_some() { self.from } else { self.of(song) } }
    /// A typed name as the file will have it, or what is wrong with it. But: the playlist that gets it, if it is there already.
    pub fn fits(&self, name: &str, but: Option<usize>) -> Result<String, &'static str> {
        let n = crate::lists::safe(name); if n.is_empty() { return Err("type a name first"); } let l = n.to_lowercase();
        if self.lists.iter().enumerate().any(|(k, e)| Some(k) != but && e.0[1..].to_lowercase() == l) || self.bad.iter().any(|b| b.to_lowercase() == l) { Err("there is one with this name") } else { Ok(n) }
    }
    /// The folder of a song, 0 for none.
    pub fn of(&self, song: usize) -> usize { self.of.get(song).copied().unwrap_or(0) }
    pub fn named(&self, name: &str) -> usize { if name.starts_with('/') { return self.lists.iter().position(|e| e.0 == name).map_or(0, |k| self.shelf(k)); } self.list.iter().skip(1).position(|e| e.0 == name).map_or(0, |i| i + 1) }
    /// The name of a folder, empty for all songs: to find it again when the folders change, and at the next start.
    pub fn name(&self, i: usize) -> &str { if let Some(k) = self.playlist(i) { &self.lists[k].0 } else if i == 0 { "" } else { self.list.get(i).map_or("", |e| &e.0) } }
    /// The same to be read.
    pub fn title(&self, i: usize) -> &str { self.name(i).trim_start_matches('/') }
    /// Only what is on this shelf, in the same order. Added: a playlist has its own order, the one in which the songs came in.
    pub fn only<T>(&self, shelf: usize, added: bool, all: (Vec<u32>, Vec<T>)) -> (Vec<u32>, Vec<T>) {
        if let Some(k) = self.playlist(shelf) {
            let at: std::collections::HashMap<u32, usize> = self.lists[k].1.iter().enumerate().map(|(i, s)| (*s, i)).collect();
            let mut v: Vec<(u32, T)> = all.0.into_iter().zip(all.1).filter(|e| at.contains_key(&e.0)).collect(); if added { v.sort_by_key(|e| at[&e.0]); } return v.into_iter().unzip();
        }
        if shelf == 0 { all } else { all.0.into_iter().zip(all.1).filter(|e| self.of(e.0 as usize) == shelf).unzip() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn best_first_all_words_no_accents() {
        assert_eq!(fold("  Déjà Vu (Don't) — ŁÓDŹ_01!"), "deja vu dont lodz 01"); assert_eq!(fold("夜に駆ける"), "夜に駆ける");
        let s = [("City of Tears", "Christopher Larkin", "Hollow Knight"), ("Tears in Heaven", "", "old"), ("Frontiers", "", "tea"), ("Beyoncé live", "Someone", "steam")];
        let mut f = Find { on: true, ..Default::default() }; f.fill(s.iter().map(|e| Entry::new(e.0, e.1, e.2)).collect(), 2); assert_eq!((f.hits.len(), f.pick, f.at()), (4, 2, Some(2)));
        let say = |f: &mut Find, t: &str| { while !f.words.is_empty() { f.key(None, 2); } for c in t.chars() { f.key(Some(c), 2); } f.hits.clone() };
        assert_eq!(say(&mut f, "tea"), [1, 0, 2, 3]); assert_eq!(say(&mut f, "beyonce"), [3]); assert_eq!(say(&mut f, "tears  city "), [0]); assert_eq!(say(&mut f, "knight tears"), [0]);
        assert!(say(&mut f, "knight heaven").is_empty()); assert_eq!(f.at(), None); f.go(1);
        assert_eq!(say(&mut f, ""), [0, 1, 2, 3]); assert_eq!(f.at(), Some(2)); f.go(1); f.go(1); assert_eq!(f.at(), Some(0));
        assert_eq!(Entry::new("éa夜tea", "", "").rank("tea"), Some(3)); assert_eq!(Entry::new("", "", "").rank("a"), None);
    }
    #[test]
    fn folders_largest_first() {
        let p = ["b/1.mp3", "a/c/2.mp3", "3.mp3", "b/4.mp3", "c/5.mp3"]; let s = Shelves::new(&p.map(Shelves::top), "c");
        assert_eq!(s.list, [("All songs".into(), 5), ("b".into(), 2), ("a".into(), 1), ("c".into(), 1)]); assert_eq!([0, 1, 2, 3, 4].map(|i| s.of(i)), [1, 2, 0, 1, 3]); assert_eq!((s.from, s.name(3), s.name(0), s.named("gone")), (3, "c", "", 0));
        let all = || (vec![4, 3, 2, 1, 0], vec!["e", "d", "c", "b", "a"]); assert_eq!(s.only(1, true, all()), (vec![3, 0], vec!["d", "a"])); assert_eq!(s.only(0, true, all()), all());
    }
}
