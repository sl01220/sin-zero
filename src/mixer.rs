//! The device's volume. The tool for it takes 40 ms and more, so it runs beside the app: keys and pictures never wait.
use std::{sync::mpsc::*, thread::JoinHandle};
use crate::{muted, set_mute, set_volume, speaker, volume};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ask { Volume(u32), Mute(bool), Read, /** Speaker or headphones? */ Port }
pub struct Mixer { ask: Option<Sender<Ask>>, got: Receiver<(Option<u32>, bool)>, port: Receiver<bool>, work: Option<JoinHandle<()>> }
impl Mixer {
    pub fn new() -> Mixer {
        let ((ask, asked), (tell, got), (say, port)) = (channel(), channel(), channel());
        let work = std::thread::spawn(move || while let Ok(a) = asked.recv() {
            let mut all: Vec<_> = std::iter::once(a).chain(asked.try_iter()).collect();
            // the app fades out first: 0.12 s, and as long until that is heard. If the user thinks better of it, nothing happens
            if last(all.iter().copied()).1 == Some(true) { std::thread::sleep(std::time::Duration::from_millis(280)); all.extend(asked.try_iter()); }
            let (v, m, read) = last(all.iter().copied());
            if let Some(m) = m { set_mute(m); } if let Some(v) = v { set_volume(v); }
            if all.contains(&Ask::Port) { let s = speaker(); eprintln!("test: heard {}", if s { "from the speaker" } else { "in headphones" }); let _ = say.send(s); }
            if read { let _ = tell.send((volume(), muted())); }
        });
        Mixer { ask: Some(ask), got, port, work: Some(work) }
    }
    pub fn ask(&self, a: Ask) { if matches!(a, Ask::Volume(_) | Ask::Mute(_)) { while self.got.try_recv().is_ok() {} } if let Some(s) = &self.ask { let _ = s.send(a); } }
    /// The answer to Port: true for the speaker.
    pub fn port(&self) -> Option<bool> { self.port.try_iter().last() }
    /// The answer to Read, once it is there.
    pub fn got(&self) -> Option<(Option<u32>, bool)> { self.got.try_iter().last() }
}
/// Everything asked for is done before the app ends.
impl Drop for Mixer { fn drop(&mut self) { self.ask = None; if let Some(w) = self.work.take() { let _ = w.join(); } } }
/// Of many steps only the last counts.
fn last(a: impl Iterator<Item = Ask>) -> (Option<u32>, Option<bool>, bool) { a.fold((None, None, false), |o, a| match a { Ask::Volume(v) => (Some(v), o.1, o.2), Ask::Mute(m) => (o.0, Some(m), o.2), Ask::Read => (o.0, o.1, true), Ask::Port => o }) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_last_step_counts() { assert_eq!(last([Ask::Volume(40), Ask::Mute(true), Ask::Volume(45), Ask::Read, Ask::Mute(false), Ask::Volume(50)].into_iter()), (Some(50), Some(false), true)); assert_eq!(last([Ask::Read].into_iter()), (None, None, true)); }
}
