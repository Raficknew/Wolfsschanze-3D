//! Port of `src/sim/world.ts`.
use std::rc::Rc;

use super::{Command, Loadout, SimEvent, WeaponId, World};
use crate::level::ParsedLevel;

pub const DEFAULT_LOADOUT_HEALTH: i32 = 100;

/// Health 100, ammo 16, knife and pistol, pistol in hand.
pub fn default_loadout() -> Loadout {
    Loadout { health: DEFAULT_LOADOUT_HEALTH, ammo: 16, weapons: vec![WeaponId::Knife, WeaponId::Pistol], current: WeaponId::Pistol }
}

pub fn create_world(level: Rc<ParsedLevel>, seed: u32, loadout: &Loadout) -> World {
    let _ = (level, seed, loadout);
    todo!()
}
/// Advances the simulation by one fixed tick.
pub fn step(world: &mut World, cmd: &Command) {
    let _ = (world, cmd);
    todo!()
}
/// Returns the pending events and leaves the list empty.
pub fn take_events(world: &mut World) -> Vec<SimEvent> {
    std::mem::take(&mut world.events)
}
