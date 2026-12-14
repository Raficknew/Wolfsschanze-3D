//! The status bar in rows VIEW_H..SCREEN_H (port of the drawing in `src/render/hud.ts`): portrait, health beside a
//! drop, ammo beside a cartridge, the four weapon icons in slot order, the two keys. Fixed colours, never lit.

use wolfs_game::feedback::Gaze;
use wolfs_game::image::RgbaImage;
use wolfs_game::ui::font::{GLYPH_H, HUD_H, SCREEN_H, SCREEN_W, VIEW_H};
use wolfs_sim::sim::{Player, WeaponId};

use crate::canvas::{Rgb, fill_rect, set, shade};
use crate::font::draw_text;
use crate::icons::{Icon, icons};
use crate::palette::{PALETTE, c};
use crate::portrait::{PORTRAIT_H, PORTRAIT_W, portrait, portrait_frame};

/// Health below this is drawn in HUD_WARN.
pub const HEALTH_WARN: i32 = 25;

/// Fixed colours: a dark warm-steel bar under a thin line, pale numbers, grey icons; red only for low health and no
/// ammo.
pub const BAR: Rgb = [33, 30, 26];
const TOP_LINE: Rgb = [74, 67, 56];
const SEPARATOR: Rgb = [52, 48, 42];
pub const VALUE: Rgb = [214, 206, 188];
/// Ammo while the knife is out.
pub const VALUE_IDLE: Rgb = [104, 100, 92];
pub const HUD_WARN: Rgb = [206, 56, 44];
const SLOT_EMPTY: Rgb = [58, 54, 47];
pub const ICON_SELECTED: Rgb = [228, 220, 200];
pub const ICON_OWNED: Rgb = [118, 114, 106];
pub const ICON_EMPTY: Rgb = [84, 80, 72];
pub const ICON_MISSING: Rgb = [56, 52, 45];
/// The slash over an owned firearm when the ammo is out.
pub const ICON_SLASH: Rgb = [184, 44, 36];
/// Grips and stocks are this much darker than the rest of an icon.
const ICON_SHADE: f64 = 0.68;
const IRON_DARK: Rgb = [52, 58, 72];

fn pal(i: u8) -> Rgb {
    PALETTE[i as usize]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HudRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

const ICON_Y: i32 = VIEW_H + 5;
const DIGIT_Y: i32 = VIEW_H + 16;
const UNDERLINE_Y: i32 = SCREEN_H - 2;
const NUMBER_Y: i32 = VIEW_H + 6;
const NUMBER_SCALE: i32 = 2;
const HEALTH_X: i32 = 34;
const AMMO_X: i32 = 94;
const WEAPONS_X: i32 = 140;
const WEAPON_GAP: i32 = 9;
const KEYS_X: i32 = 274;
const SEPARATORS: [i32; 4] = [28, 88, 132, 266];
const SLOT_ORDER: [WeaponId; 4] = [WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg, WeaponId::Hmg];

/// Where the portrait is drawn: its feet on the bar's bottom edge.
pub const HUD_PORTRAIT: HudRect = HudRect { x: 4, y: SCREEN_H - PORTRAIT_H as i32, w: PORTRAIT_W as i32, h: PORTRAIT_H as i32 };

/// The slot of each weapon icon in slot order: the icon, its key digit and the selection line.
pub fn hud_weapon_slot(id: WeaponId) -> HudRect {
    let mut x = WEAPONS_X;
    for w in SLOT_ORDER {
        let iw = icons().weapon(w).w as i32;
        if w == id {
            return HudRect { x, y: ICON_Y, w: iw, h: UNDERLINE_Y + 1 - ICON_Y };
        }
        x += iw + WEAPON_GAP;
    }
    unreachable!()
}

/// The two key icons: centred vertically on the bar, the iron key 6 px right of the brass one.
pub fn hud_keys() -> (HudRect, HudRect) {
    let k = &icons().key;
    let (w, h) = (k.w as i32, k.h as i32);
    let y = VIEW_H + ((HUD_H - h) >> 1) + 1;
    (HudRect { x: KEYS_X, y, w, h }, HudRect { x: KEYS_X + w + 6, y, w, h })
}

fn draw_icon(img: &mut RgbaImage, icon: &Icon, x: i32, y: i32, col: Rgb, dark: Rgb) {
    for j in 0..icon.h {
        for i in 0..icon.w {
            match icon.px[j * icon.w + i] {
                0 => {}
                1 => set(img, x + i as i32, y + j as i32, col),
                _ => set(img, x + i as i32, y + j as i32, dark),
            }
        }
    }
}

fn draw_number(img: &mut RgbaImage, x: i32, value: i32, col: Rgb) {
    draw_text(img, x, NUMBER_Y, &value.max(0).to_string(), col, NUMBER_SCALE, 1.0);
}

fn draw_weapons(img: &mut RgbaImage, p: &Player) {
    for (n, &id) in SLOT_ORDER.iter().enumerate() {
        let HudRect { x, w, .. } = hud_weapon_slot(id);
        let icon = icons().weapon(id);
        let owned = p.weapons.contains(&id);
        let selected = owned && p.current == id;
        let empty = owned && id != WeaponId::Knife && p.ammo <= 0;
        // One flat colour for a weapon he does not have: a silhouette, no shading.
        if !owned {
            draw_icon(img, icon, x, ICON_Y, ICON_MISSING, ICON_MISSING);
        } else if empty {
            draw_icon(img, icon, x, ICON_Y, ICON_EMPTY, ICON_EMPTY);
        } else {
            let col = if selected { ICON_SELECTED } else { ICON_OWNED };
            draw_icon(img, icon, x, ICON_Y, col, shade(col, ICON_SHADE));
        }
        if empty {
            // A short slash from lower left to upper right over the middle of the icon.
            let cx = x + (w >> 1);
            for k in -3..=3 {
                set(img, cx + k, ICON_Y + 4 - k, ICON_SLASH);
            }
        }
        let digit = &icons().digits[n];
        let dc = if selected {
            VALUE
        } else if owned {
            VALUE_IDLE
        } else {
            SLOT_EMPTY
        };
        draw_icon(img, digit, x + ((w - digit.w as i32) >> 1), DIGIT_Y, dc, dc);
        if selected {
            fill_rect(img, x, UNDERLINE_Y, w, 1, VALUE);
        }
    }
}

/// The status bar in rows VIEW_H..SCREEN_H (24 rows), opaque. `wince` shows the wince frame, no health the dead one,
/// `gaze` turns his head while he is unhurt or nearly so.
pub fn draw_hud(img: &mut RgbaImage, p: &Player, wince: bool, gaze: Gaze) {
    fill_rect(img, 0, VIEW_H, SCREEN_W, HUD_H, BAR);
    fill_rect(img, 0, VIEW_H, SCREEN_W, 1, TOP_LINE);
    for x in SEPARATORS {
        fill_rect(img, x, VIEW_H + 6, 1, HUD_H - 11, SEPARATOR);
    }

    let face = portrait_frame(portrait(), p.health, wince, gaze);
    for j in 0..face.h {
        for i in 0..face.w {
            let v = face.px[j * face.w + i];
            if v != 0 {
                set(img, HUD_PORTRAIT.x + i as i32, HUD_PORTRAIT.y + j as i32, pal(v));
            }
        }
    }

    let ic = icons();
    let icon_y = NUMBER_Y + ((GLYPH_H * NUMBER_SCALE - ic.drop.h as i32) >> 1);
    let drop = pal(c::CRIMSON);
    draw_icon(img, &ic.drop, HEALTH_X, icon_y, drop, shade(drop, ICON_SHADE));
    let health_col = if p.health < HEALTH_WARN { HUD_WARN } else { VALUE };
    draw_number(img, HEALTH_X + ic.drop.w as i32 + 4, p.health, health_col);
    draw_icon(img, &ic.cartridge, AMMO_X, icon_y, pal(c::BRASS_DARK), pal(c::BRASS));
    let ammo_col = if p.current == WeaponId::Knife { VALUE_IDLE } else { VALUE };
    draw_number(img, AMMO_X + ic.cartridge.w as i32 + 4, p.ammo, ammo_col);

    draw_weapons(img, p);

    let (brass, iron) = hud_keys();
    let (b1, b2) = if p.keys.brass { (pal(c::BRASS), pal(c::BRASS_DARK)) } else { (SLOT_EMPTY, SLOT_EMPTY) };
    draw_icon(img, &ic.key, brass.x, brass.y, b1, b2);
    let (i1, i2) = if p.keys.iron { (pal(c::IRON), IRON_DARK) } else { (SLOT_EMPTY, SLOT_EMPTY) };
    draw_icon(img, &ic.key, iron.x, iron.y, i1, i2);
}
