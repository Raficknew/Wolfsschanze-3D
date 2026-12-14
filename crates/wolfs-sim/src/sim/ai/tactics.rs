//! Port of `src/sim/ai/tactics.ts`.
use crate::core::Vec2;
use crate::sim::{Enemy, SquadAdvice, World};

/// An alert pair is one squad named after its lower id; a lone enemy is its own.
pub fn squad_of(e: &Enemy) -> usize {
    let _ = e;
    todo!()
}
/// Ids of the squads with at least one living member in a fight, ascending.
pub fn squads(world: &World) -> Vec<usize> {
    let _ = world;
    todo!()
}
pub fn apply_advice(world: &mut World, advice: &[SquadAdvice]) {
    let _ = (world, advice);
    todo!()
}
pub fn expire_order(world: &mut World, ei: usize) {
    let _ = (world, ei);
    todo!()
}
pub fn chase_hold_dist(e: &Enemy) -> f64 {
    let _ = e;
    todo!()
}
pub fn fall_back_target(world: &World, ei: usize) -> Option<Vec2> {
    let _ = (world, ei);
    todo!()
}
pub fn flank_target(world: &World, ei: usize, last_seen: Vec2) -> Option<Vec2> {
    let _ = (world, ei, last_seen);
    todo!()
}
/// The ambush spot and the door tile centre it faces.
pub fn ambush_spot(world: &World, ei: usize) -> Option<(Vec2, Vec2)> {
    let _ = (world, ei);
    todo!()
}
