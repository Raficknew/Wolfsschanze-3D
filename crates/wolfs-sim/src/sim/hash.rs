//! Hash of all mutable simulation state (the Rust counterpart of `src/sim/hash.ts`; not the same digits).
use super::World;

/// FNV-1a over a canonical dump of every mutable World field (level and events excluded), as 8 hex digits.
pub fn hash_world(world: &World) -> String {
    let _ = world;
    todo!()
}
