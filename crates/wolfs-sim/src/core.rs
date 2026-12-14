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

/// `Math.sin` as V8 computes it (fdlibm).
pub fn sin(x: f64) -> f64 {
    fdlibm::sin(x)
}

/// `Math.cos` as V8 computes it (fdlibm).
pub fn cos(x: f64) -> f64 {
    fdlibm::cos(x)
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

/// Port of fdlibm's sin and cos as V8 ships them (src/base/ieee754.cc). musl's versions, which the `libm` crate
/// follows, use a different cosine kernel and differ from V8 in the last bit for some angles.
#[allow(clippy::excessive_precision, clippy::approx_constant, clippy::eq_op)]
mod fdlibm {
    #[inline]
    fn hi(x: f64) -> i32 {
        (x.to_bits() >> 32) as u32 as i32
    }

    const HALF: f64 = 5.00000000000000000000e-01;
    const S1: f64 = -1.66666666666666324348e-01;
    const S2: f64 = 8.33333333332248946124e-03;
    const S3: f64 = -1.98412698298579493134e-04;
    const S4: f64 = 2.75573137070700676789e-06;
    const S5: f64 = -2.50507602534068634195e-08;
    const S6: f64 = 1.58969099521155010221e-10;

    fn kernel_sin(x: f64, y: f64, iy: i32) -> f64 {
        let ix = hi(x) & 0x7fff_ffff;
        if ix < 0x3e40_0000 && x as i32 == 0 {
            return x;
        }
        let z = x * x;
        let v = z * x;
        let r = S2 + z * (S3 + z * (S4 + z * (S5 + z * S6)));
        if iy == 0 { x + v * (S1 + z * r) } else { x - ((z * (HALF * y - v * r) - y) - v * S1) }
    }

    const C1: f64 = 4.16666666666666019037e-02;
    const C2: f64 = -1.38888888888741095749e-03;
    const C3: f64 = 2.48015872894767294178e-05;
    const C4: f64 = -2.75573143513906633035e-07;
    const C5: f64 = 2.08757232129817482790e-09;
    const C6: f64 = -1.13596475577881948265e-11;

    fn kernel_cos(x: f64, y: f64) -> f64 {
        let ix = hi(x) & 0x7fff_ffff;
        if ix < 0x3e40_0000 && x as i32 == 0 {
            return 1.0;
        }
        let z = x * x;
        let r = z * (C1 + z * (C2 + z * (C3 + z * (C4 + z * (C5 + z * C6)))));
        if ix < 0x3fd3_3333 {
            1.0 - (0.5 * z - (z * r - x * y))
        } else {
            let qx = if ix > 0x3fe9_0000 { 0.28125 } else { f64::from_bits(((ix - 0x0020_0000) as u32 as u64) << 32) };
            let hz = 0.5 * z - qx;
            let a = 1.0 - qx;
            a - (hz - (z * r - x * y))
        }
    }

    const INVPIO2: f64 = 6.36619772367581382433e-01;
    const PIO2_1: f64 = 1.57079632673412561417e+00;
    const PIO2_1T: f64 = 6.07710050650619224932e-11;
    const PIO2_2: f64 = 6.07710050630396597660e-11;
    const PIO2_2T: f64 = 2.02226624879595063154e-21;
    const PIO2_3: f64 = 2.02226624871116645580e-21;
    const PIO2_3T: f64 = 8.47842766036889956997e-32;

    /// x reduced by n * pi/2 into (y0 + y1); `None` for |x| beyond the medium range (never reached by game angles).
    fn rem_pio2(x: f64) -> Option<(i32, f64, f64)> {
        let hx = hi(x);
        let ix = hx & 0x7fff_ffff;
        if ix <= 0x3fe9_21fb {
            return Some((0, x, 0.0));
        }
        if ix < 0x4002_d97c {
            if hx > 0 {
                let mut z = x - PIO2_1;
                let (y0, y1);
                if ix != 0x3ff9_21fb {
                    y0 = z - PIO2_1T;
                    y1 = (z - y0) - PIO2_1T;
                } else {
                    z -= PIO2_2;
                    y0 = z - PIO2_2T;
                    y1 = (z - y0) - PIO2_2T;
                }
                return Some((1, y0, y1));
            }
            let mut z = x + PIO2_1;
            let (y0, y1);
            if ix != 0x3ff9_21fb {
                y0 = z + PIO2_1T;
                y1 = (z - y0) + PIO2_1T;
            } else {
                z += PIO2_2;
                y0 = z + PIO2_2T;
                y1 = (z - y0) + PIO2_2T;
            }
            return Some((-1, y0, y1));
        }
        if ix > 0x4139_21fb {
            return None;
        }
        let t = x.abs();
        let n = (t * INVPIO2 + HALF) as i32;
        let fn_ = f64::from(n);
        let mut r = t - fn_ * PIO2_1;
        let mut w = fn_ * PIO2_1T;
        // fdlibm's npio2_hw[n - 1] is the high word of n * pi/2.
        let npio2_hw = |n: i32| hi(f64::from(n) * std::f64::consts::FRAC_PI_2);
        let mut y0;
        if n < 32 && ix != npio2_hw(n) {
            y0 = r - w;
        } else {
            let j = ix >> 20;
            y0 = r - w;
            let i = j - ((hi(y0) >> 20) & 0x7ff);
            if i > 16 {
                let t = r;
                w = fn_ * PIO2_2;
                r = t - w;
                w = fn_ * PIO2_2T - ((t - r) - w);
                y0 = r - w;
                let i = j - ((hi(y0) >> 20) & 0x7ff);
                if i > 49 {
                    let t = r;
                    w = fn_ * PIO2_3;
                    r = t - w;
                    w = fn_ * PIO2_3T - ((t - r) - w);
                    y0 = r - w;
                }
            }
        }
        let y1 = (r - y0) - w;
        if hx < 0 { Some((-n, -y0, -y1)) } else { Some((n, y0, y1)) }
    }

    pub fn sin(x: f64) -> f64 {
        let ix = hi(x) & 0x7fff_ffff;
        if ix <= 0x3fe9_21fb {
            return kernel_sin(x, 0.0, 0);
        }
        if ix >= 0x7ff0_0000 {
            return x - x;
        }
        let Some((n, y0, y1)) = rem_pio2(x) else { return libm::sin(x) };
        match n & 3 {
            0 => kernel_sin(y0, y1, 1),
            1 => kernel_cos(y0, y1),
            2 => -kernel_sin(y0, y1, 1),
            _ => -kernel_cos(y0, y1),
        }
    }

    pub fn cos(x: f64) -> f64 {
        let ix = hi(x) & 0x7fff_ffff;
        if ix <= 0x3fe9_21fb {
            return kernel_cos(x, 0.0);
        }
        if ix >= 0x7ff0_0000 {
            return x - x;
        }
        let Some((n, y0, y1)) = rem_pio2(x) else { return libm::cos(x) };
        match n & 3 {
            0 => kernel_cos(y0, y1),
            1 => -kernel_sin(y0, y1, 1),
            2 => -kernel_cos(y0, y1),
            _ => kernel_sin(y0, y1, 1),
        }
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
    fn trig_matches_v8_where_musl_differs() {
        // Math.cos and Math.sin in V8 (Node 22) for these angles; libm/musl give one ulp more or less.
        let x = f64::from_bits(0xbfe7_a4be_46bc_28f6);
        assert_eq!(cos(x).to_bits(), 0x3fe7_a7d3_7e7e_35ee);
        assert_eq!(sin(x).to_bits(), 0xbfe5_8cde_3bee_44c2);
        let x = f64::from_bits(0xbff2_26f9_161c_ccd1);
        assert_eq!(sin(x).to_bits(), 0xbfed_00a6_4728_a640);
        assert_eq!(cos(x).to_bits(), 0x3fdb_0b6c_0fed_da1c);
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
