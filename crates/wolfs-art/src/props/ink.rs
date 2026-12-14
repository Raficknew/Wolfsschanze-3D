//! A small ink-drawing kit over tiny-skia for the 1930s rubber-hose look: shapes get a bold black brush outline that
//! is heavier on the lower right (the shadow side), flat greys inside, white gleams. Coordinates are in "sprite
//! pixels" (the TypeScript art's pixel grid, so world sizes stay as before); `scale` texels are drawn per sprite pixel.

use tiny_skia::{FillRule, LineCap, LineJoin, Mask, Paint, Path, PathBuilder, Pixmap, Shader, Stroke, Transform};
use wolfs_game::image::RgbaImage;

/// The greys of the palette. Billboards are unlit, so these are the values seen at full light.
pub const INK: f32 = 0.04;
pub const SOOT: f32 = 0.16;
pub const DARK: f32 = 0.27;
pub const MID: f32 = 0.42;
pub const STEEL: f32 = 0.55;
pub const LIGHT: f32 = 0.68;
pub const PALE: f32 = 0.79;
/// Paper white; lamp sprites treat anything above 0.85 as the glowing bulb, so props stay at or below this.
pub const PAPER: f32 = 0.84;
/// Glowing glass (lamps only) and muzzle flashes.
pub const GLOW: f32 = 1.0;

pub type Pt = (f32, f32);

pub struct Ink {
    pm: Pixmap,
    scale: f32,
    /// Applied before the sprite-pixel scale: lets a part be drawn in its own frame (rotated, moved).
    pre: Transform,
    /// Default outline width in sprite pixels.
    pub line: f32,
}

fn paint(g: f32) -> Paint<'static> {
    let v = (g.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    Paint { shader: Shader::SolidColor(tiny_skia::Color::from_rgba8(v, v, v, 255)), anti_alias: true, ..Paint::default() }
}

fn stroke_style(width: f32) -> Stroke {
    Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() }
}

impl Ink {
    /// A transparent canvas of `w` x `h` sprite pixels at `scale` texels per pixel.
    pub fn new(w: f32, h: f32, scale: f32) -> Self {
        let pw = (w * scale).ceil() as u32;
        let ph = (h * scale).ceil() as u32;
        Self { pm: Pixmap::new(pw.max(1), ph.max(1)).expect("canvas size"), scale, pre: Transform::identity(), line: 0.9 }
    }

    fn tf(&self) -> Transform {
        Transform::from_scale(self.scale, self.scale).pre_concat(self.pre)
    }

    /// Draws following parts rotated by `deg` degrees and scaled by `k` about the local origin, which lands on `at`.
    pub fn place_scaled(&mut self, at: Pt, deg: f32, k: f32) {
        self.pre = Transform::from_translate(at.0, at.1).pre_rotate(deg).pre_scale(k, k);
    }

    /// Draws following parts squashed by (sx, sy) about `at` (a cartoon squash-and-stretch of the whole drawing).
    pub fn squash(&mut self, at: Pt, sx: f32, sy: f32) {
        self.pre = Transform::from_translate(at.0, at.1).pre_scale(sx, sy).pre_translate(-at.0, -at.1);
    }

    pub fn unplace(&mut self) {
        self.pre = Transform::identity();
    }

    pub fn fill(&mut self, p: &Path, g: f32) {
        let t = self.tf();
        self.pm.fill_path(p, &paint(g), FillRule::Winding, t, None);
    }

    pub fn fill_in(&mut self, p: &Path, g: f32, clip: &Mask) {
        let t = self.tf();
        self.pm.fill_path(p, &paint(g), FillRule::Winding, t, Some(clip));
    }

    pub fn stroke(&mut self, p: &Path, width: f32, g: f32) {
        let t = self.tf();
        self.pm.stroke_path(p, &paint(g), &stroke_style(width), t, None);
    }

    pub fn stroke_in(&mut self, p: &Path, width: f32, g: f32, clip: &Mask) {
        let t = self.tf();
        self.pm.stroke_path(p, &paint(g), &stroke_style(width), t, Some(clip));
    }

    /// A mask of the inside of `p`, for shading within a shape.
    pub fn mask(&self, p: &Path) -> Mask {
        let mut m = Mask::new(self.pm.width(), self.pm.height()).expect("mask");
        m.fill_path(p, FillRule::Winding, true, self.tf());
        m
    }

    /// The black under-layer of an inked shape: the outline, thicker towards the lower right.
    pub fn back(&mut self, p: &Path, w: f32) {
        let t = self.tf();
        // The heavy side stays lower right on screen whatever the part's own rotation.
        let off = t.post_translate(0.22 * w * self.scale, 0.3 * w * self.scale);
        self.pm.fill_path(p, &paint(INK), FillRule::Winding, off, None);
        self.pm.stroke_path(p, &paint(INK), &stroke_style(w * 1.25), off, None);
        self.pm.stroke_path(p, &paint(INK), &stroke_style(w * 1.25), t, None);
    }

    /// An inked shape: outline, flat fill, then `inside` draws shading and detail clipped to the shape, then a thin
    /// outline on top that cleans the edge.
    pub fn shape_with(&mut self, p: &Path, g: f32, w: f32, inside: impl FnOnce(&mut Ink, &Mask)) {
        self.back(p, w);
        self.fill(p, g);
        let m = self.mask(p);
        inside(self, &m);
        self.stroke(p, w * 0.55, INK);
    }

    /// A stroked line through the points, round caps.
    pub fn line(&mut self, pts: &[Pt], width: f32, g: f32) {
        if let Some(p) = polyline(pts) {
            self.stroke(&p, width, g);
        }
    }

    /// A stroked line through the points, clipped to `clip`.
    pub fn line_in(&mut self, pts: &[Pt], width: f32, g: f32, clip: &Mask) {
        if let Some(p) = polyline(pts) {
            self.stroke_in(&p, width, g, clip);
        }
    }

    /// A quadratic stroke a -> b bending through control c.
    pub fn curve(&mut self, a: Pt, c: Pt, b: Pt, width: f32, g: f32) {
        let mut pb = PathBuilder::new();
        pb.move_to(a.0, a.1);
        pb.quad_to(c.0, c.1, b.0, b.1);
        if let Some(p) = pb.finish() {
            self.stroke(&p, width, g);
        }
    }

    pub fn curve_in(&mut self, a: Pt, c: Pt, b: Pt, width: f32, g: f32, clip: &Mask) {
        let mut pb = PathBuilder::new();
        pb.move_to(a.0, a.1);
        pb.quad_to(c.0, c.1, b.0, b.1);
        if let Some(p) = pb.finish() {
            self.stroke_in(&p, width, g, clip);
        }
    }

    pub fn dot(&mut self, x: f32, y: f32, r: f32, g: f32) {
        if let Some(p) = PathBuilder::from_circle(x, y, r) {
            self.fill(&p, g);
        }
    }

    /// Straight-alpha grey RGBA (r = g = b = grey), what the atlas stores.
    pub fn to_image(&self) -> RgbaImage {
        let (w, h) = (self.pm.width(), self.pm.height());
        let mut img = RgbaImage::new(w, h);
        for (i, px) in self.pm.pixels().iter().enumerate() {
            let a = px.alpha();
            if a == 0 {
                continue;
            }
            let c = px.demultiply();
            let v = c.red();
            img.data[i * 4..i * 4 + 4].copy_from_slice(&[v, v, v, a]);
        }
        img
    }
}

/// An open polyline.
pub fn polyline(pts: &[Pt]) -> Option<Path> {
    let mut pb = PathBuilder::new();
    let (first, rest) = pts.split_first()?;
    pb.move_to(first.0, first.1);
    for p in rest {
        pb.line_to(p.0, p.1);
    }
    pb.finish()
}

/// A closed polygon.
pub fn poly(pts: &[Pt]) -> Path {
    let mut pb = PathBuilder::new();
    pb.move_to(pts[0].0, pts[0].1);
    for p in &pts[1..] {
        pb.line_to(p.0, p.1);
    }
    pb.close();
    pb.finish().expect("polygon")
}

/// A closed polygon with its corners rounded by up to `r` (never more than half of either side): the soft, slightly
/// rubbery silhouette of the period style.
pub fn soft(pts: &[Pt], r: f32) -> Path {
    let n = pts.len();
    let mut pb = PathBuilder::new();
    let cut = |a: Pt, b: Pt| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = (dx * dx + dy * dy).sqrt().max(1e-6);
        let k = (r.min(len * 0.5)) / len;
        (a.0 + dx * k, a.1 + dy * k)
    };
    for i in 0..n {
        let prev = pts[(i + n - 1) % n];
        let cur = pts[i];
        let next = pts[(i + 1) % n];
        let a = cut(cur, prev);
        let b = cut(cur, next);
        if i == 0 {
            pb.move_to(a.0, a.1);
        } else {
            pb.line_to(a.0, a.1);
        }
        pb.quad_to(cur.0, cur.1, b.0, b.1);
    }
    pb.close();
    pb.finish().expect("soft polygon")
}

/// A sausage from `a` to `b` with round ends of radius `r` (fingers, rounds of ammunition).
pub fn capsule(a: Pt, b: Pt, r: f32) -> Path {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = (dx * dx + dy * dy).sqrt().max(1e-4);
    let (ux, uy) = (dx / l, dy / l);
    let (px, py) = (-uy * r, ux * r);
    let mut pb = PathBuilder::new();
    pb.move_to(a.0 + px, a.1 + py);
    pb.line_to(b.0 + px, b.1 + py);
    // Round ends: two quarter curves each.
    pb.quad_to(b.0 + px + ux * r, b.1 + py + uy * r, b.0 + ux * r, b.1 + uy * r);
    pb.quad_to(b.0 - px + ux * r, b.1 - py + uy * r, b.0 - px, b.1 - py);
    pb.line_to(a.0 - px, a.1 - py);
    pb.quad_to(a.0 - px - ux * r, a.1 - py - uy * r, a.0 - ux * r, a.1 - uy * r);
    pb.quad_to(a.0 + px - ux * r, a.1 + py - uy * r, a.0 + px, a.1 + py);
    pb.close();
    pb.finish().expect("capsule")
}

pub fn oval(cx: f32, cy: f32, rx: f32, ry: f32) -> Path {
    PathBuilder::from_oval(tiny_skia::Rect::from_xywh(cx - rx, cy - ry, rx * 2.0, ry * 2.0).expect("oval")).expect("oval")
}

pub fn circle(cx: f32, cy: f32, r: f32) -> Path {
    PathBuilder::from_circle(cx, cy, r).expect("circle")
}

/// A rounded rectangle.
pub fn rrect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Path {
    soft(&[(x, y), (x + w, y), (x + w, y + h), (x, y + h)], r)
}

/// A closed shape through the points with smooth curves (midpoint quadratic spline).
pub fn blob(pts: &[Pt]) -> Path {
    let n = pts.len();
    let mid = |a: Pt, b: Pt| ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5);
    let mut pb = PathBuilder::new();
    let start = mid(pts[n - 1], pts[0]);
    pb.move_to(start.0, start.1);
    for i in 0..n {
        let m = mid(pts[i], pts[(i + 1) % n]);
        pb.quad_to(pts[i].0, pts[i].1, m.0, m.1);
    }
    pb.close();
    pb.finish().expect("blob")
}

/// A jagged cartoon burst: `n` spikes between radii `r0` and `r1`, rotated by `rot` radians.
pub fn burst(cx: f32, cy: f32, r0: f32, r1: f32, n: usize, rot: f32, squash: f32) -> Path {
    let mut pts = Vec::with_capacity(n * 2);
    for i in 0..n * 2 {
        let a = rot + i as f32 * std::f32::consts::PI / n as f32;
        // Uneven spikes read hand-drawn.
        let wob = 1.0 + 0.18 * ((i as f32 * 2.7).sin());
        let r = if i % 2 == 0 { r1 * wob } else { r0 };
        pts.push((cx + a.cos() * r, cy + a.sin() * r * squash));
    }
    poly(&pts)
}
