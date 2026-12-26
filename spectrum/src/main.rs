//! Checks for the spectrum: `bench` times it, `frames IN.raw OUT.bin FPS` runs it over 48 kHz stereo s16.
use spectrum::{looks::*, spectrum::*};
use std::time::Instant;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(|s| s.as_str()) {
        Some("bench") => {
            let (tap, mut s, mut r) = (Tap::default(), Spectrum::new(), 1u32);
            let b: Vec<[f32; 2]> = (0..512).map(|_| std::array::from_fn(|_| { r ^= r << 13; r ^= r >> 17; r ^= r << 5; r as f32 / u32::MAX as f32 - 0.5 })).collect();
            for _ in 0..32 { tap.push(&b); }
            s.update(&tap, 4096, 0.033);
            let (mut push, mut upd, mut worst, mut wave) = (0.0, 0.0, 0f64, 0.0);
            for _ in 0..300 {
                let t = Instant::now(); for _ in 0..3 { tap.push(&b); } push += t.elapsed().as_secs_f64() / 3.0;
                let t = Instant::now(); s.update(&tap, 4096, 0.032); let e = t.elapsed().as_secs_f64(); upd += e; worst = worst.max(e);
                let t = Instant::now(); let mut q = 0.0; for k in 0..LINES { for x in 0..320 { q += s.wave(k, x as f32 / 159.5 - 1.0); } } std::hint::black_box(q); wave += t.elapsed().as_secs_f64();
            }
            let (mut l, mut px) = (Looks::new(), vec![[0u8; 3]; W * H]);
            s.bars = [0.7; BARS]; s.lines = [0.7; LINES]; s.fine = std::array::from_fn(|i| 0.4 + 0.5 * (i as f32 * 1.7).sin().abs()); for _ in 0..16 { l.update(&s, 0.033); }
            for k in LOOKS { let t = Instant::now(); for _ in 0..60 { l.update(&s, 0.033); l.draw(&mut px, k, &s); std::hint::black_box(&px); } println!("{k:?} drawn in {:.2} ms", t.elapsed().as_secs_f64() / 60.0 * 1e3); }
            let t = Instant::now(); for _ in 0..60 { px.fill([0; 3]); l.ring_at(&mut px, (0.0, 85.0), 1.35); std::hint::black_box(&px); } println!("Menu ring drawn in {:.2} ms", t.elapsed().as_secs_f64() / 60.0 * 1e3);
            println!("line curves {:.0} us, push {:.1} us per block, update {:.0} us average, {:.0} us worst; at 30 pictures a second {:.2} % of one core", wave / 300.0 * 1e6, push / 300.0 * 1e6, upd / 300.0 * 1e6, worst * 1e6, (upd / 300.0 * 30.0 + push / 300.0 * 93.75) * 100.0);
        }
        Some("frames") => {
            let d = std::fs::read(&a[2]).unwrap(); let fps: f32 = a[4].parse().unwrap();
            let x: Vec<[f32; 2]> = d.chunks_exact(4).map(|b| [i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0, i16::from_le_bytes([b[2], b[3]]) as f32 / 32768.0]).collect();
            let (tap, mut s, mut made, mut o) = (Tap::default(), Spectrum::new(), 0usize, vec![]);
            for i in 0..(x.len() as f32 / 48000.0 * fps) as usize {
                let heard = (i as f32 / fps * 48000.0) as usize;
                while made < heard + 4096 { let mut b = [[0.0; 2]; 512]; for (k, b) in b.iter_mut().enumerate() { *b = x.get(made + k).copied().unwrap_or_default(); } tap.push(&b); made += 512; }
                s.update(&tap, made - heard, 1.0 / fps);
                o.extend(s.bars.iter().chain(&s.caps).chain([&s.bass, &s.kick]).chain(&s.lines).chain(&s.phase).chain(&s.fine).flat_map(|v| v.to_le_bytes()));
            }
            std::fs::write(&a[3], o).unwrap();
        }
        _ => eprintln!("spectrum-tool bench | frames IN.raw OUT.bin FPS"),
    }
}
