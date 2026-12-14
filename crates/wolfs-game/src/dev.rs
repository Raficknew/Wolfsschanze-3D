//! Dev flags and cheats as pure functions (port of `src/game/dev.ts`, `src/dev/loadout.ts` and `src/dev/level.ts`).

use wolfs_sim::sim::tuning::AMMO_MAX;
use wolfs_sim::sim::{Loadout, Player, WeaponId};

/// A decoded URL query (`location.search`), as URLSearchParams reads it: `+` is a space, percent escapes decoded.
pub fn query_params(search: &str) -> Vec<(String, String)> {
    let s = search.strip_prefix('?').unwrap_or(search);
    s.split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            (decode(k), decode(v))
        })
        .collect()
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                match u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("zz"), 16) {
                    Ok(v) => {
                        out.push(v);
                        i += 2;
                    }
                    Err(_) => out.push(b'%'),
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn has(params: &[(String, String)], k: &str) -> bool {
    params.iter().any(|(n, _)| n == k)
}

/// The first value of `k`, as URLSearchParams.get.
pub fn param<'a>(params: &'a [(String, String)], k: &str) -> Option<&'a str> {
    params.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DevFlags {
    pub enabled: bool,
    pub sprites: bool,
}

/// `?dev` (any value) enables dev codes, `?dev=sprites` also the sprite sheet.
pub fn dev_flags(search: &str) -> DevFlags {
    let p = query_params(search);
    DevFlags { enabled: has(&p, "dev"), sprites: param(&p, "dev") == Some("sprites") }
}

/// `?give=all`: the dev loadout (every weapon, a full ammo pool, the pistol in hand); None otherwise.
pub fn dev_loadout(search: &str) -> Option<Loadout> {
    let p = query_params(search);
    (param(&p, "give") == Some("all")).then(|| Loadout {
        health: wolfs_sim::sim::DEFAULT_LOADOUT_HEALTH,
        ammo: AMMO_MAX,
        weapons: vec![WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg, WeaponId::Hmg],
        current: WeaponId::Pistol,
    })
}

/// Which levels a page plays: the campaign, or the boss arena alone for `?level=boss`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DevLevels {
    Campaign,
    BossArena,
}

pub fn dev_levels(search: &str) -> DevLevels {
    let p = query_params(search);
    if param(&p, "level") == Some("boss") { DevLevels::BossArena } else { DevLevels::Campaign }
}

/// Whether a session saves to the page's memory store (dev loadout, dev levels or `?dev`) instead of the real one.
pub fn session_uses_memory_store(loadout: bool, levels: bool, dev: bool) -> bool {
    loadout || levels || dev
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DevCheat {
    GiveAll,
    God,
    FrameTime,
    TacticsLog,
}

/// The cheat of key `code`: F1-F4, and only when dev is enabled.
pub fn dev_cheat(code: &str, enabled: bool) -> Option<DevCheat> {
    if !enabled {
        return None;
    }
    match code {
        "F1" => Some(DevCheat::GiveAll),
        "F2" => Some(DevCheat::God),
        "F3" => Some(DevCheat::FrameTime),
        "F4" => Some(DevCheat::TacticsLog),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    Sprites,
    Game,
}

/// What the page runs: the sprite sheet for `?dev=sprites`, the game for anything else.
pub fn entry_for(search: &str) -> Entry {
    if dev_flags(search).sprites { Entry::Sprites } else { Entry::Game }
}

/// F1: every weapon in slot order and a full ammo pool; the weapon in hand stays.
pub fn give_all(p: &mut Player) {
    p.weapons = vec![WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg, WeaponId::Hmg];
    p.ammo = AMMO_MAX;
}

/// F2: flips god mode and returns the new value.
pub fn toggle_god(p: &mut Player) -> bool {
    p.god = !p.god;
    p.god
}

/// F3 readout: frame time smoothed over about ten frames; `prev` 0 starts at the first sample.
pub fn smooth_frame_ms(prev: f64, ms: f64) -> f64 {
    if prev == 0.0 { ms } else { prev + (ms - prev) * 0.1 }
}
