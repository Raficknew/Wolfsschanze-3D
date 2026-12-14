//! The first-person weapons: knife, pistol, lmg (after the MP 44) and hmg (after the MG 42), in the hero's hands.
//!
//! The frame is the renderer's weapon box, WEAPON_PX = 160 x 48 sprite pixels, drawn 2x over the 320 x 160 view and
//! bottom-aligned, so the crosshair (view centre) is sprite pixel (80, 8). Firearms are drawn along a "rail": a line
//! through the crosshair that runs back towards the lower right, with heights shrinking towards the muzzle for depth.
//! The top line of every barrel lies on the rail, so it points exactly where the shots land.

use super::ink::*;
use tiny_skia::Path;
use wolfs_render::sprites::{WEAPON_PX, WeaponFrame};
use wolfs_sim::sim::WeaponId;

/// Texels per sprite pixel for the weapon frames (640 x 192 per frame).
pub const WEAPON_SCALE: f32 = 4.0;

/// The crosshair in frame sprite pixels.
pub const AIM: Pt = (WEAPON_PX.0 / 2.0, 8.0);

const SKIN: f32 = PALE;
const SKIN_SHADE: f32 = LIGHT;
const SLEEVE: f32 = SOOT + 0.04;
const CUFF: f32 = MID + 0.06;
const WOOD: f32 = MID + 0.05;
const WOOD_DARK: f32 = DARK + 0.02;
const METAL: f32 = DARK;
const METAL_HI: f32 = STEEL;

/// Gun space: `s` runs from the crosshair back along the barrel, `v` down from the barrel's top line.
#[derive(Clone, Copy)]
struct Rail {
    o: Pt,
    d: Pt,
    n: Pt,
    /// s at which heights reach full size.
    len: f32,
    /// Share of the height lost at the crosshair.
    taper: f32,
    /// Recoil: the gun slides back by this much along the rail.
    back: f32,
    /// Overall height multiplier (chunkier cartoon guns).
    vk: f32,
}

impl Rail {
    fn new(dir: Pt, len: f32, taper: f32, back: f32, lift_deg: f32) -> Self {
        let l = (dir.0 * dir.0 + dir.1 * dir.1).sqrt();
        let (mut dx, mut dy) = (dir.0 / l, dir.1 / l);
        // Muzzle climb: turn the barrel up (counter-clockwise on screen) about the crosshair.
        let a = -lift_deg.to_radians();
        let (c, s) = (a.cos(), a.sin());
        (dx, dy) = (dx * c - dy * s, dx * s + dy * c);
        Rail { o: AIM, d: (dx, dy), n: (-dy, dx), len, taper, back, vk: 1.0 }
    }

    fn k(&self, s: f32) -> f32 {
        1.0 - self.taper * (1.0 - (s / self.len).clamp(0.0, 1.0))
    }

    fn p(&self, s: f32, v: f32) -> Pt {
        let k = self.k(s) * self.vk;
        let s2 = s + self.back;
        (self.o.0 + self.d.0 * s2 + self.n.0 * v * k, self.o.1 + self.d.1 * s2 + self.n.1 * v * k)
    }

    fn pts(&self, sv: &[Pt]) -> Vec<Pt> {
        sv.iter().map(|&(s, v)| self.p(s, v)).collect()
    }

    fn soft(&self, sv: &[Pt], r: f32) -> Path {
        soft(&self.pts(sv), r)
    }

    fn line(&self, ink: &mut Ink, sv: &[Pt], w: f32, g: f32) {
        ink.line(&self.pts(sv), w, g);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Idle,
    Fire,
    Recover,
}

impl From<WeaponFrame> for Phase {
    fn from(f: WeaponFrame) -> Self {
        match f {
            WeaponFrame::Idle => Phase::Idle,
            WeaponFrame::Fire => Phase::Fire,
            WeaponFrame::Recover => Phase::Recover,
        }
    }
}

/// One weapon frame as a 160 x 48 sprite-pixel image.
pub fn draw(id: WeaponId, frame: WeaponFrame) -> wolfs_game::image::RgbaImage {
    let mut ink = Ink::new(WEAPON_PX.0, WEAPON_PX.1, WEAPON_SCALE);
    ink.line = 1.05;
    let f = Phase::from(frame);
    match id {
        WeaponId::Knife => knife(&mut ink, f),
        WeaponId::Pistol => pistol(&mut ink, f),
        WeaponId::Lmg => lmg(&mut ink, f),
        WeaponId::Hmg => hmg(&mut ink, f),
    }
    ink.to_image()
}

// ---- Hands ---------------------------------------------------------------------------------------------------------

/// A leather sleeve from `wrist` widening out of the frame through `exit` (which may lie past the frame edge), with
/// the knitted cuff at the wrist. `half` is half the wrist width; `dir` points from the wrist into the sleeve.
fn sleeve(ink: &mut Ink, wrist: Pt, exit: Pt, half: f32, spread: f32) {
    let (dx, dy) = (exit.0 - wrist.0, exit.1 - wrist.1);
    let l = (dx * dx + dy * dy).sqrt().max(1e-3);
    let (ux, uy) = (dx / l, dy / l);
    let (px, py) = (-uy, ux);
    let w0 = half;
    let w1 = half * spread;
    let cuff_len = half * 1.3;
    let c1 = (wrist.0 + ux * cuff_len, wrist.1 + uy * cuff_len);
    let sleeve = soft(
        &[
            (c1.0 + px * w0 * 1.08, c1.1 + py * w0 * 1.08),
            (exit.0 + px * w1, exit.1 + py * w1),
            (exit.0 - px * w1, exit.1 - py * w1),
            (c1.0 - px * w0 * 1.08, c1.1 - py * w0 * 1.08),
        ],
        2.0,
    );
    let lw = ink.line;
    ink.shape_with(&sleeve, SLEEVE, lw, |ink, m| {
        // A crease or two and a soft gleam along the upper edge.
        for t in [0.35f32, 0.62] {
            let a = (c1.0 + ux * l * t * 0.8 + px * w0 * 0.2, c1.1 + uy * l * t * 0.8 + py * w0 * 0.2);
            let b = (a.0 + px * w1 * 0.7 + ux * 2.0, a.1 + py * w1 * 0.7 + uy * 2.0);
            ink.curve_in(a, ((a.0 + b.0) / 2.0 + ux * 1.5, (a.1 + b.1) / 2.0 + uy * 1.5), b, 0.55, INK, m);
        }
        let g0 = (c1.0 - px * w0 * 0.7 + ux * 2.0, c1.1 - py * w0 * 0.7 + uy * 2.0);
        let g1 = (exit.0 - px * w1 * 0.75, exit.1 - py * w1 * 0.75);
        ink.curve_in(g0, ((g0.0 + g1.0) / 2.0, (g0.1 + g1.1) / 2.0), g1, 0.8, MID, m);
    });
    // Knitted cuff: a fat band with ribs.
    let cuff = soft(
        &[
            (wrist.0 + px * w0, wrist.1 + py * w0),
            (c1.0 + px * w0 * 1.15, c1.1 + py * w0 * 1.15),
            (c1.0 - px * w0 * 1.15, c1.1 - py * w0 * 1.15),
            (wrist.0 - px * w0, wrist.1 - py * w0),
        ],
        1.2,
    );
    ink.shape_with(&cuff, CUFF, lw * 0.9, |ink, m| {
        for i in 1..6 {
            let t = i as f32 / 6.0 * 2.0 - 1.0;
            let a = (wrist.0 + px * w0 * t, wrist.1 + py * w0 * t);
            let b = (c1.0 + px * w0 * 1.15 * t, c1.1 + py * w0 * 1.15 * t);
            ink.line(&[a, b], 0.35, DARK);
            let _ = m;
        }
    });
}

/// A cartoon fist closed round a grip: the palm towards `palm`, fingers wrapping in front at `fingers` (a row of
/// knuckle bumps from `f0` to `f1`), the thumb lying along `thumb0 -> thumb1`.
fn fist(ink: &mut Ink, palm: &[Pt], f0: Pt, f1: Pt, n_fingers: usize, finger_r: f32, thumb: Option<(Pt, Pt)>) {
    let lw = ink.line;
    let p = blob(palm);
    ink.shape_with(&p, SKIN, lw, |ink, m| {
        // Shadow on the lower right of the palm.
        let c = palm.iter().fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
        let c = (c.0 / palm.len() as f32, c.1 / palm.len() as f32);
        ink.fill_in(&oval(c.0 + 2.5, c.1 + 2.5, 5.0, 4.0), SKIN_SHADE, m);
    });
    for i in 0..n_fingers {
        let t = if n_fingers == 1 { 0.5 } else { i as f32 / (n_fingers - 1) as f32 };
        let (x, y) = (f0.0 + (f1.0 - f0.0) * t, f0.1 + (f1.1 - f0.1) * t);
        let r = finger_r * (1.0 - 0.08 * t);
        let finger = oval(x, y, r * 1.15, r);
        ink.shape_with(&finger, SKIN, lw * 0.8, |ink, m| {
            ink.fill_in(&oval(x + r * 0.45, y + r * 0.4, r * 0.8, r * 0.6), SKIN_SHADE, m);
            ink.curve_in((x - r * 0.6, y - r * 0.35), (x - r * 0.4, y - r * 0.75), (x + r * 0.1, y - r * 0.7), 0.45, GLOW * 0.95, m);
        });
    }
    if let Some((a, b)) = thumb {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = (dx * dx + dy * dy).sqrt();
        let (px, py) = (-dy / l, dx / l);
        let w = finger_r * 0.95;
        let t = soft(
            &[
                (a.0 + px * w * 1.1, a.1 + py * w * 1.1),
                (b.0 + px * w * 0.8, b.1 + py * w * 0.8),
                (b.0 + dx / l * w * 0.9, b.1 + dy / l * w * 0.9),
                (b.0 - px * w * 0.8, b.1 - py * w * 0.8),
                (a.0 - px * w * 1.1, a.1 - py * w * 1.1),
            ],
            w * 0.9,
        );
        ink.shape_with(&t, SKIN, lw * 0.85, |ink, m| {
            ink.curve_in(
                (a.0 - px * w * 0.4, a.1 - py * w * 0.4),
                ((a.0 + b.0) / 2.0 - px * w * 0.6, (a.1 + b.1) / 2.0 - py * w * 0.6),
                (b.0 - px * w * 0.3, b.1 - py * w * 0.3),
                0.45,
                GLOW * 0.95,
                m,
            );
        });
    }
}

// ---- Muzzle effects ------------------------------------------------------------------------------------------------

/// The cartoon muzzle burst: a ragged white star with an ink edge, a smaller inner star and speed ticks.
fn flash(ink: &mut Ink, at: Pt, r: f32, rail: &Rail) {
    let outer = burst(at.0, at.1, r * 0.45, r, 9, 0.3, 0.85);
    ink.back(&outer, ink.line);
    ink.fill(&outer, GLOW);
    ink.stroke(&outer, ink.line * 0.55, INK);
    let inner = burst(at.0, at.1, r * 0.25, r * 0.55, 7, 0.9, 0.85);
    ink.fill(&inner, PAPER);
    ink.stroke(&inner, 0.45, INK);
    ink.fill(&circle(at.0, at.1, r * 0.18), GLOW);
    // Ticks flying forward-out from the muzzle (away from the gun).
    let (fx, fy) = (-rail.d.0, -rail.d.1);
    for (k, a) in [(-0.9f32, 1.15f32), (0.0, 1.3), (0.9, 1.1)] {
        let (c, s) = (k * 0.55_f32.cos(), k * 0.55_f32.sin());
        let dir = (fx * (1.0 - c.abs() * 0.3) - fy * s, fy * (1.0 - c.abs() * 0.3) + fx * s);
        let a0 = (at.0 + dir.0 * r * a, at.1 + dir.1 * r * a);
        let a1 = (at.0 + dir.0 * r * (a + 0.45), at.1 + dir.1 * r * (a + 0.45));
        ink.line(&[a0, a1], 0.7, INK);
    }
}

/// A small curl of smoke after the shot.
fn smoke(ink: &mut Ink, at: Pt, r: f32) {
    let puffs = [(0.0, 0.0, 1.0), (-0.8, -0.9, 0.8), (-1.2, -2.0, 0.6), (-0.6, -2.9, 0.4)];
    for (dx, dy, k) in puffs {
        let c = (at.0 + dx * r, at.1 + dy * r);
        let p = blob(&[
            (c.0 - r * k, c.1),
            (c.0 - r * k * 0.5, c.1 - r * k * 0.8),
            (c.0 + r * k * 0.6, c.1 - r * k * 0.7),
            (c.0 + r * k, c.1 + r * k * 0.1),
            (c.0 + r * k * 0.3, c.1 + r * k * 0.8),
            (c.0 - r * k * 0.6, c.1 + r * k * 0.6),
        ]);
        ink.fill(&p, PALE);
        ink.stroke(&p, 0.5, DARK);
    }
}

fn recoil(f: Phase) -> (f32, f32) {
    match f {
        Phase::Idle => (0.0, 0.0),
        Phase::Fire => (2.6, 2.2),
        Phase::Recover => (1.2, 1.0),
    }
}

// ---- Pistol --------------------------------------------------------------------------------------------------------

fn pistol(ink: &mut Ink, f: Phase) {
    let (back, lift) = recoil(f);
    let mut r = Rail::new((1.0, 0.52), 44.0, 0.3, back, lift * 1.6);
    r.vk = 1.3;
    let lw = ink.line;
    // Grip (mostly hidden by the hand), raked back.
    let grip = r.soft(&[(32.0, 5.5), (43.0, 5.5), (49.0, 19.0), (38.0, 19.5)], 2.0);
    ink.shape_with(&grip, WOOD_DARK, lw, |_, _| {});
    // Frame and trigger guard.
    let guard = r.soft(&[(22.0, 5.0), (33.0, 5.0), (33.5, 11.0), (26.5, 11.5), (23.0, 9.0)], 2.2);
    ink.shape_with(&guard, METAL, lw * 0.9, |ink, m| {
        ink.fill_in(&r.soft(&[(25.0, 6.4), (31.5, 6.4), (31.5, 9.6), (27.0, 9.8)], 1.4), INK, m);
    });
    let frame = r.soft(&[(14.0, 4.0), (40.0, 4.0), (40.0, 6.6), (16.0, 6.6)], 0.9);
    ink.shape_with(&frame, METAL, lw, |_, _| {});
    // Slide: the barrel's top line is v = 0.
    let slide = r.soft(&[(9.0, 0.0), (42.0, 0.0), (43.5, 4.7), (9.0, 4.7)], 1.3);
    ink.shape_with(&slide, METAL + 0.04, lw, |ink, m| {
        ink.fill_in(&r.soft(&[(9.0, 0.0), (43.0, 0.0), (43.0, 1.3), (9.0, 1.3)], 0.3), METAL_HI, m);
        ink.fill_in(&r.soft(&[(9.0, 3.3), (44.0, 3.3), (44.0, 5.0), (9.0, 5.0)], 0.3), SOOT, m);
        for i in 0..5 {
            let s = 33.0 + i as f32 * 1.8;
            r.line(ink, &[(s, 0.9), (s + 0.5, 3.9)], 0.5, INK);
        }
        ink.fill_in(&r.soft(&[(20.0, 1.0), (26.0, 1.0), (26.0, 2.7), (20.0, 2.7)], 0.4), INK, m);
        let a = r.p(12.0, 0.6);
        let b = r.p(38.0, 0.6);
        ink.curve_in(a, ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0 - 0.3), b, 0.6, PALE, m);
    });
    ink.shape_with(&r.soft(&[(8.3, 0.4), (10.0, 0.4), (10.0, 4.4), (8.3, 4.4)], 0.5), SOOT, lw * 0.7, |ink, m| {
        let c = r.p(9.1, 2.0);
        ink.fill_in(&circle(c.0, c.1, 0.8), INK, m);
    });
    ink.shape_with(&r.soft(&[(10.4, -1.0), (12.0, -1.0), (12.2, 0.2), (10.2, 0.2)], 0.4), METAL, lw * 0.6, |_, _| {});
    ink.shape_with(&r.soft(&[(38.5, -0.9), (41.5, -0.9), (41.8, 0.2), (38.3, 0.2)], 0.4), METAL, lw * 0.6, |_, _| {});
    ink.shape_with(&r.soft(&[(42.5, -0.5), (45.0, -1.5), (45.5, 1.0), (43.5, 2.6)], 0.7), METAL, lw * 0.7, |_, _| {});
    grip_hand(ink, &r, 33.0, 5.2, 0.42, true);
    match f {
        Phase::Fire => flash(ink, r.p(5.0, 2.4), 8.0, &r),
        Phase::Recover => smoke(ink, r.p(5.0, 1.0), 3.4),
        Phase::Idle => {}
    }
}

// ---- Long guns -----------------------------------------------------------------------------------------------------

/// The right hand closed round a pistol grip whose front edge starts at (`sf`, `top`) and rakes back by `rake` per
/// unit of v: the back of the fist behind the grip, three fingers wrapped round its front (seen on the near side), the
/// thumb along the side above them, the forearm leaving down to the lower right.
fn grip_hand(ink: &mut Ink, r: &Rail, sf: f32, top: f32, rake: f32, trigger_finger: bool) {
    let lw = ink.line;
    let front = |v: f32| sf + (v - top) * rake;
    let wrist = r.p(front(top + 8.0) + 9.5, top + 9.5);
    sleeve(ink, wrist, (wrist.0 + 13.0, wrist.1 + 30.0), 5.9 * r.vk, 1.6);
    let fist = r.soft(
        &[
            (front(top) + 0.5, top - 0.4),
            (front(top) + 9.0, top - 0.2),
            (front(top + 5.0) + 11.0, top + 5.0),
            (front(top + 12.0) + 8.5, top + 12.5),
            (front(top + 12.0) + 1.0, top + 12.8),
            (front(top + 2.0) - 1.0, top + 2.0),
        ],
        3.0,
    );
    ink.shape_with(&fist, SKIN, lw, |ink, m| {
        let a = r.p(front(top + 2.0) + 9.5, top + 3.0);
        let b = r.p(front(top + 10.0) + 7.5, top + 11.5);
        ink.curve_in(a, r.p(front(top + 6.0) + 10.5, top + 7.0), b, 1.6, SKIN_SHADE, m);
    });
    // Fingers wrap the grip's front: the top one is the index on the trigger (pistol) or the guard (long guns).
    let rows: &[f32] = if trigger_finger { &[6.6, 9.4] } else { &[3.4, 6.4, 9.4] };
    for &dv in rows {
        let v = top + dv;
        let a = r.p(front(v) - 2.0, v);
        let b = r.p(front(v) + 5.5, v + 0.3);
        let rad = 1.55 * r.k(front(v));
        let c = capsule(a, b, rad);
        ink.shape_with(&c, SKIN, lw * 0.8, |ink, m| {
            ink.curve_in(r.p(front(v) - 1.2, v - 0.8), r.p(front(v) + 1.0, v - 1.3), r.p(front(v) + 3.5, v - 1.0), 0.5, PAPER, m);
            ink.line(&[r.p(front(v) + 1.8, v - 1.1), r.p(front(v) + 2.2, v + 1.2)], 0.4, SKIN_SHADE - 0.2);
        });
    }
    if trigger_finger {
        // The index finger reaching forward into the trigger guard.
        let v = top + 2.6;
        let c = capsule(r.p(front(v) - 7.0, v + 0.4), r.p(front(v) + 4.0, v), 1.3 * r.k(front(v)));
        ink.shape_with(&c, SKIN, lw * 0.8, |ink, m| {
            ink.curve_in(r.p(front(v) - 6.0, v - 0.6), r.p(front(v) - 2.0, v - 1.0), r.p(front(v) + 2.0, v - 0.8), 0.45, PAPER, m);
        });
    }
    // Thumb along the side, pointing forward.
    let t = capsule(r.p(front(top) + 8.0, top - 0.4), r.p(front(top) - 3.0, top - 1.4), 1.35 * r.k(front(top)));
    ink.shape_with(&t, SKIN, lw * 0.8, |ink, m| {
        ink.curve_in(r.p(front(top) + 6.0, top - 1.6), r.p(front(top) + 2.0, top - 2.2), r.p(front(top) - 2.0, top - 2.1), 0.5, PAPER, m);
    });
}

/// The left hand holding the forend from below: palm and heel under it, four fingers curling up over its near side
/// (below the barrel's top line, so the aim stays clear), the forearm leaving down to the lower left.
fn support_hand(ink: &mut Ink, r: &Rail, s: f32, v: f32) {
    let lw = ink.line;
    let wrist = r.p(s + 3.5, v + 8.5);
    sleeve(ink, wrist, (wrist.0 - 9.0, wrist.1 + 30.0), 5.4 * r.vk, 1.5);
    let palm = r.soft(&[(s - 5.5, v - 0.5), (s + 6.5, v - 0.5), (s + 7.5, v + 4.5), (s + 3.5, v + 8.5), (s - 4.0, v + 6.5)], 3.0);
    ink.shape_with(&palm, SKIN, lw, |ink, m| {
        ink.curve_in(r.p(s + 6.0, v + 1.0), r.p(s + 6.5, v + 4.5), r.p(s + 2.5, v + 7.5), 1.5, SKIN_SHADE, m);
    });
    for i in 0..4 {
        let fs = s - 4.2 + i as f32 * 2.75;
        let c = capsule(r.p(fs + 0.3, v + 2.2), r.p(fs - 0.5, v - 3.6), 1.3 * r.k(fs));
        ink.shape_with(&c, SKIN, lw * 0.78, |ink, m| {
            ink.curve_in(r.p(fs - 0.6, v + 1.2), r.p(fs - 1.0, v - 1.2), r.p(fs - 1.0, v - 3.4), 0.45, PAPER, m);
        });
    }
}

/// The magazine of the lmg: long and curved forward.
fn lmg(ink: &mut Ink, f: Phase) {
    let (back, lift) = recoil(f);
    let mut r = Rail::new((3.0, 1.0), 72.0, 0.22, back, lift);
    r.vk = 1.2;
    lmg_gun(ink, &r);
    support_hand(ink, &r, 27.0, 6.2);
    grip_hand(ink, &r, 54.5, 6.0, 0.42, false);
    match f {
        Phase::Fire => flash(ink, r.p(6.5, 1.5), 9.0, &r),
        Phase::Recover => smoke(ink, r.p(6.5, 0.4), 3.6),
        Phase::Idle => {}
    }
}

/// The lmg alone along a rail (also lying as a pickup).
fn lmg_gun(ink: &mut Ink, r: &Rail) {
    let r = *r;
    let lw = ink.line;
    // Stock (wood) behind everything else.
    let stock = r.soft(&[(60.0, 0.5), (80.0, 1.5), (81.5, 11.5), (76.0, 11.0), (62.0, 7.0)], 2.2);
    ink.shape_with(&stock, WOOD, lw, |ink, m| {
        for (a, b, c) in [((63.0, 2.4), (70.0, 3.0), (79.0, 3.3)), ((64.0, 5.0), (71.0, 6.3), (79.5, 8.0))] {
            ink.curve_in(r.p(a.0, a.1), r.p(b.0, b.1), r.p(c.0, c.1), 0.45, WOOD_DARK, m);
        }
        ink.fill_in(&r.soft(&[(78.0, 0.0), (83.0, 0.0), (83.0, 13.0), (78.5, 13.0)], 0.5), DARK, m);
        let a = r.p(64.0, 1.4);
        let b = r.p(78.0, 2.2);
        ink.curve_in(a, ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0 - 0.3), b, 0.55, PALE, m);
    });
    // Magazine: hangs under the receiver, curving forward.
    let mag = r.soft(&[(42.0, 6.0), (49.0, 6.0), (47.5, 13.0), (44.0, 19.5), (38.0, 18.0), (40.5, 11.5)], 1.6);
    ink.shape_with(&mag, METAL, lw, |ink, m| {
        for v in [9.0f32, 12.0, 15.0] {
            r.line(ink, &[(41.0 - (v - 9.0) * 0.35, v), (47.0 - (v - 9.0) * 0.45, v)], 0.4, SOOT);
        }
        let a = r.p(42.5, 7.5);
        let b = r.p(39.0, 16.5);
        ink.curve_in(a, r.p(42.0, 12.5), b, 0.5, METAL_HI, m);
    });
    // Pistol grip, raked back.
    let grip = r.soft(&[(54.0, 5.5), (60.0, 5.5), (64.0, 15.0), (57.5, 15.5)], 1.6);
    ink.shape_with(&grip, WOOD_DARK, lw, |_, _| {});
    // Receiver with the rear sight block.
    let recv = r.soft(&[(36.0, -0.6), (61.0, -0.6), (62.0, 6.6), (35.0, 6.6)], 1.2);
    ink.shape_with(&recv, METAL, lw, |ink, m| {
        ink.fill_in(&r.soft(&[(35.0, -0.6), (62.0, -0.6), (62.0, 1.3), (35.0, 1.3)], 0.3), METAL_HI, m);
        ink.fill_in(&r.soft(&[(35.0, 4.8), (62.0, 4.8), (62.0, 7.0), (35.0, 7.0)], 0.3), SOOT, m);
        // Ejection port and the cocking handle.
        ink.fill_in(&r.soft(&[(44.0, 1.5), (51.0, 1.5), (51.0, 3.5), (44.0, 3.5)], 0.4), INK, m);
        r.line(ink, &[(55.0, 3.2), (58.5, 3.2)], 0.5, INK);
    });
    ink.shape_with(&r.soft(&[(39.5, -2.6), (44.0, -2.6), (44.5, -0.4), (39.0, -0.4)], 0.6), METAL, lw * 0.75, |_, _| {});
    // Trigger guard.
    ink.shape_with(&r.soft(&[(49.0, 6.0), (55.0, 6.0), (54.5, 9.5), (50.0, 9.0)], 1.4), METAL, lw * 0.75, |ink, m| {
        ink.fill_in(&r.soft(&[(50.3, 6.8), (53.8, 6.8), (53.5, 8.4), (50.7, 8.2)], 0.6), INK, m);
    });
    // Handguard with vent holes, gas tube on top.
    let hand = r.soft(&[(19.0, -0.4), (36.5, -0.4), (36.5, 5.8), (19.0, 5.0)], 1.5);
    ink.shape_with(&hand, METAL + 0.03, lw, |ink, m| {
        ink.fill_in(&r.soft(&[(18.0, -0.4), (37.0, -0.4), (37.0, 1.0), (18.0, 1.0)], 0.3), METAL_HI, m);
        for s in [22.0f32, 26.0, 30.0] {
            let c = r.p(s, 3.0);
            ink.fill_in(&oval(c.0, c.1, 1.0, 0.75), INK, m);
        }
    });
    // Barrel and hooded front sight.
    let barrel = r.soft(&[(10.0, 0.0), (19.5, 0.0), (19.5, 2.6), (10.0, 2.6)], 0.6);
    ink.shape_with(&barrel, METAL, lw * 0.85, |ink, m| {
        ink.fill_in(&r.soft(&[(10.0, 0.0), (19.5, 0.0), (19.5, 0.8), (10.0, 0.8)], 0.2), METAL_HI, m);
    });
    ink.shape_with(&r.soft(&[(11.0, -2.4), (14.6, -2.4), (14.8, 0.4), (10.8, 0.4)], 0.9), METAL, lw * 0.7, |_, _| {});
    ink.shape_with(&r.soft(&[(9.4, -0.2), (11.0, -0.2), (11.0, 2.9), (9.4, 2.9)], 0.4), SOOT, lw * 0.6, |_, _| {});
}

fn hmg(ink: &mut Ink, f: Phase) {
    let (back, lift) = recoil(f);
    let mut r = Rail::new((3.0, 1.0), 74.0, 0.22, back * 1.15, lift * 1.2);
    r.vk = 1.2;
    hmg_gun(ink, &r, 8);
    support_hand(ink, &r, 28.0, 6.0);
    grip_hand(ink, &r, 55.5, 6.0, 0.42, false);
    match f {
        Phase::Fire => flash(ink, r.p(5.5, 2.0), 10.5, &r),
        Phase::Recover => smoke(ink, r.p(5.5, 0.6), 4.0),
        Phase::Idle => {}
    }
}

/// The hmg alone along a rail (also lying as a pickup).
fn hmg_gun(ink: &mut Ink, r: &Rail, belt_rounds: usize) {
    let r = *r;
    let lw = ink.line;
    // Black stock, no wood.
    let stock = r.soft(&[(62.0, 0.0), (82.0, 1.0), (83.0, 10.0), (78.0, 10.5), (63.0, 6.5)], 2.0);
    ink.shape_with(&stock, SOOT + 0.04, lw, |ink, m| {
        let a = r.p(64.0, 1.2);
        let b = r.p(80.0, 2.0);
        ink.curve_in(a, ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0 - 0.3), b, 0.55, STEEL, m);
        r.line(ink, &[(79.5, 0.8), (80.5, 10.0)], 0.45, INK);
    });
    // Grip.
    let grip = r.soft(&[(55.0, 5.5), (61.0, 5.5), (65.0, 15.0), (58.5, 15.5)], 1.6);
    ink.shape_with(&grip, SOOT, lw, |_, _| {});
    // Receiver with the raised feed cover.
    let recv = r.soft(&[(40.0, -1.0), (63.0, -1.0), (64.0, 6.4), (39.0, 6.4)], 1.0);
    ink.shape_with(&recv, METAL, lw, |ink, m| {
        ink.fill_in(&r.soft(&[(39.0, 4.6), (64.0, 4.6), (64.0, 7.0), (39.0, 7.0)], 0.3), SOOT, m);
        r.line(ink, &[(41.0, 2.4), (62.0, 2.4)], 0.4, SOOT);
    });
    let cover = r.soft(&[(43.0, -3.4), (57.0, -3.0), (57.5, -0.6), (42.5, -0.6)], 1.0);
    ink.shape_with(&cover, METAL + 0.05, lw * 0.85, |ink, m| {
        let a = r.p(44.0, -2.6);
        let b = r.p(56.0, -2.3);
        ink.line(&[a, b], 0.55, METAL_HI);
        let _ = m;
    });
    // Trigger guard.
    ink.shape_with(&r.soft(&[(50.0, 6.0), (56.0, 6.0), (55.5, 9.5), (51.0, 9.0)], 1.4), METAL, lw * 0.75, |ink, m| {
        ink.fill_in(&r.soft(&[(51.3, 6.8), (54.8, 6.8), (54.5, 8.4), (51.7, 8.2)], 0.6), INK, m);
    });
    // Folded bipod under the jacket.
    r.line(ink, &[(18.0, 5.3), (35.0, 6.0)], 1.5, INK);
    r.line(ink, &[(18.0, 5.3), (35.0, 6.0)], 0.7, METAL);
    // Jacket with oval slots and a round hole.
    let jacket = r.soft(&[(14.5, -0.6), (40.5, -0.6), (40.5, 5.2), (14.5, 4.8)], 1.3);
    ink.shape_with(&jacket, METAL + 0.05, lw, |ink, m| {
        ink.fill_in(&r.soft(&[(14.0, -0.6), (41.0, -0.6), (41.0, 0.9), (14.0, 0.9)], 0.3), METAL_HI, m);
        ink.fill_in(&r.soft(&[(14.0, 3.6), (41.0, 3.6), (41.0, 5.6), (14.0, 5.6)], 0.3), SOOT + 0.06, m);
        for i in 0..6 {
            let c = r.p(17.5 + i as f32 * 3.6, 2.3);
            ink.fill_in(&oval(c.0, c.1, 1.15, 0.85), INK, m);
            ink.fill_in(&oval(c.0 - 0.3, c.1 - 0.25, 0.5, 0.3), SOOT + 0.1, m);
        }
        let c = r.p(38.0, 2.2);
        ink.fill_in(&circle(c.0, c.1, 0.8), INK, m);
    });
    // Sight post at the front of the jacket.
    ink.shape_with(&r.soft(&[(15.5, -3.2), (17.2, -3.2), (17.4, -0.4), (15.3, -0.4)], 0.5), METAL, lw * 0.65, |_, _| {});
    // Ringed booster and cone.
    let cone = r.soft(&[(9.0, -0.9), (14.8, -0.3), (14.8, 4.6), (9.0, 5.2)], 1.0);
    ink.shape_with(&cone, METAL, lw * 0.9, |ink, m| {
        for s in [11.0f32, 13.0] {
            r.line(ink, &[(s, -0.6), (s, 5.0)], 0.4, SOOT);
        }
        ink.fill_in(&r.soft(&[(9.0, -0.9), (14.8, -0.3), (14.8, 0.6), (9.0, 0.3)], 0.2), METAL_HI, m);
    });
    // Brass belt: separate rounds hanging on the near side from the feed tray, curving down out of the frame.
    let mut belt = Vec::new();
    for i in 0..belt_rounds {
        let t = i as f32;
        belt.push((45.5 - t * 0.9 + t * t * 0.08, 7.2 + t * 2.0));
    }
    for (i, &(s, v)) in belt.iter().enumerate() {
        // Link under, then the brass case, bullet tip forward.
        let link = r.soft(&[(s - 1.2, v - 1.0), (s + 2.8, v - 1.0), (s + 2.8, v + 1.0), (s - 1.2, v + 1.0)], 0.5);
        ink.fill(&link, SOOT);
        ink.stroke(&link, 0.45, INK);
        let case = capsule(r.p(s + 2.0, v), r.p(s - 1.4, v), 0.95 * r.k(s) * r.vk);
        ink.shape_with(&case, PALE, 0.55, |ink, m| {
            let a = r.p(s + 1.6, v - 0.45);
            let b = r.p(s - 1.0, v - 0.45);
            ink.line(&[a, b], 0.35, PAPER);
            let _ = m;
        });
        let tip = capsule(r.p(s - 1.6, v), r.p(s - 3.0, v), 0.62 * r.k(s) * r.vk);
        ink.fill(&tip, LIGHT - 0.1);
        ink.stroke(&tip, 0.4, INK);
        if i % 3 == 0 {
            let c = r.p(s + 0.5, v - 0.3);
            ink.dot(c.0, c.1, 0.3, GLOW * 0.95);
        }
    }
}

/// A long gun lying on the floor, side on, muzzle to the left: the lmg (`hmg` false) or the hmg in a frame of
/// `w` x `h` sprite pixels at `scale` texels per pixel.
pub fn lying_gun(hmg: bool, w: f32, h: f32, scale: f32) -> wolfs_game::image::RgbaImage {
    let mut ink = Ink::new(w, h, scale);
    // The gun is drawn at its first-person size and shrunk to fit: s from ~5 (hmg cone) or 9 to ~84, v -3.4 .. ~18.
    let (s0, s1, v0, v1) = if hmg { (8.5, 83.5, -3.6, 15.5) } else { (9.0, 82.0, -2.8, 20.0) };
    let k = ((w - 1.0) / (s1 - s0)).min((h - 0.8) / (v1 - v0));
    ink.line = 1.05 / k * 0.75;
    ink.place_scaled((0.5 + (w - 1.0 - (s1 - s0) * k) / 2.0, h - 0.4 - v1 * k), 0.0, k);
    let mut r = Rail::new((1.0, 0.0), 80.0, 0.0, -s0, 0.0);
    r.o = (0.0, 0.0);
    if hmg {
        hmg_gun(&mut ink, &r, 3);
    } else {
        lmg_gun(&mut ink, &r);
    }
    ink.unplace();
    ink.to_image()
}

// ---- Knife ---------------------------------------------------------------------------------------------------------

/// The trench knife in a fist, drawn in the fist's own frame: blade along -x, grip along +x, fist at the origin.
fn knife_in_hand(ink: &mut Ink) {
    let lw = ink.line;
    // Blade: a broad clip point with a fuller.
    let blade = soft(&[(-6.0, -2.3), (-24.0, -2.0), (-31.5, -0.4), (-24.0, 1.4), (-6.0, 2.4)], 0.9);
    ink.shape_with(&blade, PALE, lw, |ink, m| {
        ink.fill_in(&soft(&[(-6.0, 0.6), (-26.0, 0.5), (-31.5, -0.2), (-24.0, 2.0), (-6.0, 2.6)], 0.3), LIGHT, m);
        ink.line(&[(-8.0, -0.2), (-23.0, -0.3)], 0.55, MID);
        ink.curve_in((-9.0, -1.4), (-17.0, -1.6), (-27.0, -1.0), 0.7, GLOW * 0.95, m);
    });
    // Crossguard.
    ink.shape_with(&soft(&[(-6.8, -4.2), (-4.6, -4.2), (-4.6, 4.2), (-6.8, 4.2)], 0.8), METAL, lw * 0.9, |_, _| {});
    // Wooden grip with rings, pommel cap.
    ink.shape_with(&soft(&[(-4.8, -2.4), (9.5, -2.6), (9.5, 2.6), (-4.8, 2.4)], 1.0), WOOD, lw, |ink, m| {
        for x in [-1.0f32, 2.5, 6.0] {
            ink.line(&[(x, -2.6), (x + 0.6, 2.6)], 0.45, WOOD_DARK);
        }
        let _ = m;
    });
    ink.shape_with(&circle(10.6, 0.0, 2.3), METAL, lw * 0.9, |ink, m| {
        ink.curve_in((9.4, -1.0), (10.4, -1.8), (11.6, -1.2), 0.45, METAL_HI, m);
    });
    // The fist round the grip: knuckles towards the viewer, thumb on top.
    let palm = [(-3.0, -4.0), (6.5, -4.6), (9.0, 1.0), (7.0, 6.5), (-1.5, 6.8), (-4.5, 1.5)];
    fist(ink, &palm, (-3.4, -2.7), (-2.0, 5.6), 4, 2.25, Some(((5.5, -4.4), (-2.0, -3.6))));
}

fn knife(ink: &mut Ink, f: Phase) {
    // The fist's position, the blade's direction (degrees, 0 = blade pointing right... the blade lies along -x, so
    // the angle turns it) and the wrist's way out of the frame.
    let (fist_at, deg, sleeve_to): (Pt, f32, Pt) = match f {
        Phase::Idle => ((120.0, 36.0), 30.0, (146.0, 66.0)),
        Phase::Recover => ((107.0, 32.0), 13.0, (140.0, 66.0)),
        Phase::Fire => ((94.0, 29.0), -6.0, (130.0, 64.0)),
    };
    // Slash trail sweeping in from the upper right to the blade: pale streaks with ink edges, so they read on dark
    // walls as well as light ones.
    if f == Phase::Fire {
        for (k, w) in [(0.0f32, 1.4f32), (4.0, 1.0), (8.0, 0.6)] {
            let (a, c, b) = ((150.0 - k, 6.0 + k * 0.5), (116.0 - k, 6.0 + k * 0.9), (64.0 + k * 0.6, 25.0 + k * 0.35));
            ink.curve(a, c, b, w + 0.8, INK);
            ink.curve(a, c, b, w, PALE);
        }
    }
    let rad = deg.to_radians();
    let back = (rad.cos(), rad.sin());
    let wrist = (fist_at.0 + back.0 * 11.0, fist_at.1 + back.1 * 11.0 + 3.0);
    sleeve(ink, wrist, sleeve_to, 7.6, 1.45);
    ink.place_scaled(fist_at, deg, 1.32);
    knife_in_hand(ink);
    ink.unplace();
}
