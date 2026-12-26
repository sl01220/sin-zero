//! The clock and the battery, for the menu and the player.
use std::{fs::read_to_string, time::{Duration, Instant}};

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Now { /** Hours and minutes, 24 hours, the device's own time zone. */ pub clock: (u8, u8), /** Percent, and is it on the plug. None: no battery to read. */ pub battery: Option<(u8, bool)>, /** It takes in current right now; full on the plug it doesn't. */ pub charging: bool }
pub struct Status { pub now: Now, minute: i64, read: Option<Instant>, dir: String }
impl Status {
    pub fn new() -> Status { let mut s = Status { now: Now::default(), minute: -1, read: None, dir: "/sys/class/power_supply".into() }; s.tick(); s }
    /// Call it with every turn of the loop while the screen is on: it costs next to nothing. True when something to draw changed.
    pub fn tick(&mut self) -> bool {
        let old = self.now;
        // SAFETY: plain C calls with memory of our own.
        let t = unsafe { libc::time(std::ptr::null_mut()) };
        if t as i64 / 60 != self.minute { self.minute = t as i64 / 60; self.now.clock = unsafe { let mut o: libc::tm = std::mem::zeroed(); libc::localtime_r(&t, &mut o); (o.tm_hour as u8, o.tm_min as u8) }; }
        if self.read.is_none_or(|r| r.elapsed() >= Duration::from_secs(15)) { self.read = Some(Instant::now()); let b = battery(&self.dir); self.now.battery = b.map(|b| (b.0, b.1)); self.now.charging = b.is_some_and(|b| b.2); }
        self.now != old
    }
}
/// Percent, and is it on the plug, read just now.
pub fn power() -> Option<(u8, bool)> { battery("/sys/class/power_supply").map(|b| (b.0, b.1)) }
/// The device's own battery, not the one of a headset: percent, on the plug, charging.
/// The driver goes by the current: out of the battery is Discharging, none is Full or Not charging. As the device
/// runs, none can only be on the plug.
fn battery(dir: &str) -> Option<(u8, bool, bool)> {
    std::fs::read_dir(dir).ok()?.flatten().find_map(|e| {
        let get = |f: &str| read_to_string(e.path().join(f)).map(|t| t.trim().to_string()).unwrap_or_default();
        if get("type") != "Battery" || get("scope") == "Device" { return None; }
        Some((get("capacity").parse::<u8>().ok()?.min(100), matches!(get("status").as_str(), "Charging" | "Full" | "Not charging") && get("current_now").parse::<i64>().unwrap_or(0) >= 0, get("status") == "Charging"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_right_battery_and_only_changes() {
        let d = std::env::temp_dir().join(format!("sin-power-{}", std::process::id()));
        let put = |n: &str, f: &str, t: &str| { std::fs::create_dir_all(d.join(n)).unwrap(); std::fs::write(d.join(n).join(f), t).unwrap(); };
        std::fs::create_dir_all(&d).unwrap(); let dir = d.to_str().unwrap(); assert_eq!(battery(dir), None);
        for (f, t) in [("type", "Battery\n"), ("scope", "Device\n"), ("capacity", "12\n")] { put("headset", f, t); }
        put("usb", "type", "USB\n"); assert_eq!(battery(dir), None);
        for (f, t) in [("type", "Battery\n"), ("capacity", "99\n"), ("status", "Not charging\n")] { put("bq", f, t); }
        assert_eq!(battery(dir), Some((99, true, false))); put("bq", "status", "Discharging\n"); assert_eq!(battery(dir), Some((99, false, false))); put("bq", "status", "Full\n"); put("bq", "current_now", "-200000\n"); assert_eq!(battery(dir), Some((99, false, false))); put("bq", "current_now", "0\n"); assert_eq!(battery(dir), Some((99, true, false))); put("bq", "status", "Charging\n"); assert_eq!(battery(dir), Some((99, true, true)));
        let mut s = Status::new(); s.dir = dir.into(); s.read = None; s.tick(); let was = s.now.clock; assert_eq!(s.now.battery, Some((99, true)));
        put("bq", "capacity", "98\n"); assert!(!s.tick() || s.now.clock != was); s.read = None; assert!(s.tick()); assert_eq!(s.now.battery, Some((98, true)));
        assert!(s.now.clock.0 < 24 && s.now.clock.1 < 60); std::fs::remove_dir_all(d).unwrap();
    }
}
