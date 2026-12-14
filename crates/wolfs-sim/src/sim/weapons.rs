//! Port of `src/sim/weapons.ts`.
use super::ai::combat::damage_enemy;
use super::ai::state::is_on_duty;
use super::doors::door_at;
use super::tuning::{DAMAGE_FALLOFF_DIST, DAMAGE_FALLOFF_MAX, ENEMY_RADIUS, LAMP_HIT_RADIUS, weapon_stats};
use super::{Actor, ActorKind, AiState, Command, Enemy, Player, SimEvent, WeaponId, World};
use crate::core::{DT, Vec2, cos, fl, js_round, sin};
use crate::level::{LevelObject, Tile};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeaponSpec {
    pub id: WeaponId,
    pub cooldown: f64,
    pub auto: bool,
    pub ammo: i32,
    pub dmg: (i32, i32),
    /// Full width of the spread cone in radians.
    pub spread: f64,
    pub range: f64,
    pub silent: bool,
}

const DEG: f64 = std::f64::consts::PI / 180.0;

pub fn weapon_spec(id: WeaponId) -> WeaponSpec {
    let s = weapon_stats(id);
    WeaponSpec {
        id,
        cooldown: s.cooldown,
        auto: s.auto,
        ammo: s.ammo,
        dmg: s.dmg,
        spread: s.spread_deg * DEG,
        range: s.range,
        silent: s.silent,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HitscanResult {
    Enemy { id: usize, dist: f64 },
    Lamp { id: usize },
    Wall { dist: f64 },
}

/// Absorbs float drift in the cooldown countdown.
const COOLDOWN_EPS: f64 = 1e-9;

/// Distance along the ray (dx, dy unit) to the door plane of tile (tx, ty), or None if the ray does not cross the
/// plane inside the tile. The plane is x = tx + 0.5 when both N and S neighbours are non-empty, else y = ty + 0.5.
fn door_plane_dist(world: &World, tx: i32, ty: i32, from: Vec2, dx: f64, dy: f64) -> Option<f64> {
    let grid = &world.grid;
    let along_x = grid.tile(tx, ty - 1) != Tile::Empty && grid.tile(tx, ty + 1) != Tile::Empty;
    let (txf, tyf) = (f64::from(tx), f64::from(ty));
    if along_x {
        if dx == 0.0 {
            return None;
        }
        let t = (txf + 0.5 - from.x) / dx;
        if t <= 0.0 {
            return None;
        }
        let hy = from.y + t * dy;
        return if hy >= tyf && hy < tyf + 1.0 { Some(t) } else { None };
    }
    if dy == 0.0 {
        return None;
    }
    let t = (tyf + 0.5 - from.y) / dy;
    if t <= 0.0 {
        return None;
    }
    let hx = from.x + t * dx;
    if hx >= txf && hx < txf + 1.0 { Some(t) } else { None }
}

/// Blocking distance of a door tile: its plane unless the door is fully open.
fn door_block(world: &World, tx: i32, ty: i32, from: Vec2, dx: f64, dy: f64) -> Option<f64> {
    if let Some(i) = door_at(world, tx, ty)
        && world.doors[i].open >= 1.0
    {
        return None;
    }
    door_plane_dist(world, tx, ty, from, dx, dy)
}

/// Grid DDA: distance to the first solid tile, closed door plane or moving pushwall, capped at `range`.
fn wall_distance(world: &World, from: Vec2, dx: f64, dy: f64, range: f64) -> f64 {
    let grid = &world.grid;
    let mut tx = fl(from.x);
    let mut ty = fl(from.y);
    let mut best = range;

    // Standing inside a doorway: its plane may still be ahead.
    if grid.tile(tx, ty).is_door()
        && let Some(t) = door_block(world, tx, ty, from, dx, dy)
    {
        best = best.min(t);
    }

    let step_x = if dx > 0.0 { 1 } else { -1 };
    let step_y = if dy > 0.0 { 1 } else { -1 };
    let delta_x = if dx == 0.0 { f64::INFINITY } else { (1.0 / dx).abs() };
    let delta_y = if dy == 0.0 { f64::INFINITY } else { (1.0 / dy).abs() };
    let mut t_max_x =
        if dx == 0.0 { f64::INFINITY } else { (if dx > 0.0 { f64::from(tx) + 1.0 - from.x } else { from.x - f64::from(tx) }) * delta_x };
    let mut t_max_y =
        if dy == 0.0 { f64::INFINITY } else { (if dy > 0.0 { f64::from(ty) + 1.0 - from.y } else { from.y - f64::from(ty) }) * delta_y };
    while best == range {
        let entry;
        if t_max_x < t_max_y {
            entry = t_max_x;
            tx += step_x;
            t_max_x += delta_x;
        } else {
            entry = t_max_y;
            ty += step_y;
            t_max_y += delta_y;
        }
        if entry >= range {
            break;
        }
        let tile = grid.tile(tx, ty);
        if tile == Tile::Empty {
            continue;
        }
        if tile.is_door() {
            if let Some(t) = door_block(world, tx, ty, from, dx, dy) {
                best = best.min(t);
            }
            continue;
        }
        best = entry; // wall, pushwall, elevator, alarm switch
    }

    // Sliding pushwalls left the grid (their tile is empty while they move): slab test against the moving block.
    for pw in &world.pushwalls {
        if !pw.active {
            continue;
        }
        let bx = f64::from(pw.x) + f64::from(pw.dx) * pw.offset;
        let by = f64::from(pw.y) + f64::from(pw.dy) * pw.offset;
        if let Some(t) = ray_box(from, dx, dy, bx, by)
            && t < best
        {
            best = t;
        }
    }
    best
}

/// Entry distance of the ray into the unit square at (bx, by), or None on a miss / box behind the origin.
fn ray_box(from: Vec2, dx: f64, dy: f64, bx: f64, by: f64) -> Option<f64> {
    let mut t0 = f64::NEG_INFINITY;
    let mut t1 = f64::INFINITY;
    for (o, d, lo) in [(from.x, dx, bx), (from.y, dy, by)] {
        if d == 0.0 {
            if o < lo || o > lo + 1.0 {
                return None;
            }
            continue;
        }
        let a = (lo - o) / d;
        let b = (lo + 1.0 - o) / d;
        t0 = t0.max(a.min(b));
        t1 = t1.min(a.max(b));
    }
    if t1 < t0.max(0.0) {
        return None;
    }
    Some(t0.max(0.0))
}

/// Distance along the ray to a circle, or None on a miss; 0 when the origin is inside it.
fn ray_circle(from: Vec2, dx: f64, dy: f64, c: Vec2, r: f64) -> Option<f64> {
    let ox = from.x - c.x;
    let oy = from.y - c.y;
    let b = ox * dx + oy * dy;
    let cc = ox * ox + oy * oy - r * r;
    if cc <= 0.0 {
        return Some(0.0);
    }
    let disc = b * b - cc;
    if disc < 0.0 {
        return None;
    }
    let t = -b - disc.sqrt();
    if t >= 0.0 { Some(t) } else { None }
}

/// Traces a shot from `from` along `angle`. The nearest living enemy in front of the wall wins; otherwise the nearest
/// intact lamp whose centre lies within LAMP_HIT_RADIUS of the ray, ahead and before the wall.
pub fn hitscan(world: &World, from: Vec2, angle: f64, range: f64) -> HitscanResult {
    let dx = cos(angle);
    let dy = sin(angle);
    let wall = wall_distance(world, from, dx, dy, range);

    let mut enemy: Option<usize> = None;
    let mut enemy_dist = f64::INFINITY;
    for e in &world.enemies {
        if e.state == AiState::Dead {
            continue;
        }
        if let Some(t) = ray_circle(from, dx, dy, e.pos, ENEMY_RADIUS)
            && t <= wall
            && t < enemy_dist
        {
            enemy = Some(e.id);
            enemy_dist = t;
        }
    }
    if let Some(id) = enemy {
        return HitscanResult::Enemy { id, dist: enemy_dist };
    }

    let mut lamp: Option<usize> = None;
    let mut lamp_dist = f64::INFINITY;
    let mut i = 0usize;
    for o in &world.level.source.objects {
        let LevelObject::Light { x, y, .. } = o else { continue };
        let id = i;
        i += 1;
        if world.lights.get(id).is_none_or(|l| l.broken) {
            continue;
        }
        let rx = x - from.x;
        let ry = y - from.y;
        let t = rx * dx + ry * dy;
        if t <= 0.0 || t > wall || t >= lamp_dist {
            continue;
        }
        if (rx * dy - ry * dx).abs() <= LAMP_HIT_RADIUS {
            lamp = Some(id);
            lamp_dist = t;
        }
    }
    if let Some(id) = lamp {
        return HitscanResult::Lamp { id };
    }
    HitscanResult::Wall { dist: wall }
}

/// floor(uniform [min, max + 1)) scaled by distance falloff, rounded, at least 1.
fn roll_damage(world: &mut World, spec: &WeaponSpec, dist: f64) -> i32 {
    let base = world.rng.range(f64::from(spec.dmg.0), f64::from(spec.dmg.1) + 1.0).floor();
    let v = js_round(base * (1.0 - DAMAGE_FALLOFF_MAX.min(dist / DAMAGE_FALLOFF_DIST)));
    1.max(v as i32)
}

/// Unalerted enemy (on duty) with the player behind it. Never a boss.
fn is_backstab(p: &Player, e: &Enemy) -> bool {
    if e.kind == ActorKind::Boss || !is_on_duty(e) {
        return false;
    }
    cos(e.angle) * (p.pos.x - e.pos.x) + sin(e.angle) * (p.pos.y - e.pos.y) < 0.0
}

fn knife_attack(world: &mut World, spec: &WeaponSpec) {
    let (pos, angle) = (world.player.pos, world.player.angle);
    let hit = hitscan(world, pos, angle, spec.range);
    let HitscanResult::Enemy { id, dist } = hit else { return }; // lamps are out of reach of a melee swing
    let Some(e) = world.enemies.get(id) else { return };
    let dmg = if is_backstab(&world.player, e) { e.health } else { roll_damage(world, spec, dist) };
    damage_enemy(world, id, dmg);
}

fn fire_arm(world: &mut World, spec: &WeaponSpec) {
    world.player.ammo -= spec.ammo;
    let pos = world.player.pos;
    if !spec.silent {
        world.events.push(SimEvent::Shot { by: Actor::Player, weapon: spec.id, pos });
    }
    let angle =
        world.player.angle + if spec.spread > 0.0 { world.rng.range(-spec.spread / 2.0, spec.spread / 2.0) } else { 0.0 };
    match hitscan(world, pos, angle, spec.range) {
        HitscanResult::Enemy { id, dist } => {
            let dmg = roll_damage(world, spec, dist);
            damage_enemy(world, id, dmg);
        }
        HitscanResult::Lamp { id } => {
            if let Some(light) = world.lights.get_mut(id) {
                light.broken = true;
                world.events.push(SimEvent::LampBroken { light: id });
            }
        }
        HitscanResult::Wall { .. } => {}
    }
    let p = &mut world.player;
    if p.ammo <= 0 {
        p.ammo = 0;
        p.current = WeaponId::Knife;
    }
}

/// Slot order of the player weapons (keys 1-4).
pub const SLOT_ORDER: [WeaponId; 4] = [WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg, WeaponId::Hmg];

/// The next (`dir` 1) or previous (-1) owned weapon after the current one in slot order, wrapping around.
pub fn cycle_target(p: &Player, dir: i8) -> WeaponId {
    let n = SLOT_ORDER.len() as i32;
    let at = SLOT_ORDER.iter().position(|w| *w == p.current).map_or(-1, |i| i as i32);
    for k in 1..n {
        let id = SLOT_ORDER[(at + i32::from(dir) * k + n).rem_euclid(n) as usize];
        if p.weapons.contains(&id) {
            return id;
        }
    }
    p.current
}

/// Switches weapon unless it is not owned or is a firearm without ammo. A switch drops a buffered press.
pub fn select_weapon(p: &mut Player, id: WeaponId) {
    if !p.weapons.contains(&id) {
        return;
    }
    if weapon_spec(id).ammo > p.ammo {
        return;
    }
    if p.current != id {
        p.fire_pending = false;
    }
    p.current = id;
}

/// Weapon step for one tick: selection, cooldown countdown, then at most one attack.
pub fn update_player_weapon(world: &mut World, cmd: &Command) {
    let p = &mut world.player;
    if let Some(sel) = cmd.select {
        select_weapon(p, sel);
    } else if let Some(dir) = cmd.cycle {
        let t = cycle_target(p, dir);
        select_weapon(p, t);
    }
    let spec = weapon_spec(p.current);
    let pressed = cmd.fire_pressed || (cmd.fire && !p.fire_held);
    p.fire_held = cmd.fire;
    if pressed && !spec.auto {
        p.fire_pending = true;
    }

    let before = p.cooldown;
    let left = before - DT;
    let wants = if spec.auto { cmd.fire } else { p.fire_pending };
    if !wants || left > COOLDOWN_EPS {
        p.cooldown = 0.0_f64.max(left);
        return;
    }
    p.fire_pending = false;
    if spec.ammo > p.ammo {
        // Firearm with an empty pool: fall back to the knife instead of attacking.
        p.current = WeaponId::Knife;
        p.cooldown = 0.0;
        return;
    }
    p.last_shot_tick = world.tick;
    p.last_shot_weapon = spec.id;
    if spec.id == WeaponId::Knife {
        knife_attack(world, &spec);
    } else {
        fire_arm(world, &spec);
    }
    // Keep the part of this tick after the weapon became ready, so held automatic fire holds its nominal rate.
    world.player.cooldown = spec.cooldown + if before > 0.0 { left.min(0.0) } else { 0.0 };
}
