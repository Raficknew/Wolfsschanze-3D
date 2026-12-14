//! The status bar in rows VIEW_H..SCREEN_H, in ink on a charcoal strip under a paper rule: Dąb's portrait in a
//! photo card, health beside a drop, ammo beside a cartridge, the four weapon icons in slot order with their key
//! digits, the two keys. Same elements and places as the original bar; never lit, never dimmed.

use wolfs_game::feedback::Gaze;
use wolfs_game::ui::font::{GLYPH_H, HUD_H, SCREEN_H, SCREEN_W, VIEW_H};
use wolfs_sim::sim::{Player, WeaponId};

use crate::icons::{CARTRIDGE_SIZE, DROP_SIZE, KEY_SIZE, Look, draw_cartridge, draw_drop, draw_key, draw_weapon, weapon_size};
use crate::lettering::{self, Style};
use crate::pen::{Ink, Pen, polygon, rrect};
use crate::portrait::{PORTRAIT_H, PORTRAIT_W, draw_portrait, portrait_pose};
use crate::style::{BAR, GHOST, GREY, GREY_DARK, GREY_LIGHT, INK, PAPER, PAPER_DIM};

/// Health below this shows the warning badge.
pub const HEALTH_WARN: i32 = 25;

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
pub const NUMBER_Y: i32 = VIEW_H + 6;
const NUMBER_SCALE: i32 = 2;
pub const HEALTH_X: i32 = 34;
pub const AMMO_X: i32 = 94;
const WEAPONS_X: i32 = 140;
const WEAPON_GAP: i32 = 9;
const KEYS_X: i32 = 274;
const SEPARATORS: [i32; 4] = [28, 88, 132, 266];
const SLOT_ORDER: [WeaponId; 4] = [WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg, WeaponId::Hmg];

/// Where the portrait is drawn: its bottom on the bar's bottom edge.
pub const HUD_PORTRAIT: HudRect =
    HudRect { x: 4, y: SCREEN_H - PORTRAIT_H as i32, w: PORTRAIT_W as i32, h: PORTRAIT_H as i32 };

/// The slot of each weapon icon in slot order: the icon, its key digit and the selection line.
pub fn hud_weapon_slot(id: WeaponId) -> HudRect {
    let mut x = WEAPONS_X;
    for w in SLOT_ORDER {
        let iw = weapon_size(w).0 as i32;
        if w == id {
            return HudRect { x, y: ICON_Y, w: iw, h: UNDERLINE_Y + 1 - ICON_Y };
        }
        x += iw + WEAPON_GAP;
    }
    unreachable!()
}

/// The two key icons: centred vertically on the bar, the iron key 6 units right of the brass one.
pub fn hud_keys() -> (HudRect, HudRect) {
    let (w, h) = (KEY_SIZE.0 as i32, KEY_SIZE.1 as i32);
    let y = VIEW_H + ((HUD_H - h) >> 1) + 1;
    (HudRect { x: KEYS_X, y, w, h }, HudRect { x: KEYS_X + w + 6, y, w, h })
}

/// Where the health number is drawn (its digits' cell box), for the warning badge.
pub fn health_number_at() -> (i32, i32) {
    (HEALTH_X + DROP_SIZE.0 as i32 + 4, NUMBER_Y)
}

/// Where the ammo number is drawn.
pub fn ammo_number_at() -> (i32, i32) {
    (AMMO_X + CARTRIDGE_SIZE.0 as i32 + 4, NUMBER_Y)
}

fn number_style(fill: Ink) -> Style {
    Style { fill, weight: 0.86, rim: 0.0, rim_ink: INK, shadow: (0.0, 0.0), bounce: 0.0, inline: None }
}

fn draw_number(pen: &mut Pen, at: (i32, i32), value: i32, st: &Style) {
    lettering::draw(pen, at.0 as f32, at.1 as f32, &value.max(0).to_string(), NUMBER_SCALE as f32, st);
}

fn bar(pen: &mut Pen) {
    let (w, top) = (SCREEN_W as f32, VIEW_H as f32);
    pen.rect(0.0, top, w, HUD_H as f32, BAR);
    // A paper rule along the top edge, a fine grey one under it, and a row of tiny studs between them.
    pen.rect(0.0, top, w, 0.9, PAPER_DIM);
    pen.rect(0.0, top + 1.6, w, 0.3, GREY_DARK);
    for x in SEPARATORS {
        let x = x as f32 + 0.5;
        pen.line(&[(x, top + 5.5), (x, top + 9.4)], 0.35, GREY);
        pen.line(&[(x, top + 14.6), (x, top + 19.0)], 0.35, GREY);
        if let Some(p) = polygon(&[(x, top + 10.4), (x + 1.3, top + 12.0), (x, top + 13.6), (x - 1.3, top + 12.0)]) {
            pen.shape(&p, GREY_LIGHT, 0.0, INK);
        }
    }
}

fn portrait_card(pen: &mut Pen, health: i32, wince: bool, gaze: Gaze) {
    let r = HUD_PORTRAIT;
    let card = rrect(r.x as f32 - 0.6, r.y as f32 + 0.6, r.w as f32 + 1.2, r.h as f32 + 2.0, 1.4).unwrap();
    pen.shape(&card, PAPER_DIM, 0.45, PAPER);
    let clip = pen.mask(&card);
    pen.clip = Some(clip);
    // A soft grey ground behind the head, like an old photograph.
    pen.rect(r.x as f32 - 1.0, r.y as f32, r.w as f32 + 2.0, r.h as f32 + 2.0, GREY_LIGHT);
    draw_portrait(pen, r.x as f32, r.y as f32, portrait_pose(health, wince, gaze));
    pen.clip = None;
    pen.stroke(&card, 0.5, INK);
}

fn weapons(pen: &mut Pen, p: &Player) {
    for (n, &id) in SLOT_ORDER.iter().enumerate() {
        let HudRect { x, w, .. } = hud_weapon_slot(id);
        let owned = p.weapons.contains(&id);
        let selected = owned && p.current == id;
        let empty = owned && id != WeaponId::Knife && p.ammo <= 0;
        let look = if !owned {
            Look::flat(GHOST)
        } else if empty {
            Look { body: GREY_DARK, dark: GREY_DARK, line: INK, rim: 0.3 }
        } else if selected {
            Look { body: PAPER, dark: GREY_LIGHT, line: INK, rim: 0.32 }
        } else {
            Look { body: GREY, dark: GREY_DARK, line: INK, rim: 0.3 }
        };
        draw_weapon(pen, id, x as f32, ICON_Y as f32, &look);
        if empty {
            // A slash across the icon: ink on a paper edge.
            let cx = x as f32 + w as f32 / 2.0;
            let s = [(cx - 3.2, ICON_Y as f32 + 7.8), (cx + 3.2, ICON_Y as f32 + 1.2)];
            pen.line(&s, 2.2, PAPER_DIM);
            pen.line(&s, 1.2, INK);
        }
        let digit = (n + 1).to_string();
        let dc = if selected {
            PAPER
        } else if owned {
            GREY
        } else {
            GHOST
        };
        let ds = 0.62;
        lettering::centred(pen, x as f32 + w as f32 / 2.0, DIGIT_Y as f32, &digit, ds, &Style::body(dc));
        if selected {
            pen.line(&[(x as f32 + 0.5, UNDERLINE_Y as f32 + 0.5), ((x + w) as f32 - 0.5, UNDERLINE_Y as f32 + 0.5)], 0.7, PAPER);
        }
    }
}

fn keys(pen: &mut Pen, p: &Player) {
    let (brass, iron) = hud_keys();
    let brass_look =
        if p.keys.brass { Look { body: Ink::rgb(226, 214, 178), dark: Ink::rgb(170, 158, 124), line: INK, rim: 0.3 } } else { Look::flat(GHOST) };
    draw_key(pen, brass.x as f32, brass.y as f32, false, &brass_look);
    let iron_look = if p.keys.iron { Look { body: Ink::rgb(132, 132, 136), dark: Ink::rgb(84, 84, 90), line: INK, rim: 0.3 } } else { Look::flat(GHOST) };
    draw_key(pen, iron.x as f32, iron.y as f32, true, &iron_look);
}

/// The status bar in rows VIEW_H..SCREEN_H (24 rows), opaque across the whole width. `wince` shows the wince frame,
/// no health the dead one, `gaze` turns his head while he is unhurt or nearly so.
pub fn draw_hud(pen: &mut Pen, p: &Player, wince: bool, gaze: Gaze) {
    bar(pen);
    portrait_card(pen, p.health, wince, gaze);

    let icon_y = (NUMBER_Y + ((GLYPH_H * NUMBER_SCALE - DROP_SIZE.1 as i32) >> 1)) as f32;
    let warn = p.health < HEALTH_WARN;
    let hat = health_number_at();
    if warn {
        // Low health: the number in ink on a paper badge, the drop cracked.
        let digits = p.health.max(0).to_string();
        let w = lettering::text_w(&digits, NUMBER_SCALE as f32);
        if let Some(b) = rrect(hat.0 as f32 - 2.2, hat.1 as f32 - 2.0, w + 4.4, (GLYPH_H * NUMBER_SCALE) as f32 + 4.0, 2.0) {
            pen.shape(&b, PAPER, 0.5, INK);
        }
        draw_drop(pen, HEALTH_X as f32, icon_y, GREY_DARK, PAPER_DIM, true);
        draw_number(pen, hat, p.health, &number_style(INK));
    } else {
        draw_drop(pen, HEALTH_X as f32, icon_y, PAPER, INK, false);
        draw_number(pen, hat, p.health, &number_style(PAPER));
    }
    draw_cartridge(pen, AMMO_X as f32, icon_y - 0.5, PAPER_DIM, GREY_LIGHT, INK);
    let ammo_ink = if p.current == WeaponId::Knife { GREY } else { PAPER };
    draw_number(pen, ammo_number_at(), p.ammo, &number_style(ammo_ink));

    weapons(pen, p);
    keys(pen, p);
}
