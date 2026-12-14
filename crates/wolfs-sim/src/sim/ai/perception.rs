//! Port of `src/sim/ai/perception.ts`.
use crate::core::{Vec2, cos, fl, sin};
use crate::sim::doors::is_passable;
use crate::sim::tuning::{VIEW_HALF_ANGLE, VIEW_RANGE};
use crate::sim::{AiState, World};

/// Grid line of sight from `a` to `b` (grid DDA). Blocked by every tile that is not passable; the tiles holding the
/// two end points do not block. A line through the exact corner of two tiles is blocked if either of them blocks.
/// Actors and decor never block sight.
pub fn line_of_sight(world: &World, a: Vec2, b: Vec2) -> bool {
    let mut tx = fl(a.x);
    let mut ty = fl(a.y);
    let ex = fl(b.x);
    let ey = fl(b.y);
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let step_x = if dx > 0.0 { 1 } else { -1 };
    let step_y = if dy > 0.0 { 1 } else { -1 };
    let delta_x = if dx == 0.0 { f64::INFINITY } else { (1.0 / dx).abs() };
    let delta_y = if dy == 0.0 { f64::INFINITY } else { (1.0 / dy).abs() };
    let txf = f64::from(tx);
    let tyf = f64::from(ty);
    let mut t_max_x = if dx == 0.0 {
        f64::INFINITY
    } else {
        (if dx > 0.0 { txf + 1.0 - a.x } else { a.x - txf }) * delta_x
    };
    let mut t_max_y = if dy == 0.0 {
        f64::INFINITY
    } else {
        (if dy > 0.0 { tyf + 1.0 - a.y } else { a.y - tyf }) * delta_y
    };
    // Upper bound on tiles visited; guards against float drift missing the end tile.
    let mut budget = (ex - tx).abs() + (ey - ty).abs() + 2;
    let blocks = |x: i32, y: i32| !(x == ex && y == ey) && !is_passable(world, x, y);

    while tx != ex || ty != ey {
        // `budget-- > 0`: test, then decrement.
        let ok = budget > 0;
        budget -= 1;
        if !ok {
            break;
        }
        if t_max_x < t_max_y {
            tx += step_x;
            t_max_x += delta_x;
        } else if t_max_y < t_max_x {
            ty += step_y;
            t_max_y += delta_y;
        } else {
            if blocks(tx + step_x, ty) || blocks(tx, ty + step_y) {
                return false;
            }
            tx += step_x;
            ty += step_y;
            t_max_x += delta_x;
            t_max_y += delta_y;
        }
        if blocks(tx, ty) {
            return false;
        }
    }
    true
}

/// True if living enemy `ei` sees the player: within VIEW_RANGE, within VIEW_HALF_ANGLE of its facing, and with grid
/// line of sight.
pub fn can_see(world: &World, ei: usize) -> bool {
    let e = &world.enemies[ei];
    if e.state == AiState::Dead {
        return false;
    }
    let p = world.player.pos;
    let dx = p.x - e.pos.x;
    let dy = p.y - e.pos.y;
    let d2 = dx * dx + dy * dy;
    if d2 > VIEW_RANGE * VIEW_RANGE {
        return false;
    }
    if cos(e.angle) * dx + sin(e.angle) * dy < cos(VIEW_HALF_ANGLE) * d2.sqrt() {
        return false;
    }
    line_of_sight(world, e.pos, p)
}
