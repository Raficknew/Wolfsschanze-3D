//! The autosave (port of `src/game/save.ts`). The JSON is byte-compatible with the TypeScript game's, so a save
//! written by either is read by the other.

use serde_json::Value;
use wolfs_sim::sim::tuning::{AMMO_MAX, HEALTH_MAX};
use wolfs_sim::sim::{Loadout, WeaponId};

use crate::jsnum::js_str;
use crate::store::Store;

/// localStorage key of the autosave.
pub const SAVE_KEY: &str = "wolfsschanze.save.v1";

/// Written at the start of every level: which level, and what the player carried into it. Version is always 1.
#[derive(Clone, Debug, PartialEq)]
pub struct SaveData {
    pub level_index: usize,
    pub loadout: Loadout,
}

pub fn weapon_name(w: WeaponId) -> &'static str {
    match w {
        WeaponId::Knife => "knife",
        WeaponId::Pistol => "pistol",
        WeaponId::Lmg => "lmg",
        WeaponId::Hmg => "hmg",
    }
}

pub fn weapon_from_name(s: &str) -> Option<WeaponId> {
    Some(match s {
        "knife" => WeaponId::Knife,
        "pistol" => WeaponId::Pistol,
        "lmg" => WeaponId::Lmg,
        "hmg" => WeaponId::Hmg,
        _ => return None,
    })
}

/// An integer in [min, max] (`Number.isInteger`: 3.0 counts, 3.5 does not).
fn int_in(v: &Value, min: f64, max: f64) -> Option<i64> {
    let n = v.as_f64()?;
    (n.fract() == 0.0 && n >= min && n <= max).then_some(n as i64)
}

fn parse_loadout(v: &Value) -> Option<Loadout> {
    let o = v.as_object()?;
    let health = int_in(o.get("health")?, 1.0, f64::from(HEALTH_MAX))? as i32;
    let ammo = int_in(o.get("ammo")?, 0.0, f64::from(AMMO_MAX))? as i32;
    let mut weapons = Vec::new();
    for w in o.get("weapons")?.as_array()? {
        let w = weapon_from_name(w.as_str()?)?;
        if weapons.contains(&w) {
            return None;
        }
        weapons.push(w);
    }
    let current = weapon_from_name(o.get("current")?.as_str()?)?;
    if !weapons.contains(&current) {
        return None;
    }
    Some(Loadout { health, ammo, weapons, current })
}

/// Reads the autosave. None when there is none, when the store fails, and when any field is invalid: version 1,
/// `levelIndex` an integer in [0, level_count), health 1..HEALTH_MAX, ammo 0..AMMO_MAX, weapons distinct known ids
/// and `current` one of them.
pub fn load_save(store: &dyn Store, level_count: usize) -> Option<SaveData> {
    let raw = store.get(SAVE_KEY).ok()??;
    if raw.is_empty() {
        return None;
    }
    let v: Value = serde_json::from_str(&raw).ok()?;
    let o = v.as_object()?;
    if o.get("version")?.as_f64()? != 1.0 {
        return None;
    }
    let li = o.get("levelIndex")?.as_f64()?;
    if li.fract() != 0.0 || li < 0.0 || li >= level_count as f64 {
        return None;
    }
    let loadout = parse_loadout(o.get("loadout")?)?;
    Some(SaveData { level_index: li as usize, loadout })
}

/// `JSON.stringify(save)` of the TypeScript game, key order included.
pub fn save_json(s: &SaveData) -> String {
    let l = &s.loadout;
    let weapons: Vec<String> = l.weapons.iter().map(|w| js_str(weapon_name(*w))).collect();
    format!(
        "{{\"version\":1,\"levelIndex\":{},\"loadout\":{{\"health\":{},\"ammo\":{},\"weapons\":[{}],\"current\":{}}}}}",
        s.level_index,
        l.health,
        l.ammo,
        weapons.join(","),
        js_str(weapon_name(l.current)),
    )
}

/// Writes the autosave; a failing store is ignored.
pub fn write_save(store: &mut dyn Store, s: &SaveData) {
    let _ = store.set(SAVE_KEY, &save_json(s));
}

/// Removes the autosave after the episode is done: the store has no delete, so it writes an empty value, which
/// load_save reads as no save.
pub fn clear_save(store: &mut dyn Store) {
    let _ = store.set(SAVE_KEY, "");
}
