//! Port of `src/sim/ai/combat.ts`.
use crate::sim::{Enemy, World};

pub fn hit_chance(dist: f64, player_moving: bool) -> f64 {
    let _ = (dist, player_moving);
    todo!()
}
pub fn damage_player(world: &mut World, dmg: i32) {
    let _ = (world, dmg);
    todo!()
}
pub fn damage_enemy(world: &mut World, id: usize, dmg: i32) {
    let _ = (world, id, dmg);
    todo!()
}
pub fn enemy_attack(world: &mut World, ei: usize) {
    let _ = (world, ei);
    todo!()
}
pub fn attack_ready(e: &Enemy) -> bool {
    let _ = e;
    todo!()
}
pub fn try_start_attack(world: &mut World, ei: usize) -> bool {
    let _ = (world, ei);
    todo!()
}
pub fn update_attack(world: &mut World, ei: usize) {
    let _ = (world, ei);
    todo!()
}
pub fn dog_bite(world: &mut World, ei: usize) {
    let _ = (world, ei);
    todo!()
}
pub fn update_pain(world: &mut World, ei: usize) {
    let _ = (world, ei);
    todo!()
}
