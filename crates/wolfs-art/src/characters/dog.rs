//! The guard dog: lean, black and tan, spiked collar, ears up, teeth showing. Designed in its 32x24 frame, feet on
//! row 24; the side view faces screen-right.

use tiny_skia::Transform;
use wolfs_render::sprites::{DEATH_STAGES, Pose, View};

use super::ink::{INK, P, Sketch, rot, squash};

const COAT: f32 = 0.17;
const COAT_FAR: f32 = 0.1;
const TAN: f32 = 0.55;
const PAPER: f32 = 0.97;
const SPIKE: f32 = 0.88;

pub fn draw(view: View, pose: Pose) -> Sketch {
    let mut sk = Sketch::new(0.38, 0.55);
    let id = Transform::identity();
    match (view, pose) {
        (_, Pose::Death(s)) if s + 1 >= DEATH_STAGES => lying(&mut sk),
        (_, Pose::Death(0)) => {
            front(&mut sk, id.pre_translate(0.0, -1.2).pre_concat(squash(0.95, 1.06, (16.0, 24.0))), Face::Dead, true);
            sk.xf = id;
            sk.star((22.0, 13.0), 3.0, 1.3, 7, 0.4, PAPER);
        }
        (_, Pose::Death(_)) => {
            front(&mut sk, id.pre_translate(1.6, 0.0).pre_concat(rot(-32.0, (14.0, 23.6))).pre_concat(squash(0.84, 0.84, (16.0, 24.0))), Face::Dead, true);
            sk.xf = id;
            for (i, c) in [(20.0, 3.0), (25.0, 5.6), (16.2, 2.4)].iter().enumerate() {
                sk.star(*c, 1.4, 0.6, 5, i as f32, PAPER);
            }
        }
        (_, Pose::Pain) => {
            front(&mut sk, id.pre_concat(squash(1.08, 0.92, (16.0, 24.0))), Face::Yelp, true);
            sk.xf = id;
            sk.star((20.6, 15.6), 2.4, 1.0, 7, 0.3, PAPER);
        }
        (_, Pose::Aim) => front(&mut sk, id, Face::Snarl, false),
        (_, Pose::Fire) => front(&mut sk, id, Face::Bite, false),
        (View::Front, p) => {
            let bob = walk_bob(p);
            front(&mut sk, id.pre_translate(0.0, bob), Face::Growl, false);
        }
        (View::Side, p) => side(&mut sk, p),
        (View::Back, p) => back(&mut sk, p),
    }
    sk
}

fn walk_bob(p: Pose) -> f32 {
    match p {
        Pose::Walk(0) => -0.8,
        Pose::Walk(_) => 0.5,
        _ => 0.0,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Face {
    Growl,
    Snarl,
    Bite,
    Yelp,
    Dead,
}

fn paw(sk: &mut Sketch, c: P, grey: f32) {
    sk.blob(&[(c.0 - 1.5, c.1 + 0.4), (c.0 - 1.1, c.1 - 0.9), (c.0 + 1.2, c.1 - 0.9), (c.0 + 1.6, c.1 + 0.4), (c.0, c.1 + 0.8)], grey);
    sk.line(&[(c.0 - 0.3, c.1 - 0.2), (c.0 - 0.3, c.1 + 0.6)], 0.2).line(&[(c.0 + 0.5, c.1 - 0.2), (c.0 + 0.5, c.1 + 0.6)], 0.2);
}

/// Spiked collar round the neck, from `a` to `b` (the visible arc).
fn collar(sk: &mut Sketch, pts: &[P], spikes: &[P]) {
    sk.limb(pts, 1.4, 0.06).inner();
    for &s in spikes {
        sk.poly(&[(s.0 - 0.5, s.1), (s.0, s.1 - 1.2), (s.0 + 0.5, s.1)], SPIKE).inner().rimmed(0.2);
    }
}

// ---- Front (facing the viewer) -------------------------------------------------------------------------------------

fn front(sk: &mut Sketch, xf: Transform, face: Face, splayed: bool) {
    sk.xf = xf;
    // Hind paws behind the chest.
    paw(sk, (10.6, 22.8), COAT_FAR);
    paw(sk, (21.4, 22.8), COAT_FAR);
    // Chest and shoulders.
    sk.blob(&[(10.2, 12.0), (16.0, 10.4), (21.8, 12.0), (22.8, 16.8), (19.6, 20.6), (16.0, 21.4), (12.4, 20.6), (9.2, 16.8)], COAT);
    sk.spot(&[(13.0, 14.6), (16.0, 13.4), (19.0, 14.6), (18.0, 18.6), (16.0, 19.6), (14.0, 18.6)], TAN);
    sk.brush(&[(14.6, 15.6), (15.2, 17.4)], 0.35).brush(&[(17.4, 15.6), (16.8, 17.4)], 0.35);
    // Front legs: tan below the elbow.
    let (l, r) = if splayed { ((11.0, 23.0), (21.0, 23.0)) } else { ((13.4, 23.0), (18.6, 23.0)) };
    sk.limb(&[(13.4, 16.6), (13.0, 19.6), (l.0, l.1 - 1.2)], 2.8, COAT);
    sk.limb(&[(18.6, 16.6), (19.0, 19.6), (r.0, r.1 - 1.2)], 2.8, COAT);
    sk.limb(&[(13.0, 19.6), (l.0, l.1 - 1.2)], 2.0, TAN).inner().rimmed(0.0);
    sk.limb(&[(19.0, 19.6), (r.0, r.1 - 1.2)], 2.0, TAN).inner().rimmed(0.0);
    paw(sk, l, TAN);
    paw(sk, r, TAN);
    // Head: lowered and hackles up when snarling, thrust forward and bigger on the bite.
    let head_xf = match face {
        Face::Snarl => xf.pre_translate(0.0, 1.6),
        Face::Bite => xf.pre_translate(0.0, 0.6).pre_concat(squash(1.16, 1.16, (16.0, 9.0))),
        Face::Yelp => xf.pre_concat(rot(-8.0, (16.0, 10.0))),
        _ => xf,
    };
    if face == Face::Snarl {
        // Hackles: a spiky ridge over the shoulders.
        sk.xf = xf;
        sk.poly(&[(10.4, 11.8), (11.4, 8.8), (12.6, 11.0), (13.8, 8.2), (15.0, 10.6), (16.0, 7.8), (17.0, 10.6), (18.2, 8.2), (19.4, 11.0), (20.6, 8.8), (21.6, 11.8)], COAT);
    }
    sk.xf = head_xf;
    collar(sk, &[(11.0, 11.6), (16.0, 12.8), (21.0, 11.6)], &[(12.4, 11.6), (14.6, 12.3), (17.4, 12.3), (19.6, 11.6)]);
    // Ears: tall and pointed, flat back in pain.
    if matches!(face, Face::Yelp | Face::Dead) {
        sk.poly(&[(11.4, 6.4), (6.6, 4.4), (12.4, 4.4)], COAT).poly(&[(20.6, 6.4), (25.4, 4.4), (19.6, 4.4)], COAT);
    } else {
        sk.poly(&[(11.2, 6.0), (9.8, 1.6), (14.0, 4.0)], COAT).poly(&[(20.8, 6.0), (22.2, 1.6), (18.0, 4.0)], COAT);
        sk.spot(&[(11.4, 4.8), (10.4, 2.2), (12.6, 4.0)], 0.4).spot(&[(20.6, 4.8), (21.6, 2.2), (19.4, 4.0)], 0.4);
    }
    sk.blob(&[(11.6, 4.6), (16.0, 3.6), (20.4, 4.6), (21.6, 8.0), (19.8, 11.6), (16.0, 13.2), (12.2, 11.6), (10.4, 8.0)], COAT);
    // Tan muzzle and the eyebrow pips.
    sk.spot(&[(13.0, 9.0), (16.0, 8.0), (19.0, 9.0), (18.6, 11.8), (16.0, 12.8), (13.4, 11.8)], TAN);
    sk.dot((13.4, 5.6), 0.8, 0.5, TAN).dot((18.6, 5.6), 0.8, 0.5, TAN);
    match face {
        Face::Yelp => {
            sk.brush(&[(12.6, 7.2), (13.8, 6.6), (15.0, 7.2)], 0.55).brush(&[(17.0, 7.2), (18.2, 6.6), (19.4, 7.2)], 0.55);
        }
        Face::Dead => {
            for c in [(13.8, 7.0), (18.2, 7.0)] {
                sk.brush(&[(c.0 - 0.9, c.1 - 0.8), (c.0 + 0.9, c.1 + 0.8)], 0.5).brush(&[(c.0 - 0.9, c.1 + 0.8), (c.0 + 0.9, c.1 - 0.8)], 0.5);
            }
        }
        _ => {
            // Slit eyes under a V of brow: mean.
            for (c, s) in [((13.8, 7.0), -1.0f32), ((18.2, 7.0), 1.0)] {
                sk.spot(&[(c.0 - 1.2, c.1 + 0.2 * s), (c.0, c.1 - 0.55), (c.0 + 1.2, c.1 - 0.2 * s), (c.0, c.1 + 0.5)], PAPER);
                sk.dot((c.0 - s * 0.3, c.1), 0.42, 0.48, INK);
                sk.brush(&[(c.0 - s * 1.8, c.1 - 1.6), (c.0 + s * 1.2, c.1 - 0.5)], 0.75);
            }
        }
    }
    // Nose.
    sk.oval((16.0, 9.0), 1.4, 1.0, 0.05).inner().rimmed(0.25);
    sk.dot((15.6, 8.7), 0.45, 0.22, 0.6);
    match face {
        Face::Growl => {
            sk.brush(&[(13.4, 11.2), (16.0, 10.6), (18.6, 11.2)], 0.5);
            sk.poly(&[(14.2, 11.0), (14.6, 12.4), (15.0, 10.9)], PAPER).inner().rimmed(0.15);
            sk.poly(&[(17.0, 10.9), (17.4, 12.4), (17.8, 11.0)], PAPER).inner().rimmed(0.15);
        }
        Face::Snarl => {
            // Lips pulled back from a row of teeth.
            sk.blob(&[(12.8, 10.6), (16.0, 10.0), (19.2, 10.6), (18.6, 12.4), (16.0, 12.8), (13.4, 12.4)], 0.08).inner().rimmed(0.3);
            sk.poly(&[(13.2, 10.6), (13.8, 12.0), (14.4, 10.5), (15.2, 11.6), (16.0, 10.4), (16.8, 11.6), (17.6, 10.5), (18.2, 12.0), (18.8, 10.6)], PAPER).inner().rimmed(0.12);
            sk.brush(&[(12.6, 9.8), (13.6, 9.0)], 0.4).brush(&[(19.4, 9.8), (18.4, 9.0)], 0.4);
        }
        Face::Bite => {
            // Jaws wide: dark mouth, fangs top and bottom, a tongue.
            sk.blob(&[(12.0, 10.0), (16.0, 9.8), (20.0, 10.0), (19.6, 14.6), (16.0, 16.2), (12.4, 14.6)], 0.06).inner().rimmed(0.35);
            sk.spot(&[(14.2, 13.8), (16.0, 12.8), (17.8, 13.8), (16.0, 15.4)], 0.55);
            sk.poly(&[(12.8, 10.2), (13.4, 12.2), (14.0, 10.1)], PAPER).inner().rimmed(0.12);
            sk.poly(&[(18.0, 10.1), (18.6, 12.2), (19.2, 10.2)], PAPER).inner().rimmed(0.12);
            sk.poly(&[(13.6, 14.6), (14.2, 12.8), (14.8, 14.9)], PAPER).inner().rimmed(0.12);
            sk.poly(&[(17.2, 14.9), (17.8, 12.8), (18.4, 14.6)], PAPER).inner().rimmed(0.12);
            sk.xf = xf;
            for (p, q) in [((7.0, 7.0), (4.4, 6.0)), ((7.0, 10.4), (4.0, 10.4)), ((25.0, 7.0), (27.6, 6.0)), ((25.0, 10.4), (28.0, 10.4))] {
                sk.brush(&[p, q], 0.55);
            }
        }
        Face::Yelp => {
            sk.oval((16.0, 11.8), 1.2, 1.2, 0.08).inner().rimmed(0.3);
        }
        Face::Dead => {
            sk.oval((17.4, 12.8), 0.8, 1.4, 0.6).inner().rimmed(0.3);
            sk.brush(&[(13.6, 11.4), (18.4, 11.4)], 0.45);
        }
    }
}

// ---- Side (facing screen-right) -----------------------------------------------------------------------------------

fn side(sk: &mut Sketch, pose: Pose) {
    let bob = walk_bob(pose);
    let body = Transform::from_translate(0.0, bob);
    // Paw positions: (front far, front near, hind far, hind near).
    let (ff, fnr, hf, hn) = match pose {
        Pose::Walk(0) => ((23.0, 23.0), (25.4, 22.4), (7.0, 23.0), (4.8, 22.4)),
        Pose::Walk(_) => ((18.2, 23.2), (19.6, 22.0), (12.2, 23.2), (13.6, 22.2)),
        _ => ((19.4, 23.0), (21.2, 23.0), (9.8, 23.0), (8.2, 23.0)),
    };
    sk.xf = Transform::identity();
    // Far legs.
    sk.limb(&[(19.0, 15.0 + bob), (ff.0 - 0.2, 19.4), (ff.0, ff.1 - 1.0)], 2.2, COAT_FAR);
    sk.limb(&[(11.0, 14.4 + bob), (9.6 + (hf.0 - 9.8) * 0.5, 18.6), (hf.0, hf.1 - 1.0)], 2.4, COAT_FAR);
    paw(sk, ff, COAT_FAR);
    paw(sk, hf, COAT_FAR);
    sk.xf = body;
    // Docked tail.
    sk.limb(&[(7.6, 11.8), (5.6, 9.8), (5.0, 8.6)], 1.6, COAT);
    // Body: deep chest, tucked waist, rump.
    sk.blob(&[(7.4, 11.6), (12.0, 10.6), (17.0, 10.8), (20.6, 10.0), (22.6, 12.4), (21.8, 16.8), (17.4, 15.4), (13.0, 13.8), (9.4, 15.6), (6.8, 14.2)], COAT);
    sk.spot(&[(19.0, 14.4), (21.6, 13.2), (21.4, 16.2), (18.8, 15.6)], TAN);
    sk.brush(&[(9.8, 11.6), (11.6, 14.4)], 0.35).brush(&[(14.0, 11.8), (14.4, 13.4)], 0.3);
    sk.xf = Transform::identity();
    // Near legs: tan below the knee.
    sk.limb(&[(20.6, 15.0 + bob), (fnr.0 - 0.4, 19.0), (fnr.0, fnr.1 - 1.0)], 2.4, COAT);
    sk.limb(&[(fnr.0 - 0.3, 19.6), (fnr.0, fnr.1 - 1.0)], 1.6, TAN).inner().rimmed(0.0);
    sk.limb(&[(9.8, 14.0 + bob), (7.4 + (hn.0 - 8.2) * 0.5, 18.4), (hn.0, hn.1 - 1.0)], 2.8, COAT);
    sk.limb(&[(7.6 + (hn.0 - 8.2) * 0.5, 19.0), (hn.0, hn.1 - 1.0)], 1.8, TAN).inner().rimmed(0.0);
    paw(sk, fnr, TAN);
    paw(sk, hn, TAN);
    sk.xf = body;
    // Neck, collar, head with a long snout.
    sk.limb(&[(19.6, 12.0), (21.6, 9.4), (23.0, 7.8)], 4.2, COAT);
    collar(sk, &[(20.0, 8.8), (21.4, 10.8), (23.4, 11.4)], &[(20.6, 9.4), (21.8, 10.8), (23.0, 11.2)]);
    sk.poly(&[(22.6, 5.6), (22.8, 2.0), (25.0, 4.8)], COAT);
    sk.spot(&[(23.0, 4.6), (23.1, 3.0), (24.2, 4.4)], 0.4);
    sk.blob(&[(21.6, 5.6), (24.4, 4.4), (26.6, 5.2), (30.2, 6.4), (30.8, 7.8), (29.8, 8.8), (26.4, 9.4), (23.4, 9.8), (21.2, 8.4)], COAT);
    sk.spot(&[(26.4, 7.2), (30.2, 7.4), (29.8, 8.6), (26.2, 9.2)], TAN);
    sk.dot((24.6, 4.8), 0.7, 0.45, TAN);
    sk.spot(&[(24.4, 6.4), (25.4, 5.8), (26.4, 6.3), (25.4, 6.9)], PAPER);
    sk.dot((25.9, 6.3), 0.38, 0.42, INK);
    sk.brush(&[(23.6, 5.2), (25.0, 5.4), (26.8, 6.2)], 0.7);
    sk.oval((30.4, 7.0), 0.8, 0.7, 0.05).inner().rimmed(0.25);
    sk.brush(&[(26.2, 8.8), (28.0, 8.6), (29.8, 8.4)], 0.45);
    sk.poly(&[(27.6, 8.6), (27.9, 9.8), (28.3, 8.5)], PAPER).inner().rimmed(0.12);
}

// ---- Back ---------------------------------------------------------------------------------------------------------

fn back(sk: &mut Sketch, pose: Pose) {
    let bob = walk_bob(pose);
    let (lift_l, lift_r) = match pose {
        Pose::Walk(0) => (1.6, 0.0),
        Pose::Walk(_) => (0.0, 1.6),
        _ => (0.0, 0.0),
    };
    sk.xf = Transform::identity();
    // Front paws peeking out ahead.
    paw(sk, (12.8, 22.4), COAT_FAR);
    paw(sk, (19.2, 22.4), COAT_FAR);
    sk.xf = Transform::from_translate(0.0, bob);
    // Head and ears beyond the back.
    sk.poly(&[(11.6, 6.2), (10.2, 1.8), (14.0, 4.6)], COAT).poly(&[(20.4, 6.2), (21.8, 1.8), (18.0, 4.6)], COAT);
    sk.blob(&[(12.0, 5.6), (16.0, 4.6), (20.0, 5.6), (20.6, 9.4), (16.0, 10.6), (11.4, 9.4)], COAT);
    collar(sk, &[(11.6, 10.0), (16.0, 11.0), (20.4, 10.0)], &[(13.0, 10.4), (16.0, 10.9), (19.0, 10.4)]);
    // Rump.
    sk.blob(&[(10.2, 11.6), (16.0, 10.4), (21.8, 11.6), (22.8, 16.2), (20.2, 19.8), (16.0, 20.6), (11.8, 19.8), (9.2, 16.2)], COAT);
    sk.brush(&[(16.0, 13.0), (16.0, 18.4)], 0.35);
    sk.limb(&[(16.0, 12.0), (16.2, 9.4), (16.8, 7.8)], 1.8, COAT);
    sk.xf = Transform::identity();
    for (x, lift, s) in [(12.0, lift_l, -1.0f32), (20.0, lift_r, 1.0)] {
        sk.limb(&[(x, 16.4 + bob), (x + s * 1.2, 19.4), (x, 22.0 - lift)], 2.8, COAT);
        sk.limb(&[(x + s * 1.0, 19.8), (x, 22.0 - lift)], 1.8, TAN).inner().rimmed(0.0);
        paw(sk, (x, 23.0 - lift), TAN);
    }
}

// ---- Lying --------------------------------------------------------------------------------------------------------

/// On its side, legs stiff in the air, tongue out, crossed-out eye.
fn lying(sk: &mut Sketch) {
    sk.xf = Transform::identity();
    // Far legs up, then the body, then the near legs.
    sk.limb(&[(10.0, 17.4), (8.6, 12.4)], 2.2, COAT_FAR);
    sk.limb(&[(19.0, 17.4), (20.6, 12.6)], 2.2, COAT_FAR);
    paw(sk, (8.4, 11.8), COAT_FAR);
    paw(sk, (20.8, 12.0), COAT_FAR);
    sk.limb(&[(6.8, 19.8), (4.0, 18.6)], 1.6, COAT);
    sk.blob(&[(6.0, 20.0), (9.6, 17.0), (16.0, 16.2), (22.0, 17.0), (24.0, 20.4), (21.4, 23.2), (14.0, 23.6), (7.4, 23.2)], COAT);
    sk.spot(&[(15.0, 17.0), (21.0, 17.6), (20.2, 19.0), (15.4, 18.6)], TAN);
    sk.limb(&[(11.6, 17.8), (11.0, 11.6)], 2.6, COAT);
    sk.limb(&[(17.4, 17.6), (18.0, 11.4)], 2.6, COAT);
    paw(sk, (11.0, 10.8), TAN);
    paw(sk, (18.0, 10.6), TAN);
    // Head on the floor, snout to the right, tongue lolling.
    sk.blob(&[(22.2, 18.6), (25.4, 17.2), (28.2, 18.0), (31.0, 19.6), (30.8, 21.0), (27.6, 22.4), (23.4, 23.0), (21.6, 21.2)], COAT);
    sk.poly(&[(22.8, 19.0), (20.6, 15.2), (24.4, 17.6)], COAT);
    sk.spot(&[(27.2, 20.4), (30.6, 20.0), (30.4, 21.0), (27.4, 21.8)], TAN);
    sk.oval((30.6, 19.6), 0.7, 0.6, 0.05).inner().rimmed(0.25);
    let e = (25.8, 19.2);
    sk.brush(&[(e.0 - 0.8, e.1 - 0.7), (e.0 + 0.8, e.1 + 0.7)], 0.45).brush(&[(e.0 - 0.8, e.1 + 0.7), (e.0 + 0.8, e.1 - 0.7)], 0.45);
    sk.blob(&[(28.0, 21.8), (29.8, 21.6), (30.2, 23.2), (28.8, 23.6)], 0.62).inner().rimmed(0.3);
    collar(sk, &[(22.0, 18.2), (21.6, 20.6), (22.4, 22.8)], &[(21.8, 19.0), (21.6, 21.2)]);
    for (i, c) in [(14.0, 7.0), (19.0, 5.0), (24.6, 9.0)].iter().enumerate() {
        sk.star(*c, 1.3, 0.55, 5, i as f32 * 0.8, PAPER);
    }
}
