//! Port of `src/sim/doors.ts`.
use super::tuning::{DOOR_HOLD, DOOR_PASSABLE_OPEN, DOOR_SPEED, ENEMY_RADIUS, PLAYER_RADIUS};
use super::{AiState, DoorState, SimEvent, World};
use crate::core::DT;
use crate::level::Tile;

/// Index into `world.doors` of the door at (x, y).
pub fn door_at(world: &World, x: i32, y: i32) -> Option<usize> {
    world.doors.iter().position(|d| d.x == x && d.y == y)
}

/// True if the player's square body (half-size PLAYER_RADIUS) strictly overlaps the tile, or a living enemy's
/// circle (ENEMY_RADIUS) overlaps it. Shared by doors (never close on someone) and pushwalls (never crush).
pub fn is_tile_occupied(world: &World, tx: i32, ty: i32) -> bool {
    let p = world.player.pos;
    let (txf, tyf) = (f64::from(tx), f64::from(ty));
    if (p.x - (txf + 0.5)).abs() < 0.5 + PLAYER_RADIUS && (p.y - (tyf + 0.5)).abs() < 0.5 + PLAYER_RADIUS {
        return true;
    }
    for e in &world.enemies {
        if e.state == AiState::Dead {
            continue;
        }
        let nx = e.pos.x.max(txf).min(txf + 1.0);
        let ny = e.pos.y.max(tyf).min(tyf + 1.0);
        let dx = e.pos.x - nx;
        let dy = e.pos.y - ny;
        if dx * dx + dy * dy < ENEMY_RADIUS * ENEMY_RADIUS {
            return true;
        }
    }
    false
}

/// Tile-level passability: empty floor not covered by a moving pushwall, or a sufficiently open door.
pub fn is_passable(world: &World, x: i32, y: i32) -> bool {
    let tile = world.grid.tile(x, y);
    if tile == Tile::Empty {
        for pw in &world.pushwalls {
            if !pw.active {
                continue;
            }
            let lo = pw.offset.floor() as i32;
            let hi = pw.offset.ceil() as i32;
            if (pw.x + pw.dx * lo == x && pw.y + pw.dy * lo == y) || (pw.x + pw.dx * hi == x && pw.y + pw.dy * hi == y) {
                return false;
            }
        }
        return true;
    }
    if tile.is_door() {
        return door_at(world, x, y).is_some_and(|i| world.doors[i].open >= DOOR_PASSABLE_OPEN);
    }
    false
}

/// Opens door `di` (index into `world.doors`) for whoever uses it: a closed door starts opening and emits `door`,
/// a closing door reopens, an open door restarts its hold time. Lock checks are the caller's job.
pub fn open_door(world: &mut World, di: usize) {
    let d = &mut world.doors[di];
    match d.state {
        DoorState::Closed => {
            d.state = DoorState::Opening;
            let (x, y) = (d.x, d.y);
            world.events.push(SimEvent::Door { x, y, open: true });
        }
        DoorState::Closing => d.state = DoorState::Opening,
        DoorState::Open => d.timer = DOOR_HOLD,
        DoorState::Opening => {}
    }
}

pub fn update_doors(world: &mut World) {
    for i in 0..world.doors.len() {
        match world.doors[i].state {
            DoorState::Closed => {}
            DoorState::Opening => {
                let d = &mut world.doors[i];
                d.open += DOOR_SPEED * DT;
                if d.open >= 1.0 {
                    d.open = 1.0;
                    d.state = DoorState::Open;
                    d.timer = DOOR_HOLD;
                }
            }
            DoorState::Open => {
                world.doors[i].timer -= DT;
                let (x, y) = (world.doors[i].x, world.doors[i].y);
                if world.doors[i].timer <= 0.0 && !is_tile_occupied(world, x, y) {
                    world.doors[i].state = DoorState::Closing;
                    world.events.push(SimEvent::Door { x, y, open: false });
                }
            }
            DoorState::Closing => {
                let (x, y) = (world.doors[i].x, world.doors[i].y);
                if is_tile_occupied(world, x, y) {
                    world.doors[i].state = DoorState::Opening;
                    continue;
                }
                let d = &mut world.doors[i];
                d.open -= DOOR_SPEED * DT;
                if d.open <= 0.0 {
                    d.open = 0.0;
                    d.state = DoorState::Closed;
                }
            }
        }
    }
}
