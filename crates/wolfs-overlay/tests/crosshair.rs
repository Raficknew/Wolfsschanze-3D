//! Port of the drawing tests of tests/render/crosshair.test.ts.

mod common;
use common::*;
use wolfs_game::feedback::{HitMark, crosshair_gap};
use wolfs_game::image::RgbaImage;
use wolfs_overlay::crosshair::{CROSSHAIR_ARM, draw_crosshair};
use wolfs_sim::sim::WeaponId;

const CX: i32 = 160;
const CY: i32 = 80;
const FIREARMS: [WeaponId; 3] = [WeaponId::Pistol, WeaponId::Lmg, WeaponId::Hmg];
const BLACK: [u8; 3] = [0, 0, 0];
const GREY: [u8; 3] = [128, 128, 128];
const WHITE: [u8; 3] = [255, 255, 255];
const HIT: HitMark = HitMark { kill: false, strength: 1.0 };
const KILL: HitMark = HitMark { kill: true, strength: 1.0 };

fn drawn(bg: [u8; 3], w: WeaponId, hit: Option<HitMark>) -> RgbaImage {
    let mut img = filled(bg);
    draw_crosshair(&mut img, w, hit);
    img
}
fn at(img: &RgbaImage, dx: i32, dy: i32) -> [u8; 3] {
    rgb(img, CX + dx, CY + dy)
}
/// Largest |dx| or |dy| from the centre among the changed pixels, and how many changed.
fn reach(bg: [u8; 3], w: WeaponId, hit: Option<HitMark>) -> (i32, usize) {
    let img = drawn(bg, w, hit);
    let (mut r, mut n) = (-1, 0);
    for y in 0..H {
        for x in 0..W {
            if rgb(&img, x, y) == bg {
                continue;
            }
            n += 1;
            r = r.max((x - CX).abs()).max((y - CY).abs());
            assert!(y < VIEW_H);
            assert_eq!(rgba(&img, x, y)[3], 255);
        }
    }
    (r, n)
}

#[test]
fn a_firearm_draws_only_inside_the_box_of_radius_gap_plus_arm_plus_1() {
    for bg in [BLACK, GREY, WHITE] {
        for id in FIREARMS {
            let (r, n) = reach(bg, id, None);
            assert!(n >= 4 * CROSSHAIR_ARM as usize);
            assert!(r <= crosshair_gap(id) + CROSSHAIR_ARM + 1);
            assert!(reach(bg, id, Some(KILL)).0 <= crosshair_gap(id) + CROSSHAIR_ARM + 1);
        }
    }
}

#[test]
fn is_a_plus_with_a_gap_that_matches_the_weapon() {
    for id in FIREARMS {
        let img = drawn(BLACK, id, None);
        let gap = crosshair_gap(id);
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            for i in 0..gap - 1 {
                assert_eq!(at(&img, dx * i, dy * i), BLACK);
            }
            for i in gap..gap + CROSSHAIR_ARM {
                assert!(at(&img, dx * i, dy * i)[0] > 100);
            }
            assert!(at(&img, dx * (gap + CROSSHAIR_ARM), dy * (gap + CROSSHAIR_ARM))[0] < 100);
        }
    }
}

#[test]
fn the_knife_gets_only_a_small_dot() {
    assert!(at(&drawn(BLACK, WeaponId::Knife, None), 0, 0)[0] > 100);
    assert!(reach(BLACK, WeaponId::Knife, None).0 <= 1);
    assert!(reach(WHITE, WeaponId::Knife, None).0 <= 1);
}

#[test]
fn is_a_pale_warm_grey_never_pure_white_never_red() {
    for id in [WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg, WeaponId::Hmg] {
        for hit in [None, Some(HIT), Some(KILL)] {
            for bg in [BLACK, WHITE, GREY] {
                let img = drawn(bg, id, hit);
                for y in 0..H {
                    for x in 0..W {
                        let [r, g, b] = rgb(&img, x, y);
                        if [r, g, b] == bg {
                            continue;
                        }
                        assert!(!(r == 255 && g == 255 && b == 255));
                        assert!(r >= g && g >= b && i32::from(r) - i32::from(b) < 60);
                    }
                }
            }
        }
    }
}

#[test]
fn reads_on_light_and_dark_backgrounds() {
    for id in FIREARMS {
        let dark = drawn(BLACK, id, None);
        let light = drawn(WHITE, id, None);
        let (mut bright_on_dark, mut dark_on_light) = (0, 0);
        for y in 0..VIEW_H {
            for x in 0..W {
                if rgb(&dark, x, y)[1] > 120 {
                    bright_on_dark += 1;
                }
                if rgb(&light, x, y)[1] < 150 {
                    dark_on_light += 1;
                }
            }
        }
        assert_eq!(bright_on_dark, 4 * CROSSHAIR_ARM);
        assert!(dark_on_light >= 4 * CROSSHAIR_ARM);
    }
}

#[test]
fn blends_over_the_underlying_pixel_instead_of_replacing_it() {
    let gap = crosshair_gap(WeaponId::Pistol);
    let a = drawn(BLACK, WeaponId::Pistol, None);
    let b = drawn([64, 64, 64], WeaponId::Pistol, None);
    assert!(at(&b, gap, 0)[0] > at(&a, gap, 0)[0]);
}

#[test]
fn over_a_transparent_overlay_it_is_translucent_ink() {
    let mut img = RgbaImage::new(320, 184);
    draw_crosshair(&mut img, WeaponId::Pistol, None);
    let gap = crosshair_gap(WeaponId::Pistol);
    assert_eq!(rgba(&img, CX + gap, CY), [214, 204, 184, 217]);
    assert_eq!(rgba(&img, CX, CY)[3], 0);
}

#[test]
fn a_hit_adds_four_diagonal_ticks_a_kill_longer_ones_and_they_fade() {
    let plain = drawn(BLACK, WeaponId::Pistol, None);
    let hit = drawn(BLACK, WeaponId::Pistol, Some(HIT));
    let kill = drawn(BLACK, WeaponId::Pistol, Some(KILL));
    let faded = drawn(BLACK, WeaponId::Pistol, Some(HitMark { kill: false, strength: 0.4 }));
    let arm = at(&plain, crosshair_gap(WeaponId::Pistol), 0)[0];
    let lit = |img: &RgbaImage, dx: i32, dy: i32| at(img, dx, dy)[0];
    let (mut hit_ticks, mut kill_ticks) = (0, 0);
    for (sx, sy) in [(1, 1), (-1, 1), (1, -1), (-1, -1)] {
        assert_eq!(lit(&plain, 2 * sx, 2 * sy), 0);
        assert!(lit(&hit, 2 * sx, 2 * sy) > arm);
        assert!(lit(&faded, 2 * sx, 2 * sy) > 0);
        assert!(lit(&faded, 2 * sx, 2 * sy) < lit(&hit, 2 * sx, 2 * sy));
        for i in 1..=6 {
            if lit(&hit, i * sx, i * sy) > arm {
                hit_ticks += 1;
            }
            if lit(&kill, i * sx, i * sy) > arm {
                kill_ticks += 1;
            }
        }
    }
    assert_eq!(hit_ticks, 8);
    assert_eq!(kill_ticks, 12);
    let lit_count = |img: &RgbaImage| {
        let mut n = 0;
        for y in 0..H {
            for x in 0..W {
                if rgb(img, x, y)[0] > arm && rgb(&plain, x, y) == BLACK {
                    n += 1;
                }
            }
        }
        n
    };
    assert!(f64::from(lit_count(&kill)) >= f64::from(lit_count(&hit)) * 1.5);
    assert!(lit(&kill, 2, 2) > lit(&hit, 2, 2));
    assert_eq!(drawn(BLACK, WeaponId::Pistol, Some(HitMark { kill: true, strength: 0.0 })), plain);
}
