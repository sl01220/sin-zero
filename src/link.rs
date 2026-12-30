//! The line to the shell of Gh0st OS: it says when another app comes in front. Then the music plays on, but nothing is drawn
//! and no key is read until this app is in front again. Other launchers have no such line.
//! There the app makes its own: the launcher starts a small door, and the player runs beside it in a group of its own. The
//! launcher only waits for the door. On the way out the door closes, and the player plays on; the next door finds it again.
use std::os::fd::RawFd;
use std::sync::{Mutex, atomic::{AtomicBool, AtomicI32, Ordering::SeqCst}};

pub struct Link { behind: AtomicBool, /** Held while a picture is sent: "paused" is said only after it. */ draws: Mutex<()>, /** Wakes the main loop. */ bell: AtomicI32,
    /** Our own door is the shell. */ own: AtomicBool, /** Whether the music would play on without the door. */ stay: AtomicBool, /** The door closed for good. */ over: AtomicBool, /** The door that is open now. */ now: AtomicI32 }
pub static LINK: Link = Link::new();
impl Link {
    const fn new() -> Link { Link { behind: AtomicBool::new(false), draws: Mutex::new(()), bell: AtomicI32::new(-1), own: AtomicBool::new(false), stay: AtomicBool::new(false), over: AtomicBool::new(false), now: AtomicI32::new(-1) } }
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
    /// Behind, with no shell that could end us.
    pub fn alone(&self) -> bool { self.own.load(SeqCst) && self.behind() }
    /// From the main loop: does the music play on when the app is left?
    pub fn stays(&self, v: bool) { self.stay.store(v, SeqCst); }
    pub fn plays_on(&self) -> bool { self.own.load(SeqCst) && self.stay.load(SeqCst) }
    /// The last thing it does: back into the group of the door. The stock launcher clears away only what ended in there.
    pub fn home(&self) { let fd = self.now.load(SeqCst); if self.own.load(SeqCst) && !self.behind() && let Some(p) = peer(fd) { unsafe { libc::setpgid(0, libc::getpgid(p)); } } }
    pub fn over(&self) -> bool { self.over.load(SeqCst) }
    /// The app wants to close by itself: goes behind instead, if the music plays on. The door is let go only when nothing is drawn any more.
    pub fn go(&self) -> bool { let fd = self.now.load(SeqCst); let go = self.plays_on() && !self.behind() && fd >= 0; if go { self.put(true); say(fd, "paused"); } go }
    fn end(&self) { self.over.store(true, SeqCst); let one = 1u64.to_ne_bytes(); unsafe { libc::write(self.wait(), one.as_ptr().cast(), 8); } }
    /// Answers one door after the other, until one of them ends the app.
    fn host(&self, mut fd: RawFd, bell: RawFd) {
        loop {
            self.now.store(fd, SeqCst);
            // SAFETY: two valid pollfds, -1 is skipped; then numbers that are ours.
            unsafe {
                let mut p = [fd, bell].map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 }); if libc::poll(p.as_mut_ptr(), 2, -1) < 0 { continue; }
                if p[1].revents != 0 { let new = libc::accept4(bell, std::ptr::null_mut(), std::ptr::null_mut(), libc::SOCK_CLOEXEC); if new >= 0 { if fd >= 0 || peer(new).is_none() { libc::close(new); } else { fd = new; } } }
                if p[0].revents == 0 { continue; }
                match hear(fd).as_deref() {
                    Some(t) if t.starts_with("hello") => if t.split('\t').nth(1) == Some(VERSION) { say(fd, "hello"); } else { say(fd, "old"); return self.end(); },
                    Some("resume") => self.put(false),
                    Some("leave") => if self.stay.load(SeqCst) { self.put(true); say(fd, "paused"); } else { return self.end(); },
                    Some(_) => {}
                    // gone without a word while in front: it was ended by force, and so are we
                    None => { libc::close(fd); fd = -1; if !self.behind() { return self.end(); } }
                }
            }
        }
    }
    /// The way in. Comes back only in the player; the door itself waits here and then ends. Before any thread is started.
    pub fn door(&'static self, name: &str) {
        if std::env::var_os("GH0ST_SHELL_FD").is_some() { return; }
        let since = std::time::Instant::now();
        while since.elapsed().as_secs() < 8 {
            if let Some(fd) = join(name) { if greet(fd, 2500) { say(fd, "resume"); porter(fd); } unsafe { libc::close(fd); } }
            else if let Some(bell) = listen(name) {
                let mut p = [0i32; 2];
                // SAFETY: only this thread exists, so the child may go on as it is.
                unsafe {
                    if libc::socketpair(libc::AF_UNIX, libc::SOCK_SEQPACKET | libc::SOCK_CLOEXEC, 0, p.as_mut_ptr()) != 0 { return; }
                    match libc::fork() {
                        -1 => { libc::close(p[0]); libc::close(p[1]); libc::close(bell); return; }
                        0 => { libc::close(p[0]); libc::setpgid(0, 0); self.own.store(true, SeqCst); self.bell.store(libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK), SeqCst); let own = p[1]; std::thread::spawn(move || { self.host(own, bell); crate::STOP.store(true, SeqCst); self.end(); }); return; }
                        _ => { libc::close(p[1]); libc::close(bell); porter(p[0]); }
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        eprintln!("sin-zero: it is open already"); std::process::exit(1);
    }
    /// Before any other program is started, so that none of them gets the line too.
    pub fn start(&'static self) {
        let Some(fd) = std::env::var("GH0ST_SHELL_FD").ok().and_then(|v| v.parse::<RawFd>().ok()).filter(|f| *f > 2) else { return };
        // SAFETY: the shell gave this number to us alone; a wrong one only fails.
        let bell = unsafe { if libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) != 0 { return; } let f = libc::fcntl(fd, libc::F_GETFL); libc::fcntl(fd, libc::F_SETFL, f & !libc::O_NONBLOCK); libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK) };
        self.bell.store(bell, SeqCst); std::thread::spawn(move || self.serve(fd));
    }
}

const VERSION: &str = env!("CARGO_PKG_VERSION");
fn say(fd: RawFd, t: &str) { unsafe { libc::send(fd, t.as_ptr().cast(), t.len(), libc::MSG_NOSIGNAL); } }
/// The next word. None: the other side is gone.
fn hear(fd: RawFd) -> Option<String> {
    let mut b = [0u8; 256];
    loop { let n = unsafe { libc::recv(fd, b.as_mut_ptr().cast(), b.len(), 0) }; if n < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted { continue; } return (n > 0).then(|| String::from_utf8_lossy(&b[..n as usize]).into_owned()); }
}
/// The process on the other side, if it belongs to the same user.
fn peer(fd: RawFd) -> Option<i32> {
    // SAFETY: a plain struct of the size we say.
    unsafe { let mut c: libc::ucred = std::mem::zeroed(); let mut n = size_of::<libc::ucred>() as libc::socklen_t; (libc::getsockopt(fd, libc::SOL_SOCKET, libc::SO_PEERCRED, (&raw mut c).cast(), &mut n) == 0 && c.uid == libc::getuid()).then_some(c.pid) }
}
/// A name that is no file: it is gone with the player.
fn place(name: &str) -> (libc::sockaddr_un, libc::socklen_t) {
    let mut a: libc::sockaddr_un = unsafe { std::mem::zeroed() }; a.sun_family = libc::AF_UNIX as _;
    let n = format!("sin-zero {name}"); let n = &n.as_bytes()[..n.len().min(100)]; for (to, b) in a.sun_path[1..].iter_mut().zip(n) { *to = *b as _; }
    (a, (std::mem::offset_of!(libc::sockaddr_un, sun_path) + 1 + n.len()) as _)
}
fn socket(f: impl Fn(RawFd, *const libc::sockaddr, libc::socklen_t) -> bool, name: &str) -> Option<RawFd> {
    let (a, n) = place(name); let fd = unsafe { libc::socket(libc::AF_UNIX, libc::SOCK_SEQPACKET | libc::SOCK_CLOEXEC, 0) }; if fd < 0 { return None; }
    if f(fd, (&raw const a).cast(), n) { Some(fd) } else { unsafe { libc::close(fd); } None }
}
fn join(name: &str) -> Option<RawFd> { socket(|f, a, n| unsafe { libc::connect(f, a, n) == 0 }, name) }
fn listen(name: &str) -> Option<RawFd> { socket(|f, a, n| unsafe { libc::bind(f, a, n) == 0 && libc::listen(f, 2) == 0 }, name) }
fn ready(fd: RawFd, ms: i32) -> bool { let mut p = libc::pollfd { fd, events: libc::POLLIN, revents: 0 }; unsafe { libc::poll(&mut p, 1, ms) > 0 } }
/// Is it a player of this version? An older one ends by itself, and one that hangs is ended.
fn greet(fd: RawFd, ms: i32) -> bool {
    let Some(pid) = peer(fd) else { return false }; say(fd, &format!("hello\t{VERSION}"));
    if !ready(fd, ms) { eprintln!("the player does not answer: it is ended"); unsafe { libc::kill(pid, libc::SIGKILL); } return false; }
    hear(fd).as_deref() == Some("hello")
}
/// Stands where the launcher sees it until the app ends, or is left.
fn porter(fd: RawFd) -> ! {
    // SAFETY: plain calls on numbers that are ours.
    unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed(); for s in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] { libc::sigaddset(&mut set, s); } libc::sigprocmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
        let bell = libc::signalfd(-1, &set, libc::SFD_CLOEXEC); let mut asked = false;
        loop {
            let mut p = [fd, bell].map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 });
            // 2.7 s: the launcher waits for 3
            let n = libc::poll(p.as_mut_ptr(), if asked { 1 } else { 2 }, if asked { 2700 } else { -1 }); if n == 0 { std::process::exit(1); }
            if p[0].revents != 0 && matches!(hear(fd).as_deref(), None | Some("paused")) { std::process::exit(0); }
            if !asked && p[1].revents != 0 { asked = true; say(fd, "leave"); }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn left_and_found_again() {
        static L: Link = Link::new(); let name = format!("test {}", std::process::id()); let mut p = [0i32; 2]; unsafe { libc::socketpair(libc::AF_UNIX, libc::SOCK_SEQPACKET, 0, p.as_mut_ptr()); } let [door, own] = p;
        L.own.store(true, SeqCst); L.bell.store(unsafe { libc::eventfd(0, libc::EFD_NONBLOCK) }, SeqCst); assert!(join(&name).is_none()); let bell = listen(&name).unwrap(); assert!(listen(&name).is_none()); let t = std::thread::spawn(move || L.host(own, bell));
        // one door at a time
        let two = join(&name).unwrap(); assert!(!greet(two, 2000)); unsafe { libc::close(two); }
        L.stays(true); say(door, "leave"); assert_eq!(hear(door).as_deref(), Some("paused")); assert!(L.alone() && L.draw(|| 1).is_none()); unsafe { libc::close(door); }
        for _ in 0..3 { std::thread::sleep(std::time::Duration::from_millis(30)); let d = join(&name).unwrap(); assert!(greet(d, 2000)); say(d, "resume"); std::thread::sleep(std::time::Duration::from_millis(30)); assert!(!L.behind() && !L.over()); say(d, "leave"); assert_eq!(hear(d).as_deref(), Some("paused")); unsafe { libc::close(d); } }
        // it closes by itself: the same way out
        std::thread::sleep(std::time::Duration::from_millis(30)); let d = join(&name).unwrap(); assert!(greet(d, 2000) && !L.go()); say(d, "resume"); std::thread::sleep(std::time::Duration::from_millis(30)); assert!(L.go() && !L.go()); assert_eq!(hear(d).as_deref(), Some("paused")); unsafe { libc::close(d); }
        // with the music paused leaving is the end
        std::thread::sleep(std::time::Duration::from_millis(30)); let d = join(&name).unwrap(); assert!(greet(d, 2000)); say(d, "resume"); L.stays(false); say(d, "leave"); t.join().unwrap(); assert!(L.over());
    }
    #[test]
    fn a_door_ended_by_force_or_of_another_version_ends_it() {
        for old in [false, true] {
            let l: &'static Link = Box::leak(Box::new(Link::new())); l.own.store(true, SeqCst); l.stays(true); let mut p = [0i32; 2]; unsafe { libc::socketpair(libc::AF_UNIX, libc::SOCK_SEQPACKET, 0, p.as_mut_ptr()); } let [door, own] = p; let bell = listen(&format!("force {old} {}", std::process::id())).unwrap();
            let t = std::thread::spawn(move || l.host(own, bell)); if old { say(door, "hello\t0.0.1"); assert_eq!(hear(door).as_deref(), Some("old")); } else { unsafe { libc::close(door); } } t.join().unwrap(); assert!(l.over());
        }
    }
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
