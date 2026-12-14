//! The menu theme: length, level, the loop seam, determinism and the voices.

use std::sync::OnceLock;

use wolfs_audio::music::{
    BARS, BEAT_SAMPLES, BEATS_PER_BAR, LOOP_SAMPLES, PEAK_LIMIT, SAMPLE_RATE, Stems, TARGET_RMS, render_menu_theme,
    render_stems,
};

fn theme() -> &'static [f32] {
    static T: OnceLock<Vec<f32>> = OnceLock::new();
    T.get_or_init(render_menu_theme)
}

fn stems() -> &'static Stems {
    static S: OnceLock<Stems> = OnceLock::new();
    S.get_or_init(render_stems)
}

fn rms(x: &[f32]) -> f64 {
    (x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / x.len().max(1) as f64).sqrt()
}

const BAR: usize = BEAT_SAMPLES * BEATS_PER_BAR;

/// Fraction of the signal's energy below `hz` (one-pole lowpass, run twice).
fn low_share(x: &[f32], hz: f64) -> f64 {
    let a = 1.0 - (-std::f64::consts::TAU * hz / f64::from(SAMPLE_RATE)).exp();
    let (mut l1, mut l2, mut e_low, mut e_all) = (0.0, 0.0, 0.0, 0.0);
    for &v in x {
        let v = f64::from(v);
        l1 += a * (v - l1);
        l2 += a * (l1 - l2);
        e_low += l2 * l2;
        e_all += v * v;
    }
    e_low / e_all.max(1e-12)
}

#[test]
fn sixteen_bars_at_the_sample_rate_a_whole_number_of_samples() {
    assert_eq!(LOOP_SAMPLES, BAR * BARS);
    assert_eq!(theme().len(), LOOP_SAMPLES);
    let seconds = LOOP_SAMPLES as f64 / f64::from(SAMPLE_RATE);
    assert!((45.0..60.0).contains(&seconds), "{seconds} s");
}

#[test]
fn calm_level_and_no_clipping() {
    let t = theme();
    assert!(t.iter().all(|v| v.is_finite()));
    let peak = t.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    assert!(f64::from(peak) < PEAK_LIMIT, "peak {peak}");
    let r = rms(t);
    assert!((r / TARGET_RMS - 1.0).abs() < 0.1, "rms {r}");
}

#[test]
fn the_loop_seam_is_inaudible() {
    let t = theme();
    let n = t.len();
    // No jump: the step across the seam is an ordinary step.
    let mut steps: Vec<f32> = t.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
    steps.sort_by(f32::total_cmp);
    let p999 = steps[steps.len() * 999 / 1000];
    let seam = (t[0] - t[n - 1]).abs();
    assert!(seam <= p999, "seam step {seam} vs 99.9th percentile {p999}");
    // No hole or bump in loudness: half a second either side of the seam sits within the bars' range.
    let half = (f64::from(SAMPLE_RATE) * 0.5) as usize;
    let across: Vec<f32> = t[n - half..].iter().chain(&t[..half]).copied().collect();
    let bars: Vec<f64> = t.chunks(BAR).map(rms).collect();
    let (lo, hi) = bars.iter().fold((f64::MAX, 0.0f64), |(a, b), &r| (a.min(r), b.max(r)));
    let r = rms(&across);
    assert!(r > lo * 0.6 && r < hi * 1.4, "seam rms {r} vs bars {lo}..{hi}");
}

#[test]
fn rendering_is_deterministic() {
    assert_eq!(render_menu_theme(), theme());
}

#[test]
fn every_voice_plays_and_the_lead_waits_four_bars() {
    let s = stems();
    for (name, v) in [("bass", &s.bass), ("drums", &s.drums), ("vibes", &s.vibes), ("lead", &s.lead)] {
        assert!(rms(v) > 0.003, "{name} is silent");
    }
    assert!(low_share(&s.bass, 250.0) > 0.5, "the bass lives low: {}", low_share(&s.bass, 250.0));
    assert!(low_share(&s.lead, 200.0) < 0.2, "the lead sits above the bass: {}", low_share(&s.lead, 200.0));
    assert_eq!(rms(&s.lead[..4 * BAR]), 0.0, "bars 1-4 are the rhythm section alone");
    for bar in 4..15 {
        assert!(rms(&s.lead[bar * BAR..(bar + 1) * BAR]) > 0.0, "the lead plays in bar {}", bar + 1);
    }
}
