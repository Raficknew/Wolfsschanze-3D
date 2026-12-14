//! Vector ink over tiny-skia. Everything is drawn in the 320x184 logical space the menus are laid out in (one unit =
//! one pixel of the original screen) and rasterised at `OVERLAY_SCALE` texels per unit, anti-aliased.

use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Mask, Paint, Path, PathBuilder, Pixmap, Rect, Shader, Stroke, Transform,
};

/// A colour: RGB 0..255 and an opacity 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink {
    pub rgb: [u8; 3],
    pub a: f32,
}

impl Ink {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { rgb: [r, g, b], a: 1.0 }
    }

    /// The same colour at `a` times its opacity.
    pub fn alpha(self, a: f32) -> Self {
        Self { a: self.a * a.clamp(0.0, 1.0), ..self }
    }

    fn color(self) -> Color {
        Color::from_rgba8(self.rgb[0], self.rgb[1], self.rgb[2], (self.a.clamp(0.0, 1.0) * 255.0).round() as u8)
    }
}

pub type Pt = (f32, f32);

/// A pixmap and the logical-to-texel transform, plus an optional extra transform for the shapes drawn now.
pub struct Pen {
    pub pix: Pixmap,
    pub scale: f32,
    /// Applied before the logical-to-texel scale (e.g. a letter's wobble).
    pub xf: Transform,
    /// Clip for everything drawn while set.
    pub clip: Option<Mask>,
}

impl Pen {
    pub fn new(pix: Pixmap, scale: f32) -> Self {
        Self { pix, scale, xf: Transform::identity(), clip: None }
    }

    fn transform(&self) -> Transform {
        self.xf.post_scale(self.scale, self.scale)
    }

    fn paint(ink: Ink) -> Paint<'static> {
        Paint { shader: Shader::SolidColor(ink.color()), anti_alias: true, ..Paint::default() }
    }

    pub fn fill(&mut self, p: &Path, ink: Ink) {
        let t = self.transform();
        self.pix.fill_path(p, &Self::paint(ink), FillRule::Winding, t, self.clip.as_ref());
    }

    /// Strokes `p` `w` units wide with round caps and joins.
    pub fn stroke(&mut self, p: &Path, w: f32, ink: Ink) {
        let t = self.transform();
        let s = Stroke { width: w, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
        self.pix.stroke_path(p, &Self::paint(ink), &s, t, self.clip.as_ref());
    }

    /// A filled shape with an ink rim `rim` wide around it (the rim drawn first, so it sits outside the fill).
    pub fn shape(&mut self, p: &Path, fill: Ink, rim: f32, rim_ink: Ink) {
        if rim > 0.0 {
            self.stroke(p, rim * 2.0, rim_ink);
        }
        self.fill(p, fill);
    }

    pub fn line(&mut self, pts: &[Pt], w: f32, ink: Ink) {
        if let Some(p) = polyline(pts) {
            self.stroke(&p, w, ink);
        }
    }

    pub fn dot(&mut self, c: Pt, r: f32, ink: Ink) {
        if let Some(p) = circle(c, r) {
            self.fill(&p, ink);
        }
    }

    /// A mask of `p` (in logical units, under the current transform) to clip later drawing to.
    pub fn mask(&self, p: &Path) -> Mask {
        let mut m = Mask::new(self.pix.width(), self.pix.height()).expect("mask");
        m.fill_path(p, FillRule::Winding, true, self.transform());
        m
    }

    /// Runs `f` on a fresh transparent layer and composites the layer at `alpha`, so overlapping strokes drawn by `f`
    /// fade together instead of building up.
    pub fn layer(&mut self, alpha: f32, f: impl FnOnce(&mut Pen)) {
        if alpha >= 1.0 {
            f(self);
            return;
        }
        let layer = Pixmap::new(self.pix.width(), self.pix.height()).expect("layer");
        let mut sub = Pen { pix: layer, scale: self.scale, xf: self.xf, clip: None };
        f(&mut sub);
        let paint = tiny_skia::PixmapPaint { opacity: alpha.clamp(0.0, 1.0), ..tiny_skia::PixmapPaint::default() };
        self.pix.draw_pixmap(0, 0, sub.pix.as_ref(), &paint, Transform::identity(), self.clip.as_ref());
    }

    /// Multiplies the colour (not the opacity) of every texel in logical rows `y0..y1` by `k`.
    pub fn darken_rows(&mut self, y0: f32, y1: f32, k: f32) {
        let w = self.pix.width() as usize;
        let r0 = (y0 * self.scale).round().max(0.0) as usize;
        let r1 = ((y1 * self.scale).round() as usize).min(self.pix.height() as usize);
        let data = self.pix.data_mut();
        for i in r0 * w..r1 * w {
            for c in 0..3 {
                let v = &mut data[i * 4 + c];
                *v = (f32::from(*v) * k).round() as u8;
            }
        }
    }

    /// Fills `p` with a radial gradient from `inner` at the centre to `outer` at radius `r` (logical units).
    pub fn fill_radial(&mut self, p: &Path, c: Pt, r: f32, inner: Ink, outer: Ink) {
        let stops = vec![
            tiny_skia::GradientStop::new(0.0, inner.color()),
            tiny_skia::GradientStop::new(1.0, outer.color()),
        ];
        let Some(shader) = tiny_skia::RadialGradient::new(
            tiny_skia::Point::from_xy(c.0, c.1),
            0.0,
            tiny_skia::Point::from_xy(c.0, c.1),
            r,
            stops,
            tiny_skia::SpreadMode::Pad,
            Transform::identity(),
        ) else {
            return;
        };
        let paint = Paint { shader, anti_alias: true, ..Paint::default() };
        let t = self.transform();
        self.pix.fill_path(p, &paint, FillRule::Winding, t, self.clip.as_ref());
    }

    /// Fills the logical rectangle with a flat colour.
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, ink: Ink) {
        if let Some(r) = Rect::from_xywh(x, y, w, h) {
            let p = PathBuilder::from_rect(r);
            self.fill(&p, ink);
        }
    }
}

pub fn polyline(pts: &[Pt]) -> Option<Path> {
    let (first, rest) = pts.split_first()?;
    let mut b = PathBuilder::new();
    b.move_to(first.0, first.1);
    for p in rest {
        b.line_to(p.0, p.1);
    }
    if rest.is_empty() {
        b.line_to(first.0 + 1e-3, first.1);
    }
    b.finish()
}

pub fn polygon(pts: &[Pt]) -> Option<Path> {
    let (first, rest) = pts.split_first()?;
    let mut b = PathBuilder::new();
    b.move_to(first.0, first.1);
    for p in rest {
        b.line_to(p.0, p.1);
    }
    b.close();
    b.finish()
}

/// A smooth closed shape through `pts` (Catmull-Rom turned into cubic Béziers).
pub fn blob(pts: &[Pt]) -> Option<Path> {
    let n = pts.len();
    if n < 3 {
        return polygon(pts);
    }
    let mut b = PathBuilder::new();
    b.move_to(pts[0].0, pts[0].1);
    for i in 0..n {
        let p0 = pts[(i + n - 1) % n];
        let p1 = pts[i];
        let p2 = pts[(i + 1) % n];
        let p3 = pts[(i + 2) % n];
        let c1 = (p1.0 + (p2.0 - p0.0) / 6.0, p1.1 + (p2.1 - p0.1) / 6.0);
        let c2 = (p2.0 - (p3.0 - p1.0) / 6.0, p2.1 - (p3.1 - p1.1) / 6.0);
        b.cubic_to(c1.0, c1.1, c2.0, c2.1, p2.0, p2.1);
    }
    b.close();
    b.finish()
}

/// A smooth open curve through `pts`.
pub fn curve(pts: &[Pt]) -> Option<Path> {
    let n = pts.len();
    if n < 3 {
        return polyline(pts);
    }
    let mut b = PathBuilder::new();
    b.move_to(pts[0].0, pts[0].1);
    for i in 0..n - 1 {
        let p0 = pts[i.saturating_sub(1)];
        let p1 = pts[i];
        let p2 = pts[i + 1];
        let p3 = pts[(i + 2).min(n - 1)];
        let c1 = (p1.0 + (p2.0 - p0.0) / 6.0, p1.1 + (p2.1 - p0.1) / 6.0);
        let c2 = (p2.0 - (p3.0 - p1.0) / 6.0, p2.1 - (p3.1 - p1.1) / 6.0);
        b.cubic_to(c1.0, c1.1, c2.0, c2.1, p2.0, p2.1);
    }
    b.finish()
}

pub fn oval(c: Pt, rx: f32, ry: f32) -> Option<Path> {
    PathBuilder::from_oval(Rect::from_xywh(c.0 - rx, c.1 - ry, rx * 2.0, ry * 2.0)?)
}

pub fn circle(c: Pt, r: f32) -> Option<Path> {
    PathBuilder::from_circle(c.0, c.1, r)
}

/// A rectangle with rounded corners of radius `r`.
pub fn rrect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let k = 0.552_284_8 * r;
    let mut b = PathBuilder::new();
    b.move_to(x + r, y);
    b.line_to(x + w - r, y);
    b.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    b.line_to(x + w, y + h - r);
    b.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    b.line_to(x + r, y + h);
    b.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    b.line_to(x, y + r);
    b.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    b.close();
    b.finish()
}

/// A star or burst: `n` points between radii `r_in` and `r_out`.
pub fn burst(c: Pt, r_in: f32, r_out: f32, n: usize, rot: f32) -> Option<Path> {
    let pts: Vec<Pt> = (0..n * 2)
        .map(|i| {
            let a = rot + i as f32 * std::f32::consts::PI / n as f32;
            let r = if i % 2 == 0 { r_out } else { r_in };
            (c.0 + r * a.cos(), c.1 + r * a.sin())
        })
        .collect();
    polygon(&pts)
}

/// Converts the premultiplied pixmap into straight-alpha RGBA bytes.
pub fn unpremultiply_into(pix: &Pixmap, out: &mut [u8]) {
    for (src, dst) in pix.data().chunks_exact(4).zip(out.chunks_exact_mut(4)) {
        let a = src[3];
        if a == 0 {
            dst.copy_from_slice(&[0, 0, 0, 0]);
        } else if a == 255 {
            dst.copy_from_slice(src);
        } else {
            let k = 255.0 / f32::from(a);
            for c in 0..3 {
                dst[c] = (f32::from(src[c]) * k).round().min(255.0) as u8;
            }
            dst[3] = a;
        }
    }
}
