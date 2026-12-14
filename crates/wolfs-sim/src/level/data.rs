//! Level data (port of `src/level/levels`). Generated from the TypeScript levels; see the oracle exporter.
use super::LevelSource;

pub fn test_level() -> LevelSource {
    todo!("generate from src/level/levels/testLevel.ts")
}
pub fn level_1() -> LevelSource {
    todo!("generate from src/level/levels/level1.ts")
}
pub fn boss_arena_level() -> LevelSource {
    todo!("generate from src/level/levels/bossArena.ts")
}
/// Campaign levels in play order.
pub fn campaign() -> Vec<LevelSource> {
    vec![level_1()]
}
