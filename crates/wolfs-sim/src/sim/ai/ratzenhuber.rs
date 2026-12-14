//! Port of `src/sim/ai/bosses/ratzenhuber.ts`.
use super::combat::{try_start_attack, update_attack};
use super::pathfind::{find_path, is_walkable};
use super::perception::{can_see, line_of_sight};
use super::state::activate_boss;
use crate::core::{DT, Vec2, angle_to, atan2, fl, hypot, js_round};
use crate::level::{Arena, Tile};
use crate::sim::enemy::new_enemy;
use crate::sim::flood::flood;
use crate::sim::movement::move_enemy_by;
use crate::sim::actor_collision::Blocker;
use crate::sim::tuning::{
    BLOCKED_REPATH_TIME, BOSS_DOG_INTERVAL, BOSS_DOGS_ALIVE, BOSS_DOGS_TOTAL, CHASE_HOLD_DIST, ENEMY_RADIUS,
    MAX_PATH_NODES, PLAYER_RADIUS, REPATH_INTERVAL, enemy_speed,
};
use crate::sim::{ActorKind, AiState, SimEvent, World};

/// Distance at which a path node counts as reached (the boss is then snapped onto it).
const ARRIVE_EPS: f64 = 1e-6;
/// A tick's movement shorter than this counts as no progress.
const STALL_EPS: f64 = 1e-6;

/// Ticks between two periodic dog releases, counted from the activation tick.
fn dog_ticks() -> i64 {
    js_round(BOSS_DOG_INTERVAL / DT) as i64
}

fn dist(a: Vec2, b: Vec2) -> f64 {
    hypot(a.x - b.x, a.y - b.y)
}

fn same_tile(a: Vec2, b: Vec2) -> bool {
    fl(a.x) == fl(b.x) && fl(a.y) == fl(b.y)
}

fn centre(x: i32, y: i32) -> Vec2 {
    Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5)
}

/// Empty floor inside the arena (doors excluded: the boss never opens one). The filter for his path searches.
fn arena_floor(world: &World, a: &Arena, x: i32, y: i32) -> bool {
    a.contains(x, y) && world.grid.tile(x, y) == Tile::Empty
}

/// True if a circle of radius `r` at `c` overlaps tile (x, y).
fn circle_overlaps_tile(c: Vec2, r: f64, x: i32, y: i32) -> bool {
    let (xf, yf) = (f64::from(x), f64::from(y));
    let nx = c.x.max(xf).min(xf + 1.0);
    let ny = c.y.max(yf).min(yf + 1.0);
    (c.x - nx).powi(2) + (c.y - ny).powi(2) < r * r
}

/// Where the boss heads: the player's tile while it is arena floor he can reach, otherwise the reachable arena tile
/// whose centre is nearest the player (row-major on a tie).
fn arena_goal(world: &World, bi: usize, a: &Arena) -> Vec2 {
    let b = &world.enemies[bi];
    let (width, height) = (world.grid.width, world.grid.height);
    let reach = flood(world, b.pos, width * height, |x, y| arena_floor(world, a, x, y) && is_walkable(world, x, y));
    let p = world.player.pos;
    let px = fl(p.x);
    let py = fl(p.y);
    if a.contains(px, py) && reach[(py * width + px) as usize] >= 0 {
        return centre(px, py);
    }
    let mut best = centre(fl(b.pos.x), fl(b.pos.y));
    let mut best_d = f64::INFINITY;
    for y in a.y0..=a.y1 {
        for x in a.x0..=a.x1 {
            if reach[(y * width + x) as usize] < 0 {
                continue;
            }
            let c = centre(x, y);
            let d = dist(c, p);
            if d < best_d {
                best = c;
                best_d = d;
            }
        }
    }
    best
}

/// The free arena tile nearest the boss for a new dog: walkable empty floor, not the player's tile, overlapped by no
/// living actor's circle. Ties go row-major.
fn dog_tile(world: &World, bi: usize, a: &Arena) -> Option<Vec2> {
    let b = &world.enemies[bi];
    let p = world.player.pos;
    let mut best = None;
    let mut best_d = f64::INFINITY;
    for y in a.y0..=a.y1 {
        for x in a.x0..=a.x1 {
            if !arena_floor(world, a, x, y) || !is_walkable(world, x, y) {
                continue;
            }
            if (fl(p.x) == x && fl(p.y) == y) || circle_overlaps_tile(p, PLAYER_RADIUS, x, y) {
                continue;
            }
            if world.enemies.iter().any(|e| e.state != AiState::Dead && circle_overlaps_tile(e.pos, ENEMY_RADIUS, x, y)) {
                continue;
            }
            let c = centre(x, y);
            let d = dist(c, b.pos);
            if d < best_d {
                best = Some(c);
                best_d = d;
            }
        }
    }
    best
}

fn dogs_alive(world: &World, bi: usize) -> usize {
    world.enemies.iter().filter(|e| e.owner == Some(bi) && e.state != AiState::Dead).count()
}

/// Dog release: every dog_ticks() after activation one more dog falls due while fewer than BOSS_DOGS_ALIVE of his
/// are alive or owed; owed dogs are released at once on dog_tile, or wait for a free tile. Never more than
/// BOSS_DOGS_ALIVE alive, never more than BOSS_DOGS_TOTAL in all.
fn release_dogs(world: &mut World, bi: usize) {
    let since = world.tick - world.enemies[bi].boss.as_ref().expect("boss").active_tick;
    if since > 0 && since % dog_ticks() == 0 {
        let alive = dogs_alive(world, bi);
        let s = world.enemies[bi].boss.as_mut().expect("boss");
        if alive + (s.dogs_owed as usize) < BOSS_DOGS_ALIVE {
            s.dogs_owed += 1;
        }
    }
    loop {
        let (owed, released, arena) = {
            let s = world.enemies[bi].boss.as_ref().expect("boss");
            (s.dogs_owed, s.dogs_released, s.arena)
        };
        if owed == 0 {
            return;
        }
        if released >= BOSS_DOGS_TOTAL || dogs_alive(world, bi) >= BOSS_DOGS_ALIVE {
            world.enemies[bi].boss.as_mut().expect("boss").dogs_owed = 0;
            return;
        }
        let Some(tile) = dog_tile(world, bi, &arena) else { return };
        let p = world.player.pos;
        let id = world.enemies.iter().map(|e| e.id as i64).max().unwrap_or(-1) + 1;
        let id = id as usize;
        let mut dog = new_enemy(id, ActorKind::Dog, tile.x, tile.y, angle_to(tile, p), AiState::Chase, Vec::new());
        dog.owner = Some(bi);
        dog.last_seen = Some(p);
        world.enemies.push(dog);
        world.stats.enemies += 1;
        world.events.push(SimEvent::Bark { enemy: id });
        let s = world.enemies[bi].boss.as_mut().expect("boss");
        s.dogs_owed -= 1;
        s.dogs_released += 1;
    }
}

/// Walks one tick along the boss's path. With no progress for BLOCKED_REPATH_TIME the path is dropped and planned
/// again, around the enemy that held him up.
fn walk(world: &mut World, bi: usize) {
    let Some(&node) = world.enemies[bi].path.first() else { return };
    let from = world.enemies[bi].pos;
    let dx = node.x - from.x;
    let dy = node.y - from.y;
    let d = hypot(dx, dy);
    let mut blocker = None;
    if d > 0.0 {
        let len = d.min(enemy_speed(ActorKind::Boss) * DT);
        world.enemies[bi].angle = atan2(dy, dx);
        blocker = move_enemy_by(world, bi, (dx / d) * len, (dy / d) * len);
    }
    let b = &mut world.enemies[bi];
    if dist(b.pos, node) <= ARRIVE_EPS {
        b.pos = node;
        b.path.remove(0);
    }
    let moved = dist(b.pos, from);
    if moved > 0.0 {
        b.moved = true;
        b.walk += moved;
    }
    if moved >= STALL_EPS {
        b.stall = 0.0;
        b.blocked_by = None;
        return;
    }
    b.stall += DT;
    b.blocked_by = match blocker {
        Some(Blocker::Enemy(id)) => Some(id),
        _ => None,
    };
    if b.stall > BLOCKED_REPATH_TIME {
        b.path.clear();
        b.repath = 0.0;
        b.stall = 0.0;
    }
}

/// Active boss outside an attack: shoots when he sees the player in range with his cooldown ready; holds facing the
/// player within CHASE_HOLD_DIST with line of sight or on his goal tile; otherwise walks to arena_goal on arena floor.
fn fight(world: &mut World, bi: usize) {
    let p = world.player.pos;
    if can_see(world, bi) && try_start_attack(world, bi) {
        return;
    }
    let arena = world.enemies[bi].boss.as_ref().expect("boss").arena;
    let goal = arena_goal(world, bi, &arena);
    let b = &world.enemies[bi];
    let at_goal = b.path.is_empty() && same_tile(b.pos, goal);
    if at_goal || (dist(b.pos, p) <= CHASE_HOLD_DIST && line_of_sight(world, b.pos, p)) {
        let b = &mut world.enemies[bi];
        b.angle = angle_to(b.pos, p);
        b.stall = 0.0;
        return;
    }
    let last = b.path.last().copied();
    if last.is_none_or(|l| !same_tile(l, goal)) && b.repath <= 0.0 {
        world.enemies[bi].repath = REPATH_INTERVAL;
        let b = &world.enemies[bi];
        let filter = |x: i32, y: i32| arena_floor(world, &arena, x, y);
        let avoid = b.blocked_by.and_then(|id| world.enemies.get(id)).map(|bl| (fl(bl.pos.x), fl(bl.pos.y)));
        let from = b.pos;
        let path = avoid
            .and_then(|av| find_path(world, from, goal, MAX_PATH_NODES, Some(av), Some(&filter)))
            .or_else(|| find_path(world, from, goal, MAX_PATH_NODES, None, Some(&filter)))
            .unwrap_or_default();
        world.enemies[bi].path = path;
    }
    walk(world, bi);
}

/// One tick of Hans Ratzenhuber (enemy `ei`), called by update_enemies instead of the general FSM. Inactive he stands
/// until the player's centre is in his arena or he sees the player; active, he releases his dogs and fights.
pub fn update_ratzenhuber(world: &mut World, ei: usize) {
    let Some(s) = world.enemies[ei].boss.as_ref() else { return };
    if !s.active {
        let p = world.player.pos;
        if !s.arena.contains(fl(p.x), fl(p.y)) && !can_see(world, ei) {
            return;
        }
        activate_boss(world, ei);
    }
    release_dogs(world, ei);
    if world.enemies[ei].state == AiState::Attack {
        update_attack(world, ei);
    } else {
        fight(world, ei);
    }
}
