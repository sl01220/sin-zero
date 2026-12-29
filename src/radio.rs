//! Battery saver: in the dark, on battery, Wi-Fi and Bluetooth rest while nothing uses them. They come back with the light,
//! on the plug, when the battery is nearly empty, and however the app ends.
use std::{collections::HashSet, fs::{read_dir, read_to_string}, io::Write, path::PathBuf, process::{Child, Command, Stdio}, time::{Duration, Instant}};

/// How often it looks, and what the Wi-Fi may carry in that time and still count as unused: a quiet CPZ has about 60 kB,
/// a song from the net more than 400.
const LOOK: Duration = Duration::from_secs(30);
const QUIET: u64 = 150_000;
/// A battery that dies would leave the radios off at the next start: below this they are on.
const LOW: u8 = 10;
const BT: u8 = 2;
/// By then the system has written down the state of a radio.
const KEPT: Duration = Duration::from_millis(300);
#[derive(Clone, PartialEq, Debug)]
struct Radio { id: u32, kind: u8, name: String }
pub struct Radios { sys: String, net: String, dev: String, mark: PathBuf, homes: fn() -> Vec<(Vec<u8>, String)>, off: Vec<Radio>, guard: Option<Child>, seen: Option<(Instant, u64)> }
/// One order for the kernel: struct rfkill_event with 2 for "change this one".
fn order(r: &Radio, block: bool) -> [u8; 8] { let i = r.id.to_ne_bytes(); [i[0], i[1], i[2], i[3], r.kind, 2, block as u8, 0] }
fn tell(dev: &str, r: &Radio, block: bool) -> bool { std::fs::OpenOptions::new().write(true).append(cfg!(test)).open(dev).and_then(|mut f| f.write_all(&order(r, block))).is_ok() }
impl Radios {
    /// `mark`: a file that is there while radios are off, for the case that the whole device lost its power.
    pub fn new(mark: PathBuf) -> Radios {
        let mut r = Radios { sys: "/sys/class".into(), net: "/proc/net".into(), dev: "/dev/rfkill".into(), mark, homes, off: vec![], guard: None, seen: None };
        r.left_off(); r
    }
    fn left_off(&mut self) {
        let Ok(t) = read_to_string(&self.mark) else { return };
        for (r, soft) in self.all() { if soft && t.split_whitespace().any(|k| k.parse() == Ok(r.kind)) { tell(&self.dev, &r, false); } }
        let _ = std::fs::remove_file(&self.mark);
    }
    /// Wi-Fi and Bluetooth of this device, and whether each is switched off already.
    fn all(&self) -> Vec<(Radio, bool)> {
        read_dir(format!("{}/rfkill", self.sys)).into_iter().flatten().flatten().filter_map(|e| {
            let get = |f: &str| read_to_string(e.path().join(f)).map(|t| t.trim().to_string()).unwrap_or_default();
            let kind = match get("type").as_str() { "wlan" => 1, "bluetooth" => BT, _ => return None };
            Some((Radio { id: e.file_name().to_str()?.strip_prefix("rfkill")?.parse().ok()?, kind, name: get("name") }, get("soft") == "1"))
        }).collect()
    }
    /// Call it with every turn of the loop. `rest`: the screen is dark and the user wants this. `power`: percent, on the plug.
    pub fn tick(&mut self, rest: bool, power: impl Fn() -> Option<(u8, bool)>) {
        if !rest { self.seen = None; if !self.off.is_empty() { self.on(true); } return; }
        if self.seen.is_some_and(|s| s.0.elapsed() < LOOK) { return; }
        let (now, before) = (self.traffic(), self.seen); self.seen = Some((Instant::now(), now));
        if !power().is_some_and(|(p, plug)| p > LOW && !plug) { if !self.off.is_empty() { self.on(true); } return; }
        // the first look only counts
        let Some((_, was)) = before else { return };
        let wifi = now.saturating_sub(was) < QUIET && !self.called();
        let more: Vec<Radio> = self.all().into_iter().filter(|(r, soft)| !soft && !self.off.contains(r) && if r.kind == BT { !self.talks(&r.name) } else { wifi }).map(|r| r.0).collect();
        if !more.is_empty() { self.rest(more); }
    }
    fn traffic(&self) -> u64 {
        read_dir(format!("{}/net", self.sys)).into_iter().flatten().flatten().filter(|e| e.path().join("phy80211").exists())
            .flat_map(|e| ["rx_bytes", "tx_bytes"].map(|f| read_to_string(e.path().join("statistics").join(f)).ok().and_then(|t| t.trim().parse::<u64>().ok()).unwrap_or(0))).sum()
    }
    /// A headset or a keyboard is connected: the kernel shows it as hci0:11.
    fn talks(&self, hci: &str) -> bool { read_dir(format!("{}/bluetooth", self.sys)).into_iter().flatten().flatten().any(|e| e.file_name().to_string_lossy().starts_with(&format!("{hci}:"))) }
    /// Somebody is connected to this device from outside and not over a cable: a terminal, a picture of the screen.
    fn called(&self) -> bool {
        let lines: Vec<(Vec<u8>, u16, u8)> = ["tcp", "tcp6"].iter().filter_map(|f| read_to_string(format!("{}/{f}", self.net)).ok()).flat_map(|t| t.lines().filter_map(line).collect::<Vec<_>>()).collect();
        let open: HashSet<u16> = lines.iter().filter(|l| l.2 == 10).map(|l| l.1).collect(); let homes = (self.homes)();
        lines.iter().any(|(ip, port, state)| *state == 1 && open.contains(port) && !homes.iter().any(|h| h.0 == *ip && ["lo", "eth", "en", "usb"].iter().any(|n| h.1.starts_with(n))))
    }
    fn rest(&mut self, more: Vec<Radio>) {
        let all: Vec<Radio> = self.off.iter().cloned().chain(more.iter().cloned()).collect();
        // first who brings them back, then off
        let Some(g) = guard(&self.dev, &self.mark, &all) else { return };
        if let Some(mut old) = self.guard.replace(g) { let _ = old.kill(); let _ = old.wait(); }
        // on the card before anything is off: the system keeps the state of its radios too, and the power may go at any moment
        let _ = std::fs::File::create(&self.mark).and_then(|mut f| { f.write_all(all.iter().map(|r| format!("{} ", r.kind)).collect::<String>().as_bytes())?; f.sync_all() });
        for r in &more { if tell(&self.dev, r, true) { eprintln!("radio {} off", r.name); } }
        self.off = all;
    }
    /// `aside`: not in the way of the light, which comes on at the same moment.
    fn on(&mut self, aside: bool) {
        let (off, dev, mark, g) = (std::mem::take(&mut self.off), self.dev.clone(), self.mark.clone(), self.guard.take());
        let work = move || {
            for r in &off { tell(&dev, r, false); }
            eprintln!("radios on: {}", off.iter().map(|r| r.name.as_str()).collect::<Vec<_>>().join(" "));
            // the system writes down that they are on; only then the mark may go, or a power cut now would leave them off
            std::thread::sleep(KEPT); let _ = std::fs::remove_file(mark);
            if let Some(mut g) = g { let _ = g.kill(); let _ = g.wait(); }
        };
        if aside { std::thread::spawn(work); } else { work(); }
    }
}
impl Drop for Radios { fn drop(&mut self) { if !self.off.is_empty() { self.on(false); } } }
/// Waits for the pipe from the app to close, as it does however the app ends, and brings the radios back.
fn guard(dev: &str, mark: &std::path::Path, all: &[Radio]) -> Option<Child> {
    use std::os::unix::process::CommandExt;
    let say = all.iter().map(|r| order(r, false).iter().map(|b| format!("\\{b:03o}")).collect::<String>());
    Command::new("sh").args(["-c", r#"trap '' TERM INT HUP; read -r x; d="$1"; m="$2"; shift 2; for o; do printf "$o" >> "$d"; done; sleep 0.3; rm -f "$m""#, "radio", dev]).arg(mark).args(say)
        .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0).spawn().ok()
}
/// Local address, local port and state of a line of /proc/net/tcp.
fn line(l: &str) -> Option<(Vec<u8>, u16, u8)> {
    let v: Vec<&str> = l.split_whitespace().take(4).collect(); let (ip, port) = v.get(1)?.split_once(':')?;
    let mut b: Vec<u8> = (0..ip.len() / 8).filter_map(|i| u32::from_str_radix(ip.get(i * 8..i * 8 + 8)?, 16).ok()).flat_map(u32::to_ne_bytes).collect();
    if b.len() == 16 && b[..12] == [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 255, 255] { b.drain(..12); }
    Some((b, u16::from_str_radix(port, 16).ok()?, u8::from_str_radix(v.get(3)?, 16).ok()?))
}
/// The addresses of this device, and the network each belongs to.
fn homes() -> Vec<(Vec<u8>, String)> {
    let mut o = vec![]; let mut first = std::ptr::null_mut();
    // SAFETY: the list is read before it is given back; the family says how long each address is.
    unsafe {
        if libc::getifaddrs(&mut first) != 0 { return o; }
        let mut p = first;
        while let Some(a) = p.as_ref() {
            p = a.ifa_next; if a.ifa_addr.is_null() { continue; }
            let ip = match (*a.ifa_addr).sa_family as i32 { libc::AF_INET => (*(a.ifa_addr as *const libc::sockaddr_in)).sin_addr.s_addr.to_ne_bytes().to_vec(), libc::AF_INET6 => (*(a.ifa_addr as *const libc::sockaddr_in6)).sin6_addr.s6_addr.to_vec(), _ => continue };
            o.push((ip, std::ffi::CStr::from_ptr(a.ifa_name).to_string_lossy().into_owned()));
        }
        libc::freeifaddrs(first);
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A made-up device: Wi-Fi 2, Bluetooth 0 with a headset and 8 without, and one radio the user switched off.
    fn device(n: &str) -> (PathBuf, Radios) {
        let d = std::env::temp_dir().join(format!("sin-radio-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d);
        let put = |p: &str, t: &str| { let p = d.join(p); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, t).unwrap(); };
        for (i, k, name, soft) in [(0, "bluetooth", "hci0", 0), (2, "wlan", "phy0", 0), (8, "bluetooth", "hci1", 0), (9, "wlan", "phy4", 1), (4, "nfc", "x", 0)] { for (f, t) in [("type", k.to_string()), ("name", name.into()), ("soft", soft.to_string())] { put(&format!("rfkill/rfkill{i}/{f}"), &(t + "\n")); } }
        for f in ["bluetooth/hci0/x", "bluetooth/hci0:11/x", "bluetooth/hci1/x", "net/wlan0/phy80211/x"] { put(f, ""); }
        put("net/wlan0/statistics/rx_bytes", "1000\n"); put("net/wlan0/statistics/tx_bytes", "1000\n"); put("dev", "");
        put("tcp", "  sl  local rem st\n   0: 00000000:0016 00000000:0000 0A 0\n   1: 0100007F:0016 0100007F:C000 01 0\n   2: 0A00A8C0:9000 08080808:01BB 01 0\n"); put("tcp6", "");
        let p = |s: &str| d.join(s).to_str().unwrap().to_string();
        let r = Radios { sys: p(""), net: p(""), dev: p("dev"), mark: d.join("mark"), homes: || vec![(vec![127, 0, 0, 1], "lo".into()), (vec![192, 168, 0, 10], "wlan0".into()), (vec![10, 0, 0, 1], "eth0".into())], off: vec![], guard: None, seen: None };
        (d, r)
    }
    fn look(r: &mut Radios, p: Option<(u8, bool)>) { if let Some(s) = &mut r.seen { s.0 -= LOOK; } r.tick(true, || p); }
    fn said(r: &Radios) -> Vec<(u8, bool)> { std::fs::read(&r.dev).unwrap().chunks(8).map(|c| { assert_eq!((c.len(), c[5]), (8, 2)); (c[0], c[6] == 1) }).collect() }
    #[test]
    fn unused_radios_rest_and_come_back() {
        let (d, mut r) = device("a"); let bat = Some((80, false));
        look(&mut r, bat); assert!(said(&r).is_empty()); look(&mut r, bat); let mut s = said(&r); s.sort(); assert_eq!(s, [(2, true), (8, true)]); assert!(r.mark.exists());
        look(&mut r, bat); assert_eq!(said(&r).len(), 2);
        // the headset is gone: that one too, and all of them come back
        std::fs::remove_dir_all(d.join("bluetooth/hci0:11")).unwrap(); look(&mut r, bat); assert_eq!(said(&r).len(), 3);
        drop(r); let s = std::fs::read(d.join("dev")).unwrap(); let mut on: Vec<_> = s.chunks(8).skip(3).map(|c| (c[0], c[6])).collect(); on.sort(); assert_eq!(on, [(0, 0), (2, 0), (8, 0)]); assert!(!d.join("mark").exists());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn what_is_in_use_stays_on() {
        let (d, mut r) = device("b"); std::fs::remove_dir_all(d.join("rfkill/rfkill8")).unwrap(); let bat = Some((80, false));
        // on the plug, no battery, nearly empty
        for p in [Some((80, true)), None, Some((9, false))] { look(&mut r, p); look(&mut r, p); }
        // something is loading
        std::fs::write(d.join("net/wlan0/statistics/rx_bytes"), "400000\n").unwrap(); look(&mut r, bat);
        // somebody is logged in over the Wi-Fi; over a cable does not count
        let t = std::fs::read_to_string(d.join("tcp")).unwrap(); std::fs::write(d.join("tcp"), t.clone() + "   3: 0A00A8C0:0016 01000A0A:C001 01 0\n").unwrap(); look(&mut r, bat); assert!(said(&r).is_empty());
        std::fs::write(d.join("tcp"), t + "   3: 0100000A:0016 0200000A:C001 01 0\n").unwrap(); look(&mut r, bat); assert_eq!(said(&r), [(2, true)]);
        // plugged in while dark
        look(&mut r, Some((80, true))); std::thread::sleep(Duration::from_millis(200)); assert_eq!(said(&r), [(2, true), (2, false)]);
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn they_come_back_when_the_app_is_killed_or_the_power_was_gone() {
        let (d, mut r) = device("c"); r.rest(vec![Radio { id: 2, kind: 1, name: "phy0".into() }]);
        let mut g = r.guard.take().unwrap(); r.off.clear(); std::thread::sleep(Duration::from_millis(150)); // SAFETY: our own child.
        unsafe { libc::kill(g.id() as i32, libc::SIGTERM); } std::thread::sleep(Duration::from_millis(50)); assert_eq!(said(&r).len(), 1);
        drop(g.stdin.take()); g.wait().unwrap(); assert_eq!(said(&r), [(2, true), (2, false)]); assert!(!r.mark.exists());
        // the next start after a dead battery: only the kind that was resting, not what the user switched off
        std::fs::write(&r.mark, "2 ").unwrap(); std::fs::write(d.join("rfkill/rfkill8/soft"), "1").unwrap(); r.left_off(); assert_eq!(said(&r)[2..], [(8, false)]); assert!(!r.mark.exists());
        assert!(homes().iter().any(|h| h.1 == "lo")); std::fs::remove_dir_all(d).unwrap();
    }
}
