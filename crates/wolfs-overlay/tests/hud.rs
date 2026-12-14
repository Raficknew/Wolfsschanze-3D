//! Port of the drawing tests of tests/render/hud.test.ts, hudGaze.test.ts and the HUD half of tests/art/keyIcon.test.ts.

mod common;
use common::*;
use std::collections::HashSet;
use wolfs_game::image::RgbaImage;
use wolfs_overlay::hud::*;
use wolfs_overlay::icons::icons;
use wolfs_sim::sim::{Keys, Player, WeaponId};

const HUD_START: i32 = VIEW_H;
const ALL: [WeaponId; 4] = [WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg, WeaponId::Hmg];

/// An overlay with only the HUD drawn, over a transparent image.
fn frame_g(p: &Player, wince: bool, gaze: i8) -> RgbaImage {
    let mut img = RgbaImage::new(320, 184);
    draw_hud(&mut img, p, wince, gaze);
    img
}
fn frame(p: &Player, wince: bool) -> RgbaImage {
    frame_g(p, wince, 0)
}
fn hud(p: &Player) -> Vec<[u8; 4]> {
    region(&frame(p, false), 0, HUD_START, W, H - HUD_START)
}
fn slot(p: &Player, id: WeaponId) -> RgbaImage {
    let r = hud_weapon_slot(id);
    let img = frame(p, false);
    let mut out = RgbaImage::new(r.w as u32, r.h as u32);
    for y in 0..r.h {
        for x in 0..r.w {
            out.put(x, y, rgba(&img, r.x + x, r.y + y));
        }
    }
    out
}
fn cnt(img: &RgbaImage, c: [u8; 3]) -> usize {
    img.data.chunks(4).filter(|p| p[..3] == c && p[3] == 255).count()
}
fn changed(a: &RgbaImage, b: &RgbaImage) -> Vec<(i32, i32)> {
    let mut out = vec![];
    for y in 0..H {
        for x in 0..W {
            if rgba(a, x, y) != rgba(b, x, y) {
                out.push((x, y));
            }
        }
    }
    out
}

#[test]
fn writes_every_hud_row_opaque_and_nothing_above_it() {
    let img = frame(&player(|_| {}), false);
    for y in 0..HUD_START {
        for x in 0..W {
            assert_eq!(rgba(&img, x, y)[3], 0, "view pixel {x},{y} written");
        }
    }
    for y in HUD_START..H {
        for x in 0..W {
            assert_eq!(rgba(&img, x, y)[3], 255);
        }
    }
}

#[test]
fn changes_with_health_ammo_weapon_and_keys() {
    let base = hud(&player(|_| {}));
    type Edit = Box<dyn Fn(&mut Player)>;
    let variants: Vec<Edit> = vec![
        Box::new(|p| p.health = 99),
        Box::new(|p| p.ammo = 7),
        Box::new(|p| p.current = WeaponId::Knife),
        Box::new(|p| p.weapons = vec![WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg]),
        Box::new(|p| {
            p.weapons = vec![WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg];
            p.current = WeaponId::Lmg;
        }),
        Box::new(|p| {
            p.weapons = ALL.to_vec();
            p.current = WeaponId::Hmg;
        }),
        Box::new(|p| p.keys = Keys { brass: true, iron: false }),
        Box::new(|p| p.keys = Keys { brass: false, iron: true }),
    ];
    let mut seen = HashSet::new();
    seen.insert(base.clone());
    for v in &variants {
        let h = hud(&player(|p| v(p)));
        assert_ne!(h, base);
        seen.insert(h);
    }
    assert_eq!(seen.len(), variants.len() + 1);
}

#[test]
fn draws_health_in_the_warning_colour_only_below_health_warn() {
    assert_eq!(HEALTH_WARN, 25);
    let warn = |h: i32| cnt(&frame(&player(|p| p.health = h), false), HUD_WARN);
    assert_eq!(warn(100), 0);
    assert_eq!(warn(HEALTH_WARN), 0);
    assert!(warn(HEALTH_WARN - 1) > 20);
    assert!(warn(1) > 10);
}

fn portrait_px(health: i32, wince: bool) -> Vec<[u8; 4]> {
    let r = HUD_PORTRAIT;
    region(&frame(&player(|p| p.health = health), wince), r.x, r.y, r.w, r.h)
}

#[test]
fn portrait_fits_the_bar_with_one_frame_per_stage_and_a_dead_frame() {
    const { assert!(HUD_PORTRAIT.y > VIEW_H) };
    const { assert!(HUD_PORTRAIT.y + HUD_PORTRAIT.h <= H) };
    const { assert!(HUD_PORTRAIT.h >= 20) };
    let bands = [(100, 80), (79, 60), (59, 40), (39, 20), (19, 1)];
    let mut frames: Vec<_> = bands
        .iter()
        .map(|&(hi, lo)| {
            assert_eq!(portrait_px(lo, false), portrait_px(hi, false), "{hi}..{lo}");
            portrait_px(hi, false)
        })
        .collect();
    frames.push(portrait_px(0, false));
    assert_eq!(frames.iter().collect::<HashSet<_>>().len(), 6);
    assert_eq!(portrait_px(-5, false), portrait_px(0, false));
}

#[test]
fn portrait_winces_at_every_stage_while_alive_and_never_when_dead() {
    let winces: Vec<_> = [100, 70, 50, 30, 10]
        .iter()
        .map(|&h| {
            assert_ne!(portrait_px(h, true), portrait_px(h, false), "{h}");
            portrait_px(h, true)
        })
        .collect();
    assert_eq!(winces.iter().collect::<HashSet<_>>().len(), 5);
    assert_eq!(portrait_px(0, true), portrait_px(0, false));
}

#[test]
fn the_wince_touches_nothing_outside_the_portrait_slot() {
    let p = player(|_| {});
    let r = HUD_PORTRAIT;
    for (x, y) in changed(&frame(&p, false), &frame(&p, true)) {
        assert!(x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h, "pixel {x},{y} differs");
    }
}

#[test]
fn gaze_turns_the_head_inside_the_portrait_slot_at_stages_0_and_1_only() {
    let r = HUD_PORTRAIT;
    let fr = |h: i32, wince: bool, g: i8| frame_g(&player(|p| p.health = h), wince, g);
    for h in [100, 70] {
        for g in [-1, 1] {
            let d = changed(&fr(h, false, g), &fr(h, false, 0));
            assert!(d.len() > 30, "{h} gaze {g}");
            for (x, y) in d {
                assert!(x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h);
            }
        }
        assert!(changed(&fr(h, false, -1), &fr(h, false, 1)).len() > 60);
    }
    for g in [-1, 1] {
        for h in [59, 30, 10, 0] {
            assert!(changed(&fr(h, false, g), &fr(h, false, 0)).is_empty(), "{h}");
        }
        for h in [100, 70] {
            assert!(changed(&fr(h, true, g), &fr(h, true, 0)).is_empty(), "wince {h}");
        }
    }
}

#[test]
fn four_weapon_slots_in_slot_order_inside_the_bar_not_overlapping() {
    let mut right = HUD_PORTRAIT.x + HUD_PORTRAIT.w;
    for id in ALL {
        let r = hud_weapon_slot(id);
        assert!(r.x >= right && r.y > VIEW_H && r.y + r.h <= H, "{id:?}");
        right = r.x + r.w;
    }
    assert!(right <= W);
}

#[test]
fn selected_weapon_bright_owned_grey_missing_a_dark_silhouette() {
    let p = player(|p| {
        p.weapons = vec![WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg];
        p.current = WeaponId::Lmg;
        p.ammo = 30;
    });
    let states = [(WeaponId::Knife, ICON_OWNED), (WeaponId::Pistol, ICON_OWNED), (WeaponId::Lmg, ICON_SELECTED), (WeaponId::Hmg, ICON_MISSING)];
    for (id, colour) in states {
        let px = slot(&p, id);
        assert!(cnt(&px, colour) > 15, "{id:?}");
        for other in [ICON_SELECTED, ICON_OWNED, ICON_MISSING, ICON_EMPTY, ICON_SLASH] {
            if other != colour {
                assert_eq!(cnt(&px, other), 0, "{id:?} {other:?}");
            }
        }
    }
    let shape = |img: &RgbaImage| -> String {
        let w = hud_weapon_slot(WeaponId::Hmg).w as usize;
        img.data.chunks(4).take(9 * w).map(|c| if c[..3] == BAR { '.' } else { '#' }).collect()
    };
    let owned = shape(&slot(&player(|p| {
        p.weapons = ALL.to_vec();
        p.current = WeaponId::Knife;
    }), WeaponId::Hmg));
    assert!(owned.contains('#'));
    assert_eq!(shape(&slot(&p, WeaponId::Hmg)), owned);
    assert_eq!(shape(&slot(&player(|p| {
        p.weapons = ALL.to_vec();
        p.current = WeaponId::Hmg;
    }), WeaponId::Hmg)), owned);
}

#[test]
fn every_owned_firearm_gets_a_red_slash_when_the_ammo_is_out_never_the_knife() {
    let p = player(|p| {
        p.weapons = ALL.to_vec();
        p.current = WeaponId::Pistol;
        p.ammo = 0;
    });
    for id in [WeaponId::Pistol, WeaponId::Lmg, WeaponId::Hmg] {
        let px = slot(&p, id);
        assert!(cnt(&px, ICON_SLASH) >= 4, "{id:?}");
        assert!(cnt(&px, ICON_EMPTY) > 15);
        assert_eq!(cnt(&px, ICON_OWNED), 0);
    }
    let knife = slot(&p, WeaponId::Knife);
    assert_eq!(cnt(&knife, ICON_SLASH), 0);
    assert!(cnt(&knife, ICON_OWNED) > 15);
    let other = player(|p| {
        p.weapons = ALL.to_vec();
        p.current = WeaponId::Knife;
        p.ammo = 0;
    });
    assert_ne!(slot(&p, WeaponId::Pistol), slot(&other, WeaponId::Pistol));
    let few = player(|p| {
        p.current = WeaponId::Knife;
        p.ammo = 0;
    });
    assert_eq!(cnt(&slot(&few, WeaponId::Lmg), ICON_SLASH), 0);
    assert!(cnt(&slot(&few, WeaponId::Lmg), ICON_MISSING) > 15);
    let back = player(|p| {
        p.weapons = ALL.to_vec();
        p.ammo = 1;
    });
    assert_eq!(cnt(&slot(&back, WeaponId::Lmg), ICON_SLASH), 0);
}

#[test]
fn both_keys_lie_inside_the_bar_right_of_the_last_separator_6_px_apart() {
    let k = &icons().key;
    let (brass, iron) = hud_keys();
    for r in [brass, iron] {
        assert_eq!((r.w, r.h), (k.w as i32, k.h as i32));
        assert!(r.x > 266 && r.x + r.w <= W && r.y > VIEW_H && r.y + r.h < VIEW_H + 24);
    }
    assert_eq!(iron.x - (brass.x + brass.w), 6);
    assert_eq!(iron.y, brass.y);
}

#[test]
fn each_key_changes_exactly_its_icon_pixels_inside_its_own_slot() {
    let k = &icons().key;
    let fr = |brass: bool, iron: bool| frame(&player(|p| p.keys = Keys { brass, iron }), false);
    let none = fr(false, false);
    let (b, i) = hud_keys();
    for (r, owned) in [(b, fr(true, false)), (i, fr(false, true))] {
        let d = changed(&none, &owned);
        for &(x, y) in &d {
            assert!(x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h);
            assert_ne!(k.px[((y - r.y) as usize) * k.w + (x - r.x) as usize], 0);
        }
        assert_eq!(d.len(), k.px.iter().filter(|&&v| v != 0).count());
    }
}
