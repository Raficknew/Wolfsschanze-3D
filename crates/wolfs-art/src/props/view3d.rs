//! A tiny perspective kit for the first-person weapons: the eye at the origin looks along +z (x right, y down), and
//! a point projects onto the weapon frame round the crosshair, so anything aimed along the view direction recedes
//! into the screen towards it. Weapon parts are convex solids (boxes, prisms) in a gun frame whose forward axis runs
//! from the gun's rear to a point straight ahead of the eye; they are drawn as inked cartoon shapes: a heavy outline
//! round the silhouette, flat-shaded faces in a few greys, thin edges between faces.

use super::ink::*;

pub type V3 = [f32; 3];

pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn mul(a: V3, k: f32) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn norm(a: V3) -> V3 {
    mul(a, 1.0 / dot(a, a).sqrt().max(1e-6))
}

/// The projection onto the frame: `aim` is the crosshair in frame sprite pixels, `f` the focal length in sprite
/// pixels per unit at depth 1.
#[derive(Clone, Copy)]
pub struct Eye {
    pub aim: Pt,
    pub f: f32,
}

impl Eye {
    pub fn p(&self, v: V3) -> Pt {
        let z = v[2].max(0.5);
        (self.aim.0 + self.f * v[0] / z, self.aim.1 + self.f * v[1] / z)
    }

    /// Sprite pixels per unit at the depth of `v` (for sizing 2D details drawn at a 3D point).
    pub fn k(&self, v: V3) -> f32 {
        self.f / v[2].max(0.5)
    }
}

/// A gun frame: origin at the gun's rear, `u` forward along the barrel, `r` to the gun's right, `d` down.
#[derive(Clone, Copy)]
pub struct Gun {
    pub eye: Eye,
    pub o: V3,
    pub u: V3,
    pub r: V3,
    pub d: V3,
}

impl Gun {
    /// The gun's rear at `o`, its barrel aimed at the point `ahead` units straight ahead of the eye (so the barrel
    /// line passes through the crosshair there), pitched up by `pitch_deg` (recoil) and rolled by `roll_deg`
    /// (clockwise, top to the right).
    pub fn aimed(eye: Eye, o: V3, ahead: f32, pitch_deg: f32, roll_deg: f32) -> Self {
        let u0 = norm(sub([0.0, 0.0, ahead], o));
        let down = [0.0, 1.0, 0.0];
        let r0 = norm(cross(down, u0));
        let d0 = cross(u0, r0);
        let a = pitch_deg.to_radians();
        let u = norm(sub(mul(u0, a.cos()), mul(d0, a.sin())));
        let d1 = cross(u, r0);
        let b = roll_deg.to_radians();
        let r = norm(add(mul(r0, b.cos()), mul(d1, b.sin())));
        let d = cross(u, r);
        Gun { eye, o, u, r, d }
    }

    /// The point `s` forward, `x` right and `y` down of the gun's rear.
    pub fn at(&self, s: f32, x: f32, y: f32) -> V3 {
        add(add(add(self.o, mul(self.u, s)), mul(self.r, x)), mul(self.d, y))
    }

    pub fn p(&self, s: f32, x: f32, y: f32) -> Pt {
        self.eye.p(self.at(s, x, y))
    }

    /// Sprite pixels per gun unit at gun point (s, x, y).
    pub fn k(&self, s: f32, x: f32, y: f32) -> f32 {
        self.eye.k(self.at(s, x, y))
    }
}

/// Light from the upper left and slightly behind the eye: the gun's top is brightest, its left face mid, its back face
/// darker.
const LIGHT_DIR: V3 = [-0.55, -0.75, -0.38];

/// A convex solid: world-space vertices and faces (vertex index loops, counter-clockwise seen from outside is not
/// required: the outward side is found from the solid's centre).
pub struct Solid {
    pub v: Vec<V3>,
    pub faces: Vec<Vec<usize>>,
}

/// Shades a solid face by its outward normal: `base` is the material's mid grey.
fn shade(base: f32, n: V3) -> f32 {
    let l = dot(n, norm(LIGHT_DIR)).max(-0.3);
    // Three flat bands, the period's simple cel shading.
    let band = if l > 0.55 {
        0.16
    } else if l > 0.1 {
        0.05
    } else {
        -0.08
    };
    (base + band).clamp(INK + 0.05, PAPER)
}

impl Solid {
    /// A box in gun space: `s0..s1` along the barrel, `x0..x1` across, `y0..y1` down, with the far end scaled by
    /// `taper` round the box's axis (a slight cartoon taper).
    #[allow(clippy::too_many_arguments)]
    pub fn gun_box(g: &Gun, s0: f32, s1: f32, x0: f32, x1: f32, y0: f32, y1: f32, taper: f32) -> Self {
        let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let mut v = Vec::with_capacity(8);
        for (s, k) in [(s0, 1.0), (s1, taper)] {
            for (x, y) in [(x0, y0), (x1, y0), (x1, y1), (x0, y1)] {
                v.push(g.at(s, cx + (x - cx) * k, cy + (y - cy) * k));
            }
        }
        let faces = vec![vec![0, 1, 2, 3], vec![4, 5, 6, 7], vec![0, 1, 5, 4], vec![1, 2, 6, 5], vec![2, 3, 7, 6], vec![3, 0, 4, 7]];
        Solid { v, faces }
    }

    /// A prism of `n` sides round the barrel axis from `s0` to `s1`, centred at (x, y), radius r0 at s0 and r1 at s1.
    #[allow(clippy::too_many_arguments)]
    pub fn gun_prism(g: &Gun, s0: f32, s1: f32, x: f32, y: f32, r0: f32, r1: f32, n: usize) -> Self {
        let mut v = Vec::with_capacity(n * 2);
        for (s, r) in [(s0, r0), (s1, r1)] {
            for i in 0..n {
                let a = (i as f32 + 0.5) / n as f32 * std::f32::consts::TAU;
                v.push(g.at(s, x + a.cos() * r, y + a.sin() * r));
            }
        }
        let mut faces = vec![(0..n).collect::<Vec<_>>(), (n..2 * n).collect()];
        for i in 0..n {
            let j = (i + 1) % n;
            faces.push(vec![i, j, n + j, n + i]);
        }
        Solid { v, faces }
    }

    fn centre(&self) -> V3 {
        let s = self.v.iter().fold([0.0; 3], |a, b| add(a, *b));
        mul(s, 1.0 / self.v.len() as f32)
    }

    /// Outward normal and centre of face `f`.
    fn face(&self, f: &[usize]) -> (V3, V3) {
        let c = mul(f.iter().fold([0.0; 3], |a, &i| add(a, self.v[i])), 1.0 / f.len() as f32);
        let n = norm(cross(sub(self.v[f[1]], self.v[f[0]]), sub(self.v[f[2]], self.v[f[0]])));
        let n = if dot(n, sub(c, self.centre())) < 0.0 { mul(n, -1.0) } else { n };
        (n, c)
    }

    /// The faces the eye sees, far to near, with their normals.
    pub fn visible(&self) -> Vec<(Vec<usize>, V3, V3)> {
        let mut out: Vec<(Vec<usize>, V3, V3)> = self
            .faces
            .iter()
            .filter_map(|f| {
                let (n, c) = self.face(f);
                (dot(n, mul(c, -1.0)) > 1e-4).then(|| (f.clone(), n, c))
            })
            .collect();
        out.sort_by(|a, b| b.2[2].partial_cmp(&a.2[2]).unwrap_or(std::cmp::Ordering::Equal));
        out
    }

    /// The projected silhouette (convex hull of the projected vertices).
    pub fn outline(&self, eye: &Eye) -> Vec<Pt> {
        hull(self.v.iter().map(|&v| eye.p(v)).collect())
    }

    /// Draws the solid inked: heavy outline, faces flat-shaded round `base`, thin edges.
    pub fn draw(&self, ink: &mut Ink, eye: &Eye, base: f32, round: f32) {
        self.draw_with(ink, eye, base, round, |_, _, _| {});
    }

    /// As `draw`, then `detail` draws on each visible face (its vertex loop and normal), clipped to the silhouette.
    pub fn draw_with(&self, ink: &mut Ink, eye: &Eye, base: f32, round: f32, mut detail: impl FnMut(&mut Ink, &[Pt], V3)) {
        let sil = soft(&self.outline(eye), round);
        let lw = ink.line;
        ink.back(&sil, lw);
        ink.fill(&sil, base);
        let m = ink.mask(&sil);
        for (f, n, _) in self.visible() {
            let pts: Vec<Pt> = f.iter().map(|&i| eye.p(self.v[i])).collect();
            if pts.len() < 3 {
                continue;
            }
            let face = poly(&pts);
            ink.fill_in(&face, shade(base, n), &m);
            let mut closed = pts.clone();
            closed.push(pts[0]);
            if let Some(p) = polyline(&closed) {
                ink.stroke_in(&p, lw * 0.32, INK, &m);
            }
            detail(ink, &pts, n);
        }
        ink.stroke(&sil, lw * 0.55, INK);
    }
}

/// Convex hull (monotone chain), counter-clockwise on screen.
pub fn hull(mut pts: Vec<Pt>) -> Vec<Pt> {
    pts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    pts.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-4 && (a.1 - b.1).abs() < 1e-4);
    if pts.len() < 3 {
        return pts;
    }
    let turn = |o: Pt, a: Pt, b: Pt| (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0);
    let mut lower: Vec<Pt> = Vec::new();
    for &p in &pts {
        while lower.len() >= 2 && turn(lower[lower.len() - 2], lower[lower.len() - 1], p) <= 0.0 {
            lower.pop();
        }
        lower.push(p);
    }
    let mut upper: Vec<Pt> = Vec::new();
    for &p in pts.iter().rev() {
        while upper.len() >= 2 && turn(upper[upper.len() - 2], upper[upper.len() - 1], p) <= 0.0 {
            upper.pop();
        }
        upper.push(p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

/// Bilinear point on a face quad (a, b, c, d in loop order) at (t along a->b, w along a->d).
pub fn on_quad(q: &[Pt], t: f32, w: f32) -> Pt {
    let ab = (q[0].0 + (q[1].0 - q[0].0) * t, q[0].1 + (q[1].1 - q[0].1) * t);
    let dc = (q[3].0 + (q[2].0 - q[3].0) * t, q[3].1 + (q[2].1 - q[3].1) * t);
    (ab.0 + (dc.0 - ab.0) * w, ab.1 + (dc.1 - ab.1) * w)
}
