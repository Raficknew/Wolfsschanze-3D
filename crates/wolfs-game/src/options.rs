//! Player options (port of `src/game/options.ts`). The stored JSON is byte-compatible with the TypeScript game's.

use serde_json::Value;

use crate::jsnum::js_num;
use crate::store::Store;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    pub gamma: f64,
    pub sensitivity: f64,
    pub volume: f64,
    /// Tactical AI (the local decision server); Off is the missing key when stored.
    pub tactical_ai: bool,
}

/// The three sliders.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OptionKey {
    Gamma,
    Sensitivity,
    Volume,
}

impl Options {
    pub fn get(&self, k: OptionKey) -> f64 {
        match k {
            OptionKey::Gamma => self.gamma,
            OptionKey::Sensitivity => self.sensitivity,
            OptionKey::Volume => self.volume,
        }
    }

    pub fn with(&self, k: OptionKey, v: f64) -> Options {
        let mut o = *self;
        match k {
            OptionKey::Gamma => o.gamma = v,
            OptionKey::Sensitivity => o.sensitivity = v,
            OptionKey::Volume => o.volume = v,
        }
        o
    }
}

pub fn option_range(k: OptionKey) -> (f64, f64) {
    match k {
        OptionKey::Gamma => (0.6, 1.6),
        OptionKey::Sensitivity => (0.2, 3.0),
        OptionKey::Volume => (0.0, 1.0),
    }
}

pub const DEFAULT_OPTIONS: Options = Options { gamma: 1.0, sensitivity: 1.0, volume: 0.8, tactical_ai: false };
pub const OPTIONS_KEY: &str = "wolfsschanze.options.v1";

fn clamp(v: f64, (lo, hi): (f64, f64)) -> f64 {
    // Math.min(hi, Math.max(lo, v)): NaN stays NaN.
    if v.is_nan() { v } else { v.max(lo).min(hi) }
}

/// The sliders clamped.
pub fn clamp_options(o: Options) -> Options {
    Options {
        gamma: clamp(o.gamma, option_range(OptionKey::Gamma)),
        sensitivity: clamp(o.sensitivity, option_range(OptionKey::Sensitivity)),
        volume: clamp(o.volume, option_range(OptionKey::Volume)),
        tactical_ai: o.tactical_ai,
    }
}

/// `o` with Tactical AI on or off.
pub fn with_tactical_ai(o: Options, on: bool) -> Options {
    clamp_options(Options { tactical_ai: on, ..o })
}

fn field(v: Option<&Value>, def: f64) -> f64 {
    match v.and_then(Value::as_f64) {
        Some(n) if n.is_finite() => n,
        _ => def,
    }
}

/// Reads the options; anything missing or invalid falls back to the defaults (per field), out-of-range is clamped.
/// Tactical AI is on only for a stored `true`. Never fails.
pub fn load_options(store: &dyn Store) -> Options {
    let Ok(Some(raw)) = store.get(OPTIONS_KEY) else { return DEFAULT_OPTIONS };
    if raw.is_empty() {
        return DEFAULT_OPTIONS;
    }
    let Ok(v) = serde_json::from_str::<Value>(&raw) else { return DEFAULT_OPTIONS };
    let Some(r) = v.as_object() else { return DEFAULT_OPTIONS };
    if r.get("version").and_then(Value::as_f64) != Some(1.0) {
        return DEFAULT_OPTIONS;
    }
    clamp_options(Options {
        gamma: field(r.get("gamma"), DEFAULT_OPTIONS.gamma),
        sensitivity: field(r.get("sensitivity"), DEFAULT_OPTIONS.sensitivity),
        volume: field(r.get("volume"), DEFAULT_OPTIONS.volume),
        tactical_ai: r.get("tacticalAi") == Some(&Value::Bool(true)),
    })
}

/// `JSON.stringify({ version: 1, ...clampOptions(o) })` of the TypeScript game: `tacticalAi` only when on.
pub fn options_json(o: Options) -> String {
    let c = clamp_options(o);
    let mut s = format!(
        "{{\"version\":1,\"gamma\":{},\"sensitivity\":{},\"volume\":{}",
        js_num(c.gamma),
        js_num(c.sensitivity),
        js_num(c.volume)
    );
    if c.tactical_ai {
        s.push_str(",\"tacticalAi\":true");
    }
    s.push('}');
    s
}

/// Writes the clamped options; a failing store is ignored.
pub fn save_options(store: &mut dyn Store, o: Options) {
    let _ = store.set(OPTIONS_KEY, &options_json(o));
}
