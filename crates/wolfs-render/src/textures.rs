//! Wall, floor and ceiling textures, drawn in code in black-and-white cartoon style: light flat greys with bold ink
//! linework. Each texture is a layer of one array texture. Texel channels: R albedo, G emission (the alarm switch's
//! lamp), B and A unused.

use crate::raster::{Canvas, hash2};
use wolfs_sim::level::WallTex;

/// Texture side in texels.
pub const TEX: usize = 128;

/// Array layers, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Layer {
    Concrete = 0,
    ConcreteSecret,
    Wood,
    Steel,
    Door,
    BrassDoor,
    IronDoor,
    Elevator,
    AlarmSwitch,
    AlarmSwitchOn,
    DoorFrame,
    Floor,
    Ceiling,
}

pub const LAYER_COUNT: u32 = 13;

pub fn layer_of(t: WallTex) -> Layer {
    match t {
        WallTex::Concrete => Layer::Concrete,
        WallTex::ConcreteSecret => Layer::ConcreteSecret,
        WallTex::Wood => Layer::Wood,
        WallTex::Steel => Layer::Steel,
        WallTex::Door => Layer::Door,
        WallTex::BrassDoor => Layer::BrassDoor,
        WallTex::IronDoor => Layer::IronDoor,
        WallTex::Elevator => Layer::Elevator,
        WallTex::AlarmSwitch => Layer::AlarmSwitch,
    }
}

const INK: f32 = 0.06;
const S: f32 = TEX as f32;

/// One texture: albedo canvas plus an emission mask.
struct Tex {
    c: Canvas,
    emit: Vec<f32>,
}

fn grain(c: &mut Canvas, seed: u32, amount: f32) {
    for y in 0..c.h {
        for x in 0..c.w {
            let n = hash2(x as i32, y as i32, seed) - 0.5;
            // Coarse blotches plus fine grain, like poster paint on rough paper.
            let b = hash2(x as i32 / 8, y as i32 / 8, seed ^ 0x51) - 0.5;
            c.shade(x, y, 1.0 + n * amount + b * amount * 0.6);
        }
    }
}

/// Short diagonal hatch strokes in a band, the cartoon way of drawing a shadow.
#[allow(clippy::too_many_arguments)]
fn hatch(c: &mut Canvas, x0: f32, y0: f32, x1: f32, y1: f32, step: f32, w: f32, lum: f32) {
    let h = y1 - y0;
    let mut t = x0 - h;
    while t < x1 {
        // Stroke (t + s, y1 - s) for s in [0, h], clipped to x0..x1.
        let s0 = (x0 - t).max(0.0);
        let s1 = (x1 - t).min(h);
        if s1 > s0 {
            c.line((t + s0, y1 - s0), (t + s1, y1 - s1), w, lum);
        }
        t += step;
    }
}

fn concrete(seed: u32) -> Canvas {
    let mut c = Canvas::filled(TEX, TEX, 0.66);
    grain(&mut c, seed, 0.10);
    // Big cast blocks, staggered, with ink seams and a little chipping.
    let rows = 4;
    let bh = S / rows as f32;
    for r in 0..rows {
        let y = r as f32 * bh;
        c.line((0.0, y), (S, y), 2.4, INK);
        let off = if r % 2 == 0 { 0.0 } else { S / 2.0 };
        for k in 0..2 {
            let x = (off + k as f32 * S / 2.0) % S;
            c.line((x, y), (x, y + bh), 2.4, INK);
        }
        // A shadow band under each seam.
        hatch(&mut c, 0.0, y + 2.0, S, y + 6.0, 5.0, 0.9, 0.38);
        // Pits.
        for k in 0..3 {
            let px = hash2(r, k, seed) * S;
            let py = y + 8.0 + hash2(k, r, seed ^ 7) * (bh - 14.0);
            c.ellipse(px, py, 1.4, 1.1, 0.25);
        }
    }
    c
}

fn concrete_secret() -> Canvas {
    let mut c = concrete(11);
    // The tell: a hairline gap down both edges and one thin crack. Wear only, no symbols.
    c.line((1.0, 2.0), (1.0, S - 2.0), 1.2, 0.18);
    c.line((S - 1.0, 2.0), (S - 1.0, S - 2.0), 1.2, 0.18);
    let pts = [(70.0, 36.0), (76.0, 48.0), (72.0, 58.0), (79.0, 70.0), (77.0, 80.0)];
    for w in pts.windows(2) {
        c.line(w[0], w[1], 1.0, 0.2);
    }
    c
}

fn wood() -> Canvas {
    let mut c = Canvas::filled(TEX, TEX, 0.6);
    grain(&mut c, 23, 0.08);
    let planks = 5;
    let pw = S / planks as f32;
    for p in 0..planks {
        let x = p as f32 * pw;
        c.line((x, 0.0), (x, S), 2.6, INK);
        // Wavy grain lines.
        for g in 0..3 {
            let gx = x + pw * (0.25 + 0.25 * g as f32);
            let mut prev = (gx, 0.0);
            for s in 1..=16 {
                let y = s as f32 * S / 16.0;
                let wob = ((y * 0.09 + p as f32 * 1.7 + g as f32).sin()) * 1.6;
                let cur = (gx + wob, y);
                c.line(prev, cur, 0.9, 0.32);
                prev = cur;
            }
        }
        // A knot now and then.
        if p % 2 == 1 {
            let ky = 30.0 + hash2(p, 3, 23) * 60.0;
            c.inked_ellipse(x + pw * 0.5, ky, 3.5, 6.0, 0.48, 1.2);
        }
        // Nails top and bottom.
        c.ellipse(x + pw * 0.5, 6.0, 1.5, 1.5, INK);
        c.ellipse(x + pw * 0.5, S - 6.0, 1.5, 1.5, INK);
    }
    // Shadow under the top rail.
    c.rect(0.0, 0.0, S, 3.0, 0.2);
    c
}

fn rivets_along(c: &mut Canvas, a: (f32, f32), b: (f32, f32), n: usize) {
    for i in 0..n {
        let t = (i as f32 + 0.5) / n as f32;
        let p = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        c.inked_ellipse(p.0, p.1, 2.3, 2.3, 0.85, 1.0);
    }
}

fn steel() -> Canvas {
    let mut c = Canvas::filled(TEX, TEX, 0.52);
    grain(&mut c, 37, 0.06);
    // Two plates, seams and rivets, a highlight stroke and a hatched lower edge.
    c.line((0.0, S / 2.0), (S, S / 2.0), 2.6, INK);
    c.line((0.0, 1.0), (S, 1.0), 2.6, INK);
    c.line((S / 2.0, 0.0), (S / 2.0, S), 2.6, INK);
    for half in [0.0, S / 2.0] {
        c.line((8.0, half + 10.0), (S / 2.0 - 16.0, half + 10.0), 1.6, 0.9);
        c.line((S / 2.0 + 8.0, half + 10.0), (S - 16.0, half + 10.0), 1.6, 0.9);
        rivets_along(&mut c, (4.0, half + 5.0), (S - 4.0, half + 5.0), 8);
        hatch(&mut c, 0.0, half + S / 2.0 - 9.0, S, half + S / 2.0 - 2.0, 4.5, 0.9, 0.3);
    }
    c
}

/// The common door: a framed steel door with two recessed panels and a handle.
fn door_base(body: f32, accent: Option<f32>) -> Canvas {
    let mut c = Canvas::filled(TEX, TEX, body);
    grain(&mut c, 41, 0.05);
    c.line((2.0, 0.0), (2.0, S), 3.0, INK);
    c.line((S - 2.0, 0.0), (S - 2.0, S), 3.0, INK);
    for (y0, y1) in [(12.0, 58.0), (70.0, 116.0)] {
        c.rect(20.0, y0, S - 20.0, y1, body - 0.12);
        let pts = [(20.0, y0), (S - 20.0, y0), (S - 20.0, y1), (20.0, y1)];
        for i in 0..4 {
            c.line(pts[i], pts[(i + 1) % 4], 2.2, INK);
        }
        hatch(&mut c, 22.0, y0 + 2.0, S - 22.0, y0 + 7.0, 4.0, 0.8, 0.25);
    }
    // Handle.
    c.inked_ellipse(S - 32.0, 64.0, 4.0, 4.0, 0.8, 1.4);
    if let Some(a) = accent {
        // Key plate: a broad band across the middle; brass is bright, iron dark.
        c.rect(10.0, 59.0, S - 10.0, 69.0, a);
        c.line((10.0, 59.0), (S - 10.0, 59.0), 1.6, INK);
        c.line((10.0, 69.0), (S - 10.0, 69.0), 1.6, INK);
        c.inked_ellipse(S / 2.0, 64.0, 3.2, 3.2, 0.05, 1.0);
        rivets_along(&mut c, (14.0, 64.0), (S / 2.0 - 10.0, 64.0), 3);
        rivets_along(&mut c, (S / 2.0 + 10.0, 64.0), (S - 14.0, 64.0), 3);
    }
    c
}

fn elevator() -> Canvas {
    let mut c = Canvas::filled(TEX, TEX, 0.58);
    grain(&mut c, 53, 0.05);
    // Two leaves meeting in the middle, a lintel with an arrow (plain shapes, no lettering).
    c.rect(0.0, 0.0, S, 18.0, 0.36);
    c.line((0.0, 18.0), (S, 18.0), 2.4, INK);
    c.inked_poly(&[(S / 2.0 - 8.0, 13.0), (S / 2.0 + 8.0, 13.0), (S / 2.0, 5.0)], 0.92, 1.2);
    c.line((S / 2.0, 18.0), (S / 2.0, S), 2.6, INK);
    for x in [12.0, S / 2.0 + 12.0] {
        for k in 0..5 {
            let y = 30.0 + k as f32 * 18.0;
            c.line((x, y), (x + S / 2.0 - 24.0, y), 1.2, 0.28);
        }
    }
    c.line((6.0, 18.0), (6.0, S), 2.0, INK);
    c.line((S - 6.0, 18.0), (S - 6.0, S), 2.0, INK);
    c
}

/// The alarm switch on concrete: a box, its lamp and a lever, up when calm and down once the alarm is on.
fn alarm_switch(on: bool) -> Tex {
    let mut c = concrete(61);
    let (bx0, by0, bx1, by1) = (34.0, 30.0, 94.0, 104.0);
    c.rect(bx0 + 3.0, by0 + 3.0, bx1 + 3.0, by1 + 3.0, 0.15);
    c.inked_poly(&[(bx0, by0), (bx1, by0), (bx1, by1), (bx0, by1)], 0.74, 2.4);
    hatch(&mut c, bx0 + 3.0, by1 - 10.0, bx1 - 3.0, by1 - 3.0, 4.0, 0.9, 0.35);
    // Lamp at the top of the box.
    let (lx, ly) = (S / 2.0, by0 + 14.0);
    c.inked_ellipse(lx, ly, 8.0, 8.0, if on { 1.0 } else { 0.3 }, 1.6);
    // Lever slot and lever.
    c.rect(S / 2.0 - 3.0, 54.0, S / 2.0 + 3.0, 96.0, 0.1);
    let tip = if on { (S / 2.0 + 20.0, 94.0) } else { (S / 2.0 + 20.0, 56.0) };
    c.line((S / 2.0, 75.0), tip, 6.0, INK);
    c.line((S / 2.0, 75.0), tip, 3.0, 0.7);
    c.inked_ellipse(tip.0, tip.1, 5.0, 5.0, 0.85, 1.4);
    let mut emit = vec![0.0; TEX * TEX];
    if on {
        for y in 0..TEX {
            for x in 0..TEX {
                let d = ((x as f32 + 0.5 - lx).powi(2) + (y as f32 + 0.5 - ly).powi(2)).sqrt();
                if d < 7.0 {
                    emit[y * TEX + x] = 1.0;
                }
            }
        }
    }
    Tex { c, emit }
}

fn door_frame() -> Canvas {
    let mut c = Canvas::filled(TEX, TEX, 0.45);
    grain(&mut c, 71, 0.05);
    // A deep steel jamb: vertical channel with its shadow side hatched.
    c.line((S * 0.3, 0.0), (S * 0.3, S), 2.4, INK);
    c.line((S * 0.7, 0.0), (S * 0.7, S), 2.4, INK);
    hatch(&mut c, S * 0.7 + 2.0, 0.0, S, S, 6.0, 1.0, 0.25);
    rivets_along(&mut c, (S * 0.15, 6.0), (S * 0.15, S - 6.0), 6);
    c
}

fn floor() -> Canvas {
    let mut c = Canvas::filled(TEX, TEX, 0.5);
    grain(&mut c, 83, 0.12);
    // Poured slabs, two per tile each way, ink seams and scuffs.
    for k in 0..2 {
        let v = k as f32 * S / 2.0;
        c.line((v, 0.0), (v, S), 2.0, INK);
        c.line((0.0, v), (S, v), 2.0, INK);
    }
    for k in 0..6 {
        let x = hash2(k, 1, 83) * S;
        let y = hash2(k, 2, 83) * S;
        c.line((x, y), (x + 9.0, y + 2.0), 0.8, 0.3);
    }
    c
}

fn ceiling() -> Canvas {
    let mut c = Canvas::filled(TEX, TEX, 0.4);
    grain(&mut c, 97, 0.08);
    // A beam across each tile with hatched shadow sides.
    c.rect(0.0, S * 0.42, S, S * 0.58, 0.55);
    c.line((0.0, S * 0.42), (S, S * 0.42), 2.2, INK);
    c.line((0.0, S * 0.58), (S, S * 0.58), 2.2, INK);
    hatch(&mut c, 0.0, S * 0.58, S, S * 0.66, 4.0, 0.9, 0.2);
    c
}

/// All layers as RGBA8 bytes, mip level 0 only, in layer order.
pub fn build_layers() -> Vec<Vec<u8>> {
    let plain = |c: Canvas| Tex { emit: vec![0.0; c.w * c.h], c };
    let texs = vec![
        plain(concrete(5)),
        plain(concrete_secret()),
        plain(wood()),
        plain(steel()),
        plain(door_base(0.62, None)),
        plain(door_base(0.62, Some(0.95))),
        plain(door_base(0.62, Some(0.2))),
        plain(elevator()),
        alarm_switch(false),
        alarm_switch(true),
        plain(door_frame()),
        plain(floor()),
        plain(ceiling()),
    ];
    debug_assert_eq!(texs.len() as u32, LAYER_COUNT);
    texs.into_iter()
        .map(|t| {
            let mut out = Vec::with_capacity(TEX * TEX * 4);
            for i in 0..TEX * TEX {
                let l = (t.c.lum[i].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                let e = (t.emit[i] * 255.0) as u8;
                out.extend_from_slice(&[l, e, 0, 255]);
            }
            out
        })
        .collect()
}

/// Box-filtered mip chain of one RGBA8 square image, level 0 first.
pub fn mip_chain(level0: &[u8], size: usize) -> Vec<Vec<u8>> {
    let mut levels = vec![level0.to_vec()];
    let mut s = size;
    while s > 1 {
        let prev = levels.last().unwrap();
        let n = s / 2;
        let mut next = vec![0u8; n * n * 4];
        for y in 0..n {
            for x in 0..n {
                for ch in 0..4 {
                    let mut sum = 0u32;
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        sum += u32::from(prev[((2 * y + dy) * s + 2 * x + dx) * 4 + ch]);
                    }
                    next[(y * n + x) * 4 + ch] = ((sum + 2) / 4) as u8;
                }
            }
        }
        levels.push(next);
        s = n;
    }
    levels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_layer_is_full_size() {
        let layers = build_layers();
        assert_eq!(layers.len() as u32, LAYER_COUNT);
        for l in &layers {
            assert_eq!(l.len(), TEX * TEX * 4);
        }
    }

    #[test]
    fn only_the_live_alarm_switch_emits() {
        let layers = build_layers();
        for (i, l) in layers.iter().enumerate() {
            let emits = l.chunks(4).any(|p| p[1] > 0);
            assert_eq!(emits, i == Layer::AlarmSwitchOn as usize, "layer {i}");
        }
    }

    #[test]
    fn mip_chain_reaches_one_texel() {
        let m = mip_chain(&vec![200u8; 16 * 16 * 4], 16);
        assert_eq!(m.len(), 5);
        assert_eq!(m[4], vec![200, 200, 200, 200]);
    }
}
