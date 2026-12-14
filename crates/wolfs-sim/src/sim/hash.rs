//! Hash of all mutable simulation state (the Rust counterpart of `src/sim/hash.ts`; not the same digits).
use std::fmt::Write;

use super::World;

/// 32-bit FNV-1a over the bytes of `s`, as 8 hex digits.
fn fnv1a(s: &str) -> String {
    let mut h: u32 = 0x811c_9dc5;
    for b in s.bytes() {
        h ^= u32::from(b);
        h = h.wrapping_mul(0x0100_0193);
    }
    format!("{h:08x}")
}

/// FNV-1a over a canonical dump of every mutable World field (level and events excluded; the rng by its state, the
/// grid by its size and tiles), as 8 hex digits. `{:?}` prints every f64 so that it round-trips, so equal hashes
/// mean equal state. Every field of the state structs is covered automatically through their Debug impls.
pub fn hash_world(world: &World) -> String {
    let World {
        tick,
        rng,
        level: _,
        grid,
        player,
        enemies,
        doors,
        pushwalls,
        pickups,
        lights,
        alarm,
        player_shots,
        events: _,
        status,
        stats,
    } = world;
    let mut s = String::new();
    let _ = write!(
        s,
        "{tick:?}|{:?}|{:?}|{:?}|{player:?}|{enemies:?}|{doors:?}|{pushwalls:?}|{pickups:?}|{lights:?}|{alarm:?}|\
         {player_shots:?}|{status:?}|{stats:?}",
        rng.state(),
        (grid.width, grid.height),
        grid.tiles(),
    );
    fnv1a(&s)
}
