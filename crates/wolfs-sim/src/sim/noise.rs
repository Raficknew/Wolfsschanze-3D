//! Port of `src/sim/noise.ts`.
use super::ai::perception::can_see;
use super::ai::state::{activate_boss, become_alerted, is_on_duty};
use super::doors::{door_at, is_passable};
use super::flood::flood;
use super::tuning::{BURST_SHOTS, NOISE_MAX_DIST, burst_threshold};
use super::{Actor, ActorKind, AiState, DoorState, PlayerShot, SimEvent, WeaponId, World};
use crate::core::{Vec2, fl};
use crate::level::Tile;

/// Sound passes a passable tile unless it is a door that is closed or closing.
fn carries_sound(world: &World, x: i32, y: i32) -> bool {
    if !is_passable(world, x, y) {
        return false;
    }
    if world.grid.tile(x, y) == Tile::Empty {
        return true;
    }
    door_at(world, x, y).is_some_and(|i| !matches!(world.doors[i].state, DoorState::Closed | DoorState::Closing))
}

/// Ids (in id order) of the living enemies that hear a noise at `at`: a 4-neighbour flood over tiles that carry
/// sound, at most `max_dist` steps. Solid decor does not block sound.
pub fn propagate_noise(world: &World, at: Vec2, max_dist: i32) -> Vec<usize> {
    let dist = flood(world, at, max_dist, |x, y| carries_sound(world, x, y));
    let (width, height) = (world.grid.width, world.grid.height);
    let mut ids = Vec::new();
    for e in &world.enemies {
        if e.state == AiState::Dead {
            continue;
        }
        let x = fl(e.pos.x);
        let y = fl(e.pos.y);
        if x < 0 || y < 0 || x >= width || y >= height {
            continue;
        }
        if dist[(y * width + x) as usize] >= 0 {
            ids.push(e.id);
        }
    }
    ids
}

/// Enemies react to a player shot fired at `at`, before the AI tick. Every shot is recorded in `player_shots`.
fn hear_shot(world: &mut World, at: Vec2, weapon: WeaponId) {
    let ids = propagate_noise(world, at, NOISE_MAX_DIST);
    let heard = !ids.is_empty();
    let weight = if weapon == WeaponId::Knife { 1.0 } else { BURST_SHOTS / burst_threshold(weapon) };
    world.player_shots.push(PlayerShot { tick: world.tick, heard, weight });
    let mut partners: Vec<usize> = Vec::new();
    for id in ids {
        if id >= world.enemies.len() {
            continue;
        }
        let e = &world.enemies[id];
        if e.boss.as_ref().is_some_and(|b| !b.active) {
            activate_boss(world, id);
        } else if e.kind != ActorKind::Boss && (is_on_duty(e) || e.state == AiState::Search) {
            let partner = e.partner;
            become_alerted(world, id, Some(at));
            if let Some(p) = partner
                && p < world.enemies.len()
            {
                partners.push(p);
            }
        } else if !can_see(world, id) {
            world.enemies[id].last_seen = Some(at);
        }
    }
    for p in partners {
        let pe = &world.enemies[p];
        if is_on_duty(pe) || pe.state == AiState::Search {
            become_alerted(world, p, Some(at));
        }
    }
}

/// Processes the player firearm shots among `world.events[from..]` (this tick's weapon step).
pub fn hear_player_shots(world: &mut World, from: usize) {
    let end = world.events.len();
    for i in from..end {
        if let SimEvent::Shot { by: Actor::Player, weapon, pos } = world.events[i] {
            hear_shot(world, pos, weapon);
        }
    }
}
