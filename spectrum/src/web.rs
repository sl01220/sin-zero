//! The same drawing code for the preview page.
use spectrum::{looks::*, spectrum::*};
use std::cell::RefCell;
thread_local! { static S: RefCell<(Spectrum, Looks, Vec<Rgb>, Vec<u8>, [f32; 152])> = RefCell::new((Spectrum::new(), Looks::new(), vec![[0; 3]; W * H], vec![255; W * H * 4], [0.0; 152])); }
#[unsafe(no_mangle)] pub extern "C" fn data() -> *const f32 { S.with_borrow(|s| s.4.as_ptr()) }
#[unsafe(no_mangle)] pub extern "C" fn pixels() -> *const u8 { S.with_borrow(|s| s.3.as_ptr()) }
#[unsafe(no_mangle)] pub extern "C" fn feed(dt: f32) { S.with_borrow_mut(|(s, l, _, _, d)| {
    s.bars.copy_from_slice(&d[..24]); s.caps.copy_from_slice(&d[24..48]); (s.bass, s.kick) = (d[48], d[49]); s.lines.copy_from_slice(&d[50..53]); s.phase.copy_from_slice(&d[53..56]); s.fine.copy_from_slice(&d[56..]);
    l.update(s, dt);
}) }
#[unsafe(no_mangle)] pub extern "C" fn draw(look: usize) { S.with_borrow_mut(|(s, l, p, o, _)| {
    l.draw(p, LOOKS[look % 3], s);
    // as the screen shows it: 5, 6 and 5 bits
    for (o, p) in o.chunks_exact_mut(4).zip(p) { o[0] = p[0] >> 3 << 3 | p[0] >> 5; o[1] = p[1] >> 2 << 2 | p[1] >> 6; o[2] = p[2] >> 3 << 3 | p[2] >> 5; }
}) }
