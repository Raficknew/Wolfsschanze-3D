//! Pickups, standing on the bottom row of their frames. Sizes in sprite pixels are the renderer's `item_frame_px`.

use super::ink::*;
use super::guns_side::lying_gun;
use wolfs_game::image::RgbaImage;
use wolfs_render::sprites::item_frame_px;
use wolfs_sim::level::PickupKind;

/// Texels per sprite pixel: pickups are small and seen close, so they get a finer grid than the decor.
pub const ITEM_SCALE: f32 = 6.0;

pub fn draw(k: PickupKind) -> RgbaImage {
    let (w, h) = item_frame_px(k);
    match k {
        PickupKind::Lmg => return lying_gun(false, w, h, ITEM_SCALE),
        PickupKind::Hmg => return lying_gun(true, w, h, ITEM_SCALE),
        _ => {}
    }
    let mut ink = Ink::new(w, h, ITEM_SCALE);
    ink.line = 0.75;
    match k {
        PickupKind::Medkit => medkit(&mut ink),
        PickupKind::Ration => ration(&mut ink),
        PickupKind::Ammo => ammo(&mut ink),
        PickupKind::BrassKey => key(&mut ink, false),
        PickupKind::IronKey => key(&mut ink, true),
        PickupKind::Lmg | PickupKind::Hmg => unreachable!(),
    }
    ink.to_image()
}

/// A tin first-aid case with a carrying handle; its mark is a big dark drop (never a cross).
fn medkit(ink: &mut Ink) {
    let lw = ink.line;
    // Handle.
    ink.curve((5.2, 4.6), (8.0, 0.4), (10.8, 4.6), 2.0, INK);
    ink.curve((5.2, 4.6), (8.0, 0.6), (10.8, 4.6), 0.9, MID);
    let body = soft(&[(1.0, 4.2), (15.0, 3.8), (15.3, 12.6), (0.7, 12.6)], 1.6);
    ink.shape_with(&body, PALE, lw, |ink, m| {
        // Lid seam, shadow under it and on the right.
        ink.fill_in(&poly(&[(0.0, 12.6), (16.0, 12.6), (16.0, 10.8), (0.0, 11.2)]), LIGHT, m);
        ink.fill_in(&poly(&[(13.6, 3.0), (16.0, 3.0), (16.0, 13.0), (13.2, 13.0)]), LIGHT, m);
        ink.line(&[(1.0, 6.3), (15.2, 6.0)], 0.5, INK);
        ink.curve_in((2.2, 5.0), (6.0, 4.4), (11.0, 4.6), 0.6, PAPER, m);
        // The drop.
        let drop = blob(&[(8.0, 6.9), (9.7, 9.0), (9.6, 10.6), (8.0, 11.5), (6.4, 10.6), (6.3, 9.0)]);
        ink.fill_in(&drop, INK, m);
        let core = blob(&[(8.0, 7.6), (9.1, 9.2), (9.0, 10.4), (8.0, 10.9), (7.0, 10.4), (6.9, 9.2)]);
        ink.fill_in(&core, SOOT, m);
        ink.dot(7.4, 9.5, 0.45, MID);
    });
    // Clasp.
    ink.shape_with(&rrect(7.0, 5.4, 2.0, 1.5, 0.4), STEEL, lw * 0.7, |_, _| {});
}

/// A loaf of black bread and a tin of meat.
fn ration(ink: &mut Ink) {
    let lw = ink.line;
    let loaf = blob(&[(0.8, 10.0), (0.9, 6.0), (3.5, 3.2), (8.0, 2.6), (11.5, 3.8), (12.4, 7.0), (12.0, 10.4), (6.0, 10.8)]);
    ink.shape_with(&loaf, MID, lw, |ink, m| {
        ink.fill_in(&oval(7.5, 10.2, 7.0, 2.4), DARK, m);
        for (a, b) in [((3.6, 4.8), (4.8, 7.0)), ((6.4, 4.0), (7.6, 6.4)), ((9.2, 4.2), (10.2, 6.4))] {
            ink.curve(a, (a.0 + 0.2, b.1 - 0.4), b, 0.6, INK);
        }
        ink.curve_in((2.0, 6.2), (3.6, 3.6), (7.2, 3.3), 0.7, LIGHT, m);
    });
    // The tin, in front at the right.
    let tin = soft(&[(10.4, 5.6), (16.2, 5.6), (16.2, 10.6), (10.4, 10.6)], 0.8);
    ink.shape_with(&tin, STEEL, lw, |ink, m| {
        ink.fill_in(&rrect(10.0, 7.0, 7.0, 2.4, 0.2), PALE, m);
        ink.line(&[(11.4, 8.2), (15.2, 8.2)], 0.45, MID);
        ink.fill_in(&poly(&[(15.0, 5.0), (17.0, 5.0), (17.0, 11.0), (15.0, 11.0)]), DARK, m);
        ink.line(&[(11.0, 6.4), (11.0, 10.0)], 0.5, PAPER);
    });
    let lid = oval(13.3, 5.6, 2.9, 0.8);
    ink.shape_with(&lid, LIGHT, lw * 0.7, |_, _| {});
    ink.line(&[(12.2, 5.4), (14.6, 5.8)], 0.35, MID);
}

/// An open ammunition box with cartridges standing in it.
fn ammo(ink: &mut Ink) {
    let lw = ink.line;
    // Cartridges first: the box front covers their lower halves.
    for (i, x) in [3.2f32, 5.4, 7.6, 9.8, 12.0].iter().enumerate() {
        let top = if i % 2 == 0 { 1.4 } else { 2.0 };
        let case = capsule((*x, 7.0), (*x, top + 1.8), 0.95);
        ink.shape_with(&case, PALE, lw * 0.7, |ink, _| ink.line(&[(*x - 0.35, 6.5), (*x - 0.35, top + 2.4)], 0.35, PAPER));
        let tip = capsule((*x, top + 1.5), (*x, top + 0.5), 0.75);
        ink.shape_with(&tip, LIGHT - 0.12, lw * 0.6, |_, _| {});
    }
    let body = soft(&[(0.8, 5.4), (14.2, 5.0), (14.4, 11.6), (0.6, 11.6)], 1.0);
    ink.shape_with(&body, DARK + 0.06, lw, |ink, m| {
        ink.fill_in(&poly(&[(12.4, 4.0), (15.0, 4.0), (15.0, 12.0), (12.0, 12.0)]), SOOT + 0.04, m);
        ink.fill_in(&rrect(0.0, 5.0, 15.0, 1.4, 0.2), MID, m);
        // Stencilled band and a latch.
        ink.fill_in(&rrect(2.2, 8.0, 7.6, 1.4, 0.3), MID + 0.04, m);
        ink.curve_in((1.6, 7.2), (5.0, 6.6), (11.0, 6.9), 0.55, STEEL, m);
    });
    ink.shape_with(&rrect(11.0, 7.4, 1.8, 2.6, 0.4), STEEL, lw * 0.7, |_, _| {});
}

/// An upright key standing on its bit. Brass: light, with a round ring bow. Iron: dark, with a three-lobed bow.
fn key(ink: &mut Ink, iron: bool) {
    let lw = ink.line;
    let (g, hi, shade) = if iron { (DARK, STEEL, SOOT) } else { (PALE - 0.04, PAPER, LIGHT - 0.06) };
    // Shank and bit.
    let shank = soft(&[(3.7, 6.0), (5.3, 6.0), (5.3, 15.6), (3.7, 15.6)], 0.4);
    ink.shape_with(&shank, g, lw, |ink, m| {
        ink.fill_in(&poly(&[(4.6, 5.0), (6.0, 5.0), (6.0, 16.0), (4.6, 16.0)]), shade, m);
        ink.line(&[(4.1, 7.0), (4.1, 14.8)], 0.45, hi);
    });
    let bit = if iron {
        poly(&[(5.0, 11.4), (8.2, 11.4), (8.2, 12.6), (7.0, 12.6), (7.0, 13.6), (8.2, 13.6), (8.2, 15.6), (5.0, 15.6)])
    } else {
        poly(&[(5.0, 11.0), (7.6, 11.0), (7.6, 12.2), (6.6, 12.2), (6.6, 13.2), (8.0, 13.2), (8.0, 15.6), (5.0, 15.6)])
    };
    ink.shape_with(&bit, g, lw * 0.8, |ink, m| {
        ink.fill_in(&poly(&[(5.0, 14.4), (9.0, 14.4), (9.0, 16.0), (5.0, 16.0)]), shade, m);
    });
    // Collar.
    ink.shape_with(&rrect(2.8, 5.6, 3.4, 1.4, 0.5), g, lw * 0.8, |_, _| {});
    // Bow.
    if iron {
        let lobes = [(4.5, 1.5), (2.2, 4.2), (6.8, 4.2)];
        let bow = blob(&[(4.5, 0.2), (6.0, 1.0), (6.4, 2.6), (8.4, 3.2), (8.4, 5.4), (6.4, 6.0), (2.6, 6.0), (0.6, 5.4), (0.6, 3.2), (2.6, 2.6), (3.0, 1.0)]);
        ink.shape_with(&bow, g, lw, |ink, m| {
            for (x, y) in lobes {
                ink.fill_in(&circle(x, y, 0.7), INK, m);
            }
            ink.curve_in((1.4, 3.4), (2.4, 2.2), (3.6, 1.0), 0.5, hi, m);
        });
    } else {
        let ring = circle(4.5, 3.2, 3.1);
        ink.shape_with(&ring, g, lw, |ink, m| {
            ink.fill_in(&oval(5.2, 3.9, 2.6, 2.4), shade, m);
            ink.curve_in((2.0, 3.0), (2.6, 1.0), (4.6, 0.6), 0.6, hi, m);
        });
        ink.fill(&circle(4.5, 3.2, 1.35), INK);
        ink.dot(2.6, 2.0, 0.35, PAPER);
    }
}
