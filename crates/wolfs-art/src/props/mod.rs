//! First-person weapons, pickups, decor and lamp fixtures, drawn in code in the rubber-hose ink style.

mod decor;
mod ink;
mod items;
mod lamps;
mod guns_side;
mod hands;
mod view3d;
mod weapons;

use wolfs_render::sprites::{FrameArt, SpriteKey, View, WeaponFrame, decor_frame_px, item_frame_px};
use wolfs_sim::level::{DecorSprite, PickupKind};
use wolfs_sim::sim::WeaponId;

/// World height of one sprite pixel: a 48 px guard is 0.9 wall heights (as the placeholders and the TS art).
const SPRITE_PIXEL: f32 = 0.9 / 48.0;
/// World size of a lamp fixture billboard (as the placeholder).
const LAMP_WORLD: f32 = 0.16;

pub fn frames() -> Vec<FrameArt> {
    let mut out = Vec::new();
    for k in [PickupKind::Medkit, PickupKind::Ration, PickupKind::Ammo, PickupKind::Lmg, PickupKind::Hmg, PickupKind::BrassKey, PickupKind::IronKey] {
        let (w, h) = item_frame_px(k);
        out.push(FrameArt { key: SpriteKey::Pickup(k), image: items::draw(k), world_w: w * SPRITE_PIXEL, world_h: h * SPRITE_PIXEL });
    }
    for k in [DecorSprite::Table, DecorSprite::Barrel, DecorSprite::Locker, DecorSprite::Bunk] {
        for v in [View::Front, View::Side, View::Back] {
            let (w, h) = decor_frame_px(k, v);
            out.push(FrameArt { key: SpriteKey::Decor(k, v), image: decor::draw(k, v), world_w: w * SPRITE_PIXEL, world_h: h * SPRITE_PIXEL });
        }
    }
    out.push(FrameArt { key: SpriteKey::LampWarm, image: lamps::draw(false), world_w: LAMP_WORLD, world_h: LAMP_WORLD });
    out.push(FrameArt { key: SpriteKey::LampRed, image: lamps::draw(true), world_w: LAMP_WORLD, world_h: LAMP_WORLD });
    for id in [WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg, WeaponId::Hmg] {
        for f in [WeaponFrame::Idle, WeaponFrame::Fire, WeaponFrame::Recover] {
            out.push(FrameArt { key: SpriteKey::Weapon(id, f), image: weapons::draw(id, f), world_w: 0.0, world_h: 0.0 });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use wolfs_render::sprites::placeholder_frames;

    #[test]
    fn world_sizes_match_the_placeholders() {
        let want: std::collections::HashMap<_, _> =
            placeholder_frames().into_iter().map(|f| (f.key, (f.world_w, f.world_h))).collect();
        for f in frames() {
            let (w, h) = want[&f.key];
            assert!((f.world_w - w).abs() < 1e-5 && (f.world_h - h).abs() < 1e-5, "{:?}", f.key);
        }
    }

    #[test]
    fn frames_keep_the_aspect_of_their_sprite_box() {
        for f in frames() {
            let (w, h) = match f.key {
                SpriteKey::Pickup(k) => item_frame_px(k),
                SpriteKey::Decor(k, v) => decor_frame_px(k, v),
                SpriteKey::Weapon(..) => wolfs_render::sprites::WEAPON_PX,
                _ => (1.0, 1.0),
            };
            let a = f.image.width as f32 / f.image.height as f32;
            assert!((a - w / h).abs() < 0.03 * (w / h), "{:?}: {}x{} vs {}x{}", f.key, f.image.width, f.image.height, w, h);
        }
    }

    #[test]
    fn every_frame_stands_on_its_bottom_row_and_is_not_empty() {
        for f in frames() {
            if matches!(f.key, SpriteKey::Weapon(..) | SpriteKey::LampWarm | SpriteKey::LampRed) {
                continue;
            }
            let (w, h) = (f.image.width, f.image.height);
            let opaque = |y: u32| (0..w).any(|x| f.image.get(x, y)[3] >= 128);
            assert!(opaque(h - 1) || opaque(h - 2), "{:?} floats above its base", f.key);
        }
    }

    #[test]
    fn lamp_glass_glows_and_lamp_metal_does_not() {
        // The renderer turns fixture texels above 0.85 into the lamp's own light: the glass must be there, and most of
        // the fixture (shade, cage, collar) must stay below it.
        for key in [SpriteKey::LampWarm, SpriteKey::LampRed] {
            let f = frames().into_iter().find(|f| f.key == key).unwrap();
            let opaque: Vec<u8> = f.image.data.chunks(4).filter(|p| p[3] >= 128).map(|p| p[0]).collect();
            let glow = opaque.iter().filter(|&&v| v > 217).count();
            assert!(glow > opaque.len() / 8, "{key:?}: too little glass");
            assert!(glow < opaque.len() * 3 / 4, "{key:?}: too much glass");
        }
    }

    #[test]
    fn firearms_keep_the_crosshair_clear_and_point_at_it() {
        // The crosshair and its widest gap (hmg: 10 view px plus the 3 px arm) stay free of the gun when idle, and
        // the barrel starts just down-right of it.
        for id in [WeaponId::Pistol, WeaponId::Lmg, WeaponId::Hmg] {
            let img = weapons::draw(id, WeaponFrame::Idle);
            let s = img.width as f32 / wolfs_render::sprites::WEAPON_PX.0;
            let (cx, cy) = (weapons::AIM.0 * s, weapons::AIM.1 * s);
            let r = 6.0 * s;
            for y in 0..img.height {
                for x in 0..img.width {
                    let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                    if dx * dx + dy * dy < r * r {
                        assert!(img.get(x, y)[3] < 128, "{id:?} covers the crosshair at {x},{y}");
                    }
                }
            }
            // Something opaque lies along the aim line a little further down-right (the barrel).
            let found = (0..img.height).any(|y| {
                (0..img.width).any(|x| {
                    let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                    let d = (dx * dx + dy * dy).sqrt();
                    d > r && d < r * 2.2 && dx > 0.0 && dy > 0.0 && img.get(x, y)[3] >= 128
                })
            });
            assert!(found, "{id:?} has no barrel next to the crosshair");
        }
    }

    #[test]
    fn the_crosshair_stays_clear_outside_the_attack() {
        // Seen from behind, the guns run into the screen towards the crosshair; at rest and while recovering from a
        // shot (and the knife at rest) nothing comes within 6 sprite pixels of it (the widest crosshair, the hmg's,
        // reaches 6.5 view pixels / 2 = 3.25 px plus its arms). Only the shot's own burst and the knife's slash may
        // cross it.
        let frames = [
            (WeaponId::Knife, WeaponFrame::Idle),
            (WeaponId::Pistol, WeaponFrame::Idle),
            (WeaponId::Pistol, WeaponFrame::Recover),
            (WeaponId::Lmg, WeaponFrame::Idle),
            (WeaponId::Lmg, WeaponFrame::Recover),
            (WeaponId::Hmg, WeaponFrame::Idle),
            (WeaponId::Hmg, WeaponFrame::Recover),
        ];
        for (id, f) in frames {
            let img = weapons::draw(id, f);
            let s = img.width as f32 / wolfs_render::sprites::WEAPON_PX.0;
            let (cx, cy) = (weapons::AIM.0 * s, weapons::AIM.1 * s);
            let r = 6.0 * s;
            for y in 0..img.height {
                for x in 0..img.width {
                    let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                    if dx * dx + dy * dy < r * r {
                        assert!(img.get(x, y)[3] < 128, "{id:?} {f:?} covers the crosshair at {x},{y}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_muzzle_burst_sits_at_the_muzzle_near_the_crosshair() {
        // The fire frame's burst (paper-white texels) lies right of the crosshair, where the climbing muzzle is, within
        // 18 sprite pixels.
        for id in [WeaponId::Pistol, WeaponId::Lmg, WeaponId::Hmg] {
            let img = weapons::draw(id, WeaponFrame::Fire);
            let s = img.width as f32 / wolfs_render::sprites::WEAPON_PX.0;
            let (cx, cy) = (weapons::AIM.0 * s, weapons::AIM.1 * s);
            let (mut n, mut sx, mut sy) = (0.0f32, 0.0f32, 0.0f32);
            for y in 0..img.height {
                for x in 0..img.width {
                    let p = img.get(x, y);
                    if p[3] >= 200 && p[0] >= 250 {
                        n += 1.0;
                        sx += x as f32;
                        sy += y as f32;
                    }
                }
            }
            assert!(n > 0.0, "{id:?} has no burst");
            let (bx, by) = ((sx / n - cx) / s, (sy / n - cy) / s);
            assert!(bx > -2.0 && (bx * bx + by * by).sqrt() < 18.0, "{id:?} burst at {bx:.1},{by:.1}");
        }
    }
}
