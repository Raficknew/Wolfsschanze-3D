//! Port of `src/sim/use.ts`.
use super::alarm::switch_alarm_off;
use super::doors::{door_at, open_door};
use super::pushwalls::is_tile_free_for_pushwall;
use super::tuning::USE_RANGE;
use super::{ActorKind, AiState, DoorState, KeyKind, Lock, SimEvent, Status, World};
use crate::core::{cos, fl, js_sign, sin};
use crate::level::Tile;

/// First non-empty tile the ray from the player centre enters within USE_RANGE (start tile excluded).
fn find_target(world: &World) -> Option<(i32, i32)> {
    let pos = world.player.pos;
    let dx = cos(world.player.angle);
    let dy = sin(world.player.angle);
    let mut tx = fl(pos.x);
    let mut ty = fl(pos.y);
    let step_x = if dx > 0.0 { 1 } else { -1 };
    let step_y = if dy > 0.0 { 1 } else { -1 };
    let delta_x = if dx == 0.0 { f64::INFINITY } else { (1.0 / dx).abs() };
    let delta_y = if dy == 0.0 { f64::INFINITY } else { (1.0 / dy).abs() };
    let mut t_max_x =
        if dx == 0.0 { f64::INFINITY } else { (if dx > 0.0 { f64::from(tx) + 1.0 - pos.x } else { pos.x - f64::from(tx) }) * delta_x };
    let mut t_max_y =
        if dy == 0.0 { f64::INFINITY } else { (if dy > 0.0 { f64::from(ty) + 1.0 - pos.y } else { pos.y - f64::from(ty) }) * delta_y };
    loop {
        let dist;
        if t_max_x < t_max_y {
            dist = t_max_x;
            tx += step_x;
            t_max_x += delta_x;
        } else {
            dist = t_max_y;
            ty += step_y;
            t_max_y += delta_y;
        }
        if dist > USE_RANGE {
            return None;
        }
        if world.grid.tile(tx, ty) != Tile::Empty {
            return Some((tx, ty));
        }
    }
}

/// Handles the `use` command: opens doors, pushes secret walls, switches the alarm off, calls the elevator. Only
/// while playing. The elevator is locked (one `exitLocked`) while a boss is alive.
pub fn try_use(world: &mut World) {
    // A player killed earlier this tick can no longer use anything, the elevator included.
    if world.status != Status::Playing {
        return;
    }
    let Some((x, y)) = find_target(world) else { return };
    let tile = world.grid.tile(x, y);

    if tile.is_door() {
        let Some(di) = door_at(world, x, y) else { return };
        let d = &world.doors[di];
        let key = match d.lock {
            Lock::None => None,
            Lock::Brass => Some((KeyKind::Brass, world.player.keys.brass)),
            Lock::Iron => Some((KeyKind::Iron, world.player.keys.iron)),
        };
        if d.state == DoorState::Closed
            && let Some((kind, owned)) = key
            && !owned
        {
            world.events.push(SimEvent::Locked { key: kind });
            return;
        }
        open_door(world, di);
        return;
    }

    if tile == Tile::Pushwall {
        let Some(pi) = world.pushwalls.iter().position(|p| p.x == x && p.y == y && !p.active && !p.done) else {
            return;
        };
        let vx = f64::from(x) + 0.5 - world.player.pos.x;
        let vy = f64::from(y) + 0.5 - world.player.pos.y;
        let (dx, dy) = if vx.abs() >= vy.abs() { (js_sign(vx) as i32, 0) } else { (0, js_sign(vy) as i32) };
        if !is_tile_free_for_pushwall(world, x + dx, y + dy) {
            return;
        }
        let pw = &mut world.pushwalls[pi];
        pw.dx = dx;
        pw.dy = dy;
        pw.active = true;
        world.grid.set_tile(x, y, Tile::Empty);
        world.stats.secrets += 1;
        world.events.push(SimEvent::Pushwall { x, y });
        return;
    }

    if tile == Tile::AlarmSwitch {
        switch_alarm_off(world);
        return;
    }

    if tile == Tile::Elevator {
        if world.enemies.iter().any(|e| e.kind == ActorKind::Boss && e.state != AiState::Dead) {
            world.events.push(SimEvent::ExitLocked);
            return;
        }
        world.status = Status::Complete;
        world.events.push(SimEvent::LevelComplete);
    }
}
