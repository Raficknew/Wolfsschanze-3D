//! One recipe per sound effect (port of `src/audio/sfx.ts`). Each schedules one voice into `out` starting at `t0`;
//! peaks stay well below 1. `rand` stands for `Math.random`.

use wolfs_game::audio_route::SfxId;

use crate::graph::{Filter, Graph, Wave};
use crate::synth::{Formants, NoiseOpts, Rand, ToneOpts, VoiceOpts, jitter, noise_burst, tone, voice};

const VOWEL_A: Formants = [730.0, 1090.0, 2440.0];
const VOWEL_O: Formants = [450.0, 800.0, 2600.0];

struct Cry {
    f0: f64,
    f0_end: f64,
    dur: f64,
    from: Formants,
    to: Formants,
}

/// Death-cry variants ("aaaaoo..."): start pitch, end pitch, length, and the vowels the formants glide between.
const DEATH_CRIES: [Cry; 3] = [
    Cry { f0: 265.0, f0_end: 160.0, dur: 0.9, from: VOWEL_A, to: VOWEL_O },
    Cry { f0: 228.0, f0_end: 150.0, dur: 0.75, from: VOWEL_A, to: [400.0, 760.0, 2500.0] },
    Cry { f0: 298.0, f0_end: 170.0, dur: 1.0, from: [800.0, 1220.0, 2500.0], to: VOWEL_O },
];

fn noise(dur: f64, peak: f64) -> NoiseOpts {
    NoiseOpts::new(dur, peak)
}

fn tn(dur: f64, peak: f64, freq: f64) -> ToneOpts {
    ToneOpts::new(dur, peak, freq)
}

/// Schedules the recipe for `id` into `out` at `t0`.
pub fn play_recipe<G: Graph>(g: &mut G, id: SfxId, out: &G::Node, t: f64, rand: Rand) {
    use Filter::{Bandpass, Highpass, Lowpass};
    use Wave::{Sawtooth, Square, Triangle};
    match id {
        // Swish: band-passed noise sweeping down.
        SfxId::Knife => {
            noise_burst(g, out, t, noise(0.16, 0.35).attack(0.03).filter(Bandpass, 3500.0).to(900.0).q(1.2), rand);
        }
        // Sharp crack plus short low thump.
        SfxId::Pistol => {
            noise_burst(g, out, t, noise(0.14, 0.55).filter(Lowpass, 5000.0).to(700.0), rand);
            tone(g, out, t, tn(0.1, 0.4, 170.0).to(55.0));
        }
        // Lighter, snappier crack, fired in bursts so it must stay short.
        SfxId::Lmg => {
            noise_burst(g, out, t, noise(0.09, 0.5).filter(Bandpass, 2600.0).to(900.0).q(0.8), rand);
            tone(g, out, t, tn(0.08, 0.4, 120.0).to(50.0));
        }
        // Heavy boom with a longer tail.
        SfxId::Hmg => {
            noise_burst(g, out, t, noise(0.22, 0.6).filter(Lowpass, 3000.0).to(250.0), rand);
            tone(g, out, t, tn(0.2, 0.55, 90.0).wave(Triangle).to(35.0));
        }
        // Thinner, higher pistol report.
        SfxId::EnemyPistol => {
            noise_burst(g, out, t, noise(0.12, 0.45).filter(Bandpass, 3200.0).to(1000.0).q(0.7), rand);
            tone(g, out, t, tn(0.08, 0.25, 220.0).to(80.0));
        }
        // Rifle: sharp crack with a short echo-like second burst.
        SfxId::EnemyRifle => {
            noise_burst(g, out, t, noise(0.18, 0.5).filter(Lowpass, 4500.0).to(500.0), rand);
            tone(g, out, t, tn(0.14, 0.35, 140.0).to(45.0));
            noise_burst(g, out, t, noise(0.2, 0.1).filter(Lowpass, 900.0).delay(0.09), rand);
        }
        // Heavy metal slide: low-passed noise rising, with low rumble, ~0.5 s.
        SfxId::DoorOpen => {
            noise_burst(g, out, t, noise(0.5, 0.3).attack(0.15).filter(Bandpass, 400.0).to(1100.0).q(2.0), rand);
            tone(g, out, t, tn(0.5, 0.25, 45.0).wave(Sawtooth).to(70.0).attack(0.2).lowpass(200.0));
        }
        // Slide then a solid clunk.
        SfxId::DoorClose => {
            noise_burst(g, out, t, noise(0.4, 0.28).attack(0.1).filter(Bandpass, 1100.0).to(400.0).q(2.0), rand);
            tone(g, out, t, tn(0.4, 0.2, 70.0).wave(Sawtooth).to(45.0).attack(0.1).lowpass(200.0));
            tone(g, out, t, tn(0.18, 0.55, 95.0).to(40.0).delay(0.38));
            noise_burst(g, out, t, noise(0.1, 0.35).filter(Lowpass, 1500.0).delay(0.38), rand);
        }
        // Dry rattle then a clunk.
        SfxId::Locked => {
            for i in 0..3 {
                let freq = 1800.0 * jitter(0.1, rand);
                noise_burst(g, out, t, noise(0.04, 0.3).filter(Bandpass, freq).q(3.0).delay(f64::from(i) * 0.05), rand);
            }
            tone(g, out, t, tn(0.1, 0.4, 130.0).wave(Square).to(80.0).delay(0.16).lowpass(600.0));
        }
        // Long stone grind, ~1 s.
        SfxId::Pushwall => {
            noise_burst(g, out, t, noise(1.0, 0.4).attack(0.15).filter(Lowpass, 500.0).to(250.0).q(1.5), rand);
            noise_burst(g, out, t, noise(1.0, 0.12).attack(0.3).filter(Bandpass, 1400.0).q(4.0), rand);
            tone(g, out, t, tn(1.0, 0.25, 38.0).wave(Triangle).to(32.0).attack(0.2));
        }
        // Two quick rising chimes.
        SfxId::Pickup => {
            tone(g, out, t, tn(0.1, 0.25, 660.0).wave(Triangle));
            tone(g, out, t, tn(0.16, 0.25, 990.0).wave(Triangle).delay(0.08));
        }
        // Short sharp shout: harsh rising tone with noise.
        SfxId::Alert => {
            tone(g, out, t, tn(0.22, 0.28, 280.0).wave(Sawtooth).to(420.0).lowpass(1500.0));
            noise_burst(g, out, t, noise(0.2, 0.12).filter(Bandpass, 1200.0).q(1.0), rand);
        }
        // Vocal death cry "aaaaoo...": breathy onset, formant voice falling in pitch, gurgling tail. One of three
        // variants. Enemy deaths normally play a recorded sample; this is the fallback while it is not decoded.
        SfxId::Death => {
            let v = &DEATH_CRIES[(rand() * DEATH_CRIES.len() as f64).floor() as usize];
            let dur = v.dur * jitter(0.08, rand);
            let p = jitter(0.05, rand);
            noise_burst(g, out, t, noise(0.09, 0.16).filter(Bandpass, 1800.0).q(0.8), rand);
            let o = VoiceOpts {
                dur,
                peak: 0.42,
                f0: v.f0 * p,
                f0_end: v.f0_end * p,
                from: v.from,
                to: v.to,
                gurgle: 0.6,
                delay: 0.0,
            };
            voice(g, out, t, o, rand);
        }
        // The hero's own death: a short, lower grunt "ugh", clearly not one of the enemy cries.
        SfxId::PlayerDeath => {
            noise_burst(g, out, t, noise(0.07, 0.14).filter(Bandpass, 1500.0).q(0.8), rand);
            let f0 = 200.0 * jitter(0.04, rand);
            let o = VoiceOpts {
                dur: 0.4,
                peak: 0.42,
                f0,
                f0_end: 150.0,
                from: [600.0, 1000.0, 2400.0],
                to: [380.0, 760.0, 2400.0],
                gurgle: 0.3,
                delay: 0.0,
            };
            voice(g, out, t, o, rand);
        }
        // Glass shatter: a bright crack, a hiss of falling shards, and a handful of random high tinkles (~0.5 s).
        SfxId::Glass => {
            noise_burst(g, out, t, noise(0.07, 0.5).filter(Highpass, 4500.0).q(0.7), rand);
            noise_burst(g, out, t, noise(0.45, 0.16).attack(0.01).filter(Highpass, 3000.0).to(7000.0).q(0.7), rand);
            let n = 6 + (rand() * 3.0).floor() as i32;
            for _ in 0..n {
                let delay = 0.015 + rand() * 0.38;
                // Object-literal order in the TypeScript: dur, peak, freq.
                let dur = 0.04 + rand() * 0.09;
                let peak = 0.07 + rand() * 0.06;
                let freq = 2600.0 + rand() * 4400.0;
                tone(g, out, t, tn(dur, peak, freq).delay(delay));
            }
        }
        // Dog bark: two quick formant-ish bursts.
        SfxId::Bark => {
            for i in 0..2 {
                let d = f64::from(i) * 0.16;
                tone(g, out, t, tn(0.11, 0.28, 420.0).wave(Sawtooth).to(240.0).lowpass(1200.0).delay(d));
                noise_burst(g, out, t, noise(0.09, 0.15).filter(Bandpass, 900.0).q(1.5).delay(d), rand);
            }
        }
        // Dull impact with a low grunt.
        SfxId::Hurt => {
            noise_burst(g, out, t, noise(0.12, 0.4).filter(Lowpass, 900.0), rand);
            tone(g, out, t, tn(0.2, 0.35, 190.0).wave(Sawtooth).to(100.0).lowpass(700.0));
        }
        // The siren is a loop voice owned by the sink; this one-shot is a short wail for completeness.
        SfxId::Siren => {
            tone(g, out, t, tn(0.8, 0.15, 500.0).wave(Sawtooth).to(800.0).lowpass(2000.0).attack(0.1));
        }
        // Alarm lever thrown: a bright metal snap, then the lever's clunk against its stop with a faint ring
        // (~0.2 s). Fixed pitches only (no glides), sine and triangle, nothing below 150 Hz.
        SfxId::Switch => {
            noise_burst(g, out, t, noise(0.03, 0.32).filter(Bandpass, 3400.0).q(4.0), rand);
            tone(g, out, t, tn(0.05, 0.07, 2100.0));
            noise_burst(g, out, t, noise(0.09, 0.4).filter(Lowpass, 1300.0).q(0.8).delay(0.07), rand);
            tone(g, out, t, tn(0.11, 0.28, 180.0).wave(Triangle).delay(0.07));
            tone(g, out, t, tn(0.14, 0.06, 1320.0).delay(0.07));
        }
        // Soft boot-on-concrete thud, varied per step (+-8% pitch, +-15% gain). Kept quiet.
        SfxId::Step => {
            let p = jitter(0.08, rand);
            let gn = jitter(0.15, rand);
            noise_burst(g, out, t, noise(0.07, 0.12 * gn).filter(Lowpass, 700.0 * p).q(0.5), rand);
            tone(g, out, t, tn(0.09, 0.16 * gn, 85.0 * p).to(50.0 * p));
        }
        // Elevator: latch clank with an inharmonic metallic ring, a gate clank, a steady motor/cable whirr (no pitch
        // glide), then an arrival ding.
        SfxId::Elevator => {
            noise_burst(g, out, t, noise(0.06, 0.35).filter(Bandpass, 2600.0).q(5.0), rand);
            tone(g, out, t, tn(0.35, 0.12, 523.0));
            tone(g, out, t, tn(0.25, 0.08, 1307.0));
            tone(g, out, t, tn(0.18, 0.05, 2210.0));
            noise_burst(g, out, t, noise(0.05, 0.25).filter(Bandpass, 1900.0).q(6.0).delay(0.14), rand);
            tone(g, out, t, tn(0.25, 0.08, 698.0).delay(0.14));
            noise_burst(g, out, t, noise(0.9, 0.1).attack(0.25).filter(Bandpass, 750.0).q(3.0).delay(0.25), rand);
            tone(g, out, t, tn(0.9, 0.05, 330.0).wave(Triangle).attack(0.25).delay(0.25).lowpass(900.0));
            tone(g, out, t, tn(0.7, 0.16, 1046.0).delay(1.1));
            tone(g, out, t, tn(0.5, 0.06, 2637.0).delay(1.1));
        }
    }
}
