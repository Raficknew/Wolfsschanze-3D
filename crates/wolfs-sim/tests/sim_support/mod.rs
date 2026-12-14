//! Helpers shared by the sim_* integration tests (ports of the helpers in tests/sim/*.test.ts).
#![allow(dead_code)]

use std::rc::Rc;

use wolfs_sim::core::{Vec2, v2};
use wolfs_sim::level::{
    DecorObject, DecorSprite, EnemyKind, Facing, LevelObject, LevelSource, LightColor, LightMode, ParsedLevel,
    PickupKind, PlayerStart, parse_level,
};
use wolfs_sim::sim::{Command, Loadout, World, create_world, default_loadout, step};

pub fn source(grid: &[&str], objects: Vec<LevelObject>, px: f64, py: f64, facing: Facing) -> LevelSource {
    LevelSource {
        id: "t".into(),
        name: "T".into(),
        grid: grid.iter().map(|s| s.to_string()).collect(),
        objects,
        player: PlayerStart { x: px, y: py, facing },
    }
}

pub fn room(grid: &[&str], px: f64, py: f64, objects: Vec<LevelObject>, facing: Facing) -> Rc<ParsedLevel> {
    Rc::new(parse_level(source(grid, objects, px, py, facing)).expect("level parses"))
}

/// A world on `grid` with the player at (px, py) facing east, seed 1, default loadout.
pub fn mk(grid: &[&str], px: f64, py: f64, objects: Vec<LevelObject>) -> World {
    create_world(room(grid, px, py, objects, Facing::E), 1, &default_loadout())
}

pub fn mk_with(grid: &[&str], px: f64, py: f64, objects: Vec<LevelObject>, facing: Facing, seed: u32, loadout: &Loadout) -> World {
    create_world(room(grid, px, py, objects, facing), seed, loadout)
}

pub fn idle() -> Command {
    Command::default()
}

pub fn forward() -> Command {
    Command { forward: 1, ..Command::default() }
}

pub fn use_cmd() -> Command {
    Command { use_: true, ..Command::default() }
}

pub fn run(w: &mut World, cmd: &Command, ticks: usize) {
    for _ in 0..ticks {
        step(w, cmd);
    }
}

pub fn enemy(kind: EnemyKind, x: f64, y: f64, facing: Facing) -> LevelObject {
    LevelObject::Enemy { kind, x, y, facing, patrol: Vec::new() }
}

pub fn guard(x: f64, y: f64, facing: Facing) -> LevelObject {
    enemy(EnemyKind::Guard, x, y, facing)
}

pub fn decor(sprite: DecorSprite, x: f64, y: f64, facing: Option<Facing>) -> LevelObject {
    LevelObject::Decor(DecorObject { sprite, x, y, solid: true, facing })
}

pub fn pickup(kind: PickupKind, x: f64, y: f64) -> LevelObject {
    LevelObject::Pickup { kind, x, y }
}

pub fn light(x: f64, y: f64) -> LevelObject {
    LevelObject::Light { x, y, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false }
}

pub fn dist(a: Vec2, b: Vec2) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

pub fn close(a: f64, b: f64, digits: i32) -> bool {
    // vitest toBeCloseTo: |a - b| < 10^-digits / 2
    (a - b).abs() < 10f64.powi(-digits) / 2.0
}

#[track_caller]
pub fn assert_close(a: f64, b: f64, digits: i32) {
    assert!(close(a, b, digits), "{a} is not close to {b} ({digits} digits)");
}

pub const P0: Vec2 = v2(0.0, 0.0);
