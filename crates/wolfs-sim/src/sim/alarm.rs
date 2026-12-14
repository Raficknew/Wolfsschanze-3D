//! Port of `src/sim/alarm.ts` (the switch fronts live in ParsedLevel::switch_fronts).
use super::ai::pathfind::find_path;
use super::ai::perception::line_of_sight;
use super::ai::state::{is_on_duty, set_state};
use super::tuning::{
    ALARM_SWITCH_MAX_PATH, ALARM_TOUCH_DIST, ALARM_TOUCH_REACH, BURST_SHOTS, BURST_WINDOW, ENEMY_SWITCH_REACH,
    MAX_PATH_NODES,
};
use super::{ActorKind, AiState, SimEvent, World};
use crate::core::{DT, Vec2, atan2, fl, hypot, js_round};
use crate::level::Tile;

/// Routes within LEN_EPS of each other count as equally long.
pub const LEN_EPS: f64 = 1e-9;
/// Absorbs float drift in summed burst weights.
const BURST_EPS: f64 = 1e-9;

fn burst_ticks() -> i64 {
    js_round(BURST_WINDOW / DT) as i64
}

#[derive(Clone, Debug, PartialEq)]
pub struct AlarmRoute {
    /// Centre of the tile in front of the switch.
    pub goal: Vec2,
    pub path: Vec<Vec2>,
    /// Path length in tiles from the centre of the enemy's tile.
    pub length: f64,
}

/// Shortest route from enemy `ei` to a tile in front of an alarm switch within ALARM_SWITCH_MAX_PATH. Ties go to the
/// first front tile in row-major order.
pub fn alarm_route(world: &World, ei: usize) -> Option<AlarmRoute> {
    let e = &world.enemies[ei];
    let mut best: Option<AlarmRoute> = None;
    let sx = e.pos.x.floor() + 0.5;
    let sy = e.pos.y.floor() + 0.5;
    for &goal in &world.level.switch_fronts {
        // A path is never shorter than the straight line between the tile centres.
        if hypot(goal.x - sx, goal.y - sy) > ALARM_SWITCH_MAX_PATH + LEN_EPS {
            continue;
        }
        let Some(path) = find_path(world, e.pos, goal, MAX_PATH_NODES, None, None) else { continue };
        let mut length = 0.0;
        let (mut px, mut py) = (sx, sy);
        for n in &path {
            length += hypot(n.x - px, n.y - py);
            px = n.x;
            py = n.y;
        }
        if length > ALARM_SWITCH_MAX_PATH + LEN_EPS {
            continue;
        }
        if best.as_ref().is_none_or(|b| length < b.length - LEN_EPS) {
            best = Some(AlarmRoute { goal, path, length });
        }
    }
    best
}

/// True if the player or a living enemy other than `self_` has its centre in tile (tx, ty).
fn tile_taken(world: &World, tx: i32, ty: i32, self_: Option<usize>) -> bool {
    let p = world.player.pos;
    if fl(p.x) == tx && fl(p.y) == ty {
        return true;
    }
    world
        .enemies
        .iter()
        .any(|x| Some(x.id) != self_ && x.state != AiState::Dead && fl(x.pos.x) == tx && fl(x.pos.y) == ty)
}

/// The 4-neighbours of a tile, in the fixed order east, south, west, north.
const SIDES: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

/// Distance from `pos` to the nearest midpoint of a face between `goal`'s tile and a 4-adjacent alarmSwitch tile.
fn switch_face_dist(world: &World, pos: Vec2, goal: Vec2) -> f64 {
    let gx = fl(goal.x);
    let gy = fl(goal.y);
    let mut d = f64::INFINITY;
    for (nx, ny) in SIDES {
        if world.grid.tile(gx + nx, gy + ny) != Tile::AlarmSwitch {
            continue;
        }
        let fx = f64::from(gx) + 0.5 + f64::from(nx) / 2.0;
        let fy = f64::from(gy) + 0.5 + f64::from(ny) / 2.0;
        d = d.min(hypot(pos.x - fx, pos.y - fy));
    }
    d
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AlarmTouch {
    /// Point on the switch face's centre line, ALARM_TOUCH_DIST in front of the face.
    pub pos: Vec2,
    /// Facing into the switch tile.
    pub angle: f64,
}

/// Where a runner bound for `goal` stands to work the switch: on the centre line of the face towards the first
/// alarmSwitch neighbour (east, south, west, north), ALARM_TOUCH_DIST from it.
pub fn alarm_touch(world: &World, goal: Vec2) -> Option<AlarmTouch> {
    let gx = fl(goal.x);
    let gy = fl(goal.y);
    for (nx, ny) in SIDES {
        if world.grid.tile(gx + nx, gy + ny) != Tile::AlarmSwitch {
            continue;
        }
        let k = 0.5 - ALARM_TOUCH_DIST;
        let (nxf, nyf) = (f64::from(nx), f64::from(ny));
        return Some(AlarmTouch {
            pos: Vec2::new(f64::from(gx) + 0.5 + nxf * k, f64::from(gy) + 0.5 + nyf * k),
            angle: atan2(nyf, nxf),
        });
    }
    None
}

/// True if enemy `self_` at `pos`, running to `goal`, can work the switch (see the TS doc of reachesAlarmSwitch).
pub fn reaches_alarm_switch(world: &World, pos: Vec2, goal: Vec2, self_: Option<usize>) -> bool {
    let d = switch_face_dist(world, pos, goal);
    if d > ENEMY_SWITCH_REACH {
        return false;
    }
    if d > ALARM_TOUCH_REACH && !tile_taken(world, fl(goal.x), fl(goal.y), self_) {
        return false;
    }
    line_of_sight(world, pos, goal)
}

/// True if `pos` is within ALARM_TOUCH_REACH of a face of the alarm switch in front of `goal`.
pub fn touches_alarm_switch(world: &World, pos: Vec2, goal: Vec2) -> bool {
    switch_face_dist(world, pos, goal) <= ALARM_TOUCH_REACH
}

/// Turns the level alarm on. Standing, patrolling, returning, alerted and running enemies switch to search; a boss
/// keeps his state.
pub fn trigger_alarm(world: &mut World) {
    if world.alarm.active {
        return;
    }
    world.alarm.active = true;
    world.alarm.tick = world.tick;
    world.events.push(SimEvent::Alarm);
    for e in &mut world.enemies {
        if e.kind == ActorKind::Boss {
            continue;
        }
        if is_on_duty(e) || e.state == AiState::Alerted || e.state == AiState::RunToAlarm {
            set_state(e, AiState::Search);
            e.path = Vec::new();
            e.repath = 0.0;
            e.patrol = Vec::new();
            e.patrol_idx = 0;
        }
    }
}

/// Alarm step, after the AI: forgets old shots and triggers the alarm on a heard burst.
pub fn update_alarm(world: &mut World) {
    let ticks = burst_ticks();
    let shots = &mut world.player_shots;
    let mut old = 0;
    while old < shots.len() && world.tick - shots[old].tick >= ticks {
        old += 1;
    }
    if old > 0 {
        shots.drain(0..old);
    }
    if world.alarm.active || !shots.iter().any(|s| s.heard) {
        return;
    }
    let mut sum = 0.0;
    for s in shots.iter() {
        sum += s.weight;
    }
    if sum >= BURST_SHOTS - BURST_EPS {
        trigger_alarm(world);
    }
}

/// The player works an alarm switch: turns an active, unlocked alarm off. Searchers restart a non-alarm search that
/// ends in a return to duty.
pub fn switch_alarm_off(world: &mut World) {
    if !world.alarm.active || world.alarm.locked {
        return;
    }
    world.alarm.active = false;
    world.player_shots.clear();
    world.events.push(SimEvent::AlarmOff);
    for e in &mut world.enemies {
        if e.state != AiState::Search || e.kind == ActorKind::Boss {
            continue;
        }
        set_state(e, AiState::Search);
        e.wander = None;
        e.pause = 0.0;
        e.path = Vec::new();
        e.repath = 0.0;
        e.return_home = true;
    }
}
