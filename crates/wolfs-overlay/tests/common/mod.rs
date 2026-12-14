//! Shared helpers for the overlay tests: draw a frame through the public API and look at regions of it in logical
//! units (one unit = one pixel of the 320x184 layout, OVERLAY_SCALE texels across).
#![allow(dead_code)]

use std::rc::Rc;

use wolfs_game::image::RgbaImage;
use wolfs_overlay::{OVERLAY_H, OVERLAY_SCALE, OVERLAY_W, OverlayInput, draw_overlay};
use wolfs_sim::level::{data, parse_level};
use wolfs_sim::sim::{Player, World, create_world, default_loadout};

pub const S: i32 = OVERLAY_SCALE as i32;
pub const VIEW_H: f32 = 160.0;
pub const H: f32 = 184.0;
pub const W: f32 = 320.0;

pub fn world() -> World {
    create_world(Rc::new(parse_level(data::test_level()).unwrap()), 1, &default_loadout())
}

/// A fresh TEST_LEVEL world whose player is changed by `f`.
pub fn world_with(f: impl FnOnce(&mut Player)) -> World {
    let mut w = world();
    f(&mut w.player);
    w
}

/// Nothing to draw.
pub fn blank<'a>() -> OverlayInput<'a> {
    OverlayInput {
        world: None,
        time: 0.0,
        hud: false,
        crosshair: false,
        hit: None,
        message: None,
        wince: false,
        screen: None,
        frame_time_ms: None,
        tactics_log: None,
    }
}

/// The HUD only, for `w`, at time 0 (looking ahead).
pub fn hud_of(w: &World) -> OverlayInput<'_> {
    OverlayInput { world: Some(w), hud: true, ..blank() }
}

pub fn draw(i: &OverlayInput) -> RgbaImage {
    let mut img = RgbaImage::new(OVERLAY_W, OVERLAY_H);
    draw_overlay(&mut img, i);
    img
}

/// A logical rectangle, x0..x1 by y0..y1.
#[derive(Clone, Copy, Debug)]
pub struct R(pub f32, pub f32, pub f32, pub f32);

impl R {
    pub fn texels(self) -> impl Iterator<Item = (u32, u32)> {
        let k = S as f32;
        let x0 = (self.0 * k).floor().max(0.0) as u32;
        let y0 = (self.1 * k).floor().max(0.0) as u32;
        let x1 = ((self.2 * k).ceil() as u32).min(OVERLAY_W);
        let y1 = ((self.3 * k).ceil() as u32).min(OVERLAY_H);
        (y0..y1).flat_map(move |y| (x0..x1).map(move |x| (x, y)))
    }

    pub fn grow(self, m: f32) -> R {
        R(self.0 - m, self.1 - m, self.2 + m, self.3 + m)
    }
}

pub const ALL: R = R(0.0, 0.0, W, H);
pub const VIEW: R = R(0.0, 0.0, W, VIEW_H);
pub const BAR: R = R(0.0, VIEW_H, W, H);

pub fn lum(p: [u8; 4]) -> f32 {
    0.299 * f32::from(p[0]) + 0.587 * f32::from(p[1]) + 0.114 * f32::from(p[2])
}

/// Texels in `r` with any opacity.
pub fn drawn(img: &RgbaImage, r: R) -> usize {
    r.texels().filter(|&(x, y)| img.get(x, y)[3] > 0).count()
}

/// Texels in `r` matching `f`.
pub fn count(img: &RgbaImage, r: R, f: impl Fn([u8; 4]) -> bool) -> usize {
    r.texels().filter(|&(x, y)| f(img.get(x, y))).count()
}

/// Mean luminance of the drawn texels in `r` (0 if none).
pub fn mean_lum(img: &RgbaImage, r: R) -> f32 {
    let v: Vec<f32> = r.texels().map(|(x, y)| img.get(x, y)).filter(|p| p[3] > 0).map(lum).collect();
    if v.is_empty() { 0.0 } else { v.iter().sum::<f32>() / v.len() as f32 }
}

/// Texels that differ between `a` and `b`, in `r`.
pub fn changed(a: &RgbaImage, b: &RgbaImage, r: R) -> usize {
    r.texels().filter(|&(x, y)| a.get(x, y) != b.get(x, y)).count()
}

/// The logical bounding box of the texels that differ between `a` and `b`, if any.
pub fn diff_box(a: &RgbaImage, b: &RgbaImage) -> Option<R> {
    let mut bx: Option<(u32, u32, u32, u32)> = None;
    for (x, y) in ALL.texels() {
        if a.get(x, y) != b.get(x, y) {
            bx = Some(bx.map_or((x, y, x, y), |(x0, y0, x1, y1)| (x0.min(x), y0.min(y), x1.max(x), y1.max(y))));
        }
    }
    let k = S as f32;
    bx.map(|(x0, y0, x1, y1)| R(x0 as f32 / k, y0 as f32 / k, (x1 + 1) as f32 / k, (y1 + 1) as f32 / k))
}

/// The logical bounding box of the drawn texels, if any.
pub fn drawn_box(img: &RgbaImage) -> Option<R> {
    diff_box(img, &RgbaImage::new(img.width, img.height))
}

pub fn inside(inner: R, outer: R) -> bool {
    inner.0 >= outer.0 && inner.1 >= outer.1 && inner.2 <= outer.2 && inner.3 <= outer.3
}
