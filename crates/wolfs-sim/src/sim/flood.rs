//! Port of `src/sim/flood.ts`.
use super::World;
use crate::core::Vec2;

/// 4-neighbour BFS from the tile of `from`; step count per tile row-major, -1 where not reached.
pub fn flood(world: &World, from: Vec2, max_steps: i32, open: impl FnMut(i32, i32) -> bool) -> Vec<i16> {
    let _ = (world, from, max_steps, open);
    todo!("port flood")
}
