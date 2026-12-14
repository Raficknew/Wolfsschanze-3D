//! The recorded enemy death cries (port of the pure part of `src/audio/samples.ts`). The files are served as they
//! are and never re-encoded; trimming and levelling happen in memory after decoding.

use wolfs_game::audio_route::{DOG_DYING_SAMPLES, DYING_SAMPLES, SampleId};
use wolfs_sim::core::js_round;

/// Level of the recorded death cries relative to a 0.9 peak, in dB (Tomasz found 0 dB a touch too loud).
pub const DYING_SAMPLE_GAIN_DB: f64 = -4.0;

/// Peak the recorded death cries are normalised to at decode time: 0.9 * 10^(gain / 20).
pub fn dying_sample_peak() -> f64 {
    0.9 * 10f64.powf(DYING_SAMPLE_GAIN_DB / 20.0)
}

/// Every sample, in the order they are fetched: human cries first, then the dog's.
pub fn all_samples() -> [SampleId; 4] {
    [DYING_SAMPLES[0], DYING_SAMPLES[1], DOG_DYING_SAMPLES[0], DOG_DYING_SAMPLES[1]]
}

/// The file name of a sample under the sink's base URL (the same names as in `src/audio`).
pub fn sample_file(id: SampleId) -> &'static str {
    match id {
        SampleId::Dying1 => "dying-1.mp3",
        SampleId::Dying2 => "dying-2.mp3",
        SampleId::DogDying1 => "dog-dying-1.mp3",
        SampleId::DogDying2 => "dog-dying-2.mp3",
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TrimOpts {
    /// Absolute level that counts as sound.
    pub threshold: f64,
    /// Seconds kept before the first sample over the threshold.
    pub pre_roll: f64,
    /// Seconds kept after the last sample over the threshold; the fade-out runs over this tail.
    pub tail: f64,
    /// Peak level after normalisation.
    pub peak: f64,
}

impl Default for TrimOpts {
    fn default() -> Self {
        Self { threshold: 0.02, pre_roll: 0.02, tail: 0.04, peak: 0.9 }
    }
}

/// A copy of `data` without leading and trailing silence, peak-normalised, with a short linear fade-out. The input
/// is left untouched. A clip that never reaches the threshold comes back as one silent sample.
pub fn trim_and_normalize(data: &[f32], sample_rate: f64, opts: TrimOpts) -> Vec<f32> {
    let pre_roll = js_round(opts.pre_roll * sample_rate) as usize;
    let tail = js_round(opts.tail * sample_rate) as usize;
    let mut first: Option<usize> = None;
    let mut last = 0usize;
    let mut max = 0f64;
    for (i, &v) in data.iter().enumerate() {
        let a = f64::from(v).abs();
        if a > max {
            max = a;
        }
        if a >= opts.threshold {
            if first.is_none() {
                first = Some(i);
            }
            last = i;
        }
    }
    let Some(first) = first else { return vec![0.0] };
    let start = first.saturating_sub(pre_roll);
    let end = data.len().min(last + 1 + tail);
    let mut out = data[start..end].to_vec();
    let k = opts.peak / max;
    let fade = tail.min(out.len());
    let n = out.len();
    for (i, v) in out.iter_mut().enumerate() {
        let left = n - 1 - i;
        let f = if left < fade { left as f64 / fade as f64 } else { 1.0 };
        *v = (f64::from(*v) * k * f) as f32;
    }
    out
}
