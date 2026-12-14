//! Port of `src/sim/enemy.ts`.
use super::{ActorKind, AiState, Enemy};
use crate::core::Vec2;

/// `last_shot_tick` and `death_tick` before the event: far enough back that no animation is running.
pub const NEVER_SHOT: i64 = -1_000_000_000;

pub fn new_enemy(id: usize, kind: ActorKind, x: f64, y: f64, angle: f64, state: AiState, patrol: Vec<Vec2>) -> Enemy {
    let _ = (id, kind, x, y, angle, state, patrol);
    todo!()
}
