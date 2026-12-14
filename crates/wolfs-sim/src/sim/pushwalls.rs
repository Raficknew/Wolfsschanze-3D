//! Port of `src/sim/pushwalls.ts`.
use super::doors::is_tile_occupied;
use super::tuning::{PUSHWALL_DISTANCE, PUSHWALL_SPEED};
use super::World;
use crate::core::DT;
use crate::level::Tile;

/// True if the tile can receive a pushwall: empty floor with nobody standing in it.
pub fn is_tile_free_for_pushwall(world: &World, x: i32, y: i32) -> bool {
    world.grid.tile(x, y) == Tile::Empty && !is_tile_occupied(world, x, y)
}

/// Stops the block at a whole-tile `offset` and turns the tile it rests in into a solid pushwall tile.
fn finish(world: &mut World, i: usize, offset: i32) {
    let pw = &mut world.pushwalls[i];
    pw.offset = f64::from(offset);
    pw.active = false;
    pw.done = true;
    let (x, y) = (pw.x + pw.dx * offset, pw.y + pw.dy * offset);
    world.grid.set_tile(x, y, Tile::Pushwall);
}

pub fn update_pushwalls(world: &mut World) {
    for i in 0..world.pushwalls.len() {
        let pw = &world.pushwalls[i];
        if !pw.active {
            continue;
        }
        let next = pw.offset + PUSHWALL_SPEED * DT;
        let cur_tile = pw.offset.ceil() as i32;
        let next_tile = next.ceil() as i32;
        if next_tile > cur_tile && f64::from(next_tile) <= PUSHWALL_DISTANCE {
            // Block is about to start entering a new tile.
            let (x, y) = (pw.x + pw.dx * next_tile, pw.y + pw.dy * next_tile);
            if !is_tile_free_for_pushwall(world, x, y) {
                finish(world, i, cur_tile);
                continue;
            }
        }
        if next >= PUSHWALL_DISTANCE {
            finish(world, i, PUSHWALL_DISTANCE as i32);
        } else {
            world.pushwalls[i].offset = next;
        }
    }
}
