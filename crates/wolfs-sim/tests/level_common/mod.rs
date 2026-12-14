//! Helpers shared by the level_*.rs tests.
#![allow(dead_code)]

use wolfs_sim::level::{Facing, LevelObject, LevelSource, ParsedLevel, PlayerStart, parse_level};

/// A test level source with the player at (1.5, 1.5) facing east and no objects.
pub fn src(grid: &[&str]) -> LevelSource {
    LevelSource {
        id: "t".into(),
        name: "Test".into(),
        grid: grid.iter().map(|r| (*r).to_string()).collect(),
        objects: Vec::new(),
        player: PlayerStart { x: 1.5, y: 1.5, facing: Facing::E },
    }
}

pub fn with_objects(mut s: LevelSource, objects: Vec<LevelObject>) -> LevelSource {
    s.objects = objects;
    s
}

pub fn with_player(mut s: LevelSource, x: f64, y: f64, facing: Facing) -> LevelSource {
    s.player = PlayerStart { x, y, facing };
    s
}

pub fn parse(s: LevelSource) -> ParsedLevel {
    parse_level(s).expect("level parses")
}
