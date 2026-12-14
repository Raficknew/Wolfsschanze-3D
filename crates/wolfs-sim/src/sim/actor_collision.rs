//! Port of `src/sim/actorCollision.ts`.
use super::World;
use crate::core::Vec2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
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

/// `self_` is the moving enemy, or None for the player.
pub fn clamp_against_actors(world: &World, self_: Option<usize>, pos: crate::core::Vec2, r: f64, axis: Axis, to: f64) -> AxisClamp {
    let _ = (world, self_, pos, r, axis, to, Vec2::default());
    todo!()
}
