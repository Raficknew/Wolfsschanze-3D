//! The title-menu theme, synthesized in code: a slow noir-jazz loop in D minor, as if played from a worn gramophone
//! record in a smoky room. Pure DSP, no Web Audio: [`render_menu_theme`] renders the whole loop once into PCM, which
//! the sink plays as a looping buffer.
//!
//! Form: 16 bars of 4/4 at 75 BPM with a lazy (triplet) swing, 51.2 s, looping seamlessly: every note, reverb
//! tail and filter state that runs past the end is wrapped round into the start. Bars 1-4 are the rhythm section
//! alone (walking bass, brushes, ride, vibraphone stabs); a clarinet-like lead plays from bar 5.
//!
//! Voices: plucked upright bass (sine body with 2nd and 3rd partials, a slight pitch drop and a noise pluck),
//! brushes (a swish on every beat and a slap on 2 and 4), a ride cymbal (inharmonic partials) and a hi-hat chick on
//! 2 and 4, vibraphone chords (partials at 1x, 4x and 10x with tremolo), and the lead (odd harmonics with a little
//! breath, a soft attack, a small scoop into each note and delayed vibrato). Then a small room reverb and the
//! gramophone: slow wow, band-limited to 180 Hz - 4.5 kHz, gentle saturation, sparse crackle and a little hiss.
//! The result is normalised to about -20 dBFS RMS with peaks below -3 dBFS.

use std::f64::consts::TAU;

/// Sample rate of the rendered loop. The record is band-limited to 4.5 kHz, so 16 kHz (Nyquist 8 kHz) loses
/// nothing and keeps the one-time render short; the browser resamples the buffer.
pub const SAMPLE_RATE: u32 = 16_000;
pub const BPM: f64 = 75.0;
pub const BARS: usize = 16;
pub const BEATS_PER_BAR: usize = 4;
/// Samples per beat: 60 / 75 * 16000 = 12800 exactly, so the loop is a whole number of samples.
pub const BEAT_SAMPLES: usize = 12_800;
pub const LOOP_SAMPLES: usize = BEAT_SAMPLES * BEATS_PER_BAR * BARS;
/// Target loudness of the finished loop.
pub const TARGET_RMS: f64 = 0.1;
/// Peak ceiling of the finished loop (-3 dBFS).
pub const PEAK_LIMIT: f64 = 0.7;
/// Where a swung eighth falls inside its beat (triplet feel).
const SWING: f64 = 2.0 / 3.0;

const SR: f64 = SAMPLE_RATE as f64;

/// The voices before mixing, for tests and analysis.
pub struct Stems {
    pub bass: Vec<f32>,
    pub drums: Vec<f32>,
    pub vibes: Vec<f32>,
    pub lead: Vec<f32>,
}

/// The finished loop: mono PCM at [`SAMPLE_RATE`], exactly [`LOOP_SAMPLES`] long, meant to be played with
/// `loop = true`.
pub fn render_menu_theme() -> Vec<f32> {
    master(&render_stems())
}

// ---- The score -------------------------------------------------------------------------------------------------
//
// D minor. Bars:   1 Dm7   2 Dm6     3 Gm7    4 A7b9
//                  5 Dm7   6 Bbmaj7  7 Em7b5  8 A7b9
//                  9 Gm7  10 Gm6    11 Dm7   12 Bb7
//                 13 Em7b5 14 A7b9  15 Dm7   16 Eb7 | A7b9   (chromatic turnaround back to Dm7)

/// Walking bass, one note per beat (MIDI). The last note of each bar leads into the next bar's root.
#[rustfmt::skip]
const BASS: [[u8; 4]; BARS] = [
    [38, 41, 45, 37], // Dm7     D  F  A  C#   -> D
    [38, 45, 47, 44], // Dm6     D  A  B  Ab   -> G
    [43, 46, 41, 44], // Gm7     G  Bb F  G#   -> A
    [45, 43, 40, 37], // A7b9    A  G  E  C#   -> D
    [38, 41, 45, 47], // Dm7     D  F  A  B    -> Bb
    [46, 50, 41, 39], // Bbmaj7  Bb D  F  Eb   -> E
    [40, 43, 46, 44], // Em7b5   E  G  Bb G#   -> A
    [45, 49, 46, 44], // A7b9    A  C# Bb Ab   -> G
    [43, 46, 50, 42], // Gm7     G  Bb D  F#   -> G
    [43, 46, 40, 39], // Gm6     G  Bb E  Eb   -> D
    [38, 41, 45, 47], // Dm7     D  F  A  B    -> Bb
    [46, 50, 44, 41], // Bb7     Bb D  Ab F    -> E
    [40, 43, 46, 44], // Em7b5   E  G  Bb G#   -> A
    [45, 49, 46, 37], // A7b9    A  C# Bb C#   -> D
    [38, 41, 45, 40], // Dm7     D  F  A  E    -> Eb
    [39, 43, 45, 37], // Eb7|A7  Eb G  A  C#   -> D (bar 1)
];

/// Vibraphone voicings (MIDI, rootless, mid register), one per half bar.
#[rustfmt::skip]
const CHORDS: [[[u8; 4]; 2]; BARS] = [
    [[53, 57, 60, 64], [53, 57, 60, 64]], // Dm9:    F A C E
    [[53, 57, 59, 62], [53, 57, 59, 62]], // Dm6:    F A B D
    [[58, 62, 65, 69], [58, 62, 65, 69]], // Gm9:    Bb D F A
    [[61, 64, 67, 70], [61, 64, 67, 70]], // A7b9:   C# E G Bb
    [[53, 57, 60, 64], [53, 57, 60, 64]], // Dm9
    [[57, 62, 65, 69], [57, 62, 65, 69]], // Bbmaj7: A D F A over the bass Bb
    [[55, 58, 62, 64], [55, 58, 62, 64]], // Em7b5:  G Bb D E
    [[61, 64, 67, 70], [61, 64, 67, 70]], // A7b9
    [[58, 62, 65, 69], [58, 62, 65, 69]], // Gm9
    [[58, 62, 64, 67], [58, 62, 64, 67]], // Gm6:    Bb D E G
    [[53, 57, 60, 64], [53, 57, 60, 64]], // Dm9
    [[56, 62, 65, 68], [56, 62, 65, 68]], // Bb7:    Ab D F Ab
    [[55, 58, 62, 64], [55, 58, 62, 64]], // Em7b5
    [[61, 64, 67, 70], [61, 64, 67, 70]], // A7b9
    [[53, 57, 60, 64], [53, 57, 60, 64]], // Dm9
    [[55, 61, 65, 70], [61, 64, 67, 70]], // Eb7 (G Db F Bb) | A7b9
];

/// When the vibes strike inside a bar (beats) and how long they ring before the damper: a lazy Charleston on 1 and
/// the swung "and" of 2, then a softer one on 3.
const STABS: [(f64, f64, f64); 3] = [(0.0, 1.4, 1.0), (1.0 + SWING, 1.0, 0.7), (3.0, 0.9, 0.55)];

/// The lead: (bar 1-16, beat in bar, length in beats, MIDI). Silent in bars 1-4.
#[rustfmt::skip]
const MELODY: &[(usize, f64, f64, u8)] = &[
    // Phrase 1, a sly question over Dm7 - Bbmaj7 - Em7b5 - A7b9.
    (5, 0.0, 1.5, 69), (5, 1.0 + SWING, 0.33, 68), (5, 2.0, 1.0, 69), (5, 3.0, 1.0, 65),   // A  G# A  F
    (6, 0.0, 2.5, 62), (6, 3.0, 0.67, 64), (6, 3.0 + SWING, 0.33, 65),                     // D ... E F
    (7, 0.0, 1.0, 67), (7, 1.0, 1.0, 70), (7, 2.0, 1.5, 69), (7, 3.0 + SWING, 0.33, 67),   // G  Bb A  G
    (8, 0.0, 3.0, 61),                                                                     // C# (the b9 tension)
    // Phrase 2, higher, answering over Gm - Gm6 - Dm - Bb7.
    (9, 1.0, 0.67, 74), (9, 1.0 + SWING, 0.33, 72), (9, 2.0, 1.0, 70), (9, 3.0, 1.0, 69),  // D5 C Bb A
    (10, 0.0, 2.0, 67), (10, 2.0 + SWING, 0.33, 64), (10, 3.0, 1.0, 67),                   // G  E  G
    (11, 0.0, 1.5, 65), (11, 1.0 + SWING, 0.33, 64), (11, 2.0, 2.0, 62),                   // F  E  D
    (12, 0.0, 1.0, 68), (12, 1.0, 1.0, 67), (12, 2.0, 2.0, 65),                            // Ab G  F
    // Phrase 3, the menace: a rising diminished line, then home.
    (13, 0.0, 1.0, 70), (13, 1.0, 0.67, 69), (13, 1.0 + SWING, 0.33, 67), (13, 2.0, 2.0, 64), // Bb A G E
    (14, 0.0, 1.0, 61), (14, 1.0, 1.0, 64), (14, 2.0, 1.0, 67), (14, 3.0, 1.0, 70),        // C# E G Bb
    (15, 0.0, 3.0, 62),                                                                    // D
];

// ---- Rendering --------------------------------------------------------------------------------------------------

fn mtof(m: f64) -> f64 {
    440.0 * 2f64.powf((m - 69.0) / 12.0)
}

/// Deterministic noise and choices (xorshift32).
struct Rng(u32);

impl Rng {
    fn next(&mut self) -> f64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        f64::from(x) / f64::from(u32::MAX)
    }

    /// White noise in [-1, 1].
    fn noise(&mut self) -> f64 {
        self.next() * 2.0 - 1.0
    }
}

/// Sample index of a position given in beats from the start of the loop.
fn at_beat(beat: f64) -> usize {
    (beat * BEAT_SAMPLES as f64).round() as usize
}

/// Adds `len` samples of `f(t)` (t in seconds from the note start) at `start`, wrapping past the loop end.
fn add(buf: &mut [f32], start: usize, len: usize, mut f: impl FnMut(f64) -> f64) {
    let n = buf.len();
    let mut j = start % n;
    for i in 0..len {
        let t = i as f64 / SR;
        buf[j] += f(t) as f32;
        j += 1;
        if j == n {
            j = 0;
        }
    }
}

/// One-pole lowpass coefficient for a cutoff in Hz.
fn one_pole(hz: f64) -> f64 {
    1.0 - (-TAU * hz / SR).exp()
}

/// A fixed-frequency sine by recurrence: y[n] = 2cos(w) y[n-1] - y[n-2]. No sin() per sample.
struct Osc {
    k: f64,
    y1: f64,
    y2: f64,
}

impl Osc {
    fn new(hz: f64, phase: f64) -> Self {
        let w = TAU * hz / SR;
        // y1 = sin(phase - w), y2 = sin(phase - 2w): the first output is sin(phase).
        Self { k: 2.0 * w.cos(), y1: (phase - w).sin(), y2: (phase - 2.0 * w).sin() }
    }

    fn next(&mut self) -> f64 {
        let y = self.k * self.y1 - self.y2;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

/// exp(-t / tau) by repeated multiplication, one sample per call.
struct Decay {
    v: f64,
    k: f64,
}

impl Decay {
    fn new(tau: f64) -> Self {
        Self { v: 1.0, k: (-1.0 / (tau * SR)).exp() }
    }

    fn next(&mut self) -> f64 {
        let v = self.v;
        self.v *= self.k;
        v
    }
}

fn bass_note(buf: &mut [f32], rng: &mut Rng, start: usize, dur: f64, midi: u8, vel: f64) {
    let f = mtof(f64::from(midi));
    let len = ((dur + 0.35) * SR) as usize;
    let mut phase = 0.0;
    let mut pluck = 0.0;
    let a = one_pole(1400.0);
    let mut seed = Rng(rng.0 ^ (u32::from(midi) << 8) ^ start as u32);
    let (mut drop, mut third, mut att, mut body_env, mut pluck_env) =
        (Decay::new(0.03), Decay::new(0.25), Decay::new(0.004), Decay::new(0.9), Decay::new(0.012));
    let mut rel = Decay::new(0.06);
    add(buf, start, len, |t| {
        // A slight pitch drop as the string settles.
        let fr = f * (1.0 + 0.012 * drop.next());
        phase += TAU * fr / SR;
        let (s1, c1) = phase.sin_cos();
        let (s2, c2) = (2.0 * s1 * c1, c1 * c1 - s1 * s1);
        let s3 = s2 * c1 + c2 * s1;
        let body = s1 + 0.45 * s2 + 0.18 * s3 * third.next();
        pluck += a * (seed.noise() - pluck);
        let attack = 1.0 - att.next();
        let release = if t > dur { rel.next() } else { 1.0 };
        let env = attack * body_env.next() * release;
        vel * (0.5 * body * env + 0.35 * pluck * pluck_env.next())
    });
    rng.next();
}

fn vibes_tone(buf: &mut [f32], start: usize, ring: f64, midi: u8, vel: f64) {
    let f = mtof(f64::from(midi));
    let len = ((ring + 0.25) * SR) as usize;
    // Bar partials at 1x, 4x and 10x, each a fixed-frequency sine by recurrence (cheap and exact enough).
    let partials = [(1.0, 1.0, 1.6), (4.0, 0.22, 0.45), (10.0, 0.05, 0.1)];
    let mut osc: Vec<(Osc, f64, Decay)> = partials
        .iter()
        .filter(|(m, _, _)| f * m < SR * 0.45)
        .map(|&(m, amp, tau)| (Osc::new(f * m, 0.0), amp, Decay::new(tau)))
        .collect();
    let (mut att, mut damp_env) = (Decay::new(0.002), Decay::new(0.12));
    let mut trem = Osc::new(5.5, 0.0);
    add(buf, start, len, |t| {
        let mut s = 0.0;
        for (o, amp, d) in osc.iter_mut() {
            // A partial that has died away is skipped for good.
            if d.v > 1e-4 {
                s += *amp * o.next() * d.next();
            }
        }
        let attack = 1.0 - att.next();
        let damp = if t > ring { damp_env.next() } else { 1.0 };
        let tremolo = 1.0 - 0.35 * (0.5 + 0.5 * trem.next());
        vel * 0.11 * s * attack * damp * tremolo
    });
}

fn lead_note(buf: &mut [f32], rng: &mut Rng, start: usize, dur: f64, midi: u8) {
    let f = mtof(f64::from(midi));
    let len = ((dur + 0.2) * SR) as usize;
    // Odd harmonics (a clarinet's chalumeau-ish colour) with a touch of the 2nd so it is not hollow.
    const H: [(usize, f64); 6] = [(1, 1.0), (2, 0.08), (3, 0.42), (5, 0.2), (7, 0.09), (9, 0.035)];
    let mut phase = 0.0;
    let mut breath = 0.0;
    let a = one_pole(2200.0);
    let mut seed = Rng(rng.0 ^ 0x9e37_79b9 ^ start as u32);
    let mut scoop_env = Decay::new(0.05);
    let mut vib = Osc::new(5.2, 0.0);
    add(buf, start, len, |t| {
        let scoop = 1.0 - 0.015 * scoop_env.next();
        let vib_depth = 0.005 * ((t - 0.25) / 0.4).clamp(0.0, 1.0);
        let fr = f * scoop * (1.0 + vib_depth * vib.next());
        phase += TAU * fr / SR;
        let (s1, c1) = phase.sin_cos();
        // sin(k*phase) by angle addition.
        let (mut sk, mut ck) = (s1, c1);
        let mut k = 1;
        let mut tone = 0.0;
        for &(h, amp) in &H {
            while k < h {
                let s = sk * c1 + ck * s1;
                ck = ck * c1 - sk * s1;
                sk = s;
                k += 1;
            }
            if f * (h as f64) < SR * 0.45 {
                tone += amp * sk;
            }
        }
        breath += a * (seed.noise() - breath);
        let attack = {
            let x = (t / 0.07).min(1.0);
            x * x * (3.0 - 2.0 * x)
        };
        let release = if t > dur { (1.0 - (t - dur) / 0.15).max(0.0) } else { 1.0 };
        0.16 * (tone + 0.06 * breath) * attack * release
    });
    rng.next();
}

fn drums(buf: &mut [f32], rng: &mut Rng) {
    let total_beats = BARS * BEATS_PER_BAR;
    let beat_sec = 60.0 / BPM;
    for b in 0..total_beats {
        let beat_in_bar = b % BEATS_PER_BAR;
        let backbeat = beat_in_bar % 2 == 1;
        // Brush swish across the whole beat: band-limited noise, swelling and fading.
        {
            let (lo, hi) = (one_pole(900.0), one_pole(3200.0));
            let (mut l1, mut l2) = (0.0, 0.0);
            let mut seed = Rng(0x5eed_0000 ^ b as u32);
            let len = (beat_sec * SR) as usize;
            // sin^2(pi x) over the beat = (1 - cos(2 pi x)) / 2.
            let mut swell = Osc::new(1.0 / beat_sec, std::f64::consts::FRAC_PI_2);
            add(buf, at_beat(b as f64), len, |_| {
                let n = seed.noise();
                l1 += hi * (n - l1);
                l2 += lo * (l1 - l2);
                let shape = 0.5 * (1.0 - swell.next());
                0.022 * (l1 - l2) * shape
            });
        }
        // Brush slap on 2 and 4, with a little drum body.
        if backbeat {
            let a = one_pole(2000.0);
            let mut lp = 0.0;
            let mut seed = Rng(0xb105_0000 ^ b as u32);
            let (mut e1, mut e2) = (Decay::new(0.07), Decay::new(0.05));
            let mut drum = Osc::new(190.0, 0.0);
            add(buf, at_beat(b as f64), (0.35 * SR) as usize, |_| {
                lp += a * (seed.noise() - lp);
                0.11 * lp * e1.next() + 0.05 * drum.next() * e2.next()
            });
            // Hi-hat chick: short, bright noise.
            let mut prev = 0.0;
            let mut seed = Rng(0x4a7_0000 ^ b as u32);
            let mut e = Decay::new(0.022);
            add(buf, at_beat(b as f64), (0.08 * SR) as usize, |_| {
                let n = seed.noise();
                let hp = n - prev;
                prev = n;
                0.03 * hp * e.next()
            });
        }
        // Ride: "ding" on every beat, "da" on the swung and of 2 and 4.
        let mut ride = |beat: f64, vel: f64| {
            let ratios = [1.0, 1.47, 1.93, 2.41];
            let f0 = 2450.0;
            let mut seed = Rng(0x41de_0000 ^ (beat * 3.0) as u32);
            let mut partials: Vec<Osc> = ratios.iter().enumerate().map(|(i, r)| Osc::new(f0 * r, i as f64)).collect();
            let (mut ring, mut wash, mut tick) = (Decay::new(0.2), Decay::new(0.18), Decay::new(0.006));
            let mut prev = 0.0;
            // Mostly a noisy shimmer (differenced noise), with only a faint metallic ping, so a ride on every beat
            // does not hold a steady tone.
            add(buf, at_beat(beat), (0.7 * SR) as usize, |_| {
                let mut s = 0.0;
                for (i, o) in partials.iter_mut().enumerate() {
                    s += o.next() / (1.0 + i as f64);
                }
                let nz = seed.noise();
                let shimmer = nz - prev;
                prev = nz;
                vel * (0.007 * s * ring.next() + 0.014 * shimmer * wash.next() + 0.02 * nz * tick.next())
            });
        };
        ride(b as f64, if backbeat { 0.8 } else { 1.0 });
        if backbeat {
            ride(b as f64 + SWING, 0.55);
        }
    }
    rng.next();
}

/// Renders each voice into its own loop-length buffer.
pub fn render_stems() -> Stems {
    let mut rng = Rng(0x0d0b_1939);
    let beat_sec = 60.0 / BPM;
    let mut bass = vec![0.0f32; LOOP_SAMPLES];
    let mut drums_buf = vec![0.0f32; LOOP_SAMPLES];
    let mut vibes = vec![0.0f32; LOOP_SAMPLES];
    let mut lead = vec![0.0f32; LOOP_SAMPLES];

    for (bar, notes) in BASS.iter().enumerate() {
        for (beat, &m) in notes.iter().enumerate() {
            let b = (bar * BEATS_PER_BAR + beat) as f64;
            // Beat 1 of a bar a touch heavier; a lazy push: notes land a hair behind the beat.
            let vel = if beat == 0 { 1.0 } else { 0.85 };
            bass_note(&mut bass, &mut rng, at_beat(b + 0.02), 0.92 * beat_sec, m, vel);
        }
    }
    drums(&mut drums_buf, &mut rng);
    for (bar, halves) in CHORDS.iter().enumerate() {
        for &(pos, ring_beats, vel) in &STABS {
            let chord = &halves[if pos < 2.0 { 0 } else { 1 }];
            let b = (bar * BEATS_PER_BAR) as f64 + pos;
            for (i, &m) in chord.iter().enumerate() {
                // A slight roll from the bottom note up.
                vibes_tone(&mut vibes, at_beat(b) + i * 90, ring_beats * beat_sec, m, vel);
            }
        }
    }
    for &(bar, beat, len, m) in MELODY {
        let b = ((bar - 1) * BEATS_PER_BAR) as f64 + beat;
        lead_note(&mut lead, &mut rng, at_beat(b), len * beat_sec, m);
    }
    Stems { bass, drums: drums_buf, vibes, lead }
}

// ---- Effects and the gramophone ---------------------------------------------------------------------------------

/// Samples of the loop's end run through a recursive effect before its real pass, so the effect's state at the start
/// is what it would be coming round from the end (its memory has died away by then).
fn warm_up(n: usize, seconds: f64) -> impl Iterator<Item = (usize, bool)> {
    let w = ((seconds * SR) as usize).min(n);
    (n - w..n).map(|i| (i, false)).chain((0..n).map(|i| (i, true)))
}

/// A biquad (RBJ cookbook), run cyclically (see `warm_up`).
#[derive(Clone, Copy)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl Biquad {
    fn lowpass(hz: f64, q: f64) -> Self {
        let w = TAU * hz / SR;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self {
            b0: (1.0 - c) / 2.0 / a0,
            b1: (1.0 - c) / a0,
            b2: (1.0 - c) / 2.0 / a0,
            a1: -2.0 * c / a0,
            a2: (1.0 - alpha) / a0,
        }
    }

    fn highpass(hz: f64, q: f64) -> Self {
        let w = TAU * hz / SR;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self {
            b0: (1.0 + c) / 2.0 / a0,
            b1: -(1.0 + c) / a0,
            b2: (1.0 + c) / 2.0 / a0,
            a1: -2.0 * c / a0,
            a2: (1.0 - alpha) / a0,
        }
    }

    fn run_cyclic(&self, buf: &mut [f64]) {
        let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
        let mut out = vec![0.0; buf.len()];
        for (i, real) in warm_up(buf.len(), 0.3) {
            let x = buf[i];
            let y = self.b0 * x + self.b1 * x1 + self.b2 * x2 - self.a1 * y1 - self.a2 * y2;
            x2 = x1;
            x1 = x;
            y2 = y1;
            y1 = y;
            if real {
                out[i] = y;
            }
        }
        buf.copy_from_slice(&out);
    }
}

/// A small Schroeder room (4 damped combs, 2 allpasses), cyclic like the filters. Returns the wet signal.
fn room(dry: &[f64]) -> Vec<f64> {
    let n = dry.len();
    let mut wet = vec![0.0; n];
    for (&d, &fb) in [405usize, 431, 463, 492].iter().zip([0.8, 0.79, 0.78, 0.77].iter()) {
        let mut line = vec![0.0; d];
        let mut idx = 0;
        let mut damp = 0.0;
        // Starting the delay line `warm` samples early keeps the line's position the same at the real start.
        for (i, real) in warm_up(n, 2.5) {
            let y = line[idx];
            damp += 0.35 * (y - damp);
            line[idx] = dry[i] + fb * damp;
            idx += 1;
            if idx == d {
                idx = 0;
            }
            if real {
                wet[i] += y * 0.25;
            }
        }
    }
    for d in [202usize, 81] {
        let mut line = vec![0.0; d];
        let mut idx = 0;
        let mut out = vec![0.0; n];
        for (i, real) in warm_up(n, 0.5) {
            let b = line[idx];
            let x = wet[i];
            let y = -0.5 * x + b;
            line[idx] = x + 0.5 * y;
            idx += 1;
            if idx == d {
                idx = 0;
            }
            if real {
                out[i] = y;
            }
        }
        wet = out;
    }
    wet
}

/// Slow wow: a circular, modulated read (linear interpolation) with a whole number of cycles per loop.
fn wow(buf: &[f64]) -> Vec<f64> {
    let n = buf.len();
    let cycles = 7.0;
    let depth = 0.002 * SR; // 2 ms: about 0.16% pitch deviation at this rate.
    let mut lfo = Osc::new(cycles * SR / n as f64, 0.0);
    (0..n)
        .map(|i| {
            // The read point trails by 0..2*depth samples; adding n keeps it positive.
            let p = (i + n) as f64 - depth * (1.0 + lfo.next());
            let i0 = p as usize;
            let fr = p - i0 as f64;
            buf[i0 % n] * (1.0 - fr) + buf[(i0 + 1) % n] * fr
        })
        .collect()
}

fn rms(x: &[f64]) -> f64 {
    (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).sqrt()
}

/// Mixes the stems, adds the room, and puts it on the record.
fn master(stems: &Stems) -> Vec<f32> {
    let n = LOOP_SAMPLES;
    let mut mix: Vec<f64> = (0..n)
        .map(|i| {
            0.95 * f64::from(stems.bass[i])
                + 0.8 * f64::from(stems.drums[i])
                + 0.85 * f64::from(stems.vibes[i])
                + 1.0 * f64::from(stems.lead[i])
        })
        .collect();
    let wet = room(&mix);
    for (m, w) in mix.iter_mut().zip(&wet) {
        *m += 0.22 * w;
    }
    let mut x = wow(&mix);
    // The record's band: no deep lows, no air.
    Biquad::highpass(180.0, 0.707).run_cyclic(&mut x);
    Biquad::lowpass(4500.0, 0.707).run_cyclic(&mut x);
    Biquad::lowpass(4500.0, 0.707).run_cyclic(&mut x);
    // Gentle tube saturation at a fixed drive.
    let peak = x.iter().fold(0.0f64, |m, v| m.max(v.abs())).max(1e-9);
    let drive = 1.6;
    for v in x.iter_mut() {
        *v = (drive * (*v / peak) * 0.8).tanh() / drive.tanh();
    }
    // Surface noise: soft hiss and sparse crackle, wrapped like everything else.
    let mut rng = Rng(0x007a_11e5);
    let hiss_a = one_pole(3000.0);
    let mut h = 0.0;
    for v in x.iter_mut() {
        h += hiss_a * (rng.noise() - h);
        *v += 0.006 * h;
    }
    let seconds = n as f64 / SR;
    let clicks = (seconds * 3.5) as usize;
    for _ in 0..clicks {
        let at = (rng.next() * n as f64) as usize % n;
        let big = rng.next() < 0.08;
        let amp = if big { 0.12 } else { 0.02 + 0.04 * rng.next() } * if rng.next() < 0.5 { -1.0 } else { 1.0 };
        for k in 0..6 {
            x[(at + k) % n] += amp * (-(k as f64) / 1.2).exp() * if k % 2 == 0 { 1.0 } else { -0.6 };
        }
    }
    // Level: RMS to the target, then a soft ceiling for the peaks.
    let g = TARGET_RMS / rms(&x).max(1e-9);
    x.iter()
        .map(|&v| {
            let y = v * g;
            let lim = PEAK_LIMIT * 0.98;
            let out = if y.abs() > lim * 0.8 {
                let knee = lim * 0.8;
                y.signum() * (knee + (lim - knee) * ((y.abs() - knee) / (lim - knee)).tanh())
            } else {
                y
            };
            out as f32
        })
        .collect()
}
