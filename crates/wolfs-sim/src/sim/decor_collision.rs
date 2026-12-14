//! Port of `src/sim/decorCollision.ts` (the per-level index lives in ParsedLevel::decor_index).
use super::World;
use super::actor_collision::Axis;
use crate::core::Vec2;

pub fn clamp_against_decor(world: &World, pos: Vec2, r: f64, axis: Axis, to: f64) -> f64 {
    let _ = (world, pos, r, axis, to);
    todo!()
}
