//! The first-person weapons: knife, pistol, lmg (after the MP 44) and hmg (after the MG 42), in the hero's hands.
//!
//! The frame is the renderer's weapon box (WEAPON_PX sprite pixels at the lower right of the view, drawn 2x); the
//! crosshair is WEAPON_AIM inside it. Every weapon is seen from behind and a little above, the way the hero holds it:
//! the gun's rear is near the eye at the lower right and its barrel runs away from the eye, straight ahead, so in
//! perspective it shrinks into the screen towards the crosshair (see `view3d`). The hands are the hero's own: chunky
//! bare cartoon hands (the rig in `hands`) in the leather jacket's sleeve with its knitted cuff.

use super::hands::*;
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


/// Kick of a shot: (units the gun comes back towards the eye, degrees the muzzle climbs, units it drops). Recover
/// overshoots: the gun settles a little forward and down past its rest before the idle frame returns.
fn kick(f: Phase, k: f32) -> (f32, f32, f32) {
    match f {
        Phase::Idle => (0.0, 0.0, 0.0),
        Phase::Fire => (2.8 * k, 7.0 * k, 0.45 * k),
        Phase::Recover => (-0.2 * k, -1.6 * k, 0.2 * k),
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

/// The shot's squash: gun and hands compress back towards the eye, wider and shorter, about `at`.
fn squash_for(f: Phase) -> (f32, f32) {
    match f {
        Phase::Fire => (1.07, 0.92),
        Phase::Recover => (0.985, 1.02),
        Phase::Idle => (1.0, 1.0),
    }
}

fn squashed(p: Pt, at: Pt, s: (f32, f32)) -> Pt {
    (at.0 + (p.0 - at.0) * s.0, at.1 + (p.1 - at.1) * s.1)
}

/// The bottom-right corner past the frame, where the right forearm leaves.
const RIGHT_EXIT: Pt = (WEAPON_PX.0 + 14.0, WEAPON_PX.1 + 16.0);

/// A smooth inked metal loop (a trigger guard) through the points.
fn guard_loop(ink: &mut Ink, pts: &[Pt], w: f32) {
    let lw = ink.line;
    let mut pb = tiny_skia::PathBuilder::new();
    pb.move_to(pts[0].0, pts[0].1);
    for i in 1..pts.len() - 1 {
        let m = lerp(pts[i], pts[i + 1], 0.5);
        let end = if i == pts.len() - 2 { pts[i + 1] } else { m };
        pb.quad_to(pts[i].0, pts[i].1, end.0, end.1);
    }
    if let Some(p) = pb.finish() {
        ink.stroke(&p, w + lw * 0.9, INK);
        ink.stroke(&p, w, METAL + 0.14);
    }
}

/// A raked grip under a gun: a slab from (s_top0..s_top1) at y_top down to (s_bot0..s_bot1) at y_bot, half width `w`.
#[allow(clippy::too_many_arguments)]
fn grip_slab(g: &Gun, s_top0: f32, s_top1: f32, y_top: f32, s_bot0: f32, s_bot1: f32, y_bot: f32, w: f32) -> Solid {
    Solid {
        v: [(s_top0, y_top), (s_top1, y_top), (s_bot1, y_bot), (s_bot0, y_bot)]
            .iter()
            .flat_map(|&(s, y)| [g.at(s, -w, y), g.at(s, w, y)])
            .collect(),
        faces: vec![vec![0, 2, 4, 6], vec![1, 3, 5, 7], vec![0, 1, 3, 2], vec![2, 3, 5, 4], vec![4, 5, 7, 6], vec![6, 7, 1, 0]],
    }
}

/// Grip panels on a slab's near face: a rounded inset with a few checkering strokes.
fn grip_panel(ink: &mut Ink, q: &[Pt], g: f32) {
    let lw = ink.line;
    let c = [on_quad(q, 0.18, 0.12), on_quad(q, 0.82, 0.12), on_quad(q, 0.82, 0.9), on_quad(q, 0.18, 0.9)];
    let p = soft(&c, 1.2);
    ink.fill(&p, g);
    ink.stroke(&p, lw * 0.35, INK);
    for i in 1..5 {
        let t = i as f32 / 5.0;
        ink.line(&[on_quad(&c, t, 0.05), on_quad(&c, (t + 0.35).min(1.0), 0.95)], lw * 0.22, INK);
        ink.line(&[on_quad(&c, t, 0.95), on_quad(&c, (t + 0.35).min(1.0), 0.05)], lw * 0.22, INK);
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

fn dist2(a: Pt, b: Pt) -> f32 {
    (b.0 - a.0).hypot(b.1 - a.1)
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
const PISTOL_EYE: Eye = Eye { aim: AIM, f: 118.0 };
/// Where the back of the slide is (right, down, ahead of the eye) and how far ahead its barrel line meets the
/// crosshair: low and to the right, so the muzzle sits a little below-right of the crosshair and the gun runs in from
/// the lower right towards it.
const PISTOL_REAR: V3 = [4.0, 1.4, 14.2];
const PISTOL_AHEAD: f32 = 75.0;
/// A slight clockwise cant.
const PISTOL_ROLL: f32 = 4.0;
/// How far the grip reaches below the slide's axis.
const PISTOL_GRIP_DROP: f32 = 2.6;
/// Where the pistol arm leaves the frame: out of the right edge low down, so the forearm runs diagonally across the
/// lower right instead of straight down out of sight.
/// The pistol forearm's half-width in hand units: a chunky rubber-hose arm that carries the corner.
const PISTOL_ARM: f32 = 1.75;
const PISTOL_ARM_EXIT: Pt = (WEAPON_PX.0 + 2.0, WEAPON_PX.1 + 9.0);

/// The service semi-automatic held out ahead at the lower right, pointing into the screen: nearest and biggest is the
/// rounded back of the slide (notched rear sight, curled hammer spur); the slide's top runs away from the eye and
/// narrows towards the crosshair, the muzzle small and far; below it the frame, the trigger guard's loop and the raked
/// grip in the right hand, the forearm running out to the corner.
fn pistol(ink: &mut Ink, f: Phase) {
    let eye = PISTOL_EYE;
    let g = gun_seen(eye, PISTOL_REAR, PISTOL_AHEAD, f, 0.45, PISTOL_ROLL);
    let slide_back = match f {
        Phase::Fire => 0.9,
        Phase::Recover => 0.0,
        Phase::Idle => 0.0,
    };
    let len = 12.2;
    let lw = ink.line;
    let pivot = g.p(-0.8, 0.0, 2.6);
    let sq = squash_for(f);
    ink.squash(pivot, sq.0, sq.1);
    // The barrel's end showing ahead of a slide that has run back.
    if slide_back > 0.0 {
        Solid::gun_prism(&g, len - 1.0, len + 0.4, 0.0, 0.0, 0.24, 0.24, 10).draw(ink, &eye, METAL - 0.04, 0.4);
    }
    // Front sight, a rounded blade far away on the slide's nose.
    Solid::gun_box(&g, len - 1.1 - slide_back, len - 0.5 - slide_back, -0.11, 0.11, -1.0, -0.7, 1.0).draw(ink, &eye, METAL, 0.3);
    // Grip, raked back under the rear, with a checkered panel on its near face.
    let grip = grip_slab(&g, -0.7, 1.8, 0.75, -1.25, 1.1, PISTOL_GRIP_DROP, 0.62);
    grip.draw_with(ink, &eye, WOOD_DARK, 1.2, |ink, q, n| {
        if left_face(&g, n) {
            grip_panel(ink, q, WOOD - 0.04);
        }
    });
    // Frame under the slide, then the trigger and the guard's loop.
    Solid::gun_box(&g, -0.2, 9.6, -0.58, 0.58, 0.3, 0.9, 0.9).draw(ink, &eye, METAL - 0.02, 0.9);
    let trigger_tip = g.p(3.25, -0.6, 1.35);
    ink.curve(g.p(3.0, -0.6, 0.9), g.p(3.45, -0.6, 1.1), trigger_tip, lw * 1.2, INK);
    // The slide: rounded, chunky, its back face nearest, its top running away into the screen.
    let slide = Solid::gun_box(&g, -slide_back, len - slide_back, -0.74, 0.74, -0.78, 0.34, 0.84);
    slide.draw_with(ink, &eye, METAL + 0.05, 2.6, |ink, q, n| {
        if top_face(&g, n) {
            // A bright streak down the top and the ejection port as a dark rounded slot near the back.
            ink.line(&[on_quad(q, 0.28, 0.06), on_quad(q, 0.28, 0.95)], lw * 0.75, PALE + 0.04);
            ink.fill(&soft(&[on_quad(q, 0.62, 0.16), on_quad(q, 0.9, 0.16), on_quad(q, 0.9, 0.4), on_quad(q, 0.62, 0.4)], 0.6), BLACK);
        } else if left_face(&g, n) {
            // Grip serrations at the back of the near side and a soft gleam along it.
            for i in 0..5 {
                let w = 0.03 + i as f32 * 0.03;
                ink.line(&[on_quad(q, 0.22, w), on_quad(q, 0.78, w)], lw * 0.3, INK);
            }
            ink.line(&[on_quad(q, 0.25, 0.25), on_quad(q, 0.25, 0.9)], lw * 0.5, STEEL);
        } else if back_face(&g, n) {
            // The back of the slide: a lit bevel and the firing-pin plate.
            ink.curve(on_quad(q, 0.12, 0.18), on_quad(q, 0.5, 0.1), on_quad(q, 0.88, 0.18), lw * 0.6, PALE);
        }
    });
    // Rear sight: a rounded block on the slide's back with a deep notch facing the eye.
    let sb = -slide_back;
    Solid::gun_box(&g, sb + 0.15, sb + 0.9, -0.62, 0.62, -1.2, -0.74, 1.0).draw(ink, &eye, METAL - 0.03, 1.3);
    let notch = [g.p(sb + 0.12, -0.13, -1.23), g.p(sb + 0.12, 0.13, -1.23), g.p(sb + 0.12, 0.07, -1.0), g.p(sb + 0.12, -0.07, -1.0)];
    ink.fill(&soft(&notch, 0.3), INK);
    // The hammer: a curled spur rising out of the back of the frame, under the sight.
    // The hammer: a curled spur standing up behind the rear sight, drawn on the back face's top centre.
    let hb = g.p(sb, 0.0, -0.62);
    let hk = g.k(sb, 0.0, -0.62);
    let hk = hk * 0.7;
    let h1 = (hb.0 + 0.22 * hk, hb.1 - 0.55 * hk);
    let h2 = (hb.0 - 0.12 * hk, hb.1 - 0.85 * hk);
    let spur = blob(&[
        (hb.0 - 0.2 * hk, hb.1),
        (hb.0 - 0.05 * hk, hb.1 - 0.4 * hk),
        (h2.0 - 0.1 * hk, h2.1 + 0.05 * hk),
        (h2.0 + 0.05 * hk, h2.1 - 0.12 * hk),
        (h1.0 + 0.2 * hk, h1.1 - 0.05 * hk),
        (hb.0 + 0.22 * hk, hb.1 + 0.05 * hk),
    ]);
    ink.shape_with(&spur, METAL + 0.04, lw * 0.75, |ink, m| {
        for i in 0..3 {
            let c = lerp(lerp(hb, h1, 0.6), h2, 0.25 + i as f32 * 0.22);
            ink.line_in(&[(c.0 - 0.2 * hk, c.1), (c.0 + 0.2 * hk, c.1 + 0.05 * hk)], lw * 0.3, INK, m);
        }
    });
    // The right hand round the grip, index finger on the trigger, thumb along the frame's near side.
    let face = [g.p(1.75, -0.64, 0.95), g.p(-0.7, -0.64, 0.85), g.p(-1.25, -0.64, PISTOL_GRIP_DROP), g.p(1.1, -0.64, PISTOL_GRIP_DROP)];
    let hk = GripHand::unit_for(&face);
    let hand = GripHand {
        face,
        trigger: Some(trigger_tip),
        thumb_tip: g.p(3.9, -0.78, 0.62),
        heel: ((0.0, 0.0), 1.6, 1.8),
        arm_exit: PISTOL_ARM_EXIT,
        thumb_len: 2.4,
        bow: 0.05,
        arm: PISTOL_ARM,
        web_heel: true,
        k: hk,
        tense: if f == Phase::Fire { 1.0 } else { 0.0 },
    };
    back_of_hand(ink, &g, PISTOL_GRIP_DROP, hk);
    hand.draw_hand(ink);
    // The guard's loop in front of the index finger, the thumb over the frame above it.
    let guard = [g.p(2.1, -0.62, 0.9), g.p(2.15, -0.62, 1.65), g.p(4.0, -0.62, 1.75), g.p(5.3, -0.62, 1.2), g.p(5.4, -0.62, 0.88)];
    guard_loop(ink, &guard, lw * 0.75);
    hand.draw_thumb(ink);
    ink.unplace();
    let tip = squashed(g.p(len + 0.4 - slide_back * 0.2, 0.0, -0.1), pivot, sq);
    match f {
        Phase::Fire => flash(ink, tip, 7.0, muzzle_dir(&g, len)),
        Phase::Recover => smoke(ink, (tip.0 + 1.6, tip.1 - 0.6), 2.4),
        Phase::Idle => {}
    }
}

/// The back of the right hand closing round the pistol grip, seen from behind: it covers the grip's back strap and its
/// right side, from the web under the slide's rear down to the wrist, with the knuckle ridge bulging along the right
/// where the fingers turn round the front. Drawn before the rig's fingers and sleeve, which lie over it.
fn back_of_hand(ink: &mut Ink, g: &Gun, drop: f32, k: f32) {
    let lw = ink.line;
    let p = |s: f32, x: f32, y: f32| g.p(s, x, y);
    let outline = [
        p(-0.55, -0.45, 0.62),
        p(-0.45, 0.45, 0.6),
        p(0.15, 1.1, 0.95),
        p(0.35, 1.25, 1.6),
        p(0.2, 1.2, 2.3),
        p(-0.3, 1.05, drop + 0.15),
        p(-1.2, 0.85, drop + 0.6),
        p(-1.7, -0.1, drop + 0.7),
        p(-1.35, -0.7, drop - 0.2),
        p(-0.95, -0.72, 1.2),
    ];
    let shape = blob(&outline);
    ink.shape_with(&shape, SKIN, lw * 1.15, |ink, m| {
        // The right side turns away from the light; the knuckle row bulges along it, a crease and a gleam each.
        let shade = blob(&[p(0.1, 1.15, 0.9), p(0.35, 1.3, 1.6), p(0.2, 1.25, 2.4), p(-0.4, 1.1, drop + 0.3), p(-0.5, 0.55, drop), p(-0.2, 0.6, 1.2)]);
        ink.fill_in(&shade, SKIN_SHADE, m);
        for i in 0..3 {
            let y = 1.05 + i as f32 * 0.62;
            let c = p(0.2, 1.08, y);
            ink.curve_in(p(-0.05, 0.85, y - 0.25), (c.0 + 0.35 * k, c.1), p(-0.05, 0.85, y + 0.25), lw * 0.45, INK, m);
            ink.curve_in(p(-0.2, 0.55, y - 0.18), p(-0.1, 0.62, y), p(-0.2, 0.55, y + 0.18), lw * 0.35, GLOW * 0.85, m);
        }
        // Two tendons running from the wrist up the back of the hand.
        for x in [-0.15f32, 0.3] {
            ink.curve_in(p(-1.2, x * 0.8, drop + 0.1), p(-0.85, x, drop - 0.7), p(-0.5, x + 0.2, 1.4), lw * 0.22, SKIN_DEEP, m);
        }
    });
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
    let g = gun_seen(eye, [3.5, 1.55, 10.6], 80.0, f, 0.55, 2.0);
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
    // The left hand under the handguard, fingers curling up its near side.
    let sk = g.k(13.6, -0.6, 0.6) * 0.62;
    let sh = SupportHand {
        edge: (g.p(12.0, -0.6, 0.62), g.p(15.6, -0.56, 0.58)),
        up: unit(g.p(13.6, -0.62, 0.62), g.p(13.6, -0.62, -0.55)),
        climb: dist2(g.p(13.6, -0.62, 0.62), g.p(13.6, -0.62, -0.45)),
        arm_exit: (g.p(13.6, 0.0, 0.0).0 - 4.0, WEAPON_PX.1 + 16.0),
        k: sk,
        tense: if f == Phase::Fire { 1.0 } else { 0.0 },
    };
    sh.draw(ink);
    // The long curved magazine below the receiver, raking forward as it drops.
    let mag_pts = [(5.0, 0.8), (6.9, 0.8), (8.6, 5.2), (6.5, 5.5)];
    let mag = Solid {
        v: mag_pts.iter().flat_map(|&(s, y)| [g.at(s, -0.32, y), g.at(s, 0.32, y)]).collect(),
        faces: vec![vec![0, 2, 4, 6], vec![1, 3, 5, 7], vec![0, 1, 3, 2], vec![2, 3, 5, 4], vec![4, 5, 7, 6], vec![6, 7, 1, 0]],
    };
    mag.draw_with(ink, &eye, METAL - 0.02, 1.5, |ink, q, n| {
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
    stock.draw_with(ink, &eye, WOOD, 1.8, |ink, q, n| {
        if left_face(&g, n) || top_face(&g, n) {
            for w in [0.35f32, 0.65] {
                ink.curve(on_quad(q, 0.3, w), on_quad(q, 0.45, w + 0.08), on_quad(q, 0.7, w), lw * 0.4, WOOD_DARK - 0.1);
            }
        }
    });
    // Receiver: the top with the ejection port and a gleam, the near side with the charging-handle slot, the back face
    // with a bevel.
    Solid::gun_box(&g, 0.0, 11.0, -0.72, 0.72, -0.72, 0.85, 0.9).draw_with(ink, &eye, METAL + 0.03, 2.0, |ink, q, n| {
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
    Solid::gun_box(&g, 1.0, 2.8, -0.42, 0.42, -1.2, -0.72, 1.0).draw_with(ink, &eye, METAL - 0.02, 1.1, |ink, q, n| {
        if back_face(&g, n) {
            ink.fill(&poly(&[on_quad(q, 0.0, 0.4), on_quad(q, 0.55, 0.4), on_quad(q, 0.55, 0.6), on_quad(q, 0.0, 0.6)]), INK);
        }
    });
    // The raked grip and the right hand round it.
    let grip = grip_slab(&g, 2.1, 3.7, 0.8, 1.5, 3.1, 3.2, 0.52);
    grip.draw_with(ink, &eye, BLACK + 0.06, 1.0, |ink, q, n| {
        if left_face(&g, n) {
            grip_panel(ink, q, BLACK + 0.14);
        }
    });
    let trigger_tip = g.p(4.4, -0.5, 1.3);
    ink.curve(g.p(4.2, -0.5, 0.85), g.p(4.6, -0.5, 1.05), trigger_tip, lw * 1.1, INK);
    let face = [g.p(3.75, -0.54, 0.88), g.p(2.1, -0.54, 0.82), g.p(1.5, -0.54, 3.2), g.p(3.1, -0.54, 3.2)];
    let hk = GripHand::unit_for(&face);
    let hand = GripHand {
        face,
        trigger: Some(trigger_tip),
        thumb_tip: g.p(5.6, -0.7, 0.62),
        heel: ((0.0, 0.0), 1.3, 1.55),
        arm_exit: RIGHT_EXIT,
        thumb_len: 1.9,
        bow: 0.05,
        arm: 1.3,
        web_heel: true,
        k: hk,
        tense: if f == Phase::Fire { 1.0 } else { 0.0 },
    };
    hand.draw_hand(ink);
    let guard = [g.p(3.75, -0.5, 0.85), g.p(3.8, -0.5, 1.6), g.p(5.0, -0.5, 1.7), g.p(5.9, -0.5, 1.2), g.p(6.0, -0.5, 0.85)];
    guard_loop(ink, &guard, lw * 0.7);
    hand.draw_thumb(ink);
    let tip = g.p(24.8, 0.0, 0.0);
    match f {
        Phase::Fire => flash(ink, tip, 6.5, muzzle_dir(&g, 24.0)),
        Phase::Recover => smoke(ink, (tip.0 + 2.6, tip.1 - 0.2), 1.9),
        Phase::Idle => {}
    }
}

/// The raked pistol grip under a long gun's receiver and the right hand round it.
fn long_grip(ink: &mut Ink, g: &Gun, f: Phase) {
    let lw = ink.line;
    let grip = grip_slab(g, 3.2, 6.0, 1.5, 1.4, 4.4, 7.0, 0.9);
    grip.draw_with(ink, &EYE, BLACK + 0.06, 1.4, |ink, q, n| {
        if left_face(g, n) {
            grip_panel(ink, q, BLACK + 0.14);
        }
    });
    let trigger_tip = g.p(7.1, -0.9, 2.55);
    ink.curve(g.p(6.8, -0.9, 1.55), g.p(7.5, -0.9, 2.0), trigger_tip, lw * 1.3, INK);
    let face = [g.p(6.1, -0.94, 1.6), g.p(3.2, -0.94, 1.5), g.p(1.4, -0.94, 7.0), g.p(4.4, -0.94, 7.0)];
    let hk = GripHand::unit_for(&face);
    let hand = GripHand {
        face,
        trigger: Some(trigger_tip),
        thumb_tip: g.p(7.6, -1.2, 1.2),
        heel: ((0.0, 0.0), 1.3, 1.55),
        arm_exit: RIGHT_EXIT,
        thumb_len: 1.45,
        bow: 0.04,
        arm: 1.3,
        web_heel: true,
        k: hk,
        tense: if f == Phase::Fire { 1.0 } else { 0.0 },
    };
    hand.draw_hand(ink);
    let guard = [g.p(6.1, -0.9, 1.55), g.p(6.3, -0.9, 2.9), g.p(8.4, -0.9, 3.05), g.p(9.6, -0.9, 2.1), g.p(9.7, -0.9, 1.55)];
    guard_loop(ink, &guard, lw * 0.85);
    hand.draw_thumb(ink);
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
    // The left hand under the jacket, fingers curling up its near side.
    let sk = g.k(17.0, -1.2, 1.0) * 1.0;
    let sh = SupportHand {
        edge: (g.p(15.2, -1.15, 1.15), g.p(19.2, -1.12, 1.1)),
        up: unit(g.p(17.0, -1.3, 1.1), g.p(17.0, -1.45, -0.3)),
        climb: dist2(g.p(17.0, -1.3, 1.1), g.p(17.0, -1.45, -0.2)),
        arm_exit: (g.p(17.0, 0.0, 0.0).0 - 6.0, WEAPON_PX.1 + 16.0),
        k: sk,
        tense: if f == Phase::Fire { 1.0 } else { 0.0 },
    };
    sh.draw(ink);
    // Receiver box.
    Solid::gun_box(&g, 0.0, 9.0, -1.3, 1.3, -1.0, 1.6, 0.95).draw_with(ink, &EYE, BLACK + 0.08, 2.2, |ink, q, n| {
        if left_face(&g, n) {
            ink.line(&[on_quad(q, 0.3, 0.55), on_quad(q, 0.3, 0.95)], lw * 0.5, INK);
        }
    });
    // Raised feed cover on top, with a gleam and a hinge line.
    Solid::gun_box(&g, 1.0, 7.5, -1.2, 1.2, -2.2, -1.0, 0.95).draw_with(ink, &EYE, METAL + 0.05, 1.8, |ink, q, n| {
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
    stock.draw(ink, &EYE, BLACK, 2.2);
    long_grip(ink, &g, f);
    let tip = g.p(34.0, 0.0, 0.0);
    match f {
        Phase::Fire => flash(ink, tip, 8.5, muzzle_dir(&g, 33.0)),
        Phase::Recover => smoke(ink, (tip.0 + 3.2, tip.1 - 0.4), 2.6),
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
    // The fist round the handle: four fingers wrapped under it and stacked along it on the near side, the thumb along
    // its top towards the guard, the heel at the pommel end.
    let face = [g.p(1.95, -0.62, 0.75), g.p(1.95, -0.62, -0.45), g.p(-1.55, -0.62, -0.45), g.p(-1.55, -0.62, 0.75)];
    let hk = GripHand::unit_for(&face);
    let hand = GripHand {
        face,
        trigger: None,
        thumb_tip: g.p(2.3, -0.5, -0.8),
        heel: (g.p(0.6, 0.55, 0.25), 2.6 * hk, 1.35 * hk),
        arm_exit: RIGHT_EXIT,
        thumb_len: 2.6,
        bow: -0.04,
        arm: 1.3,
        web_heel: false,
        k: hk,
        tense: if f == Phase::Fire { 1.0 } else { 0.0 },
    };
    hand.draw(ink);
}
