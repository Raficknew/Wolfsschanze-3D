//! Port of `src/sim/enemy.ts`.
use super::tuning::enemy_health;
use super::{ActorKind, AiState, Enemy, Home};
use crate::core::Vec2;

/// `last_shot_tick` and `death_tick` before the event: far enough back that no animation is running.
pub const NEVER_SHOT: i64 = -1_000_000_000;

/// A fresh enemy at full health; used by create_world and by a boss releasing dogs.
pub fn new_enemy(id: usize, kind: ActorKind, x: f64, y: f64, angle: f64, state: AiState, patrol: Vec<Vec2>) -> Enemy {
    let home = Home { pos: Vec2::new(x, y), angle, patrol: patrol.clone() };
    Enemy {
        id,
        kind,
        pos: Vec2::new(x, y),
        angle,
        health: enemy_health(kind),
        state,
        state_time: 0.0,
        patrol,
        patrol_idx: 0,
        patrol_dir: 1,
        path: Vec::new(),
        last_seen: None,
        reaction: 0.0,
        cooldown: 0.0,
        shots: 0,
        partner: None,
        boss_id: None,
        repath: 0.0,
        blocked: 0.0,
        blocked_by: None,
        give_way: 0.0,
        stall: 0.0,
        walk: 0.0,
        moved: false,
        last_shot_tick: NEVER_SHOT,
        death_tick: NEVER_SHOT,
        run_to: None,
        wander: None,
        pause: 0.0,
        home,
        return_home: false,
        yields: 0,
        owner: None,
        boss: None,
        order: None,
    }
}
