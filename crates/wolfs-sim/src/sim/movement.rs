//! Port of `src/sim/movement.ts`.
use super::actor_collision::{Axis, Blocker, clamp_against_actors};
use super::decor_collision::clamp_against_decor;
use super::doors::is_passable;
use super::tuning::{ENEMY_RADIUS, MAX_SUBSTEP, PLAYER_RADIUS, PLAYER_SPEED};
use super::{Command, World};
use crate::core::{DT, Vec2, cos, fl, hypot, norm_angle, sin};

/// Which body moves: the player, or an enemy by index.
#[derive(Clone, Copy)]
enum Mover {
    Player,
    Enemy(usize),
}

/// A moving actor: a square of half-size `half` against walls and decor, a circle of `radius` against actors.
struct Body {
    mover: Mover,
    half: f64,
    radius: f64,
    /// First actor that shortened the move, if any.
    blocker: Option<Blocker>,
}

fn pos_of(world: &World, m: Mover) -> Vec2 {
    match m {
        Mover::Player => world.player.pos,
        Mover::Enemy(i) => world.enemies[i].pos,
    }
}

fn set_axis(world: &mut World, m: Mover, axis: Axis, v: f64) {
    let p = match m {
        Mover::Player => &mut world.player.pos,
        Mover::Enemy(i) => &mut world.enemies[i].pos,
    };
    match axis {
        Axis::X => p.x = v,
        Axis::Y => p.y = v,
    }
}

/// True if the whole tile stops a moving body: not passable (see is_passable). Solid decor collides by footprint.
pub fn is_blocked_tile(world: &World, tx: i32, ty: i32) -> bool {
    !is_passable(world, tx, ty)
}

/// Any blocking tile at coordinate `t` on `axis`, across the other-axis range o0..o1.
fn row_blocked(world: &World, axis: Axis, t: i32, o0: i32, o1: i32) -> bool {
    (o0..=o1).any(|o| if axis == Axis::X { is_blocked_tile(world, t, o) } else { is_blocked_tile(world, o, t) })
}

/// Moves the body centre along one axis by `d`; a newly entered blocking tile clamps the coordinate to its face.
/// Solid decor footprints and then living actors shorten the move further.
fn move_axis(world: &mut World, body: &mut Body, axis: Axis, d: f64) {
    let p = pos_of(world, body.mover);
    let r = body.half;
    let old = axis.of(p);
    let next = old + d;
    let other = axis.other(p);
    // Tiles overlapped by the box on the other axis (strict overlap: flush contact does not collide).
    let o0 = fl(other - r);
    let o1 = (other + r).ceil() as i32 - 1;
    let a0 = fl(next - r);
    let a1 = (next + r).ceil() as i32 - 1;
    let mut result = next;
    // Tiles already overlapped before the move: behind the centre they are being left (free to move away); ahead of
    // the centre, moving further in is refused. Only tiles newly entered clamp to their face.
    if d > 0.0 {
        let entered = (old + r).ceil() as i32;
        for t in a0..=a1 {
            if f64::from(t) + 0.5 <= old || !row_blocked(world, axis, t, o0, o1) {
                continue;
            }
            result = if t >= entered { f64::from(t) - r } else { old };
            break;
        }
    } else {
        let entered = fl(old - r) - 1;
        let mut t = a1;
        while t >= a0 {
            if f64::from(t) + 0.5 >= old || !row_blocked(world, axis, t, o0, o1) {
                t -= 1;
                continue;
            }
            result = if t <= entered { f64::from(t) + 1.0 + r } else { old };
            break;
        }
    }
    result = clamp_against_decor(world, p, r, axis, result);
    let self_ = match body.mover {
        Mover::Player => None,
        Mover::Enemy(i) => Some(i),
    };
    let c = clamp_against_actors(world, self_, p, body.radius, axis, result);
    if c.blocker.is_some() && body.blocker.is_none() {
        body.blocker = c.blocker;
    }
    set_axis(world, body.mover, axis, c.value);
}

/// Moves a body by (dx, dy) in sub-steps of at most MAX_SUBSTEP, axis-separated (x then y) for sliding.
fn move_body(world: &mut World, body: &mut Body, dx: f64, dy: f64) {
    let n = 1.0_f64.max((hypot(dx, dy) / MAX_SUBSTEP).ceil());
    let sx = dx / n;
    let sy = dy / n;
    for _ in 0..n as u32 {
        if sx != 0.0 {
            move_axis(world, body, Axis::X, sx);
        }
        if sy != 0.0 {
            move_axis(world, body, Axis::Y, sy);
        }
    }
}

/// Moves the player by (dx, dy): square body against walls, circle of PLAYER_RADIUS against living enemies.
pub fn move_player_by(world: &mut World, dx: f64, dy: f64) {
    let mut body = Body { mover: Mover::Player, half: PLAYER_RADIUS, radius: PLAYER_RADIUS, blocker: None };
    move_body(world, &mut body, dx, dy);
}

/// Moves enemy `ei`; returns the first actor that shortened the move.
pub fn move_enemy_by(world: &mut World, ei: usize, dx: f64, dy: f64) -> Option<Blocker> {
    let mut body = Body { mover: Mover::Enemy(ei), half: ENEMY_RADIUS, radius: ENEMY_RADIUS, blocker: None };
    move_body(world, &mut body, dx, dy);
    body.blocker
}

/// Applies turn and movement for one tick; `player.moved` tells whether the player actually moved.
pub fn move_player(world: &mut World, cmd: &Command) {
    let p = &mut world.player;
    p.angle = norm_angle(p.angle + cmd.turn);
    p.moved = false;
    if cmd.forward == 0 && cmd.strafe == 0 {
        return;
    }
    let c = cos(p.angle);
    let s = sin(p.angle);
    let (f, st) = (f64::from(cmd.forward), f64::from(cmd.strafe));
    let mut vx = f * c - st * s;
    let mut vy = f * s + st * c;
    if cmd.forward != 0 && cmd.strafe != 0 {
        vx *= std::f64::consts::FRAC_1_SQRT_2;
        vy *= std::f64::consts::FRAC_1_SQRT_2;
    }
    let before = p.pos;
    move_player_by(world, vx * PLAYER_SPEED * DT, vy * PLAYER_SPEED * DT);
    let after = world.player.pos;
    world.player.moved = after.x != before.x || after.y != before.y;
}
