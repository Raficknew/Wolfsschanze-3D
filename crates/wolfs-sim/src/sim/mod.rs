//! The simulation (port of `src/sim`). Everything here is deterministic: no clocks, no platform randomness; all
//! randomness comes from `World::rng`.

pub mod actor_collision;
pub mod ai;
pub mod alarm;
pub mod decor_collision;
pub mod doors;
pub mod enemy;
pub mod flood;
pub mod hash;
pub mod movement;
pub mod noise;
pub mod pickups;
pub mod pushwalls;
pub mod tuning;
pub mod types;
pub mod use_;
pub mod weapons;
pub mod world;

pub use types::*;
pub use world::{DEFAULT_LOADOUT_HEALTH, create_world, default_loadout, step, take_events};
