//! Low-level voices for the SFX recipes (port of `src/audio/synth.ts`). `rand` stands for `Math.random`.

use crate::graph::{Filter, Graph, Param, Wave};

pub type Rand<'a> = &'a mut dyn FnMut() -> f64;

/// Random start offset into a noise buffer so that offset + dur never runs past its end.
pub fn noise_offset(buffer_dur: f64, dur: f64, rand: Rand) -> f64 {
    rand() * (buffer_dur - dur - 0.02).max(0.0)
}

/// Linear attack to `peak`, then exponential decay to silence over `dur`.
pub fn envelope<G: Graph>(g: &mut G, gain: &G::Node, t0: f64, attack: f64, peak: f64, dur: f64) {
    g.set_value_at(gain, Param::Gain, 0.0001, t0);
    g.linear_ramp(gain, Param::Gain, peak, t0 + attack);
    g.exponential_ramp(gain, Param::Gain, 0.0001, t0 + dur);
}

#[derive(Clone, Copy, Debug)]
pub struct NoiseOpts {
    pub dur: f64,
    pub peak: f64,
    pub attack: f64,
    pub filter: Filter,
    pub freq: f64,
    pub freq_end: Option<f64>,
    pub q: f64,
    /// Start offset into the burst relative to t0.
    pub delay: f64,
}

impl NoiseOpts {
    /// The TypeScript defaults: attack 0.003, low-pass at 2000 Hz, Q 0.7, no delay.
    pub fn new(dur: f64, peak: f64) -> Self {
        Self { dur, peak, attack: 0.003, filter: Filter::Lowpass, freq: 2000.0, freq_end: None, q: 0.7, delay: 0.0 }
    }
    pub fn attack(mut self, v: f64) -> Self {
        self.attack = v;
        self
    }
    pub fn filter(mut self, f: Filter, freq: f64) -> Self {
        self.filter = f;
        self.freq = freq;
        self
    }
    pub fn to(mut self, freq_end: f64) -> Self {
        self.freq_end = Some(freq_end);
        self
    }
    pub fn q(mut self, q: f64) -> Self {
        self.q = q;
        self
    }
    pub fn delay(mut self, d: f64) -> Self {
        self.delay = d;
        self
    }
}

/// Filtered noise burst with an attack/decay envelope.
pub fn noise_burst<G: Graph>(g: &mut G, out: &G::Node, t0: f64, o: NoiseOpts, rand: Rand) {
    let start = t0 + o.delay;
    let (src, buffer_dur) = g.create_noise_source();
    let f = g.create_filter(o.filter);
    g.set_value_at(&f, Param::Frequency, o.freq, start);
    if let Some(end) = o.freq_end {
        g.exponential_ramp(&f, Param::Frequency, end.max(20.0), start + o.dur);
    }
    g.set_value(&f, Param::Q, o.q);
    let gain = g.create_gain();
    envelope(g, &gain, start, o.attack, o.peak, o.dur);
    g.connect(&src, &f);
    g.connect(&f, &gain);
    g.connect(&gain, out);
    let offset = noise_offset(buffer_dur, o.dur, rand);
    g.start(&src, start, Some(offset));
    g.stop(&src, start + o.dur + 0.02);
}

#[derive(Clone, Copy, Debug)]
pub struct ToneOpts {
    pub dur: f64,
    pub peak: f64,
    pub wave: Wave,
    pub freq: f64,
    pub freq_end: Option<f64>,
    pub attack: f64,
    pub delay: f64,
    /// Optional low-pass to soften harsh waveforms.
    pub lowpass: Option<f64>,
}

impl ToneOpts {
    /// The TypeScript defaults: sine, attack 0.004, no glide, no delay, no low-pass.
    pub fn new(dur: f64, peak: f64, freq: f64) -> Self {
        Self { dur, peak, wave: Wave::Sine, freq, freq_end: None, attack: 0.004, delay: 0.0, lowpass: None }
    }
    pub fn wave(mut self, w: Wave) -> Self {
        self.wave = w;
        self
    }
    pub fn to(mut self, freq_end: f64) -> Self {
        self.freq_end = Some(freq_end);
        self
    }
    pub fn attack(mut self, v: f64) -> Self {
        self.attack = v;
        self
    }
    pub fn delay(mut self, d: f64) -> Self {
        self.delay = d;
        self
    }
    pub fn lowpass(mut self, f: f64) -> Self {
        self.lowpass = Some(f);
        self
    }
}

/// Oscillator voice with optional exponential pitch glide and envelope.
pub fn tone<G: Graph>(g: &mut G, out: &G::Node, t0: f64, o: ToneOpts) {
    let start = t0 + o.delay;
    let osc = g.create_oscillator(o.wave);
    g.set_value_at(&osc, Param::Frequency, o.freq, start);
    if let Some(end) = o.freq_end {
        g.exponential_ramp(&osc, Param::Frequency, end.max(20.0), start + o.dur);
    }
    let gain = g.create_gain();
    envelope(g, &gain, start, o.attack, o.peak, o.dur);
    let mut node = osc.clone();
    if let Some(lp) = o.lowpass {
        let f = g.create_filter(Filter::Lowpass);
        g.set_value(&f, Param::Frequency, lp);
        g.connect(&osc, &f);
        node = f;
    }
    g.connect(&node, &gain);
    g.connect(&gain, out);
    g.start(&osc, start, None);
    g.stop(&osc, start + o.dur + 0.02);
}

pub type Formants = [f64; 3];

#[derive(Clone, Copy, Debug)]
pub struct VoiceOpts {
    pub dur: f64,
    pub peak: f64,
    /// Glottal pitch at the start of the cry and at its end (Hz).
    pub f0: f64,
    pub f0_end: f64,
    /// Vowel formant centres (Hz) at the start and at the end.
    pub from: Formants,
    pub to: Formants,
    /// Depth (0..1) of the amplitude flutter that builds up in the tail.
    pub gurgle: f64,
    pub delay: f64,
}

const FORMANT_Q: Formants = [6.0, 9.0, 10.0];
const FORMANT_GAIN: Formants = [1.0, 0.6, 0.3];
/// Everything below this is cut before the formants, so the raw glottal fundamental never dominates.
pub const VOICE_HIGHPASS: f64 = 160.0;
/// Make-up gain: a sawtooth through narrow band-passes loses most of its level.
const VOICE_MAKEUP: f64 = 3.2;

/// Sung/cried vowel: a jittered sawtooth "glottis" with vibrato plus a little breath noise, high-passed and fed
/// through three parallel formant band-passes that glide from one vowel to another. Strong attack, held, then a dying
/// tail with an optional flutter.
pub fn voice<G: Graph>(g: &mut G, out: &G::Node, t0: f64, o: VoiceOpts, rand: Rand) {
    let start = t0 + o.delay;
    let end = start + o.dur;
    let rise = 0.05;

    // Glottal source: pitch scoops up into the cry, then falls in small jittered steps.
    let osc = g.create_oscillator(Wave::Sawtooth);
    g.set_value_at(&osc, Param::Frequency, o.f0 * 0.88, start);
    g.linear_ramp(&osc, Param::Frequency, o.f0, start + rise);
    let steps = 4.0_f64.max(wolfs_sim::core::js_round(o.dur / 0.05)) as i32;
    for i in 1..=steps {
        let k = f64::from(i) / f64::from(steps);
        let base = o.f0 * (o.f0_end / o.f0).powf(k.powf(1.6));
        let v = base * jitter(0.02, rand);
        g.linear_ramp(&osc, Param::Frequency, v, start + rise + (o.dur - rise) * k);
    }
    let vib = g.create_oscillator(Wave::Sine);
    let vib_freq = 5.5 * jitter(0.1, rand);
    g.set_value(&vib, Param::Frequency, vib_freq);
    let vib_depth = g.create_gain();
    g.set_value(&vib_depth, Param::Gain, o.f0 * 0.018);
    g.connect(&vib, &vib_depth);
    g.connect_param(&vib_depth, &osc, Param::Frequency);

    // Breath mixed into the source so the vowel is not a clean synth tone.
    let (breath, breath_dur) = g.create_noise_source();
    let breath_gain = g.create_gain();
    g.set_value(&breath_gain, Param::Gain, 0.1);

    let hp = g.create_filter(Filter::Highpass);
    g.set_value(&hp, Param::Frequency, VOICE_HIGHPASS);
    g.set_value(&hp, Param::Q, 0.7);
    g.connect(&osc, &hp);
    g.connect(&breath, &breath_gain);
    g.connect(&breath_gain, &hp);

    // Amplitude: hard attack, held, then an exponential dying tail.
    let env = g.create_gain();
    let peak = o.peak * VOICE_MAKEUP;
    g.set_value_at(&env, Param::Gain, 0.0001, start);
    g.linear_ramp(&env, Param::Gain, peak, start + 0.02);
    g.linear_ramp(&env, Param::Gain, peak * 0.75, start + o.dur * 0.4);
    g.exponential_ramp(&env, Param::Gain, peak * 0.03, end - 0.03);
    g.linear_ramp(&env, Param::Gain, 0.0001, end);

    // Parallel formants gliding from the first vowel to the second.
    for i in 0..3 {
        let bp = g.create_filter(Filter::Bandpass);
        g.set_value(&bp, Param::Q, FORMANT_Q[i]);
        g.set_value_at(&bp, Param::Frequency, o.from[i], start);
        g.set_value_at(&bp, Param::Frequency, o.from[i], start + o.dur * 0.25);
        g.exponential_ramp(&bp, Param::Frequency, o.to[i], start + o.dur * 0.7);
        let fg = g.create_gain();
        g.set_value(&fg, Param::Gain, FORMANT_GAIN[i]);
        g.connect(&hp, &bp);
        g.connect(&bp, &fg);
        g.connect(&fg, &env);
    }

    // Gurgle: a fast tremolo that fades in over the tail.
    let trem = g.create_gain();
    g.set_value(&trem, Param::Gain, 1.0);
    let flutter = g.create_oscillator(Wave::Sine);
    let flutter_freq = 24.0 * jitter(0.2, rand);
    g.set_value(&flutter, Param::Frequency, flutter_freq);
    let flutter_depth = g.create_gain();
    g.set_value_at(&flutter_depth, Param::Gain, 0.0, start);
    g.set_value_at(&flutter_depth, Param::Gain, 0.0, start + o.dur * 0.45);
    g.linear_ramp(&flutter_depth, Param::Gain, o.gurgle, end);
    g.connect(&flutter, &flutter_depth);
    g.connect_param(&flutter_depth, &trem, Param::Gain);
    g.connect(&env, &trem);
    g.connect(&trem, out);

    for src in [&osc, &vib, &flutter] {
        g.start(src, start, None);
        g.stop(src, end + 0.02);
    }
    let offset = noise_offset(breath_dur, o.dur, rand);
    g.start(&breath, start, Some(offset));
    g.stop(&breath, end + 0.02);
}

/// Random multiplier in [1 - amount, 1 + amount].
pub fn jitter(amount: f64, rand: Rand) -> f64 {
    1.0 + (rand() * 2.0 - 1.0) * amount
}
