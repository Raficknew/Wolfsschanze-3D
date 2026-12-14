//! The crosshair: where it draws for each weapon, its colour and translucency, and the hit confirm. (Replaces the
//! pixel-offset tests of the TS port.)

mod common;
use common::*;
use wolfs_game::feedback::{HitMark, crosshair_gap};
use wolfs_overlay::OverlayInput;
use wolfs_overlay::crosshair::{CROSSHAIR_ARM, centre};
use wolfs_sim::sim::WeaponId;

fn cross(w: WeaponId, hit: Option<HitMark>) -> wolfs_game::image::RgbaImage {
    let world = world_with(|p| {
        p.weapons = vec![WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg, WeaponId::Hmg];
        p.current = w;
    });
    draw(&OverlayInput { world: Some(&world), crosshair: true, hit, ..blank() })
}

fn around(r: f32) -> R {
    let (cx, cy) = centre();
    R(cx - r, cy - r, cx + r, cy + r)
}

const FIREARMS: [WeaponId; 3] = [WeaponId::Pistol, WeaponId::Lmg, WeaponId::Hmg];

#[test]
fn a_firearm_draws_four_arms_outside_its_gap_and_inside_gap_plus_arm_plus_1() {
    for w in FIREARMS {
        let img = cross(w, None);
        let g = crosshair_gap(w) as f32;
        let reach = g + CROSSHAIR_ARM as f32 + 1.0;
        assert_eq!(drawn(&img, ALL), drawn(&img, around(reach)), "{w:?} draws only near the centre");
        assert_eq!(drawn(&img, around(g - 0.5)), 0, "{w:?} leaves its gap open");
        let (cx, cy) = centre();
        let mid = g + CROSSHAIR_ARM as f32 / 2.0;
        for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            let at = R(cx + dx * mid - 0.2, cy + dy * mid - 0.2, cx + dx * mid + 0.2, cy + dy * mid + 0.2);
            assert!(count(&img, at, |p| lum(p) > 150.0) > 0, "{w:?} arm {dx},{dy}");
        }
        let diag = R(cx + mid - 0.3, cy + mid - 0.3, cx + mid + 0.3, cy + mid + 0.3);
        assert_eq!(drawn(&img, diag), 0, "{w:?}: a plus, nothing on the diagonals");
    }
    // A wider spread, a wider gap.
    assert!(crosshair_gap(WeaponId::Pistol) < crosshair_gap(WeaponId::Lmg));
    assert!(crosshair_gap(WeaponId::Lmg) < crosshair_gap(WeaponId::Hmg));
}

#[test]
fn the_knife_gets_only_a_small_dot() {
    let img = cross(WeaponId::Knife, None);
    assert!(drawn(&img, around(0.6)) > 0);
    assert_eq!(drawn(&img, ALL), drawn(&img, around(1.2)));
}

#[test]
fn is_a_pale_warm_grey_never_pure_white_never_coloured_and_translucent() {
    for w in [WeaponId::Knife, WeaponId::Pistol, WeaponId::Hmg] {
        let img = cross(w, None);
        let px: Vec<[u8; 4]> = ALL.texels().map(|(x, y)| img.get(x, y)).filter(|p| p[3] > 0).collect();
        let brightest = px.iter().copied().max_by(|a, b| lum(*a).total_cmp(&lum(*b))).unwrap();
        assert!(lum(brightest) > 150.0 && brightest[..3] != [255, 255, 255], "{w:?}: {brightest:?}");
        for p in &px {
            let (mx, mn) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
            assert!(mx - mn <= 32 && p[0] >= p[2], "{w:?}: warm grey, not a colour: {p:?}");
            assert!(p[3] < 255, "{w:?}: translucent ink over the view: {p:?}");
        }
    }
}

#[test]
fn a_hit_adds_four_diagonal_ticks_a_kill_heavier_ones_and_they_fade() {
    let plain = cross(WeaponId::Hmg, None);
    let hit = cross(WeaponId::Hmg, Some(HitMark { kill: false, strength: 1.0 }));
    let kill = cross(WeaponId::Hmg, Some(HitMark { kill: true, strength: 1.0 }));
    let faded = cross(WeaponId::Hmg, Some(HitMark { kill: false, strength: 0.4 }));
    let gone = cross(WeaponId::Hmg, Some(HitMark { kill: false, strength: 0.0 }));
    let (cx, cy) = centre();
    for (sx, sy) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
        let at = R(cx + sx * 3.0 - 0.3, cy + sy * 3.0 - 0.3, cx + sx * 3.0 + 0.3, cy + sy * 3.0 + 0.3);
        assert!(drawn(&hit, at) > 0 && drawn(&plain, at) == 0, "tick {sx},{sy}");
    }
    assert!(drawn(&kill, ALL) > drawn(&hit, ALL));
    let alpha = |img: &wolfs_game::image::RgbaImage| ALL.texels().map(|(x, y)| u32::from(img.get(x, y)[3])).sum::<u32>();
    assert!(alpha(&faded) < alpha(&hit));
    assert_eq!(gone.data, plain.data);
}
