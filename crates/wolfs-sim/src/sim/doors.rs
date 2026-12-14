//! Port of `src/sim/doors.ts`.
use super::World;

/// Index into `world.doors` of the door at (x, y).
pub fn door_at(world: &World, x: i32, y: i32) -> Option<usize> {
    let _ = (world, x, y);
    todo!()
}
pub fn is_tile_occupied(world: &World, tx: i32, ty: i32) -> bool {
    let _ = (world, tx, ty);
    todo!()
}
pub fn is_passable(world: &World, x: i32, y: i32) -> bool {
    let _ = (world, x, y);
    todo!()
}
/// Opens door `di` (index into `world.doors`) for whoever uses it.
pub fn open_door(world: &mut World, di: usize) {
    let _ = (world, di);
    todo!()
}
pub fn update_doors(world: &mut World) {
    let _ = world;
    todo!()
}
