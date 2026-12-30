//! The buttons of Bluetooth headphones. The system makes an input device for them, "NAME (AVRCP)", when they connect, and takes
//! it away when they are gone. Headphones in the jack have none, see wire.rs.
use crate::nav::Do;

#[derive(Default)]
pub struct Buds { watch: Option<i32>, dev: Option<i32> }
impl Buds {
    pub fn new() -> Buds {
        // SAFETY: plain calls with a path that ends in 0. Without the watch headphones that come later are not seen, no more.
        let watch = unsafe { let f = libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC); if f >= 0 { libc::inotify_add_watch(f, c"/dev/input".as_ptr(), libc::IN_CREATE | libc::IN_ATTRIB); } f };
        let mut b = Buds { watch: (watch >= 0).then_some(watch), dev: None }; b.find(); b
    }
    fn find(&mut self) {
        let all = std::fs::read_dir("/sys/class/input").into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("event"));
        let Some(d) = all.into_iter().find(|e| std::fs::read_to_string(e.path().join("device/name")).is_ok_and(|n| is_buds(&n))) else { return };
        self.dev = crate::open(&[format!("/dev/input/{}", d.file_name().to_string_lossy())], libc::O_RDONLY | libc::O_NONBLOCK | libc::O_CLOEXEC);
        if self.dev.is_some() { eprintln!("headphones: their buttons work"); }
    }
    /// Are such headphones connected?
    pub fn on(&self) -> bool { self.dev.is_some() }
    /// What to wait for besides the keyboard; -1: nothing.
    pub fn wait(&self) -> [i32; 2] { [self.dev.unwrap_or(-1), self.watch.unwrap_or(-1)] }
    /// The buttons that went down since the last time.
    pub fn read(&mut self) -> Vec<u16> {
        let (mut b, mut o) = ([0u8; 24 * 64], vec![]);
        // SAFETY: reads into our buffer, from our own files, which do not block.
        let mut get = |f: i32| unsafe { let n = libc::read(f, b.as_mut_ptr().cast(), b.len()); (n, if n < 0 { std::io::Error::last_os_error().raw_os_error() } else { None }, b) };
        if let Some(f) = self.dev { let (n, e, b) = get(f); if n > 0 { o = pressed(&b[..n as usize]); } else if e != Some(libc::EAGAIN) && e != Some(libc::EINTR) { unsafe { libc::close(f); } self.dev = None; eprintln!("headphones: gone"); } }
        if let Some(f) = self.watch { let mut new = false; while get(f).0 > 0 { new = true; } if new && self.dev.is_none() { self.find(); } }
        o
    }
}
fn is_buds(name: &str) -> bool { name.trim_end().ends_with("(AVRCP)") }
fn pressed(b: &[u8]) -> Vec<u16> { b.chunks_exact(24).filter(|e| e[16..18] == 1u16.to_ne_bytes() && e[20..24] == 1i32.to_ne_bytes()).map(|e| u16::from_ne_bytes([e[18], e[19]])).collect() }
/// What a button does. Headphones are not told whether music plays, so many of them send "play" every time: that is both.
/// "Pause" only ever pauses: they also send it when they are taken out of the ears, one after the other.
pub fn act(code: u16, playing: bool) -> Do {
    match code { 200 | 207 | 164 => Do::Play, 201 | 119 | 166 if playing => Do::Play, 163 => Do::Skip(1), 165 => Do::Skip(-1), 115 => Do::Volume(1), 114 => Do::Volume(-1), _ => Do::Nothing }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_buttons_of_headphones() {
        assert!(is_buds("Redmi Buds 6 Active (AVRCP)\n") && !is_buds("ES8389-Audio Headphones\n") && !is_buds("tca8418c\n"));
        let ev = |ty: u16, code: u16, val: i32| { let mut b = vec![0u8; 16]; b.extend(ty.to_ne_bytes()); b.extend(code.to_ne_bytes()); b.extend(val.to_ne_bytes()); b };
        assert_eq!(pressed(&[ev(1, 200, 1), ev(0, 0, 0), ev(1, 200, 0), ev(1, 163, 1), ev(4, 4, 1)].concat()), [200, 163]);
        assert_eq!([(200, true), (200, false), (201, true), (201, false), (163, true), (165, false), (115, true), (30, true)].map(|(c, p)| act(c, p)), [Do::Play, Do::Play, Do::Play, Do::Nothing, Do::Skip(1), Do::Skip(-1), Do::Volume(1), Do::Nothing]);
    }
}
