//! The event consumers that drive what the view shows, without drawing anything (ports of `MessageTracker`
//! (`render/messages.ts`), `HitConfirm` and `crosshairGap` (`render/crosshair.ts`), `FlashTracker`
//! (`render/lighting.ts`), `WinceTracker` and `portraitGaze` (`render/hud.ts`), `portraitStage` (`art/portrait.ts`)
//! and the death camera curve (`render/deathCam.ts`)). Feed each tick's drained events to every tracker; sample them
//! with the render time.

use std::f64::consts::PI;

use wolfs_sim::core::{Vec2, js_round};
use wolfs_sim::sim::tuning::weapon_stats;
use wolfs_sim::sim::{Actor, SimEvent, WeaponId};

use crate::ui::font::{SCREEN_W, VIEW_H};
use crate::ui::text::{LIFT_LOCKED, locked_text};

// ---- Messages ----------------------------------------------------------------------------------------------------

/// How long a message stays on screen, and the last part of that over which it fades out (render seconds).
pub const MESSAGE_SEC: f64 = 2.5;
pub const MESSAGE_FADE_SEC: f64 = 0.5;
/// Top row of the message text in the 320x184 layout.
pub const MESSAGE_Y: i32 = 24;

/// What the message line shows at a given time: its text and opacity 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MessageMark {
    pub text: &'static str,
    pub alpha: f64,
}

/// In-game messages: `Locked` shows the key the door needs, `ExitLocked` that the lift is locked. A new message
/// replaces the old one; the same one again restarts its timer.
#[derive(Clone, Debug)]
pub struct MessageTracker {
    text: Option<&'static str>,
    start: f64,
}

impl Default for MessageTracker {
    fn default() -> Self {
        Self { text: None, start: f64::NEG_INFINITY }
    }
}

impl MessageTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn track(&mut self, events: &[SimEvent], time_sec: f64) {
        for e in events {
            let text = match e {
                SimEvent::Locked { key } => locked_text(*key),
                SimEvent::ExitLocked => LIFT_LOCKED,
                _ => continue,
            };
            self.text = Some(text);
            self.start = time_sec;
        }
    }

    /// Shows `text` from render time `time_sec`, like a message from the sim (the dev cheats confirm with it).
    pub fn show(&mut self, text: &'static str, time_sec: f64) {
        self.text = Some(text);
        self.start = time_sec;
    }

    /// The message at render time `t`, or None.
    pub fn sample(&self, t: f64) -> Option<MessageMark> {
        let text = self.text?;
        let left = self.start + MESSAGE_SEC - t;
        if left <= 0.0 {
            return None;
        }
        Some(MessageMark { text, alpha: (left / MESSAGE_FADE_SEC).min(1.0) })
    }
}

// ---- Crosshair ---------------------------------------------------------------------------------------------------

/// The screen half-width spans this at distance 1 (the camera plane length).
pub const PLANE_LEN: f64 = 0.66;
/// Standing eye height in wall heights.
pub const EYE_Z: f64 = 0.5;
pub const CROSSHAIR_ARM: i32 = 3;
const MIN_GAP: i32 = 2;
/// How long a hit, and a kill, stays confirmed on the crosshair (render seconds).
pub const HIT_CONFIRM_SEC: f64 = 0.15;
pub const KILL_CONFIRM_SEC: f64 = 0.3;
/// Fraction of the confirm time shown at full strength before it fades out.
const HIT_HOLD: f64 = 0.5;

/// Pixels (320-wide layout) from the centre to the inner end of each arm: the weapon's half-spread projected on the
/// screen, so every shot lands inside the gap.
pub fn crosshair_gap(weapon: WeaponId) -> i32 {
    let spread = weapon_stats(weapon).spread_deg * (PI / 180.0);
    let px = js_round((libm::tan(spread / 2.0) * (f64::from(SCREEN_W) / 2.0)) / PLANE_LEN) as i32;
    px.max(MIN_GAP)
}

/// A hit or kill confirm fading out as `strength` goes 1 -> 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitMark {
    pub kill: bool,
    pub strength: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pending {
    Hit,
    Kill,
}

/// Render-side hit confirm. A hit on an enemy shows the mark for HIT_CONFIRM_SEC from the next sampled frame, a kill
/// (that enemy's death in the same batch) for KILL_CONFIRM_SEC. Every new hit re-flashes the mark at full strength; a
/// plain hit landing while a kill is still showing keeps the kill shape. Hits on the player never show.
#[derive(Clone, Debug)]
pub struct HitConfirm {
    pending: Option<Pending>,
    kill: bool,
    start: f64,
    end: f64,
}

impl Default for HitConfirm {
    fn default() -> Self {
        Self { pending: None, kill: false, start: f64::NEG_INFINITY, end: f64::NEG_INFINITY }
    }
}

impl HitConfirm {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn track(&mut self, events: &[SimEvent]) {
        for e in events {
            let SimEvent::Hit { target: Actor::Enemy(id), .. } = e else { continue };
            let killed = events.iter().any(|d| matches!(d, SimEvent::Death { enemy } if enemy == id));
            if killed {
                self.pending = Some(Pending::Kill);
            } else if self.pending.is_none() {
                self.pending = Some(Pending::Hit);
            }
        }
    }

    /// The mark at render time `t`, or None.
    pub fn sample(&mut self, t: f64) -> Option<HitMark> {
        if let Some(p) = self.pending.take() {
            let kill = p == Pending::Kill;
            let end = t + if kill { KILL_CONFIRM_SEC } else { HIT_CONFIRM_SEC };
            let showing_kill = self.kill && t < self.end;
            self.kill = kill || showing_kill;
            self.start = t;
            self.end = if showing_kill { self.end.max(end) } else { end };
        }
        if t < self.start || t >= self.end {
            return None;
        }
        let u = (t - self.start) / (self.end - self.start);
        Some(HitMark { kill: self.kill, strength: if u < HIT_HOLD { 1.0 } else { (1.0 - u) / (1.0 - HIT_HOLD) } })
    }
}

// ---- Muzzle flashes ----------------------------------------------------------------------------------------------

/// A short unshadowed light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DynLight {
    pub x: f64,
    pub y: f64,
    pub color: [f64; 3],
    pub intensity: f64,
    pub radius: f64,
}

const FLASH_TICKS: i64 = 3;
const FLASH_MAX: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Flash {
    pos: Vec2,
    start: i64,
}

/// Muzzle flashes: a short warm-white light per `Shot` event, alive FLASH_TICKS sim ticks, at most FLASH_MAX.
#[derive(Clone, Debug, Default)]
pub struct FlashTracker {
    flashes: Vec<Flash>,
}

impl FlashTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn track_flashes(&mut self, events: &[SimEvent], tick: i64) {
        for e in events {
            if let SimEvent::Shot { pos, .. } = e {
                self.flashes.push(Flash { pos: *pos, start: tick });
            }
        }
        self.flashes.retain(|f| tick - f.start < FLASH_TICKS);
        let n = self.flashes.len();
        if n > FLASH_MAX {
            self.flashes.drain(..n - FLASH_MAX);
        }
    }

    /// Lights alive at `tick` (newest win, at most FLASH_MAX).
    pub fn active_dyn_lights(&self, tick: i64) -> Vec<DynLight> {
        let mut res: Vec<DynLight> = self
            .flashes
            .iter()
            .filter(|f| tick - f.start >= 0 && tick - f.start < FLASH_TICKS)
            .map(|f| DynLight { x: f.pos.x, y: f.pos.y, color: [1.0, 0.9, 0.7], intensity: 3.0, radius: 4.0 })
            .collect();
        let n = res.len();
        if n > FLASH_MAX {
            res.drain(..n - FLASH_MAX);
        }
        res
    }
}

// ---- Portrait ----------------------------------------------------------------------------------------------------

/// Health below this shows in the warning colour.
pub const HEALTH_WARN: i32 = 25;
/// A hit on the player makes the portrait wince this long (render seconds).
pub const WINCE_SEC: f64 = 0.3;

/// A hit on the player starts WINCE_SEC of wincing; a new hit starts it again.
#[derive(Clone, Debug)]
pub struct WinceTracker {
    end: f64,
}

impl Default for WinceTracker {
    fn default() -> Self {
        Self { end: f64::NEG_INFINITY }
    }
}

impl WinceTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn track(&mut self, events: &[SimEvent], time_sec: f64) {
        for e in events {
            if matches!(e, SimEvent::Hit { target: Actor::Player, .. }) {
                self.end = time_sec + WINCE_SEC;
            }
        }
    }

    /// True while the wince shows at render time `t`.
    pub fn active(&self, t: f64) -> bool {
        t < self.end
    }
}

pub const PORTRAIT_STAGES: i32 = 5;
/// The last damage stage that still glances about (health 100-60).
pub const GAZE_MAX_STAGE: i32 = 1;

/// Damage stage of the portrait: 0 for 100-80 health ... 4 for 19-1.
pub fn portrait_stage(health: i32) -> i32 {
    (4 - (f64::from(health) / 20.0).floor() as i32).clamp(0, PORTRAIT_STAGES - 1)
}

/// Where the portrait looks: -1 screen-left, 0 ahead, 1 screen-right.
pub type Gaze = i8;

pub const GAZE_AHEAD_MIN_SEC: f64 = 1.5;
pub const GAZE_AHEAD_MAX_SEC: f64 = 3.0;
pub const GAZE_GLANCE_MIN_SEC: f64 = 0.4;
pub const GAZE_GLANCE_MAX_SEC: f64 = 0.8;
pub const GAZE_DOUBLE_EVERY: f64 = 4.0;
pub const GAZE_CYCLES: u32 = 32;

/// A number in [0, 1) from a cycle number and a salt: an integer mix, the same on every run.
fn gaze_hash(cycle: u32, salt: u32) -> f64 {
    let mut h = (cycle + 1).wrapping_mul(0x9e37_79b1) ^ (salt + 1).wrapping_mul(0x85eb_ca6b);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    f64::from(h ^ (h >> 15)) / 4_294_967_296.0
}

/// The glance schedule: where he looks until each `end` (seconds from the start of the loop).
pub fn gaze_schedule() -> Vec<(f64, Gaze)> {
    let mut out = Vec::new();
    let mut t = 0.0;
    let mut add = |len: f64, gaze: Gaze| {
        t += len;
        out.push((t, gaze));
    };
    let glance =
        |c: u32, salt: u32| GAZE_GLANCE_MIN_SEC + (GAZE_GLANCE_MAX_SEC - GAZE_GLANCE_MIN_SEC) * gaze_hash(c, salt);
    for c in 0..GAZE_CYCLES {
        add(GAZE_AHEAD_MIN_SEC + (GAZE_AHEAD_MAX_SEC - GAZE_AHEAD_MIN_SEC) * gaze_hash(c, 0), 0);
        let side: Gaze = if gaze_hash(c, 1) < 0.5 { -1 } else { 1 };
        add(glance(c, 2), side);
        if gaze_hash(c, 3) * GAZE_DOUBLE_EVERY < 1.0 {
            add(glance(c, 4), -side);
        }
    }
    out
}

thread_local! {
    static SCHEDULE: Vec<(f64, Gaze)> = gaze_schedule();
}

/// Where the portrait looks at render time `t`: mostly ahead, now and then a glance. A time that is no time looks
/// ahead.
pub fn portrait_gaze(t: f64) -> Gaze {
    if t.is_nan() || t < 0.0 || !t.is_finite() {
        return 0;
    }
    SCHEDULE.with(|s| {
        let loop_sec = s.last().map_or(1.0, |l| l.0);
        let u = t % loop_sec;
        s.iter().find(|seg| u < seg.0).map_or(0, |seg| seg.1)
    })
}

// ---- Death camera ------------------------------------------------------------------------------------------------

/// Length of the fall, seconds: eye height and roll ease in.
pub const DEATH_FALL_SEC: f64 = 0.8;
/// Eye height at the end of the fall, in wall heights.
pub const DEATH_EYE_Z: f64 = 0.06;
/// Roll at the end of the fall, radians, clockwise on screen.
pub const DEATH_ROLL: f64 = PI / 2.0;
/// The weapon has slid out of the view by this time.
pub const DEATH_WEAPON_SEC: f64 = DEATH_FALL_SEC / 2.0;
/// After the fall the view fades over this many seconds...
pub const DEATH_DARK_SEC: f64 = 1.0;
/// ...to this fraction of its brightness.
pub const DEATH_DARK_LEVEL: f64 = 0.2;
/// The death text shows, and the any-key guard starts, this long after the death.
pub const DEATH_TEXT_SEC: f64 = DEATH_FALL_SEC + DEATH_DARK_SEC;

/// The pose of the death camera at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeathCam {
    /// Eye height in wall heights: EYE_Z down to DEATH_EYE_Z.
    pub z: f64,
    /// Roll in radians, clockwise on screen: 0 up to DEATH_ROLL.
    pub roll: f64,
    /// Share of the weapon's height it has slid down: 0 in hand, 1 gone.
    pub weapon_drop: f64,
    /// Share of the view's brightness taken away: 0 up to 1 - DEATH_DARK_LEVEL.
    pub dark: f64,
    pub text_visible: bool,
}

fn clamp01(v: f64) -> f64 {
    v.clamp(0.0, 1.0)
}

/// The death camera `t` render seconds after the death was seen.
pub fn death_cam(t: f64) -> DeathCam {
    let fall = clamp01(t / DEATH_FALL_SEC);
    let p = fall * fall;
    let w = clamp01(t / DEATH_WEAPON_SEC);
    let d = clamp01((t - DEATH_FALL_SEC) / DEATH_DARK_SEC);
    DeathCam {
        z: EYE_Z * (1.0 - p) + DEATH_EYE_Z * p,
        roll: DEATH_ROLL * p,
        weapon_drop: w * w,
        dark: (1.0 - DEATH_DARK_LEVEL) * d,
        text_visible: t >= DEATH_TEXT_SEC,
    }
}

/// Zoom that leaves no empty corner when a `w` x `h` view is rotated by `angle`.
pub fn roll_zoom(angle: f64, w: f64, h: f64) -> f64 {
    let c = libm::cos(angle).abs();
    let s = libm::sin(angle).abs();
    ((w * c + h * s) / w).max((w * s + h * c) / h)
}

/// `roll_zoom` for the 320 x 160 view.
pub fn roll_zoom_view(angle: f64) -> f64 {
    roll_zoom(angle, f64::from(SCREEN_W), f64::from(VIEW_H))
}
