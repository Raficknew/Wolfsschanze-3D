//! Fixed step, vector maths, the seeded rng and the few JavaScript number functions whose exact results the
//! simulation depends on (port of `src/core`).

pub const TICK_RATE: f64 = 60.0;
pub const DT: f64 = 1.0 / TICK_RATE;
pub const MAX_STEPS_PER_FRAME: u32 = 5;

/// A point or direction in tile coordinates; y grows south.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Vec2 {
    pub x: f64,
    pub y: f64,
}

impl Vec2 {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

pub const fn v2(x: f64, y: f64) -> Vec2 {
    Vec2 { x, y }
}

/// Accumulates real time and runs whole ticks of `dt`, at most `max_steps` per call.
#[derive(Clone, Debug)]
pub struct FixedStep {
    dt: f64,
    max_steps: u32,
    acc: f64,
}

impl FixedStep {
    pub fn new(dt: f64, max_steps: u32) -> Self {
        Self { dt, max_steps, acc: 0.0 }
    }

    /// Accumulates `real_dt_sec` and runs `step` for each whole tick. Returns the number of steps run.
    pub fn advance(&mut self, real_dt_sec: f64, mut step: impl FnMut()) -> u32 {
        self.acc += real_dt_sec;
        let mut steps = 0;
        while self.acc >= self.dt && steps < self.max_steps {
            step();
            self.acc -= self.dt;
            steps += 1;
        }
        // Hit the cap with time left over: drop it instead of spiralling.
        if self.acc >= self.dt {
            self.acc = 0.0;
        }
        steps
    }

    /// Fraction of a tick left in the accumulator, in [0, 1).
    pub fn alpha(&self) -> f64 {
        (self.acc / self.dt).max(0.0)
    }
}

const TWO_PI: f64 = std::f64::consts::PI * 2.0;

/// Normalizes an angle to the range (-PI, PI].
pub fn norm_angle(a: f64) -> f64 {
    let mut r = a % TWO_PI;
    if r <= -std::f64::consts::PI {
        r += TWO_PI;
    } else if r > std::f64::consts::PI {
        r -= TWO_PI;
    }
    r
}

/// Angle in radians of the direction from `from` to `to`.
pub fn angle_to(from: Vec2, to: Vec2) -> f64 {
    atan2(to.y - from.y, to.x - from.x)
}

/// mulberry32: deterministic PRNG whose state is a single u32 (bit-identical to the TypeScript version).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rng {
    state: u32,
}

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self { state: seed }
    }

    /// Uniform float in [0, 1).
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> f64 {
        self.state = self.state.wrapping_add(0x6d2b_79f5);
        let mut t = self.state;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }

    /// Uniform float in [min, max).
    pub fn range(&mut self, min: f64, max: f64) -> f64 {
        min + self.next() * (max - min)
    }

    /// Current internal state; `Rng::new(state)` resumes the sequence.
    pub fn state(&self) -> u32 {
        self.state
    }
}

// ---- Number functions -------------------------------------------------------------------------------------------
// The simulation was written against JavaScript's Math. These match it, so a run here takes the same path as one in
// the browser build of the TypeScript original (the port is checked against it tick by tick).

pub fn sin(x: f64) -> f64 {
    libm::sin(x)
}

pub fn cos(x: f64) -> f64 {
    libm::cos(x)
}

pub fn atan2(y: f64, x: f64) -> f64 {
    libm::atan2(y, x)
}

/// `Math.hypot(a, b)` as V8 computes it: scaled by the larger magnitude, squares summed with Kahan compensation.
pub fn hypot(a: f64, b: f64) -> f64 {
    if a.is_infinite() || b.is_infinite() {
        return f64::INFINITY;
    }
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    let (a, b) = (a.abs(), b.abs());
    let max = a.max(b);
    if max == 0.0 {
        return 0.0;
    }
    let mut sum = 0.0;
    let mut compensation = 0.0;
    for v in [a, b] {
        let n = v / max;
        let summand = n * n - compensation;
        let preliminary = sum + summand;
        compensation = (preliminary - sum) - summand;
        sum = preliminary;
    }
    sum.sqrt() * max
}

/// `Math.round`: halves round towards +infinity.
pub fn js_round(x: f64) -> f64 {
    let c = x.ceil();
    if c - 0.5 > x { c - 1.0 } else { c }
}

/// `Math.sign` for finite numbers (zero keeps its sign).
pub fn js_sign(x: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        x
    }
}

/// Integer part of `floor(v)` as a tile coordinate.
#[inline]
pub fn fl(v: f64) -> i32 {
    v.floor() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rng_matches_typescript_sequence() {
        // First values of createRng(1) and createRng(7) in the TypeScript original.
        let mut r = Rng::new(1);
        let got: Vec<f64> = (0..3).map(|_| r.next()).collect();
        assert_eq!(got, vec![0.6270739405881613, 0.002735721180215478, 0.5274470399599522]);
    }

    #[test]
    fn norm_angle_range() {
        use std::f64::consts::PI;
        assert_eq!(norm_angle(PI), PI);
        assert_eq!(norm_angle(-PI), PI);
        assert!((norm_angle(3.0 * PI) - PI).abs() < 1e-12);
        assert_eq!(norm_angle(0.5), 0.5);
    }

    #[test]
    fn js_round_halves_up() {
        assert_eq!(js_round(2.5), 3.0);
        assert_eq!(js_round(-2.5), -2.0);
        assert_eq!(js_round(0.49999999999999994), 0.0);
    }

    #[test]
    fn fixed_step_caps_and_drops() {
        let mut fs = FixedStep::new(DT, 5);
        let mut n = 0;
        assert_eq!(fs.advance(1.0, || n += 1), 5);
        assert_eq!(n, 5);
        assert_eq!(fs.alpha(), 0.0);
    }
}
