//! The crosshair and its hit confirm (port of the drawing in `src/render/crosshair.ts`), at the view centre.

use std::collections::HashSet;

use wolfs_game::feedback::{HitMark, crosshair_gap};
use wolfs_game::image::RgbaImage;
use wolfs_game::ui::font::{SCREEN_W, VIEW_H};
use wolfs_sim::sim::WeaponId;
use wolfs_sim::sim::weapons::weapon_spec;

use crate::canvas::{Rgb, blend};

/// Length of each crosshair arm in pixels.
pub const CROSSHAIR_ARM: i32 = 3;
const TICK_START: i32 = 2;
const TICK_LEN: i32 = 2;
const TICK_LEN_KILL: i32 = 3;

const INK: Rgb = [214, 204, 184];
const INK_ALPHA: f64 = 0.85;
const HOT: Rgb = [240, 230, 208];
const HOT_ALPHA: f64 = 0.9;
const KILL: Rgb = [250, 242, 224];
const KILL_ALPHA: f64 = 1.0;
const SHADOW: Rgb = [14, 12, 10];
const SHADOW_ALPHA: f64 = 0.7;

/// Pixel offsets from the centre.
type Offsets = Vec<(i32, i32)>;

struct Shape {
    ink: Offsets,
    shadow: Offsets,
}

/// The offsets 8-adjacent to `ink` that are not ink themselves, in the TS order.
fn outline_of(ink: &Offsets) -> Offsets {
    let mut taken: HashSet<(i32, i32)> = ink.iter().copied().collect();
    let mut out = Vec::new();
    for &(x, y) in ink {
        for oy in -1..=1 {
            for ox in -1..=1 {
                let p = (x + ox, y + oy);
                if taken.insert(p) {
                    out.push(p);
                }
            }
        }
    }
    out
}

fn shape(ink: Offsets) -> Shape {
    let shadow = outline_of(&ink);
    Shape { ink, shadow }
}

/// A plus with a gap for firearms; a single dot for a weapon without spread.
fn arms(weapon: WeaponId) -> Shape {
    if weapon_spec(weapon).spread <= 0.0 {
        return shape(vec![(0, 0)]);
    }
    let gap = crosshair_gap(weapon);
    let mut ink = Vec::new();
    for i in gap..gap + CROSSHAIR_ARM {
        ink.extend([(i, 0), (-i, 0), (0, i), (0, -i)]);
    }
    shape(ink)
}

/// Four diagonal ticks `len` long; `thick` adds a second pixel on the outer side of each.
fn ticks(len: i32, thick: bool) -> Shape {
    let mut ink = Vec::new();
    for i in TICK_START..TICK_START + len {
        for sx in [1, -1] {
            for sy in [1, -1] {
                ink.push((sx * i, sy * i));
                if thick {
                    ink.push((sx * (i + 1), sy * i));
                }
            }
        }
    }
    shape(ink)
}

fn blend_at(img: &mut RgbaImage, offsets: &Offsets, c: Rgb, alpha: f64) {
    let (cx, cy) = (SCREEN_W / 2, VIEW_H / 2);
    for &(dx, dy) in offsets {
        let (x, y) = (cx + dx, cy + dy);
        if x < 0 || x >= img.width as i32 || !(0..VIEW_H).contains(&y) {
            continue;
        }
        blend(img, x, y, c, alpha);
    }
}

/// Draws the crosshair for `weapon` at the view centre; `hit` adds four diagonal ticks.
pub fn draw_crosshair(img: &mut RgbaImage, weapon: WeaponId, hit: Option<HitMark>) {
    let a = arms(weapon);
    blend_at(img, &a.shadow, SHADOW, SHADOW_ALPHA);
    blend_at(img, &a.ink, INK, INK_ALPHA);
    let Some(hit) = hit else { return };
    if hit.strength <= 0.0 {
        return;
    }
    let t = if hit.kill { ticks(TICK_LEN_KILL, true) } else { ticks(TICK_LEN, false) };
    let s = hit.strength.min(1.0);
    blend_at(img, &t.shadow, SHADOW, SHADOW_ALPHA * s);
    let (col, alpha) = if hit.kill { (KILL, KILL_ALPHA) } else { (HOT, HOT_ALPHA) };
    blend_at(img, &t.ink, col, alpha * s);
}
