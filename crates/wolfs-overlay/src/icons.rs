//! HUD icons in ink: the four weapons, the health drop (never a cross), the cartridge and the two keys. Each is drawn
//! in its own box of logical units (the sizes the HUD layout was measured with) and takes its inks from the HUD, so
//! the same shape serves selected, owned, empty and missing.

use tiny_skia::Transform;
use wolfs_sim::sim::WeaponId;

use crate::pen::{Ink, Pen, Pt, blob, circle, oval, polygon, rrect};

/// Width and height of each weapon icon's box.
pub fn weapon_size(id: WeaponId) -> (f32, f32) {
    match id {
        WeaponId::Knife => (16.0, 9.0),
        WeaponId::Pistol => (14.0, 9.0),
        WeaponId::Lmg => (30.0, 9.0),
        WeaponId::Hmg => (38.0, 9.0),
    }
}

pub const DROP_SIZE: (f32, f32) = (5.0, 7.0);
pub const CARTRIDGE_SIZE: (f32, f32) = (3.0, 8.0);
pub const KEY_SIZE: (f32, f32) = (15.0, 5.0);

/// The inks of one icon: its body, its darker parts (grips, stocks), the ink between parts and an outline width
/// (0 draws a flat silhouette in `body`).
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub body: Ink,
    pub dark: Ink,
    pub line: Ink,
    pub rim: f32,
}

impl Look {
    /// One flat colour, no detail: a missing weapon or key.
    pub const fn flat(c: Ink) -> Self {
        Self { body: c, dark: c, line: c, rim: 0.0 }
    }
}

fn at(pen: &mut Pen, x: f32, y: f32) -> Transform {
    let saved = pen.xf;
    pen.xf = Transform::from_translate(x, y).post_concat(saved);
    saved
}

fn part(pen: &mut Pen, pts: &[Pt], ink: Ink, l: &Look) {
    if let Some(p) = polygon(pts) {
        pen.shape(&p, ink, l.rim, l.line);
    }
}

/// Draws the weapon icon with its box's top-left at (x, y).
pub fn draw_weapon(pen: &mut Pen, id: WeaponId, x: f32, y: f32, l: &Look) {
    let saved = at(pen, x, y);
    match id {
        WeaponId::Knife => {
            part(pen, &[(0.4, 3.3), (5.0, 3.2), (5.0, 5.8), (0.4, 5.7)], l.dark, l);
            part(pen, &[(5.0, 2.0), (6.0, 2.0), (6.0, 7.0), (5.0, 7.0)], l.body, l);
            part(pen, &[(6.0, 3.2), (14.2, 3.4), (15.6, 4.0), (12.6, 5.9), (6.0, 5.8)], l.body, l);
            if l.rim > 0.0 {
                pen.line(&[(6.6, 4.2), (13.4, 4.3)], 0.3, l.line.alpha(0.7));
                for gx in [1.6, 2.8, 4.0] {
                    pen.line(&[(gx, 3.6), (gx, 5.4)], 0.25, l.line.alpha(0.7));
                }
            }
        }
        WeaponId::Pistol => {
            part(pen, &[(0.9, 3.8), (5.4, 3.8), (4.4, 8.7), (0.2, 8.6)], l.dark, l);
            if let Some(p) = rrect(1.0, 1.0, 12.8, 2.9, 0.7) {
                pen.shape(&p, l.body, l.rim, l.line);
            }
            part(pen, &[(5.4, 3.8), (8.6, 3.8), (8.6, 4.8), (5.4, 4.8)], l.body, l);
            if l.rim > 0.0 {
                if let Some(p) = oval((6.6, 5.4), 1.3, 1.0) {
                    pen.stroke(&p, 0.45, l.line);
                }
                for sx in [9.2, 10.2, 11.2] {
                    pen.line(&[(sx, 1.5), (sx, 3.4)], 0.25, l.line.alpha(0.75));
                }
            }
        }
        WeaponId::Lmg => {
            part(pen, &[(0.2, 2.3), (6.8, 3.0), (6.8, 5.6), (0.2, 6.3)], l.dark, l);
            part(pen, &[(8.4, 5.2), (10.0, 5.2), (8.9, 8.6), (7.4, 8.5)], l.dark, l);
            if let Some(p) = blob(&[(11.6, 5.0), (14.0, 5.0), (15.2, 8.7), (12.9, 8.9)]) {
                pen.shape(&p, l.body, l.rim, l.line);
            }
            if let Some(p) = rrect(6.6, 2.5, 10.5, 2.9, 0.5) {
                pen.shape(&p, l.body, l.rim, l.line);
            }
            part(pen, &[(11.0, 1.2), (12.6, 1.2), (12.6, 2.6), (11.0, 2.6)], l.body, l);
            part(pen, &[(17.0, 3.0), (29.6, 3.3), (29.6, 4.4), (17.0, 4.7)], l.body, l);
            part(pen, &[(26.2, 1.4), (27.2, 1.4), (27.2, 3.2), (26.2, 3.2)], l.body, l);
            if l.rim > 0.0 {
                for vx in [18.6, 20.4, 22.2] {
                    pen.dot((vx, 3.85), 0.3, l.line);
                }
            }
        }
        WeaponId::Hmg => {
            part(pen, &[(0.2, 2.2), (6.2, 2.9), (6.2, 5.6), (0.2, 5.9)], l.dark, l);
            part(pen, &[(7.8, 5.2), (9.4, 5.2), (8.2, 8.4), (6.8, 8.3)], l.dark, l);
            if let Some(p) = rrect(6.0, 2.2, 7.6, 3.4, 0.5) {
                pen.shape(&p, l.body, l.rim, l.line);
            }
            part(pen, &[(7.6, 1.2), (12.0, 1.2), (12.0, 2.3), (7.6, 2.3)], l.body, l);
            if let Some(p) = rrect(13.4, 2.6, 20.8, 2.5, 1.0) {
                pen.shape(&p, l.body, l.rim, l.line);
            }
            part(pen, &[(34.0, 2.5), (37.8, 3.1), (37.8, 4.6), (34.0, 5.2)], l.body, l);
            part(pen, &[(34.6, 1.0), (35.4, 1.0), (35.4, 2.6), (34.6, 2.6)], l.body, l);
            pen.line(&[(20.0, 5.2), (32.5, 6.6)], if l.rim > 0.0 { 0.5 } else { 0.7 }, l.dark);
            if l.rim > 0.0 {
                for k in 0..6 {
                    if let Some(p) = oval((15.6 + k as f32 * 2.9, 3.85), 0.9, 0.5) {
                        pen.fill(&p, l.line);
                    }
                }
            }
        }
    }
    pen.xf = saved;
}

/// The health drop: a long-necked drop with a highlight (never a cross). `cracked` adds a crack across it.
pub fn draw_drop(pen: &mut Pen, x: f32, y: f32, body: Ink, line: Ink, cracked: bool) {
    let saved = at(pen, x, y);
    if let Some(p) = blob(&[(2.5, -0.2), (3.4, 2.4), (4.8, 4.6), (2.5, 7.0), (0.2, 4.6), (1.6, 2.4)]) {
        pen.shape(&p, body, 0.35, line);
    }
    if cracked {
        pen.line(&[(1.0, 3.6), (2.4, 4.6), (2.0, 5.4), (3.6, 6.2)], 0.35, line);
    } else if let Some(p) = oval((1.6, 4.9), 0.45, 0.8) {
        pen.fill(&p, Ink::rgb(255, 255, 255).alpha(0.75));
    }
    pen.xf = saved;
}

/// The cartridge: a case and a pointed bullet, standing.
pub fn draw_cartridge(pen: &mut Pen, x: f32, y: f32, case: Ink, bullet: Ink, line: Ink) {
    let saved = at(pen, x, y);
    if let Some(p) = blob(&[(1.5, -0.1), (2.6, 1.8), (2.7, 3.1), (0.3, 3.1), (0.4, 1.8)]) {
        pen.shape(&p, bullet, 0.3, line);
    }
    if let Some(p) = rrect(0.2, 3.0, 2.6, 5.0, 0.3) {
        pen.shape(&p, case, 0.3, line);
    }
    pen.line(&[(0.3, 7.0), (2.7, 7.0)], 0.3, line);
    pen.xf = saved;
}

/// A key lying on its side, bow left. The brass key has a round trefoil bow, the iron one a square bow, so they are
/// told apart in grey as well as by brightness.
pub fn draw_key(pen: &mut Pen, x: f32, y: f32, iron: bool, l: &Look) {
    let saved = at(pen, x, y);
    if l.rim > 0.0 {
        pen.line(&[(4.0, 2.5), (14.6, 2.5)], 1.05 + l.rim * 2.0, l.line);
    }
    pen.line(&[(4.0, 2.5), (14.6, 2.5)], 1.05, l.body);
    part(pen, &[(11.0, 2.6), (12.2, 2.6), (12.2, 4.8), (11.0, 4.8)], l.dark, l);
    part(pen, &[(13.2, 2.6), (14.4, 2.6), (14.4, 4.2), (13.2, 4.2)], l.dark, l);
    if iron {
        if let Some(p) = rrect(0.2, 0.2, 4.4, 4.6, 0.6) {
            pen.shape(&p, l.body, l.rim, l.line);
        }
    } else {
        for c in [(2.4, 1.1), (1.2, 3.4), (3.6, 3.4)] {
            if let Some(p) = circle(c, 1.25) {
                pen.shape(&p, l.body, l.rim, l.line);
            }
        }
    }
    if l.rim > 0.0
        && let Some(p) = circle((2.4, 2.5), 0.75)
    {
        pen.fill(&p, l.line);
    }
    pen.xf = saved;
}
