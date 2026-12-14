//! The guard, the soldier and Hans Ratzenhuber: one rubber-hose heavy in three outfits. Drawn in the guard's 32x48
//! design grid (centre x 16, feet on row 48); the soldier's frame is 4 units wider and the boss is drawn 7/6 bigger.

use tiny_skia::Transform;
use wolfs_render::sprites::{DEATH_STAGES, Pose, View, enemy_frame_px};
use wolfs_sim::sim::ActorKind;

use super::ink::{INK, P, Sketch, rot, squash};

const SKIN: f32 = 0.86;
const SKIN_SHADE: f32 = 0.7;
const STUBBLE: f32 = 0.66;
const PAPER: f32 = 0.97;
const GLOVE: f32 = 0.95;
const METAL: f32 = 0.13;
const SHINE: f32 = 0.72;
/// Ratzenhuber's pistol is nickel-plated: light metal that shows against his dark greatcoat.
const NICKEL: f32 = 0.7;

#[derive(Clone, Copy, PartialEq)]
enum Kit {
    Guard,
    Soldier,
    Boss,
}

/// The outfit's greys and proportions.
#[derive(Clone, Copy)]
struct Look {
    kit: Kit,
    /// Torso half-width factor.
    broad: f32,
    coat: f32,
    coat_dark: f32,
    legs: f32,
    boots: f32,
    hat: f32,
    band: f32,
}

fn look(kind: ActorKind) -> Look {
    match kind {
        ActorKind::Soldier => Look { kit: Kit::Soldier, broad: 1.14, coat: 0.66, coat_dark: 0.5, legs: 0.4, boots: 0.1, hat: 0.5, band: 0.26 },
        ActorKind::Boss => Look { kit: Kit::Boss, broad: 1.1, coat: 0.3, coat_dark: 0.2, legs: 0.24, boots: 0.07, hat: 0.3, band: 0.12 },
        _ => Look { kit: Kit::Guard, broad: 1.0, coat: 0.56, coat_dark: 0.44, legs: 0.38, boots: 0.1, hat: 0.4, band: 0.16 },
    }
}

/// The pistol's metal grey: dark blued steel against the guard's grey coat, nickel against the boss's dark one.
fn pistol_metal(lk: Look) -> f32 {
    if lk.kit == Kit::Boss { NICKEL } else { METAL }
}

#[derive(Clone, Copy, PartialEq)]
enum Arms {
    /// At the sides; the guard and boss carry the pistol at the low ready, the soldier his gun across the body.
    Carry,
    /// Weapon pointed at the viewer.
    Aim,
    /// Flung up and out (pain, the death throw).
    Flail,
}

#[derive(Clone, Copy, PartialEq)]
enum Eyes {
    Glare,
    /// One eye shut along the sights.
    Squint,
    /// Shock: round whites, pin pupils.
    Wide,
    Crossed,
}

#[derive(Clone, Copy, PartialEq)]
enum Mouth {
    Scowl,
    Grit,
    Open,
}

/// Everything a front frame varies.
#[derive(Clone, Copy)]
struct Act {
    /// Foot lift, screen-left and screen-right foot.
    lift: [f32; 2],
    /// Upper body offset (negative = up).
    bob: f32,
    /// Arm swing: + brings the screen-left arm forward.
    swing: f32,
    arms: Arms,
    eyes: Eyes,
    mouth: Mouth,
    /// The hat knocked off: offset and turn in degrees.
    hat_off: Option<(f32, f32, f32)>,
    fire: bool,
    /// Ink stress lines round the head.
    shock: bool,
}

const CALM: Act = Act {
    lift: [0.0, 0.0],
    bob: 0.0,
    swing: 0.0,
    arms: Arms::Carry,
    eyes: Eyes::Glare,
    mouth: Mouth::Scowl,
    hat_off: None,
    fire: false,
    shock: false,
};

/// Walk cycle: frame 0 springs up on the screen-left foot lifted, frame 1 sinks onto it.
fn gait(pose: Pose) -> Act {
    match pose {
        Pose::Walk(0) => Act { lift: [2.6, 0.0], bob: -1.0, swing: 1.0, ..CALM },
        Pose::Walk(_) => Act { lift: [0.0, 2.6], bob: 0.6, swing: -1.0, ..CALM },
        _ => CALM,
    }
}

/// Places the shared 32x48 drawing in the kind's frame.
fn base(kind: ActorKind) -> Transform {
    let (fw, fh) = enemy_frame_px(kind);
    // The boss stands a little short of his frame so his tall cap clears the top.
    let s = if kind == ActorKind::Boss { fh / 49.5 } else { fh / 48.0 };
    Transform::from_translate(fw / 2.0, fh).pre_scale(s, s).pre_translate(-16.0, -48.0)
}

pub fn draw(kind: ActorKind, view: View, pose: Pose) -> Sketch {
    let lk = look(kind);
    let b = base(kind);
    let mut sk = Sketch::new(0.42, 0.62);
    match (view, pose) {
        (_, Pose::Death(s)) if s + 1 >= DEATH_STAGES => lying(&mut sk, b, lk),
        (_, Pose::Death(0)) => {
            let act = Act { arms: Arms::Flail, eyes: Eyes::Crossed, mouth: Mouth::Open, hat_off: Some((-6.4, 0.8, -30.0)), shock: true, lift: [0.0, 1.6], bob: -0.6, ..CALM };
            front(&mut sk, b.pre_concat(squash(0.92, 1.0, (16.0, 48.0))), lk, act);
            impact(&mut sk, b, (16.0, 26.0), 3.6);
        }
        (_, Pose::Death(_)) => {
            // Knees gone, keeling over sideways with stars round the head.
            let act = Act { arms: Arms::Flail, eyes: Eyes::Crossed, mouth: Mouth::Open, hat_off: Some((-1.0, 22.0, -70.0)), bob: 2.4, lift: [1.4, 1.4], ..CALM };
            let tilt = b.pre_translate(2.6, 0.0).pre_concat(rot(-20.0, (22.0, 47.0))).pre_concat(squash(0.76, 0.78, (16.0, 48.0)));
            front(&mut sk, tilt, lk, act);
            sk.xf = b;
            for (i, c) in [(11.0, 14.0), (16.0, 11.0), (7.6, 18.0)].iter().enumerate() {
                sk.star(*c, 1.6, 0.7, 5, i as f32, PAPER);
            }
        }
        (_, Pose::Pain) => {
            let act = Act { arms: Arms::Flail, eyes: Eyes::Wide, mouth: Mouth::Open, hat_off: Some((0.6, -3.2, 12.0)), shock: true, ..CALM };
            front(&mut sk, b.pre_concat(squash(1.04, 0.95, (16.0, 48.0))), lk, act);
            impact(&mut sk, b, (19.0, 27.0), 2.6);
        }
        (_, Pose::Aim) => front(&mut sk, b, lk, Act { arms: Arms::Aim, eyes: Eyes::Squint, mouth: Mouth::Grit, ..CALM }),
        (_, Pose::Fire) => {
            let act = Act { arms: Arms::Aim, eyes: Eyes::Squint, mouth: Mouth::Grit, fire: true, bob: 0.5, ..CALM };
            front(&mut sk, b, lk, act);
        }
        (View::Front, p) => front(&mut sk, b, lk, gait(p)),
        (View::Side, p) => side(&mut sk, b, lk, gait(p)),
        (View::Back, p) => back(&mut sk, b, lk, gait(p)),
    }
    sk
}

/// A white impact burst where a shot lands (ink, never blood).
fn impact(sk: &mut Sketch, b: Transform, at: P, r: f32) {
    sk.xf = b;
    sk.star(at, r, r * 0.42, 7, 0.3, PAPER);
    // A ragged core, not a regular star: on a uniform chest a five-pointed star reads as a badge.
    sk.star(at, r * 0.42, r * 0.3, 11, 0.9, 0.55).inner();
}

fn mirror_x(p: P) -> P {
    (32.0 - p.0, p.1)
}

fn sym(left: &[P]) -> Vec<P> {
    left.iter().copied().map(mirror_x).collect()
}

// ---- Front -------------------------------------------------------------------------------------------------------

fn torso_front(lk: Look) -> Vec<P> {
    let b = lk.broad;
    let x = |d: f32| 16.0 + d * b;
    let mut pts = vec![(x(-8.0), 19.8), (16.0, 18.6), (x(8.0), 19.8), (x(9.7), 23.5), (x(9.4), 28.0)];
    if lk.kit == Kit::Boss {
        // Greatcoat: flares to the shins.
        pts.extend([(x(9.4), 36.0), (x(10.6), 43.2), (16.0, 43.8), (x(-10.6), 43.2), (x(-9.4), 36.0)]);
    } else {
        pts.extend([(x(7.4), 33.2), (16.0, 34.3), (x(-7.4), 33.2)]);
    }
    pts.extend([(x(-9.4), 28.0), (x(-9.7), 23.5)]);
    pts
}

fn front(sk: &mut Sketch, b: Transform, lk: Look, a: Act) {
    let up = b.pre_translate(0.0, a.bob);
    let bw = lk.broad;
    // Legs and boots.
    sk.xf = b;
    let hip_y = 33.0 + a.bob;
    for (i, side) in [-1.0f32, 1.0].iter().enumerate() {
        let lift = a.lift[i];
        let hip = (16.0 + side * 3.3 * bw, hip_y);
        let knee = (16.0 + side * (4.6 * bw + lift * 0.5), 39.0 - lift * 0.6 + a.bob * 0.5);
        let ankle = (16.0 + side * 4.0 * bw, 44.6 - lift);
        sk.limb(&[hip, knee, ankle], 3.7, lk.legs);
        let boot = (16.0 + side * 4.8 * bw, 46.3 - lift);
        sk.blob(&[(boot.0 - 3.5, boot.1 + 0.6), (boot.0 - 2.6, boot.1 - 1.6), (boot.0 + 2.6, boot.1 - 1.6), (boot.0 + 3.5, boot.1 + 0.6), (boot.0, boot.1 + 1.6)], lk.boots);
        sk.brush(&[(boot.0 - 1.8, boot.1 - 0.7), (boot.0 + 0.6, boot.1 - 1.0)], 0.5);
        sk.dot((boot.0 - 1.2, boot.1 - 0.6), 0.9, 0.35, SHINE).inner();
    }
    // The far side of the long gun shows behind the body.
    sk.xf = up;
    let carry_gun = lk.kit == Kit::Soldier && a.arms == Arms::Carry;
    // Torso.
    let torso = torso_front(lk);
    sk.blob(&torso, lk.coat);
    match lk.kit {
        Kit::Guard => {
            sk.brush(&[(10.4, 22.6), (14.0, 22.9)], 0.5).brush(&[(18.0, 22.9), (21.6, 22.6)], 0.5);
            sk.line(&[(16.0, 20.4), (16.0, 30.0)], 0.32);
            for y in [22.4, 25.2, 28.0] {
                sk.oval((16.0, y), 0.6, 0.6, SHINE).inner().rimmed(0.25);
            }
        }
        Kit::Soldier => {
            for c in [(11.0, 22.0), (19.5, 21.4), (13.8, 27.6), (22.4, 26.6), (9.8, 30.4), (18.4, 31.0)] {
                sk.spot(&[(c.0 - 1.8, c.1), (c.0 - 0.4, c.1 - 1.2), (c.0 + 1.6, c.1 - 0.4), (c.0 + 1.0, c.1 + 1.0), (c.0 - 0.8, c.1 + 1.1)], lk.coat_dark);
            }
            // Bandolier from the right shoulder to the left hip, rounds along it.
            sk.limb(&[(10.4, 20.2), (16.0, 26.0), (22.4, 32.2)], 2.0, 0.28).inner();
            for k in 0..6 {
                let t = 0.12 + k as f32 * 0.15;
                sk.oval((10.4 + 12.0 * t, 20.2 + 12.0 * t), 0.5, 0.75, 0.86).inner().rimmed(0.2);
            }
        }
        Kit::Boss => {
            // Dark lapels, double row of buttons, shoulder boards.
            sk.poly(&[(15.2, 19.0), (16.0 - 5.6 * bw, 19.8), (16.0 - 3.4 * bw, 27.0), (15.0, 24.6)], lk.band).inner();
            sk.poly(&sym(&[(15.2, 19.0), (16.0 - 5.6 * bw, 19.8), (16.0 - 3.4 * bw, 27.0), (15.0, 24.6)]), lk.band).inner();
            for y in [28.2, 32.2, 36.4] {
                for x in [13.8, 18.2] {
                    sk.oval((x, y), 0.6, 0.6, SHINE).inner().rimmed(0.25);
                }
            }
            sk.poly(&[(16.0 - 9.2 * bw, 19.2), (16.0 - 5.8 * bw, 18.6), (16.0 - 5.6 * bw, 20.0), (16.0 - 9.4 * bw, 20.8)], lk.coat_dark).inner();
            sk.poly(&sym(&[(16.0 - 9.2 * bw, 19.2), (16.0 - 5.8 * bw, 18.6), (16.0 - 5.6 * bw, 20.0), (16.0 - 9.4 * bw, 20.8)]), lk.coat_dark).inner();
            sk.line(&[(16.0, 38.6), (16.0, 43.6)], 0.35);
        }
    }
    // Belt with a plain buckle.
    let by = if lk.kit == Kit::Boss { 29.6 } else { 30.2 };
    let half = 8.9 * bw;
    sk.poly(&[(16.0 - half, by), (16.0 + half, by), (16.0 + half - 0.3, by + 2.0), (16.0 - half + 0.3, by + 2.0)], lk.band).inner();
    sk.poly(&[(14.7, by - 0.2), (17.3, by - 0.2), (17.3, by + 2.2), (14.7, by + 2.2)], SHINE).inner().rimmed(0.3);
    if lk.kit != Kit::Soldier {
        // Holster on the left hip (screen-right).
        sk.poly(&[(16.0 + 6.4 * bw, by + 1.4), (16.0 + 8.6 * bw, by + 1.6), (16.0 + 8.3 * bw, by + 5.4), (16.0 + 6.2 * bw, by + 5.0)], 0.2).inner();
    }
    // Neck and collar.
    sk.oval((16.0, 18.4), 2.9, 1.5, SKIN_SHADE).inner();
    let collar = if lk.kit == Kit::Boss { lk.band } else { lk.coat_dark };
    sk.poly(&[(12.6, 18.6), (19.4, 18.6), (20.0, 20.2), (16.0, 21.2), (12.0, 20.2)], collar).inner();
    if lk.kit == Kit::Soldier && a.arms == Arms::Flail {
        // Hands up: the gun stays slung across his chest.
        long_gun_front(sk, up);
    }
    // Arms.
    arms_front(sk, up, lk, a);
    if carry_gun {
        long_gun_front(sk, up);
        // The hands go on after the gun.
        glove(sk, (11.4, 31.6), 2.4, -20.0);
        glove(sk, (21.4, 23.4), 2.3, 30.0);
    }
    // Head.
    sk.xf = up;
    head_front(sk, lk, a);
    if a.arms == Arms::Aim {
        aim_weapon(sk, up, lk, a.fire);
    }
}

/// Shoulder and hand positions for the arms in front view.
fn arms_front(sk: &mut Sketch, up: Transform, lk: Look, a: Act) {
    let bw = lk.broad;
    let sh = [(16.0 - 8.2 * bw, 21.0), (16.0 + 8.2 * bw, 21.0)];
    let sleeve = lk.coat_dark.max(lk.coat - 0.06);
    sk.xf = up;
    match a.arms {
        Arms::Carry if lk.kit == Kit::Soldier => {
            // Both hands on the gun across the body.
            sk.limb(&[sh[0], (16.0 - 10.6 * bw, 27.0), (11.4, 31.0)], 3.3, sleeve);
            sk.limb(&[sh[1], (16.0 + 10.4 * bw, 24.6), (21.6, 23.6)], 3.3, sleeve);
        }
        Arms::Carry => {
            // Gun hand (his right, screen-left) at the low ready, the pistol pointing down past his thigh; the other
            // arm swings.
            let s = a.swing;
            let gun_hand = (12.4, 30.6 + 0.3 * s);
            sk.limb(&[sh[0], (16.0 - 10.6 * bw, 26.2), gun_hand], 3.3, sleeve);
            let free = (16.0 + 9.8 * bw, 31.6 + s * 1.4);
            sk.limb(&[sh[1], (16.0 + 10.6 * bw - 0.4 * s, 26.6 + s * 0.6), free], 3.3, sleeve);
            glove(sk, free, 2.3, 10.0);
            pistol_side(sk, gun_hand, 112.0 + 4.0 * s, 1.15, false, pistol_metal(lk));
            glove(sk, gun_hand, 2.3, -15.0);
        }
        Arms::Aim if lk.kit == Kit::Soldier => {
            // Shouldered: the stock in his right shoulder (screen-left), the barrel jacket end-on at the viewer, his
            // left hand under it.
            let (at, grip, under) = soldier_aim(a.fire);
            let _ = at;
            sk.limb(&[sh[0], (16.0 - 11.6 * bw, 27.4), grip], 3.3, sleeve);
            sk.limb(&[sh[1], (16.0 + 11.4 * bw, 28.8), under], 3.3, sleeve);
        }
        Arms::Aim => {
            // Foreshortened: elbows out, both fists round the grip, the pistol end-on at the viewer above them.
            let at = pistol_aim(a.fire);
            sk.limb(&[sh[0], (16.0 - 11.2 * bw, 26.6), (at.0 - 1.4, at.1 + 4.4)], 3.3, sleeve);
            sk.limb(&[sh[1], (16.0 + 10.8 * bw, 27.6), (at.0 + 2.2, at.1 + 4.6)], 3.3, sleeve);
        }
        Arms::Flail => {
            let hands = [(16.0 - 10.6 * bw, 13.2), (16.0 + 10.8 * bw, 14.2)];
            sk.limb(&[sh[0], (16.0 - 11.4 * bw, 19.0), hands[0]], 3.3, sleeve);
            sk.limb(&[sh[1], (16.0 + 11.6 * bw, 19.6), hands[1]], 3.3, sleeve);
            if lk.kit != Kit::Soldier {
                // The pistol flies out of his gun hand, tumbling.
                let at = (hands[0].0 + 2.6, hands[0].1 - 4.6);
                pistol_side(sk, at, -72.0, 0.95, false, pistol_metal(lk));
                sk.line(&[(at.0 - 2.6, at.1 + 2.2), (at.0 - 3.0, at.1 - 0.6)], 0.3);
                sk.line(&[(at.0 + 3.0, at.1 + 1.0), (at.0 + 3.6, at.1 - 1.6)], 0.3);
            }
            glove(sk, hands[0], 2.5, 160.0);
            glove(sk, hands[1], 2.5, 20.0);
        }
    }
}

/// Where the soldier's shouldered gun sits: the jacket end-on, his right hand on the grip, his left under the jacket.
fn soldier_aim(fire: bool) -> (P, P, P) {
    let at = if fire { (15.6, 24.2) } else { (15.6, 25.0) };
    (at, (11.0, 26.0), (at.0 + 3.0, at.1 + 3.4))
}

/// Where the pistol's muzzle sits when it is pointed at the viewer (kicked up on the fire frame).
fn pistol_aim(fire: bool) -> P {
    if fire { (14.4, 22.2) } else { (14.4, 23.2) }
}

/// The weapon pointed at the viewer, drawn after the head because it is nearest of all: the burst (fire frame), the
/// fists and the gun on top.
fn aim_weapon(sk: &mut Sketch, up: Transform, lk: Look, fire: bool) {
    sk.xf = up;
    if lk.kit == Kit::Soldier {
        let (at, grip, under) = soldier_aim(fire);
        if fire {
            flash(sk, at, 8.2);
        }
        long_gun_aim(sk, at, grip, fire);
        glove(sk, grip, 2.3, -40.0);
        glove(sk, under, 2.3, 200.0);
        muzzle_long(sk, at, fire);
    } else {
        let at = pistol_aim(fire);
        if fire {
            flash(sk, (at.0, at.1 - 0.4), 7.0);
        }
        glove(sk, (at.0 + 2.0, at.1 + 4.4), 2.4, 30.0);
        glove(sk, (at.0 - 1.3, at.1 + 4.2), 2.4, -20.0);
        muzzle_pistol(sk, at, fire, lk.kit == Kit::Boss);
    }
}

/// A rounded rectangle as blob points (corners cut by `r`, then smoothed).
fn rrect(c: P, hw: f32, hh: f32, r: f32) -> Vec<P> {
    let (x0, x1, y0, y1) = (c.0 - hw, c.0 + hw, c.1 - hh, c.1 + hh);
    vec![(x0 + r, y0), (x1 - r, y0), (x1, y0 + r), (x1, y1 - r), (x1 - r, y1), (x0 + r, y1), (x0, y1 - r), (x0, y0 + r)]
}

/// A big white cartoon glove: cuff, palm, thumb, knuckle lines. `deg` turns it.
fn glove(sk: &mut Sketch, c: P, r: f32, deg: f32) {
    let keep = sk.xf;
    sk.xf = keep.pre_concat(rot(deg, c));
    sk.blob(&[(c.0 - r * 1.25, c.1 - r * 0.55), (c.0 - r * 0.7, c.1 - r * 0.95), (c.0 - r * 0.7, c.1 + r * 0.95), (c.0 - r * 1.25, c.1 + r * 0.55)], GLOVE);
    sk.blob(&[(c.0 - r * 0.75, c.1 - r * 0.8), (c.0 + r * 0.5, c.1 - r), (c.0 + r * 1.05, c.1 - r * 0.2), (c.0 + r * 0.9, c.1 + r * 0.75), (c.0, c.1 + r * 0.95), (c.0 - r * 0.8, c.1 + r * 0.6)], GLOVE);
    sk.oval((c.0 - r * 0.1, c.1 - r * 0.95), r * 0.45, r * 0.32, GLOVE).inner();
    sk.brush(&[(c.0 + r * 0.25, c.1 - r * 0.35), (c.0 + r * 0.75, c.1 - r * 0.25)], r * 0.16);
    sk.brush(&[(c.0 + r * 0.25, c.1 + r * 0.2), (c.0 + r * 0.75, c.1 + r * 0.3)], r * 0.16);
    sk.xf = keep;
}

/// A service pistol in profile, drawn about its grip (where the hand closes) at `at`: the barrel points along `deg`
/// (0 = screen-right, 90 = down), `k` scales it, `flip` mirrors it across the barrel (the other side of the gun).
/// Exaggerated cartoon size so it reads at game distance; the hand goes on afterwards, over the grip.
fn pistol_side(sk: &mut Sketch, at: P, deg: f32, k: f32, flip: bool, metal: f32) {
    let keep = sk.xf;
    let fy = if flip { -k } else { k };
    sk.xf = keep.pre_translate(at.0, at.1).pre_concat(Transform::from_rotate(deg)).pre_scale(k, fy);
    let dark = (metal - 0.1).max(0.04);
    // Grip, raked back, with its panel.
    sk.blob(&[(-1.6, -0.6), (1.0, -0.6), (0.6, 3.2), (-0.4, 3.6), (-2.2, 3.2)], dark);
    sk.spot(&[(-1.2, 0.0), (0.4, 0.0), (0.1, 2.6), (-1.5, 2.6)], (dark + 0.1).min(1.0));
    // Trigger guard loop and trigger.
    sk.line(&[(0.8, -0.3), (1.2, 1.4), (2.6, 1.6), (3.4, -0.2)], 0.42);
    sk.line(&[(1.7, -0.2), (1.9, 0.8)], 0.32);
    // Frame, then the slide on top: a chunky rounded block with grip serrations at the back.
    sk.blob(&[(-1.4, -1.2), (4.8, -1.2), (4.9, -0.2), (-1.2, -0.2)], dark);
    sk.blob(&[(-1.9, -3.0), (5.9, -3.0), (6.3, -2.4), (6.2, -1.0), (-1.9, -1.0), (-2.2, -2.0)], metal);
    for x in [-1.2, -0.6, 0.0] {
        sk.line(&[(x, -2.7), (x, -1.4)], 0.18);
    }
    // Sights, the hammer spur, a white streak along the top, the bore at the front.
    sk.blob(&[(5.2, -3.0), (5.5, -3.7), (5.9, -3.0)], metal);
    sk.blob(&[(-1.4, -3.0), (-1.1, -3.6), (-0.4, -3.6), (-0.2, -3.0)], metal);
    sk.blob(&[(-1.9, -2.2), (-2.9, -2.8), (-2.7, -1.8)], dark);
    sk.limb(&[(-0.6, -2.55), (4.8, -2.55)], 0.45, SHINE).inner().rimmed(0.0);
    sk.dot((6.05, -1.7), 0.32, 0.5, INK);
    sk.xf = keep;
}

/// The pistol pointed at the viewer: the slide's muzzle face as a chunky rounded block with its top running back
/// above it (foreshortened) and the rear sight, the grip going down into the fists, and the bore as a big dark hole
/// that the fire frame lights up white (the burst is drawn behind it). `nickel` for the boss's plated pistol.
fn muzzle_pistol(sk: &mut Sketch, at: P, fire: bool, nickel: bool) {
    let keep = sk.xf;
    if fire {
        sk.xf = keep.pre_concat(rot(-9.0, at)).pre_concat(squash(1.06, 0.92, at));
    }
    let (face, top, dark) = if nickel { (0.62, 0.8, 0.42) } else { (0.3, 0.46, 0.13) };
    // Grip and frame going down into the fists.
    sk.blob(&rrect((at.0, at.1 + 3.2), 1.5, 1.8, 0.5), dark);
    // The slide's top, running back towards him, with the rear sight at its far end.
    sk.poly(&[(at.0 - 2.7, at.1 - 1.8), (at.0 + 2.7, at.1 - 1.8), (at.0 + 1.8, at.1 - 3.6), (at.0 - 1.8, at.1 - 3.6)], top);
    sk.line(&[(at.0 - 1.4, at.1 - 3.0), (at.0 + 1.4, at.1 - 3.0)], 0.22);
    sk.poly(&[(at.0 - 1.0, at.1 - 3.5), (at.0 - 0.6, at.1 - 4.3), (at.0 + 0.6, at.1 - 4.3), (at.0 + 1.0, at.1 - 3.5)], dark);
    // The muzzle face, the front sight on it, a glint.
    sk.blob(&rrect((at.0, at.1), 3.0, 1.9, 0.7), face);
    sk.poly(&[(at.0 - 0.45, at.1 - 1.8), (at.0 - 0.25, at.1 - 2.7), (at.0 + 0.25, at.1 - 2.7), (at.0 + 0.45, at.1 - 1.8)], dark);
    sk.dot((at.0 - 2.0, at.1 - 1.0), 0.6, 0.3, (face + 0.3).min(0.95));
    sk.dot((at.0, at.1 + 1.15), 0.45, 0.3, dark);
    if fire {
        // Seven uneven points: a six-pointed star here could read as a symbol.
        sk.oval((at.0, at.1 - 0.15), 1.4, 1.4, PAPER).inner().rimmed(0.35);
        sk.star((at.0, at.1 - 0.15), 1.7, 0.75, 7, 0.4, 0.82).inner();
    } else {
        sk.oval((at.0, at.1 - 0.15), 1.3, 1.3, INK).inner().rimmed(0.3);
        sk.dot((at.0 - 0.45, at.1 - 0.55), 0.35, 0.22, 0.42);
    }
    sk.xf = keep;
}

/// The soldier's gun shouldered, seen from the front: the receiver and stock running back from the jacket at `at` to
/// the shoulder, the belt hanging from the feed.
fn long_gun_aim(sk: &mut Sketch, at: P, grip: P, fire: bool) {
    let back = (grip.0 - 2.2, grip.1 - 3.4);
    // Receiver tapering away from the viewer towards the shoulder.
    sk.poly(&[(at.0 - 0.6, at.1 - 3.0), (at.0 + 0.4, at.1 + 2.6), (back.0 + 0.6, back.1 + 1.6), (back.0 - 0.2, back.1 - 1.2)], 0.2);
    sk.limb(&[(at.0 - 0.8, at.1 - 2.4), (back.0, back.1 - 0.6)], 0.45, SHINE).inner().rimmed(0.0);
    // Feed cover bump and the belt hanging down from it.
    sk.blob(&[(grip.0 + 1.4, grip.1 - 3.2), (grip.0 + 3.6, grip.1 - 3.6), (grip.0 + 3.8, grip.1 - 2.2), (grip.0 + 1.6, grip.1 - 1.8)], METAL);
    let sway = if fire { 0.8 } else { 0.0 };
    for k in 0..4 {
        let c = (grip.0 + 3.0 + k as f32 * 0.3 + sway, grip.1 - 0.4 + k as f32 * 1.5);
        sk.oval(c, 0.9, 0.55, 0.7).inner().rimmed(0.2);
    }
}

/// The long gun's barrel jacket seen end-on: the cooling holes, the bore, and on the fire frame the bore lit up.
fn muzzle_long(sk: &mut Sketch, at: P, fire: bool) {
    sk.oval(at, 3.4, 3.2, 0.24);
    for k in 0..6 {
        let a = k as f32 * std::f32::consts::PI / 3.0 + 0.3;
        sk.oval((at.0 + a.cos() * 2.3, at.1 + a.sin() * 2.15), 0.5, 0.5, 0.62).inner().rimmed(0.15);
    }
    if fire {
        sk.oval(at, 1.4, 1.4, PAPER).inner().rimmed(0.35);
        sk.star(at, 1.8, 0.8, 7, 0.4, 0.86).inner();
    } else {
        sk.oval(at, 1.25, 1.25, INK).inner();
        sk.dot((at.0 - 0.4, at.1 - 0.4), 0.35, 0.25, 0.4);
    }
}

/// A cartoon muzzle burst around a muzzle: a big white star with speed ticks, drawn behind the gun so the gun reads
/// in front of it.
fn flash(sk: &mut Sketch, c: P, r: f32) {
    sk.star(c, r, r * 0.42, 9, 0.2, PAPER);
    sk.star(c, r * 0.62, r * 0.3, 7, 0.6, 0.8).inner();
    for k in 0..5 {
        let a = 0.5 + k as f32 * 1.25;
        let (ca, sa) = (a.cos(), a.sin());
        sk.line(&[(c.0 + ca * r * 1.1, c.1 + sa * r * 1.1), (c.0 + ca * r * 1.35, c.1 + sa * r * 1.35)], 0.35);
    }
}

/// The soldier's machine gun carried across the body: stock at his right hip, barrel past his left shoulder.
fn long_gun_front(sk: &mut Sketch, up: Transform) {
    sk.xf = up;
    sk.limb(&[(23.0, 22.6), (30.0, 15.2)], 2.3, 0.22);
    for k in 0..4 {
        let t = 0.2 + k as f32 * 0.2;
        sk.oval((23.0 + 7.0 * t, 22.6 - 7.4 * t), 0.4, 0.4, 0.6).inner().rimmed(0.15);
    }
    sk.limb(&[(29.4, 15.8), (31.2, 13.9)], 1.1, METAL);
    sk.blob(&[(12.6, 32.4), (19.4, 25.4), (23.6, 22.0), (24.4, 23.4), (21.0, 27.6), (14.6, 33.8)], METAL);
    sk.blob(&[(9.0, 34.4), (11.4, 31.2), (14.2, 33.0), (11.8, 36.2)], 0.18);
    sk.limb(&[(17.0, 29.4), (17.6, 31.8)], 1.2, METAL);
    sk.line(&[(13.4, 31.6), (22.6, 23.0)], 0.3);
}

fn head_front(sk: &mut Sketch, lk: Look, a: Act) {
    let boss = lk.kit == Kit::Boss;
    // Ears behind the head.
    sk.oval((9.4, 13.4), 1.2, 1.7, SKIN).oval((22.6, 13.4), 1.2, 1.7, SKIN);
    // A brute's head: narrow brow, a jaw like an anvil; the boss's jowls hang wider still.
    let head: Vec<P> = if boss {
        vec![(12.0, 8.6), (16.0, 7.6), (20.0, 8.6), (22.0, 11.8), (23.6, 15.8), (22.0, 19.0), (16.0, 20.2), (10.0, 19.0), (8.4, 15.8), (10.0, 11.8)]
    } else {
        vec![(12.2, 8.4), (16.0, 7.4), (19.8, 8.4), (21.6, 11.6), (23.2, 15.2), (22.2, 18.4), (16.0, 20.0), (9.8, 18.4), (8.8, 15.2), (10.4, 11.6)]
    };
    sk.blob(&head, SKIN);
    // Stubble over the jaw (the boss is shaved: jowl shading and a double chin instead).
    let jaw = [(9.6, 15.4), (12.6, 17.0), (16.0, 17.6), (19.4, 17.0), (22.4, 15.4), (21.6, 18.4), (16.0, 19.8), (10.4, 18.4)];
    sk.spot(&jaw, if boss { SKIN_SHADE } else { STUBBLE });
    if !boss {
        for (x, y) in [(11.4, 17.2), (13.0, 18.4), (15.0, 18.9), (17.2, 18.9), (19.2, 18.4), (20.8, 17.2), (14.0, 17.9), (18.2, 17.9)] {
            sk.dot((x, y), 0.18, 0.18, 0.45);
        }
    }
    // A strip of shadow under the brim.
    sk.spot(&[(10.6, 10.0), (21.4, 10.0), (21.0, 11.4), (16.0, 11.7), (11.0, 11.4)], SKIN_SHADE);
    eyes_front(sk, lk, a.eyes);
    // Nose: a heavy bulb with its shadow, no nostrils (they read as a snout).
    sk.spot(&[(14.2, 15.6), (16.0, 16.3), (17.8, 15.6), (16.0, 16.8)], SKIN_SHADE);
    sk.oval((16.0, 14.4), 1.8, 1.5, SKIN).inner().rimmed(0.32);
    sk.dot((15.3, 13.8), 0.5, 0.35, PAPER);
    // Creases from nose to mouth.
    sk.brush(&[(13.4, 14.4), (12.6, 15.8), (12.8, 17.2)], 0.45).brush(&[(18.6, 14.4), (19.4, 15.8), (19.2, 17.2)], 0.45);
    if boss {
        // Waxed moustache: thin, curled up at the ends.
        sk.brush(&[(16.0, 16.1), (14.2, 16.0), (12.6, 15.4), (12.0, 14.4)], 0.75);
        sk.brush(&[(16.0, 16.1), (17.8, 16.0), (19.4, 15.4), (20.0, 14.4)], 0.75);
        sk.brush(&[(12.6, 19.0), (16.0, 19.6), (19.4, 19.0)], 0.4);
    }
    mouth_front(sk, a.mouth, lk.kit);
    if lk.kit == Kit::Soldier {
        // An old scar through the left brow.
        sk.brush(&[(19.6, 9.6), (20.4, 11.0), (20.8, 12.8)], 0.35);
    }
    if a.shock {
        for (p, q) in [((7.0, 9.0), (5.4, 7.6)), ((25.0, 9.0), (26.6, 7.6)), ((6.6, 13.6), (4.8, 13.6)), ((25.4, 13.6), (27.2, 13.6))] {
            sk.brush(&[p, q], 0.6);
        }
    }
    headgear_front(sk, lk, a.hat_off);
}

fn eyes_front(sk: &mut Sketch, lk: Look, eyes: Eyes) {
    let boss = lk.kit == Kit::Boss;
    let centres = [(13.4, 12.6), (18.6, 12.6)];
    for (i, &c) in centres.iter().enumerate() {
        // s: -1 for the screen-left eye, +1 for the right; the nose is at -s from each eye's centre.
        let s = if i == 0 { -1.0 } else { 1.0 };
        let shut = (eyes == Eyes::Squint) && ((i == 1) != boss);
        match eyes {
            _ if shut => {
                sk.brush(&[(c.0 - 1.6, c.1 + 0.1), (c.0, c.1 - 0.2), (c.0 + 1.6, c.1 + 0.1)], 0.65);
            }
            Eyes::Wide => {
                sk.oval(c, 1.5, 1.7, PAPER).inner().rimmed(0.3);
                sk.dot(c, 0.45, 0.45, INK);
            }
            Eyes::Crossed => {
                sk.brush(&[(c.0 - 1.2, c.1 - 1.0), (c.0 + 1.2, c.1 + 1.0)], 0.6);
                sk.brush(&[(c.0 - 1.2, c.1 + 1.0), (c.0 + 1.2, c.1 - 1.0)], 0.6);
            }
            _ => {
                // Hooded almond: the lid slants down towards the nose, the pupil pulled in and under it. A glare.
                let inner = c.0 - s * 1.6;
                let outer = c.0 + s * 1.6;
                sk.spot(&[(outer, c.1 - 0.5), (c.0, c.1 - 0.45), (inner, c.1 + 0.15), (c.0, c.1 + 0.85)], PAPER);
                sk.dot((c.0 - s * 0.5, c.1 + 0.15), 0.6, 0.62, INK);
                sk.brush_taper(&[(outer, c.1 - 0.7), (c.0, c.1 - 0.5), (inner, c.1 + 0.15)], 0.45, 0.75);
                sk.brush(&[(c.0 - 1.1, c.1 + 1.3), (c.0 + 1.1, c.1 + 1.3)], 0.3);
            }
        }
        // Heavy brows driven down to the nose in a V (the monocle eye's brow arches instead).
        if boss && i == 1 {
            sk.brush(&[(16.6, 10.4), (18.6, 9.6), (20.8, 10.2)], 1.3);
        } else {
            sk.brush_taper(&[(c.0 + s * 2.4, 10.0), (c.0 + s * 0.4, 10.5), (c.0 - s * 2.2, 11.8)], 0.9, 1.7);
        }
    }
    if boss {
        // Monocle on his left eye (screen-right), chain down to the lapel.
        sk.oval((18.6, 12.5), 2.0, 2.1, 0.9).inner().rimmed(0.45);
        sk.dot((18.3, 12.6), 0.6, 0.62, INK);
        sk.dot((17.8, 11.6), 0.55, 0.3, PAPER);
        sk.line(&[(20.4, 13.6), (21.6, 16.4), (20.6, 20.2)], 0.25);
    }
}

fn mouth_front(sk: &mut Sketch, m: Mouth, kit: Kit) {
    match m {
        Mouth::Scowl if kit == Kit::Boss => {
            // A sneer: one corner hitched up, lower lip pushed out.
            sk.brush(&[(13.6, 17.6), (16.0, 17.4), (18.6, 16.7)], 0.8);
            sk.brush(&[(14.6, 18.3), (16.4, 18.4)], 0.35);
        }
        Mouth::Scowl => {
            // A grim bar of a mouth, corners down, a lower tooth jutting up.
            sk.brush(&[(12.8, 17.8), (14.4, 17.0), (16.0, 16.9), (17.6, 17.0), (19.2, 17.8)], 0.95);
            let t = if kit == Kit::Soldier { 14.6 } else { 17.4 };
            sk.poly(&[(t, 17.3), (t + 0.4, 16.2), (t + 0.9, 17.2)], PAPER).inner().rimmed(0.2);
            sk.brush(&[(14.8, 18.6), (17.2, 18.6)], 0.35);
        }
        Mouth::Grit => {
            sk.blob(&[(13.0, 16.4), (19.0, 16.4), (18.8, 18.2), (13.2, 18.2)], PAPER).inner().rimmed(0.35);
            for x in [14.4, 15.6, 16.8, 18.0] {
                sk.line(&[(x, 16.5), (x, 18.1)], 0.22);
            }
            sk.line(&[(13.2, 17.3), (18.8, 17.3)], 0.22);
        }
        Mouth::Open => {
            sk.blob(&[(13.4, 16.6), (16.0, 16.0), (18.6, 16.6), (18.0, 19.0), (16.0, 19.6), (14.0, 19.0)], 0.1).inner().rimmed(0.3);
            sk.spot(&[(13.8, 16.6), (18.2, 16.6), (17.8, 17.3), (14.2, 17.3)], PAPER);
        }
    }
}

fn headgear_front(sk: &mut Sketch, lk: Look, off: Option<(f32, f32, f32)>) {
    let keep = sk.xf;
    if let Some((dx, dy, deg)) = off {
        sk.xf = keep.pre_translate(dx, dy).pre_concat(rot(deg, (16.0, 7.0)));
    }
    match lk.kit {
        Kit::Guard => {
            sk.blob(&[(9.4, 8.8), (9.2, 6.4), (12.0, 4.4), (16.0, 3.8), (20.0, 4.4), (22.8, 6.4), (22.6, 8.8), (16.0, 9.4)], lk.hat);
            sk.dot((12.4, 5.6), 2.2, 0.7, 0.55);
            sk.poly(&[(9.4, 7.4), (22.6, 7.4), (22.6, 9.4), (9.4, 9.4)], lk.band).inner();
            sk.blob(&[(9.0, 9.0), (16.0, 9.4), (23.0, 9.0), (21.6, 10.4), (16.0, 11.0), (10.4, 10.4)], 0.06);
            sk.oval((16.0, 8.4), 0.8, 0.8, 0.8).inner().rimmed(0.3);
        }
        Kit::Soldier => {
            sk.blob(&[(7.6, 11.4), (8.6, 9.6), (9.6, 5.6), (12.6, 3.0), (16.0, 2.4), (19.4, 3.0), (22.4, 5.6), (23.4, 9.6), (24.4, 11.4), (16.0, 10.6)], lk.hat);
            // Cover folds and a band round the dome.
            sk.brush(&[(11.6, 4.6), (12.6, 7.6)], 0.4).brush(&[(20.2, 4.6), (19.4, 7.4)], 0.4).brush(&[(15.4, 2.8), (16.4, 5.4)], 0.35);
            sk.limb(&[(9.4, 7.4), (16.0, 6.2), (22.6, 7.4)], 1.0, lk.band).inner().rimmed(0.25);
            sk.brush(&[(7.8, 11.0), (16.0, 10.4), (24.2, 11.0)], 0.8);
            sk.dot((12.4, 4.4), 1.8, 0.6, 0.62);
            if off.is_none() {
                sk.line(&[(9.4, 11.2), (11.0, 17.4), (16.0, 19.6), (21.0, 17.4), (22.6, 11.2)], 0.3);
            }
        }
        Kit::Boss => {
            // An absurd, tall peaked cap.
            sk.blob(&[(7.8, 9.0), (6.6, 5.0), (9.8, 1.6), (16.0, 0.6), (22.2, 1.6), (25.4, 5.0), (24.2, 9.0), (16.0, 9.6)], lk.hat);
            sk.dot((11.4, 3.2), 3.0, 0.8, 0.46);
            sk.poly(&[(8.4, 7.2), (23.6, 7.2), (23.4, 9.4), (8.6, 9.4)], lk.band).inner();
            sk.blob(&[(8.0, 9.0), (16.0, 9.5), (24.0, 9.0), (22.2, 10.6), (16.0, 11.3), (9.8, 10.6)], 0.05);
            // The badge: one upright key in a ring, one light grey.
            sk.oval((16.0, 4.8), 1.9, 1.9, 0.82).inner().rimmed(0.3);
            sk.oval((16.0, 4.8), 1.25, 1.25, lk.hat).inner().rimmed(0.0);
            sk.oval((16.0, 4.0), 0.5, 0.5, 0.82).inner().rimmed(0.0);
            sk.limb(&[(16.0, 4.3), (16.0, 5.9)], 0.38, 0.82).inner().rimmed(0.0);
            sk.limb(&[(16.0, 5.6), (16.6, 5.6)], 0.32, 0.82).inner().rimmed(0.0);
        }
    }
    sk.xf = keep;
}

// ---- Side (facing screen-right) -----------------------------------------------------------------------------------

fn side(sk: &mut Sketch, b: Transform, lk: Look, a: Act) {
    let up = b.pre_translate(0.0, a.bob);
    let walk = a.lift != [0.0, 0.0];
    let fwd = a.lift[0] > 0.0;
    let sleeve = lk.coat_dark.max(lk.coat - 0.06);
    // Far leg, far arm behind the body.
    sk.xf = b;
    let hip = (15.6, 33.0 + a.bob);
    let (near, far) = if !walk {
        ([(16.4, 39.2), (16.6, 44.6)], [(15.0, 39.2), (14.8, 44.8)])
    } else if fwd {
        ([(18.2, 38.8), (19.8, 44.4)], [(14.0, 39.4), (12.0, 43.6)])
    } else {
        ([(18.4, 38.2), (16.6, 42.4)], [(15.4, 39.4), (15.6, 44.8)])
    };
    let boot = |sk: &mut Sketch, ankle: P, tip: f32| {
        let c = (ankle.0 + 1.3, ankle.1 + 1.8);
        let keep = sk.xf;
        sk.xf = keep.pre_concat(rot(tip, c));
        sk.blob(&[(c.0 - 2.6, c.1 + 1.0), (c.0 - 2.4, c.1 - 1.6), (c.0 + 1.2, c.1 - 1.4), (c.0 + 3.6, c.1 - 0.2), (c.0 + 3.4, c.1 + 1.2)], lk.boots);
        sk.dot((c.0 + 1.2, c.1 - 0.6), 1.2, 0.35, SHINE).inner();
        sk.xf = keep;
    };
    let dark_legs = (lk.legs - 0.08).max(0.05);
    if lk.kit != Kit::Boss || walk {
        sk.limb(&[hip, far[0], far[1]], 3.5, dark_legs);
    }
    boot(sk, far[1], if walk && fwd { -12.0 } else { 0.0 });
    sk.xf = up;
    let far_hand = (13.4 - a.swing * 2.0, 31.2);
    if lk.kit != Kit::Soldier {
        sk.limb(&[(15.0, 21.4), (13.6, 26.4), far_hand], 3.0, (sleeve - 0.08).max(0.05));
        glove(sk, far_hand, 2.0, 0.0);
    }
    if lk.kit == Kit::Soldier {
        // Pack on his back.
        sk.blob(&[(8.6, 21.0), (12.4, 20.0), (12.6, 30.6), (8.4, 30.2), (7.6, 25.6)], 0.34);
        sk.line(&[(8.8, 23.4), (12.2, 23.4)], 0.3);
    }
    // Near leg.
    sk.xf = b;
    sk.limb(&[hip, near[0], near[1]], 3.7, lk.legs);
    boot(sk, near[1], if walk && !fwd { 18.0 } else { 0.0 });
    // Torso in profile: straight back, belly out front.
    sk.xf = up;
    let mut torso = vec![(11.0, 19.8), (16.8, 18.8), (20.6, 20.4), (22.4, 25.4), (22.2, 30.4)];
    if lk.kit == Kit::Boss {
        torso.extend([(22.0, 37.0), (23.2, 43.2), (16.0, 43.8), (9.6, 43.2), (10.0, 36.0)]);
    } else {
        torso.extend([(20.4, 33.8), (15.0, 34.4), (11.0, 33.2)]);
    }
    torso.extend([(9.8, 28.0), (10.2, 23.0)]);
    let scale_x = if lk.kit == Kit::Soldier { 1.08 } else { 1.0 };
    let wide = up.pre_concat(squash(scale_x, 1.0, (16.0, 30.0)));
    sk.xf = wide;
    sk.blob(&torso, lk.coat);
    let by = if lk.kit == Kit::Boss { 29.6 } else { 30.2 };
    sk.poly(&[(10.0, by), (22.2, by - 0.1), (22.0, by + 1.9), (10.2, by + 2.0)], lk.band).inner();
    if lk.kit == Kit::Soldier {
        for c in [(14.4, 22.6), (18.4, 26.0), (13.0, 28.4)] {
            sk.spot(&[(c.0 - 1.6, c.1), (c.0, c.1 - 1.1), (c.0 + 1.5, c.1 - 0.2), (c.0 + 0.6, c.1 + 1.0)], lk.coat_dark);
        }
    }
    if lk.kit == Kit::Boss {
        sk.poly(&[(17.6, 19.4), (19.8, 21.2), (18.8, 26.6), (17.2, 24.0)], lk.band).inner();
        sk.oval((19.6, 28.2), 0.55, 0.55, SHINE).inner().rimmed(0.25);
        sk.oval((19.8, 32.4), 0.55, 0.55, SHINE).inner().rimmed(0.25);
    }
    sk.xf = up;
    // Near arm and the weapon.
    match lk.kit {
        Kit::Soldier => {
            // Gun carried at the hip along the body, muzzle forward: stock, receiver, slotted jacket, muzzle cone,
            // the belt hanging from the feed.
            let gun = |sk: &mut Sketch| {
                sk.blob(&[(8.4, 30.0), (9.0, 27.8), (13.0, 27.2), (13.4, 30.0), (9.6, 32.2)], 0.2);
                sk.poly(&[(12.6, 26.2), (21.6, 25.8), (21.8, 29.2), (12.8, 29.8)], METAL);
                sk.limb(&[(13.4, 26.7), (21.0, 26.4)], 0.4, SHINE).inner().rimmed(0.0);
                sk.poly(&[(14.6, 25.0), (18.6, 24.8), (18.8, 26.0), (14.6, 26.2)], 0.2);
                sk.poly(&[(21.4, 26.0), (30.0, 25.4), (30.2, 28.2), (21.6, 28.8)], 0.3);
                for k in 0..4 {
                    sk.oval((23.0 + k as f32 * 1.9, 27.2 - k as f32 * 0.14), 0.55, 0.65, 0.6).inner().rimmed(0.18);
                }
                sk.poly(&[(30.0, 25.2), (31.6, 25.8), (31.6, 27.8), (30.0, 28.4)], METAL);
                sk.limb(&[(16.8, 29.6), (16.2, 32.8)], 1.4, METAL);
                for k in 0..3 {
                    sk.oval((19.4 + k as f32 * 0.4, 30.4 + k as f32 * 1.3), 0.8, 0.5, 0.7).inner().rimmed(0.2);
                }
            };
            gun(sk);
            sk.limb(&[(16.2, 21.4), (17.6, 26.8), (16.4, 31.0)], 3.3, sleeve);
            glove(sk, (16.8, 31.0), 2.2, 0.0);
            sk.limb(&[(15.0, 21.4), (19.4, 24.6), (23.6, 27.6)], 3.0, sleeve);
            glove(sk, (23.8, 27.8), 2.2, -10.0);
        }
        _ => {
            // The pistol at the low ready, pointing down and forward.
            let hand = (18.8, 30.2);
            sk.limb(&[(16.2, 21.4), (16.8, 26.2), hand], 3.3, sleeve);
            pistol_side(sk, hand, 62.0 - 6.0 * a.swing, 1.15, false, pistol_metal(lk));
            glove(sk, hand, 2.3, 30.0);
        }
    }
    // Head in profile: jutting chin, big nose.
    sk.oval((15.6, 18.6), 2.2, 1.5, SKIN_SHADE).inner();
    let collar = if lk.kit == Kit::Boss { lk.band } else { lk.coat_dark };
    sk.poly(&[(12.6, 18.4), (18.4, 18.6), (18.6, 20.4), (12.4, 20.4)], collar).inner();
    let boss = lk.kit == Kit::Boss;
    let head: Vec<P> = if boss {
        vec![(12.0, 9.2), (16.6, 8.0), (19.6, 9.4), (20.4, 11.6), (22.4, 13.4), (21.0, 14.8), (21.0, 16.8), (19.6, 19.4), (15.2, 19.6), (12.6, 17.2), (11.6, 13.2)]
    } else {
        vec![(12.0, 9.0), (16.6, 7.8), (19.6, 9.2), (20.6, 11.4), (22.8, 13.6), (22.4, 14.8), (21.0, 15.0), (22.0, 17.4), (20.4, 19.4), (15.6, 19.4), (12.8, 17.2), (11.4, 13.0)]
    };
    sk.blob(&head, SKIN);
    sk.spot(&[(15.0, 15.8), (20.4, 15.6), (21.6, 17.4), (20.0, 19.0), (15.8, 19.0), (14.2, 17.2)], if boss { SKIN_SHADE } else { STUBBLE });
    sk.spot(&[(14.0, 10.0), (20.4, 10.0), (20.6, 11.2), (14.4, 11.2)], SKIN_SHADE);
    sk.blob(&[(13.0, 12.4), (14.4, 12.0), (15.0, 13.6), (14.2, 15.0), (13.2, 14.6)], SKIN_SHADE).inner().rimmed(0.3);
    sk.brush(&[(14.0, 12.8), (14.4, 13.8), (13.8, 14.4)], 0.3);
    sk.spot(&[(18.2, 12.4), (19.4, 11.8), (20.5, 12.0), (19.6, 12.9)], PAPER);
    sk.dot((20.0, 12.3), 0.5, 0.55, INK);
    sk.brush_taper(&[(18.0, 12.0), (19.4, 11.6), (20.7, 12.2)], 0.4, 0.7);
    if boss {
        sk.oval((19.5, 11.8), 1.4, 1.6, 0.9).inner().rimmed(0.4);
        sk.dot((19.7, 11.8), 0.45, 0.5, INK);
        sk.line(&[(18.6, 13.2), (18.2, 16.0), (18.8, 19.6)], 0.25);
        sk.blob(&[(19.6, 14.9), (21.6, 15.0), (22.6, 14.2), (21.8, 15.8), (19.8, 15.8)], 0.14).inner();
        sk.brush(&[(17.8, 9.6), (19.4, 9.2), (20.6, 9.8)], 1.0);
    } else {
        sk.brush_taper(&[(17.4, 10.4), (19.2, 10.8), (21.0, 11.8)], 0.9, 1.6);
        sk.brush(&[(20.8, 14.8), (20.4, 16.2)], 0.4);
    }
    sk.brush(&[(19.0, 16.8), (21.2, 16.9)], 0.75);
    match lk.kit {
        Kit::Guard => {
            sk.blob(&[(11.4, 9.4), (11.2, 6.6), (14.0, 4.6), (18.4, 4.4), (20.6, 6.4), (20.0, 9.4)], lk.hat);
            sk.poly(&[(11.4, 7.8), (20.2, 7.8), (20.2, 9.6), (11.4, 9.6)], lk.band).inner();
            sk.blob(&[(19.0, 9.2), (23.6, 9.8), (23.2, 10.9), (19.0, 10.6)], 0.06);
        }
        Kit::Soldier => {
            sk.blob(&[(10.0, 11.4), (10.2, 7.0), (13.6, 4.2), (18.2, 4.0), (21.0, 6.4), (21.8, 10.4), (16.0, 10.0)], lk.hat);
            sk.poly(&[(10.3, 8.0), (21.4, 8.0), (21.6, 9.4), (10.2, 9.4)], lk.band).inner();
            sk.brush(&[(9.4, 11.6), (15.0, 10.2), (22.6, 10.8)], 0.9);
            sk.brush(&[(14.6, 5.0), (15.8, 7.6)], 0.35);
            sk.line(&[(15.6, 11.0), (17.0, 16.4), (19.6, 18.6)], 0.3);
        }
        Kit::Boss => {
            sk.blob(&[(10.6, 9.4), (9.6, 5.4), (12.6, 1.6), (19.4, 1.0), (22.0, 4.4), (20.6, 9.4)], lk.hat);
            sk.poly(&[(10.8, 7.4), (20.8, 7.4), (20.6, 9.6), (10.8, 9.6)], lk.band).inner();
            sk.blob(&[(19.0, 9.2), (24.2, 9.8), (23.8, 11.1), (19.0, 10.8)], 0.05);
            sk.oval((19.2, 5.2), 1.0, 1.4, 0.82).inner().rimmed(0.3);
        }
    }
}

// ---- Back --------------------------------------------------------------------------------------------------------

fn back(sk: &mut Sketch, b: Transform, lk: Look, a: Act) {
    let up = b.pre_translate(0.0, a.bob);
    let bw = lk.broad;
    sk.xf = b;
    let hip_y = 33.0 + a.bob;
    for (i, side) in [-1.0f32, 1.0].iter().enumerate() {
        // Seen from behind the lifted foot shows its sole.
        let lift = a.lift[1 - i];
        let hip = (16.0 + side * 3.3 * bw, hip_y);
        let knee = (16.0 + side * 4.4 * bw, 39.0 - lift * 0.4 + a.bob * 0.5);
        let ankle = (16.0 + side * 4.0 * bw, 44.6 - lift);
        sk.limb(&[hip, knee, ankle], 3.7, lk.legs);
        let c = (16.0 + side * 4.4 * bw, 46.4 - lift);
        sk.blob(&[(c.0 - 2.8, c.1 + 0.6), (c.0 - 2.4, c.1 - 1.4), (c.0 + 2.4, c.1 - 1.4), (c.0 + 2.8, c.1 + 0.6), (c.0, c.1 + 1.4)], lk.boots);
        if lift > 0.0 {
            sk.dot((c.0, c.1 + 0.2), 1.8, 0.8, 0.3);
        }
    }
    sk.xf = up;
    let torso = torso_front(lk);
    sk.blob(&torso, lk.coat);
    sk.brush(&[(16.0, 20.4), (16.0, 25.0), (16.0, 29.6)], 0.4);
    let by = if lk.kit == Kit::Boss { 29.6 } else { 30.2 };
    let half = 8.9 * bw;
    sk.poly(&[(16.0 - half, by), (16.0 + half, by), (16.0 + half - 0.3, by + 2.0), (16.0 - half + 0.3, by + 2.0)], lk.band).inner();
    match lk.kit {
        Kit::Guard => {
            sk.poly(&[(16.0 - 8.6 * bw, by + 1.6), (16.0 - 6.4 * bw, by + 1.4), (16.0 - 6.2 * bw, by + 5.0), (16.0 - 8.3 * bw, by + 5.4)], 0.2).inner();
        }
        Kit::Soldier => {
            // The pack and, over it, the gun slung barrel-up: stock low at his right, the jacket and muzzle cone
            // past his left shoulder.
            sk.limb(&[(9.6, 31.0), (25.6, 14.0)], 2.6, 0.24);
            sk.blob(&[(7.4, 33.2), (8.0, 30.6), (11.4, 31.0), (10.4, 34.0)], 0.2);
            sk.limb(&[(25.0, 14.6), (27.0, 12.4)], 1.6, METAL);
            for k in 0..3 {
                sk.oval((20.4 + k as f32 * 1.6, 19.6 - k as f32 * 1.7), 0.5, 0.5, 0.6).inner().rimmed(0.15);
            }
            sk.blob(&[(10.2, 21.0), (21.8, 21.0), (22.6, 30.4), (16.0, 31.2), (9.4, 30.4)], 0.34);
            sk.poly(&[(10.6, 21.4), (21.4, 21.4), (21.6, 25.0), (10.4, 25.0)], 0.26).inner();
            sk.oval((16.0, 25.4), 0.7, 0.7, SHINE).inner().rimmed(0.25);
            sk.limb(&[(12.6, 20.2), (12.2, 28.0)], 0.9, 0.24).inner();
            sk.limb(&[(19.4, 20.2), (19.8, 28.0)], 0.9, 0.24).inner();
        }
        Kit::Boss => {
            // Half-belt with two buttons and the vent.
            sk.poly(&[(11.4, 31.8), (20.6, 31.8), (20.6, 33.2), (11.4, 33.2)], lk.band).inner();
            sk.oval((12.6, 32.5), 0.5, 0.5, SHINE).inner().rimmed(0.2).oval((19.4, 32.5), 0.5, 0.5, SHINE).inner().rimmed(0.2);
            sk.line(&[(16.0, 34.0), (16.0, 43.6)], 0.35);
        }
    }
    // Arms at the sides, swinging.
    let sleeve = lk.coat_dark.max(lk.coat - 0.06);
    for (i, side) in [-1.0f32, 1.0].iter().enumerate() {
        let s = if i == 0 { -a.swing } else { a.swing };
        let sh = (16.0 + side * 8.2 * bw, 21.0);
        let hand = (16.0 + side * 9.6 * bw, 31.4 + s * 1.2);
        sk.limb(&[sh, (16.0 + side * 10.6 * bw, 26.4), hand], 3.3, sleeve);
        if i == 1 && lk.kit != Kit::Soldier {
            // His gun hand (screen-right from behind): the pistol hangs past his hip, muzzle down.
            pistol_side(sk, hand, 76.0, 1.15, true, pistol_metal(lk));
        }
        glove(sk, hand, 2.3, if i == 0 { 180.0 } else { 0.0 });
    }
    // Back of the head: cropped hair, a bull neck with folds.
    sk.oval((16.0, 18.0), 3.4, 1.8, SKIN).inner();
    sk.brush(&[(13.6, 17.4), (16.0, 17.9), (18.4, 17.4)], 0.4).brush(&[(13.8, 18.6), (16.0, 19.0), (18.2, 18.6)], 0.4);
    let collar = if lk.kit == Kit::Boss { lk.band } else { lk.coat_dark };
    sk.poly(&[(12.4, 19.0), (19.6, 19.0), (20.0, 20.6), (12.0, 20.6)], collar).inner();
    sk.oval((9.6, 12.9), 1.2, 1.7, SKIN).oval((22.4, 12.9), 1.2, 1.7, SKIN);
    sk.blob(&[(11.4, 8.6), (16.0, 7.4), (20.6, 8.6), (22.2, 12.6), (21.4, 16.0), (16.0, 17.4), (10.6, 16.0), (9.8, 12.6)], SKIN);
    sk.spot(&[(10.6, 9.6), (21.4, 9.6), (21.8, 13.2), (16.0, 14.4), (10.2, 13.2)], 0.5);
    for x in [12.0, 14.0, 16.0, 18.0, 20.0] {
        sk.line(&[(x, 10.4), (x + 0.2, 12.8)], 0.2);
    }
    match lk.kit {
        Kit::Guard => {
            sk.blob(&[(9.4, 9.4), (9.2, 6.4), (12.0, 4.4), (16.0, 3.8), (20.0, 4.4), (22.8, 6.4), (22.6, 9.4), (16.0, 10.0)], lk.hat);
            sk.poly(&[(9.4, 8.0), (22.6, 8.0), (22.6, 10.0), (9.4, 10.0)], lk.band).inner();
        }
        Kit::Soldier => {
            sk.blob(&[(8.2, 12.6), (8.6, 7.2), (11.6, 4.4), (16.0, 3.4), (20.4, 4.4), (23.4, 7.2), (23.8, 12.6), (16.0, 12.0)], lk.hat);
            sk.poly(&[(8.7, 8.0), (23.3, 8.0), (23.4, 9.4), (8.6, 9.4)], lk.band).inner();
            sk.brush(&[(13.0, 5.2), (14.0, 8.0)], 0.35).brush(&[(19.0, 5.4), (18.4, 8.0)], 0.35);
        }
        Kit::Boss => {
            sk.blob(&[(7.8, 9.6), (6.6, 5.0), (9.8, 1.6), (16.0, 0.6), (22.2, 1.6), (25.4, 5.0), (24.2, 9.6), (16.0, 10.2)], lk.hat);
            sk.dot((20.4, 3.2), 3.0, 0.8, 0.46);
            sk.poly(&[(8.4, 7.6), (23.6, 7.6), (23.4, 9.8), (8.6, 9.8)], lk.band).inner();
        }
    }
}

// ---- Lying -------------------------------------------------------------------------------------------------------

/// Flat on his back, head to screen-right, one knee up, hat beside him, crossed-out eye.
fn lying(sk: &mut Sketch, b: Transform, lk: Look) {
    // Lying men are drawn a little smaller so the whole length fits the frame.
    let fit = b.pre_concat(squash(0.93, 1.0, (16.0, 48.0)));
    sk.xf = fit;
    let sleeve = lk.coat_dark.max(lk.coat - 0.06);
    // Far arm flat on the floor.
    sk.limb(&[(20.4, 46.2), (16.0, 47.0), (12.6, 46.6)], 2.8, (sleeve - 0.08).max(0.05));
    // Legs: one flat, one knee up.
    sk.limb(&[(9.6, 46.0), (5.8, 46.4), (3.6, 46.2)], 3.4, (lk.legs - 0.08).max(0.05));
    sk.blob(&[(0.8, 47.4), (1.0, 44.6), (3.0, 44.2), (3.6, 47.6)], lk.boots);
    sk.limb(&[(9.4, 44.6), (6.0, 39.8), (3.8, 43.8)], 3.6, lk.legs);
    sk.blob(&[(1.2, 46.8), (1.6, 43.0), (4.4, 42.2), (5.2, 46.4)], lk.boots);
    // Torso along the floor (the coat spreads for the boss).
    let torso: Vec<P> = if lk.kit == Kit::Boss {
        vec![(5.6, 43.4), (14.0, 40.6), (22.0, 41.0), (23.6, 44.4), (22.0, 47.6), (12.0, 47.9), (4.4, 47.6)]
    } else {
        vec![(8.0, 42.0), (15.0, 40.6), (22.0, 41.2), (23.4, 44.4), (22.0, 47.4), (15.0, 47.8), (8.0, 47.4), (7.0, 44.6)]
    };
    sk.blob(&torso, lk.coat);
    sk.poly(&[(10.2, 41.6), (11.8, 41.2), (12.2, 47.8), (10.6, 47.8)], lk.band).inner();
    if lk.kit == Kit::Soldier {
        sk.limb(&[(14.0, 41.4), (21.0, 47.0)], 1.6, 0.28).inner();
    }
    // Near arm flopped over the chest.
    sk.limb(&[(20.0, 42.0), (17.0, 39.2), (14.4, 40.2)], 3.0, sleeve);
    if lk.kit != Kit::Soldier {
        // Still clutching the pistol, muzzle down at the floor.
        pistol_side(sk, (13.6, 40.4), 150.0, 0.9, true, pistol_metal(lk));
    }
    glove(sk, (13.6, 40.4), 2.2, 200.0);
    // Head in profile, face up, nose to the ceiling.
    sk.blob(&[(23.0, 41.6), (25.0, 40.2), (27.2, 39.8), (28.4, 38.0), (29.6, 39.2), (30.6, 41.0), (30.8, 43.8), (29.4, 46.6), (26.0, 47.6), (23.4, 46.2)], SKIN);
    sk.spot(&[(28.4, 42.6), (30.6, 42.0), (30.6, 44.6), (29.0, 46.2)], if lk.kit == Kit::Boss { SKIN_SHADE } else { STUBBLE });
    sk.oval((25.6, 44.2), 1.1, 1.4, SKIN).inner().rimmed(0.3);
    let eye = (27.6, 41.4);
    sk.brush(&[(eye.0 - 1.0, eye.1 - 0.9), (eye.0 + 1.0, eye.1 + 0.9)], 0.55).brush(&[(eye.0 - 1.0, eye.1 + 0.9), (eye.0 + 1.0, eye.1 - 0.9)], 0.55);
    sk.oval((30.6, 43.2), 0.9, 0.6, 0.6).inner().rimmed(0.3);
    // The hat (or helmet) dropped beside the body.
    match lk.kit {
        Kit::Guard => {
            sk.blob(&[(17.0, 39.6), (17.6, 37.4), (21.0, 36.6), (24.0, 37.6), (24.4, 39.6)], lk.hat);
            sk.blob(&[(23.4, 39.4), (26.6, 39.6), (26.2, 40.4), (23.4, 40.2)], 0.06);
        }
        Kit::Soldier => {
            sk.blob(&[(16.0, 40.0), (17.0, 36.8), (20.6, 35.8), (24.0, 37.0), (24.6, 40.2), (20.2, 39.6)], lk.hat);
            sk.poly(&[(16.6, 38.4), (24.2, 38.4), (24.4, 39.4), (16.4, 39.4)], lk.band).inner();
        }
        Kit::Boss => {
            sk.blob(&[(15.6, 39.8), (15.2, 36.4), (19.6, 34.6), (25.2, 35.6), (25.6, 39.8)], lk.hat);
            sk.blob(&[(24.6, 39.6), (28.4, 39.8), (28.0, 40.8), (24.6, 40.6)], 0.05);
            sk.oval((20.4, 37.2), 1.1, 1.1, 0.82).inner().rimmed(0.3);
            // The monocle, popped out on its chain.
            sk.line(&[(23.6, 44.2), (26.0, 46.4), (28.4, 46.8)], 0.22);
            sk.oval((29.2, 47.0), 0.9, 0.7, 0.9).rimmed(0.3);
        }
    }
    sk.xf = b;
    for (i, c) in [(24.0, 34.6), (29.0, 36.0), (19.0, 33.6)].iter().enumerate() {
        sk.star(*c, 1.3, 0.55, 5, i as f32 * 0.7, PAPER);
    }
}
