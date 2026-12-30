//! The line to the shell of Gh0st OS: it says when another app comes in front. Then the music plays on, but nothing is drawn
//! and no key is read until this app is in front again. On stock firmware there is no such line, and nothing here happens.
use std::os::fd::RawFd;
use std::sync::{Mutex, atomic::{AtomicBool, AtomicI32, Ordering::SeqCst}};

pub struct Link { behind: AtomicBool, /** Held while a picture is sent: "paused" is said only after it. */ draws: Mutex<()>, /** Wakes the main loop. */ bell: AtomicI32 }
pub static LINK: Link = Link::new();
impl Link {
    const fn new() -> Link { Link { behind: AtomicBool::new(false), draws: Mutex::new(()), bell: AtomicI32::new(-1) } }
    pub fn behind(&self) -> bool { self.behind.load(SeqCst) }
    /// Runs this only while the app is in front, and nobody takes the screen away meanwhile.
    pub fn draw<T>(&self, f: impl FnOnce() -> T) -> Option<T> { let _g = self.draws.lock().unwrap_or_else(|e| e.into_inner()); (!self.behind()).then(f) }
    /// Ready to read when something changed. -1: there is no shell.
    pub fn wait(&self) -> RawFd { self.bell.load(SeqCst) }
    pub fn heard(&self) { let mut b = [0u8; 8]; let fd = self.wait(); if fd >= 0 { unsafe { libc::read(fd, b.as_mut_ptr().cast(), 8); } } }
    fn put(&self, v: bool) { let g = self.draws.lock().unwrap_or_else(|e| e.into_inner()); self.behind.store(v, SeqCst); drop(g); let one = 1u64.to_ne_bytes(); unsafe { libc::write(self.wait(), one.as_ptr().cast(), 8); } }
    /// Answers the shell until it is gone.
    fn serve(&self, fd: RawFd) {
        let say = |t: &str| unsafe { libc::send(fd, t.as_ptr().cast(), t.len(), libc::MSG_NOSIGNAL); }; let mut b = [0u8; 8192];
        loop {
            let n = unsafe { libc::recv(fd, b.as_mut_ptr().cast(), b.len(), 0) };
            if n < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted { continue; } if n <= 0 { break; }
            match b[..n as usize].split(|c| *c == b'\t').next().unwrap_or(&[]) { b"hello" => say("hello\t5"), b"pause" => { self.put(true); say("paused"); } b"resume" => self.put(false), _ => {} }
        }
        // no shell any more: nobody would ever say resume
        if self.behind() { self.put(false); }
    }
    /// Before any other program is started, so that none of them gets the line too.
    pub fn start(&'static self) {
        let Some(fd) = std::env::var("GH0ST_SHELL_FD").ok().and_then(|v| v.parse::<RawFd>().ok()).filter(|f| *f > 2) else { return };
        // SAFETY: the shell gave this number to us alone; a wrong one only fails.
        let bell = unsafe { if libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) != 0 { return; } let f = libc::fcntl(fd, libc::F_GETFL); libc::fcntl(fd, libc::F_SETFL, f & !libc::O_NONBLOCK); libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK) };
        self.bell.store(bell, SeqCst); std::thread::spawn(move || self.serve(fd));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn behind_and_in_front_again() {
        static L: Link = Link::new(); let mut p = [0i32; 2]; unsafe { libc::socketpair(libc::AF_UNIX, libc::SOCK_SEQPACKET, 0, p.as_mut_ptr()); } let [shell, own] = p;
        let say = |t: &str| unsafe { libc::send(shell, t.as_ptr().cast(), t.len(), 0); }; let hear = || { let mut b = [0u8; 99]; let n = unsafe { libc::recv(shell, b.as_mut_ptr().cast(), 99, 0) }; String::from_utf8(b[..n as usize].to_vec()).unwrap() };
        L.bell.store(unsafe { libc::eventfd(0, libc::EFD_NONBLOCK) }, SeqCst); let t = std::thread::spawn(move || L.serve(own));
        say("hello\t5\tkeys\tbar"); assert_eq!(hear(), "hello\t5"); assert_eq!(L.draw(|| 1), Some(1)); say("what\tis this");
        // a picture on its way is finished first
        L.draw(|| { say("pause"); std::thread::sleep(std::time::Duration::from_millis(60)); assert!(!L.behind()); }); assert_eq!(hear(), "paused"); assert!(L.behind() && L.draw(|| 1).is_none());
        say("resume"); say("hello\t5"); hear(); assert!(!L.behind()); say("pause"); hear(); unsafe { libc::close(shell); } t.join().unwrap(); assert!(!L.behind());
    }
}
