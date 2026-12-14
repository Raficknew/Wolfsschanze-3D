//! Numbers written the way JavaScript's `String(number)` / `JSON.stringify` writes them, so the JSON this crate
//! stores (saves, options) and sends (tactics requests) is byte for byte what the TypeScript game wrote.

use serde::{Serialize, Serializer};

/// `String(v)` for a finite number: integers without a fraction, the shortest round-trip digits otherwise, and an
/// exponent below 1e-6 or from 1e21 on. Non-finite numbers give "null" (what JSON.stringify writes for them).
pub fn js_num(v: f64) -> String {
    if !v.is_finite() {
        return "null".to_string();
    }
    if v == 0.0 {
        return "0".to_string();
    }
    let a = v.abs();
    if !(1e-6..1e21).contains(&a) {
        let s = format!("{v:e}");
        // Rust writes 1e21 and 1e-7; JavaScript writes 1e+21 and 1e-7.
        return match s.split_once('e') {
            Some((m, e)) if !e.starts_with('-') => format!("{m}e+{e}"),
            _ => s,
        };
    }
    if v.fract() == 0.0 && a < 9.007_199_254_740_992e15 {
        return format!("{}", v as i64);
    }
    format!("{v}")
}

/// A JSON string literal as JSON.stringify writes it.
pub fn js_str(s: &str) -> String {
    serde_json::to_string(s).expect("a string always serializes")
}

/// Serializes an f64 as JavaScript would: an integral value as an integer (`12`, not `12.0`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JsNum(pub f64);

impl Serialize for JsNum {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let v = self.0;
        if v.is_finite() && v.fract() == 0.0 && v.abs() < 9.007_199_254_740_992e15 {
            s.serialize_i64(v as i64)
        } else if v.is_finite() {
            s.serialize_f64(v)
        } else {
            s.serialize_none()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_like_javascript() {
        assert_eq!(js_num(1.0), "1");
        assert_eq!(js_num(0.8), "0.8");
        assert_eq!(js_num(0.8500000000000001), "0.8500000000000001");
        assert_eq!(js_num(-3.0), "-3");
        assert_eq!(js_num(1e21), "1e+21");
        assert_eq!(js_num(1e-7), "1e-7");
        assert_eq!(js_num(0.000001), "0.000001");
        assert_eq!(js_num(f64::NAN), "null");
        assert_eq!(serde_json::to_string(&JsNum(12.0)).unwrap(), "12");
        assert_eq!(serde_json::to_string(&JsNum(12.5)).unwrap(), "12.5");
    }
}
