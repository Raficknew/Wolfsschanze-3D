//! Ports of tests/audio/sfx.test.ts, the recipe parts of tests/audio/audioSystem.test.ts and alarmOff.test.ts.

mod support;

use support::{Kind, MockGraph, Rec, Target, rng};
use wolfs_audio::graph::{Filter, Wave};
use wolfs_audio::samples::{DYING_SAMPLE_GAIN_DB, TrimOpts, dying_sample_peak, trim_and_normalize};
use wolfs_audio::sfx::play_recipe;
use wolfs_audio::synth::{VOICE_HIGHPASS, noise_offset};
use wolfs_game::audio_route::SfxId;

fn run(id: SfxId, seed: u64) -> (Vec<Rec>, usize) {
    let (mut g, out) = MockGraph::with_out();
    let mut r = rng(seed);
    play_recipe(&mut g, id, &out, 0.0, &mut r);
    let nodes = g.rec.borrow().nodes.clone();
    (nodes, out)
}

/// Audible = connected to the output through audio nodes (a connection into a parameter is modulation only).
fn reaches(nodes: &[Rec], n: usize, out: usize, seen: &mut Vec<usize>) -> bool {
    if n == out {
        return true;
    }
    if seen.contains(&n) {
        return false;
    }
    seen.push(n);
    nodes[n].to.iter().any(|t| matches!(t, Target::Node(m) if reaches(nodes, *m, out, seen)))
}

#[test]
fn death_recipe_is_a_formant_voice_gliding_from_a_to_o() {
    for run_no in 0..20 {
        let (nodes, _) = run(SfxId::Death, run_no);
        let bands: Vec<&Rec> =
            nodes.iter().filter(|n| n.filter == Some(Filter::Bandpass) && n.freq.len() >= 2).collect();
        let first = |b: &Rec| b.freq[0];
        let last = |b: &Rec| *b.freq.last().unwrap();
        assert!(bands.iter().any(|b| (650.0..=850.0).contains(&first(b)) && (380.0..=500.0).contains(&last(b))));
        assert!(bands.iter().any(|b| (1000.0..=1300.0).contains(&first(b)) && (700.0..=900.0).contains(&last(b))));
        assert!(bands.iter().any(|b| (2300.0..=2700.0).contains(&first(b))));
    }
}

#[test]
fn death_and_player_death_keep_low_oscillators_off_the_output() {
    const { assert!(VOICE_HIGHPASS >= 150.0) };
    for id in [SfxId::Death, SfxId::PlayerDeath] {
        for run_no in 0..20 {
            let (nodes, out) = run(id, 100 + run_no);
            let oscs: Vec<usize> = (0..nodes.len()).filter(|&i| nodes[i].kind == Kind::Osc).collect();
            let audible: Vec<usize> = oscs.iter().copied().filter(|&o| reaches(&nodes, o, out, &mut Vec::new())).collect();
            assert_eq!(audible.len(), 1, "only the glottal source is audible");
            let glottis = &nodes[audible[0]];
            assert_eq!(glottis.wave, Some(Wave::Sawtooth));
            for &f in &glottis.freq {
                assert!(f >= 140.0);
            }
            let top = glottis.freq.iter().copied().fold(f64::MIN, f64::max);
            assert!((185.0..=320.0).contains(&top));
            assert!(glottis.freq.last().unwrap() < &glottis.freq[0], "falling pitch");
            assert_eq!(glottis.to.len(), 1);
            let Target::Node(hp) = glottis.to[0] else { panic!("glottis feeds a param") };
            assert_eq!(nodes[hp].kind, Kind::Filter);
            assert_eq!(nodes[hp].filter, Some(Filter::Highpass));
            assert!(*nodes[hp].freq.last().unwrap() >= 150.0);
            for &o in &oscs {
                if o != audible[0] {
                    assert!(nodes[o].freq.iter().all(|&f| f < 150.0));
                }
            }
            assert!(reaches(&nodes, hp, out, &mut Vec::new()));
        }
    }
}

#[test]
fn death_cry_lengths_vary_and_the_player_grunt_is_shorter() {
    let length = |id, seed| {
        let (nodes, _) = run(id, seed);
        nodes.iter().filter(|n| n.kind == Kind::Osc).flat_map(|n| n.stop_at.clone()).fold(f64::MIN, f64::max)
    };
    let cries: Vec<f64> = (0..60).map(|s| length(SfxId::Death, 1000 + s)).collect();
    for &d in &cries {
        assert!(d > 0.65 && d < 1.15, "{d}");
    }
    let (lo, hi) = cries.iter().fold((f64::MAX, f64::MIN), |(a, b), &d| (a.min(d), b.max(d)));
    assert!(hi - lo > 0.1);
    assert!(length(SfxId::PlayerDeath, 7) < 0.5);
}

#[test]
fn glass_is_bright_noise_plus_random_high_tinkles() {
    let mut sets = Vec::new();
    for seed in 0..10 {
        let (nodes, _) = run(SfxId::Glass, 200 + seed);
        assert!(nodes.iter().filter(|n| n.kind == Kind::Src).count() >= 2);
        let filters: Vec<&Rec> = nodes.iter().filter(|n| n.kind == Kind::Filter).collect();
        assert!(filters.len() >= 2);
        for f in &filters {
            assert_eq!(f.filter, Some(Filter::Highpass));
            assert!(f.freq[0] >= 2500.0);
        }
        let tinkles: Vec<&Rec> = nodes.iter().filter(|n| n.kind == Kind::Osc).collect();
        assert!(tinkles.len() >= 5);
        for o in &tinkles {
            assert!(o.freq.iter().all(|&f| f >= 2000.0));
        }
        let end = nodes.iter().flat_map(|n| n.stop_at.clone()).fold(f64::MIN, f64::max);
        assert!(end > 0.35 && end < 0.65, "{end}");
        sets.push(tinkles.iter().map(|o| o.freq[0].round() as i64).collect::<Vec<_>>());
    }
    sets.sort();
    sets.dedup();
    assert!(sets.len() > 1, "randomized");
}

#[test]
fn elevator_has_no_low_oscillators_and_no_pitch_glides() {
    let (nodes, _) = run(SfxId::Elevator, 1);
    let oscs: Vec<&Rec> = nodes.iter().filter(|n| n.kind == Kind::Osc).collect();
    assert!(!oscs.is_empty());
    for o in oscs {
        assert_eq!(o.freq_ramps, 0);
        assert!(!o.freq_set_at.is_empty());
        assert!(o.freq_set_at.iter().all(|&f| f >= 300.0));
    }
}

#[test]
fn switch_clunk_is_short_sine_or_triangle_without_glides() {
    let (nodes, _) = run(SfxId::Switch, 1);
    let oscs: Vec<&Rec> = nodes.iter().filter(|n| n.kind == Kind::Osc).collect();
    assert!(!oscs.is_empty());
    for o in &oscs {
        assert!(matches!(o.wave, Some(Wave::Sine | Wave::Triangle)));
        assert_eq!(o.freq_ramps, 0);
        assert!(o.freq_set_at.iter().all(|&f| f >= 150.0));
    }
    let end = nodes.iter().flat_map(|n| n.stop_at.clone()).fold(0.0, f64::max);
    assert!(end > 0.08 && end < 0.35, "{end}");
}

#[test]
fn every_recipe_schedules_something_and_stops_it() {
    use SfxId::*;
    for id in [
        Knife, Pistol, Lmg, Hmg, EnemyPistol, EnemyRifle, DoorOpen, DoorClose, Locked, Pushwall, Pickup, Alert, Death,
        PlayerDeath, Glass, Bark, Hurt, Siren, Switch, Step, Elevator,
    ] {
        let (nodes, out) = run(id, 3);
        let sources: Vec<usize> =
            (0..nodes.len()).filter(|&i| matches!(nodes[i].kind, Kind::Osc | Kind::Src)).collect();
        assert!(!sources.is_empty(), "{id:?}");
        for s in sources {
            assert_eq!(nodes[s].start_at.len(), 1, "{id:?}");
            assert_eq!(nodes[s].stop_at.len(), 1, "{id:?}");
        }
        assert!((0..nodes.len()).any(|i| i != out && reaches(&nodes, i, out, &mut Vec::new())), "{id:?}");
    }
}

#[test]
fn noise_offset_keeps_bursts_inside_the_buffer() {
    for dur in [0.05, 0.5, 1.0, 1.5, 1.98, 3.0] {
        for r in [0.0, 0.5, 0.999999] {
            let off = noise_offset(2.0, dur, &mut || r);
            assert!(off >= 0.0);
            assert!(off + dur <= f64::max(2.0, dur));
        }
    }
}

const RATE: f64 = 1000.0;

#[test]
fn trims_silence_with_pre_roll_and_normalises_the_peak() {
    let mut data = vec![0f32; 2000];
    for (i, v) in data.iter_mut().enumerate() {
        *v = (0.004 * (i as f64).sin()) as f32;
    }
    for (k, v) in data[500..1500].iter_mut().enumerate() {
        *v = (0.1 * (k as f64 * 0.3).sin()) as f32;
    }
    data[900] = -0.13;
    let before = data.clone();
    let out = trim_and_normalize(&data, RATE, TrimOpts { threshold: 0.02, pre_roll: 0.02, tail: 0.04, peak: 0.9 });
    assert_eq!(data, before, "non-destructive");
    assert!(out.len() >= 1040 && out.len() <= 1062, "{}", out.len());
    let peak = out.iter().fold(0f64, |m, &v| m.max(f64::from(v).abs()));
    assert!((peak - 0.9).abs() < 1e-5);
    assert!(out[0].abs() < 0.05);
    assert!(out[20..40].iter().any(|v| v.abs() > 0.13));
    assert_eq!(out.last().unwrap().abs(), 0.0);
}

#[test]
fn keeps_a_clip_from_sample_zero_and_silences_an_all_quiet_clip() {
    let loud = vec![0.5f32; 100];
    let out = trim_and_normalize(&loud, RATE, TrimOpts { tail: 0.01, ..TrimOpts::default() });
    assert_eq!(out.len(), 100);
    assert!((f64::from(out[0]) - 0.9).abs() < 1e-5);
    let quiet = trim_and_normalize(&[0.001f32; 100], RATE, TrimOpts::default());
    assert_eq!(quiet, vec![0.0]);
}

#[test]
fn death_cries_are_normalised_4_db_below_the_reference_peak() {
    assert_eq!(DYING_SAMPLE_GAIN_DB, -4.0);
    assert!((dying_sample_peak() - 0.9 * 10f64.powf(-4.0 / 20.0)).abs() < 1e-6);
    assert!((dying_sample_peak() - 0.568).abs() < 1e-3);
    let decoded = vec![0.1f32; 400];
    let out = trim_and_normalize(&decoded, 8000.0, TrimOpts { peak: dying_sample_peak(), ..TrimOpts::default() });
    let peak = out.iter().fold(0f64, |m, &v| m.max(f64::from(v).abs()));
    assert!((peak - dying_sample_peak()).abs() < 1e-5);
}
