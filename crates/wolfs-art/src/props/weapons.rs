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
    gun_seen(EYE, o, ahead, f, k, roll)
}

/// As `gun_at` with an eye of its own focal length (the pistol and lmg are drawn closer, along the view).
fn gun_seen(eye: Eye, o: V3, ahead: f32, f: Phase, k: f32, roll: f32) -> Gun {
    let (back, climb, drop) = kick(f, k);
    Gun::aimed(eye, [o[0], o[1] + drop, o[2] - back], ahead, climb, roll)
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

/// The right fist round a pistol grip, seen from behind: `c` is the middle of the fist, which the grip enters from
/// above (k = sprite pixels per hand unit). We see the back of the hand, a puffy mitt turned towards the eye, with the
/// row of knuckles along its upper front edge and the curled fingertips tucked under them on the left; the thumb comes
/// up out of the web and lies forward along the LEFT side of the frame to `thumb_tip`; the wrist and the leather
/// sleeve leave towards the lower right edge (`wrist_to`, a direction in hand units).
fn grip_fist(ink: &mut Ink, c: Pt, k: f32, thumb_tip: Pt, wrist_to: Pt) {
    let lw = ink.line;
    let h = |x: f32, y: f32| (c.0 + x * k, c.1 + y * k);
    // Wrist and sleeve, behind the hand, out to the lower right.
    let wl = wrist_to.0.hypot(wrist_to.1).max(1e-3);
    let (wx, wy) = (wrist_to.0 / wl, wrist_to.1 / wl);
    let wrist = h(1.35 * wx, 0.35 + 1.05 * wy);
    sleeve(ink, wrist, h(1.35 * wx + wx * 9.0, 0.35 + 1.05 * wy + wy * 9.0), 1.25 * k);
    // Knuckle row along the upper front edge: four bumps drawn under the back of the hand, so only their tops show
    // as a scalloped edge.
    for i in 0..4 {
        let t = i as f32;
        let kc = h(-1.2 + t * 0.62, -1.18 + 0.06 * (1.5 - t).abs());
        let r = 0.4 * k;
        let bump = oval(kc.0, kc.1, r * 1.05, r * 0.85);
        ink.shape_with(&bump, SKIN, lw * 0.75, |ink, m| {
            ink.curve_in(off(kc, (-1.0, 0.0), r * 0.6), off(kc, (0.0, -1.0), r * 0.55), off(kc, (1.0, 0.0), r * 0.5), lw * 0.4, PAPER, m);
        });
    }
    // Curled fingertips peeking out on the near (left) side under the knuckles, round the front of the grip.
    for (i, y) in [(0usize, -0.25f32), (1, 0.4), (2, 1.0)] {
        let r = (0.42 - i as f32 * 0.04) * k;
        let a = h(-0.75, y);
        let b = h(-1.55 + i as f32 * 0.08, y + 0.08);
        let p = taper(a, b, r, r * 0.95);
        ink.shape_with(&p, SKIN, lw * 0.85, |ink, m| {
            ink.fill_in(&oval(lerp(a, b, 0.5).0, lerp(a, b, 0.5).1 + r * 0.5, r * 1.6, r * 0.5), SKIN_SHADE, m);
            let j = lerp(a, b, 0.4);
            ink.curve_in(off(j, (0.0, -1.0), r * 0.8), off(j, (-1.0, 0.0), r * 0.3), off(j, (0.0, 1.0), r * 0.8), lw * 0.35, INK, m);
        });
    }
    // The back of the hand.
    let back = blob(&[h(-1.45, -0.75), h(-0.4, -1.3), h(0.95, -1.25), h(1.85, -0.45), h(1.9, 0.75), h(1.1, 1.65), h(-0.3, 1.7), h(-1.4, 0.95)]);
    ink.shape_with(&back, SKIN, lw * 1.15, |ink, m| {
        ink.fill_in(&oval(c.0 + 0.75 * k, c.1 + 0.75 * k, 1.35 * k, 1.05 * k), SKIN_SHADE, m);
        // Tendons fanning from the wrist to the knuckles.
        for (a, b) in [((0.95, 1.2), (-0.35, -0.75)), ((1.3, 0.9), (0.45, -0.8)), ((1.55, 0.6), (1.2, -0.5))] {
            ink.curve_in(h(a.0, a.1), h((a.0 + b.0) / 2.0 + 0.12, (a.1 + b.1) / 2.0), h(b.0, b.1), lw * 0.32, SKIN_DEEP, m);
        }
        ink.curve_in(h(-1.15, -0.55), h(-0.4, -1.1), h(0.8, -1.05), lw * 0.8, GLOW * 0.95, m);
    });
    // Knuckle creases on the back of the hand, one under each bump.
    for i in 0..4 {
        let t = i as f32;
        let kc = h(-1.25 + t * 0.62, -0.7);
        ink.curve(off(kc, (-1.0, 0.0), 0.2 * k), off(kc, (0.0, 1.0), 0.12 * k), off(kc, (1.0, 0.0), 0.2 * k), lw * 0.35, SKIN_DEEP);
    }
    // The thumb: out of the web at the top left, forward along the frame's near side.
    let tb = h(-1.05, -0.95);
    let u = unit(tb, thumb_tip);
    let len = ((thumb_tip.0 - tb.0).hypot(thumb_tip.1 - tb.1)).min(1.7 * k);
    let tt = off(tb, u, len);
    let p = taper(tb, tt, 0.4 * k, 0.32 * k);
    ink.shape_with(&p, SKIN, lw, |ink, m| {
        let mid = lerp(tb, tt, 0.5);
        ink.fill_in(&oval(mid.0 + 0.2 * k, mid.1 + 0.3 * k, 1.3 * k, 0.3 * k), SKIN_SHADE, m);
        ink.curve_in(off(tb, (u.1, -u.0), 0.22 * k), lerp(tb, tt, 0.5), off(tt, (u.1, -u.0), 0.2 * k), lw * 0.45, GLOW * 0.95, m);
    });
    let j = lerp(tb, tt, 0.58);
    ink.curve(off(j, (-u.1, u.0), 0.38 * k), off(j, u, 0.2 * k), off(j, (-u.1, u.0), -0.36 * k), lw * 0.4, INK);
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

/// The pistol's eye: a shorter focal length, the gun close to it and along the view.
const PISTOL_EYE: Eye = Eye { aim: AIM, f: 120.0 };

/// The service semi-automatic held out ahead at the lower right, pointing into the screen: nearest and biggest is the
/// back of the slide (rear sight, hammer) and the back of the frame; the slide's top runs away from the eye and
/// narrows towards the crosshair, the muzzle small and far; the fist round the grip below, the sleeve to the corner.
fn pistol(ink: &mut Ink, f: Phase) {
    let eye = PISTOL_EYE;
    let g = gun_seen(eye, [2.45, 1.15, 9.0], 60.0, f, 0.45, 3.0);
    let slide_back = match f {
        Phase::Fire => 0.9,
        Phase::Recover => 0.4,
        Phase::Idle => 0.0,
    };
    let len = 12.8;
    let lw = ink.line;
    // The barrel's end showing ahead of a slide that has run back.
    if slide_back > 0.0 {
        Solid::gun_prism(&g, len - 1.0, len + 0.4, 0.0, 0.0, 0.22, 0.22, 8).draw(ink, &eye, METAL - 0.04, 0.3);
    }
    // Front sight, far away on the slide's nose.
    Solid::gun_box(&g, len - 1.0 - slide_back, len - 0.5 - slide_back, -0.1, 0.1, -0.95, -0.7, 1.0).draw(ink, &eye, METAL, 0.15);
    // Grip under the rear, running down into the fist.
    Solid::gun_box(&g, -0.6, 1.7, -0.6, 0.6, 0.8, 3.2, 1.0).draw(ink, &eye, WOOD_DARK, 0.5);
    // Frame under the slide with the trigger guard's loop.
    Solid::gun_box(&g, 0.0, 9.5, -0.55, 0.55, 0.32, 0.85, 0.9).draw(ink, &eye, METAL, 0.45);
    let guard: Vec<Pt> = [(2.2, 0.85), (2.4, 1.45), (4.2, 1.6), (5.2, 0.85)].iter().map(|&(s, y)| g.p(s, -0.5, y)).collect();
    ink.line(&guard, lw * 1.5, INK);
    ink.line(&guard, lw * 0.6, METAL + 0.12);
    // The slide: its back face nearest, its top running away into the screen.
    let slide = Solid::gun_box(&g, -slide_back, len - slide_back, -0.68, 0.68, -0.72, 0.34, 0.82);
    slide.draw_with(ink, &eye, METAL + 0.04, 0.6, |ink, q, n| {
        if top_face(&g, n) {
            // A gleam down the top's lit edge and the ejection port as a dark slot near the back.
            ink.line(&[on_quad(q, 0.22, 0.05), on_quad(q, 0.22, 0.95)], lw * 0.5, PALE);
            ink.fill(&poly(&[on_quad(q, 0.6, 0.18), on_quad(q, 0.9, 0.18), on_quad(q, 0.9, 0.42), on_quad(q, 0.6, 0.42)]), BLACK);
        } else if left_face(&g, n) {
            // Grip serrations at the back of the near side.
            for i in 0..4 {
                let w = 0.03 + i as f32 * 0.035;
                ink.line(&[on_quad(q, 0.2, w), on_quad(q, 0.8, w)], lw * 0.3, INK);
            }
        } else if back_face(&g, n) {
            // The back of the slide: a lit bevel along its top.
            ink.line(&[on_quad(q, 0.1, 0.15), on_quad(q, 0.9, 0.15)], lw * 0.45, PALE);
        }
    });
    // Rear sight on top of the slide's back: a block with a deep notch, the hammer spur below it, nearest of all.
    let sb = -slide_back;
    Solid::gun_box(&g, sb + 0.1, sb + 0.8, -0.6, 0.6, -1.12, -0.72, 1.0).draw(ink, &eye, METAL - 0.02, 0.25);
    let notch = [g.p(sb + 0.08, -0.16, -1.14), g.p(sb + 0.08, 0.16, -1.14), g.p(sb + 0.08, 0.11, -0.84), g.p(sb + 0.08, -0.11, -0.84)];
    ink.fill(&poly(&notch), INK);
    Solid::gun_box(&g, sb * 0.4 - 0.55, sb * 0.4 - 0.05, -0.16, 0.16, -0.66, -0.3, 1.0).draw(ink, &eye, BLACK + 0.06, 0.2);
    // The fist round the grip, the thumb along the frame's near side.
    let c = g.p(0.4, 0.15, 1.7);
    let k = g.k(0.4, 0.15, 1.7) * 0.8;
    grip_fist(ink, c, k, g.p(4.0, -0.7, 0.6), (1.0, 0.45));
    let tip = g.p(len + 0.4 - slide_back * 0.2, 0.0, -0.1);
    match f {
        Phase::Fire => flash(ink, tip, 7.0, muzzle_dir(&g, len)),
        Phase::Recover => smoke(ink, (tip.0 + 0.5, tip.1 - 1.0), 2.4),
        Phase::Idle => {}
    }
}

// ---- Long guns -----------------------------------------------------------------------------------------------------

/// The lmg's eye: like the pistol's, the gun close and along the view.
const LMG_EYE: Eye = Eye { aim: AIM, f: 118.0 };

/// The lmg after the MP 44, held at the hip and pointing into the screen: nearest is the back of the receiver with the
/// stock coming towards the eye; the receiver's top and near side run away with the rear sight block, the charging
/// handle and the ejection port; then the handguard with vent holes, the gas tube over the barrel and the hooded front
/// sight far off near the crosshair. The long curved magazine hangs below.
fn lmg(ink: &mut Ink, f: Phase) {
    let eye = LMG_EYE;
    let g = gun_seen(eye, [3.6, 2.0, 9.0], 80.0, f, 0.55, 2.0);
    let lw = ink.line;
    // Far end first: barrel, gas tube, front sight hood.
    Solid::gun_prism(&g, 17.5, 24.5, 0.0, 0.0, 0.26, 0.22, 10).draw(ink, &eye, METAL - 0.02, 0.25);
    Solid::gun_prism(&g, 13.0, 21.5, 0.0, -0.6, 0.2, 0.18, 8).draw(ink, &eye, METAL, 0.2);
    let hood = Solid::gun_box(&g, 22.6, 23.4, -0.33, 0.33, -0.95, -0.15, 1.0);
    hood.draw_with(ink, &eye, METAL, 0.25, |ink, q, n| {
        if back_face(&g, n) {
            let c = on_quad(q, 0.5, 0.5);
            ink.fill(&circle(c.0, c.1, g.k(22.6, 0.0, -0.5) * 0.17), INK);
        }
    });
    // Handguard with vent holes.
    Solid::gun_prism(&g, 10.8, 17.8, 0.0, 0.05, 0.62, 0.56, 10).draw_with(ink, &eye, METAL + 0.04, 0.5, |ink, q, n| {
        if left_face(&g, n) || top_face(&g, n) {
            for i in 0..3 {
                let c = on_quad(q, 0.3 + i as f32 * 0.22, 0.5);
                let r = g.k(13.0 + i as f32 * 1.5, 0.0, 0.0) * 0.13;
                ink.fill(&oval(c.0, c.1, r * 1.4, r), INK);
            }
        }
    });
    // The left hand under the handguard.
    support_fist(ink, g.p(13.6, -0.15, 1.15), g.k(13.6, 0.0, 1.15) * 0.62);
    // The long curved magazine below the receiver, raking forward as it drops.
    let mag_pts = [(5.0, 0.8), (6.9, 0.8), (8.6, 5.2), (6.5, 5.5)];
    let mag = Solid {
        v: mag_pts.iter().flat_map(|&(s, y)| [g.at(s, -0.32, y), g.at(s, 0.32, y)]).collect(),
        faces: vec![vec![0, 2, 4, 6], vec![1, 3, 5, 7], vec![0, 1, 3, 2], vec![2, 3, 5, 4], vec![4, 5, 7, 6], vec![6, 7, 1, 0]],
    };
    mag.draw_with(ink, &eye, METAL - 0.02, 0.8, |ink, q, n| {
        if left_face(&g, n) {
            for w in [0.3f32, 0.6] {
                ink.line(&[on_quad(q, 0.12, w), on_quad(q, 0.88, w)], lw * 0.35, INK);
            }
        }
    });
    // Wooden stock from the back of the receiver, dropping steeply towards the hip and out of the frame.
    let stock = Solid {
        v: [(0.2, 0.05, 0.85, 0.5), (-1.6, 1.6, 3.6, 0.45)]
            .iter()
            .flat_map(|&(s, y0, y1, w)| [g.at(s, -w, y0), g.at(s, w, y0), g.at(s, w, y1), g.at(s, -w, y1)])
            .collect(),
        faces: vec![vec![0, 1, 2, 3], vec![4, 5, 6, 7], vec![0, 1, 5, 4], vec![1, 2, 6, 5], vec![2, 3, 7, 6], vec![3, 0, 4, 7]],
    };
    stock.draw_with(ink, &eye, WOOD, 0.9, |ink, q, n| {
        if left_face(&g, n) || top_face(&g, n) {
            for w in [0.35f32, 0.65] {
                ink.curve(on_quad(q, 0.3, w), on_quad(q, 0.45, w + 0.08), on_quad(q, 0.7, w), lw * 0.4, WOOD_DARK - 0.1);
            }
        }
    });
    // Receiver: the top with the ejection port and a gleam, the near side with the charging-handle slot, the back face
    // with a bevel.
    Solid::gun_box(&g, 0.0, 11.0, -0.72, 0.72, -0.72, 0.85, 0.9).draw_with(ink, &eye, METAL + 0.03, 0.6, |ink, q, n| {
        if top_face(&g, n) {
            ink.line(&[on_quad(q, 0.25, 0.04), on_quad(q, 0.25, 0.96)], lw * 0.5, PALE);
            ink.fill(&poly(&[on_quad(q, 0.62, 0.3), on_quad(q, 0.92, 0.3), on_quad(q, 0.92, 0.55), on_quad(q, 0.62, 0.55)]), BLACK);
        } else if left_face(&g, n) {
            ink.line(&[on_quad(q, 0.3, 0.25), on_quad(q, 0.3, 0.8)], lw * 0.45, INK);
            for w in [0.15f32, 0.85] {
                ink.line(&[on_quad(q, 0.15, w), on_quad(q, 0.85, w)], lw * 0.3, INK);
            }
        } else if back_face(&g, n) {
            ink.line(&[on_quad(q, 0.12, 0.15), on_quad(q, 0.88, 0.15)], lw * 0.4, PALE);
        }
    });
    // Charging handle sticking out of the near side.
    let ch = Solid::gun_box(&g, 7.2, 7.8, -1.25, -0.72, -0.45, -0.15, 1.0);
    ch.draw(ink, &eye, METAL + 0.1, 0.15);
    // Rear sight block on top, its notch towards the eye.
    Solid::gun_box(&g, 1.0, 2.8, -0.42, 0.42, -1.2, -0.72, 1.0).draw_with(ink, &eye, METAL - 0.02, 0.3, |ink, q, n| {
        if back_face(&g, n) {
            ink.fill(&poly(&[on_quad(q, 0.0, 0.4), on_quad(q, 0.55, 0.4), on_quad(q, 0.55, 0.6), on_quad(q, 0.0, 0.6)]), INK);
        }
    });
    // Grip and the fist round it.
    let grip = Solid::gun_box(&g, 2.2, 3.6, -0.5, 0.5, 0.8, 3.0, 1.0);
    grip.draw(ink, &eye, BLACK + 0.06, 0.5);
    let guard: Vec<Pt> = [(3.6, 0.85), (3.8, 1.5), (5.0, 1.6)].iter().map(|&(s, y)| g.p(s, -0.45, y)).collect();
    ink.line(&guard, lw * 1.4, INK);
    ink.line(&guard, lw * 0.55, METAL + 0.1);
    let c = g.p(2.8, 0.1, 2.15);
    let k = g.k(2.8, 0.1, 2.15) * 0.8;
    grip_fist(ink, c, k, g.p(6.0, -0.75, 0.6), (1.0, 0.5));
    let tip = g.p(24.8, 0.0, 0.0);
    match f {
        Phase::Fire => flash(ink, tip, 6.5, muzzle_dir(&g, 24.0)),
        Phase::Recover => smoke(ink, (tip.0 + 2.6, tip.1 - 0.2), 1.9),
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
    grip_fist(ink, hc, k, g.p(7.6, -1.35, 0.9), (0.9, 1.0));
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
    let _ = tilt;
    grip_fist(ink, hc, k, g.p(2.2, -0.3, -0.9), (1.0, 0.9));
}
