//! Port of tests/sim/ai/decorGoal.test.ts.
mod ai_support;

use ai_support::*;
use wolfs_sim::core::Vec2;
use wolfs_sim::level::{DecorObject, DecorSprite, EnemyKind, Facing, LevelObject};
use wolfs_sim::sim::ai::pathfind::find_path;
use wolfs_sim::sim::ai::state::start_chase;
use wolfs_sim::sim::alarm::trigger_alarm;
use wolfs_sim::sim::tuning::{ENEMY_RADIUS, MAX_PATH_NODES};
use wolfs_sim::sim::{AiState, Command, World, default_loadout, step};

const GRID: [&str; 10] = [
    "#########",
    "#.......#",
    "#.......#",
    "#.......#",
    "#.......#",
    "#.......#",
    "#.......#",
    "#########",
    "#.#######",
    "#########",
];

fn table() -> LevelObject {
    LevelObject::Decor(DecorObject { sprite: DecorSprite::Table, x: 4.5, y: 1.5, solid: true, facing: Some(Facing::S) })
}

const BESIDE: Vec2 = Vec2::new(4.5, 1.95);
const AT_FACE: Vec2 = Vec2::new(4.5, 1.6875 + ENEMY_RADIUS);

fn mkd(kind: EnemyKind, player: Option<Vec2>, at: Vec2, facing: Facing) -> World {
    let mut w =
        world_with(&GRID, vec![table(), enemy(kind, at.x, at.y, facing)], (1.0, 8.0, Facing::S), 1, &default_loadout());
    if let Some(p) = player {
        w.player.pos = p;
    }
    w
}

fn dist(a: Vec2, b: Vec2) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

fn gap_to_table(p: Vec2) -> f64 {
    (4.18125 - (p.x + ENEMY_RADIUS))
        .max(p.x - ENEMY_RADIUS - 4.81875)
        .max(1.3125 - (p.y + ENEMY_RADIUS))
        .max(p.y - ENEMY_RADIUS - 1.6875)
}

fn tick(w: &mut World) {
    step(w, &Command::default());
}

const SOUTH: Vec2 = Vec2::new(4.5, 5.5);
const EAST: Vec2 = Vec2::new(7.5, 1.5);

#[test]
#[ignore = "needs sim-core/levels"]
fn find_path_ends_in_the_decor_tile_when_it_is_the_goal() {
    let w = mkd(EnemyKind::Guard, None, SOUTH, Facing::N);
    let path = find_path(&w, SOUTH, BESIDE, MAX_PATH_NODES, None, None).expect("path");
    assert_eq!(*path.last().unwrap(), v(4.5, 1.5));
    for n in &path[..path.len() - 1] {
        assert_ne!(*n, v(4.5, 1.5));
    }
    assert_eq!(find_path(&w, SOUTH, v(4.5, 0.5), MAX_PATH_NODES, None, None), None);
    assert_eq!(find_path(&w, SOUTH, v(4.5, 7.5), MAX_PATH_NODES, None, None), None);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn a_dog_bites_a_player_in_front_of_a_table() {
    for (at, facing) in [(SOUTH, Facing::N), (EAST, Facing::W)] {
        let mut w = mkd(EnemyKind::Dog, Some(BESIDE), at, facing);
        let mut bitten = -1;
        for t in 0..10 * 60 {
            if bitten >= 0 {
                break;
            }
            tick(&mut w);
            if w.player.health < 100 {
                bitten = t;
            }
        }
        assert!(bitten > 0, "{at:?}");
        assert!(dist(w.enemies[0].pos, w.player.pos) <= 0.9 + 1e-9);
    }
}

#[test]
#[ignore = "needs sim-core/levels"]
fn a_guard_still_attacks_a_player_there() {
    let mut w = mkd(EnemyKind::Guard, Some(BESIDE), SOUTH, Facing::N);
    let mut attacked = false;
    for _ in 0..10 * 60 {
        if attacked {
            break;
        }
        tick(&mut w);
        attacked = w.enemies[0].state == AiState::Attack;
    }
    assert!(attacked);
}

fn alarm_walk(at: Vec2) -> World {
    let mut w = mkd(EnemyKind::Guard, None, at, Facing::N);
    w.enemies[0].last_seen = Some(BESIDE);
    trigger_alarm(&mut w);
    let mut wander_at = -1;
    for t in 0..15 * 60 {
        if wander_at >= 0 {
            break;
        }
        tick(&mut w);
        assert_eq!(w.enemies[0].state, AiState::Search);
        if w.enemies[0].wander.is_some() {
            wander_at = t;
        }
    }
    assert!(wander_at > 0);
    w
}

#[test]
#[ignore = "needs sim-core/levels"]
fn alarm_search_walks_up_to_the_decor_then_wanders() {
    let w = alarm_walk(SOUTH);
    assert!(dist(w.enemies[0].pos, AT_FACE) < 1e-6);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn from_the_side_the_walk_ends_at_the_footprint() {
    let w = alarm_walk(EAST);
    assert_eq!(w.enemies[0].pos.x.floor(), 5.0);
    assert!(gap_to_table(w.enemies[0].pos).abs() < 1e-6);
}

fn blind_chase(at: Vec2) -> World {
    let mut w = mkd(EnemyKind::Guard, None, at, Facing::N);
    w.enemies[0].last_seen = Some(BESIDE);
    start_chase(&mut w.enemies[0]);
    let mut search_at = -1;
    for t in 0..15 * 60 {
        if search_at >= 0 {
            break;
        }
        tick(&mut w);
        if w.enemies[0].state == AiState::Search {
            search_at = t;
        }
    }
    assert!(search_at > 0);
    w
}

#[test]
#[ignore = "needs sim-core/levels"]
fn a_blind_chase_to_a_decor_tile_ends_in_a_search() {
    let w = blind_chase(SOUTH);
    assert!(dist(w.enemies[0].pos, AT_FACE) < 1e-6);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn the_same_chase_from_the_side_ends_in_a_search() {
    let w = blind_chase(EAST);
    assert_eq!(w.enemies[0].pos.x.floor(), 5.0);
    assert!(gap_to_table(w.enemies[0].pos).abs() < 1e-6);
}

const ROOM: [&str; 8] =
    ["#########", "#.......#", "#.......#", "#.......#", "#.......#", "#.......#", "#.......#", "#########"];

fn bite_time(decor_obj: LevelObject, player: Vec2, dog: Vec2, facing: Facing) -> (i32, f64) {
    let mut w = world_with(
        &ROOM,
        vec![decor_obj, enemy(EnemyKind::Dog, dog.x, dog.y, facing)],
        (1.0, 6.0, Facing::S),
        1,
        &default_loadout(),
    );
    w.player.pos = player;
    for t in 0..15 * 60 {
        tick(&mut w);
        if w.player.health < 100 {
            return (t, dist(w.enemies[0].pos, w.player.pos));
        }
    }
    (-1, dist(w.enemies[0].pos, w.player.pos))
}

#[test]
#[ignore = "needs sim-core/levels"]
fn a_dog_from_the_west_bites_at_the_far_end_of_a_table() {
    let (t, d) = bite_time(table(), v(4.95, 1.95), v(1.5, 1.5), Facing::E);
    assert!(t > 0 && d <= 0.9 + 1e-9);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn a_dog_from_the_west_bites_at_the_far_end_of_a_bunk() {
    let bunk =
        LevelObject::Decor(DecorObject { sprite: DecorSprite::Bunk, x: 4.5, y: 3.5, solid: true, facing: Some(Facing::N) });
    let (t, d) = bite_time(bunk, v(4.95, 3.02), v(1.5, 3.5), Facing::E);
    assert!(t > 0 && d <= 0.9 + 1e-9);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn a_dog_from_the_north_bites_in_the_south_strip_of_a_barrel_tile() {
    let (t, d) = bite_time(decor(DecorSprite::Barrel, 4.5, 3.5, true), v(4.5, 3.93), v(4.5, 1.5), Facing::S);
    assert!(t > 0 && d <= 0.9 + 1e-9);
}
