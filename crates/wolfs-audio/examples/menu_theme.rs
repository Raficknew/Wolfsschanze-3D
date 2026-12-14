//! Renders the menu theme twice in a row (so the loop seam can be heard) to /tmp/music/menu-theme.wav, 16-bit mono,
//! and prints a short analysis: `cargo run -p wolfs-audio --release --example menu_theme`.

use std::io::Write;
use std::time::Instant;

use wolfs_audio::music::{BEAT_SAMPLES, BEATS_PER_BAR, SAMPLE_RATE, render_menu_theme};

fn main() {
    let t0 = Instant::now();
    let pcm = render_menu_theme();
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    let peak = pcm.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    let rms = (pcm.iter().map(|v| f64::from(*v) * f64::from(*v)).sum::<f64>() / pcm.len() as f64).sqrt();
    println!(
        "rendered {} samples ({:.1} s) in {ms:.0} ms; peak {:.1} dBFS, rms {:.1} dBFS",
        pcm.len(),
        pcm.len() as f64 / f64::from(SAMPLE_RATE),
        20.0 * f64::from(peak).log10(),
        20.0 * rms.log10()
    );
    let bar = BEAT_SAMPLES * BEATS_PER_BAR;
    let bars: Vec<String> = pcm
        .chunks(bar)
        .map(|c| {
            let r = (c.iter().map(|v| f64::from(*v) * f64::from(*v)).sum::<f64>() / c.len() as f64).sqrt();
            format!("{:.1}", 20.0 * r.log10())
        })
        .collect();
    println!("per-bar rms dBFS: {}", bars.join(" "));
    let n = pcm.len();
    println!("seam step {:.4}, median step {:.4}", (pcm[0] - pcm[n - 1]).abs(), {
        let mut d: Vec<f32> = pcm.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
        d.sort_by(f32::total_cmp);
        d[d.len() / 2]
    });

    std::fs::create_dir_all("/tmp/music").unwrap();
    let data: Vec<i16> = pcm.iter().chain(pcm.iter()).map(|v| (v.clamp(-1.0, 1.0) * 32767.0) as i16).collect();
    let mut f = std::fs::File::create("/tmp/music/menu-theme.wav").unwrap();
    let bytes = (data.len() * 2) as u32;
    let mut h = Vec::new();
    h.extend_from_slice(b"RIFF");
    h.extend_from_slice(&(36 + bytes).to_le_bytes());
    h.extend_from_slice(b"WAVEfmt ");
    h.extend_from_slice(&16u32.to_le_bytes());
    h.extend_from_slice(&1u16.to_le_bytes());
    h.extend_from_slice(&1u16.to_le_bytes());
    h.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    h.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    h.extend_from_slice(&2u16.to_le_bytes());
    h.extend_from_slice(&16u16.to_le_bytes());
    h.extend_from_slice(b"data");
    h.extend_from_slice(&bytes.to_le_bytes());
    f.write_all(&h).unwrap();
    let body: Vec<u8> = data.iter().flat_map(|s| s.to_le_bytes()).collect();
    f.write_all(&body).unwrap();
    println!("wrote /tmp/music/menu-theme.wav");
}
