//! The first-person weapons: knife, pistol, lmg (after the MP 44) and hmg (after the MG 42), in the hero's hands.
//!
//! The frame is the renderer's weapon box (WEAPON_PX sprite pixels at the lower right of the view, drawn 2x); the
//! crosshair is WEAPON_AIM inside it. Every weapon is seen from behind and a little above, the way the hero holds it:
//! the gun's rear is near the eye at the lower right and its barrel runs away from the eye, straight ahead, so in
//! perspective it shrinks into the screen towards the crosshair (see `view3d`). The hands are the hero's own: chunky
//! bare cartoon hands in the leather jacket's sleeve with its knitted cuff.

use super::ink::*;
use super::view3d::*;
use wolfs_render::sprites::{WEAPON_AIM, WEAPON_PX, WeaponFrame};
use wolfs_sim::sim::WeaponId;

/// Texels per sprite pixel for the weapon frames (672 x 448 per frame; they have their own atlas image).
pub const WEAPON_SCALE: f32 = 7.0;

/// The crosshair in frame sprite pixels.
pub const AIM: Pt = WEAPON_AIM;

/// The eye: sprite pixels per unit at depth 1.
const EYE: Eye = Eye { aim: AIM, f: 150.0 };

const SKIN: f32 = PALE;
const SKIN_SHADE: f32 = LIGHT - 0.02;
const SKIN_DEEP: f32 = MID + 0.08;
const SLEEVE: f32 = SOOT + 0.05;
const CUFF: f32 = MID + 0.04;
const WOOD: f32 = MID + 0.02;
const WOOD_DARK: f32 = DARK + 0.04;
const METAL: f32 = DARK + 0.02;
const BLACK: f32 = SOOT;
const BRASS: f32 = MID + 0.1;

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

/// One weapon frame, WEAPON_PX sprite pixels at WEAPON_SCALE texels per pixel.
pub fn draw(id: WeaponId, frame: WeaponFrame) -> wolfs_game::image::RgbaImage {
    let mut ink = Ink::new(WEAPON_PX.0, WEAPON_PX.1, WEAPON_SCALE);
    ink.line = 1.0;
    let f = Phase::from(frame);
    match id {
        WeaponId::Knife => knife(&mut ink, f),
        WeaponId::Pistol => pistol(&mut ink, f),
        WeaponId::Lmg => lmg(&mut ink, f),
        WeaponId::Hmg => hmg(&mut ink, f),
    }
    ink.to_image()
}

/// Kick of a shot: (units the gun comes back towards the eye, degrees the muzzle climbs, units it drops).
fn kick(f: Phase, k: f32) -> (f32, f32, f32) {
    match f {
        Phase::Idle => (0.0, 0.0, 0.0),
        Phase::Fire => (2.8 * k, 7.0 * k, 0.45 * k),
        Phase::Recover => (1.2 * k, 2.8 * k, 0.2 * k),
    }
}

fn gun_at(o: V3, ahead: f32, f: Phase, k: f32, roll: f32) -> Gun {
    let (back, climb, drop) = kick(f, k);
    Gun::aimed(EYE, [o[0], o[1] + drop, o[2] - back], ahead, climb, roll)
}

// ---- Small 2D helpers -----------------------------------------------------------------------------------------------

fn lerp(a: Pt, b: Pt, t: f32) -> Pt {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

fn off(p: Pt, d: Pt, k: f32) -> Pt {
    (p.0 + d.0 * k, p.1 + d.1 * k)
}

fn unit(a: Pt, b: Pt) -> Pt {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = (dx * dx + dy * dy).sqrt().max(1e-5);
    (dx / l, dy / l)
}

/// A tapered sausage from `a` (radius `ra`) to `b` (radius `rb`): fingers, thumbs, forearms.
fn taper(a: Pt, b: Pt, ra: f32, rb: f32) -> tiny_skia::Path {
    let u = unit(a, b);
    let n = (-u.1, u.0);
    blob(&[
        off(a, n, ra),
        off(lerp(a, b, 0.5), n, (ra + rb) * 0.52),
        off(b, n, rb),
        off(b, u, rb * 1.25),
        off(b, n, -rb),
        off(lerp(a, b, 0.5), n, -(ra + rb) * 0.52),
        off(a, n, -ra),
        off(a, u, -ra * 1.1),
    ])
}

/// An inked shape with a shadow on its lower right and a white gleam on its upper left.
fn fleshy(ink: &mut Ink, p: &tiny_skia::Path, c: Pt, rx: f32, ry: f32, lw: f32) {
    ink.shape_with(p, SKIN, lw, |ink, m| {
        ink.fill_in(&oval(c.0 + rx * 0.45, c.1 + ry * 0.5, rx * 0.95, ry * 0.8), SKIN_SHADE, m);
        ink.curve_in(
            (c.0 - rx * 0.75, c.1 - ry * 0.05),
            (c.0 - rx * 0.65, c.1 - ry * 0.75),
            (c.0 + rx * 0.05, c.1 - ry * 0.78),
            lw * 0.5,
            GLOW * 0.95,
            m,
        );
    });
}

// ---- Sleeve and hands ----------------------------------------------------------------------------------------------

/// The leather sleeve from the wrist out past the frame edge towards `exit`, with the knitted cuff at the wrist.
fn sleeve(ink: &mut Ink, wrist: Pt, exit: Pt, half: f32) {
    let u = unit(wrist, exit);
    let n = (-u.1, u.0);
    let lw = ink.line;
    let cuff_len = half * 1.15;
    let c1 = off(wrist, u, cuff_len);
    let far = half * 1.75;
    let arm = soft(&[off(c1, n, half * 1.05), off(exit, n, far), off(exit, n, -far), off(c1, n, -half * 1.05)], half * 0.5);
    ink.shape_with(&arm, SLEEVE, lw * 1.1, |ink, m| {
        // Leather folds and a soft gleam along the lit edge.
        for (t, k) in [(0.28f32, 0.6f32), (0.5, 0.75), (0.74, 0.55)] {
            let a = off(lerp(c1, exit, t), n, half * 0.9);
            let b = off(lerp(c1, exit, t + 0.06), n, -half * k);
            ink.curve_in(a, off(lerp(a, b, 0.5), u, half * 0.35), b, lw * 0.55, INK, m);
        }
        let g0 = off(lerp(c1, exit, 0.08), n, half * 0.7);
        let g1 = off(lerp(c1, exit, 0.7), n, far * 0.72);
        ink.curve_in(g0, off(lerp(g0, g1, 0.5), n, half * 0.1), g1, lw * 0.9, MID, m);
    });
    // Knitted cuff: a fat ribbed band.
    let cuff = soft(&[off(wrist, n, half), off(c1, n, half * 1.12), off(c1, n, -half * 1.12), off(wrist, n, -half)], half * 0.35);
    ink.shape_with(&cuff, CUFF, lw, |ink, m| {
        for i in 1..7 {
            let t = i as f32 / 7.0 * 2.0 - 1.0;
            ink.line(&[off(wrist, n, half * t), off(c1, n, half * 1.12 * t)], lw * 0.4, DARK);
        }
        ink.curve_in(off(wrist, n, half * 0.8), off(lerp(wrist, c1, 0.5), n, half), off(c1, n, half * 0.9), lw * 0.5, PALE, m);
        let _ = m;
    });
}

/// The right fist closed round a grip, seen from behind and a little to the left: `c` is the top of the grip just
/// under the gun (k = sprite pixels per hand unit). The back of the hand bulges behind and right of the grip, three
/// curled fingers wrap its front with their knuckles on the near side, the trigger finger reaches to `trigger` (if
/// any), the thumb lies forward along the gun's near side to `thumb_tip`, and the wrist leaves to the lower right.
fn grip_fist(ink: &mut Ink, c: Pt, k: f32, thumb_tip: Pt, trigger: Option<Pt>, tilt: f32) {
    let lw = ink.line;
    let rot = |p: Pt| {
        let (s, co) = tilt.sin_cos();
        (c.0 + (p.0 * co - p.1 * s) * k, c.1 + (p.0 * s + p.1 * co) * k)
    };
    // Wrist and sleeve first (behind the hand), out to the lower right corner.
    let wrist = rot((1.55, 2.1));
    sleeve(ink, wrist, (wrist.0 + 12.0 * k, wrist.1 + 20.0 * k), 1.45 * k);
    // The back of the hand: a puffy mitt behind the grip, turned a little towards the eye.
    let back = [
        rot((-0.35, -0.85)),
        rot((1.0, -1.05)),
        rot((2.25, -0.35)),
        rot((2.45, 1.0)),
        rot((1.9, 2.25)),
        rot((0.5, 2.35)),
        rot((-0.3, 1.4)),
    ];
    let hand = blob(&back);
    let hc = rot((1.2, 0.7));
    ink.shape_with(&hand, SKIN, lw * 1.15, |ink, m| {
        ink.fill_in(&oval(hc.0 + 0.7 * k, hc.1 + 0.9 * k, 1.3 * k, 1.1 * k), SKIN_SHADE, m);
        ink.curve_in(rot((0.2, -0.6)), rot((1.1, -0.95)), rot((2.0, -0.3)), lw * 0.85, GLOW * 0.95, m);
        // Two tendons running down to the wrist.
        for (a, b) in [((0.9, -0.4), (1.4, 1.6)), ((1.6, -0.2), (1.9, 1.4))] {
            ink.curve_in(rot(a), lerp(rot(a), rot(b), 0.5), rot(b), lw * 0.32, SKIN_DEEP, m);
        }
    });
    // The trigger finger, reaching forward into the guard.
    if let Some(t) = trigger {
        let base = rot((-0.2, -0.3));
        let ut = unit(base, t);
        let t = off(base, ut, ((t.0 - base.0).hypot(t.1 - base.1)).min(2.0 * k));
        let p = taper(base, t, 0.44 * k, 0.38 * k);
        ink.shape_with(&p, SKIN, lw * 0.85, |ink, m| {
            ink.fill_in(&oval(lerp(base, t, 0.5).0, lerp(base, t, 0.5).1 + 0.3 * k, 1.0 * k, 0.35 * k), SKIN_SHADE, m);
        });
    }
    // Three fingers curled round the grip's front, knuckles on the near side: fat stacked sausages with creases.
    for (i, y) in [(2usize, 1.6f32), (1, 0.95), (0, 0.3)] {
        let r = 0.5 - i as f32 * 0.04;
        let a = rot((0.25, y - 0.05));
        let b = rot((-0.7 + i as f32 * 0.1, y + 0.1));
        let p = taper(a, b, r * k, r * k);
        ink.shape_with(&p, SKIN, lw * 0.95, |ink, m| {
            let mid = lerp(a, b, 0.5);
            ink.fill_in(&oval(mid.0, mid.1 + r * 0.55 * k, 1.0 * k, r * 0.5 * k), SKIN_SHADE, m);
            let j = lerp(a, b, 0.55);
            ink.curve_in(off(j, (0.0, -1.0), r * 0.8 * k), off(j, (-1.0, 0.0), r * 0.3 * k), off(j, (0.0, 1.0), r * 0.75 * k), lw * 0.4, INK, m);
            ink.curve_in(off(a, (0.0, -1.0), r * 0.5 * k), lerp(a, b, 0.4), off(b, (0.0, -1.0), r * 0.5 * k), lw * 0.4, PAPER, m);
        });
        // The knuckle bump where the finger turns round the grip.
        let kn = off(b, (-1.0, 0.0), r * 0.2 * k);
        ink.curve(off(kn, (0.0, -1.0), r * 0.7 * k), off(kn, (-1.0, 0.0), r * 0.9 * k), off(kn, (0.0, 1.0), r * 0.7 * k), lw * 0.5, INK);
    }
    // The thumb: from the web of the hand forward along the gun's near side.
    let tb = rot((-0.1, -0.55));
    let u = unit(tb, thumb_tip);
    // A cartoon thumb is short and stout: at most 1.9 hand units long.
    let len = ((thumb_tip.0 - tb.0).hypot(thumb_tip.1 - tb.1)).min(1.9 * k);
    let tt = off(tb, u, len);
    let p = taper(tb, tt, 0.5 * k, 0.42 * k);
    ink.shape_with(&p, SKIN, lw * 1.0, |ink, m| {
        let mid = lerp(tb, tt, 0.5);
        ink.fill_in(&oval(mid.0, mid.1 + 0.35 * k, 1.6 * k, 0.32 * k), SKIN_SHADE, m);
        ink.curve_in(off(tb, (u.1, -u.0), 0.25 * k), lerp(tb, tt, 0.5), off(tt, (u.1, -u.0), 0.22 * k), lw * 0.45, GLOW * 0.95, m);
    });
    let j = lerp(tb, tt, 0.6);
    ink.curve(off(j, (-u.1, u.0), 0.4 * k), off(j, u, 0.22 * k), off(j, (-u.1, u.0), -0.38 * k), lw * 0.4, INK);
}

/// The left hand under a forend at `c`, seen from behind and below: the palm cupping it and four short fingertips
/// curling up round its near side, the forearm dropping to the bottom edge.
fn support_fist(ink: &mut Ink, c: Pt, k: f32) {
    let lw = ink.line;
    let wrist = (c.0 + 0.5 * k, c.1 + 1.6 * k);
    sleeve(ink, wrist, (wrist.0 - 1.0 * k, wrist.1 + 18.0 * k), 1.2 * k);
    let palm = blob(&[
        (c.0 - 1.5 * k, c.1 - 0.2 * k),
        (c.0 - 0.1 * k, c.1 - 0.6 * k),
        (c.0 + 1.5 * k, c.1 - 0.3 * k),
        (c.0 + 1.7 * k, c.1 + 0.9 * k),
        (c.0 + 0.5 * k, c.1 + 1.8 * k),
        (c.0 - 1.1 * k, c.1 + 1.2 * k),
    ]);
    fleshy(ink, &palm, (c.0, c.1 + 0.4 * k), 1.5 * k, 1.1 * k, lw);
    // Fingertips curling up over the forend's near side, smallest at the back.
    for i in 0..4 {
        let t = i as f32 / 3.0;
        let base = (c.0 - 1.3 * k + t * 2.3 * k, c.1 - 0.35 * k);
        let tip = (base.0 - 0.45 * k, base.1 - 0.95 * k);
        let r = (0.42 - t * 0.05) * k;
        let p = taper(base, tip, r, r * 0.95);
        ink.shape_with(&p, SKIN, lw * 0.85, |ink, m| {
            ink.fill_in(&oval(base.0 + r * 0.4, base.1 + r * 0.2, r, r * 0.8), SKIN_SHADE, m);
            ink.curve_in(off(tip, (1.0, 0.0), r * 0.6), off(tip, (0.0, 1.0), r * 0.35), off(tip, (-1.0, 0.0), r * 0.6), lw * 0.35, INK, m);
        });
    }
}

// ---- Muzzle effects ------------------------------------------------------------------------------------------------

/// The cartoon muzzle burst at `at`, flying away along `dir` (into the screen): a ragged white star with an ink edge,
/// an inner star, and speed ticks.
fn flash(ink: &mut Ink, at: Pt, r: f32, dir: Pt) {
    let lw = ink.line;
    let outer = burst(at.0, at.1, r * 0.42, r, 9, 0.4, 0.82);
    ink.back(&outer, lw);
    ink.fill(&outer, GLOW);
    ink.stroke(&outer, lw * 0.55, INK);
    let inner = burst(at.0, at.1, r * 0.22, r * 0.55, 6, 1.0, 0.82);
    ink.fill(&inner, PAPER);
    ink.stroke(&inner, lw * 0.4, INK);
    ink.fill(&circle(at.0, at.1, r * 0.17), GLOW);
    let n = (-dir.1, dir.0);
    for (side, len) in [(-0.7f32, 0.5f32), (0.0, 0.65), (0.7, 0.45)] {
        let d = unit((0.0, 0.0), (dir.0 + n.0 * side, dir.1 + n.1 * side));
        ink.line(&[off(at, d, r * 1.15), off(at, d, r * (1.15 + len))], lw * 0.7, INK);
    }
}

/// A small curl of smoke rising from `at`.
fn smoke(ink: &mut Ink, at: Pt, r: f32) {
    let lw = ink.line;
    for (dx, dy, k) in [(0.0, 0.0, 1.0), (-0.7, -1.0, 0.8), (-0.2, -2.0, 0.62), (0.5, -2.8, 0.42)] {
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
        ink.stroke(&p, lw * 0.5, DARK);
    }
}

/// The direction on screen from the gun's rear towards its muzzle.
fn muzzle_dir(g: &Gun, s: f32) -> Pt {
    unit(g.p(0.0, 0.0, 0.0), g.p(s, 0.0, 0.0))
}

fn left_face(g: &Gun, n: V3) -> bool {
    dot(n, mul(g.r, -1.0)) > 0.6
}

fn top_face(g: &Gun, n: V3) -> bool {
    dot(n, mul(g.d, -1.0)) > 0.6
}

fn back_face(g: &Gun, n: V3) -> bool {
    dot(n, mul(g.u, -1.0)) > 0.6
}

// ---- Pistol --------------------------------------------------------------------------------------------------------

/// The service semi-automatic held out front at the lower right: slide on top (its back face with the hammer and
/// rear sight towards the eye), the fist round the grip below.
fn pistol(ink: &mut Ink, f: Phase) {
    let g = gun_at([6.4, 1.95, 20.0], 55.0, f, 1.0, 4.0);
    let slide_back = match f {
        Phase::Fire => 1.6,
        Phase::Recover => 0.7,
        Phase::Idle => 0.0,
    };
    let lw = ink.line;
    // Barrel showing ahead of a slide that has run back.
    if slide_back > 0.0 {
        Solid::gun_prism(&g, 15.0, 17.2, 0.0, -0.35, 0.55, 0.5, 8).draw(ink, &EYE, METAL - 0.04, 0.4);
    }
    // Frame and trigger guard below the slide.
    Solid::gun_box(&g, 1.2, 12.5, -1.0, 1.0, 0.45, 1.55, 0.9).draw(ink, &EYE, METAL, 0.6);
    let guard: Vec<Pt> = [(6.2, 1.5), (6.0, 3.0), (8.2, 3.4), (10.3, 2.2), (10.6, 1.5)]
        .iter()
        .map(|&(s, y)| g.p(s, -0.8, y))
        .collect();
    ink.line(&guard, lw * 1.6, INK);
    ink.line(&guard, lw * 0.7, METAL + 0.1);
    // Grip, raked back under the rear (mostly inside the fist).
    let grip = Solid {
        v: [(1.0, 1.5), (5.0, 1.5), (2.8, 8.5), (-1.2, 8.5)]
            .iter()
            .flat_map(|&(s, y)| [g.at(s, -1.05, y), g.at(s, 1.05, y)])
            .collect(),
        faces: vec![vec![0, 2, 4, 6], vec![1, 3, 5, 7], vec![0, 1, 3, 2], vec![2, 3, 5, 4], vec![4, 5, 7, 6], vec![6, 7, 1, 0]],
    };
    grip.draw(ink, &EYE, WOOD_DARK, 0.8);
    // The slide: a chunky block, its back face and near side towards the eye.
    let slide = Solid::gun_box(&g, -slide_back, 16.5 - slide_back, -1.2, 1.2, -1.95, 0.45, 0.86);
    slide.draw_with(ink, &EYE, METAL + 0.03, 0.7, |ink, q, n| {
        if left_face(&g, n) {
            // Grip serrations at the rear of the near side, and the ejection port's shadow.
            for i in 0..5 {
                let w = 0.05 + i as f32 * 0.045;
                ink.line(&[on_quad(q, 0.15, w), on_quad(q, 0.85, w)], lw * 0.35, INK);
            }
        } else if top_face(&g, n) {
            // A gleam down the top: the slide's lit edge.
            ink.line(&[on_quad(q, 0.25, 0.05), on_quad(q, 0.25, 0.95)], lw * 0.55, PALE);
        }
    });
    // Rear sight with its notch, front sight blade, hammer spur.
    let rs = Solid::gun_box(&g, 0.2 - slide_back, 1.0 - slide_back, -0.95, 0.95, -2.55, -1.95, 1.0);
    rs.draw(ink, &EYE, METAL, 0.3);
    let notch = [g.p(0.15 - slide_back, -0.22, -2.6), g.p(0.15 - slide_back, 0.22, -2.6), g.p(0.15 - slide_back, 0.22, -2.0), g.p(0.15 - slide_back, -0.22, -2.0)];
    ink.fill(&poly(&notch), INK);
    Solid::gun_box(&g, 15.3 - slide_back, 16.1 - slide_back, -0.2, 0.2, -2.55, -1.95, 1.0).draw(ink, &EYE, METAL, 0.2);
    Solid::gun_box(&g, -0.7 - slide_back * 0.4, -slide_back * 0.4, -0.35, 0.35, -1.55, -0.6, 1.0).draw(ink, &EYE, METAL - 0.04, 0.3);
    // The fist round the grip.
    let hc = g.p(1.6, 0.0, 1.7);
    let k = g.k(1.6, 0.0, 1.7) * 1.15;
    let thumb = g.p(5.6, -1.25, 0.75);
    grip_fist(ink, hc, k, thumb, Some(g.p(7.0, -0.9, 1.9)), 0.1);
    let tip = g.p(17.4 - slide_back * 0.2, 0.0, -0.4);
    match f {
        Phase::Fire => flash(ink, tip, 7.5, muzzle_dir(&g, 17.0)),
        Phase::Recover => smoke(ink, (tip.0 + 1.0, tip.1 - 1.0), 2.6),
        Phase::Idle => {}
    }
}

// ---- Long guns -----------------------------------------------------------------------------------------------------

/// The lmg after the MP 44: receiver with its rear sight block, the handguard with vent holes, the gas tube over the
/// barrel, the hooded front sight, the long curved magazine, the raked grip and the wooden stock towards the eye.
fn lmg(ink: &mut Ink, f: Phase) {
    let g = gun_at([8.5, 2.6, 16.0], 60.0, f, 0.8, 2.0);
    let lw = ink.line;
    // Far end first: barrel, gas tube, front sight.
    Solid::gun_prism(&g, 20.0, 29.5, 0.0, 0.0, 0.42, 0.36, 10).draw(ink, &EYE, METAL - 0.02, 0.3);
    Solid::gun_prism(&g, 15.0, 25.5, 0.0, -0.95, 0.36, 0.3, 8).draw(ink, &EYE, METAL, 0.25);
    let hood = Solid::gun_box(&g, 27.4, 28.6, -0.55, 0.55, -1.6, -0.25, 1.0);
    hood.draw_with(ink, &EYE, METAL, 0.35, |ink, q, n| {
        if back_face(&g, n) {
            let c = on_quad(q, 0.5, 0.5);
            ink.fill(&circle(c.0, c.1, g.k(27.4, 0.0, -0.9) * 0.28), INK);
        }
    });
    // Handguard with vent holes.
    Solid::gun_prism(&g, 13.0, 20.5, 0.0, 0.1, 1.05, 0.95, 10).draw_with(ink, &EYE, METAL + 0.04, 0.6, |ink, q, n| {
        if left_face(&g, n) || top_face(&g, n) {
            for i in 0..3 {
                let c = on_quad(q, 0.35 + i as f32 * 0.2, 0.5);
                let r = g.k(16.0, 0.0, 0.0) * 0.22;
                ink.fill(&oval(c.0, c.1, r * 1.3, r), INK);
            }
        }
    });
    // The left hand under the handguard.
    support_fist(ink, g.p(16.0, -0.2, 1.9), g.k(16.0, 0.0, 1.9) * 1.05);
    // The long curved magazine below the receiver, raking forward as it drops.
    let mag_pts = [(7.5, 1.5), (10.2, 1.5), (12.4, 8.5), (9.4, 8.9)];
    let mag = Solid {
        v: mag_pts.iter().flat_map(|&(s, y)| [g.at(s, -0.55, y), g.at(s, 0.55, y)]).collect(),
        faces: vec![vec![0, 2, 4, 6], vec![1, 3, 5, 7], vec![0, 1, 3, 2], vec![2, 3, 5, 4], vec![4, 5, 7, 6], vec![6, 7, 1, 0]],
    };
    mag.draw_with(ink, &EYE, METAL - 0.02, 1.0, |ink, q, n| {
        if left_face(&g, n) {
            for w in [0.3f32, 0.6] {
                ink.line(&[on_quad(q, 0.12, w), on_quad(q, 0.88, w)], lw * 0.35, INK);
            }
        }
    });
    // Receiver, with a top highlight and the cocking handle on the near side.
    Solid::gun_box(&g, 0.0, 13.5, -1.25, 1.25, -1.3, 1.6, 0.92).draw_with(ink, &EYE, METAL + 0.02, 0.9, |ink, q, n| {
        if top_face(&g, n) {
            ink.line(&[on_quad(q, 0.3, 0.08), on_quad(q, 0.3, 0.92)], lw * 0.55, PALE);
        } else if left_face(&g, n) {
            ink.line(&[on_quad(q, 0.62, 0.55), on_quad(q, 0.62, 0.85)], lw * 0.9, BLACK);
        }
    });
    let handle = [g.p(9.5, -1.3, -0.4), g.p(9.5, -2.5, -0.5)];
    ink.line(&handle, lw * 2.2, INK);
    ink.line(&handle, lw * 0.9, METAL + 0.15);
    // Rear sight block on top.
    Solid::gun_box(&g, 2.0, 4.6, -0.75, 0.75, -2.1, -1.3, 1.0).draw_with(ink, &EYE, METAL, 0.35, |ink, q, n| {
        if back_face(&g, n) {
            let c = on_quad(q, 0.5, 0.25);
            ink.fill(&oval(c.0, c.1, g.k(2.0, 0.0, 0.0) * 0.22, g.k(2.0, 0.0, 0.0) * 0.18), INK);
        }
    });
    // Wooden stock towards the eye and down out of the frame.
    let stock = Solid {
        v: [(0.3, -1.0, 1.4), (-6.0, -0.4, 3.9)]
            .iter()
            .flat_map(|&(s, y0, y1)| [g.at(s, -1.05, y0), g.at(s, 1.05, y0), g.at(s, 1.05, y1), g.at(s, -1.05, y1)])
            .collect(),
        faces: vec![vec![0, 1, 2, 3], vec![4, 5, 6, 7], vec![0, 1, 5, 4], vec![1, 2, 6, 5], vec![2, 3, 7, 6], vec![3, 0, 4, 7]],
    };
    stock.draw_with(ink, &EYE, WOOD, 1.2, |ink, q, n| {
        if left_face(&g, n) {
            for w in [0.35f32, 0.65] {
                ink.curve(on_quad(q, 0.3, w), on_quad(q, 0.45, w + 0.08), on_quad(q, 0.7, w), lw * 0.4, WOOD_DARK - 0.1);
            }
        }
    });
    // Grip and the fist round it.
    long_grip(ink, &g);
    let tip = g.p(30.2, 0.0, 0.0);
    match f {
        Phase::Fire => flash(ink, tip, 7.0, muzzle_dir(&g, 29.0)),
        Phase::Recover => smoke(ink, (tip.0 + 1.0, tip.1 - 1.0), 2.4),
        Phase::Idle => {}
    }
}

/// The raked pistol grip under a long gun's receiver and the right fist round it.
fn long_grip(ink: &mut Ink, g: &Gun) {
    let grip = Solid {
        v: [(3.2, 1.5), (6.0, 1.5), (4.4, 7.0), (1.4, 7.0)]
            .iter()
            .flat_map(|&(s, y)| [g.at(s, -0.9, y), g.at(s, 0.9, y)])
            .collect(),
        faces: vec![vec![0, 2, 4, 6], vec![1, 3, 5, 7], vec![0, 1, 3, 2], vec![2, 3, 5, 4], vec![4, 5, 7, 6], vec![6, 7, 1, 0]],
    };
    grip.draw(ink, &EYE, BLACK + 0.06, 0.8);
    let guard: Vec<Pt> = [(6.0, 1.5), (6.3, 2.8), (8.4, 3.0), (9.6, 1.6)].iter().map(|&(s, y)| g.p(s, -0.7, y)).collect();
    ink.line(&guard, ink.line * 1.5, INK);
    ink.line(&guard, ink.line * 0.6, METAL + 0.1);
    let hc = g.p(3.6, 0.0, 2.2);
    let k = g.k(3.6, 0.0, 2.2) * 1.1;
    grip_fist(ink, hc, k, g.p(7.6, -1.35, 0.9), Some(g.p(8.0, -0.8, 2.0)), 0.15);
}

/// The hmg after the MG 42: the slotted jacket with its booster cone, the folded bipod, the raised feed cover, the
/// brass belt hanging on the near side, the black stock towards the eye.
fn hmg(ink: &mut Ink, f: Phase) {
    let g = gun_at([8.7, 2.5, 16.0], 65.0, f, 0.9, 2.0);
    let lw = ink.line;
    // Muzzle booster cone, far end.
    Solid::gun_prism(&g, 30.0, 33.2, 0.0, 0.0, 0.95, 0.55, 10).draw_with(ink, &EYE, METAL - 0.04, 0.35, |ink, q, n| {
        if left_face(&g, n) {
            ink.line(&[on_quad(q, 0.5, 0.0), on_quad(q, 0.5, 1.0)], lw * 0.3, INK);
        }
    });
    // Folded bipod along the jacket's underside.
    for x in [-0.55f32, 0.45] {
        let a = g.p(12.5, x, 1.5);
        let b = g.p(26.5, x, 1.6);
        ink.line(&[a, b], lw * 1.8, INK);
        ink.line(&[a, b], lw * 0.7, METAL + 0.1);
    }
    // Barrel jacket: slots and a round hole on the faces we see.
    Solid::gun_prism(&g, 8.5, 30.2, 0.0, 0.0, 1.45, 1.3, 10).draw_with(ink, &EYE, METAL + 0.03, 0.5, |ink, q, n| {
        if left_face(&g, n) || top_face(&g, n) {
            for i in 0..6 {
                let t = 0.12 + i as f32 * 0.13;
                let c = on_quad(q, 0.5, t);
                let s = 8.5 + t * 21.7;
                let r = g.k(s, 0.0, 0.0) * 0.26;
                ink.fill(&oval(c.0, c.1, r * 1.5, r), INK);
            }
            let c = on_quad(q, 0.5, 0.92);
            ink.fill(&circle(c.0, c.1, g.k(28.0, 0.0, 0.0) * 0.25), INK);
        }
    });
    // Support hand on the jacket's underside near the receiver.
    support_fist(ink, g.p(17.0, -0.4, 2.3), g.k(17.0, 0.0, 2.3) * 1.05);
    // Receiver box.
    Solid::gun_box(&g, 0.0, 9.0, -1.3, 1.3, -1.0, 1.6, 0.95).draw_with(ink, &EYE, BLACK + 0.08, 0.9, |ink, q, n| {
        if left_face(&g, n) {
            ink.line(&[on_quad(q, 0.3, 0.55), on_quad(q, 0.3, 0.95)], lw * 0.5, INK);
        }
    });
    // Raised feed cover on top, with a gleam and a hinge line.
    Solid::gun_box(&g, 1.0, 7.5, -1.2, 1.2, -2.2, -1.0, 0.95).draw_with(ink, &EYE, METAL + 0.05, 0.6, |ink, q, n| {
        if top_face(&g, n) {
            ink.line(&[on_quad(q, 0.3, 0.1), on_quad(q, 0.3, 0.9)], lw * 0.6, PALE);
            ink.line(&[on_quad(q, 0.05, 0.85), on_quad(q, 0.95, 0.85)], lw * 0.35, INK);
        }
    });
    // Rear sight leaf at the back of the cover.
    Solid::gun_box(&g, 0.8, 1.6, -0.4, 0.4, -3.0, -2.2, 1.0).draw(ink, &EYE, METAL, 0.2);
    // The brass belt hanging on the near side out of the feed tray, swinging down past the frame's bottom edge.
    belt(ink, &g);
    // Black stock towards the eye.
    let stock = Solid {
        v: [(0.3, -0.7, 1.3), (-6.0, -0.1, 3.7)]
            .iter()
            .flat_map(|&(s, y0, y1)| [g.at(s, -1.0, y0), g.at(s, 1.0, y0), g.at(s, 1.0, y1), g.at(s, -1.0, y1)])
            .collect(),
        faces: vec![vec![0, 1, 2, 3], vec![4, 5, 6, 7], vec![0, 1, 5, 4], vec![1, 2, 6, 5], vec![2, 3, 7, 6], vec![3, 0, 4, 7]],
    };
    stock.draw(ink, &EYE, BLACK, 1.1);
    long_grip(ink, &g);
    let tip = g.p(34.0, 0.0, 0.0);
    match f {
        Phase::Fire => flash(ink, tip, 8.5, muzzle_dir(&g, 33.0)),
        Phase::Recover => smoke(ink, (tip.0 + 1.0, tip.1 - 1.0), 2.6),
        Phase::Idle => {}
    }
}

/// The ammunition belt: separate brass rounds in dark links, from the feed tray on the near side drooping down.
fn belt(ink: &mut Ink, g: &Gun) {
    let lw = ink.line;
    let start = g.p(5.0, -1.4, -0.6);
    let k0 = g.k(5.0, -1.4, -0.6) * 0.75;
    let n = 9;
    for i in (0..n).rev() {
        let t = i as f32 / (n - 1) as f32;
        // A hanging curve: out to the near side, then down out of the frame.
        let c = (start.0 - k0 * (2.6 * t + 1.2 * t * t), start.1 + k0 * (0.4 + 6.0 * t * t + 2.2 * t));
        let k = k0 * (1.0 + 0.35 * t);
        let a = (c.0 - 0.95 * k, c.1 - 0.12 * k);
        let b = (c.0 + 0.95 * k, c.1 + 0.12 * k);
        let link = rrect(c.0 - 0.5 * k, c.1 - 0.4 * k, 1.0 * k, 0.8 * k, 0.12 * k);
        ink.back(&link, lw * 0.8);
        ink.fill(&link, SOOT);
        // A cartridge across the link: brass case with a gleam, the dark bullet on the far (left) end.
        let case = rrect(c.0 - 0.55 * k, c.1 - 0.2 * k, 1.5 * k, 0.4 * k, 0.12 * k);
        ink.shape_with(&case, BRASS, lw * 0.6, |ink, m| {
            ink.line(&[(c.0 - 0.4 * k, c.1 - 0.08 * k), (c.0 + 0.8 * k, c.1 - 0.08 * k)], lw * 0.4, PALE);
            let _ = m;
        });
        let bullet = taper((c.0 - 0.5 * k, c.1), (c.0 - 1.05 * k, c.1), 0.2 * k, 0.08 * k);
        ink.shape_with(&bullet, DARK, lw * 0.5, |_, _| {});
        let _ = (a, b);
    }
}

// ---- Knife ---------------------------------------------------------------------------------------------------------

/// The trench knife in the right fist, blade pointing ahead into the screen; the attack slashes it across to the left.
fn knife(ink: &mut Ink, f: Phase) {
    let lw = ink.line;
    let (o, ahead, roll, pitch) = match f {
        Phase::Idle => ([5.2, 1.5, 16.0], 40.0, 6.0, 0.0),
        Phase::Fire => ([2.4, 1.1, 16.0], 20.0, -60.0, 6.0),
        Phase::Recover => ([3.9, 1.3, 16.0], 30.0, -25.0, 3.0),
    };
    let g = Gun::aimed(EYE, o, ahead, pitch, roll);
    // Speed arcs behind a slash.
    if f == Phase::Fire {
        for (i, k) in [(0, 1.0f32), (1, 0.8), (2, 0.6)] {
            let r = 18.0 + i as f32 * 5.0;
            let c = (AIM.0 + 14.0, AIM.1 + 30.0);
            let a0 = -2.7f32 + i as f32 * 0.08;
            let a1 = -1.55f32;
            let pts: Vec<Pt> = (0..12)
                .map(|j| {
                    let a = a0 + (a1 - a0) * j as f32 / 11.0;
                    (c.0 + a.cos() * r, c.1 + a.sin() * r * 0.8)
                })
                .collect();
            ink.line(&pts, lw * 0.9 * k, INK);
        }
    }
    // The blade: a flat wedge from the guard to the point, its spine up, a fuller groove and a bright edge.
    let base_s = 2.6;
    let tip_s = 14.0;
    let blade = Solid {
        v: vec![
            g.at(base_s, -0.18, -0.85),
            g.at(base_s, 0.18, -0.85),
            g.at(base_s, 0.18, 0.75),
            g.at(base_s, -0.18, 0.75),
            g.at(tip_s, -0.03, -0.55),
            g.at(tip_s, 0.03, -0.55),
            g.at(tip_s - 1.2, 0.05, -0.25),
            g.at(tip_s - 1.2, -0.05, -0.25),
        ],
        faces: vec![vec![0, 1, 2, 3], vec![4, 5, 6, 7], vec![0, 1, 5, 4], vec![1, 2, 6, 5], vec![2, 3, 7, 6], vec![3, 0, 4, 7]],
    };
    blade.draw_with(ink, &EYE, STEEL + 0.04, 0.25, |ink, q, n| {
        if left_face(&g, n) || dot(n, mul(g.r, 1.0)) > 0.6 {
            ink.line(&[on_quad(q, 0.65, 0.1), on_quad(q, 0.6, 0.75)], lw * 0.35, DARK);
            ink.line(&[on_quad(q, 0.15, 0.1), on_quad(q, 0.3, 0.8)], lw * 0.5, PAPER);
        }
    });
    // Guard and pommel, the grip inside the fist.
    Solid::gun_box(&g, 2.0, 2.6, -0.55, 0.55, -1.25, 1.15, 1.0).draw(ink, &EYE, METAL, 0.25);
    Solid::gun_prism(&g, -1.6, 2.0, 0.0, 0.1, 0.55, 0.5, 8).draw(ink, &EYE, WOOD_DARK, 0.4);
    Solid::gun_prism(&g, -2.3, -1.6, 0.0, 0.1, 0.66, 0.62, 8).draw(ink, &EYE, METAL, 0.3);
    // Fist round the grip, thumb along its top.
    let hc = g.p(-0.1, 0.0, 0.8);
    let k = g.k(-0.1, 0.0, 0.8) * 1.05;
    let tilt = match f {
        Phase::Idle => 0.05,
        Phase::Fire => -0.55,
        Phase::Recover => -0.25,
    };
    grip_fist(ink, hc, k, g.p(2.2, -0.3, -0.9), None, tilt);
}
