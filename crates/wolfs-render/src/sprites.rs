//! Billboards and the first-person weapon: the sprite atlas, its frame keys, and the choice of frame per enemy,
//! pickup and decor object (a port of the TypeScript frame rules). Stage 2 fills the atlas with placeholder ink
//! silhouettes; stage 3 replaces `placeholder_atlas` with the real art behind the same keys.

use std::collections::HashMap;

use crate::raster::Canvas;
use wolfs_game::image::RgbaImage;
use wolfs_sim::core::{Vec2, angle_to, norm_angle};
use wolfs_sim::level::{DecorSprite, LevelObject, PickupKind};
use wolfs_sim::sim::{ActorKind, AiState, Status, WeaponId, World};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum View {
    Front,
    Side,
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pose {
    Stand,
    /// Walk frame 0 or 1.
    Walk(u8),
    Aim,
    Fire,
    Pain,
    /// Death stage 0..DEATH_STAGES-1; the last one lies on the floor.
    Death(u8),
}

pub const WALK_FRAMES: u8 = 2;
pub const DEATH_STAGES: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WeaponFrame {
    Idle,
    Fire,
    Recover,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpriteKey {
    /// Stand and walk frames exist per view; aim, fire, pain and death only from the front.
    Enemy { kind: ActorKind, view: View, pose: Pose },
    Pickup(PickupKind),
    Decor(DecorSprite, View),
    LampWarm,
    LampRed,
    /// The first-person weapon; drawn in screen space over the bottom of the view.
    Weapon(WeaponId, WeaponFrame),
}

/// Where a frame sits in the atlas and how big it stands in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AtlasFrame {
    /// Normalised atlas rectangle: u0, v0 (top-left), u1, v1.
    pub uv: [f32; 4],
    /// World width and height in tiles / wall heights (unused for weapons).
    pub world_w: f32,
    pub world_h: f32,
}

/// The sprite art: one RGBA image (grey + alpha) for the billboards, one for the first-person weapon frames (drawn
/// at a higher texel density, so they have their own texture), and the frame table. A weapon key's `uv` refers to
/// `weapons`, every other key's to `image`.
pub struct Atlas {
    pub image: RgbaImage,
    pub weapons: RgbaImage,
    pub frames: HashMap<SpriteKey, AtlasFrame>,
}

/// World height of one TypeScript sprite pixel: a 48 px guard is 0.9 wall heights.
const SPRITE_PIXEL: f32 = 0.9 / 48.0;
/// Placeholder canvas texels per TypeScript sprite pixel.
const PX: f32 = 4.0;

/// Frame size in TypeScript sprite pixels (keeps the original proportions and world sizes).
pub fn enemy_frame_px(kind: ActorKind) -> (f32, f32) {
    match kind {
        ActorKind::Guard => (32.0, 48.0),
        ActorKind::Soldier => (36.0, 48.0),
        ActorKind::Dog => (32.0, 24.0),
        ActorKind::Boss => (40.0, 56.0),
    }
}

/// World height of each kind's frame (the TypeScript ENEMY_SCALE).
pub fn enemy_scale(kind: ActorKind) -> f32 {
    match kind {
        ActorKind::Guard | ActorKind::Soldier => 0.9,
        ActorKind::Dog => 0.45,
        ActorKind::Boss => 0.98,
    }
}

pub fn item_frame_px(k: PickupKind) -> (f32, f32) {
    match k {
        PickupKind::Medkit => (16.0, 13.0),
        PickupKind::Ration => (17.0, 11.0),
        PickupKind::Ammo => (15.0, 12.0),
        PickupKind::Lmg => (40.0, 12.0),
        PickupKind::Hmg => (46.0, 14.0),
        PickupKind::BrassKey | PickupKind::IronKey => (9.0, 16.0),
    }
}

pub fn decor_frame_px(k: DecorSprite, v: View) -> (f32, f32) {
    let side = v == View::Side;
    match k {
        DecorSprite::Table => (if side { 20.0 } else { 34.0 }, 28.0),
        DecorSprite::Barrel => (19.0, 27.0),
        DecorSprite::Locker => (if side { 14.0 } else { 26.0 }, 51.0),
        DecorSprite::Bunk => (if side { 24.0 } else { 48.0 }, 41.0),
    }
}

/// The first-person weapon box in sprite pixels, drawn 2x over the 320x160 view: the lower right of the view, its
/// left edge WEAPON_LEFT sprite pixels from the view's left edge, its bottom on the view's bottom edge.
pub const WEAPON_PX: (f32, f32) = (96.0, 64.0);
/// Left edge of the weapon box in sprite pixels from the view's left edge.
pub const WEAPON_LEFT: f32 = 64.0;
/// The crosshair (view centre, sprite pixel (80, 40) of the 160x80 view grid) inside the weapon box.
pub const WEAPON_AIM: (f32, f32) = (80.0 - WEAPON_LEFT, 40.0 - (80.0 - WEAPON_PX.1));

// ---- Placeholder art ----------------------------------------------------------------------------------------------

const INK: f32 = 0.04;

/// Simple shelf packer for the atlas.
struct Packer {
    w: usize,
    x: usize,
    y: usize,
    row_h: usize,
    pad: usize,
}

impl Packer {
    fn place(&mut self, w: usize, h: usize) -> (usize, usize) {
        if self.x + w + self.pad > self.w {
            self.x = 0;
            self.y += self.row_h + self.pad;
            self.row_h = 0;
        }
        let at = (self.x, self.y);
        self.x += w + self.pad;
        self.row_h = self.row_h.max(h);
        at
    }
}

/// Hat shapes of the placeholder figures.
#[derive(Clone, Copy, PartialEq)]
enum Hat {
    Cap,
    Helmet,
    BigCap,
}

#[derive(Clone, Copy)]
struct Figure {
    coat: f32,
    broad: f32,
    hat: Hat,
    long_gun: bool,
    monocle: bool,
}

fn figure_of(kind: ActorKind) -> Figure {
    match kind {
        ActorKind::Guard => Figure { coat: 0.62, broad: 1.0, hat: Hat::Cap, long_gun: false, monocle: false },
        ActorKind::Soldier => Figure { coat: 0.42, broad: 1.12, hat: Hat::Helmet, long_gun: true, monocle: false },
        _ => Figure { coat: 0.3, broad: 1.25, hat: Hat::BigCap, long_gun: false, monocle: true },
    }
}

/// A standing man in rubber-hose proportions, drawn in a frame `fw` x `fh` canvas texels, feet on the bottom row.
fn draw_man(c: &mut Canvas, f: Figure, view: View, pose: Pose) {
    let (w, h) = (c.w as f32, c.h as f32);
    let cx = w / 2.0;
    let ink = h * 0.012 + 1.2;
    let side = view == View::Side;
    let back = view == View::Back;
    // Lying corpse: the last death stage.
    if let Pose::Death(s) = pose
        && s + 1 >= DEATH_STAGES
    {
        let y = h - h * 0.08;
        c.inked_poly(&[(w * 0.08, y), (w * 0.12, y - h * 0.1), (w * 0.86, y - h * 0.09), (w * 0.9, y)], f.coat, ink);
        c.inked_ellipse(w * 0.84, y - h * 0.09, h * 0.07, h * 0.06, 0.8, ink);
        return;
    }
    let tilt = match pose {
        Pose::Death(0) => 0.18,
        Pose::Death(_) => 0.45,
        Pose::Pain => -0.1,
        _ => 0.0,
    };
    // Shoulder line and hips.
    let bw = w * 0.36 * f.broad * if side { 0.62 } else { 1.0 };
    let hip_y = h * 0.56;
    let sh_y = h * 0.26;
    let sway = |y: f32| (h - y) * tilt * 0.5;
    // Legs: noodles with boots.
    let (l_off, r_off) = match pose {
        Pose::Walk(0) => (-0.12, 0.08),
        Pose::Walk(_) => (0.08, -0.12),
        _ => (0.0, 0.0),
    };
    for (k, off) in [(-1.0f32, l_off), (1.0, r_off)] {
        let hx = cx + k * bw * 0.22 + sway(hip_y);
        let fx = cx + k * bw * 0.26 + off * w;
        let fy = h - h * 0.05;
        c.line((hx, hip_y), (fx, fy), h * 0.085 + ink * 2.0, INK);
        c.line((hx, hip_y), (fx, fy), h * 0.085, f.coat * 0.6);
        c.inked_ellipse(fx + if side { w * 0.05 } else { 0.0 }, fy, h * 0.055, h * 0.035, 0.12, ink * 0.6);
    }
    // Coat: a trapezoid flaring to the hips, skirt to the knees.
    let top = sh_y;
    let bottom = h * 0.7;
    let coat = [
        (cx - bw * 0.5 + sway(top), top),
        (cx + bw * 0.5 + sway(top), top),
        (cx + bw * 0.62 + sway(bottom), bottom),
        (cx - bw * 0.62 + sway(bottom), bottom),
    ];
    c.inked_poly(&coat, f.coat, ink);
    // Belt.
    c.line((coat[3].0 + bw * 0.08, hip_y), (coat[2].0 - bw * 0.08, hip_y), h * 0.025, INK);
    if !back && !side {
        // Buttons.
        for k in 0..3 {
            c.ellipse(cx + sway(top + h * 0.08 * k as f32), top + h * 0.06 + h * 0.08 * k as f32, h * 0.012, h * 0.012, 0.9);
        }
    }
    // Arms.
    let aim = matches!(pose, Pose::Aim | Pose::Fire);
    let arms_up = pose == Pose::Pain;
    for k in [-1.0f32, 1.0] {
        let sx = cx + k * bw * 0.5 + sway(sh_y);
        let hand = if aim && k > 0.0 {
            (cx + w * 0.04, h * 0.42)
        } else if arms_up {
            (sx + k * w * 0.16, sh_y - h * 0.1)
        } else {
            (sx + k * w * 0.06, h * 0.55)
        };
        c.line((sx, sh_y + h * 0.03), hand, h * 0.07 + ink * 2.0, INK);
        c.line((sx, sh_y + h * 0.03), hand, h * 0.07, f.coat * 0.85);
        // White cartoon glove.
        c.inked_ellipse(hand.0, hand.1, h * 0.04, h * 0.04, 0.95, ink * 0.7);
    }
    // Weapon.
    if aim {
        let at = (cx + w * 0.04, h * 0.42);
        c.inked_ellipse(at.0, at.1 - h * 0.01, h * 0.05, h * 0.05, 0.1, ink * 0.6);
        if pose == Pose::Fire {
            // Muzzle flash: a white star.
            let r = h * 0.12;
            let mut pts = Vec::new();
            for i in 0..16 {
                let a = i as f32 * std::f32::consts::PI / 8.0;
                let rr = if i % 2 == 0 { r } else { r * 0.45 };
                pts.push((at.0 + a.cos() * rr, at.1 - h * 0.02 + a.sin() * rr));
            }
            c.inked_poly(&pts, 1.0, ink * 0.8);
        }
    } else if f.long_gun && !back {
        c.line((cx - bw * 0.6, h * 0.62), (cx + bw * 0.7, h * 0.3), h * 0.04 + ink, INK);
    }
    // Head.
    let head_c = (cx + sway(h * 0.12) + if side { w * 0.03 } else { 0.0 }, h * 0.15);
    let hr = h * 0.095;
    c.inked_ellipse(head_c.0, head_c.1, hr, hr * 1.08, if back { 0.3 } else { 0.86 }, ink);
    if !back {
        // Pie-cut eyes (black ovals with a wedge of white) and a hard mouth.
        let eyes: &[f32] = if side { &[0.35] } else { &[-0.35, 0.35] };
        for &e in eyes {
            let ex = head_c.0 + e * hr;
            c.ellipse(ex, head_c.1 - hr * 0.05, hr * 0.17, hr * 0.28, INK);
            c.poly(&[(ex, head_c.1 - hr * 0.05), (ex + hr * 0.14, head_c.1 - hr * 0.3), (ex + hr * 0.2, head_c.1 - hr * 0.1)], 0.95);
        }
        let my = head_c.1 + hr * 0.5;
        let frown = if pose == Pose::Pain { -hr * 0.15 } else { hr * 0.06 };
        c.line((head_c.0 - hr * 0.3, my + frown), (head_c.0 + hr * 0.3, my + frown), hr * 0.1, INK);
        if f.monocle {
            c.inked_ellipse(head_c.0 + hr * 0.35, head_c.1 - hr * 0.05, hr * 0.3, hr * 0.3, 0.98, ink * 0.5);
        }
    }
    // Hat.
    match f.hat {
        Hat::Helmet => {
            c.inked_ellipse(head_c.0, head_c.1 - hr * 0.45, hr * 1.25, hr * 0.75, 0.32, ink);
            c.rect(head_c.0 - hr * 1.3, head_c.1 - hr * 0.3, head_c.0 + hr * 1.3, head_c.1 - hr * 0.05, 0.32);
        }
        Hat::Cap | Hat::BigCap => {
            let s = if f.hat == Hat::BigCap { 1.5 } else { 1.0 };
            c.inked_poly(
                &[
                    (head_c.0 - hr * 1.15 * s, head_c.1 - hr * 0.55),
                    (head_c.0 + hr * 1.15 * s, head_c.1 - hr * 0.55),
                    (head_c.0 + hr * 0.95 * s, head_c.1 - hr * (0.95 + 0.4 * s)),
                    (head_c.0 - hr * 0.95 * s, head_c.1 - hr * (0.95 + 0.4 * s)),
                ],
                0.2,
                ink,
            );
            c.line((head_c.0 - hr * 1.2 * s, head_c.1 - hr * 0.5), (head_c.0 + hr * 1.3 * s, head_c.1 - hr * 0.5), hr * 0.25, INK);
        }
    }
}

fn draw_dog(c: &mut Canvas, view: View, pose: Pose) {
    let (w, h) = (c.w as f32, c.h as f32);
    let ink = h * 0.02 + 1.2;
    let fur = 0.35;
    if let Pose::Death(s) = pose
        && s + 1 >= DEATH_STAGES
    {
        c.inked_ellipse(w * 0.5, h * 0.85, w * 0.38, h * 0.12, fur, ink);
        c.inked_ellipse(w * 0.85, h * 0.82, w * 0.1, h * 0.1, fur, ink);
        return;
    }
    let side = view == View::Side;
    let lunge = if pose == Pose::Fire { w * 0.05 } else { 0.0 };
    let body_w = if side { w * 0.34 } else { w * 0.18 };
    let by = h * 0.5;
    let step = match pose {
        Pose::Walk(0) => 0.08,
        Pose::Walk(_) => -0.08,
        _ => 0.0,
    };
    // Legs.
    let legs: &[f32] = if side { &[-0.24, -0.12, 0.12, 0.24] } else { &[-0.1, 0.1] };
    for (i, &lx) in legs.iter().enumerate() {
        let swing = if i % 2 == 0 { step } else { -step };
        let x = w * 0.5 + lx * w;
        c.line((x, by), (x + swing * w, h * 0.95), w * 0.05 + ink, INK);
        c.line((x, by), (x + swing * w, h * 0.95), w * 0.05, fur * 0.8);
    }
    c.inked_ellipse(w * 0.5, by, body_w, h * 0.2, fur, ink);
    if side {
        // Tail.
        c.line((w * 0.5 - body_w, by - h * 0.05), (w * 0.08, by - h * 0.3), w * 0.03 + ink, INK);
    }
    // Head and ears; pointy, mean.
    let hx = if side { w * 0.5 + body_w * 0.9 + lunge } else { w * 0.5 };
    let hy = by - h * 0.18;
    let back = view == View::Back;
    c.inked_ellipse(hx, hy, h * 0.17, h * 0.15, if back { 0.25 } else { fur + 0.08 }, ink);
    for k in [-1.0f32, 1.0] {
        let ex = hx + k * h * 0.11;
        c.inked_poly(&[(ex - h * 0.05, hy - h * 0.08), (ex + h * 0.05, hy - h * 0.08), (ex + k * h * 0.03, hy - h * 0.32)], 0.2, ink * 0.8);
    }
    if !back {
        c.ellipse(hx - h * 0.06, hy - h * 0.02, h * 0.035, h * 0.05, 0.97);
        c.ellipse(hx + h * 0.06, hy - h * 0.02, h * 0.035, h * 0.05, 0.97);
        c.ellipse(hx - h * 0.06, hy - h * 0.01, h * 0.018, h * 0.03, INK);
        c.ellipse(hx + h * 0.06, hy - h * 0.01, h * 0.018, h * 0.03, INK);
        let open = matches!(pose, Pose::Aim | Pose::Fire);
        let mh = if open { h * 0.08 } else { h * 0.03 };
        c.inked_ellipse(hx, hy + h * 0.09, h * 0.07, mh, 0.05, ink * 0.5);
        if open {
            for k in [-1.0f32, 1.0] {
                c.poly(&[(hx + k * h * 0.04, hy + h * 0.05), (hx + k * h * 0.02, hy + h * 0.05), (hx + k * h * 0.03, hy + h * 0.1)], 1.0);
            }
        }
    }
}

fn draw_pickup(c: &mut Canvas, k: PickupKind) {
    let (w, h) = (c.w as f32, c.h as f32);
    let ink = 2.0;
    match k {
        PickupKind::Medkit => {
            c.inked_poly(&[(2.0, h * 0.25), (w - 2.0, h * 0.25), (w - 2.0, h - 2.0), (2.0, h - 2.0)], 0.92, ink);
            c.rect(w * 0.4, h * 0.1, w * 0.6, h * 0.25, 0.3);
            // A drop, never a cross.
            c.ellipse(w * 0.5, h * 0.68, w * 0.12, h * 0.16, INK);
            c.poly(&[(w * 0.39, h * 0.62), (w * 0.61, h * 0.62), (w * 0.5, h * 0.38)], INK);
        }
        PickupKind::Ration => {
            c.inked_poly(&[(4.0, 4.0), (w - 4.0, 4.0), (w - 4.0, h - 2.0), (4.0, h - 2.0)], 0.75, ink);
            c.line((4.0, h * 0.45), (w - 4.0, h * 0.45), 1.6, INK);
            c.line((4.0, h * 0.7), (w - 4.0, h * 0.7), 1.6, INK);
        }
        PickupKind::Ammo => {
            c.inked_poly(&[(2.0, h * 0.35), (w - 2.0, h * 0.35), (w - 2.0, h - 2.0), (2.0, h - 2.0)], 0.5, ink);
            for i in 0..4 {
                let x = w * (0.2 + 0.2 * i as f32);
                c.inked_poly(&[(x - 3.0, h * 0.35), (x + 3.0, h * 0.35), (x + 3.0, h * 0.12), (x, h * 0.02), (x - 3.0, h * 0.12)], 0.9, 1.2);
            }
        }
        PickupKind::Lmg | PickupKind::Hmg => {
            let heavy = k == PickupKind::Hmg;
            c.inked_poly(&[(2.0, h * 0.3), (w * 0.62, h * 0.25), (w * 0.62, h * 0.6), (w * 0.3, h * 0.62), (w * 0.12, h - 2.0), (2.0, h * 0.85)], 0.3, ink);
            c.line((w * 0.6, h * 0.38), (w - 2.0, h * 0.38), h * if heavy { 0.22 } else { 0.14 }, INK);
            if heavy {
                for i in 0..4 {
                    c.ellipse(w * (0.7 + 0.06 * i as f32), h * 0.38, 1.6, 1.6, 0.8);
                }
            } else {
                c.inked_poly(&[(w * 0.42, h * 0.6), (w * 0.52, h * 0.6), (w * 0.5, h - 2.0), (w * 0.44, h - 2.0)], 0.2, 1.2);
            }
        }
        PickupKind::BrassKey | PickupKind::IronKey => {
            let lum = if k == PickupKind::BrassKey { 0.95 } else { 0.28 };
            c.inked_ellipse(w * 0.5, h * 0.22, w * 0.36, w * 0.36, lum, ink);
            c.ellipse(w * 0.5, h * 0.22, w * 0.13, w * 0.13, INK);
            c.inked_poly(&[(w * 0.4, h * 0.4), (w * 0.6, h * 0.4), (w * 0.6, h - 2.0), (w * 0.4, h - 2.0)], lum, 1.4);
            c.inked_poly(&[(w * 0.6, h * 0.75), (w * 0.9, h * 0.75), (w * 0.9, h * 0.88), (w * 0.6, h * 0.88)], lum, 1.2);
        }
    }
}

fn draw_decor(c: &mut Canvas, k: DecorSprite, view: View) {
    let (w, h) = (c.w as f32, c.h as f32);
    let ink = 2.4;
    match k {
        DecorSprite::Table => {
            c.inked_poly(&[(1.0, h * 0.2), (w - 1.0, h * 0.2), (w - 1.0, h * 0.32), (1.0, h * 0.32)], 0.55, ink);
            for x in [w * 0.1, w * 0.9] {
                c.inked_poly(&[(x - 3.0, h * 0.32), (x + 3.0, h * 0.32), (x + 3.0, h - 1.0), (x - 3.0, h - 1.0)], 0.45, 1.6);
            }
        }
        DecorSprite::Barrel => {
            c.inked_poly(&[(w * 0.1, h * 0.05), (w * 0.9, h * 0.05), (w * 0.95, h * 0.5), (w * 0.9, h - 1.0), (w * 0.1, h - 1.0), (w * 0.05, h * 0.5)], 0.5, ink);
            for y in [0.25, 0.75] {
                c.line((w * 0.07, h * y), (w * 0.93, h * y), 3.0, INK);
            }
            c.line((w * 0.3, h * 0.1), (w * 0.3, h * 0.9), 2.0, 0.85);
        }
        DecorSprite::Locker => {
            c.inked_poly(&[(1.0, 1.0), (w - 1.0, 1.0), (w - 1.0, h - 1.0), (1.0, h - 1.0)], 0.48, ink);
            if view != View::Back && view != View::Side {
                c.line((w * 0.5, 2.0), (w * 0.5, h - 2.0), 2.0, INK);
                for k in 0..3 {
                    let y = h * 0.1 + k as f32 * 6.0;
                    c.line((w * 0.15, y), (w * 0.4, y), 1.4, INK);
                    c.line((w * 0.6, y), (w * 0.85, y), 1.4, INK);
                }
            }
        }
        DecorSprite::Bunk => {
            for y in [h * 0.25, h * 0.7] {
                c.inked_poly(&[(1.0, y), (w - 1.0, y), (w - 1.0, y + h * 0.1), (1.0, y + h * 0.1)], 0.85, ink);
            }
            for x in [3.0, w - 3.0] {
                c.line((x, 2.0), (x, h - 1.0), 4.0, INK);
            }
        }
    }
}

fn draw_lamp(c: &mut Canvas, red: bool) {
    let (w, h) = (c.w as f32, c.h as f32);
    if red {
        // Glass dome with guard bars.
        c.inked_ellipse(w * 0.5, h * 0.55, w * 0.32, h * 0.32, 0.95, 2.0);
        for k in [-0.15f32, 0.0, 0.15] {
            c.line((w * (0.5 + k), h * 0.25), (w * (0.5 + k * 1.3), h * 0.85), 1.6, INK);
        }
    } else {
        // Stepped shade over a bare bulb.
        c.inked_ellipse(w * 0.5, h * 0.62, w * 0.18, h * 0.2, 1.0, 1.8);
        c.inked_poly(&[(w * 0.22, h * 0.48), (w * 0.78, h * 0.48), (w * 0.62, h * 0.2), (w * 0.38, h * 0.2)], 0.15, 2.0);
        c.line((w * 0.5, 0.0), (w * 0.5, h * 0.2), 3.0, INK);
    }
}

fn draw_weapon(c: &mut Canvas, id: WeaponId, frame: WeaponFrame) {
    // Drawn in the TypeScript 160x48 box (crosshair at sprite pixel (80, 8)) and moved into the weapon box, where the
    // crosshair is WEAPON_AIM, at PX texels per pixel.
    let s = PX;
    let (ox, oy) = (WEAPON_AIM.0 - 80.0, WEAPON_AIM.1 - 8.0);
    let p = |x: f32, y: f32| ((x + ox) * s, (y + oy) * s);
    let e = |c: &mut Canvas, x: f32, y: f32, rx: f32, ry: f32, g: f32, w: f32| c.inked_ellipse((x + ox) * s, (y + oy) * s, rx, ry, g, w);
    let kick = match frame {
        WeaponFrame::Idle => 0.0,
        WeaponFrame::Fire => 4.0,
        WeaponFrame::Recover => 2.0,
    };
    let ink = 2.0 * s * 0.5;
    // Sleeve and glove from the bottom right.
    let skin = 0.95;
    let sleeve = 0.32;
    match id {
        WeaponId::Knife => {
            c.inked_poly(&[p(118.0, 48.0), p(140.0, 48.0), p(124.0, 30.0 + kick), p(108.0, 34.0 + kick)], sleeve, ink);
            e(c, 116.0, 30.0 + kick, 9.0 * s, 7.0 * s, skin, ink);
            c.inked_poly(&[p(110.0, 26.0 + kick), p(114.0, 24.0 + kick), p(96.0, 6.0 + kick), p(98.0, 12.0 + kick)], 0.9, ink);
        }
        _ => {
            let (len, thick) = match id {
                WeaponId::Pistol => (26.0, 5.0),
                WeaponId::Lmg => (52.0, 6.5),
                _ => (62.0, 7.5),
            };
            // Barrel line through the crosshair, slope 1/3 like the original's long guns.
            let tip = (80.0 + 4.0 + kick * 0.3, 10.0 + kick);
            let back = (tip.0 + len * 0.95, tip.1 + len * 0.32);
            let n = (-0.32, 0.95);
            let poly = [
                p(tip.0, tip.1),
                p(back.0, back.1),
                p(back.0 + n.0 * thick, back.1 + n.1 * thick),
                p(tip.0 + n.0 * thick * 0.7, tip.1 + n.1 * thick * 0.7),
            ];
            c.inked_poly(&poly, 0.3, ink);
            // Grip and the gloved hand on it.
            let g = (tip.0 + len * 0.7, tip.1 + len * 0.24 + thick);
            c.inked_poly(&[p(g.0, g.1), p(g.0 + 6.0, g.1), p(g.0 + 9.0, g.1 + 12.0), p(g.0 + 2.0, g.1 + 13.0)], 0.22, ink);
            c.inked_poly(&[p(g.0 + 2.0, 48.0), p(g.0 + 26.0, 48.0), p(g.0 + 14.0, g.1 + 10.0), p(g.0, g.1 + 12.0)], sleeve, ink);
            e(c, g.0 + 5.0, g.1 + 9.0, 7.0 * s, 6.0 * s, skin, ink);
            if id != WeaponId::Pistol {
                // Support hand under the forend.
                let fh = (tip.0 + len * 0.35, tip.1 + len * 0.12 + thick);
                e(c, fh.0, fh.1 + 3.0, 6.5 * s, 5.0 * s, skin, ink);
                c.inked_poly(&[p(fh.0 - 6.0, fh.1 + 6.0), p(fh.0 + 6.0, fh.1 + 6.0), p(fh.0 - 2.0, 48.0), p(fh.0 - 18.0, 48.0)], sleeve, ink);
            }
            if frame == WeaponFrame::Fire {
                let (fx, fy) = (tip.0 - 2.0, tip.1 + 1.0);
                let mut pts = Vec::new();
                for i in 0..14 {
                    let a = i as f32 * std::f32::consts::PI / 7.0;
                    let r = if i % 2 == 0 { 9.0 } else { 3.5 };
                    pts.push(p(fx + a.cos() * r, fy + a.sin() * r * 0.8));
                }
                c.inked_poly(&pts, 1.0, ink * 0.7);
            }
        }
    }
}

/// One atlas frame before packing: its key, its image (grey + alpha) and its world width and height.
#[derive(Clone, Debug)]
pub struct FrameArt {
    pub key: SpriteKey,
    pub image: RgbaImage,
    pub world_w: f32,
    pub world_h: f32,
}

/// The stage-2 atlas: ink placeholder silhouettes for every key the renderer asks for.
pub fn placeholder_atlas() -> Atlas {
    pack_frames(placeholder_frames())
}

/// Every key the renderer asks for, drawn as a placeholder silhouette. Also the reference list of keys a real art
/// set must cover.
pub fn placeholder_frames() -> Vec<FrameArt> {
    let mut entries: Vec<(SpriteKey, Canvas, f32, f32)> = Vec::new();
    let px = |v: f32| (v * PX).ceil() as usize;
    for kind in [ActorKind::Guard, ActorKind::Soldier, ActorKind::Dog, ActorKind::Boss] {
        let (fw, fh) = enemy_frame_px(kind);
        let world_h = enemy_scale(kind);
        let world_w = world_h * fw / fh;
        let mut poses: Vec<(View, Pose)> = Vec::new();
        for v in [View::Front, View::Side, View::Back] {
            poses.push((v, Pose::Stand));
            for k in 0..WALK_FRAMES {
                poses.push((v, Pose::Walk(k)));
            }
        }
        for p in [Pose::Aim, Pose::Fire, Pose::Pain] {
            poses.push((View::Front, p));
        }
        for s in 0..DEATH_STAGES {
            poses.push((View::Front, Pose::Death(s)));
        }
        for (view, pose) in poses {
            let mut c = Canvas::new(px(fw), px(fh));
            if kind == ActorKind::Dog {
                draw_dog(&mut c, view, pose);
            } else {
                draw_man(&mut c, figure_of(kind), view, pose);
            }
            entries.push((SpriteKey::Enemy { kind, view, pose }, c, world_w, world_h));
        }
    }
    for k in [PickupKind::Medkit, PickupKind::Ration, PickupKind::Ammo, PickupKind::Lmg, PickupKind::Hmg, PickupKind::BrassKey, PickupKind::IronKey] {
        let (fw, fh) = item_frame_px(k);
        let mut c = Canvas::new(px(fw), px(fh));
        draw_pickup(&mut c, k);
        entries.push((SpriteKey::Pickup(k), c, fw * SPRITE_PIXEL, fh * SPRITE_PIXEL));
    }
    for k in [DecorSprite::Table, DecorSprite::Barrel, DecorSprite::Locker, DecorSprite::Bunk] {
        for v in [View::Front, View::Side, View::Back] {
            let (fw, fh) = decor_frame_px(k, v);
            let mut c = Canvas::new(px(fw), px(fh));
            draw_decor(&mut c, k, v);
            entries.push((SpriteKey::Decor(k, v), c, fw * SPRITE_PIXEL, fh * SPRITE_PIXEL));
        }
    }
    for (key, red) in [(SpriteKey::LampWarm, false), (SpriteKey::LampRed, true)] {
        let mut c = Canvas::new(48, 48);
        draw_lamp(&mut c, red);
        entries.push((key, c, 0.16, 0.16));
    }
    for id in [WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg, WeaponId::Hmg] {
        for f in [WeaponFrame::Idle, WeaponFrame::Fire, WeaponFrame::Recover] {
            let mut c = Canvas::new(px(WEAPON_PX.0), px(WEAPON_PX.1));
            draw_weapon(&mut c, id, f);
            entries.push((SpriteKey::Weapon(id, f), c, 0.0, 0.0));
        }
    }
    entries
        .into_iter()
        .map(|(key, c, world_w, world_h)| FrameArt {
            key,
            image: RgbaImage { width: c.w as u32, height: c.h as u32, data: c.to_rgba() },
            world_w,
            world_h,
        })
        .collect()
}

/// Packs frames into the atlas: billboards into one image, weapon frames into another, each 2048 texels wide with
/// 2 texel transparent gutters.
pub fn pack_frames(entries: Vec<FrameArt>) -> Atlas {
    let (weapons, billboards): (Vec<FrameArt>, Vec<FrameArt>) =
        entries.into_iter().partition(|f| matches!(f.key, SpriteKey::Weapon(..)));
    let mut frames = HashMap::new();
    let image = pack_image(billboards, &mut frames);
    let weapons = pack_image(weapons, &mut frames);
    Atlas { image, weapons, frames }
}

fn pack_image(entries: Vec<FrameArt>, frames: &mut HashMap<SpriteKey, AtlasFrame>) -> RgbaImage {
    const W: usize = 2048;
    let mut packer = Packer { w: W, x: 0, y: 0, row_h: 0, pad: 2 };
    let places: Vec<(usize, usize)> =
        entries.iter().map(|f| packer.place(f.image.width as usize, f.image.height as usize)).collect();
    let height = (packer.y + packer.row_h + 2).next_power_of_two();
    let mut image = RgbaImage::new(W as u32, height as u32);
    for (f, (x, y)) in entries.into_iter().zip(places) {
        let (w, h) = (f.image.width as usize, f.image.height as usize);
        for row in 0..h {
            let dst = ((y + row) * W + x) * 4;
            image.data[dst..dst + w * 4].copy_from_slice(&f.image.data[row * w * 4..(row + 1) * w * 4]);
        }
        let uv = [x as f32 / W as f32, y as f32 / height as f32, (x + w) as f32 / W as f32, (y + h) as f32 / height as f32];
        frames.insert(f.key, AtlasFrame { uv, world_w: f.world_w, world_h: f.world_h });
    }
    image
}

// ---- Frame choice -------------------------------------------------------------------------------------------------

/// Ticks the fire frame of an enemy stays up after its shot or bite.
pub const ENEMY_FIRE_FRAME_TICKS: i64 = 6;
/// Ticks per death stage.
pub const DEATH_FRAME_TICKS: i64 = 8;
/// Distance walked per walk frame.
pub const WALK_FRAME_DIST: f64 = 0.35;

/// Front, side or back view of something facing `angle`, seen from a camera at angle `to_camera` from it; side
/// views drawn mirrored on one side.
pub fn pick_view(angle: f64, to_camera: f64) -> (View, bool) {
    let d = norm_angle(to_camera - angle);
    let a = d.abs();
    if a <= std::f64::consts::FRAC_PI_4 {
        (View::Front, false)
    } else if a >= 3.0 * std::f64::consts::FRAC_PI_4 {
        (View::Back, false)
    } else {
        (View::Side, d < 0.0)
    }
}

/// One billboard to draw this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Billboard {
    pub x: f64,
    pub y: f64,
    /// Height of the frame's bottom edge (0 = on the floor).
    pub bottom: f64,
    pub key: SpriteKey,
    pub mirror: bool,
    /// Surface id for the outline pass: billboards that overlap get a line between them.
    pub sid: u32,
    /// For a lamp fixture: the lamp's index (its bulb glows with the lamp).
    pub lamp: Option<usize>,
}

/// The enemy frame, following the TypeScript priority: dead, fire, aim, pain, then stand/walk by view.
pub fn enemy_key(world: &World, i: usize, cam: Vec2) -> (SpriteKey, bool) {
    let e = &world.enemies[i];
    let hero_dead = world.status == Status::Dead;
    let since_shot = world.tick - e.last_shot_tick;
    let front = |pose| (SpriteKey::Enemy { kind: e.kind, view: View::Front, pose }, false);
    if e.state == AiState::Dead {
        let stage = ((world.tick - e.death_tick).max(0) / DEATH_FRAME_TICKS).min(i64::from(DEATH_STAGES) - 1);
        return front(Pose::Death(stage as u8));
    }
    if !hero_dead && (0..=ENEMY_FIRE_FRAME_TICKS).contains(&since_shot) {
        return front(Pose::Fire);
    }
    if !hero_dead && e.state == AiState::Attack {
        return front(Pose::Aim);
    }
    if e.state == AiState::Pain {
        return front(Pose::Pain);
    }
    let (view, mirror) = pick_view(e.angle, angle_to(e.pos, cam));
    let pose = if e.moved { Pose::Walk(((e.walk / WALK_FRAME_DIST).floor() as i64 % i64::from(WALK_FRAMES)) as u8) } else { Pose::Stand };
    (SpriteKey::Enemy { kind: e.kind, view, pose }, mirror)
}

/// Every world billboard of the frame: enemies, pickups not taken, decor, lamp fixtures.
pub fn billboards(world: &World, cam: Vec2) -> Vec<Billboard> {
    let mut out = Vec::new();
    let mut sid = 40u32;
    let mut next = || {
        sid = if sid >= 250 { 40 } else { sid + 1 };
        sid
    };
    for i in 0..world.enemies.len() {
        let (key, mirror) = enemy_key(world, i, cam);
        let e = &world.enemies[i];
        out.push(Billboard { x: e.pos.x, y: e.pos.y, bottom: 0.0, key, mirror, sid: next(), lamp: None });
    }
    for p in &world.pickups {
        if !p.taken {
            out.push(Billboard { x: p.pos.x, y: p.pos.y, bottom: 0.0, key: SpriteKey::Pickup(p.kind), mirror: false, sid: next(), lamp: None });
        }
    }
    let mut lamp = 0usize;
    for o in &world.level.source.objects {
        match o {
            LevelObject::Decor(d) => {
                let (view, mirror) = if d.sprite == DecorSprite::Barrel {
                    (View::Front, false)
                } else {
                    pick_view(d.facing().angle(), angle_to(Vec2::new(d.x, d.y), cam))
                };
                out.push(Billboard { x: d.x, y: d.y, bottom: 0.0, key: SpriteKey::Decor(d.sprite, view), mirror, sid: next(), lamp: None });
            }
            LevelObject::Light { x, y, color, .. } => {
                let red = *color == wolfs_sim::level::LightColor::Red;
                let z = if red { 0.6 } else { 0.9 };
                let key = if red { SpriteKey::LampRed } else { SpriteKey::LampWarm };
                // The fixture hangs with its bulb at the lamp's height.
                out.push(Billboard { x: *x, y: *y, bottom: z - 0.1, key, mirror: false, sid: next(), lamp: Some(lamp) });
                lamp += 1;
            }
            _ => {}
        }
    }
    out
}

/// The first-person weapon frame: the fire frame for the first half of the 4-tick fire window, then the recover
/// frame (the knife has none); the idle frame once the player is dead.
pub const FIRE_FRAME_TICKS: i64 = 4;

pub fn weapon_key(world: &World) -> SpriteKey {
    let p = &world.player;
    let since = world.tick - p.last_shot_tick;
    let fire = world.status != Status::Dead && (1..=FIRE_FRAME_TICKS).contains(&since);
    if !fire {
        return SpriteKey::Weapon(p.current, WeaponFrame::Idle);
    }
    let id = p.last_shot_weapon;
    let frame = if since > FIRE_FRAME_TICKS / 2 && id != WeaponId::Knife { WeaponFrame::Recover } else { WeaponFrame::Fire };
    SpriteKey::Weapon(id, frame)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atlas_has_every_key_the_frame_rules_can_ask_for() {
        let atlas = placeholder_atlas();
        for kind in [ActorKind::Guard, ActorKind::Soldier, ActorKind::Dog, ActorKind::Boss] {
            for v in [View::Front, View::Side, View::Back] {
                assert!(atlas.frames.contains_key(&SpriteKey::Enemy { kind, view: v, pose: Pose::Stand }));
                for k in 0..WALK_FRAMES {
                    assert!(atlas.frames.contains_key(&SpriteKey::Enemy { kind, view: v, pose: Pose::Walk(k) }));
                }
            }
            for p in [Pose::Aim, Pose::Fire, Pose::Pain, Pose::Death(0), Pose::Death(DEATH_STAGES - 1)] {
                assert!(atlas.frames.contains_key(&SpriteKey::Enemy { kind, view: View::Front, pose: p }));
            }
        }
        for id in [WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg, WeaponId::Hmg] {
            for f in [WeaponFrame::Idle, WeaponFrame::Fire, WeaponFrame::Recover] {
                assert!(atlas.frames.contains_key(&SpriteKey::Weapon(id, f)));
            }
        }
    }

    #[test]
    fn atlas_fits_the_webgl2_texture_limit() {
        let atlas = placeholder_atlas();
        assert!(atlas.image.width <= 2048 && atlas.image.height <= 2048, "{}x{}", atlas.image.width, atlas.image.height);
        assert!(atlas.weapons.width <= 2048 && atlas.weapons.height <= 2048);
    }

    #[test]
    fn the_crosshair_lies_inside_the_weapon_box() {
        assert!(WEAPON_AIM.0 > 0.0 && WEAPON_AIM.0 < WEAPON_PX.0);
        assert!(WEAPON_AIM.1 > 0.0 && WEAPON_AIM.1 < WEAPON_PX.1);
        // The box ends on the view's right and bottom edges (160x80 sprite pixels).
        assert_eq!(WEAPON_LEFT + WEAPON_PX.0, 160.0);
        assert!(WEAPON_PX.1 <= 80.0);
    }

    #[test]
    fn enemy_world_sizes_follow_the_original_scale() {
        let atlas = placeholder_atlas();
        let f = atlas.frames[&SpriteKey::Enemy { kind: ActorKind::Guard, view: View::Front, pose: Pose::Stand }];
        assert!((f.world_h - 0.9).abs() < 1e-6);
        assert!((f.world_w - 0.6).abs() < 1e-6);
        let d = atlas.frames[&SpriteKey::Enemy { kind: ActorKind::Dog, view: View::Side, pose: Pose::Stand }];
        assert!((d.world_h - 0.45).abs() < 1e-6);
    }

    #[test]
    fn pick_view_snaps_at_45_degrees() {
        assert_eq!(pick_view(0.0, 0.1).0, View::Front);
        assert_eq!(pick_view(0.0, 3.0).0, View::Back);
        assert_eq!(pick_view(0.0, 1.5), (View::Side, false));
        assert_eq!(pick_view(0.0, -1.5), (View::Side, true));
    }
}
