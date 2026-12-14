//! Port of `src/sim/movement.ts`.
use super::actor_collision::Blocker;
use super::{Command, World};

pub fn is_blocked_tile(world: &World, tx: i32, ty: i32) -> bool {
    let _ = (world, tx, ty);
    todo!()
}
pub fn move_player_by(world: &mut World, dx: f64, dy: f64) {
    let _ = (world, dx, dy);
    todo!()
}
/// Moves enemy `ei`; returns the first actor that shortened the move.
pub fn move_enemy_by(world: &mut World, ei: usize, dx: f64, dy: f64) -> Option<Blocker> {
    let _ = (world, ei, dx, dy);
    todo!()
}
pub fn move_player(world: &mut World, cmd: &Command) {
    let _ = (world, cmd);
    todo!()
}
