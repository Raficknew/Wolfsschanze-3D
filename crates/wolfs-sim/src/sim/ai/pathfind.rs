//! Port of `src/sim/ai/pathfind.ts` (solid decor tiles live in ParsedLevel::solid_decor).
use crate::core::Vec2;
use crate::sim::World;

pub fn is_decor_only_tile(world: &World, x: i32, y: i32) -> bool {
    let _ = (world, x, y);
    todo!()
}
pub fn is_walkable(world: &World, x: i32, y: i32) -> bool {
    let _ = (world, x, y);
    todo!()
}
/// A* from the tile of `from` to the tile of `to`. `avoid` is a tile treated as a wall (except as the start);
/// `filter` rejects tiles (the goal included).
pub fn find_path(
    world: &World,
    from: Vec2,
    to: Vec2,
    max_nodes: usize,
    avoid: Option<(i32, i32)>,
    filter: Option<&dyn Fn(i32, i32) -> bool>,
) -> Option<Vec<Vec2>> {
    let _ = (world, from, to, max_nodes, avoid, filter);
    todo!()
}
