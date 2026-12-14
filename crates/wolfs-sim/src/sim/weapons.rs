//! Port of `src/sim/weapons.ts`.
use super::{Command, Player, WeaponId, World};
use crate::core::Vec2;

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

pub fn weapon_spec(id: WeaponId) -> WeaponSpec {
    let _ = id;
    todo!()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HitscanResult {
    Enemy { id: usize, dist: f64 },
    Lamp { id: usize },
    Wall { dist: f64 },
}

pub fn hitscan(world: &World, from: Vec2, angle: f64, range: f64) -> HitscanResult {
    let _ = (world, from, angle, range);
    todo!()
}

/// Slot order of the player weapons (keys 1-4).
pub const SLOT_ORDER: [WeaponId; 4] = [WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg, WeaponId::Hmg];

pub fn cycle_target(p: &Player, dir: i8) -> WeaponId {
    let _ = (p, dir);
    todo!()
}
pub fn select_weapon(p: &mut Player, id: WeaponId) {
    let _ = (p, id);
    todo!()
}
pub fn update_player_weapon(world: &mut World, cmd: &Command) {
    let _ = (world, cmd);
    todo!()
}
