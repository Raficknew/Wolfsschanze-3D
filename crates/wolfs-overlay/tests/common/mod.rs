//! Shared helpers for the overlay tests.
#![allow(dead_code)]

use std::rc::Rc;

use wolfs_game::image::RgbaImage;
use wolfs_overlay::canvas::Rgb;
use wolfs_overlay::{OVERLAY_H, OVERLAY_W};
use wolfs_sim::level::{data, parse_level};
use wolfs_sim::sim::{Player, World, create_world, default_loadout};

pub const W: i32 = OVERLAY_W as i32;
pub const H: i32 = OVERLAY_H as i32;
pub const VIEW_H: i32 = 160;

pub fn world() -> World {
    create_world(Rc::new(parse_level(data::test_level()).unwrap()), 1, &default_loadout())
}

/// The player of a fresh TEST_LEVEL world (default loadout), changed by `f`.
pub fn player(f: impl FnOnce(&mut Player)) -> Player {
    let mut p = world().player;
    f(&mut p);
    p
}

/// An opaque image filled with `c`.
pub fn filled(c: Rgb) -> RgbaImage {
    let mut img = RgbaImage::new(OVERLAY_W, OVERLAY_H);
    for y in 0..H {
        for x in 0..W {
            img.put(x, y, [c[0], c[1], c[2], 255]);
        }
    }
    img
}

pub fn rgb(img: &RgbaImage, x: i32, y: i32) -> Rgb {
    let p = img.get(x as u32, y as u32);
    [p[0], p[1], p[2]]
}

pub fn rgba(img: &RgbaImage, x: i32, y: i32) -> [u8; 4] {
    img.get(x as u32, y as u32)
}

/// Pixels of colour `c` (opaque) inside the box.
pub fn count_in(img: &RgbaImage, c: Rgb, x0: i32, y0: i32, w: i32, h: i32) -> usize {
    let mut n = 0;
    for y in y0..y0 + h {
        for x in x0..x0 + w {
            if rgba(img, x, y) == [c[0], c[1], c[2], 255] {
                n += 1;
            }
        }
    }
    n
}

pub fn count(img: &RgbaImage, c: Rgb) -> usize {
    count_in(img, c, 0, 0, W, H)
}

/// The pixels of a box, row-major.
pub fn region(img: &RgbaImage, x0: i32, y0: i32, w: i32, h: i32) -> Vec<[u8; 4]> {
    let mut v = Vec::new();
    for y in y0..y0 + h {
        for x in x0..x0 + w {
            v.push(rgba(img, x, y));
        }
    }
    v
}

/// True if `s` at `scale` appears somewhere with every glyph pixel exactly `ink`.
pub fn shows(img: &RgbaImage, s: &str, ink: Rgb, scale: i32) -> bool {
    let mut probe = RgbaImage::new(OVERLAY_W, OVERLAY_H);
    wolfs_overlay::font::draw_text(&mut probe, 0, 0, s, [1, 2, 3], scale, 1.0);
    let mut offs = Vec::new();
    for y in 0..H {
        for x in 0..W {
            if probe.get(x as u32, y as u32)[3] != 0 {
                offs.push((x, y));
            }
        }
    }
    let (fx, fy) = offs[0];
    let ink4 = [ink[0], ink[1], ink[2], 255];
    for y in 0..H {
        for x in 0..W {
            if rgba(img, x, y) != ink4 {
                continue;
            }
            let (ox, oy) = (x - fx, y - fy);
            if offs.iter().all(|&(dx, dy)| {
                let (px, py) = (ox + dx, oy + dy);
                px >= 0 && py >= 0 && px < W && py < H && rgba(img, px, py) == ink4
            }) {
                return true;
            }
        }
    }
    false
}
