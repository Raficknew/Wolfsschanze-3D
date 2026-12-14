//! Input state and the command built from it (the pure part of `src/platform/input.ts`). The web crate feeds browser
//! events in; the game consumes one command on the first sim step of a frame.

use std::collections::BTreeSet;

use wolfs_sim::sim::{Command, WeaponId};

const TURN_PER_PIXEL: f64 = 0.0025;

/// Wheel events within this many ms of the one that last stepped are ignored, so a flick is one step.
pub const WHEEL_COOLDOWN_MS: f64 = 150.0;

fn weapon_key(code: &str) -> Option<WeaponId> {
    Some(match code {
        "Digit1" => WeaponId::Knife,
        "Digit2" => WeaponId::Pistol,
        "Digit3" => WeaponId::Lmg,
        "Digit4" => WeaponId::Hmg,
        _ => return None,
    })
}

/// Keys the game handles (and so keeps from the page while locked; Space always, so the page never scrolls).
pub fn is_handled_key(code: &str) -> bool {
    matches!(code, "KeyW" | "KeyA" | "KeyS" | "KeyD" | "Space") || weapon_key(code).is_some()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct InputState {
    /// KeyboardEvent.code values currently held.
    pub held: BTreeSet<String>,
    /// Accumulated pointer-lock movementX since the last consume.
    pub mouse_dx: f64,
    /// Left button held.
    pub fire: bool,
    /// Edge-triggered: set by every pointer-locked left mousedown, cleared on consume.
    pub fire_pressed: bool,
    /// Edge-triggered: set by a non-repeat Space keydown, cleared on consume.
    pub use_pressed: bool,
    pub select: Option<WeaponId>,
    /// Pending wheel step: 1 next weapon, -1 previous, 0 none.
    pub wheel: i8,
}

/// The command for the current input state.
pub fn command_from_input(s: &InputState, sensitivity: f64) -> Command {
    let axis = |pos: &str, neg: &str| i8::from(s.held.contains(pos)) - i8::from(s.held.contains(neg));
    Command {
        forward: axis("KeyW", "KeyS"),
        strafe: axis("KeyD", "KeyA"),
        turn: s.mouse_dx * sensitivity * TURN_PER_PIXEL,
        fire: s.fire,
        fire_pressed: s.fire_pressed,
        use_: s.use_pressed,
        select: s.select,
        cycle: (s.wheel != 0).then_some(s.wheel),
        tactics: Vec::new(),
    }
}

/// Input as browser events change it. `locked` is whether the pointer is locked to the game canvas at the event.
#[derive(Clone, Debug, Default)]
pub struct Input {
    pub state: InputState,
    /// timeStamp of the wheel event that last stepped; None after blur.
    last_wheel_step: Option<f64>,
}

/// What the page should do with a keydown besides the game's own handling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyOutcome {
    pub prevent_default: bool,
}

impl Input {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn key_down(&mut self, code: &str, repeat: bool, locked: bool) -> KeyOutcome {
        if !is_handled_key(code) {
            return KeyOutcome { prevent_default: false };
        }
        let prevent_default = locked || code == "Space";
        if code == "Space" {
            if !repeat {
                self.state.use_pressed = true;
            }
            return KeyOutcome { prevent_default };
        }
        if let Some(w) = weapon_key(code) {
            if !repeat {
                self.state.select = Some(w);
            }
            return KeyOutcome { prevent_default };
        }
        self.state.held.insert(code.to_string());
        KeyOutcome { prevent_default }
    }

    pub fn key_up(&mut self, code: &str) {
        self.state.held.remove(code);
    }

    pub fn mouse_move(&mut self, movement_x: f64, locked: bool) {
        if locked {
            self.state.mouse_dx += movement_x;
        }
    }

    pub fn mouse_down(&mut self, button: i16, locked: bool) {
        if button == 0 && locked {
            self.state.fire = true;
            self.state.fire_pressed = true;
        }
    }

    pub fn mouse_up(&mut self, button: i16) {
        if button == 0 {
            self.state.fire = false;
        }
    }

    /// A wheel event with `delta_y` at `time_stamp` (Event.timeStamp, ms).
    pub fn wheel(&mut self, delta_y: f64, time_stamp: f64, locked: bool) {
        // 0 (and NaN) is no step.
        if !locked || delta_y == 0.0 || delta_y.is_nan() {
            return;
        }
        if let Some(last) = self.last_wheel_step
            && time_stamp - last < WHEEL_COOLDOWN_MS
        {
            return;
        }
        self.last_wheel_step = Some(time_stamp);
        self.state.wheel = if delta_y > 0.0 { 1 } else { -1 };
    }

    /// Drops everything held or pending (window blur, play starting or stopping).
    pub fn on_blur(&mut self) {
        self.state = InputState::default();
        self.last_wheel_step = None;
    }

    /// The command for this frame; clears the edge-triggered parts.
    pub fn consume_command(&mut self, sensitivity: f64) -> Command {
        let cmd = command_from_input(&self.state, sensitivity);
        self.state.mouse_dx = 0.0;
        self.state.fire_pressed = false;
        self.state.use_pressed = false;
        self.state.select = None;
        self.state.wheel = 0;
        cmd
    }
}
