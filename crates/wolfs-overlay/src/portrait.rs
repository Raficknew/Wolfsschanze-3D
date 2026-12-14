//! The HUD portrait of Roman Mielnik "Dąb" in rubber-hose ink: a head close-up, bare-headed, dark hair with a side
//! part, low straight brows right over the eyes, a lean face with cheekbones, a square stubbled jaw, the sweater and
//! the leather jacket collar at the bottom. Five damage stages whose wounds add up, a wince for each stage, a dead
//! frame, and head turns for the glances. No insignia and no cross anywhere (the plaster is a single strip).
//!
//! Drawn in the portrait's own 22 x 23 unit box (one unit = one logical pixel).

use tiny_skia::Transform;
use wolfs_game::feedback::{GAZE_MAX_STAGE, Gaze, portrait_stage};

use crate::pen::{Ink, Pen, Pt, blob, curve, oval, polygon, rrect};
use crate::style::{INK, PAPER};

pub const PORTRAIT_W: f32 = 22.0;
pub const PORTRAIT_H: f32 = 23.0;

const SKIN: Ink = Ink::rgb(208, 198, 180);
const SKIN_PALE: Ink = Ink::rgb(222, 216, 204);
const SKIN_SHADE: Ink = Ink::rgb(166, 156, 140);
const HAIR: Ink = Ink::rgb(62, 57, 51);
const HAIR_SHEEN: Ink = Ink::rgb(104, 97, 88);
const JACKET: Ink = Ink::rgb(52, 48, 44);
const SWEATER: Ink = Ink::rgb(130, 124, 113);
const BRUISE: Ink = Ink::rgb(84, 78, 72);
const STUBBLE: Ink = Ink::rgb(120, 112, 100);
const RIM: f32 = 0.42;

/// Which frame of the portrait to draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pose {
    /// Damage stage 0..=4 (wounds add up).
    pub stage: i32,
    pub wince: bool,
    pub dead: bool,
    /// -1 head turned screen-left, 0 ahead, 1 screen-right.
    pub gaze: Gaze,
}

/// The frame for the player's state: dead at no health; otherwise the stage for the health, wincing or not; the
/// head turns only up to stage GAZE_MAX_STAGE and never in a wince.
pub fn portrait_pose(health: i32, wince: bool, gaze: Gaze) -> Pose {
    if health <= 0 {
        return Pose { stage: 4, wince: false, dead: true, gaze: 0 };
    }
    let stage = portrait_stage(health);
    let gaze = if wince || stage > GAZE_MAX_STAGE { 0 } else { gaze.signum() };
    Pose { stage, wince, dead: false, gaze }
}

fn sym(p: &[Pt]) -> Vec<Pt> {
    p.iter().map(|&(x, y)| (22.0 - x, y)).collect()
}

/// Draws the portrait with its box's top-left at (x, y).
pub fn draw_portrait(pen: &mut Pen, x: f32, y: f32, pose: Pose) {
    let base = pen.xf;
    let at = Transform::from_translate(x, y).post_concat(base);
    let g = f32::from(pose.gaze);
    let skin = if pose.dead { SKIN_PALE } else { SKIN };

    // Clothes and neck stay put when he turns his head.
    pen.xf = at;
    pen.shape(&rrect(8.0, 16.5, 6.0, 5.0, 1.0).unwrap(), SKIN_SHADE, RIM, INK);
    pen.shape(&blob(&[(5.0, 20.3), (11.0, 19.4), (17.0, 20.3), (18.6, 23.8), (3.4, 23.8)]).unwrap(), SWEATER, RIM, INK);
    pen.line(&[(6.0, 21.4), (16.0, 21.4)], 0.3, INK.alpha(0.6));
    let collar = [(-0.5, 23.8), (1.2, 19.0), (7.2, 20.2), (5.2, 23.8)];
    pen.shape(&polygon(&collar).unwrap(), JACKET, RIM, INK);
    pen.shape(&polygon(&sym(&collar)).unwrap(), JACKET, RIM, INK);
    pen.line(&[(2.2, 20.0), (5.4, 20.8)], 0.25, HAIR_SHEEN);

    // The head turns: the outline a little, the features more.
    let head = at.pre_translate(g * 0.45, 0.0);
    let face = at.pre_translate(g * 1.0, 0.0);
    pen.xf = head;
    // The ear on the side he turns towards goes behind the head; the other shows.
    for (ex, side) in [(3.5, -1.0), (18.5, 1.0)] {
        if g == side {
            continue;
        }
        let ex = ex - g * 0.35;
        pen.shape(&oval((ex, 11.8), 1.25, 1.9).unwrap(), skin, RIM, INK);
        pen.line(&[(ex - side * 0.1, 11.0), (ex + side * 0.25, 12.4)], 0.3, SKIN_SHADE);
    }
    let skull = [
        (4.3, 8.0),
        (5.0, 3.8),
        (8.0, 1.7),
        (11.0, 1.3),
        (14.0, 1.7),
        (17.0, 3.8),
        (17.7, 8.0),
        (17.5, 13.0),
        (16.7, 16.3),
        (14.2, 18.6),
        (11.0, 19.3),
        (7.8, 18.6),
        (5.3, 16.3),
        (4.5, 13.0),
    ];
    let skull_path = blob(&skull).unwrap();
    pen.shape(&skull_path, skin, RIM, INK);
    let inside = pen.mask(&skull_path);

    // Shading and stubble, clipped to the face.
    pen.clip = Some(inside);
    pen.xf = face;
    let jaw = [(4.0, 14.2), (8.0, 15.0), (11.0, 14.6), (14.0, 15.0), (18.0, 14.2), (18.0, 20.0), (4.0, 20.0)];
    if !pose.dead {
        pen.fill(&blob(&jaw).unwrap(), STUBBLE.alpha(0.32));
        for i in 0..22 {
            let fx = 6.0 + (i as f32 * 4.37) % 10.0;
            let fy = 15.4 + (i as f32 * 2.71) % 3.0;
            pen.dot((fx, fy), 0.16, STUBBLE.alpha(0.85));
        }
    }
    // Cheekbones: a shadow plane under each.
    for side in [false, true] {
        let p = [(5.0, 12.3), (7.5, 13.6), (6.2, 15.6), (4.8, 14.6)];
        let p: Vec<Pt> = if side { sym(&p) } else { p.to_vec() };
        pen.fill(&blob(&p).unwrap(), SKIN_SHADE.alpha(0.55));
    }
    // Shadow side of the face (light from upper left).
    pen.fill(&blob(&[(16.0, 6.0), (18.5, 6.0), (18.5, 17.0), (15.5, 17.5), (16.6, 12.0)]).unwrap(), SKIN_SHADE.alpha(0.45));
    pen.clip = None;

    // Hair: dark, side part on his right (screen-left), a forelock over the brow.
    pen.xf = head;
    let hair = [
        (3.9, 9.2),
        (4.0, 5.0),
        (6.3, 1.9),
        (11.0, 0.5),
        (15.7, 1.5),
        (18.1, 4.4),
        (18.1, 9.0),
        (17.0, 6.2),
        (14.0, 4.8),
        (10.0, 5.6),
        (7.2, 4.6),
        (5.2, 6.4),
    ];
    pen.shape(&blob(&hair).unwrap(), HAIR, RIM, INK);
    pen.xf = face;
    pen.stroke(&curve(&[(8.4, 1.4), (7.8, 3.0), (7.4, 4.7)]).unwrap(), 0.4, INK);
    pen.stroke(&curve(&[(9.4, 1.6), (12.5, 2.2), (15.5, 3.4)]).unwrap(), 0.35, HAIR_SHEEN);
    pen.stroke(&curve(&[(5.4, 4.0), (6.4, 2.8), (7.6, 2.2)]).unwrap(), 0.3, HAIR_SHEEN);

    damage(pen, pose.stage, pose.dead);
    if pose.dead {
        dead_face(pen);
    } else if pose.wince {
        wince_face(pen);
    } else {
        calm_face(pen, g);
    }
    if pose.stage >= 4 {
        bandage(pen);
    }
    pen.xf = base;
}

fn brows(pen: &mut Pen, l: [Pt; 2], r: [Pt; 2]) {
    pen.stroke(&curve(&[l[0], ((l[0].0 + l[1].0) / 2.0, (l[0].1 + l[1].1) / 2.0 - 0.15), l[1]]).unwrap(), 1.05, INK);
    pen.stroke(&curve(&[r[0], ((r[0].0 + r[1].0) / 2.0, (r[0].1 + r[1].1) / 2.0 - 0.15), r[1]]).unwrap(), 1.05, INK);
}

fn nose(pen: &mut Pen) {
    pen.stroke(&curve(&[(11.0, 9.8), (11.6, 12.2), (12.1, 13.3), (11.4, 13.9), (10.5, 13.7)]).unwrap(), 0.42, INK);
    pen.dot((10.9, 13.3), 0.35, SKIN_SHADE);
}

fn calm_face(pen: &mut Pen, g: f32) {
    brows(pen, [(4.9, 8.5), (9.4, 8.2)], [(12.6, 8.2), (17.1, 8.5)]);
    for cx in [7.2, 14.8] {
        pen.shape(&oval((cx, 10.35), 1.55, 1.12).unwrap(), PAPER, 0.3, INK);
        // Pupils: dark and narrow, looking where he turns.
        let px = cx + g * 0.62;
        pen.fill(&oval((px, 10.45), 0.72, 0.98).unwrap(), INK);
        pen.dot((px - 0.25, 10.05), 0.2, PAPER);
        // Heavy upper lid: a stern look.
        pen.line(&[(cx - 1.6, 9.55), (cx + 1.6, 9.55)], 0.45, INK);
    }
    nose(pen);
    pen.stroke(&curve(&[(9.0, 15.95), (11.0, 15.55), (13.0, 15.95)]).unwrap(), 0.55, INK);
    pen.line(&[(10.6, 17.6), (11.4, 17.6)], 0.25, SKIN_SHADE);
}

fn wince_face(pen: &mut Pen) {
    // Brows pinched to the nose, a furrow between them.
    brows(pen, [(4.9, 7.8), (9.7, 9.1)], [(12.3, 9.1), (17.1, 7.8)]);
    pen.line(&[(10.5, 7.4), (10.7, 9.0)], 0.3, INK);
    pen.line(&[(11.5, 7.4), (11.3, 9.0)], 0.3, INK);
    // Eyes screwed shut, with a crease under each.
    pen.line(&[(5.8, 9.6), (8.3, 10.4), (5.8, 11.1)], 0.5, INK);
    pen.line(&[(16.2, 9.6), (13.7, 10.4), (16.2, 11.1)], 0.5, INK);
    pen.line(&[(5.9, 12.1), (7.9, 11.6)], 0.25, SKIN_SHADE);
    pen.line(&[(16.1, 12.1), (14.1, 11.6)], 0.25, SKIN_SHADE);
    nose(pen);
    // Narrow bared teeth, corners down.
    pen.shape(&rrect(8.5, 14.8, 5.0, 1.9, 0.7).unwrap(), PAPER, 0.4, INK);
    for tx in [9.75, 11.0, 12.25] {
        pen.line(&[(tx, 14.9), (tx, 16.6)], 0.22, INK);
    }
    pen.line(&[(8.4, 15.8), (13.6, 15.8)], 0.2, INK);
    pen.line(&[(8.5, 16.4), (7.9, 17.2)], 0.35, INK);
    pen.line(&[(13.5, 16.4), (14.1, 17.2)], 0.35, INK);
    // A drop of sweat flying off the temple.
    pen.shape(&blob(&[(18.6, 5.4), (19.4, 6.9), (18.6, 7.5), (17.9, 6.9)]).unwrap(), PAPER, 0.28, INK);
}

fn dead_face(pen: &mut Pen) {
    brows(pen, [(5.0, 8.7), (9.3, 8.7)], [(12.7, 8.7), (17.0, 8.7)]);
    // Lids closed: sagging arcs.
    for cx in [7.2, 14.8] {
        pen.stroke(&curve(&[(cx - 1.5, 10.2), (cx, 10.9), (cx + 1.5, 10.2)]).unwrap(), 0.45, INK);
        pen.line(&[(cx - 1.2, 11.6), (cx + 1.0, 11.8)], 0.22, SKIN_SHADE);
    }
    nose(pen);
    pen.shape(&oval((11.0, 16.1), 1.2, 0.75).unwrap(), INK, 0.0, INK);
}

/// Wounds by stage; each stage keeps the ones before.
fn damage(pen: &mut Pen, stage: i32, dead: bool) {
    let mark = if dead { BRUISE.alpha(0.8) } else { BRUISE };
    if stage >= 1 {
        // A cut on his right cheekbone and a knock over the left brow.
        pen.line(&[(5.6, 13.4), (7.1, 12.5)], 0.38, INK);
        pen.dot((16.4, 7.1), 0.9, mark.alpha(0.55));
    }
    if stage >= 2 {
        // A sticking plaster, one strip, on the forehead; the cut has bled.
        pen.line(&[(6.3, 13.1), (6.1, 14.7)], 0.3, mark);
        let strip = Transform::from_rotate_at(-18.0, 14.3, 5.9).post_concat(pen.xf);
        let saved = pen.xf;
        pen.xf = strip;
        pen.shape(&rrect(12.2, 5.3, 4.2, 1.3, 0.4).unwrap(), PAPER, 0.3, INK);
        for hx in [13.4, 14.3, 15.2] {
            pen.dot((hx, 5.95), 0.12, Ink::rgb(150, 142, 128));
        }
        pen.xf = saved;
    }
    if stage >= 3 {
        // A black eye on his right, a split lip.
        pen.fill(&oval((7.2, 10.6), 2.4, 1.95).unwrap(), mark.alpha(0.7));
        pen.line(&[(12.5, 15.3), (13.0, 16.5)], 0.32, INK);
        pen.dot((13.0, 16.9), 0.25, mark);
    }
    if stage >= 4 {
        pen.dot((15.4, 16.4), 1.1, mark.alpha(0.5));
        pen.shape(&blob(&[(3.8, 10.4), (4.3, 11.8), (3.8, 12.3), (3.3, 11.8)]).unwrap(), PAPER, 0.25, INK);
    }
}

/// Stage 4: a bandage wound round the head over the brow.
fn bandage(pen: &mut Pen) {
    let band = [(4.2, 4.2), (11.0, 3.5), (17.8, 4.2), (17.9, 6.4), (11.0, 5.9), (4.1, 6.4)];
    pen.shape(&polygon(&band).unwrap(), PAPER, 0.35, INK);
    pen.line(&[(6.0, 4.1), (7.2, 6.2)], 0.2, Ink::rgb(150, 142, 128));
    pen.line(&[(13.5, 3.7), (14.4, 6.0)], 0.2, Ink::rgb(150, 142, 128));
    pen.dot((8.6, 5.0), 0.7, BRUISE.alpha(0.75));
}
