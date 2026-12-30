//! The panel and finding devices, as Gh0st and the stock launcher name them.
use crate::gfx::*;
use std::os::fd::RawFd;
use std::time::{Duration, Instant};

pub fn env_paths(names: &[&str], rest: &[&str]) -> Vec<String> {
    names.iter().filter_map(|n| std::env::var(n).ok()).filter(|s| !s.is_empty()).chain(rest.iter().map(|s| s.to_string())).collect()
}
pub fn open(paths: &[String], flags: i32) -> Option<RawFd> {
    paths.iter().find_map(|p| {
        let c = std::ffi::CString::new(p.as_str()).ok()?;
        // SAFETY: a NUL-terminated path; the result is checked.
        let fd = unsafe { libc::open(c.as_ptr(), flags | libc::O_CLOEXEC) };
        (fd >= 0).then_some(fd)
    })
}

/// Dark on the CardputerZero. Never 0: that switches the light's control off, and it stays fully on.
const DARK: u32 = 1;
/// At 1 the light still glows at 1 %. The chip that makes its pulses can do 0 with the control left on, which the
/// driver has no way to ask for. Written only if the chip holds exactly the driver's 1 %; else the glow stays.
/// The next brightness from the driver replaces it.
fn glow_out() -> Option<()> {
    let own = std::fs::read_link("/sys/bus/i2c/devices/1-004f/driver").ok()?;
    if !own.ends_with("m5ioe1-gpio") { return None; }
    let fd = open(&["/dev/i2c-1".into()], libc::O_RDWR)?;
    #[repr(C)] struct Msg { addr: u16, flags: u16, len: u16, buf: *mut u8 }
    #[repr(C)] struct All { msgs: *mut Msg, n: u32 }
    let talk = |m: &mut [Msg]| { let mut a = All { msgs: m.as_mut_ptr(), n: m.len() as u32 }; // SAFETY: I2C_RDWR with valid messages whose buffers outlive the call.
        unsafe { libc::ioctl(fd, 0x0707, &mut a) >= 0 } };
    let read = |r: u8| { let (mut r, mut v) = ([r], [0u8]); talk(&mut [Msg { addr: 0x4f, flags: 0, len: 1, buf: r.as_mut_ptr() }, Msg { addr: 0x4f, flags: 1, len: 1, buf: v.as_mut_ptr() }]).then_some(v[0]) };
    // 0x21 low byte of the pulse, 0x22 high bits and 0x80 for on
    let done = if (read(0x21), read(0x22)) == (Some(0x29), Some(0x80)) { let mut w = [0x21u8, 0]; talk(&mut [Msg { addr: 0x4f, flags: 0, len: 2, buf: w.as_mut_ptr() }]) } else { false };
    // SAFETY: fd is ours.
    unsafe { libc::close(fd); }
    done.then_some(())
}
/// Brings the light back when the app is gone without doing it, killed or crashed: a small shell that waits for the
/// pipe from the app to close. The kernel closes it, however the app ends. Does nothing if the light is on by then.
fn guard(file: &str, usual: &str) -> Option<std::process::Child> {
    use std::os::unix::process::CommandExt;
    std::process::Command::new("sh").args(["-c", r#"trap '' TERM INT HUP; read -r x; read -r now < "$1"; [ "$now" -le 1 ] && echo "$2" > "$1""#, "light", file, usual])
        .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).process_group(0).spawn().ok()
}
/// The light behind the screen. Off, it saves more than anything else; the music plays on.
pub struct Light { file: Option<String>, was: Option<String>, max: u32, guard: Option<std::process::Child> }
impl Light {
    pub fn find() -> Light {
        let file = std::fs::read_dir("/sys/class/backlight").into_iter().flatten().flatten().map(|e| e.path().join("brightness").to_string_lossy().into_owned()).find(|p| std::fs::OpenOptions::new().write(true).open(p).is_ok());
        let max = file.as_ref().and_then(|f| std::fs::read_to_string(f.replace("/brightness", "/max_brightness")).ok()).and_then(|t| t.trim().parse().ok()).unwrap_or(100).max(1);
        // left dark by an app that was killed: give it its light back
        let l = Light { file, was: None, max, guard: None };
        if let Some(f) = &l.file && l.level().is_some_and(|v| v <= DARK) { let _ = std::fs::write(f, l.usual()); }
        l
    }
    fn level(&self) -> Option<u32> { std::fs::read_to_string(self.file.as_ref()?).ok()?.trim().parse().ok() }
    fn usual(&self) -> String { (self.max * 3 / 4).max(DARK + 1).to_string() }
    /// In percent of the brightest.
    pub fn percent(&self) -> Option<i32> { self.level().map(|v| ((v * 100 + self.max / 2) / self.max) as i32) }
    /// Only when the user asks for it. In the dark it waits for the light.
    pub fn set(&mut self, percent: i32) {
        let v = ((percent.clamp(10, 100) as u32 * self.max + 50) / 100).max(1).to_string();
        if self.dark() { self.was = Some(v); } else if let Some(f) = &self.file { let _ = std::fs::write(f, v); }
    }
    pub fn can(&self) -> bool { self.file.is_some() }
    pub fn dark(&self) -> bool { self.was.is_some() }
    /// False when this device does not let an app do it.
    pub fn off(&mut self) -> bool {
        let Some(f) = &self.file else { return false };
        if self.dark() { return true; }
        let Some(v) = self.level() else { return false };
        if std::fs::write(f, DARK.to_string()).is_err() { return false; }
        self.was = Some(if v > DARK { v.to_string() } else { self.usual() });
        // the last glow goes only when something is there to bring the light back
        self.guard = guard(f, self.was.as_ref().unwrap());
        if self.guard.is_some() { glow_out(); }
        true
    }
    pub fn on(&mut self) { if let (Some(f), Some(v)) = (&self.file, self.was.take()) { let _ = std::fs::write(f, v); }
        // the light is on, so the guard only ends
        if let Some(mut g) = self.guard.take() { drop(g.stdin.take()); let _ = g.wait(); }
    }
}
/// However the app ends, the light comes back.
impl Drop for Light { fn drop(&mut self) { self.on(); } }

pub struct Screen { fd: RawFd, stride: usize, off: (usize, usize), last: Vec<u16>, now: Vec<u16>, pub all: bool, mem: *mut u16, free_at: Instant }
impl Screen {
    pub fn open() -> Result<Screen, String> {
        let fd = open(&env_paths(&["LV_LINUX_FBDEV_DEVICE", "APPLAUNCH_LINUX_FBDEV_DEVICE"], &["/dev/fb_lcd"]), libc::O_RDWR).ok_or("no screen")?;
        let (mut v, mut x) = ([0u32; 40], [0u8; 80]);
        // SAFETY: fb_var_screeninfo is 160 bytes, fb_fix_screeninfo at most 80.
        if unsafe { libc::ioctl(fd, 0x4600, v.as_mut_ptr()) != 0 || libc::ioctl(fd, 0x4602, x.as_mut_ptr()) != 0 } { return Err("can't read the screen's size".into()); }
        if v[6] != 16 || (v[0] as i32) < W || (v[1] as i32) < H { return Err(format!("needs a {W}x{H} 16-bit screen, this is {}x{} at {}", v[0], v[1], v[6])); }
        // line_length sits after id[16], smem_start (long), smem_len, type, type_aux, visual (u32), three u16
        let stride = u32::from_ne_bytes(x[48..52].try_into().unwrap()) as usize;
        let off = ((v[0] as usize - W as usize) / 2, (v[1] as usize - H as usize) / 2);
        let len = stride * v[1] as usize;
        // SAFETY: maps the screen's own memory, as long as the driver says it is.
        let mem = unsafe { libc::mmap(std::ptr::null_mut(), len, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, fd, 0) };
        if mem == libc::MAP_FAILED { return Err("can't map the screen".into()); }
        Ok(Screen { mem: mem.cast(), fd, stride, off, last: vec![0; (W * H) as usize], now: vec![0; (W * H) as usize], all: true, free_at: Instant::now() })
    }
    /// Sends the rows that changed. `wait` returns once the panel is ready for more.
    /// While another app is in front nothing is sent, and then the whole screen.
    pub fn show(&mut self, cv: &Canvas) -> bool { crate::link::LINK.draw(|| self.send(cv)).unwrap_or_else(|| { self.all = true; false }) }
    fn send(&mut self, cv: &Canvas) -> bool {
        let w = W as usize;
        for (i, o) in self.now.iter_mut().enumerate() { *o = to565(cv.px[i]); }
        let same = |s: &Screen, y: usize| !s.all && s.last[y * w..(y + 1) * w] == s.now[y * w..(y + 1) * w];
        let (mut y, mut any) = (0, false);
        let (mut first, mut end) = (H as usize, 0);
        self.wait(0);
        while y < H as usize {
            if same(self, y) { y += 1; continue; }
            // SAFETY: the row lies inside the mapping: open() checked the size, off centres it.
            let row = unsafe { std::slice::from_raw_parts_mut(self.mem.add(((y + self.off.1) * self.stride + self.off.0 * 2) / 2), w) };
            row.copy_from_slice(&self.now[y * w..(y + 1) * w]);
            self.last[y * w..(y + 1) * w].copy_from_slice(&self.now[y * w..(y + 1) * w]);
            (first, end) = (first.min(y), y + 1);
            (any, y) = (true, y + 1);
        }
        self.all = false;
        // SAFETY: fd is ours. The driver only sees writes to its mapped memory, and without this it
        // waits 50 ms before it sends them.
        if any { unsafe { libc::fsync(self.fd); } }
        // The driver sends from the first changed row to the last, and does not say when it is done.
        // A full screen takes 24.8 ms on stock (measured). Drawing sooner would only waste frames.
        if any { self.free_at = Instant::now() + Duration::from_micros(FRAME_BASE + FRAME_ROW * (end - first) as u64); }
        any
    }
    /// Sleeps until `lead` microseconds before the panel is free: the next picture is drawn while
    /// the last one is still on its way, and `show` waits out the rest.
    pub fn wait(&self, lead: u64) { std::thread::sleep(self.free_at.saturating_duration_since(Instant::now() + Duration::from_micros(lead))); }
}
const FRAME_BASE: u64 = 1500;
const FRAME_ROW: u64 = 137;


#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_light_comes_back_after_a_kill() {
        let f = std::env::temp_dir().join(format!("sin-light-{}", std::process::id())); let f = f.to_str().unwrap();
        // the app is gone while dark; TERM first, as when a whole group is stopped
        std::fs::write(f, "1\n").unwrap(); let mut g = guard(f, "60").unwrap(); std::thread::sleep(Duration::from_millis(200));
        unsafe { libc::kill(g.id() as i32, libc::SIGTERM); } std::thread::sleep(Duration::from_millis(50));
        assert_eq!(std::fs::read_to_string(f).unwrap(), "1\n"); drop(g.stdin.take()); g.wait().unwrap(); assert_eq!(std::fs::read_to_string(f).unwrap(), "60\n");
        // off and on again: its own brightness is back, and nobody writes another one
        std::fs::write(f, "40").unwrap(); let mut l = Light { file: Some(f.into()), was: None, max: 100, guard: None };
        assert!(l.off() && l.dark()); assert_eq!(std::fs::read_to_string(f).unwrap(), "1"); l.on(); assert_eq!(std::fs::read_to_string(f).unwrap(), "40"); assert!(l.guard.is_none());
        std::fs::remove_file(f).unwrap();
    }
}
