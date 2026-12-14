//! The crosshair and its hit confirm at the view centre: four short brush strokes in pale paper with a translucent ink
//! edge, the gap the weapon's spread; a dot for the knife. A hit adds four diagonal ticks, a kill longer, heavier ones.

use wolfs_game::feedback::{HitMark, crosshair_gap};
use wolfs_game::ui::font::{SCREEN_W, VIEW_H};
use wolfs_sim::sim::WeaponId;
use wolfs_sim::sim::weapons::weapon_spec;

use crate::pen::{Ink, Pen};

/// Length of each crosshair arm in logical units.
pub const CROSSHAIR_ARM: i32 = 3;
const TICK_START: f32 = 2.0;
const TICK_LEN: f32 = 2.0;
const TICK_LEN_KILL: f32 = 3.0;

/// Pale warm grey, never pure white; translucent.
pub const MARK: Ink = Ink { rgb: [214, 205, 186], a: 0.88 };
const HOT: Ink = Ink { rgb: [236, 228, 208], a: 0.9 };
const KILL: Ink = Ink { rgb: [248, 241, 224], a: 1.0 };
const EDGE: Ink = Ink { rgb: [14, 12, 10], a: 0.7 };
const W: f32 = 0.8;
const EDGE_W: f32 = 1.55;

/// The view centre in logical units.
pub fn centre() -> (f32, f32) {
    ((SCREEN_W / 2) as f32 + 0.5, (VIEW_H / 2) as f32 + 0.5)
}

fn stroke2(pen: &mut Pen, a: (f32, f32), b: (f32, f32), w: f32, ink: Ink, edge: f32) {
    pen.line(&[a, b], w + EDGE_W - W, EDGE.alpha(edge));
    pen.line(&[a, b], w, ink);
}

/// Draws the crosshair for `weapon`; `hit` adds the confirm ticks at its strength.
pub fn draw_crosshair(pen: &mut Pen, weapon: WeaponId, hit: Option<HitMark>) {
    let (cx, cy) = centre();
    if weapon_spec(weapon).spread <= 0.0 {
        pen.dot((cx, cy), 0.75, EDGE);
        pen.dot((cx, cy), 0.42, MARK);
    } else {
        let g = crosshair_gap(weapon) as f32;
        let (a, b) = (g + 0.4, g + CROSSHAIR_ARM as f32 - 0.4);
        for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            stroke2(pen, (cx + dx * a, cy + dy * a), (cx + dx * b, cy + dy * b), W, MARK, 1.0);
        }
    }
    let Some(hit) = hit else { return };
    if hit.strength <= 0.0 {
        return;
    }
    let s = hit.strength.min(1.0) as f32;
    let (len, w, ink) = if hit.kill { (TICK_LEN_KILL, 1.15, KILL) } else { (TICK_LEN, 0.7, HOT) };
    for (sx, sy) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
        let a = TICK_START + 0.3;
        let b = TICK_START + len - 0.3;
        stroke2(pen, (cx + sx * a, cy + sy * a), (cx + sx * b, cy + sy * b), w, ink.alpha(s), s);
    }
}
