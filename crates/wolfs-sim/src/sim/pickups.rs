//! Port of `src/sim/pickups.ts`.
use super::tuning::{AMMO_MAX, AMMO_PICKUP, HEALTH_MAX, MEDKIT_HEAL, PICKUP_RADIUS, RATION_HEAL, WEAPON_PICKUP_AMMO};
use super::weapons::{SLOT_ORDER, select_weapon};
use super::{Pickup, Player, SimEvent, Status, WeaponId, World};
use crate::level::PickupKind;

fn heal(p: &mut Player, amount: i32) -> bool {
    if p.health >= HEALTH_MAX {
        return false;
    }
    p.health = HEALTH_MAX.min(p.health + amount);
    true
}

fn add_ammo(p: &mut Player, amount: i32) -> bool {
    if p.ammo >= AMMO_MAX {
        return false;
    }
    p.ammo = AMMO_MAX.min(p.ammo + amount);
    true
}

/// A new weapon is always taken and selected; an owned one only gives its ammo, and is left lying at AMMO_MAX.
fn take_weapon(p: &mut Player, id: WeaponId) -> bool {
    if p.weapons.contains(&id) {
        return add_ammo(p, WEAPON_PICKUP_AMMO);
    }
    p.weapons.push(id);
    p.weapons.sort_by_key(|w| SLOT_ORDER.iter().position(|s| s == w));
    p.ammo = AMMO_MAX.min(p.ammo + WEAPON_PICKUP_AMMO);
    select_weapon(p, id);
    true
}

/// Applies a pickup to the player; false if it is of no use now and stays where it lies.
fn apply(p: &mut Player, item: &Pickup) -> bool {
    match item.kind {
        PickupKind::Medkit => heal(p, MEDKIT_HEAL),
        PickupKind::Ration => heal(p, RATION_HEAL),
        PickupKind::Ammo => add_ammo(p, item.amount.unwrap_or(AMMO_PICKUP)),
        PickupKind::Lmg => take_weapon(p, WeaponId::Lmg),
        PickupKind::Hmg => take_weapon(p, WeaponId::Hmg),
        PickupKind::BrassKey => {
            p.keys.brass = true;
            true
        }
        PickupKind::IronKey => {
            p.keys.iron = true;
            true
        }
    }
}

/// The player takes every pickup within PICKUP_RADIUS of its centre that is of use now; each emits one `pickup`.
/// Only while playing.
pub fn update_pickups(world: &mut World) {
    if world.status != Status::Playing {
        return;
    }
    let r2 = PICKUP_RADIUS * PICKUP_RADIUS;
    for i in 0..world.pickups.len() {
        let item = &world.pickups[i];
        if item.taken {
            continue;
        }
        let dx = item.pos.x - world.player.pos.x;
        let dy = item.pos.y - world.player.pos.y;
        if dx * dx + dy * dy > r2 {
            continue;
        }
        let item = item.clone();
        if !apply(&mut world.player, &item) {
            continue;
        }
        world.pickups[i].taken = true;
        world.events.push(SimEvent::Pickup { kind: item.kind });
    }
}
