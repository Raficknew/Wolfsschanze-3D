//! The HUD bar: where it draws, and that each state of the player shows. (Replaces the pixel-colour tests of the TS
//! port with the same behaviours checked on the vector bar.)

mod common;
use common::*;
use wolfs_game::ui::font::{GLYPH_H, HUD_H, SCREEN_H, SCREEN_W, VIEW_H as VIEW_ROWS};
use wolfs_game::ui::menu::{UiState, enter_screen, initial_ui};
use wolfs_game::ui::screens::Screen;
use wolfs_overlay::hud::*;
use wolfs_overlay::{OverlayInput, ScreenInfo};
use wolfs_sim::sim::WeaponId;

fn slot_r(id: WeaponId) -> R {
    let s = hud_weapon_slot(id);
    R(s.x as f32, s.y as f32, (s.x + s.w) as f32, (s.y + s.h) as f32)
}

fn number_r(at: (i32, i32), digits: usize) -> R {
    R(at.0 as f32 - 2.0, at.1 as f32 - 2.0, at.0 as f32 + (digits * 12) as f32 + 2.0, (at.1 + 2 * GLYPH_H) as f32 + 2.0)
}

#[test]
fn draws_every_bar_row_opaque_across_the_width_and_nothing_above_it() {
    let w = world();
    let img = draw(&hud_of(&w));
    assert_eq!(drawn(&img, VIEW), 0);
    assert_eq!(count(&img, BAR, |p| p[3] == 255), BAR.texels().count());
    assert_eq!((VIEW_ROWS + HUD_H, SCREEN_W), (SCREEN_H, 320));
}

#[test]
fn changes_with_health_ammo_weapon_and_keys_each_in_its_own_place() {
    let base = world();
    let img = draw(&hud_of(&base));
    let health = draw(&hud_of(&world_with(|p| p.health = 83)));
    let b = diff_box(&img, &health).unwrap();
    assert!(inside(b, number_r(health_number_at(), 3)), "health: {b:?}");
    let ammo = draw(&hud_of(&world_with(|p| p.ammo = 7)));
    let b = diff_box(&img, &ammo).unwrap();
    assert!(inside(b, number_r(ammo_number_at(), 2)), "ammo: {b:?}");
    let knife = draw(&hud_of(&world_with(|p| p.current = WeaponId::Knife)));
    let b = diff_box(&img, &knife).unwrap();
    assert!(b.0 >= ammo_number_at().0 as f32 - 2.0, "only the ammo number and the slots change: {b:?}");
    let (brass, iron) = hud_keys();
    for (f, k) in [(true, brass), (false, iron)] {
        let keyed = draw(&hud_of(&world_with(|p| if f { p.keys.brass = true } else { p.keys.iron = true })));
        let b = diff_box(&img, &keyed).unwrap();
        assert!(inside(b, R(k.x as f32, k.y as f32, (k.x + k.w) as f32, (k.y + k.h) as f32).grow(0.8)), "key: {b:?}");
    }
}

#[test]
fn health_shows_the_warning_badge_only_below_health_warn() {
    let at = |h: i32| draw(&hud_of(&world_with(|p| p.health = h)));
    let bright = |img| count(img, number_r(health_number_at(), 2), |p| lum(p) > 200.0);
    let (ok, low) = (at(HEALTH_WARN), at(HEALTH_WARN - 1));
    assert!(bright(&low) > bright(&ok) * 2, "a paper badge behind the low number");
    // The number itself is ink on the badge (darker than the charcoal bar, which has none of it).
    let ink = |img| count(img, number_r(health_number_at(), 2), |p| lum(p) < 20.0);
    assert!(ink(&low) > 100 && ink(&ok) == 0);
    assert!(bright(&at(HEALTH_WARN + 30)) > 0);
}

#[test]
fn ammo_is_dimmed_while_the_knife_is_out() {
    let r = number_r(ammo_number_at(), 2);
    let bright = |img| count(img, r, |p| lum(p) > 200.0);
    let pistol = draw(&hud_of(&world()));
    let knife = draw(&hud_of(&world_with(|p| p.current = WeaponId::Knife)));
    assert!(bright(&pistol) > 50 && bright(&knife) == 0);
}

#[test]
fn four_weapon_slots_in_slot_order_inside_the_bar_not_overlapping() {
    let order = [WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg, WeaponId::Hmg];
    let rects: Vec<_> = order.iter().map(|&id| hud_weapon_slot(id)).collect();
    for pair in rects.windows(2) {
        assert!(pair[0].x + pair[0].w < pair[1].x);
    }
    for r in &rects {
        assert!(r.y >= VIEW_ROWS && r.y + r.h <= SCREEN_H && r.x > 132 && r.x + r.w < 266);
    }
}

#[test]
fn selected_weapon_brightest_owned_grey_missing_a_dim_silhouette() {
    let w = world_with(|p| {
        p.weapons = vec![WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg];
        p.current = WeaponId::Lmg;
    });
    let img = draw(&hud_of(&w));
    let icon = |id| {
        let r = slot_r(id);
        R(r.0, r.1, r.2, r.1 + 9.0)
    };
    let (sel, owned, missing) = (mean_lum(&img, icon(WeaponId::Lmg)), mean_lum(&img, icon(WeaponId::Pistol)), mean_lum(&img, icon(WeaponId::Hmg)));
    assert!(sel > owned + 15.0 && owned > missing + 10.0, "{sel} {owned} {missing}");
    // The underline marks only the weapon in hand.
    let line = |id| {
        let r = slot_r(id);
        count(&img, R(r.0, r.3 - 1.0, r.2, r.3 + 0.5), |p| lum(p) > 200.0)
    };
    assert!(line(WeaponId::Lmg) > 20 && line(WeaponId::Pistol) == 0);
}

#[test]
fn every_owned_firearm_gets_a_slash_when_the_ammo_is_out_never_the_knife() {
    let all = vec![WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg, WeaponId::Hmg];
    let full = draw(&hud_of(&world_with(|p| {
        p.weapons = all.clone();
        p.current = WeaponId::Knife;
        p.ammo = 5;
    })));
    let empty = draw(&hud_of(&world_with(|p| {
        p.weapons = all.clone();
        p.current = WeaponId::Knife;
        p.ammo = 0;
    })));
    assert_eq!(changed(&full, &empty, slot_r(WeaponId::Knife)), 0);
    for id in [WeaponId::Pistol, WeaponId::Lmg, WeaponId::Hmg] {
        // A paper-edged ink slash: bright texels appear across the dimmed icon.
        let r = slot_r(id);
        let icon = R(r.0, r.1, r.2, r.1 + 9.0);
        assert!(count(&empty, icon, |p| lum(p) > 180.0) > count(&full, icon, |p| lum(p) > 180.0) / 4 + 20, "{id:?}");
        assert!(changed(&full, &empty, icon) > 100);
    }
}

#[test]
fn keys_lie_right_of_the_last_separator_6_apart_owned_brighter_brass_brighter_than_iron() {
    let (brass, iron) = hud_keys();
    assert!(brass.x > 266 && iron.x == brass.x + brass.w + 6 && iron.x + iron.w < SCREEN_W);
    let none = draw(&hud_of(&world()));
    let both = draw(&hud_of(&world_with(|p| {
        p.keys.brass = true;
        p.keys.iron = true;
    })));
    let r = |k: HudRect| R(k.x as f32, k.y as f32, (k.x + k.w) as f32, (k.y + k.h) as f32);
    assert!(mean_lum(&both, r(brass)) > mean_lum(&none, r(brass)) + 40.0);
    assert!(mean_lum(&both, r(iron)) > mean_lum(&none, r(iron)) + 15.0);
    // Brass reads pale, iron dark grey.
    let pale = |k| count(&both, r(k), |p| lum(p) > 180.0);
    assert!(pale(brass) > 30 && pale(iron) == 0);
}

#[test]
fn a_screen_over_the_frozen_frame_never_touches_the_bar() {
    let w = world();
    let plain = draw(&hud_of(&w));
    for screen in [Screen::Paused, Screen::Summary, Screen::Dead, Screen::Playing] {
        let ui: UiState = enter_screen(initial_ui(wolfs_game::options::DEFAULT_OPTIONS, true, 0.0), screen, 0.0);
        let info = ScreenInfo::default();
        let img = draw(&OverlayInput { screen: Some((&ui, &info)), ..hud_of(&w) });
        assert_eq!(changed(&plain, &img, BAR), 0, "{screen:?}");
    }
}
