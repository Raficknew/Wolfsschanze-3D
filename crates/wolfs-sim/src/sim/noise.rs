//! Port of `src/sim/noise.ts`.
use super::World;
use crate::core::Vec2;

/// Ids (in id order) of the living enemies that hear a noise at `at`.
pub fn propagate_noise(world: &World, at: Vec2, max_dist: i32) -> Vec<usize> {
    let _ = (world, at, max_dist);
    todo!()
}
/// Processes the player firearm shots among `world.events[from..]`.
pub fn hear_player_shots(world: &mut World, from: usize) {
    let _ = (world, from);
    todo!()
}
