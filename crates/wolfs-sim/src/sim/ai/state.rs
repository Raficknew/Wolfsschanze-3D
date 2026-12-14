//! Port of `src/sim/ai/state.ts`.
use crate::core::Vec2;
use crate::sim::{AiState, Enemy, World};

/// alerted, chase, search, attack, pain.
pub fn is_fighting_state(s: AiState) -> bool {
    let _ = s;
    todo!()
}
pub fn set_state(e: &mut Enemy, s: AiState) {
    let _ = (e, s);
    todo!()
}
pub fn is_on_duty(e: &Enemy) -> bool {
    let _ = e;
    todo!()
}
pub fn activate_boss(world: &mut World, ei: usize) {
    let _ = (world, ei);
    todo!()
}
pub fn start_chase(e: &mut Enemy) {
    let _ = e;
    todo!()
}
/// `at` defaults to the player position.
pub fn become_alerted(world: &mut World, ei: usize, at: Option<Vec2>) {
    let _ = (world, ei, at);
    todo!()
}
