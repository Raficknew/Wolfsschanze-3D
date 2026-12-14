//! Port of `src/sim/ai/tactics.ts`.
use super::pathfind::is_walkable;
use super::perception::line_of_sight;
use super::state::is_fighting_state;
use crate::core::{DT, Vec2, atan2, fl, hypot, js_round};
use crate::level::Tile;
use crate::sim::flood::flood;
use crate::sim::tuning::{
    AGGR_HOLD, AMBUSH_DOOR_STEPS, AMBUSH_WAIT_DIST, CHASE_HOLD_DIST, FLANK_DIST, FLANK_FLOOD_MARGIN, ORDER_TTL,
};
use crate::sim::{ActiveOrder, ActorKind, AiState, Enemy, Lock, ORDER_IDS, OrderId, SimEvent, SquadAdvice, World};

/// The boss and the dogs he releases never form or join a squad.
fn in_squads(e: &Enemy) -> bool {
    e.kind != ActorKind::Boss && e.owner.is_none()
}

fn fighting(e: &Enemy) -> bool {
    in_squads(e) && is_fighting_state(e.state)
}

/// An alert pair is one squad named after its lower id (also after one died); a lone enemy is its own.
pub fn squad_of(e: &Enemy) -> usize {
    match e.partner {
        None => e.id,
        Some(p) => e.id.min(p),
    }
}

/// Ids of the squads with at least one living member in a fight, ascending.
pub fn squads(world: &World) -> Vec<usize> {
    let mut ids: Vec<usize> = world.enemies.iter().filter(|e| fighting(e)).map(squad_of).collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

fn weight(v: f64) -> f64 {
    if v.is_finite() && v > 0.0 { v } else { 0.0 }
}

/// One draw from raw weights with a single rng value over the cumulative distribution in index order; None without a
/// draw when nothing positive and finite is left.
fn draw(world: &mut World, weights: &[f64]) -> Option<usize> {
    let mut sum = 0.0;
    for w in weights {
        sum += w;
    }
    // Weights are finite and non-negative, so `sum` is never NaN.
    if sum <= 0.0 || !sum.is_finite() {
        return None;
    }
    let r = world.rng.next() * sum;
    let mut acc = 0.0;
    let mut last = None;
    for (i, &w) in weights.iter().enumerate() {
        if w <= 0.0 {
            continue;
        }
        acc += w;
        last = Some(i);
        if r < acc {
            return Some(i);
        }
    }
    last // rounding left r at the very top
}

/// Applies the tactical model's advice: only the first advice per fighting squad counts; one rng value draws the order
/// and, for a valid aggression triple, one more the aggression (else normal). Each draw emits `orderChosen`. Hold
/// clears the fighting members' orders; any other order is given to them for ORDER_TTL seconds.
pub fn apply_advice(world: &mut World, advice: &[SquadAdvice]) {
    let mut open = squads(world);
    for a in advice {
        let Some(pos) = open.iter().position(|&s| s == a.squad) else { continue };
        open.remove(pos);
        let weights: Vec<f64> = a.order.iter().map(|&w| weight(w)).collect();
        let Some(pick) = draw(world, &weights) else { continue };
        let kind = ORDER_IDS[pick];
        let agg = match a.aggression {
            Some(triple) => draw(world, &triple.map(weight)),
            None => None,
        };
        let aggression = agg.unwrap_or(1) as u8;
        let until = world.tick + js_round(ORDER_TTL / DT) as i64;
        for e in world.enemies.iter_mut() {
            if !fighting(e) || squad_of(e) != a.squad {
                continue;
            }
            if kind == OrderId::Hold {
                e.order = None;
            } else {
                e.order = Some(ActiveOrder { kind, aggression, target: None, face: None, until });
            }
        }
        world.events.push(SimEvent::OrderChosen { squad: a.squad, order: kind });
    }
}

/// Ends enemy `ei`'s order once the world reaches its `until` tick.
pub fn expire_order(world: &mut World, ei: usize) {
    let tick = world.tick;
    let e = &mut world.enemies[ei];
    if e.order.as_ref().is_some_and(|o| tick >= o.until) {
        e.order = None;
    }
}

/// Distance at which a chasing guard or soldier holds: push scales CHASE_HOLD_DIST by its aggression, fallBack holds
/// at the cautious distance; anything else CHASE_HOLD_DIST.
pub fn chase_hold_dist(e: &Enemy) -> f64 {
    match &e.order {
        Some(o) if o.kind == OrderId::Push => CHASE_HOLD_DIST * AGGR_HOLD[o.aggression as usize],
        Some(o) if o.kind == OrderId::FallBack => CHASE_HOLD_DIST * AGGR_HOLD[0],
        _ => CHASE_HOLD_DIST,
    }
}

/// Index of `e`'s alert partner, if it has one and it is alive.
fn living_partner(world: &World, e: &Enemy) -> Option<usize> {
    let p = e.partner?;
    let partner = world.enemies.get(p)?;
    (partner.state != AiState::Dead).then_some(p)
}

/// 4-neighbour offsets in the order east, south, west, north.
const SIDES: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

/// Two distances to the threat closer than this count as a tie.
const DIST_EPS: f64 = 1e-9;

fn centre(x: i32, y: i32) -> Vec2 {
    Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5)
}

/// Where a fallBack leads: one rally point per squad (see the TS doc of fallBackTarget). None when no spot beside the
/// rally exists; the centre of the home tile when the partner is dead or missing.
pub fn fall_back_target(world: &World, ei: usize) -> Option<Vec2> {
    let e = &world.enemies[ei];
    let Some(pi) = living_partner(world, e) else {
        return Some(centre(fl(e.home.pos.x), fl(e.home.pos.y)));
    };
    let partner = &world.enemies[pi];
    let threat = e.last_seen.or(partner.last_seen);
    let planned = match &partner.order {
        Some(o) if o.kind == OrderId::FallBack => o.target,
        _ => None,
    };
    if planned.is_none()
        && let Some(t) = threat
    {
        let mine = hypot(e.pos.x - t.x, e.pos.y - t.y);
        let theirs = hypot(partner.pos.x - t.x, partner.pos.y - t.y);
        let holds = mine > theirs + DIST_EPS || ((mine - theirs).abs() <= DIST_EPS && e.id < partner.id);
        if holds {
            return Some(centre(fl(e.pos.x), fl(e.pos.y)));
        }
    }
    beside_rally(world, ei, planned.unwrap_or(partner.pos), threat)
}

/// The tile beside `rally` that enemy `ei` falls back to, or None.
fn beside_rally(world: &World, ei: usize, rally: Vec2, threat: Option<Vec2>) -> Option<Vec2> {
    let e = &world.enemies[ei];
    let (width, height) = (world.grid.width, world.grid.height);
    let tx = fl(rally.x);
    let ty = fl(rally.y);
    let ex = fl(e.pos.x);
    let ey = fl(e.pos.y);
    let threat_tile = |x: i32, y: i32| threat.is_some_and(|t| x == fl(t.x) && y == fl(t.y));
    let to_threat = |p: Vec2| match threat {
        Some(t) => hypot(p.x - t.x, p.y - t.y),
        None => f64::INFINITY,
    };
    let reach = flood(world, e.pos, width * height, |x, y| is_walkable(world, x, y));
    let now = to_threat(e.pos);
    let mut best: Option<Vec2> = None;
    let mut best_d = f64::INFINITY;
    let mut best_back = false;
    for (ox, oy) in SIDES {
        let x = tx + ox;
        let y = ty + oy;
        if x < 0 || y < 0 || x >= width || y >= height {
            continue;
        }
        if !is_walkable(world, x, y) || world.grid.tile(x, y) != Tile::Empty || threat_tile(x, y) {
            continue;
        }
        if reach[(y * width + x) as usize] < 0 {
            continue;
        }
        let c = centre(x, y);
        if x == ex && y == ey {
            return Some(c);
        }
        // A tile not nearer the threat than `e` is now always beats one that is.
        let back = to_threat(c) >= now; // distances are never NaN
        let d = hypot(c.x - e.pos.x, c.y - e.pos.y);
        if (back && !best_back) || (back == best_back && d < best_d) {
            best = Some(c);
            best_d = d;
            best_back = back;
        }
    }
    best
}

/// Two flank angles closer than this count as a tie (row-major order then decides).
const ANGLE_EPS: f64 = 1e-9;

/// Where a flank leads (see the TS doc of flankTarget). None without a candidate.
pub fn flank_target(world: &World, ei: usize, last_seen: Vec2) -> Option<Vec2> {
    let e = &world.enemies[ei];
    let (width, height) = (world.grid.width, world.grid.height);
    let lx = fl(last_seen.x);
    let ly = fl(last_seen.y);
    let c = centre(lx, ly);
    let r = living_partner(world, e).map_or(e.pos, |p| world.enemies[p].pos);
    let rx = r.x - c.x;
    let ry = r.y - c.y;
    let (near, far) = FLANK_DIST;
    let far_i = far as i32;
    let radius = far.max(hypot(e.pos.x - c.x, e.pos.y - c.y)) + FLANK_FLOOD_MARGIN;
    let reach = flood(world, e.pos, width * height, |x, y| {
        hypot(f64::from(x) + 0.5 - c.x, f64::from(y) + 0.5 - c.y) <= radius && is_walkable(world, x, y)
    });
    let mut best: Option<Vec2> = None;
    let mut best_angle = f64::NEG_INFINITY;
    for y in 0.max(ly - far_i)..=(height - 1).min(ly + far_i) {
        for x in 0.max(lx - far_i)..=(width - 1).min(lx + far_i) {
            if reach[(y * width + x) as usize] < 0 || world.grid.tile(x, y) != Tile::Empty || (x == lx && y == ly) {
                continue;
            }
            let t = centre(x, y);
            let tx = t.x - c.x;
            let ty = t.y - c.y;
            let d = hypot(tx, ty);
            if d < near || d > far || !line_of_sight(world, t, c) {
                continue;
            }
            let angle = atan2((tx * ry - ty * rx).abs(), tx * rx + ty * ry);
            if angle > best_angle + ANGLE_EPS {
                best = Some(t);
                best_angle = angle;
            }
        }
    }
    best
}

/// True if the tile is where `e` last saw the player, where a living enemy other than `e` stands, or the target of the
/// living partner's order.
fn taken(world: &World, ei: usize, x: i32, y: i32) -> bool {
    let e = &world.enemies[ei];
    let on = |p: Option<Vec2>| p.is_some_and(|p| fl(p.x) == x && fl(p.y) == y);
    let partner_target = living_partner(world, e).and_then(|p| world.enemies[p].order.as_ref().and_then(|o| o.target));
    on(e.last_seen)
        || on(partner_target)
        || world.enemies.iter().any(|o| o.id != e.id && o.state != AiState::Dead && on(Some(o.pos)))
}

/// Where an ambush waits and the door tile centre it faces (see the TS doc of ambushSpot). None without a door or a
/// walkable spot.
pub fn ambush_spot(world: &World, ei: usize) -> Option<(Vec2, Vec2)> {
    let e = &world.enemies[ei];
    let (width, height) = (world.grid.width, world.grid.height);
    let walk = |x: i32, y: i32| is_walkable(world, x, y);
    let near = flood(world, e.pos, AMBUSH_DOOR_STEPS, walk);
    let mut seen: Option<Vec<i16>> = None;
    let mut door: Option<(i32, i32)> = None;
    let mut door_steps = f64::INFINITY;
    let mut doors: Vec<_> = world.doors.iter().collect();
    doors.sort_by(|a, b| a.y.cmp(&b.y).then(a.x.cmp(&b.x)));
    for d in doors {
        if d.lock != Lock::None || near[(d.y * width + d.x) as usize] < 0 {
            continue;
        }
        let seen = seen.get_or_insert_with(|| flood(world, e.last_seen.unwrap_or(e.pos), width * height, walk));
        let s = seen[(d.y * width + d.x) as usize];
        let steps = if s < 0 { f64::INFINITY } else { f64::from(s) };
        if door.is_none() || steps < door_steps {
            door = Some((d.x, d.y));
            door_steps = steps;
        }
    }
    let (dx, dy) = door?;
    let along_x = world.grid.tile(dx, dy - 1) != Tile::Empty && world.grid.tile(dx, dy + 1) != Tile::Empty;
    let (ax, ay) = if along_x { (1, 0) } else { (0, 1) };
    let mine = flood(world, e.pos, AMBUSH_DOOR_STEPS, |x, y| !(x == dx && y == dy) && walk(x, y));
    let at = |x: i32, y: i32| -> i32 {
        if x < 0 || y < 0 || x >= width || y >= height { -1 } else { i32::from(mine[(y * width + x) as usize]) }
    };
    let mut side = 0;
    let mut side_steps = i32::MAX;
    for s in [-1, 1] {
        let v = at(dx + s * ax, dy + s * ay);
        if v >= 0 && v < side_steps {
            side = s;
            side_steps = v;
        }
    }
    if side == 0 {
        return None;
    }
    let floor = |x: i32, y: i32| world.grid.tile(x, y) == Tile::Empty && walk(x, y);
    let fx = dx + side * ax * AMBUSH_WAIT_DIST;
    let fy = dy + side * ay * AMBUSH_WAIT_DIST;
    let nx = dx + side * ax;
    let ny = dy + side * ay;
    let face = centre(dx, dy);
    if floor(fx, fy) && !taken(world, ei, fx, fy) {
        return Some((centre(fx, fy), face));
    }
    let partner_target = living_partner(world, e).and_then(|p| world.enemies[p].order.as_ref().and_then(|o| o.target));
    let partners = partner_target.is_some_and(|t| fl(t.x) == nx && fl(t.y) == ny);
    if floor(nx, ny) && !partners {
        return Some((centre(nx, ny), face));
    }
    None
}
