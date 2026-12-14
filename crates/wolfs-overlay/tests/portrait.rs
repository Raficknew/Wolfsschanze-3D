//! The portrait: which frame shows for the player's state, and that every frame is different where it should be.
//! (Replaces the pixel-map tests of the TS port.)

mod common;
use common::*;
use wolfs_game::feedback::GAZE_MAX_STAGE;
use wolfs_overlay::OverlayInput;
use wolfs_overlay::hud::HUD_PORTRAIT;
use wolfs_overlay::portrait::{Pose, portrait_pose};

fn card() -> R {
    let r = HUD_PORTRAIT;
    R(r.x as f32, r.y as f32, (r.x + r.w) as f32, (r.y + r.h) as f32).grow(1.4)
}

/// The HUD at `health`, wincing or not, with the head turned `gaze` (time chosen in the glance schedule).
fn face(health: i32, wince: bool) -> wolfs_game::image::RgbaImage {
    let w = world_with(|p| p.health = health);
    draw(&OverlayInput { wince, ..hud_of(&w) })
}

#[test]
fn picks_dead_at_no_health_a_wince_over_the_stage_and_turns_only_when_unhurt() {
    assert_eq!(portrait_pose(0, true, 1), Pose { stage: 4, wince: false, dead: true, gaze: 0 });
    assert!(portrait_pose(-5, false, -1).dead);
    assert_eq!(portrait_pose(100, true, 1), Pose { stage: 0, wince: true, dead: false, gaze: 0 });
    for h in [100, 80, 79, 60] {
        assert_eq!(portrait_pose(h, false, -1).gaze, -1, "health {h}");
        assert_eq!(portrait_pose(h, false, 1).gaze, 1);
    }
    for h in [59, 40, 20, 1] {
        assert!(portrait_pose(h, false, 1).stage > GAZE_MAX_STAGE);
        assert_eq!(portrait_pose(h, false, 1).gaze, 0, "health {h}");
    }
    let stages: Vec<i32> = [100, 79, 59, 39, 19].iter().map(|&h| portrait_pose(h, false, 0).stage).collect();
    assert_eq!(stages, vec![0, 1, 2, 3, 4]);
}

#[test]
fn every_stage_hurts_more_and_only_the_portrait_changes() {
    let base = face(100, false);
    let mut last = 0;
    for h in [79, 59, 39, 19] {
        let f = face(h, false);
        let b = diff_box(&base, &f).unwrap();
        // The number changes too; the portrait's own changes stay in its card.
        let n = changed(&base, &f, card());
        assert!(n > last, "health {h}: {n} changed texels, not more than {last}");
        last = n;
        assert!(b.0 >= card().0, "{b:?}");
    }
}

#[test]
fn winces_at_every_stage_while_alive_and_the_dead_frame_is_its_own() {
    for h in [100, 79, 59, 39, 19] {
        assert!(changed(&face(h, false), &face(h, true), card()) > 400, "health {h}");
        let b = diff_box(&face(h, false), &face(h, true)).unwrap();
        assert!(inside(b, card()), "the wince stays in the card: {b:?}");
    }
    assert!(changed(&face(19, false), &face(0, false), card()) > 400);
    assert_eq!(changed(&face(0, false), &face(0, true), card()), 0, "no wince when dead");
}

#[test]
fn glances_turn_the_head_both_ways_inside_the_card_and_never_at_stage_2() {
    // Find a time in the schedule for each side.
    let sched = wolfs_game::feedback::gaze_schedule();
    let t_of = |g: i8| {
        let mut start = 0.0;
        for &(end, gaze) in &sched {
            if gaze == g {
                return (start + end) / 2.0;
            }
            start = end;
        }
        panic!("no glance {g}");
    };
    let (tl, tr) = (t_of(-1), t_of(1));
    let at = |h: i32, t: f64| {
        let w = world_with(|p| p.health = h);
        draw(&OverlayInput { time: t, ..hud_of(&w) })
    };
    let (ahead, left, right) = (at(100, 0.0), at(100, tl), at(100, tr));
    assert!(changed(&ahead, &left, card()) > 300 && changed(&ahead, &right, card()) > 300);
    assert!(changed(&left, &right, card()) > 300);
    assert!(inside(diff_box(&ahead, &left).unwrap(), card()));
    assert_eq!(changed(&at(50, 0.0), &at(50, tl), card()), 0);
}
