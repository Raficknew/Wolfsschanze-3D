//! All simulation numbers. Distances in tiles, speeds in tiles per second (port of `src/sim/tuning.ts`).

use super::types::{ActorKind, WeaponId};
use crate::level::EnemyKind;

pub const PLAYER_SPEED: f64 = 3.0;
pub const PLAYER_RADIUS: f64 = 0.25;
/// Door tiles with `open` at or above this value no longer block the player.
pub const DOOR_PASSABLE_OPEN: f64 = 0.9;
/// Largest distance (tiles) moved in a single collision sub-step.
pub const MAX_SUBSTEP: f64 = 0.2;

pub fn enemy_health(k: ActorKind) -> i32 {
    match k {
        ActorKind::Guard => 25,
        ActorKind::Soldier => 45,
        ActorKind::Dog => 15,
        ActorKind::Boss => 400,
    }
}

/// Door opening/closing speed in fraction per second (fully open in 0.5 s).
pub const DOOR_SPEED: f64 = 1.0 / 0.5;
/// Seconds a door stays fully open before it tries to close.
pub const DOOR_HOLD: f64 = 4.0;
pub const PUSHWALL_SPEED: f64 = 1.0;
pub const PUSHWALL_DISTANCE: f64 = 2.0;
/// Maximum distance from the player centre at which `use` reaches a tile.
pub const USE_RANGE: f64 = 1.0;
pub const ENEMY_RADIUS: f64 = 0.3;

/// Shared ammo pool cap.
pub const AMMO_MAX: i32 = 99;

/// Player weapon stats: `cooldown` s, `ammo` per shot, `dmg` inclusive, `spread_deg` full cone, `range` tiles.
#[derive(Clone, Copy, Debug)]
pub struct WeaponStats {
    pub cooldown: f64,
    pub auto: bool,
    pub ammo: i32,
    pub dmg: (i32, i32),
    pub spread_deg: f64,
    pub range: f64,
    pub silent: bool,
}

pub fn weapon_stats(w: WeaponId) -> WeaponStats {
    match w {
        WeaponId::Knife => WeaponStats { cooldown: 0.3, auto: false, ammo: 0, dmg: (10, 18), spread_deg: 0.0, range: 1.0, silent: true },
        WeaponId::Pistol => WeaponStats { cooldown: 0.25, auto: false, ammo: 1, dmg: (12, 20), spread_deg: 1.5, range: 40.0, silent: false },
        WeaponId::Lmg => WeaponStats { cooldown: 1.0 / 8.0, auto: true, ammo: 1, dmg: (10, 16), spread_deg: 3.0, range: 40.0, silent: false },
        WeaponId::Hmg => WeaponStats { cooldown: 1.0 / 14.0, auto: true, ammo: 1, dmg: (10, 16), spread_deg: 4.5, range: 40.0, silent: false },
    }
}

/// Damage multiplier is 1 - min(DAMAGE_FALLOFF_MAX, d / DAMAGE_FALLOFF_DIST).
pub const DAMAGE_FALLOFF_DIST: f64 = 20.0;
pub const DAMAGE_FALLOFF_MAX: f64 = 0.5;
/// A shot breaks a lamp when the ray passes within this many tiles of the lamp centre.
pub const LAMP_HIT_RADIUS: f64 = 0.08;

pub fn enemy_speed(k: ActorKind) -> f64 {
    match k {
        ActorKind::Guard | ActorKind::Soldier => 1.6,
        ActorKind::Boss => 1.4,
        ActorKind::Dog => 4.5,
    }
}

/// Half-width of the enemy view cone: 60 degrees in radians.
pub const VIEW_HALF_ANGLE: f64 = 60.0 * std::f64::consts::PI / 180.0;
pub const VIEW_RANGE: f64 = 20.0;
/// Seconds between first sight and the chase, drawn from [min, max).
pub const REACTION: (f64, f64) = (0.4, 0.8);
pub const REPATH_INTERVAL: f64 = 0.5;
pub const PARTNER_DIST: f64 = 2.0;
pub const MAX_PATH_NODES: usize = 2000;
pub const SEARCH_TIME: f64 = 4.0;
pub const SEARCH_TURN_SPEED: f64 = 2.0 * std::f64::consts::PI / SEARCH_TIME;
pub const CHASE_HOLD_DIST: f64 = 1.5;
pub const BLOCKED_REPATH_TIME: f64 = 1.0;
pub const GIVE_WAY_TIME: f64 = 0.5;
pub const RETURN_MAX_GIVE_WAYS: u32 = 2;

pub const ENEMY_ATTACK_RANGE: f64 = 10.0;
pub const AIM_TIME: f64 = 0.3;
pub const GUARD_COOLDOWN: (f64, f64) = (1.0, 1.6);
pub const SOLDIER_BURST_SHOTS: u32 = 3;
pub const SOLDIER_BURST_GAP: f64 = 0.12;
pub const SOLDIER_BURST_EVERY: f64 = 1.8;

/// Damage one enemy shot or bite does to the player, inclusive.
pub fn enemy_damage(k: EnemyKind) -> (i32, i32) {
    match k {
        EnemyKind::Guard => (4, 10),
        EnemyKind::Soldier => (3, 8),
        EnemyKind::Dog => (5, 9),
    }
}

pub const HIT_CHANCE_BASE: f64 = 0.85;
pub const HIT_CHANCE_PER_TILE: f64 = 0.04;
pub const HIT_CHANCE_MOVING: f64 = 0.15;
pub const HIT_CHANCE_MIN: f64 = 0.15;
pub const HIT_CHANCE_MAX: f64 = 0.85;
pub const DOG_MELEE_RANGE: f64 = 0.9;
pub const DOG_BITE_COOLDOWN: f64 = 0.8;
pub const PAIN_CHANCE: f64 = 0.5;
pub const PAIN_TIME: f64 = 0.25;
pub const ENEMY_AMMO_DROP: i32 = 4;

pub const BOSS_PISTOL_COOLDOWN: f64 = 0.6;
pub const BOSS_PISTOL_DMG: (i32, i32) = (6, 12);
pub const BOSS_DOG_INTERVAL: f64 = 12.0;
pub const BOSS_DOGS_ALIVE: usize = 2;
pub const BOSS_DOGS_TOTAL: u32 = 6;

pub const NOISE_MAX_DIST: i32 = 20;
pub const ALARM_SWITCH_MAX_PATH: f64 = 12.0;
pub const ENEMY_SWITCH_REACH: f64 = 1.2;
pub const ALARM_TOUCH_DIST: f64 = ENEMY_RADIUS + 0.05;
pub const ALARM_TOUCH_REACH: f64 = 0.45;
pub const BURST_SHOTS: f64 = 6.0;
pub const BURST_WINDOW: f64 = 3.0;

/// Shots of one firearm within BURST_WINDOW that make a burst (owner-tuned; pistol must stay BURST_SHOTS).
pub fn burst_threshold(w: WeaponId) -> f64 {
    match w {
        WeaponId::Knife | WeaponId::Pistol => 6.0,
        WeaponId::Lmg => 16.0,
        WeaponId::Hmg => 24.0,
    }
}

pub const ALARM_SEARCH_RADIUS: i32 = 8;
pub const SEARCH_PAUSE: (f64, f64) = (0.5, 1.5);

pub const PICKUP_RADIUS: f64 = 0.5;
pub const HEALTH_MAX: i32 = 100;
pub const MEDKIT_HEAL: i32 = 25;
pub const RATION_HEAL: i32 = 10;
pub const AMMO_PICKUP: i32 = 8;
pub const WEAPON_PICKUP_AMMO: i32 = 10;

pub const ORDER_TTL: f64 = 6.0;
/// Chase hold distance factor per order aggression (cautious, normal, reckless).
pub const AGGR_HOLD: [f64; 3] = [1.6, 1.0, 0.6];
pub const FLANK_DIST: (f64, f64) = (2.0, 5.0);
pub const FLANK_FLOOD_MARGIN: f64 = 2.0;
pub const AMBUSH_DOOR_STEPS: i32 = 8;
pub const AMBUSH_WAIT_DIST: i32 = 2;
