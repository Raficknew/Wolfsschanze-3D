//! Ports of tests/platform/input.test.ts (the pure parts: command building, edges, wheel cooldown, frame loop) and
//! viewport.test.ts.

use wolfs_game::frame::{FrameClock, split_frame_command};
use wolfs_game::input::*;
use wolfs_game::viewport::{Viewport, compute_viewport};
use wolfs_sim::sim::{Command, WeaponId};

fn state(f: impl FnOnce(&mut InputState)) -> InputState {
    let mut s = InputState::default();
    f(&mut s);
    s
}

fn held(keys: &[&str]) -> InputState {
    state(|s| s.held = keys.iter().map(|k| k.to_string()).collect())
}

#[test]
fn keys_and_mouse_map_to_the_command() {
    assert_eq!(command_from_input(&held(&["KeyW"]), 1.0).forward, 1);
    assert_eq!(command_from_input(&held(&["KeyS"]), 1.0).forward, -1);
    assert_eq!(command_from_input(&held(&["KeyA", "KeyD"]), 1.0).strafe, 0);
    assert_eq!(command_from_input(&held(&["KeyD"]), 1.0).strafe, 1);
    assert_eq!(command_from_input(&held(&["KeyA"]), 1.0).strafe, -1);
    assert!((command_from_input(&state(|s| s.mouse_dx = 100.0), 1.0).turn - 0.25).abs() < 1e-9);
    assert!((command_from_input(&state(|s| s.mouse_dx = -100.0), 2.0).turn + 0.5).abs() < 1e-9);
}

#[test]
fn blur_clears_everything() {
    let mut input = Input::new();
    input.key_down("KeyW", false, true);
    input.mouse_down(0, true);
    input.mouse_move(50.0, true);
    input.on_blur();
    assert_eq!(input.consume_command(1.0), Command::default());
}

#[test]
fn mouse_movement_only_counts_while_locked() {
    let mut input = Input::new();
    input.mouse_move(40.0, false);
    assert_eq!(input.consume_command(1.0).turn, 0.0);
    input.mouse_move(40.0, true);
    assert!((input.consume_command(1.0).turn - 0.1).abs() < 1e-9);
}

#[test]
fn space_is_edge_triggered_and_digits_select() {
    let mut input = Input::new();
    input.key_down("Space", false, true);
    assert!(input.consume_command(1.0).use_);
    input.key_down("Space", true, true);
    assert!(!input.consume_command(1.0).use_);
    for (code, id) in [("Digit1", WeaponId::Knife), ("Digit2", WeaponId::Pistol), ("Digit3", WeaponId::Lmg), ("Digit4", WeaponId::Hmg)] {
        input.key_down(code, false, true);
        assert_eq!(input.consume_command(1.0).select, Some(id));
        assert_eq!(input.consume_command(1.0).select, None);
    }
}

#[test]
fn held_keys_and_fire_persist_across_consume() {
    let mut input = Input::new();
    input.key_down("KeyW", false, true);
    input.mouse_down(0, true);
    let c = input.consume_command(1.0);
    assert_eq!((c.forward, c.fire), (1, true));
    input.key_up("KeyW");
    input.mouse_up(0);
    let d = input.consume_command(1.0);
    assert_eq!((d.forward, d.fire), (0, false));
}

#[test]
fn prevent_default_rules() {
    let mut input = Input::new();
    assert!(input.key_down("Space", false, false).prevent_default);
    assert!(!input.key_down("KeyW", false, false).prevent_default);
    assert!(input.key_down("KeyW", false, true).prevent_default);
    assert!(!input.key_down("KeyQ", false, true).prevent_default);
}

#[test]
fn split_frame_command_keeps_movement_and_fire_only() {
    let cmd = Command { forward: 1, strafe: -1, turn: 0.3, fire: true, fire_pressed: true, use_: true, select: Some(WeaponId::Lmg), cycle: Some(1), ..Command::default() };
    assert_eq!(split_frame_command(&cmd, 0), cmd);
    assert_eq!(split_frame_command(&cmd, 1), Command { forward: 1, strafe: -1, fire: true, ..Command::default() });
    assert_eq!(split_frame_command(&Command::default(), 3), Command::default());
}

#[test]
fn sub_tick_frames_keep_one_shot_input_for_the_next_stepping_frame() {
    let mut input = Input::new();
    let mut clock = FrameClock::new(0.0);
    input.mouse_move(100.0, true);
    input.key_down("Space", false, true);
    input.key_down("Digit3", false, true);
    let mut cmds = Vec::new();
    clock.frame(4.0, false, || input.consume_command(1.0), |c| cmds.push(c));
    assert!(cmds.is_empty());
    clock.frame(20.0, false, || input.consume_command(1.0), |c| cmds.push(c));
    assert_eq!(cmds.len(), 1);
    assert!((cmds[0].turn - 0.25).abs() < 1e-9);
    assert!(cmds[0].use_);
    assert_eq!(cmds[0].select, Some(WeaponId::Lmg));
}

#[test]
fn a_click_in_a_zero_step_frame_reaches_the_next_stepping_frame_once() {
    let mut input = Input::new();
    let mut clock = FrameClock::new(0.0);
    input.mouse_down(0, true);
    input.mouse_up(0);
    let mut cmds = Vec::new();
    clock.frame(4.0, false, || input.consume_command(1.0), |c| cmds.push(c));
    assert!(cmds.is_empty());
    clock.frame(50.0, false, || input.consume_command(1.0), |c| cmds.push(c));
    let pressed: Vec<bool> = cmds.iter().map(|c| c.fire_pressed).collect();
    assert_eq!(pressed, [true, false, false]);
}

#[test]
fn the_first_frame_after_a_pause_carries_no_time() {
    let mut clock = FrameClock::new(0.0);
    let mut n = 0;
    clock.frame(1000.0, true, Command::default, |_| n += 1);
    clock.frame(2000.0, false, Command::default, |_| n += 1);
    assert_eq!(n, 0);
    clock.frame(2020.0, false, Command::default, |_| n += 1);
    assert_eq!(n, 1);
}

#[test]
fn fire_pressed_edges() {
    let mut input = Input::new();
    input.mouse_down(0, false);
    assert!(!input.consume_command(1.0).fire_pressed);
    input.mouse_down(0, true);
    input.mouse_up(0);
    let c = input.consume_command(1.0);
    assert!(c.fire_pressed && !c.fire);
    assert!(!input.consume_command(1.0).fire_pressed);
    input.mouse_down(2, true);
    assert!(!input.consume_command(1.0).fire_pressed);
    // A second click while fire is still held is a new press.
    input.mouse_down(0, true);
    let a = input.consume_command(1.0);
    assert!(a.fire && a.fire_pressed);
    input.mouse_up(0);
    input.mouse_down(0, true);
    let b = input.consume_command(1.0);
    assert!(b.fire && b.fire_pressed);
    let c = input.consume_command(1.0);
    assert!(c.fire && !c.fire_pressed);
    input.on_blur();
    let d = input.consume_command(1.0);
    assert!(!d.fire_pressed && !d.fire);
}

/// Dispatches each (timeStamp, deltaY) and consumes one command after it; returns the steps taken.
fn steps(events: &[(f64, f64)]) -> Vec<i8> {
    let mut input = Input::new();
    events
        .iter()
        .filter_map(|&(t, dy)| {
            input.wheel(dy, t, true);
            input.consume_command(1.0).cycle
        })
        .collect()
}

#[test]
fn wheel_cooldown() {
    assert_eq!(WHEEL_COOLDOWN_MS, 150.0);
    assert_eq!(command_from_input(&state(|s| s.wheel = 1), 1.0).cycle, Some(1));
    assert_eq!(command_from_input(&state(|s| s.wheel = -1), 1.0).cycle, Some(-1));
    assert_eq!(command_from_input(&state(|_| {}), 1.0).cycle, None);
    assert_eq!(steps(&[(1000.0, 4.0)]), [1]);
    assert_eq!(steps(&[(1000.0, -4.0)]), [-1]);
    assert_eq!(steps(&[(1000.0, 4.0), (3500.0, 4.0), (6000.0, -4.0)]), [1, 1, -1]);
    assert_eq!(steps(&[(1000.0, 4.0), (1380.0, 4.0), (1760.0, 4.0)]), [1, 1, 1]);
    assert_eq!(steps(&[(1000.0, 75.0), (1020.0, 376.0), (1040.0, 549.0), (1060.0, 609.0)]), [1]);
    assert_eq!(steps(&[(1000.0, 4.0), (1149.0, 4.0)]), [1]);
    assert_eq!(steps(&[(1000.0, 4.0), (1150.0, 4.0)]), [1, 1]);
    // The cooldown runs from the event that stepped, not from ignored ones.
    assert_eq!(steps(&[(1000.0, 4.0), (1100.0, 4.0), (1160.0, 4.0)]), [1, 1]);
    assert_eq!(steps(&[(1000.0, 4.0), (1100.0, -4.0)]), [1]);
}

#[test]
fn wheel_one_step_per_command_latest_direction_and_lock() {
    let mut input = Input::new();
    input.wheel(4.0, 0.0, true);
    input.wheel(-4.0, 200.0, true);
    assert_eq!(input.consume_command(1.0).cycle, Some(-1));
    assert_eq!(input.consume_command(1.0).cycle, None);
    // deltaY 0 does nothing and starts no cooldown.
    let mut input = Input::new();
    input.wheel(0.0, 0.0, true);
    assert_eq!(input.consume_command(1.0).cycle, None);
    input.wheel(1.0, 10.0, true);
    assert_eq!(input.consume_command(1.0).cycle, Some(1));
    // Unlocked events are ignored and start no cooldown.
    let mut input = Input::new();
    input.wheel(4.0, 0.0, false);
    assert_eq!(input.consume_command(1.0).cycle, None);
    assert_eq!(input.state.wheel, 0);
    input.wheel(4.0, 10.0, true);
    assert_eq!(input.consume_command(1.0).cycle, Some(1));
    // Blur clears a pending step and resets the cooldown.
    let mut input = Input::new();
    input.wheel(4.0, 0.0, true);
    input.on_blur();
    assert_eq!(input.consume_command(1.0).cycle, None);
    input.wheel(-4.0, 10.0, true);
    assert_eq!(input.consume_command(1.0).cycle, Some(-1));
}

#[test]
fn viewport() {
    assert_eq!(compute_viewport(1366.0, 768.0, 1.0), Viewport { css_w: 1280.0, css_h: 736.0, scale: 4.0 });
    assert_eq!(compute_viewport(2560.0, 1440.0, 1.0), Viewport { css_w: 2240.0, css_h: 1288.0, scale: 7.0 });
    assert_eq!(compute_viewport(800.0, 1200.0, 1.0), Viewport { css_w: 640.0, css_h: 368.0, scale: 2.0 });
    assert_eq!(compute_viewport(1440.0, 900.0, 2.0), Viewport { css_w: 1440.0, css_h: 828.0, scale: 9.0 });
    let v = compute_viewport(240.0, 300.0, 1.0);
    assert!((v.scale - 0.75).abs() < 1e-9 && (v.css_w - 240.0).abs() < 1e-9 && (v.css_h - 138.0).abs() < 1e-9);
}
