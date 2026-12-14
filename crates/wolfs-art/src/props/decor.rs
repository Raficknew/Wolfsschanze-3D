//! Furniture: table, barrel, locker and bunk in front, side and back views (the barrel the same from everywhere).
//! A side frame is as wide as the object's depth; the renderer mirrors it for the other side. Sizes in sprite pixels
//! are the renderer's `decor_frame_px`; every object stands on the bottom row.

use super::ink::*;
use wolfs_game::image::RgbaImage;
use wolfs_render::sprites::{View, decor_frame_px};
use wolfs_sim::level::DecorSprite;

pub const DECOR_SCALE: f32 = 4.0;

const WOOD: f32 = MID + 0.03;
const WOOD_LIGHT: f32 = LIGHT - 0.04;
const WOOD_DARK: f32 = DARK;
const IRON: f32 = DARK - 0.02;

pub fn draw(k: DecorSprite, v: View) -> RgbaImage {
    let (w, h) = decor_frame_px(k, v);
    let mut ink = Ink::new(w, h, DECOR_SCALE);
    ink.line = 0.85;
    match k {
        DecorSprite::Table => table(&mut ink, w, h, v),
        DecorSprite::Barrel => barrel(&mut ink, w, h),
        DecorSprite::Locker => locker(&mut ink, w, h, v),
        DecorSprite::Bunk => bunk(&mut ink, w, h, v),
    }
    ink.to_image()
}

/// A plank table on four turned legs that bow out a little; a tin mug and a sheet of orders on top.
fn table(ink: &mut Ink, w: f32, h: f32, v: View) {
    let lw = ink.line;
    let top_y = h - 23.5;
    // Legs: the far pair first, darker, then the near pair.
    let leg = |ink: &mut Ink, x: f32, g: f32, inset: f32| {
        // A turned leg: a collar under the apron, a slim waist, a little bulb low down, a flared foot.
        let p = blob(&[
            (x - 1.2, top_y + 3.0 + inset),
            (x + 1.2, top_y + 3.0 + inset),
            (x + 1.0, top_y + 8.0),
            (x + 0.7, h - 8.0),
            (x + 1.4, h - 4.5),
            (x + 0.8, h - 2.0 - inset * 0.4),
            (x + 1.4, h - 0.4 - inset * 0.4),
            (x - 1.4, h - 0.4 - inset * 0.4),
            (x - 0.8, h - 2.0 - inset * 0.4),
            (x - 1.4, h - 4.5),
            (x - 0.7, h - 8.0),
            (x - 1.0, top_y + 8.0),
        ]);
        ink.shape_with(&p, g, lw * 0.85, |ink, m| {
            ink.fill_in(&poly(&[(x + 0.3, 0.0), (x + 3.0, 0.0), (x + 3.0, h), (x + 0.3, h)]), g - 0.12, m);
            ink.line(&[(x - 1.0, top_y + 7.0), (x + 1.0, top_y + 7.0)], 0.35, INK);
            ink.line(&[(x - 1.2, h - 4.5), (x + 1.2, h - 4.5)], 0.35, INK);
        });
    };
    leg(ink, 6.0, WOOD_DARK, 1.6);
    leg(ink, w - 6.0, WOOD_DARK, 1.6);
    let bar = soft(&[(4.0, h - 7.6), (w - 4.0, h - 7.6), (w - 4.0, h - 6.4), (4.0, h - 6.4)], 0.4);
    ink.shape_with(&bar, WOOD_DARK, lw * 0.6, |_, _| {});
    leg(ink, 3.0, WOOD, 0.0);
    leg(ink, w - 3.0, WOOD, 0.0);
    // Apron under the top.
    let apron = soft(&[(2.0, top_y + 2.4), (w - 2.0, top_y + 2.4), (w - 2.2, top_y + 5.2), (2.2, top_y + 5.2)], 0.6);
    ink.shape_with(&apron, WOOD, lw * 0.8, |ink, m| {
        ink.fill_in(&poly(&[(0.0, top_y + 4.0), (w, top_y + 4.0), (w, top_y + 6.0), (0.0, top_y + 6.0)]), WOOD_DARK, m);
    });
    // The top: a thick slab, its upper face just visible.
    let slab = soft(&[(0.6, top_y), (w - 0.6, top_y - 0.4), (w - 0.4, top_y + 2.6), (0.4, top_y + 2.8)], 0.8);
    ink.shape_with(&slab, WOOD_LIGHT, lw, |ink, m| {
        ink.fill_in(&poly(&[(0.0, top_y + 1.6), (w, top_y + 1.4), (w, top_y + 3.0), (0.0, top_y + 3.0)]), WOOD, m);
        for (a, b) in [(0.18f32, 0.42f32), (0.55, 0.8)] {
            ink.curve_in((w * a, top_y + 0.8), (w * (a + b) * 0.5, top_y + 1.3), (w * b, top_y + 0.7), 0.4, WOOD_DARK, m);
        }
        ink.curve_in((1.6, top_y + 0.4), (w * 0.4, top_y - 0.1), (w * 0.7, top_y + 0.2), 0.55, PALE, m);
    });
    // On top: a dented tin mug and (from the front or back) a sheet of paper.
    let mx = if v == View::Side { w * 0.45 } else { w * 0.68 };
    let mug = soft(&[(mx - 2.0, top_y - 4.2), (mx + 2.0, top_y - 4.2), (mx + 2.2, top_y - 0.2), (mx - 2.2, top_y - 0.2)], 0.6);
    ink.curve((mx + 2.0, top_y - 3.4), (mx + 4.2, top_y - 2.4), (mx + 2.1, top_y - 1.0), 1.4, INK);
    ink.curve((mx + 2.0, top_y - 3.4), (mx + 3.8, top_y - 2.4), (mx + 2.1, top_y - 1.0), 0.5, STEEL);
    ink.shape_with(&mug, STEEL, lw * 0.8, |ink, m| {
        ink.fill_in(&poly(&[(mx + 0.8, top_y - 5.0), (mx + 3.0, top_y - 5.0), (mx + 3.0, top_y), (mx + 0.8, top_y)]), MID, m);
        ink.line(&[(mx - 1.2, top_y - 3.6), (mx - 1.2, top_y - 1.0)], 0.4, PALE);
    });
    ink.fill(&oval(mx, top_y - 4.2, 2.0, 0.55), SOOT);
    if v != View::Side {
        let px = w * 0.26;
        let paper = poly(&[(px - 3.6, top_y - 0.1), (px + 3.4, top_y - 0.5), (px + 3.8, top_y + 0.3), (px - 3.4, top_y + 0.5)]);
        ink.fill(&paper, PAPER);
        ink.stroke(&paper, 0.4, INK);
    }
}

/// A fat wooden barrel with two iron hoops, its lid catching the light.
fn barrel(ink: &mut Ink, w: f32, h: f32) {
    let lw = ink.line;
    let (cx, top, bot) = (w / 2.0, 2.4, h - 0.6);
    let bulge = w / 2.0 - 0.9;
    let rim = bulge * 0.82;
    let body = blob(&[
        (cx - rim, top),
        (cx + rim, top),
        (cx + bulge + 0.3, (top + bot) / 2.0),
        (cx + rim, bot),
        (cx - rim, bot),
        (cx - bulge - 0.3, (top + bot) / 2.0),
    ]);
    ink.shape_with(&body, WOOD, lw, |ink, m| {
        // Staves curve with the bulge.
        for k in [-0.62f32, -0.3, 0.02, 0.34, 0.64] {
            let x0 = cx + rim * k;
            let xm = cx + (bulge + 0.4) * k;
            ink.curve_in((x0, top), (xm * 1.0 + (xm - cx) * 0.15, (top + bot) / 2.0), (x0, bot), 0.45, WOOD_DARK, m);
        }
        // Light from the upper left, shadow on the right.
        ink.fill_in(&oval(cx + bulge * 0.8, (top + bot) / 2.0, bulge * 0.55, (bot - top) * 0.7), WOOD_DARK + 0.04, m);
        ink.curve_in((cx - rim * 0.55, top + 2.5), (cx - bulge * 0.75, (top + bot) / 2.0), (cx - rim * 0.55, bot - 2.5), 0.9, WOOD_LIGHT, m);
        // Hoops.
        for y in [top + 4.5, bot - 4.5] {
            let half = rim + (bulge - rim) * 0.6;
            let hoop = poly(&[(cx - half - 1.0, y - 1.0), (cx + half + 1.0, y - 1.0), (cx + half + 1.0, y + 1.0), (cx - half - 1.0, y + 1.0)]);
            ink.fill_in(&hoop, IRON, m);
            ink.line(&[(cx - half, y - 0.4), (cx - half * 0.2, y - 0.5)], 0.4, STEEL);
            for x in [cx - half * 0.5, cx + half * 0.55] {
                ink.dot(x, y, 0.35, STEEL);
            }
        }
    });
    // Lid.
    let lid = oval(cx, top, rim, 1.6);
    ink.shape_with(&lid, WOOD_DARK + 0.06, lw * 0.8, |ink, m| {
        ink.fill_in(&oval(cx - 0.6, top - 0.4, rim * 0.7, 0.9), WOOD, m);
        ink.line(&[(cx - rim * 0.5, top - 0.2), (cx + rim * 0.5, top - 0.2)], 0.35, WOOD_DARK);
    });
}

/// A tall steel locker: a door with vent slats, a handle and a name card from the front; a plain side; a back with
/// seams and rivets.
fn locker(ink: &mut Ink, w: f32, h: f32, v: View) {
    let lw = ink.line;
    let body = soft(&[(0.9, 1.6), (w - 0.9, 1.2), (w - 0.6, h - 1.4), (0.6, h - 1.4)], 1.4);
    let g = if v == View::Back { STEEL - 0.06 } else { STEEL };
    ink.shape_with(&body, g, lw, |ink, m| {
        // Shade down the right and along the bottom.
        ink.fill_in(&poly(&[(w - 3.2, 0.0), (w, 0.0), (w, h), (w - 3.0, h)]), MID, m);
        ink.fill_in(&poly(&[(0.0, h - 3.8), (w, h - 3.8), (w, h), (0.0, h)]), MID - 0.04, m);
        ink.curve_in((2.0, 3.2), (2.6, h * 0.4), (2.0, h - 6.0), 0.8, LIGHT, m);
        match v {
            View::Front => {
                // Door edge, vents, handle, name card.
                ink.fill_in(&soft(&[(2.4, 3.4), (w - 2.6, 3.2), (w - 2.6, h - 4.6), (2.4, h - 4.6)], 0.8), g + 0.03, m);
                ink.stroke_in(&soft(&[(2.4, 3.4), (w - 2.6, 3.2), (w - 2.6, h - 4.6), (2.4, h - 4.6)], 0.8), 0.55, INK, m);
                for i in 0..4 {
                    let y = 6.0 + i as f32 * 1.7;
                    let slot = capsule((w * 0.3, y), (w * 0.68, y), 0.45);
                    ink.fill_in(&slot, INK, m);
                    ink.line(&[(w * 0.3, y + 0.55), (w * 0.68, y + 0.55)], 0.3, LIGHT);
                }
                ink.fill_in(&rrect(w * 0.36, 14.0, w * 0.26, 3.0, 0.3), PAPER, m);
                ink.stroke_in(&rrect(w * 0.36, 14.0, w * 0.26, 3.0, 0.3), 0.4, INK, m);
                ink.line(&[(w * 0.4, 15.5), (w * 0.58, 15.5)], 0.35, MID);
                let hx = w - 5.0;
                let handle = capsule((hx, h * 0.48), (hx, h * 0.58), 0.75);
                ink.shape_with(&handle, DARK, lw * 0.6, |ink, _| ink.dot(hx - 0.25, h * 0.5, 0.25, LIGHT));
                for y in [9.0, h - 9.0] {
                    ink.dot(3.6, y, 0.45, DARK);
                }
            }
            View::Side => {
                ink.stroke_in(&soft(&[(2.0, 3.4), (w - 2.4, 3.2), (w - 2.4, h - 5.0), (2.0, h - 5.0)], 0.6), 0.4, MID - 0.06, m);
                ink.curve_in((3.0, h * 0.3), (w * 0.5, h * 0.33), (w - 3.0, h * 0.3), 0.35, MID, m);
            }
            View::Back => {
                for x in [w / 3.0, w * 2.0 / 3.0] {
                    ink.line(&[(x, 2.4), (x, h - 2.4)], 0.45, MID - 0.08);
                }
                for y in [4.0, h * 0.5, h - 6.0] {
                    for x in [2.6, w / 3.0, w * 2.0 / 3.0, w - 2.6] {
                        ink.dot(x, y, 0.35, DARK);
                    }
                }
            }
        }
    });
    // Cap along the top and two stubby feet.
    let cap = soft(&[(0.2, 0.4), (w - 0.2, 0.2), (w - 0.4, 2.2), (0.4, 2.4)], 0.8);
    ink.shape_with(&cap, g - 0.08, lw * 0.8, |ink, _| ink.line(&[(1.0, 0.9), (w * 0.6, 0.8)], 0.4, LIGHT));
    for x in [2.6, w - 2.6] {
        ink.shape_with(&rrect(x - 1.3, h - 1.7, 2.6, 1.6, 0.5), DARK, lw * 0.6, |_, _| {});
    }
}

/// A two-tier iron bunk: posts at the ends, mattresses with a rolled blanket and a pillow (front and back show the
/// long side, the side view the head end).
fn bunk(ink: &mut Ink, w: f32, h: f32, v: View) {
    let lw = ink.line;
    let tiers = [h - 26.0, h - 9.5];
    // Far posts hide behind the near ones in these straight views; the posts go over the mattresses.
    let post_x = [1.6, w - 1.6];
    for (ti, &y) in tiers.iter().enumerate() {
        // Bed frame rail.
        let rail = rrect(1.0, y + 3.2, w - 2.0, 1.6, 0.4);
        ink.shape_with(&rail, IRON, lw * 0.7, |_, _| {});
        // Sagging springs under the lower edge.
        ink.curve((3.0, y + 4.9), (w / 2.0, y + 6.4), (w - 3.0, y + 4.9), 0.5, INK);
        // Mattress: a puffy roll.
        let mat = blob(&[(2.2, y + 3.6), (2.0, y + 0.6), (w * 0.3, y - 0.4), (w * 0.7, y - 0.5), (w - 2.0, y + 0.4), (w - 2.2, y + 3.6), (w / 2.0, y + 4.2)]);
        let mg = if ti == 0 { PALE - 0.04 } else { PALE - 0.08 };
        ink.shape_with(&mat, mg, lw * 0.85, |ink, m| {
            ink.fill_in(&oval(w / 2.0, y + 3.6, w * 0.55, 1.4), LIGHT - 0.04, m);
            // Ticking stripes.
            let n = if v == View::Side { 4 } else { 8 };
            for i in 1..n {
                let x = w * i as f32 / n as f32;
                ink.line(&[(x, y), (x + 0.3, y + 3.8)], 0.3, LIGHT - 0.14);
            }
            ink.curve_in((3.0, y + 0.4), (w * 0.3, y - 0.3), (w * 0.55, y), 0.5, PAPER, m);
        });
        if v == View::Side {
            // Head end: the folded blanket edge.
            let fold = soft(&[(2.5, y - 0.2), (w - 2.5, y - 0.5), (w - 2.6, y + 1.6), (2.6, y + 1.8)], 0.8);
            ink.shape_with(&fold, DARK + 0.04, lw * 0.7, |_, _| {});
        } else {
            // Rolled blanket at the foot, pillow at the head.
            let roll = blob(&[(w - 13.0, y + 0.4), (w - 12.6, y - 2.2), (w - 6.0, y - 2.6), (w - 3.6, y - 1.2), (w - 3.8, y + 0.8), (w - 9.0, y + 1.2)]);
            ink.shape_with(&roll, DARK + 0.04, lw * 0.8, |ink, m| {
                ink.curve_in((w - 11.0, y - 0.6), (w - 8.0, y - 1.8), (w - 5.0, y - 0.4), 0.45, INK, m);
                ink.curve_in((w - 12.0, y - 1.2), (w - 9.0, y - 2.3), (w - 6.0, y - 2.0), 0.5, MID, m);
            });
            let pillow = blob(&[(3.2, y + 0.4), (3.4, y - 1.8), (6.0, y - 2.4), (9.0, y - 1.8), (9.4, y + 0.4), (6.0, y + 0.8)]);
            ink.shape_with(&pillow, PAPER, lw * 0.75, |ink, m| ink.curve_in((4.4, y - 1.2), (6.0, y - 1.9), (8.0, y - 1.3), 0.4, LIGHT, m));
        }
    }
    // Posts with ball finials, and the cross bars at the ends (side view).
    for &x in &post_x {
        let post = rrect(x - 1.0, 1.8, 2.0, h - 2.2, 0.6);
        ink.shape_with(&post, IRON, lw * 0.8, |ink, _| ink.line(&[(x - 0.4, 3.0), (x - 0.4, h - 1.6)], 0.35, STEEL));
        ink.shape_with(&circle(x, 1.6, 1.3), IRON, lw * 0.7, |ink, _| ink.dot(x - 0.4, 1.2, 0.35, STEEL));
    }
    if v == View::Side {
        for y in [tiers[0] - 4.0, tiers[1] - 4.0] {
            ink.shape_with(&rrect(1.6, y, w - 3.2, 1.2, 0.4), IRON, lw * 0.6, |_, _| {});
        }
    }
}
