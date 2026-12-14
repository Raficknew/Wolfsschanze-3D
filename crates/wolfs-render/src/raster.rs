//! A small antialiased CPU rasteriser for the art drawn in code: wall textures and the placeholder sprites. It paints
//! grey values with coverage into a luminance + alpha canvas; shapes are tested at 4x4 subsamples per pixel.

/// Luminance and alpha per pixel, both 0..1, row-major, top row first.
#[derive(Clone, Debug)]
pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub lum: Vec<f32>,
    pub alpha: Vec<f32>,
}

const SUB: usize = 4;

impl Canvas {
    pub fn new(w: usize, h: usize) -> Self {
        Self { w, h, lum: vec![0.0; w * h], alpha: vec![0.0; w * h] }
    }

    /// A canvas fully covered with grey `lum`.
    pub fn filled(w: usize, h: usize, lum: f32) -> Self {
        Self { w, h, lum: vec![lum; w * h], alpha: vec![1.0; w * h] }
    }

    /// Paints `lum` over pixel (x, y) with coverage `a` (source-over).
    #[inline]
    pub fn blend(&mut self, x: usize, y: usize, lum: f32, a: f32) {
        if a <= 0.0 {
            return;
        }
        let i = y * self.w + x;
        let da = self.alpha[i];
        let oa = a + da * (1.0 - a);
        if oa > 0.0 {
            self.lum[i] = (lum * a + self.lum[i] * da * (1.0 - a)) / oa;
        }
        self.alpha[i] = oa;
    }

    /// Multiplies the luminance of pixel (x, y), keeping alpha (for grain and stains on textures).
    #[inline]
    pub fn shade(&mut self, x: usize, y: usize, k: f32) {
        let i = y * self.w + x;
        self.lum[i] = (self.lum[i] * k).clamp(0.0, 1.0);
    }

    /// Paints every pixel whose subsamples pass `inside`, over the bounding box (x0, y0)-(x1, y1) in pixels.
    pub fn fill_fn(&mut self, bbox: (f32, f32, f32, f32), lum: f32, inside: impl Fn(f32, f32) -> bool) {
        let x0 = bbox.0.floor().max(0.0) as usize;
        let y0 = bbox.1.floor().max(0.0) as usize;
        let x1 = (bbox.2.ceil().max(0.0) as usize).min(self.w);
        let y1 = (bbox.3.ceil().max(0.0) as usize).min(self.h);
        let n = (SUB * SUB) as f32;
        for y in y0..y1 {
            for x in x0..x1 {
                let mut c = 0;
                for sy in 0..SUB {
                    for sx in 0..SUB {
                        let px = x as f32 + (sx as f32 + 0.5) / SUB as f32;
                        let py = y as f32 + (sy as f32 + 0.5) / SUB as f32;
                        if inside(px, py) {
                            c += 1;
                        }
                    }
                }
                if c > 0 {
                    self.blend(x, y, lum, c as f32 / n);
                }
            }
        }
    }

    pub fn rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, lum: f32) {
        self.fill_fn((x0, y0, x1, y1), lum, |x, y| x >= x0 && x < x1 && y >= y0 && y < y1);
    }

    pub fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, lum: f32) {
        self.fill_fn((cx - rx, cy - ry, cx + rx, cy + ry), lum, |x, y| {
            let dx = (x - cx) / rx;
            let dy = (y - cy) / ry;
            dx * dx + dy * dy <= 1.0
        });
    }

    /// A segment with round caps, `w` wide.
    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), w: f32, lum: f32) {
        let r = w / 2.0;
        let bbox = (a.0.min(b.0) - r, a.1.min(b.1) - r, a.0.max(b.0) + r, a.1.max(b.1) + r);
        self.fill_fn(bbox, lum, |x, y| seg_dist(x, y, a, b) <= r);
    }

    /// A filled polygon (even-odd rule).
    pub fn poly(&mut self, pts: &[(f32, f32)], lum: f32) {
        if pts.len() < 3 {
            return;
        }
        let bbox = bbox_of(pts, 0.0);
        self.fill_fn(bbox, lum, |x, y| point_in_poly(x, y, pts));
    }

    /// A polygon drawn the cartoon way: an ink rim `ink_w` wide (drawn first, outside and inside the edge), then the
    /// fill shrunk by nothing, so the rim shows half its width around the shape.
    pub fn inked_poly(&mut self, pts: &[(f32, f32)], lum: f32, ink_w: f32) {
        if pts.len() < 3 {
            return;
        }
        let r = ink_w;
        let bbox = bbox_of(pts, r);
        self.fill_fn(bbox, 0.02, |x, y| point_in_poly(x, y, pts) || poly_edge_dist(x, y, pts) <= r);
        self.fill_fn(bbox_of(pts, 0.0), lum, |x, y| point_in_poly(x, y, pts) && poly_edge_dist(x, y, pts) > r * 0.5);
    }

    /// An ellipse with an ink rim, like `inked_poly`.
    pub fn inked_ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, lum: f32, ink_w: f32) {
        self.ellipse(cx, cy, rx + ink_w * 0.5, ry + ink_w * 0.5, 0.02);
        self.ellipse(cx, cy, (rx - ink_w * 0.5).max(0.5), (ry - ink_w * 0.5).max(0.5), lum);
    }

    /// RGBA8 bytes: grey from the luminance (gamma 1, the shader treats it as albedo), alpha as is.
    pub fn to_rgba(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.w * self.h * 4);
        for i in 0..self.w * self.h {
            let l = (self.lum[i].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            let a = (self.alpha[i].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            out.extend_from_slice(&[l, l, l, a]);
        }
        out
    }
}

fn bbox_of(pts: &[(f32, f32)], pad: f32) -> (f32, f32, f32, f32) {
    let mut b = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for &(x, y) in pts {
        b.0 = b.0.min(x);
        b.1 = b.1.min(y);
        b.2 = b.2.max(x);
        b.3 = b.3.max(y);
    }
    (b.0 - pad, b.1 - pad, b.2 + pad, b.3 + pad)
}

pub fn seg_dist(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (vx, vy) = (b.0 - a.0, b.1 - a.1);
    let (wx, wy) = (x - a.0, y - a.1);
    let l2 = vx * vx + vy * vy;
    let t = if l2 > 0.0 { ((wx * vx + wy * vy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    let (dx, dy) = (wx - t * vx, wy - t * vy);
    (dx * dx + dy * dy).sqrt()
}

fn poly_edge_dist(x: f32, y: f32, pts: &[(f32, f32)]) -> f32 {
    let mut d = f32::MAX;
    for i in 0..pts.len() {
        d = d.min(seg_dist(x, y, pts[i], pts[(i + 1) % pts.len()]));
    }
    d
}

pub fn point_in_poly(x: f32, y: f32, pts: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let (xi, yi) = pts[i];
        let (xj, yj) = pts[j];
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Deterministic hash noise in [0, 1) for texture grain.
pub fn hash2(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ seed.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0x00ff_ffff) as f32 / 16_777_216.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_covers_exactly_its_pixels() {
        let mut c = Canvas::new(4, 4);
        c.rect(1.0, 1.0, 3.0, 3.0, 0.5);
        assert_eq!(c.alpha[5], 1.0);
        assert_eq!(c.alpha[0], 0.0);
        assert!((c.lum[10] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn half_covered_pixel_gets_half_alpha() {
        let mut c = Canvas::new(2, 1);
        c.rect(0.0, 0.0, 1.5, 1.0, 1.0);
        assert!((c.alpha[1] - 0.5).abs() < 1e-6);
    }
}
