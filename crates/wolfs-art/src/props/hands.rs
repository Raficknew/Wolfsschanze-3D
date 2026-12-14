//! The hero's hands for the first-person weapons: one cartoon hand rig (a heel and back of the hand, four fingers of
//! rounded segments, a thumb of two) posed per weapon, plus the leather sleeve with its knitted cuff.
//!
//! The grip hand is laid out on the near (left) face of whatever it holds, seen from behind: a quad whose top edge is
//! where the index finger sits and whose front edge is where the fingers turn round the grip. The three lower fingers
//! wrap round the front and lie across that face as stacked rounded segments with their tips towards the back; their
//! knuckles bulge round the front edge; the index finger runs forward to the trigger; the thumb comes out of the web
//! behind the grip and lies forward along the frame; the heel and the back of the hand fill the space behind the grip
//! and the wrist runs into the cuff and the sleeve, out past the frame's edge.

use super::ink::*;
use tiny_skia::Path;

pub const SKIN: f32 = PALE;
pub const SKIN_SHADE: f32 = LIGHT - 0.02;
pub const SKIN_DEEP: f32 = MID + 0.06;
pub const SLEEVE: f32 = SOOT + 0.05;
pub const CUFF: f32 = MID + 0.04;

// ---- 2D helpers ----------------------------------------------------------------------------------------------------

pub fn lerp(a: Pt, b: Pt, t: f32) -> Pt {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

pub fn off(p: Pt, d: Pt, k: f32) -> Pt {
    (p.0 + d.0 * k, p.1 + d.1 * k)
}

pub fn unit(a: Pt, b: Pt) -> Pt {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = (dx * dx + dy * dy).sqrt().max(1e-5);
    (dx / l, dy / l)
}

fn dist(a: Pt, b: Pt) -> f32 {
    (b.0 - a.0).hypot(b.1 - a.1)
}

fn perp(u: Pt) -> Pt {
    (-u.1, u.0)
}

/// A tapered sausage from `a` (radius `ra`) to `b` (radius `rb`), round at both ends.
pub fn taper(a: Pt, b: Pt, ra: f32, rb: f32) -> Path {
    let u = unit(a, b);
    let n = perp(u);
    blob(&[
        off(a, n, ra),
        off(lerp(a, b, 0.5), n, (ra + rb) * 0.52),
        off(b, n, rb),
        off(b, u, rb * 1.3),
        off(b, n, -rb),
        off(lerp(a, b, 0.5), n, -(ra + rb) * 0.52),
        off(a, n, -ra),
        off(a, u, -ra * 1.2),
    ])
}

/// A bent sausage a -> j -> b of radius `r` tapering to `rt` at b: one finger or thumb. Drawn as one smooth outline so
/// the joint reads as a soft bend, not two parts.
fn digit(a: Pt, j: Pt, b: Pt, r: f32, rt: f32) -> Path {
    let u1 = unit(a, j);
    let u2 = unit(j, b);
    let n1 = perp(u1);
    let n2 = perp(u2);
    let nj = unit((0.0, 0.0), (n1.0 + n2.0, n1.1 + n2.1));
    let rj = (r + rt) * 0.5 * 1.04;
    blob(&[
        off(a, n1, r),
        off(lerp(a, j, 0.55), n1, r * 1.02),
        off(j, nj, rj),
        off(lerp(j, b, 0.5), n2, (rj + rt) * 0.5),
        off(b, n2, rt),
        off(b, u2, rt * 1.35),
        off(b, n2, -rt),
        off(lerp(j, b, 0.5), n2, -(rj + rt) * 0.5),
        off(j, nj, -rj),
        off(lerp(a, j, 0.55), n1, -r * 1.02),
        off(a, n1, -r),
        off(a, u1, -r * 1.15),
    ])
}

/// A skin shape: ink outline, flat skin, a shade band on the side away from the light (`shade_dir`, the direction in
/// which the shadow side lies), a white gleam on the lit side, and `extra` details inside.
fn skin_shape(ink: &mut Ink, p: &Path, axis: (Pt, Pt), r: f32, shade_dir: Pt, lw: f32, extra: impl FnOnce(&mut Ink, &tiny_skia::Mask)) {
    let (a, b) = axis;
    ink.shape_with(p, SKIN, lw, |ink, m| {
        // Shadow side: the same sausage shifted towards the shade.
        let sa = off(a, shade_dir, r * 0.75);
        let sb = off(b, shade_dir, r * 0.75);
        ink.fill_in(&taper(sa, sb, r * 0.85, r * 0.8), SKIN_SHADE, m);
        // Gleam along the lit side.
        let ga = off(lerp(a, b, 0.12), shade_dir, -r * 0.5);
        let gb = off(lerp(a, b, 0.72), shade_dir, -r * 0.5);
        ink.line_in(&[ga, gb], lw * 0.55, GLOW * 0.95, m);
        extra(ink, m);
    });
}

// ---- Sleeve --------------------------------------------------------------------------------------------------------

/// The forearm in the leather sleeve, from the wrist out past the frame edge towards `exit`, bowing a little (the
/// rubber-hose arm), with the fat knitted cuff at the wrist. `half` is the wrist's half width.
pub fn sleeve(ink: &mut Ink, wrist: Pt, exit: Pt, half: f32, bow: f32) {
    let u = unit(wrist, exit);
    let n = perp(u);
    let lw = ink.line;
    let cuff_len = half * 1.1;
    let c1 = off(wrist, u, cuff_len);
    let len = dist(c1, exit);
    let mid = off(lerp(c1, exit, 0.5), n, bow * len);
    let far = half * 1.55;
    let arm = blob(&[
        off(c1, n, half * 1.08),
        off(mid, n, half * 1.32),
        off(exit, n, far),
        off(off(exit, u, far), n, far * 0.4),
        off(off(exit, u, far), n, -far * 0.4),
        off(exit, n, -far),
        off(mid, n, -half * 1.32),
        off(c1, n, -half * 1.08),
        off(c1, u, -half * 0.3),
    ]);
    ink.shape_with(&arm, SLEEVE, lw * 1.15, |ink, m| {
        // Shadow side and a few leather creases, a soft gleam on the lit edge.
        ink.fill_in(&taper(off(c1, n, -half * 0.9), off(exit, n, -far * 0.9), half * 0.55, far * 0.6), SLEEVE - 0.06, m);
        for (t, k) in [(0.22f32, 0.75f32), (0.42, 0.9), (0.66, 0.7)] {
            let p = off(lerp(c1, exit, t), n, bow * len * (1.0 - (2.0 * t - 1.0).powi(2)));
            let a = off(p, n, half * 1.0);
            let b = off(off(p, u, half * 0.3), n, -half * k);
            ink.curve_in(a, off(lerp(a, b, 0.5), u, half * 0.45), b, lw * 0.55, INK, m);
        }
        let g0 = off(off(c1, u, half * 0.4), n, half * 0.72);
        let g1 = off(lerp(c1, exit, 0.75), n, far * 0.8);
        ink.curve_in(g0, off(mid, n, half * 1.0), g1, lw * 1.0, MID - 0.02, m);
    });
    // The knitted cuff: a fat ribbed band, slightly wider than the wrist.
    let cuff = blob(&[
        off(wrist, n, half * 1.02),
        off(lerp(wrist, c1, 0.5), n, half * 1.16),
        off(c1, n, half * 1.14),
        off(c1, u, half * 0.25),
        off(c1, n, -half * 1.14),
        off(lerp(wrist, c1, 0.5), n, -half * 1.16),
        off(wrist, n, -half * 1.02),
        off(wrist, u, -half * 0.2),
    ]);
    ink.shape_with(&cuff, CUFF, lw * 1.05, |ink, m| {
        ink.fill_in(&taper(off(wrist, n, -half * 0.8), off(c1, n, -half * 0.8), half * 0.5, half * 0.5), CUFF - 0.1, m);
        for i in 1..8 {
            let t = i as f32 / 8.0 * 2.0 - 1.0;
            ink.curve_in(off(wrist, n, half * 1.05 * t), off(off(lerp(wrist, c1, 0.5), n, half * 1.2 * t), u, half * 0.1), off(c1, n, half * 1.15 * t), lw * 0.42, DARK, m);
        }
        ink.curve_in(off(wrist, n, half * 0.7), off(lerp(wrist, c1, 0.5), n, half * 0.95), off(c1, n, half * 0.75), lw * 0.55, PALE, m);
    });
}

// ---- The grip hand -------------------------------------------------------------------------------------------------

/// A right hand closed round a grip, posed by the grip's near face.
pub struct GripHand {
    /// The near face of the grip on screen: top-front, top-back, bottom-back, bottom-front. The fingers stack from the
    /// top edge to the bottom edge and wrap round the front edge.
    pub face: [Pt; 4],
    /// Where the index fingertip rests on the trigger; `None` curls the index finger round the grip with the others.
    pub trigger: Option<Pt>,
    /// Where the thumb's tip lies, forward along the near side above the fingers.
    pub thumb_tip: Pt,
    /// The heel and back of the hand: centre and radii (screen). With `web_heel` only the radii count (in hand
    /// units): the heel then sits behind the grip's back edge.
    pub heel: (Pt, f32, f32),
    /// The point past the frame's edge the forearm runs to; the wrist sits on the heel's edge towards it.
    pub arm_exit: Pt,
    /// The thumb's length in hand units.
    pub thumb_len: f32,
    /// How the forearm bows (fraction of its length, sideways).
    pub bow: f32,
    /// The sleeve's half-width at the cuff, in hand units (1.3 for a forearm seen at the hand's distance).
    pub arm: f32,
    /// The heel joins the web behind the grip's top (a pistol grip); false for a fist round a handle running into the
    /// screen (the knife), whose heel sits at the handle's end.
    pub web_heel: bool,
    /// Sprite pixels per hand unit: a finger is about one unit thick. `GripHand::unit_for(face)` fits three fingers
    /// to the face's height.
    pub k: f32,
    /// 0 relaxed, 1 squeezing (the shot): fingers fatter and tighter.
    pub tense: f32,
}

impl GripHand {
    /// The hand unit that stacks three fingers down the grip face `face`.
    pub fn unit_for(face: &[Pt; 4]) -> f32 {
        dist(lerp(face[0], face[1], 0.5), lerp(face[3], face[2], 0.5)) / 3.0
    }

    /// The whole hand.
    pub fn draw(&self, ink: &mut Ink) {
        self.draw_hand(ink);
        self.draw_thumb(ink);
    }

    fn axes(&self) -> (Pt, Pt) {
        let [tf, tb, bb, bf] = self.face;
        (unit(lerp(tf, tb, 0.5), lerp(bf, bb, 0.5)), unit(lerp(tf, bf, 0.5), lerp(tb, bb, 0.5)))
    }

    /// Heel centre and radii on screen.
    fn heel_at(&self) -> (Pt, f32, f32) {
        if self.web_heel {
            let (_, back) = self.axes();
            let (_, rx, ry) = self.heel;
            (off(lerp(self.face[1], self.face[2], 0.62), back, 0.85 * self.k), rx * self.k, ry * self.k)
        } else {
            self.heel
        }
    }

    fn wrist(&self) -> Pt {
        let (hc, rx, ry) = self.heel_at();
        if self.web_heel {
            off(hc, unit(hc, self.arm_exit), ry * 0.95)
        } else {
            // A fist round a handle: the back of the fist runs from `heel` towards the arm, a sausage `rx` long.
            off(hc, unit(hc, self.arm_exit), rx)
        }
    }

    fn web(&self) -> Pt {
        let (down, back) = self.axes();
        off(off(self.face[1], back, 0.35 * self.k), down, 0.15 * self.k)
    }

    /// Sleeve, heel, fingers and index finger: everything but the thumb, which lies over the frame (draw what sits
    /// between them, such as a trigger guard, in between).
    pub fn draw_hand(&self, ink: &mut Ink) {
        let lw = ink.line;
        let k = self.k;
        let [tf, tb, bb, bf] = self.face;
        let (down, back) = self.axes();
        // The shadow side of a finger lying along the face is down the grip.
        let shade = down;

        // Forearm and cuff, behind everything.
        let (hc, rx, ry) = self.heel_at();
        let wrist = self.wrist();
        sleeve(ink, wrist, self.arm_exit, self.arm * k, self.bow);

        // Heel and back of the hand: a soft mass from the web round the heel's centre to the wrist.
        let web = self.web();
        let wn = perp(unit(wrist, self.arm_exit));
        let heel = if self.web_heel {
            let mut pts = vec![web];
            for i in 0..7 {
                let a = -1.9 + i as f32 * 0.62;
                pts.push((hc.0 + a.cos() * rx, hc.1 + a.sin() * ry));
            }
            pts.push(off(wrist, wn, 1.25 * k));
            pts.push(off(wrist, wn, -1.25 * k));
            // Over the grip's back strap, so the hand closes round it.
            pts.push(off(lerp(tb, bb, 0.78), back, -0.45 * k));
            pts.push(off(lerp(tb, bb, 0.3), back, -0.45 * k));
            blob(&pts)
        } else {
            taper(hc, wrist, ry, 1.2 * k)
        };
        ink.shape_with(&heel, SKIN, lw * 1.15, |ink, m| {
            ink.fill_in(&oval(hc.0 + rx * 0.4, hc.1 + ry * 0.45, rx * 0.95, ry * 0.75), SKIN_SHADE, m);
            // Tendons fanning from the wrist up towards the knuckles, and the knuckle ridge: a crease and a gleam per
            // finger where the hand turns round the grip's back.
            for i in 0..3 {
                let t = 0.25 + i as f32 * 0.24;
                let a = lerp(wrist, hc, 0.3);
                let b = off(lerp(tb, bb, t), back, 0.55 * k);
                ink.curve_in(off(a, wn, (i as f32 - 1.0) * 0.35 * k), lerp(a, b, 0.5), b, lw * 0.28, SKIN_DEEP, m);
                let kc = off(lerp(tb, bb, t + 0.04), back, 0.15 * k);
                ink.curve_in(off(kc, down, -0.32 * k), off(kc, back, 0.28 * k), off(kc, down, 0.32 * k), lw * 0.4, INK, m);
            }
            ink.curve_in(off(hc, (-0.6, -0.6), rx * 0.55), off(hc, (0.0, -1.0), ry * 0.7), off(hc, (0.7, -0.5), rx * 0.6), lw * 0.55, GLOW * 0.9, m);
        });

        // The three lower fingers (four with the index curled), from the bottom up so each overlaps the one below.
        let n_fingers = if self.trigger.is_some() { 3 } else { 4 };
        let first = if self.trigger.is_some() { 1 } else { 0 };
        let rows: Vec<f32> = (0..n_fingers).map(|i| 0.17 + (i + first) as f32 * 0.235).collect();
        let mut below: Option<(Path, f32)> = None;
        for (j, &s) in rows.iter().enumerate().rev() {
            let finger = j + first; // 0 index .. 3 pinky
            let r = (0.5 - finger as f32 * 0.045) * k * (1.0 + 0.08 * self.tense);
            let front = lerp(tf, bf, s);
            let backp = lerp(tb, bb, s);
            // The knuckle bulging round the front edge, then the finger lying across the face towards the back.
            let knuckle = off(off(front, back, -0.35 * k), down, -0.05 * k);
            let joint = off(lerp(front, backp, 0.22 + 0.04 * self.tense), down, 0.08 * k);
            let reach = 0.62 - finger as f32 * 0.05 - 0.06 * self.tense;
            let tip = off(lerp(front, backp, reach), down, 0.22 * k);
            let p = digit(knuckle, joint, tip, r, r * 0.92);
            // Contact shadow on the finger below.
            if let Some((ref lower, lr)) = below {
                let sh = taper(off(knuckle, down, r * 0.55), off(tip, down, r * 0.55), r, r * 0.9);
                let m = ink.mask(lower);
                ink.fill_in(&sh, SKIN_DEEP, &m);
                let _ = lr;
            }
            skin_shape(ink, &p, (knuckle, tip), r, shade, lw * 0.95, |ink, m| {
                // The knuckle's bump and crease, the middle joint's crease, the fingertip's pad line.
                ink.curve_in(off(knuckle, back, 0.25 * r), off(off(knuckle, back, 0.65 * r), down, -0.2 * r), off(knuckle, down, r * 0.95), lw * 0.4, INK, m);
                let jn = perp(unit(knuckle, tip));
                ink.curve_in(off(joint, jn, r * 0.85), off(joint, back, r * 0.28), off(joint, jn, -r * 0.85), lw * 0.4, INK, m);
                ink.dot(off(knuckle, down, -0.25 * r).0, off(knuckle, down, -0.25 * r).1, r * 0.2, GLOW * 0.95);
            });
            below = Some((p, r));
        }

        // The index finger: from its knuckle at the top of the front edge, forward along the frame and down into the
        // trigger guard.
        if let Some(trig) = self.trigger {
            let r = 0.5 * k * (1.0 + 0.06 * self.tense);
            let knuckle = off(off(tf, back, -0.2 * k), down, 0.02 * k);
            let fwd = unit(tb, tf);
            let joint = off(off(lerp(knuckle, trig, 0.6), fwd, 0.15 * k), down, -0.35 * k);
            let tip = off(trig, down, 0.1 * k * (1.0 - self.tense));
            let p = digit(knuckle, joint, tip, r, r * 0.9);
            if let Some((ref lower, _)) = below {
                let m = ink.mask(lower);
                ink.fill_in(&taper(off(knuckle, down, r * 0.6), off(joint, down, r * 0.6), r, r), SKIN_DEEP, &m);
            }
            skin_shape(ink, &p, (knuckle, joint), r, shade, lw * 0.95, |ink, m| {
                let jn = perp(unit(knuckle, joint));
                ink.curve_in(off(joint, jn, r * 0.9), off(joint, fwd, -r * 0.3), off(joint, jn, -r * 0.9), lw * 0.4, INK, m);
                ink.curve_in(off(knuckle, back, 0.3 * r), off(knuckle, down, -0.6 * r), off(knuckle, fwd, 0.4 * r), lw * 0.4, INK, m);
            });
        }

    }

    /// The thumb: out of the web behind the grip, forward along the near side above the fingers.
    pub fn draw_thumb(&self, ink: &mut Ink) {
        let lw = ink.line;
        let k = self.k;
        let (down, back) = self.axes();
        let shade = down;
        let web = self.web();
        let tr = 0.4 * k * (1.0 + 0.06 * self.tense);
        let base = off(off(web, back, 0.1 * k), down, 0.35 * k);
        // At most a thumb's length (3 units) towards the requested tip.
        let tip = off(base, unit(base, self.thumb_tip), dist(base, self.thumb_tip).min(self.thumb_len * k));
        let tu = unit(base, tip);
        let tn = perp(tu);
        // Bend it a little upwards (towards -down) at the joint, the period's springy thumb.
        let up = if dot2(tn, down) > 0.0 { (-tn.0, -tn.1) } else { tn };
        let joint = off(lerp(base, tip, 0.5), up, 0.25 * k);
        let p = digit(base, joint, tip, tr, tr * 0.82);
        skin_shape(ink, &p, (base, tip), tr, shade, lw * 1.05, |ink, m| {
            let jn = perp(unit(base, joint));
            ink.curve_in(off(joint, jn, tr * 0.9), off(joint, tu, -tr * 0.3), off(joint, jn, -tr * 0.9), lw * 0.42, INK, m);
            // The thumbnail: a small rounded plate near the tip, on the lit (upper) side.
            let nc = off(off(tip, tu, -tr * 0.55), up, tr * 0.25);
            let nail = taper(off(nc, tu, -tr * 0.4), off(nc, tu, tr * 0.25), tr * 0.42, tr * 0.36);
            ink.fill_in(&nail, PAPER, m);
            ink.stroke_in(&nail, lw * 0.35, INK, m);
        });
    }
}

fn dot2(a: Pt, b: Pt) -> f32 {
    a.0 * b.0 + a.1 * b.1
}

// ---- The support hand ----------------------------------------------------------------------------------------------

/// A left hand cupping a forend from below: the palm under it, four fingers curling up its near side (stacked along
/// the gun, smallest nearest the eye... reversed: the index furthest forward), the thumb's tip over the far side, the
/// wrist and sleeve dropping away to `arm_exit`.
pub struct SupportHand {
    /// The forend's near-side bottom edge on screen, from back to front (where the fingers start curling up).
    pub edge: (Pt, Pt),
    /// Screen direction "up the near side" of the forend (towards its top).
    pub up: Pt,
    /// How far the fingers climb (sprite pixels).
    pub climb: f32,
    pub arm_exit: Pt,
    pub k: f32,
    pub tense: f32,
}

impl SupportHand {
    pub fn draw(&self, ink: &mut Ink) {
        let lw = ink.line;
        let k = self.k;
        let (eb, ef) = self.edge;
        let along = unit(eb, ef);
        let down = (-self.up.0, -self.up.1);
        let mid = lerp(eb, ef, 0.5);
        let palm_c = off(mid, down, 1.0 * k);
        let wrist = off(off(palm_c, down, 1.5 * k), along, -0.3 * k);
        sleeve(ink, wrist, self.arm_exit, 1.3 * k, -0.06);
        // The palm and heel under the forend: a full rounded mass, at least as wide as the four fingers.
        let palm = blob(&[
            off(mid, along, -1.75 * k),
            off(off(mid, along, -0.6 * k), down, -0.15 * k),
            off(off(mid, along, 0.8 * k), down, -0.1 * k),
            off(off(mid, along, 1.8 * k), down, 0.35 * k),
            off(off(palm_c, along, 1.5 * k), down, 0.9 * k),
            off(wrist, along, 1.2 * k),
            off(wrist, along, -1.2 * k),
            off(off(palm_c, along, -1.6 * k), down, 0.5 * k),
        ]);
        ink.shape_with(&palm, SKIN, lw * 1.1, |ink, m| {
            ink.fill_in(&oval(palm_c.0 + along.0 * k * 0.6 + down.0 * k * 0.6, palm_c.1 + along.1 * k * 0.6 + down.1 * k * 0.6, 1.8 * k, 1.1 * k), SKIN_SHADE, m);
            ink.curve_in(off(off(mid, along, -1.2 * k), down, 0.7 * k), off(palm_c, down, 0.2 * k), off(off(mid, along, 1.2 * k), down, 0.8 * k), lw * 0.35, SKIN_DEEP, m);
            ink.curve_in(off(off(mid, along, -1.3 * k), down, 0.25 * k), off(mid, down, 0.1 * k), off(off(mid, along, 0.9 * k), down, 0.2 * k), lw * 0.6, GLOW * 0.95, m);
        });
        // Four fingers curling up the near side, back (pinky) first so the forward ones overlap.
        let mut below: Option<Path> = None;
        for i in (0..4).rev() {
            let r = (0.48 - (3 - i) as f32 * 0.035) * k * (1.0 + 0.08 * self.tense);
            let base = off(off(mid, along, (i as f32 - 1.5) * 0.86 * k), down, 0.25 * k);
            let joint = off(off(base, self.up, self.climb * 0.5), along, 0.12 * k);
            let tip = off(off(base, self.up, self.climb * (0.92 - 0.1 * (3 - i) as f32 / 3.0)), along, -0.2 * k);
            let p = digit(base, joint, tip, r, r * 0.9);
            if let Some(ref lower) = below {
                let m = ink.mask(lower);
                ink.fill_in(&taper(off(base, along, -r * 0.6), off(tip, along, -r * 0.6), r, r), SKIN_DEEP, &m);
            }
            skin_shape(ink, &p, (base, tip), r, (-along.0, -along.1), lw * 0.95, |ink, m| {
                let jn = perp(unit(base, joint));
                ink.curve_in(off(joint, jn, r * 0.85), off(joint, self.up, -r * 0.3), off(joint, jn, -r * 0.85), lw * 0.4, INK, m);
                let tn = perp(unit(joint, tip));
                ink.curve_in(off(tip, tn, r * 0.7), off(tip, self.up, -r * 0.5), off(tip, tn, -r * 0.7), lw * 0.32, SKIN_DEEP, m);
            });
            below = Some(p);
        }
    }
}
