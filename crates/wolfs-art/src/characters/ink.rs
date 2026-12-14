//! A small ink-and-paint toolkit over tiny-skia: shapes are collected into a `Sketch`, then painted the cel way. A
//! thick ink silhouette is laid under everything first, then every shape in order gets a thin ink rim and its flat grey
//! fill. The result is the 1930s look: a heavy outer contour, thinner inner lines where shapes overlap, and tapered
//! brush strokes for faces and folds.

use tiny_skia::{Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Rect, Stroke, Transform};
use wolfs_game::image::RgbaImage;

pub type P = (f32, f32);

/// Ink black.
pub const INK: f32 = 0.03;

#[derive(Clone)]
enum Geo {
    /// A closed area.
    Area(Path),
    /// A centre line stroked with a width (round caps), for limbs, straps and barrels.
    Line(Path, f32),
}

#[derive(Clone)]
struct Part {
    geo: Geo,
    /// Grey of the fill.
    grey: f32,
    /// Width of the ink rim outside the shape (0: none).
    rim: f32,
    /// Part of the heavy outer silhouette.
    sil: bool,
    xf: Transform,
}

/// Shapes in design units (one unit = one pixel of the original sprite frame), painted in insertion order.
pub struct Sketch {
    parts: Vec<Part>,
    /// Transform applied to the shapes added from now on.
    pub xf: Transform,
    /// Ink rim of rimmed shapes.
    pub rim: f32,
    /// How far the heavy silhouette reaches beyond the shapes.
    pub sil_w: f32,
}

impl Sketch {
    pub fn new(rim: f32, sil_w: f32) -> Self {
        Self { parts: Vec::new(), xf: Transform::identity(), rim, sil_w }
    }

    fn push(&mut self, geo: Geo, grey: f32, rim: f32, sil: bool) {
        self.parts.push(Part { geo, grey, rim, sil, xf: self.xf });
    }

    /// A smooth closed shape through `pts` (Catmull-Rom), inked and in the silhouette.
    pub fn blob(&mut self, pts: &[P], grey: f32) -> &mut Self {
        if let Some(p) = smooth_closed(pts) {
            self.push(Geo::Area(p), grey, self.rim, true);
        }
        self
    }

    /// A straight-edged closed shape, inked and in the silhouette.
    pub fn poly(&mut self, pts: &[P], grey: f32) -> &mut Self {
        if let Some(p) = polygon(pts) {
            self.push(Geo::Area(p), grey, self.rim, true);
        }
        self
    }

    /// An ellipse, inked and in the silhouette.
    pub fn oval(&mut self, c: P, rx: f32, ry: f32, grey: f32) -> &mut Self {
        if let Some(p) = oval(c, rx, ry) {
            self.push(Geo::Area(p), grey, self.rim, true);
        }
        self
    }

    /// A noodle: a smooth open centre line stroked `w` wide, inked and in the silhouette.
    pub fn limb(&mut self, pts: &[P], w: f32, grey: f32) -> &mut Self {
        if let Some(p) = smooth_open(pts) {
            self.push(Geo::Line(p, w), grey, self.rim, true);
        }
        self
    }

    /// A tapered brush stroke in ink, thickest in the middle: brows, mouths, folds.
    pub fn brush(&mut self, pts: &[P], w: f32) -> &mut Self {
        let poly = brush_outline(pts, |t| w * (0.3 + 0.7 * (std::f32::consts::PI * t).sin()));
        if let Some(p) = polygon(&poly) {
            self.push(Geo::Area(p), INK, 0.0, false);
        }
        self
    }

    /// A brush stroke whose width runs from `w0` to `w1`.
    pub fn brush_taper(&mut self, pts: &[P], w0: f32, w1: f32) -> &mut Self {
        let poly = brush_outline(pts, |t| w0 + (w1 - w0) * t);
        if let Some(p) = polygon(&poly) {
            self.push(Geo::Area(p), INK, 0.0, false);
        }
        self
    }

    /// A constant-width round-capped ink line.
    pub fn line(&mut self, pts: &[P], w: f32) -> &mut Self {
        if let Some(p) = smooth_open(pts) {
            self.push(Geo::Line(p, w), INK, 0.0, false);
        }
        self
    }

    /// A flat patch with no rim and outside the silhouette: shading, highlights, pupils.
    pub fn spot(&mut self, pts: &[P], grey: f32) -> &mut Self {
        if let Some(p) = smooth_closed(pts) {
            self.push(Geo::Area(p), grey, 0.0, false);
        }
        self
    }

    /// An ellipse patch with no rim and outside the silhouette.
    pub fn dot(&mut self, c: P, rx: f32, ry: f32, grey: f32) -> &mut Self {
        if let Some(p) = oval(c, rx, ry) {
            self.push(Geo::Area(p), grey, 0.0, false);
        }
        self
    }

    /// Takes the last shape out of the heavy silhouette (inner details that are rimmed but sit inside the figure).
    pub fn inner(&mut self) -> &mut Self {
        if let Some(p) = self.parts.last_mut() {
            p.sil = false;
        }
        self
    }

    /// Sets the rim of the last shape.
    pub fn rimmed(&mut self, rim: f32) -> &mut Self {
        if let Some(p) = self.parts.last_mut() {
            p.rim = rim;
        }
        self
    }

    /// A star burst (muzzle flash, seeing stars), inked.
    pub fn star(&mut self, c: P, r_out: f32, r_in: f32, n: usize, rot: f32, grey: f32) -> &mut Self {
        let pts: Vec<P> = (0..n * 2)
            .map(|i| {
                let a = rot + i as f32 * std::f32::consts::PI / n as f32;
                let r = if i % 2 == 0 { r_out } else { r_in };
                (c.0 + a.cos() * r, c.1 + a.sin() * r)
            })
            .collect();
        self.poly(&pts, grey)
    }

    /// Paints the sketch into a `w` x `h` design-unit frame at `scale` texels per unit. Grey goes to RGB, alpha as
    /// painted (not premultiplied).
    pub fn render(&self, w: f32, h: f32, scale: f32) -> RgbaImage {
        let (pw, ph) = ((w * scale).round() as u32, (h * scale).round() as u32);
        let mut pm = Pixmap::new(pw, ph).expect("frame size");
        let base = Transform::from_scale(scale, scale);
        let ink = paint(INK);
        for p in self.parts.iter().filter(|p| p.sil) {
            let t = base.pre_concat(p.xf);
            match &p.geo {
                Geo::Area(path) => {
                    pm.fill_path(path, &ink, FillRule::Winding, t, None);
                    pm.stroke_path(path, &ink, &stroke(self.sil_w * 2.0), t, None);
                }
                Geo::Line(path, w) => pm.stroke_path(path, &ink, &stroke(w + self.sil_w * 2.0), t, None),
            }
        }
        for p in &self.parts {
            let t = base.pre_concat(p.xf);
            let fill = paint(p.grey);
            match &p.geo {
                Geo::Area(path) => {
                    if p.rim > 0.0 {
                        pm.stroke_path(path, &ink, &stroke(p.rim * 2.0), t, None);
                    }
                    pm.fill_path(path, &fill, FillRule::Winding, t, None);
                }
                Geo::Line(path, w) => {
                    if p.rim > 0.0 {
                        pm.stroke_path(path, &ink, &stroke(w + p.rim * 2.0), t, None);
                    }
                    pm.stroke_path(path, &fill, &stroke(*w), t, None);
                }
            }
        }
        let mut img = RgbaImage::new(pw, ph);
        for (i, px) in pm.pixels().iter().enumerate() {
            let c = px.demultiply();
            img.data[i * 4..i * 4 + 4].copy_from_slice(&[c.red(), c.red(), c.red(), c.alpha()]);
        }
        img
    }
}

fn paint(grey: f32) -> Paint<'static> {
    let mut p = Paint::default();
    let g = grey.clamp(0.0, 1.0);
    p.set_color(Color::from_rgba(g, g, g, 1.0).expect("grey"));
    p.anti_alias = true;
    p
}

fn stroke(width: f32) -> Stroke {
    Stroke { width: width.max(0.01), line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() }
}

fn oval(c: P, rx: f32, ry: f32) -> Option<Path> {
    PathBuilder::from_oval(Rect::from_ltrb(c.0 - rx, c.1 - ry, c.0 + rx, c.1 + ry)?)
}

fn polygon(pts: &[P]) -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(pts.first()?.0, pts[0].1);
    for p in &pts[1..] {
        pb.line_to(p.0, p.1);
    }
    pb.close();
    pb.finish()
}

/// Catmull-Rom control points of the segment p1 -> p2.
fn cr(p0: P, p1: P, p2: P, p3: P) -> (P, P) {
    ((p1.0 + (p2.0 - p0.0) / 6.0, p1.1 + (p2.1 - p0.1) / 6.0), (p2.0 - (p3.0 - p1.0) / 6.0, p2.1 - (p3.1 - p1.1) / 6.0))
}

fn smooth_closed(pts: &[P]) -> Option<Path> {
    let n = pts.len();
    if n < 3 {
        return None;
    }
    let mut pb = PathBuilder::new();
    pb.move_to(pts[0].0, pts[0].1);
    for i in 0..n {
        let (c1, c2) = cr(pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n], pts[(i + 2) % n]);
        let e = pts[(i + 1) % n];
        pb.cubic_to(c1.0, c1.1, c2.0, c2.1, e.0, e.1);
    }
    pb.close();
    pb.finish()
}

fn smooth_open(pts: &[P]) -> Option<Path> {
    let n = pts.len();
    if n < 2 {
        return None;
    }
    let mut pb = PathBuilder::new();
    pb.move_to(pts[0].0, pts[0].1);
    for i in 0..n - 1 {
        let (c1, c2) = cr(pts[i.saturating_sub(1)], pts[i], pts[i + 1], pts[(i + 2).min(n - 1)]);
        pb.cubic_to(c1.0, c1.1, c2.0, c2.1, pts[i + 1].0, pts[i + 1].1);
    }
    pb.finish()
}

/// Points along the open Catmull-Rom curve through `pts`.
fn sample_open(pts: &[P], steps: usize) -> Vec<P> {
    let n = pts.len();
    if n < 2 {
        return pts.to_vec();
    }
    let mut out = vec![pts[0]];
    for i in 0..n - 1 {
        let p0 = pts[i];
        let p3 = pts[i + 1];
        let (c1, c2) = cr(pts[i.saturating_sub(1)], p0, p3, pts[(i + 2).min(n - 1)]);
        for s in 1..=steps {
            let t = s as f32 / steps as f32;
            let u = 1.0 - t;
            let b = |a: f32, b: f32, c: f32, d: f32| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
            out.push((b(p0.0, c1.0, c2.0, p3.0), b(p0.1, c1.1, c2.1, p3.1)));
        }
    }
    out
}

/// The outline polygon of a stroke along `pts` whose width at fraction t is `width(t)`.
fn brush_outline(pts: &[P], width: impl Fn(f32) -> f32) -> Vec<P> {
    let s = sample_open(pts, 10);
    let n = s.len();
    if n < 2 {
        return Vec::new();
    }
    let mut left = Vec::with_capacity(n);
    let mut right = Vec::with_capacity(n);
    for i in 0..n {
        let a = s[i.saturating_sub(1)];
        let b = s[(i + 1).min(n - 1)];
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = (dx * dx + dy * dy).sqrt().max(1e-6);
        let (nx, ny) = (-dy / l, dx / l);
        let hw = width(i as f32 / (n - 1) as f32) * 0.5;
        left.push((s[i].0 + nx * hw, s[i].1 + ny * hw));
        right.push((s[i].0 - nx * hw, s[i].1 - ny * hw));
    }
    right.reverse();
    left.extend(right);
    left
}

/// Rotation by `deg` degrees about `at`, for whole-figure tilts.
pub fn rot(deg: f32, at: P) -> Transform {
    Transform::from_rotate_at(deg, at.0, at.1)
}

/// Scale about `at`: squash and stretch.
pub fn squash(sx: f32, sy: f32, at: P) -> Transform {
    Transform::from_translate(at.0, at.1).pre_scale(sx, sy).pre_translate(-at.0, -at.1)
}
