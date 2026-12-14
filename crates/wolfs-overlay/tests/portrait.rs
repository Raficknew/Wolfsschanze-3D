//! Port of tests/art/portrait.test.ts, tests/art/portraitGaze.test.ts and the icon half of tests/art/keyIcon.test.ts.

use std::collections::HashSet;

use wolfs_game::feedback::{GAZE_MAX_STAGE, PORTRAIT_STAGES};
use wolfs_overlay::hud::HUD_PORTRAIT;
use wolfs_overlay::icons::icons;
use wolfs_overlay::palette::{PALETTE, c};
use wolfs_overlay::portrait::*;

const HEALTH: [i32; 5] = [90, 70, 50, 30, 10];
const SKIN: [u8; 5] = [c::SKIN_LIGHT, c::SKIN, c::SKIN_SHADOW, c::SKIN_DEEP, c::STUBBLE];
const CLOTHES: [u8; 5] = [c::LEATHER_DARK, c::BELT, c::BELT_LIGHT, c::SMOCK, c::SMOCK_DARK];
const BLOOD: [u8; 2] = [c::CRIMSON, c::BLOOD];
const FLASH: [u8; 3] = [c::FLASH_CORE, c::FLASH_MID, c::FLASH_EDGE];

fn art() -> &'static PortraitArt {
    portrait()
}
fn at(s: &Sprite, x: i32, y: usize) -> u8 {
    s.px[y * PORTRAIT_W + x as usize]
}
fn row(s: &Sprite, y: usize) -> Vec<u8> {
    s.px[y * PORTRAIT_W..(y + 1) * PORTRAIT_W].to_vec()
}
fn turned(stage: usize, g: i32) -> &'static Sprite {
    if g < 0 { &art().gaze_left[stage] } else { &art().gaze_right[stage] }
}
fn eye_px(s: &Sprite, g: i32) -> Vec<Vec<u8>> {
    EYES.iter().map(|&[x0, x1]| row(s, EYE_Y)[(x0 as i32 + g) as usize..=(x1 as i32 + g) as usize].to_vec()).collect()
}
fn count(s: &Sprite, set: &[u8], y0: usize, y1: usize) -> usize {
    (y0..y1).map(|y| row(s, y).iter().filter(|v| set.contains(v)).count()).sum()
}
fn diff(a: &Sprite, b: &Sprite) -> Vec<(usize, usize)> {
    a.px.iter().zip(&b.px).enumerate().filter(|(_, (x, y))| x != y).map(|(i, _)| (i % PORTRAIT_W, i / PORTRAIT_W)).collect()
}
fn mouth(s: &Sprite) -> (usize, usize) {
    let xs: Vec<usize> = row(s, MOUTH_Y)
        .iter()
        .enumerate()
        .filter(|&(x, &v)| (v == c::SKIN_DEEP || v == c::EYE) && x > 4 && x < PORTRAIT_W - 5)
        .map(|(x, _)| x)
        .collect();
    (*xs.iter().min().unwrap(), *xs.iter().max().unwrap())
}
fn all() -> Vec<&'static Sprite> {
    let a = art();
    a.stages.iter().chain(&a.wince).chain(std::iter::once(&a.dead)).collect()
}

#[test]
fn a_frame_and_a_wince_frame_per_stage_and_a_dead_frame_all_one_size() {
    assert_eq!(PORTRAIT_STAGES, 5);
    assert_eq!(art().stages.len(), 5);
    assert_eq!(art().wince.len(), 5);
    for s in all() {
        assert_eq!((s.w, s.h, s.px.len()), (PORTRAIT_W, PORTRAIT_H, PORTRAIT_W * PORTRAIT_H));
    }
    assert_eq!(all().iter().map(|s| &s.px).collect::<HashSet<_>>().len(), 11);
}

#[test]
fn uses_only_palette_colours_none_of_the_muzzle_flash_ones() {
    assert!(PALETTE.len() <= 48);
    for s in all() {
        for &p in &s.px {
            assert!((p as usize) < PALETTE.len());
            assert!(!FLASH.contains(&p));
        }
    }
}

#[test]
fn picks_the_frame_dead_at_0_health_wince_over_the_stage_while_alive() {
    let a = art();
    assert_eq!(portrait_frame(a, 100, false, 0), &a.stages[0]);
    assert_eq!(portrait_frame(a, 45, false, 0), &a.stages[2]);
    assert_eq!(portrait_frame(a, 45, true, 0), &a.wince[2]);
    assert_eq!(portrait_frame(a, 0, false, 0), &a.dead);
    assert_eq!(portrait_frame(a, 0, true, 0), &a.dead);
}

#[test]
fn bleeds_more_at_every_stage() {
    let blood = |s: &Sprite| s.px.iter().filter(|&&p| PALETTE[p as usize] == PALETTE[26] || PALETTE[p as usize] == PALETTE[34]).count();
    let counts: Vec<usize> = art().stages.iter().map(blood).collect();
    assert_eq!(counts[0], 0);
    for i in 1..counts.len() {
        assert!(counts[i] > counts[i - 1], "stage {i}");
    }
}

#[test]
fn close_up_fits_under_the_bar_line_left_of_the_first_separator() {
    const { assert!(PORTRAIT_W <= 22) };
    assert_eq!(PORTRAIT_H, 23);
    assert_eq!((HUD_PORTRAIT.x, HUD_PORTRAIT.y, HUD_PORTRAIT.w, HUD_PORTRAIT.h), (4, 161, PORTRAIT_W as i32, PORTRAIT_H as i32));
    const { assert!(HUD_PORTRAIT.x + HUD_PORTRAIT.w < 28) };
}

#[test]
fn fills_the_frame_with_the_head() {
    let face = &art().stages[0];
    assert!(count(face, &[c::WOOD_DARK, c::WOOD, c::HAIR_LIGHT], 0, 2) > 8);
    let opaque: Vec<usize> = row(face, EYE_Y).iter().enumerate().filter(|(_, v)| **v != 0).map(|(x, _)| x).collect();
    let (ear_l, ear_r) = (opaque[0], *opaque.last().unwrap());
    assert!(SKIN.contains(&at(face, ear_l as i32, EYE_Y)));
    assert!(SKIN.contains(&at(face, ear_r as i32, EYE_Y)));
    let between = &row(face, EYE_Y)[ear_l + 1..ear_r];
    assert!(between.iter().all(|v| SKIN.contains(v) || *v == c::METAL_LIGHT || *v == c::EYE));
    assert_eq!(between.len(), 14);
    assert_eq!(ear_r - ear_l + 1, 16);
    assert_eq!(row(face, EYE_Y - 1).iter().filter(|v| SKIN.contains(v) || **v == c::WOOD_DARK).count(), 16);
    assert_eq!(at(face, ear_l as i32, EYE_Y - 1), c::WOOD_DARK);
    assert_eq!(at(face, ear_r as i32, EYE_Y - 1), c::WOOD_DARK);
    let a = art();
    for s in a.stages.iter().chain(&a.wince).chain([&a.dead]).chain(&a.gaze_left).chain(&a.gaze_right) {
        assert_eq!(count(s, &CLOTHES, 0, PORTRAIT_H - 4), 0);
        assert!(count(s, &CLOTHES, PORTRAIT_H - 2, PORTRAIT_H) > 10);
    }
}

#[test]
fn eyes_are_white_iris_white_two_rows_high_with_brows_over_them() {
    for &[x0, x1] in &EYES {
        assert!(x1 - x0 + 1 >= 3);
        for x in x0..=x1 {
            assert_eq!(at(&art().stages[0], x as i32, EYE_Y - 1), c::WOOD_DARK);
        }
    }
    for stage in [0, 1] {
        for eye in eye_px(&art().stages[stage], 0) {
            assert_eq!(eye, vec![c::METAL_LIGHT, c::EYE, c::METAL_LIGHT]);
        }
    }
    assert_eq!(EYE_ROWS, 2);
    for g in [-1, 0, 1] {
        let s = if g == 0 { &art().stages[0] } else { turned(0, g) };
        let top = eye_px(s, g);
        let bottom: Vec<Vec<u8>> =
            EYES.iter().map(|&[x0, x1]| row(s, EYE_Y + 1)[(x0 as i32 + g) as usize..=(x1 as i32 + g) as usize].to_vec()).collect();
        assert_eq!(bottom, top, "gaze {g}");
        for eye in &top {
            assert_eq!(eye.len(), 3);
            assert!(eye.contains(&c::EYE) && eye.contains(&c::METAL_LIGHT));
        }
    }
}

#[test]
fn glances_only_at_stages_0_and_1_and_never_wincing_or_dead() {
    let a = art();
    assert_eq!(GAZE_MAX_STAGE, 1);
    assert_eq!(a.gaze_left.len(), 5);
    assert_eq!(a.gaze_right.len(), 5);
    let every: HashSet<&Vec<u8>> =
        a.stages.iter().chain(&a.wince).chain([&a.dead]).chain(&a.gaze_left).chain(&a.gaze_right).map(|s| &s.px).collect();
    assert_eq!(every.len(), 21);
    for (s, &h) in HEALTH.iter().enumerate() {
        assert_eq!(portrait_frame(a, h, false, 0), &a.stages[s]);
        assert_eq!(portrait_frame(a, h, true, 0), &a.wince[s]);
    }
    for (h, s) in [(90, 0), (70, 1)] {
        assert_eq!(portrait_frame(a, h, false, -1), &a.gaze_left[s]);
        assert_eq!(portrait_frame(a, h, false, 1), &a.gaze_right[s]);
    }
    for g in [-1, 1] {
        for h in [50, 30, 10] {
            assert_eq!(portrait_frame(a, h, false, g), portrait_frame(a, h, false, 0));
        }
        for h in HEALTH {
            assert_eq!(portrait_frame(a, h, true, g), portrait_frame(a, h, true, 0));
        }
        assert_eq!(portrait_frame(a, 0, false, g), &a.dead);
        assert_eq!(portrait_frame(a, 0, true, g), &a.dead);
    }
}

#[test]
fn both_irises_go_to_the_side_he_looks_to() {
    for stage in [0, 1] {
        let l = eye_px(turned(stage, -1), -1);
        assert_eq!(l[0], vec![c::EYE, c::EYE, c::METAL_LIGHT]);
        assert_eq!(l[1], l[0]);
        let r = eye_px(turned(stage, 1), 1);
        assert_eq!(r[0], vec![c::METAL_LIGHT, c::EYE, c::EYE]);
        assert_eq!(r[1], r[0]);
    }
}

#[test]
fn turns_the_head_not_just_the_eyes() {
    let ahead = &art().stages[0];
    for g in [-1, 1] {
        let t = turned(0, g);
        let d = diff(t, ahead);
        let rows: HashSet<usize> = d.iter().map(|&(_, y)| y).collect();
        assert!(d.iter().filter(|&&(_, y)| !(EYE_Y..EYE_Y + EYE_ROWS).contains(&y)).count() > 30);
        for y in EYE_Y - 1..=MOUTH_Y {
            assert!(rows.contains(&y), "gaze {g} row {y}");
        }
        let (m0, m1) = mouth(ahead);
        assert_eq!(mouth(t), ((m0 as i32 + g) as usize, (m1 as i32 + g) as usize));
        let brow = |s: &Sprite| -> Vec<i32> {
            row(s, EYE_Y - 1).iter().enumerate().filter(|&(x, &v)| v == c::WOOD_DARK && x > 3 && x < PORTRAIT_W - 4).map(|(x, _)| x as i32).collect()
        };
        assert_eq!(brow(t), brow(ahead).iter().map(|x| x + g).collect::<Vec<_>>());
        assert!(d.iter().all(|&(_, y)| y < HEAD_ROWS));
    }
    assert!(diff(turned(0, -1), turned(0, 1)).len() > 60);
}

#[test]
fn turned_outlines_are_mirror_images_left_and_right() {
    let mask = |s: &Sprite, y: usize| -> String { row(s, y).iter().map(|&v| if v == 0 { '.' } else { '#' }).collect() };
    let mirror = |m: String| -> String { m.chars().rev().collect() };
    let mut changed = 0;
    for y in 0..PORTRAIT_H {
        assert_eq!(mask(&art().stages[0], y), mirror(mask(&art().stages[0], y)), "ahead row {y}");
        assert_eq!(mask(turned(0, -1), y), mirror(mask(turned(0, 1), y)), "row {y}");
        if mask(turned(0, -1), y) != mask(&art().stages[0], y) {
            changed += 1;
        }
    }
    assert!(changed >= 2);
}

#[test]
fn turned_frames_keep_every_wound_on_the_same_feature() {
    for stage in 0..PORTRAIT_STAGES as usize {
        let ahead = &art().stages[stage];
        for g in [-1, 1] {
            let t = turned(stage, g);
            assert_eq!(count(t, &BLOOD, 0, PORTRAIT_H), count(ahead, &BLOOD, 0, PORTRAIT_H));
            assert_eq!(count(t, &[c::BRUISE], 0, PORTRAIT_H), count(ahead, &[c::BRUISE], 0, PORTRAIT_H));
            for y in 0..HEAD_ROWS {
                for x in 0..PORTRAIT_W as i32 {
                    if BLOOD.contains(&at(ahead, x, y)) {
                        assert_eq!(at(t, x + g, y), at(ahead, x, y), "stage {stage} gaze {g} at {x},{y}");
                    }
                }
            }
        }
    }
    assert!(count(&art().gaze_left[1], &BLOOD, 0, PORTRAIT_H) > 0);
}

// ---- The key icon -------------------------------------------------------------------------------------------------

fn key_at(x: i32, y: i32) -> u8 {
    let k = &icons().key;
    if x < 0 || y < 0 || x >= k.w as i32 || y >= k.h as i32 { 0 } else { k.px[y as usize * k.w + x as usize] }
}

#[test]
fn key_icon_has_a_small_bow_with_a_hole_a_long_shaft_and_shaded_bits() {
    let k = &icons().key;
    let (w, h) = (k.w as i32, k.h as i32);
    assert!(w <= 15 && h <= 7);
    let row_count = |y: i32| (0..w).filter(|&x| key_at(x, y) != 0).count();
    let shaft_y = (0..h).fold(0, |best, y| if row_count(y) > row_count(best) { y } else { best });
    let bow: Vec<i32> = (0..w).filter(|&x| (0..shaft_y).any(|y| key_at(x, y) != 0)).collect();
    let bow_end = bow.iter().max().unwrap() + 1;
    assert_eq!(bow, (0..bow_end).collect::<Vec<_>>());
    assert!(bow_end <= 5);
    let rows: Vec<i32> = (0..h).filter(|&y| bow.iter().any(|&x| key_at(x, y) != 0)).collect();
    assert!(rows.iter().max().unwrap() - rows.iter().min().unwrap() < 5);
    // The hole: empty pixels the outside cannot reach.
    let mut outside = HashSet::new();
    let mut todo: Vec<(i32, i32)> = vec![];
    for y in -1..=h {
        for x in -1..=w {
            if x < 0 || y < 0 || x >= w || y >= h {
                todo.push((x, y));
            }
        }
    }
    while let Some((x, y)) = todo.pop() {
        for (nx, ny) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
            if nx < 0 || ny < 0 || nx >= w || ny >= h || key_at(nx, ny) != 0 || !outside.insert((nx, ny)) {
                continue;
            }
            todo.push((nx, ny));
        }
    }
    let hole: Vec<(i32, i32)> =
        (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|&(x, y)| key_at(x, y) == 0 && !outside.contains(&(x, y))).collect();
    assert!(!hole.is_empty());
    assert!(hole.iter().map(|p| p.0).max().unwrap() - hole.iter().map(|p| p.0).min().unwrap() < 3);
    assert!(hole.iter().map(|p| p.1).max().unwrap() - hole.iter().map(|p| p.1).min().unwrap() < 3);
    assert!(hole.iter().map(|p| p.0).max().unwrap() < bow_end);
    // The shaft.
    for x in bow_end..w {
        assert_ne!(key_at(x, shaft_y), 0, "x {x}");
    }
    assert!(f64::from(w - bow_end) / f64::from(w) >= 0.6);
    for y in 0..shaft_y {
        for x in bow_end..w {
            assert_eq!(key_at(x, y), 0);
        }
    }
    // The bits.
    let bits: Vec<(i32, i32)> =
        (shaft_y + 1..h).flat_map(|y| (bow_end..w).map(move |x| (x, y))).filter(|&(x, y)| key_at(x, y) != 0).collect();
    assert!(bits.len() >= 3);
    for &(x, y) in &bits {
        assert!(x >= (w * 2) / 3);
        assert_eq!(key_at(x, y), 2);
    }
    let under: String = (0..w).map(|x| if key_at(x, shaft_y + 1) != 0 { '#' } else { '.' }).collect();
    let t = under.trim_matches('.');
    assert!(t.contains('.'), "two separate bits: {under}");
    assert!(bits.iter().map(|b| b.0).min().unwrap() - bow_end >= 3);
}
