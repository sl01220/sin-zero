//! Songs that the user may not open, mostly because they were copied with sudo and belong to root. The app never asks for
//! root itself: what is the user's own it opens up, and for the rest it writes a small script that the user runs once.
use std::{os::unix::{ffi::OsStrExt, fs::{MetadataExt, PermissionsExt}}, path::Path, sync::atomic::{AtomicUsize, Ordering::Relaxed}};

/// What could not be opened while the music was read: songs, and whole folders.
pub static SONGS: AtomicUsize = AtomicUsize::new(0);
pub static FOLDERS: AtomicUsize = AtomicUsize::new(0);
/// The script in the home folder, and the line in it by which the app knows its own.
pub const FILE: &str = "fix-music.sh";
const MARK: &str = "# Written by Sin Zero";

fn may(p: &Path, how: i32) -> bool {
    let Ok(c) = std::ffi::CString::new(p.as_os_str().as_bytes()) else { return true };
    // SAFETY: c is a string that ends in 0 and outlives the call.
    unsafe { libc::access(c.as_ptr(), how) == 0 || *libc::__errno_location() != libc::EACCES }
}
/// Whether the song or folder can be read. One of the user's own that is closed gets its rights back, without root.
pub fn open(p: &Path, folder: bool) -> bool {
    let how = if folder { libc::R_OK | libc::X_OK } else { libc::R_OK }; if may(p, how) { return true; }
    // SAFETY: geteuid has no conditions and can't fail.
    if let Ok(m) = std::fs::metadata(p) && m.uid() == unsafe { libc::geteuid() } {
        let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(m.mode() & 0o7777 | if folder { 0o700 } else { 0o600 })); if may(p, how) { return true; }
    }
    (if folder { &FOLDERS } else { &SONGS }).fetch_add(1, Relaxed); false
}
/// Writes the script. False: it could not be written, or the user has another file of that name.
pub fn write(home: &Path) -> bool {
    let f = home.join(FILE); if f.exists() && !ours(&f) { return false; }
    // SAFETY: neither has conditions, and neither can fail.
    let (u, g) = unsafe { (libc::geteuid(), libc::getegid()) }; let q = |p: &str| format!("'{}'", home.join(p).to_string_lossy().replace('\'', "'\\''"));
    let t = format!("#!/bin/sh\n{MARK}. It gives the songs in your Music folder back to you, so that\n# the app can open them. Nothing else is changed. Run it once:  sh ~/{FILE}\necho \"Giving your songs back to you. This needs your password.\"\nif sudo chown -R {u}:{g} {} {} && chmod -R u+rwX {0}; then\n  echo \"Done. Start Sin Zero again.\"\nelse\n  echo \"That did not work for every file. The lines above say why.\"\n  exit 1\nfi\n", q("Music/"), q(".local/share/sin-zero/"));
    std::fs::write(&f, t).is_ok_and(|_| { let _ = std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)); true })
}
/// Nothing is locked any more: the script goes, if it is the app's own.
pub fn tidy(home: &Path) { let f = home.join(FILE); if ours(&f) { let _ = std::fs::remove_file(f); } }
fn ours(f: &Path) -> bool { std::fs::read_to_string(f).is_ok_and(|t| t.contains(MARK)) }

#[cfg(test)]
mod tests {
    use super::*;
    /// Own songs are opened up, those of root are counted, and the script names the right folder and goes again.
    #[test]
    fn locked_songs() {
        let d = std::env::temp_dir().join(format!("sin-locks-{}'s", std::process::id())); let _ = std::fs::remove_dir_all(&d); let m = d.join("Music"); std::fs::create_dir_all(m.join("in")).unwrap(); std::fs::create_dir_all(d.join(".local/share/sin-zero")).unwrap();
        let close = |p: &Path| std::fs::set_permissions(p, std::fs::Permissions::from_mode(0)).unwrap();
        let a = m.join("in/a.mp3"); std::fs::write(&a, "x").unwrap(); close(&a); close(&m.join("in"));
        assert!(!may(&m.join("in"), libc::R_OK)); assert!(open(&m.join("in"), true)); assert!(open(&a, false)); assert_eq!(std::fs::read(&a).unwrap(), b"x"); assert_eq!(std::fs::metadata(&a).unwrap().mode() & 0o777, 0o600);
        let r = m.join("root.mp3"); std::os::unix::fs::symlink("/etc/shadow", &r).unwrap(); let n = SONGS.load(Relaxed); assert!(!open(&r, false)); assert_eq!(SONGS.load(Relaxed), n + 1); assert!(open(&m.join("gone.mp3"), false));
        assert!(write(&d)); assert!(write(&d)); let f = d.join(FILE);
        // the script runs, with a sudo that only does what it is told
        let b = d.join("bin"); std::fs::create_dir(&b).unwrap(); std::fs::write(b.join("sudo"), "#!/bin/sh\necho \"$@\" > \"$LOG\"\nexec \"$@\"\n").unwrap(); std::fs::set_permissions(b.join("sudo"), std::fs::Permissions::from_mode(0o755)).unwrap(); std::fs::remove_file(&r).unwrap(); close(&a);
        let o = std::process::Command::new("sh").arg(&f).env("PATH", format!("{}:/usr/bin:/bin", b.display())).env("LOG", d.join("log")).output().unwrap(); assert!(o.status.success(), "{o:?}"); assert!(may(&a, libc::R_OK));
        let l = std::fs::read_to_string(d.join("log")).unwrap(); assert!(l.contains(&format!("{} ", m.join("").display())) && l.starts_with("chown -R "), "{l}");
        tidy(&d); assert!(!f.exists()); std::fs::write(&f, "mine").unwrap(); assert!(!write(&d)); tidy(&d); assert_eq!(std::fs::read(&f).unwrap(), b"mine"); std::fs::remove_dir_all(d).unwrap();
    }
}
