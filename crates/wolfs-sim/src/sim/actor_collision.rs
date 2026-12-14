//! Port of `src/sim/actorCollision.ts`.
use super::tuning::{ENEMY_RADIUS, PLAYER_RADIUS};
use super::{AiState, World};
use crate::core::Vec2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
}

impl Axis {
    /// The coordinate of `p` along this axis.
    pub fn of(self, p: Vec2) -> f64 {
        match self {
            Axis::X => p.x,
            Axis::Y => p.y,
        }
    }

    /// The coordinate of `p` along the other axis.
    pub fn other(self, p: Vec2) -> f64 {
        match self {
            Axis::X => p.y,
            Axis::Y => p.x,
        }
    }
}

/// What stopped a move: the player or an enemy id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocker {
    Player,
    Enemy(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AxisClamp {
    pub value: f64,
    pub blocker: Option<Blocker>,
}

/// Limits a move of `pos` along `axis` to the coordinate `to` so that the mover's circle (radius `r`) does not run
/// into another living actor: the player unless the mover is the player (`self_ == None`), and every living enemy
/// other than `self_`. Dead enemies never block. A move that starts inside an overlap is allowed when it leads away
/// from the other centre along the axis and refused when it leads deeper.
pub fn clamp_against_actors(world: &World, self_: Option<usize>, pos: Vec2, r: f64, axis: Axis, to: f64) -> AxisClamp {
    let from = axis.of(pos);
    let mut out = AxisClamp { value: to, blocker: None };
    if to == from {
        return out;
    }
    let other = axis.other(pos);
    let forward = to > from;

    let mut test = |c: Vec2, cr: f64, who: Blocker| {
        let sum = r + cr;
        let o = other - axis.other(c);
        if o.abs() >= sum {
            return;
        }
        let ca = axis.of(c);
        let half = (sum * sum - o * o).sqrt();
        let limit;
        if from > ca - half && from < ca + half {
            // Already overlapping: refuse only a move towards the other centre.
            if (to - from) * (ca - from) <= 0.0 {
                return;
            }
            limit = from;
        } else if forward {
            if from > ca {
                return;
            }
            limit = ca - half;
        } else {
            if from < ca {
                return;
            }
            limit = ca + half;
        }
        if if forward { limit < out.value } else { limit > out.value } {
            out.value = limit;
            out.blocker = Some(who);
        }
    };

    if self_.is_some() {
        test(world.player.pos, PLAYER_RADIUS, Blocker::Player);
    }
    for e in &world.enemies {
        if Some(e.id) == self_ || e.state == AiState::Dead {
            continue;
        }
        test(e.pos, ENEMY_RADIUS, Blocker::Enemy(e.id));
    }
    out
}
