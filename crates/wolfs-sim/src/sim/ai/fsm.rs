//! Port of `src/sim/ai/fsm.ts`: the enemy state machine. Enemies are addressed by index (id == index).
use super::combat::{attack_ready, dog_bite, try_start_attack, update_attack, update_pain};
use super::pathfind::{find_path, is_decor_only_tile, is_walkable};
use super::perception::{can_see, line_of_sight};
use super::ratzenhuber::update_ratzenhuber;
use super::state::{become_alerted, is_on_duty, set_state, start_chase};
use super::tactics::{ambush_spot, chase_hold_dist, expire_order, fall_back_target, flank_target, squad_of};
use crate::core::{DT, Vec2, angle_to, atan2, fl, hypot, norm_angle};
use crate::level::Tile;
use crate::sim::actor_collision::Blocker;
use crate::sim::alarm::{LEN_EPS, alarm_route, alarm_touch, reaches_alarm_switch, touches_alarm_switch, trigger_alarm};
use crate::sim::doors::{door_at, is_passable, open_door};
use crate::sim::flood::flood;
use crate::sim::movement::move_enemy_by;
use crate::sim::tuning::{
    ALARM_SEARCH_RADIUS, BLOCKED_REPATH_TIME, DOG_MELEE_RANGE, ENEMY_RADIUS, GIVE_WAY_TIME, MAX_PATH_NODES,
    PARTNER_DIST, PLAYER_RADIUS, REPATH_INTERVAL, RETURN_MAX_GIVE_WAYS, SEARCH_PAUSE, SEARCH_TIME, SEARCH_TURN_SPEED,
    enemy_speed,
};
use crate::sim::{ActiveOrder, ActorKind, AiState, DoorState, Enemy, Lock, OrderId, World};

/// Distance at which a path node counts as reached (the enemy is then snapped onto it).
const ARRIVE_EPS: f64 = 1e-6;
/// A tick's movement shorter than this counts as no progress.
const STALL_EPS: f64 = 1e-6;
/// An enemy opens a door on its path once the door tile centre is this close.
const DOOR_REACH: f64 = 1.5;
/// Centre distance at which an enemy touches the player.
const PLAYER_CONTACT: f64 = ENEMY_RADIUS + PLAYER_RADIUS + 0.01;

fn dist(a: Vec2, b: Vec2) -> f64 {
    hypot(a.x - b.x, a.y - b.y)
}

fn centre_of(p: Vec2) -> Vec2 {
    Vec2::new(p.x.floor() + 0.5, p.y.floor() + 0.5)
}

fn same_tile(a: Vec2, b: Vec2) -> bool {
    fl(a.x) == fl(b.x) && fl(a.y) == fl(b.y)
}

/// Index of the enemy with id `id`, if it exists.
fn by_id(world: &World, id: Option<usize>) -> Option<usize> {
    id.filter(|&i| i < world.enemies.len())
}

/// Pairs alert partners at level start: in id order, each enemy without a partner takes the nearest other enemy
/// without a partner within PARTNER_DIST (lowest id on a tie). The boss is never partnered.
pub fn assign_partners(enemies: &mut [Enemy]) {
    for a in 0..enemies.len() {
        if enemies[a].kind == ActorKind::Boss || enemies[a].partner.is_some() {
            continue;
        }
        let mut best: Option<usize> = None;
        let mut best_d = f64::INFINITY;
        for b in 0..enemies.len() {
            if b == a || enemies[b].kind == ActorKind::Boss || enemies[b].partner.is_some() {
                continue;
            }
            let d = dist(enemies[a].pos, enemies[b].pos);
            if d <= PARTNER_DIST && d < best_d {
                best = Some(b);
                best_d = d;
            }
        }
        if let Some(b) = best {
            enemies[a].partner = Some(enemies[b].id);
            let aid = enemies[a].id;
            enemies[b].partner = Some(aid);
        }
    }
}

/// Called when enemy `ei` has been held up by another enemy for longer than BLOCKED_REPATH_TIME: a path around the
/// blocker, a patrol turning round, or the higher id giving way. Returns true when stuck. Waits (false) while the
/// repath timer runs.
fn unblock(world: &mut World, ei: usize, goal: Vec2) -> bool {
    if world.enemies[ei].repath > 0.0 {
        return false;
    }
    let b = by_id(world, world.enemies[ei].blocked_by);
    world.enemies[ei].blocked = 0.0;
    let Some(bi) = b else { return false };
    let (epos, bpos) = (world.enemies[ei].pos, world.enemies[bi].pos);
    if !same_tile(epos, bpos) {
        world.enemies[ei].repath = REPATH_INTERVAL;
        let avoid = (fl(bpos.x), fl(bpos.y));
        if let Some(path) = find_path(world, epos, goal, MAX_PATH_NODES, Some(avoid), None)
            && !path.is_empty()
        {
            world.enemies[ei].path = path;
            return false;
        }
    }
    let (eid, bid) = (world.enemies[ei].id, world.enemies[bi].id);
    if world.enemies[bi].blocked_by == Some(eid) && is_pushing(&world.enemies[bi]) {
        if world.enemies[ei].state == AiState::Patrol && world.enemies[bi].state == AiState::Patrol {
            let (hi, lo) = if eid > bid { (ei, bi) } else { (bi, ei) };
            let turner = if can_turn_round(&world.enemies[hi]) {
                Some(hi)
            } else if can_turn_round(&world.enemies[lo]) {
                Some(lo)
            } else {
                None
            };
            if turner == Some(ei) {
                turn_round(&mut world.enemies[ei]);
                return false;
            }
            if turner == Some(bi) {
                world.enemies[ei].blocked = DT;
                return false;
            }
        }
        let e = &mut world.enemies[ei];
        if eid > bid {
            e.give_way = GIVE_WAY_TIME;
            if e.state == AiState::Return {
                e.yields += 1;
            }
        } else {
            e.blocked = DT;
        }
        return false;
    }
    true
}

/// Index of the waypoint after `i` in the direction the patrol loop is walked.
fn next_waypoint(e: &Enemy, i: usize) -> usize {
    let n = e.patrol.len() as i64;
    (((i as i64 + i64::from(e.patrol_dir)) % n + n) % n) as usize
}

/// Index of the waypoint `e` came from.
fn waypoint_behind(e: &Enemy) -> usize {
    let n = e.patrol.len() as i64;
    (((e.patrol_idx as i64 - i64::from(e.patrol_dir)) % n + n) % n) as usize
}

/// A patrol can turn round if it has more than one waypoint and is not standing on the waypoint behind it.
fn can_turn_round(e: &Enemy) -> bool {
    e.patrol.len() > 1 && dist(e.pos, e.patrol[waypoint_behind(e)]) > ARRIVE_EPS
}

/// Reverses the patrol direction, heads for the waypoint behind and plans again on the next tick.
fn turn_round(e: &mut Enemy) {
    e.patrol_idx = waypoint_behind(e);
    e.patrol_dir = if e.patrol_dir == 1 { -1 } else { 1 };
    drop_path(e);
}

/// True if the enemy is actively trying to move and is held up or giving way right now.
fn is_pushing(b: &Enemy) -> bool {
    let moving = matches!(b.state, AiState::Chase | AiState::Patrol | AiState::RunToAlarm | AiState::Search | AiState::Return);
    moving && (b.blocked > 0.0 || b.give_way > 0.0)
}

/// Records a move of the enemy from `from` for the walk animation.
fn note_move(e: &mut Enemy, from: Vec2) {
    let d = dist(e.pos, from);
    if d > 0.0 {
        e.moved = true;
        e.walk += d;
    }
}

/// Walks one tick along the path (or backs away while giving way), opening unlocked doors and tracking blockers.
/// Returns true when stuck behind another enemy, or when a decor footprint stops it short of a last node in a decor
/// tile.
fn advance(world: &mut World, ei: usize, goal: Vec2) -> bool {
    let step = enemy_speed(world.enemies[ei].kind) * DT;
    let from = world.enemies[ei].pos;

    if world.enemies[ei].give_way > 0.0 {
        let e = &mut world.enemies[ei];
        e.give_way = (e.give_way - DT).max(0.0);
        if let Some(bi) = by_id(world, world.enemies[ei].blocked_by) {
            let (epos, bpos) = (world.enemies[ei].pos, world.enemies[bi].pos);
            let dx = epos.x - bpos.x;
            let dy = epos.y - bpos.y;
            let d = hypot(dx, dy);
            if d > 0.0 {
                world.enemies[ei].angle = atan2(dy, dx);
                move_enemy_by(world, ei, (dx / d) * step, (dy / d) * step);
            }
        }
        let e = &mut world.enemies[ei];
        if e.give_way == 0.0 {
            e.blocked_by = None;
        }
        note_move(e, from);
        return false;
    }

    let Some(&node) = world.enemies[ei].path.first() else { return false };
    let nx = fl(node.x);
    let ny = fl(node.y);
    let door = door_at(world, nx, ny);
    if let Some(di) = door
        && !is_passable(world, nx, ny)
    {
        if world.doors[di].lock != Lock::None {
            // A locked door closed on the planned path: drop the path and plan again.
            drop_path(&mut world.enemies[ei]);
            return false;
        }
        let st = world.doors[di].state;
        if dist(world.enemies[ei].pos, node) <= DOOR_REACH && (st == DoorState::Closed || st == DoorState::Closing) {
            open_door(world, di);
        }
    }

    let epos = world.enemies[ei].pos;
    let dx = node.x - epos.x;
    let dy = node.y - epos.y;
    let d = hypot(dx, dy);
    let mut blocker: Option<Blocker> = None;
    if d > 0.0 {
        let len = d.min(step);
        world.enemies[ei].angle = atan2(dy, dx);
        blocker = move_enemy_by(world, ei, (dx / d) * len, (dy / d) * len);
    }
    let decor_stop = {
        let e = &world.enemies[ei];
        dist(e.pos, node) > ARRIVE_EPS
            && e.path.len() == 1
            && blocker.is_none()
            && dist(e.pos, from) < STALL_EPS
            && is_decor_only_tile(world, nx, ny)
    };
    let e = &mut world.enemies[ei];
    if dist(e.pos, node) <= ARRIVE_EPS {
        e.pos = node;
        e.path.remove(0);
    } else if decor_stop {
        // The last node is the centre of a decor tile and the footprint has stopped the enemy: it has come as far as
        // it can. Reported like a stuck walk; no actor held it up, so no jam is left behind.
        e.path.remove(0);
        e.stall = 0.0;
        e.blocked = 0.0;
        e.blocked_by = None;
        note_move(e, from);
        return true;
    }
    note_move(e, from);

    // No progress without an actor in the way; waiting at an unlocked door that is opening is progress enough.
    let waiting_for_door =
        door.is_some_and(|di| world.doors[di].lock == Lock::None && world.doors[di].state == DoorState::Opening);
    let e = &mut world.enemies[ei];
    if blocker.is_none() && !waiting_for_door && dist(e.pos, from) < STALL_EPS {
        e.stall += DT;
        if e.stall > BLOCKED_REPATH_TIME {
            drop_path(e);
        }
    } else {
        e.stall = 0.0;
    }

    if let Some(Blocker::Enemy(id)) = blocker {
        e.blocked += DT;
        e.blocked_by = Some(id);
        if e.blocked > BLOCKED_REPATH_TIME {
            return unblock(world, ei, goal);
        }
    } else {
        e.blocked = 0.0;
        e.blocked_by = None;
    }
    false
}

/// Forgets the current path and allows an immediate search for a new one; any jam bookkeeping goes with it.
fn drop_path(e: &mut Enemy) {
    e.path.clear();
    e.repath = 0.0;
    e.stall = 0.0;
    e.blocked = 0.0;
    e.blocked_by = None;
}

fn patrol(world: &mut World, ei: usize) {
    let n = world.enemies[ei].patrol.len();
    if n == 0 {
        return;
    }
    let e = &world.enemies[ei];
    if e.path.is_empty() && e.give_way == 0.0 {
        let mut wp = e.patrol[e.patrol_idx];
        if dist(e.pos, wp) <= ARRIVE_EPS {
            if n == 1 {
                return;
            }
            let e = &mut world.enemies[ei];
            e.patrol_idx = next_waypoint(e, e.patrol_idx);
            wp = e.patrol[e.patrol_idx];
        }
        if world.enemies[ei].repath > 0.0 {
            return;
        }
        world.enemies[ei].repath = REPATH_INTERVAL;
        let path = find_path(world, world.enemies[ei].pos, wp, MAX_PATH_NODES, None, None);
        let e = &mut world.enemies[ei];
        match path {
            None => {
                // Unreachable for now: try the next waypoint on a later tick.
                e.patrol_idx = next_waypoint(e, e.patrol_idx);
                return;
            }
            Some(p) => e.path = if p.is_empty() { vec![wp] } else { p },
        }
    }
    let goal = world.enemies[ei].patrol[world.enemies[ei].patrol_idx];
    if advance(world, ei, goal) {
        let e = &mut world.enemies[ei];
        e.patrol_idx = next_waypoint(e, e.patrol_idx);
        e.path.clear();
    }
}

/// An enemy that may run for the alarm switch, with its route; `ordered` for a raiseAlarm order holder.
struct RunCandidate {
    e: usize,
    goal: Vec2,
    path: Vec<Vec2>,
    length: f64,
    ordered: bool,
}

/// True if some enemy holds the single runner slot: in runToAlarm, or in pain with `run_to`.
fn runner_active(world: &World) -> bool {
    world.enemies.iter().any(|x| x.state == AiState::RunToAlarm || (x.state == AiState::Pain && x.run_to.is_some()))
}

/// True if enemy `ei` may run for the alarm: alarm off, a guard or soldier, runner slot free.
fn may_run_for_alarm(world: &World, ei: usize) -> bool {
    let k = world.enemies[ei].kind;
    if world.alarm.active || (k != ActorKind::Guard && k != ActorKind::Soldier) {
        return false;
    }
    !runner_active(world)
}

fn alerted(world: &mut World, ei: usize, candidates: &mut Vec<RunCandidate>) {
    let e = &world.enemies[ei];
    // Strictly greater: the reaction time must have fully passed before this tick.
    if e.state_time > e.reaction {
        let route = if may_run_for_alarm(world, ei) { alarm_route(world, ei) } else { None };
        match route {
            Some(r) => candidates.push(RunCandidate { e: ei, goal: r.goal, path: r.path, length: r.length, ordered: false }),
            None => start_chase(&mut world.enemies[ei]),
        }
        return;
    }
    // Turn to the player only while it is in sight; otherwise keep facing where it was last seen.
    let p = world.player.pos;
    if line_of_sight(world, e.pos, p) {
        let e = &mut world.enemies[ei];
        e.angle = angle_to(e.pos, p);
        e.last_seen = Some(p);
    }
}

/// Where a chaser that sees the player heads: the centre of the player's tile, or, when solid decor blocks that tile,
/// the walkable 4-neighbour whose shared edge is nearest the player (ties E, S, W, N).
fn chase_goal(world: &World, p: Vec2) -> Vec2 {
    let tx = fl(p.x);
    let ty = fl(p.y);
    if !is_decor_only_tile(world, tx, ty) {
        return centre_of(p);
    }
    let (txf, tyf) = (f64::from(tx), f64::from(ty));
    let sides = [(1, 0, txf + 1.0 - p.x), (0, 1, tyf + 1.0 - p.y), (-1, 0, p.x - txf), (0, -1, p.y - tyf)];
    let mut best: Option<Vec2> = None;
    let mut best_d = f64::INFINITY;
    for (ox, oy, d) in sides {
        if d >= best_d || !is_walkable(world, tx + ox, ty + oy) {
            continue;
        }
        best = Some(Vec2::new(f64::from(tx + ox) + 0.5, f64::from(ty + oy) + 0.5));
        best_d = d;
    }
    best.unwrap_or_else(|| centre_of(p))
}

/// True if a dog could bite the player this tick.
fn can_bite(world: &World, ei: usize) -> bool {
    let e = &world.enemies[ei];
    let p = world.player.pos;
    attack_ready(e) && dist(e.pos, p) <= DOG_MELEE_RANGE && line_of_sight(world, e.pos, p)
}

fn order_kind(e: &Enemy) -> Option<OrderId> {
    e.order.as_ref().map(|o| o.kind)
}

fn chase(world: &mut World, ei: usize) {
    let p = world.player.pos;
    let sees = can_see(world, ei);
    if sees {
        world.enemies[ei].last_seen = Some(p);
        if try_start_attack(world, ei) {
            return;
        }
        let e = &mut world.enemies[ei];
        if order_kind(e) == Some(OrderId::Ambush) {
            e.order = None;
        }
    }

    if walks_to_target(&world.enemies[ei].order)
        && !(world.enemies[ei].kind == ActorKind::Dog && can_bite(world, ei))
        && go_to_target(world, ei)
    {
        return;
    }

    let e = &world.enemies[ei];
    let dog = e.kind == ActorKind::Dog;
    let hold = if dog { DOG_MELEE_RANGE } else { chase_hold_dist(e) };
    if dist(e.pos, p) <= hold && line_of_sight(world, e.pos, p) {
        let e = &mut world.enemies[ei];
        e.angle = angle_to(e.pos, p);
        e.blocked = 0.0;
        e.blocked_by = None;
        e.give_way = 0.0;
        e.stall = 0.0;
        if dog {
            dog_bite(world, ei);
        }
        return;
    }
    if follow_order(world, ei) {
        return;
    }

    let e = &world.enemies[ei];
    let target = if sees { Some(p) } else { e.last_seen };
    let Some(target) = target else {
        set_state(&mut world.enemies[ei], AiState::Search);
        return;
    };
    if !sees && e.path.is_empty() && e.give_way == 0.0 && same_tile(e.pos, target) {
        set_state(&mut world.enemies[ei], AiState::Search);
        return;
    }

    let goal = if sees { chase_goal(world, p) } else { centre_of(target) };
    let stale = e.path.last().is_none_or(|&l| !same_tile(l, goal));
    if stale && e.repath <= 0.0 && e.give_way == 0.0 {
        world.enemies[ei].repath = REPATH_INTERVAL;
        let path = find_path(world, world.enemies[ei].pos, goal, MAX_PATH_NODES, None, None);
        let e = &mut world.enemies[ei];
        match path {
            None => {
                e.path.clear();
                if !sees {
                    set_state(e, AiState::Search);
                }
                return;
            }
            Some(p) => e.path = if p.is_empty() { vec![goal] } else { p },
        }
    }
    if advance(world, ei, goal) && !sees {
        set_state(&mut world.enemies[ei], AiState::Search);
    }
}

/// How a walk to an order's goal went this tick.
#[derive(Clone, Copy, PartialEq, Eq)]
enum OrderWalk {
    Arrived,
    Walking,
    GaveUp,
    NoPath,
}

/// One tick of the walk to an order's `goal` tile, planned like chase. NoPath deletes the order before anything
/// moved; GaveUp deletes it after this tick's move.
fn walk_order(world: &mut World, ei: usize, goal: Vec2) -> OrderWalk {
    let e = &world.enemies[ei];
    if e.path.is_empty() && e.give_way == 0.0 && same_tile(e.pos, goal) {
        return OrderWalk::Arrived;
    }
    let stale = e.path.last().is_none_or(|&l| !same_tile(l, goal));
    if stale && e.repath <= 0.0 && e.give_way == 0.0 {
        world.enemies[ei].repath = REPATH_INTERVAL;
        let path = find_path(world, world.enemies[ei].pos, goal, MAX_PATH_NODES, None, None);
        let e = &mut world.enemies[ei];
        match path {
            None => {
                drop_path(e);
                e.order = None;
                return OrderWalk::NoPath;
            }
            Some(p) => e.path = if p.is_empty() { vec![goal] } else { p },
        }
    }
    if advance(world, ei, goal) {
        let e = &mut world.enemies[ei];
        drop_path(e);
        e.order = None;
        return OrderWalk::GaveUp;
    }
    OrderWalk::Walking
}

/// Orders that walk to a stored `order.target`: fallBack, flank and ambush.
fn walks_to_target(o: &Option<ActiveOrder>) -> bool {
    matches!(o.as_ref().map(|o| o.kind), Some(OrderId::FallBack | OrderId::Flank | OrderId::Ambush))
}

/// Works out `order.target` once and plans at once (see the TS doc of planTarget).
fn plan_target(world: &mut World, ei: usize) {
    let Some(kind) = order_kind(&world.enemies[ei]) else { return };
    match kind {
        OrderId::FallBack => {
            let t = fall_back_target(world, ei);
            let e = &mut world.enemies[ei];
            match t {
                None => {
                    e.order = None;
                    return;
                }
                Some(t) => e.order.as_mut().expect("order").target = Some(t),
            }
        }
        OrderId::Flank => {
            let Some(last_seen) = world.enemies[ei].last_seen else {
                world.enemies[ei].order = None;
                return;
            };
            let t = flank_target(world, ei, last_seen);
            let o = world.enemies[ei].order.as_mut().expect("order");
            match t {
                None => {
                    o.kind = OrderId::Push;
                    return;
                }
                Some(t) => o.target = Some(t),
            }
        }
        _ => {
            let spot = ambush_spot(world, ei);
            let e = &mut world.enemies[ei];
            match spot {
                None => {
                    e.order = None;
                    return;
                }
                Some((target, face)) => {
                    let o = e.order.as_mut().expect("order");
                    o.target = Some(target);
                    o.face = Some(face);
                }
            }
        }
    }
    drop_path(&mut world.enemies[ei]);
}

/// A fallBack, flank or ambush not yet at its target: works out the target once and walks there. True when the walk
/// took this tick; whenever false nothing has moved.
fn go_to_target(world: &mut World, ei: usize) -> bool {
    if !walks_to_target(&world.enemies[ei].order) {
        return false;
    }
    if world.enemies[ei].order.as_ref().is_some_and(|o| o.target.is_none()) {
        plan_target(world, ei);
    }
    let e = &world.enemies[ei];
    // TS: `e.order !== o || !walksToTarget(o) || !o.target` (plan_target only deletes the order or edits it in place).
    if !walks_to_target(&e.order) {
        return false;
    }
    let Some(target) = e.order.as_ref().and_then(|o| o.target) else { return false };
    if e.path.is_empty() && e.give_way == 0.0 && same_tile(e.pos, target) {
        return false;
    }
    walk_order(world, ei, target) != OrderWalk::NoPath
}

/// Moves a chasing or searching enemy for its squad order (see the TS doc of followOrder). True when the order took
/// this tick.
fn follow_order(world: &mut World, ei: usize) -> bool {
    if walks_to_target(&world.enemies[ei].order) {
        if go_to_target(world, ei) {
            return true;
        }
        let e = &world.enemies[ei];
        if walks_to_target(&e.order)
            && let Some(o) = &e.order
            && o.target.is_some()
        {
            let at = o.face.or(e.last_seen);
            if let Some(at) = at {
                let e = &mut world.enemies[ei];
                e.angle = angle_to(e.pos, at);
            }
            return true;
        }
        // Dropped (no path, no target) or turned into a push: vanilla, or push below, goes on.
    }
    let e = &world.enemies[ei];
    if order_kind(e) == Some(OrderId::Push)
        && e.state == AiState::Search
        && !world.alarm.active
        && let Some(ls) = e.last_seen
    {
        let walk = walk_order(world, ei, centre_of(ls));
        return walk == OrderWalk::Walking || walk == OrderWalk::GaveUp;
    }
    false
}

/// Holders of a raiseAlarm order, in id order, whose squad has a holder in chase or search this tick.
fn raise_alarm_holders(world: &World) -> Vec<usize> {
    let holders: Vec<usize> = world
        .enemies
        .iter()
        .filter(|e| e.state != AiState::Dead && order_kind(e) == Some(OrderId::RaiseAlarm))
        .map(|e| e.id)
        .collect();
    if holders.is_empty() {
        return holders;
    }
    let mut ready: Vec<usize> = Vec::new();
    for &i in &holders {
        let e = &world.enemies[i];
        if e.state == AiState::Chase || e.state == AiState::Search {
            ready.push(squad_of(e));
        }
    }
    holders.into_iter().filter(|&i| ready.contains(&squad_of(&world.enemies[i]))).collect()
}

/// The runner works the switch: the alarm goes on and it chases (facing the switch first when it walked right up).
fn arrive_at_switch(world: &mut World, ei: usize, goal: Vec2) {
    let touch = alarm_touch(world, goal);
    if let Some(t) = touch
        && touches_alarm_switch(world, world.enemies[ei].pos, goal)
    {
        world.enemies[ei].angle = t.angle;
    }
    trigger_alarm(world);
    start_chase(&mut world.enemies[ei]);
}

/// runToAlarm tick (see the TS doc of runToAlarm).
fn run_to_alarm(world: &mut World, ei: usize) {
    let Some(goal) = world.enemies[ei].run_to else {
        start_chase(&mut world.enemies[ei]);
        return;
    };
    if reaches_alarm_switch(world, world.enemies[ei].pos, goal, Some(ei)) {
        arrive_at_switch(world, ei, goal);
        return;
    }
    let e = &world.enemies[ei];
    let idle = e.path.is_empty() && e.give_way == 0.0;
    let touch = if idle && same_tile(e.pos, goal) { alarm_touch(world, goal) } else { None };
    if let Some(t) = touch {
        // On the goal tile: walk past its centre straight up to the switch.
        world.enemies[ei].path = vec![t.pos];
    } else if idle {
        if world.enemies[ei].repath > 0.0 {
            return;
        }
        world.enemies[ei].repath = REPATH_INTERVAL;
        let path = find_path(world, world.enemies[ei].pos, goal, MAX_PATH_NODES, None, None);
        let e = &mut world.enemies[ei];
        match path {
            None => {
                start_chase(e);
                return;
            }
            Some(p) => e.path = if p.is_empty() { vec![goal] } else { p },
        }
    }
    let stuck = advance(world, ei, goal);
    if reaches_alarm_switch(world, world.enemies[ei].pos, goal, Some(ei)) {
        arrive_at_switch(world, ei, goal);
        return;
    }
    let p = world.player.pos;
    let e = &mut world.enemies[ei];
    if stuck {
        start_chase(e);
        return;
    }
    // The player stands in its way: it gives up the run and fights.
    if !e.moved && !e.path.is_empty() && dist(e.pos, p) <= PLAYER_CONTACT {
        start_chase(e);
    }
}

/// Starts wandering around the enemy's current tile and pauses there first.
fn start_wander(world: &mut World, ei: usize) {
    let e = &mut world.enemies[ei];
    e.wander = Some(centre_of(e.pos));
    drop_path(e);
    let pause = world.rng.range(SEARCH_PAUSE.0, SEARCH_PAUSE.1);
    world.enemies[ei].pause = pause;
}

/// A random empty, walkable tile (not a door, not the enemy's own tile) at most ALARM_SEARCH_RADIUS steps from the
/// wander spot, drawn with the world rng.
fn pick_wander_tile(world: &mut World, ei: usize, spot: Vec2) -> Option<Vec2> {
    let d = flood(world, spot, ALARM_SEARCH_RADIUS, |x, y| is_walkable(world, x, y));
    let width = world.grid.width;
    let e = &world.enemies[ei];
    let own = (fl(e.pos.y) * width + fl(e.pos.x)) as i64;
    let mut tiles: Vec<usize> = Vec::new();
    for (i, &v) in d.iter().enumerate() {
        if v < 0 || i as i64 == own {
            continue;
        }
        let x = i as i32 % width;
        let y = i as i32 / width;
        if world.grid.tile(x, y) == Tile::Empty {
            tiles.push(i);
        }
    }
    if tiles.is_empty() {
        return None;
    }
    let i = tiles[(world.rng.next() * tiles.len() as f64).floor() as usize] as i32;
    Some(Vec2::new(f64::from(i % width) + 0.5, f64::from(i / width) + 0.5))
}

/// Search while the alarm is on: walk to `last_seen`, then wander for good around that spot with pauses.
fn alarm_search(world: &mut World, ei: usize) {
    let e = &world.enemies[ei];
    let idle = e.path.is_empty() && e.give_way == 0.0;
    if e.wander.is_none() {
        let target = e.last_seen;
        let arrived = match target {
            None => true,
            Some(t) => idle && same_tile(e.pos, t),
        };
        if arrived {
            start_wander(world, ei);
            return;
        }
        let goal = centre_of(target.expect("target"));
        if idle {
            if world.enemies[ei].repath > 0.0 {
                return;
            }
            world.enemies[ei].repath = REPATH_INTERVAL;
            let path = find_path(world, world.enemies[ei].pos, goal, MAX_PATH_NODES, None, None);
            match path {
                None => {
                    start_wander(world, ei);
                    return;
                }
                Some(p) => world.enemies[ei].path = if p.is_empty() { vec![goal] } else { p },
            }
        }
        if advance(world, ei, goal) {
            start_wander(world, ei);
        }
        return;
    }

    if idle {
        let e = &mut world.enemies[ei];
        if e.pause > 0.0 {
            e.pause = (e.pause - DT).max(0.0);
            e.angle = norm_angle(e.angle + SEARCH_TURN_SPEED * DT);
            return;
        }
        if e.repath > 0.0 {
            return;
        }
        e.repath = REPATH_INTERVAL;
        let wander = e.wander.expect("wander");
        let tile = pick_wander_tile(world, ei, wander);
        let path = tile.and_then(|t| find_path(world, world.enemies[ei].pos, t, MAX_PATH_NODES, None, None));
        match path {
            Some(p) if !p.is_empty() => world.enemies[ei].path = p,
            _ => {
                let pause = world.rng.range(SEARCH_PAUSE.0, SEARCH_PAUSE.1);
                world.enemies[ei].pause = pause;
                return;
            }
        }
    }
    let e = &world.enemies[ei];
    let walking = !e.path.is_empty();
    let goal = e.path.last().copied().unwrap_or_else(|| e.wander.expect("wander"));
    if advance(world, ei, goal) {
        drop_path(&mut world.enemies[ei]);
    }
    // End of a leg: arrived, or the path was dropped.
    if walking && world.enemies[ei].path.is_empty() {
        let pause = world.rng.range(SEARCH_PAUSE.0, SEARCH_PAUSE.1);
        world.enemies[ei].pause = pause;
    }
}

/// After the alarm is switched off: a patroller takes its original route back from the nearest waypoint; any other
/// enemy enters return.
fn return_to_duty(e: &mut Enemy) {
    if e.home.patrol.is_empty() {
        set_state(e, AiState::Return);
        drop_path(e);
        return;
    }
    let route = e.home.patrol.clone();
    let mut best = 0;
    for i in 1..route.len() {
        if dist(e.pos, route[i]) < dist(e.pos, route[best]) {
            best = i;
        }
    }
    set_state(e, AiState::Patrol);
    drop_path(e);
    e.patrol = route;
    e.patrol_idx = best;
    e.patrol_dir = 1;
}

/// Back at its post (or unable to get there): stand, facing the spawn facing.
fn stand_at_post(e: &mut Enemy) {
    set_state(e, AiState::Stand);
    drop_path(e);
    e.angle = e.home.angle;
}

/// `return` tick: walk to the spawn position, then stand facing the spawn facing; stands where it is when the post
/// cannot be reached, it is stuck, or it has given way RETURN_MAX_GIVE_WAYS times.
fn walk_home(world: &mut World, ei: usize) {
    let e = &world.enemies[ei];
    let home = e.home.pos;
    if e.yields >= RETURN_MAX_GIVE_WAYS && e.give_way == 0.0 {
        stand_at_post(&mut world.enemies[ei]);
        return;
    }
    if e.path.is_empty() && e.give_way == 0.0 {
        if dist(e.pos, home) <= ARRIVE_EPS {
            stand_at_post(&mut world.enemies[ei]);
            return;
        }
        if e.repath > 0.0 {
            return;
        }
        world.enemies[ei].repath = REPATH_INTERVAL;
        let path = find_path(world, world.enemies[ei].pos, home, MAX_PATH_NODES, None, None);
        let e = &mut world.enemies[ei];
        let Some(mut path) = path else {
            stand_at_post(e);
            return;
        };
        // findPath ends at the centre of the home tile; the post itself may lie off-centre.
        if path.last().is_none_or(|&l| dist(l, home) > ARRIVE_EPS) {
            path.push(home);
        }
        e.path = path;
    }
    if advance(world, ei, home) {
        stand_at_post(&mut world.enemies[ei]);
        return;
    }
    let e = &mut world.enemies[ei];
    if e.path.is_empty() && e.give_way == 0.0 && dist(e.pos, home) <= ARRIVE_EPS {
        stand_at_post(e);
    }
}

fn search(world: &mut World, ei: usize) {
    if can_see(world, ei) {
        let p = world.player.pos;
        let e = &mut world.enemies[ei];
        if order_kind(e) == Some(OrderId::Ambush) {
            e.order = None; // seen: the ambush is over
        }
        e.last_seen = Some(p);
        start_chase(e);
        return;
    }
    if follow_order(world, ei) {
        // While an order holds the search, its look-around timer stands at zero.
        world.enemies[ei].state_time = 0.0;
        return;
    }
    if world.alarm.active {
        alarm_search(world, ei);
        return;
    }
    let e = &mut world.enemies[ei];
    if e.state_time >= SEARCH_TIME {
        // A search the alarm switch-off restarted ends in a return to duty; any other ends where the enemy is.
        if e.return_home {
            return_to_duty(e);
        } else {
            set_state(e, AiState::Stand);
        }
        return;
    }
    e.angle = norm_angle(e.angle + SEARCH_TURN_SPEED * DT);
}

/// One AI tick for every enemy, in id order: perception, state transitions and movement. Partners alarmed this tick
/// become alerted after all enemies have run; enemies whose reaction ended with a switch in reach (and raiseAlarm
/// holders) compete for the one runner slot afterwards. A boss runs update_ratzenhuber; dogs he releases join the list
/// and run in the same tick.
pub fn update_enemies(world: &mut World) {
    let mut alarmed: Vec<usize> = Vec::new();
    let mut candidates: Vec<RunCandidate> = Vec::new();
    let mut i = 0;
    while i < world.enemies.len() {
        let ei = i;
        i += 1;
        world.enemies[ei].moved = false;
        if world.enemies[ei].state == AiState::Dead {
            continue;
        }
        expire_order(world, ei);
        let e = &mut world.enemies[ei];
        let before = e.state;
        e.repath = (e.repath - DT).max(0.0);
        e.cooldown = (e.cooldown - DT).max(0.0);
        if e.kind == ActorKind::Boss {
            // The boss runs his own machine, outside the alarm and partner logic.
            update_ratzenhuber(world, ei);
            let e = &mut world.enemies[ei];
            if e.state == before {
                e.state_time += DT;
            }
            continue;
        }
        match before {
            AiState::Stand | AiState::Patrol | AiState::Return => {
                if can_see(world, ei) {
                    become_alerted(world, ei, None);
                    if let Some(p) = by_id(world, world.enemies[ei].partner) {
                        alarmed.push(p);
                    }
                } else if before == AiState::Patrol {
                    patrol(world, ei);
                } else if before == AiState::Return {
                    walk_home(world, ei);
                }
            }
            AiState::Alerted => alerted(world, ei, &mut candidates),
            AiState::RunToAlarm => run_to_alarm(world, ei),
            AiState::Chase => chase(world, ei),
            AiState::Search => search(world, ei),
            AiState::Attack => {
                // Only sight starts an attack, so an ambusher in attack has seen the player: the order ends now.
                let e = &mut world.enemies[ei];
                if order_kind(e) == Some(OrderId::Ambush) {
                    e.order = None;
                }
                update_attack(world, ei);
            }
            AiState::Pain => update_pain(world, ei),
            AiState::Dead => {}
        }
        let e = &mut world.enemies[ei];
        if e.state == before {
            e.state_time += DT;
        }
    }
    // A squad order to raise the alarm sends a chasing or searching guard or soldier that could run for it into the
    // same competition. Losers keep their state; every holder's order ends here.
    let raisers = raise_alarm_holders(world);
    for &ri in &raisers {
        let st = world.enemies[ri].state;
        if (st != AiState::Chase && st != AiState::Search) || !may_run_for_alarm(world, ri) {
            continue;
        }
        if let Some(r) = alarm_route(world, ri) {
            candidates.push(RunCandidate { e: ri, goal: r.goal, path: r.path, length: r.length, ordered: true });
        }
    }
    if !raisers.is_empty() {
        // Stable, like Array.prototype.sort.
        candidates.sort_by_key(|c| c.e);
    }
    if !candidates.is_empty() {
        // Candidates are in id order, so a strict comparison sends ties to the lower id.
        let mut best = 0;
        for (k, c) in candidates.iter().enumerate() {
            if c.length < candidates[best].length - LEN_EPS {
                best = k;
            }
        }
        let free = !world.alarm.active && !runner_active(world);
        for (k, c) in candidates.into_iter().enumerate() {
            let e = &mut world.enemies[c.e];
            if k == best && free {
                set_state(e, AiState::RunToAlarm);
                e.run_to = Some(c.goal);
                e.path = c.path;
                e.repath = REPATH_INTERVAL;
            } else if !c.ordered {
                start_chase(e);
            }
        }
    }
    for &ri in &raisers {
        world.enemies[ri].order = None;
    }
    for p in alarmed {
        let e = &world.enemies[p];
        if is_on_duty(e) || e.state == AiState::Search {
            become_alerted(world, p, None);
        }
    }
}
