//! Helpers shared by the AI tests (`tests/ai_*.rs`): small inline levels and worlds, as the TS tests build them.
#![allow(dead_code)]

use std::rc::Rc;

use wolfs_sim::core::Vec2;
use wolfs_sim::level::{
    Arena, BossId, DecorObject, DecorSprite, EnemyKind, Facing, LevelObject, LevelSource, PickupKind, PlayerStart,
    parse_level,
};
use wolfs_sim::sim::{Loadout, World, create_world, default_loadout};

pub fn v(x: f64, y: f64) -> Vec2 {
    Vec2::new(x, y)
}

pub fn source(grid: &[&str], objects: Vec<LevelObject>, player: (f64, f64, Facing)) -> LevelSource {
    LevelSource {
        id: "t".into(),
        name: "T".into(),
        grid: grid.iter().map(|r| (*r).to_string()).collect(),
        objects,
        player: PlayerStart { x: player.0, y: player.1, facing: player.2 },
    }
}

/// createWorld(parseLevel({grid, objects, player}), seed, loadout).
pub fn world_with(grid: &[&str], objects: Vec<LevelObject>, player: (f64, f64, Facing), seed: u32, loadout: &Loadout) -> World {
    create_world(Rc::new(parse_level(source(grid, objects, player)).expect("level parses")), seed, loadout)
}

/// The TS tests' usual `mk`: player start (1, 1) facing E, seed 1, DEFAULT_LOADOUT.
pub fn mk(grid: &[&str], objects: Vec<LevelObject>) -> World {
    world_with(grid, objects, (1.0, 1.0, Facing::E), 1, &default_loadout())
}

pub fn enemy(kind: EnemyKind, x: f64, y: f64, facing: Facing) -> LevelObject {
    LevelObject::Enemy { kind, x, y, facing, patrol: Vec::new() }
}

pub fn guard(x: f64, y: f64, facing: Facing) -> LevelObject {
    enemy(EnemyKind::Guard, x, y, facing)
}

pub fn patrol(kind: EnemyKind, x: f64, y: f64, facing: Facing, wps: &[(f64, f64)]) -> LevelObject {
    LevelObject::Enemy { kind, x, y, facing, patrol: wps.iter().map(|&(x, y)| v(x, y)).collect() }
}

pub fn boss(x: f64, y: f64, facing: Facing, arena: (i32, i32, i32, i32)) -> LevelObject {
    LevelObject::Boss {
        id: BossId::Ratzenhuber,
        x,
        y,
        facing,
        arena: Arena { x0: arena.0, y0: arena.1, x1: arena.2, y1: arena.3 },
    }
}

pub fn decor(sprite: DecorSprite, x: f64, y: f64, solid: bool) -> LevelObject {
    LevelObject::Decor(DecorObject { sprite, x, y, solid, facing: None })
}

pub fn pickup(kind: PickupKind, x: f64, y: f64) -> LevelObject {
    LevelObject::Pickup { kind, x, y }
}

pub fn tile_of(p: Vec2) -> (i32, i32) {
    (p.x.floor() as i32, p.y.floor() as i32)
}
