//! Ports of the pure parts of tests/render: messages, messagesShow, crosshair (gap, hit confirm), deathCam (curve,
//! rollZoom), hudGaze (schedule), hud (WinceTracker, portrait stage), and the flash tracker.

use std::f64::consts::PI;

use wolfs_game::feedback::*;
use wolfs_game::ui::text;
use wolfs_sim::core::Vec2;
use wolfs_sim::sim::{Actor, KeyKind, SimEvent, WeaponId};

const BRASS: SimEvent = SimEvent::Locked { key: KeyKind::Brass };
const IRON: SimEvent = SimEvent::Locked { key: KeyKind::Iron };
const LIFT: SimEvent = SimEvent::ExitLocked;

fn tracked(events: &[SimEvent], t: f64) -> MessageTracker {
    let mut m = MessageTracker::new();
    m.track(events, t);
    m
}

fn close(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() < eps
}

#[test]
fn messages_show_locked_texts() {
    assert_eq!((MESSAGE_SEC, MESSAGE_FADE_SEC), (2.5, 0.5));
    assert_eq!(tracked(&[BRASS], 10.0).sample(10.0).unwrap().text, text::locked_text(KeyKind::Brass));
    assert_eq!(tracked(&[IRON], 10.0).sample(10.0).unwrap().text, text::locked_text(KeyKind::Iron));
    assert_eq!(tracked(&[LIFT], 10.0).sample(10.0).unwrap().text, text::LIFT_LOCKED);
    assert_eq!(tracked(&[SimEvent::Door { x: 1, y: 1, open: true }], 10.0).sample(10.0), None);
    assert_eq!(MessageTracker::new().sample(0.0), None);
}

#[test]
fn messages_fade_and_expire() {
    let m = tracked(&[BRASS], 10.0);
    assert_eq!(m.sample(10.0).unwrap().alpha, 1.0);
    assert_eq!(m.sample(11.99).unwrap().alpha, 1.0);
    assert!(close(m.sample(12.25).unwrap().alpha, 0.5, 1e-6));
    assert!(close(m.sample(12.45).unwrap().alpha, 0.1, 1e-6));
    assert_eq!(m.sample(12.5), None);
    assert_eq!(m.sample(20.0), None);
}

#[test]
fn messages_replace_and_restart() {
    let mut m = tracked(&[BRASS], 10.0);
    m.track(&[LIFT], 11.0);
    assert_eq!(m.sample(11.0).unwrap().text, text::LIFT_LOCKED);
    assert_eq!(m.sample(13.4).unwrap().text, text::LIFT_LOCKED);
    assert_eq!(m.sample(13.5), None);
    m.track(&[LIFT], 13.6);
    m.track(&[LIFT], 15.0);
    assert_eq!(m.sample(16.0).unwrap().alpha, 1.0);
    assert!(m.sample(17.49).is_some());
    assert_eq!(m.sample(17.5), None);
    m.track(&[BRASS, IRON], 20.0);
    assert_eq!(m.sample(20.0).unwrap().text, text::locked_text(KeyKind::Iron));
}

#[test]
fn message_show() {
    let mut m = MessageTracker::new();
    m.show(text::DEV_GOD_ON, 5.0);
    assert_eq!(m.sample(5.0).unwrap().text, "God mode on");
    assert_eq!(m.sample(5.0 + MESSAGE_SEC), None);
    m.show(text::DEV_ALL_WEAPONS, 10.0);
    assert_eq!(m.sample(10.0).unwrap().text, "All weapons");
    m.track(&[LIFT], 11.0);
    assert_eq!(m.sample(11.0).unwrap().text, text::LIFT_LOCKED);
    assert_eq!(text::DEV_GOD_OFF, "God mode off");
}

#[test]
fn crosshair_gap_is_the_projected_half_spread() {
    assert_eq!(crosshair_gap(WeaponId::Pistol), 3);
    assert_eq!(crosshair_gap(WeaponId::Lmg), 6);
    assert_eq!(crosshair_gap(WeaponId::Hmg), 10);
    assert_eq!(crosshair_gap(WeaponId::Knife), 2);
}

fn hit_on(target: Actor) -> SimEvent {
    SimEvent::Hit { target, dmg: 10 }
}

const EPS: f64 = 1e-6;

#[test]
fn hit_confirm_basics() {
    let mut h = HitConfirm::new();
    assert_eq!(h.sample(0.0), None);
    h.track(&[]);
    h.track(&[SimEvent::Shot { by: Actor::Player, weapon: WeaponId::Pistol, pos: Vec2::new(1.0, 1.0) }]);
    assert_eq!(h.sample(1.0), None);

    let mut h = HitConfirm::new();
    h.track(&[hit_on(Actor::Enemy(3))]);
    assert_eq!(h.sample(10.0), Some(HitMark { kill: false, strength: 1.0 }));
    assert_eq!(h.sample(10.0 + HIT_CONFIRM_SEC * 0.4), Some(HitMark { kill: false, strength: 1.0 }));
    let late = h.sample(10.0 + HIT_CONFIRM_SEC * 0.9).unwrap();
    assert!(late.strength > 0.0 && late.strength < 0.5);
    assert!(h.sample(10.0 + HIT_CONFIRM_SEC - EPS).is_some());
    assert_eq!(h.sample(10.0 + HIT_CONFIRM_SEC + EPS), None);
    assert_eq!(h.sample(11.0), None);
}

#[test]
fn hit_confirm_kills_players_and_others() {
    let mut h = HitConfirm::new();
    h.track(&[hit_on(Actor::Enemy(3)), SimEvent::Death { enemy: 3 }]);
    assert_eq!(h.sample(5.0), Some(HitMark { kill: true, strength: 1.0 }));
    assert!(h.sample(5.0 + HIT_CONFIRM_SEC + EPS).unwrap().kill);
    assert!(h.sample(5.0 + KILL_CONFIRM_SEC - EPS).is_some());
    assert_eq!(h.sample(5.0 + KILL_CONFIRM_SEC + EPS), None);

    let mut h = HitConfirm::new();
    h.track(&[hit_on(Actor::Player)]);
    assert_eq!(h.sample(1.0), None);
    h.track(&[hit_on(Actor::Player), SimEvent::Death { enemy: 2 }]);
    assert_eq!(h.sample(2.0), None);

    let mut h = HitConfirm::new();
    h.track(&[hit_on(Actor::Enemy(1)), SimEvent::Death { enemy: 2 }]);
    assert!(!h.sample(0.0).unwrap().kill);
}

#[test]
fn hit_confirm_restarts_and_keeps_kills() {
    let mut h = HitConfirm::new();
    h.track(&[hit_on(Actor::Enemy(1))]);
    h.sample(0.0);
    h.track(&[hit_on(Actor::Enemy(1))]);
    assert_eq!(h.sample(HIT_CONFIRM_SEC * 0.9), Some(HitMark { kill: false, strength: 1.0 }));
    assert!(h.sample(HIT_CONFIRM_SEC * 1.5).is_some());
    assert_eq!(h.sample(HIT_CONFIRM_SEC * 1.9 + EPS), None);

    let mut h = HitConfirm::new();
    h.track(&[hit_on(Actor::Enemy(1)), SimEvent::Death { enemy: 1 }]);
    h.sample(0.0);
    h.track(&[hit_on(Actor::Enemy(2))]);
    assert!(h.sample(0.2).unwrap().kill);
    assert!(h.sample(KILL_CONFIRM_SEC + EPS).unwrap().kill);
    assert_eq!(h.sample(0.2 + HIT_CONFIRM_SEC + EPS), None);
    let mut g = HitConfirm::new();
    g.track(&[hit_on(Actor::Enemy(1)), SimEvent::Death { enemy: 1 }]);
    g.track(&[hit_on(Actor::Enemy(2))]);
    assert!(g.sample(0.0).unwrap().kill);

    let mut h = HitConfirm::new();
    h.track(&[hit_on(Actor::Enemy(1)), SimEvent::Death { enemy: 1 }]);
    h.sample(0.0);
    assert!(h.sample(KILL_CONFIRM_SEC * 0.9).unwrap().strength < 0.5);
    h.track(&[hit_on(Actor::Enemy(2))]);
    assert_eq!(h.sample(KILL_CONFIRM_SEC * 0.9), Some(HitMark { kill: true, strength: 1.0 }));
    assert!(h.sample(KILL_CONFIRM_SEC * 0.9 + HIT_CONFIRM_SEC - EPS).is_some());
    assert_eq!(h.sample(KILL_CONFIRM_SEC * 0.9 + HIT_CONFIRM_SEC + EPS), None);
}

#[test]
fn flash_tracker_keeps_three_ticks_and_four_lights() {
    let shot = |x: f64| SimEvent::Shot { by: Actor::Player, weapon: WeaponId::Lmg, pos: Vec2::new(x, 1.0) };
    let mut f = FlashTracker::new();
    f.track_flashes(&[shot(1.0)], 10);
    assert_eq!(f.active_dyn_lights(10).len(), 1);
    assert_eq!(f.active_dyn_lights(12).len(), 1);
    assert_eq!(f.active_dyn_lights(13).len(), 0);
    f.track_flashes(&[shot(2.0), shot(3.0), shot(4.0), shot(5.0)], 11);
    let lights = f.active_dyn_lights(11);
    let xs: Vec<f64> = lights.iter().map(|l| l.x).collect();
    assert_eq!(xs, [2.0, 3.0, 4.0, 5.0]);
    assert_eq!((lights[0].intensity, lights[0].radius, lights[0].color), (3.0, 4.0, [1.0, 0.9, 0.7]));
}

#[test]
fn death_cam_curve() {
    assert_eq!(death_cam(0.0), DeathCam { z: EYE_Z, roll: 0.0, weapon_drop: 0.0, dark: 0.0, text_visible: false });
    assert_eq!(death_cam(-1.0), death_cam(0.0));
    assert_eq!(EYE_Z, 0.5);
    assert_eq!((DEATH_FALL_SEC, DEATH_EYE_Z), (0.8, 0.06));
    assert_eq!(
        death_cam(DEATH_FALL_SEC),
        DeathCam { z: DEATH_EYE_Z, roll: PI / 2.0, weapon_drop: 1.0, dark: 0.0, text_visible: false }
    );
    assert_eq!(death_cam(DEATH_FALL_SEC / 2.0).weapon_drop, 1.0);
    assert!(death_cam(DEATH_FALL_SEC / 2.0 - 0.05).weapon_drop < 1.0);
    let mid = death_cam(DEATH_FALL_SEC / 2.0);
    assert!(mid.z > (EYE_Z + DEATH_EYE_Z) / 2.0);
    assert!(mid.roll < PI / 4.0);
    assert_eq!((DEATH_DARK_SEC, DEATH_DARK_LEVEL), (1.0, 0.2));
    assert!(close(DEATH_TEXT_SEC, DEATH_FALL_SEC + DEATH_DARK_SEC, 1e-12));
    let before = death_cam(DEATH_TEXT_SEC - 0.01);
    assert!(!before.text_visible && before.dark < 1.0 - DEATH_DARK_LEVEL);
    let done = death_cam(DEATH_TEXT_SEC);
    assert_eq!(done, DeathCam { z: DEATH_EYE_Z, roll: PI / 2.0, weapon_drop: 1.0, dark: 1.0 - DEATH_DARK_LEVEL, text_visible: true });
    assert_eq!(death_cam(60.0), done);
    let mut prev = death_cam(0.0);
    let mut t = 0.0;
    while t <= 2.5 {
        let c = death_cam(t);
        assert!(c.z <= prev.z && c.roll >= prev.roll && c.weapon_drop >= prev.weapon_drop && c.dark >= prev.dark);
        if prev.text_visible {
            assert!(c.text_visible);
        }
        prev = c;
        t += 0.01;
    }
    assert_eq!(roll_zoom_view(0.0), 1.0);
    assert!(close(roll_zoom_view(PI / 2.0), 2.0, 1e-12));
}

/// Runs of equal gaze over `sec` seconds sampled at 60 Hz: (gaze, length, start).
fn runs(sec: f64) -> Vec<(i8, f64, f64)> {
    let step = 1.0 / 60.0;
    let mut out: Vec<(i8, f64, f64)> = Vec::new();
    for i in 0..(sec * 60.0).round() as i64 {
        let t = i as f64 * step;
        let g = portrait_gaze(t);
        match out.last_mut() {
            Some(last) if last.0 == g => last.1 += step,
            _ => out.push((g, step, t)),
        }
    }
    out
}

#[test]
fn portrait_gaze_schedule() {
    let slack = 1.0 / 60.0 + 1e-9;
    assert_eq!(portrait_gaze(0.0), 0);
    assert_eq!(portrait_gaze(GAZE_AHEAD_MIN_SEC - 0.01), 0);
    for t in [-1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(portrait_gaze(t), 0);
    }
    let minute = runs(60.0);
    let mut seen: Vec<i8> = minute.iter().map(|r| r.0).collect();
    seen.sort();
    seen.dedup();
    assert_eq!(seen, [-1, 0, 1]);
    let ahead: f64 = minute.iter().filter(|r| r.0 == 0).map(|r| r.1).sum();
    assert!(ahead / 60.0 >= 0.7);
    let mut all = runs(600.0);
    all.pop();
    let glances: Vec<_> = all.iter().filter(|r| r.0 != 0).collect();
    assert!(glances.len() > 100);
    for r in &glances {
        assert!(r.1 >= GAZE_GLANCE_MIN_SEC - slack && r.1 <= GAZE_GLANCE_MAX_SEC + slack, "glance at {}", r.2);
    }
    for r in all.iter().filter(|r| r.0 == 0) {
        assert!(r.1 >= GAZE_AHEAD_MIN_SEC - slack && r.1 <= GAZE_AHEAD_MAX_SEC + slack, "ahead at {}", r.2);
    }
    for w in all.windows(3) {
        assert!(!(w[0].0 != 0 && w[1].0 != 0 && w[2].0 != 0));
        if w[1].0 != 0 && w[2].0 != 0 {
            assert_eq!(w[2].0, -w[1].0);
        }
    }
    let left = glances.iter().filter(|r| r.0 == -1).count() as f64 / glances.len() as f64;
    assert!(left > 0.3 && left < 0.7);
}

#[test]
fn wince_tracker() {
    let hit = SimEvent::Hit { target: Actor::Player, dmg: 8 };
    assert_eq!(WINCE_SEC, 0.3);
    let mut w = WinceTracker::new();
    assert!(!w.active(5.0));
    w.track(std::slice::from_ref(&hit), 5.0);
    assert!(w.active(5.0) && w.active(5.29) && !w.active(5.3) && !w.active(9.0));
    let mut w = WinceTracker::new();
    w.track(&[SimEvent::Hit { target: Actor::Enemy(3), dmg: 8 }, SimEvent::ExitLocked], 5.0);
    assert!(!w.active(5.0));
    w.track(std::slice::from_ref(&hit), 5.0);
    w.track(std::slice::from_ref(&hit), 5.2);
    assert!(w.active(5.45) && !w.active(5.5));
}

#[test]
fn portrait_stages() {
    let s: Vec<i32> = [100, 80, 79, 60, 59, 40, 39, 20, 19, 1].iter().map(|h| portrait_stage(*h)).collect();
    assert_eq!(s, [0, 0, 1, 1, 2, 2, 3, 3, 4, 4]);
}
