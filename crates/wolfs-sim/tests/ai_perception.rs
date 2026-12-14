//! Port of tests/sim/ai/perception.test.ts.
mod ai_support;

use ai_support::*;
use wolfs_sim::level::{Facing, Tile};
use wolfs_sim::sim::ai::perception::{can_see, line_of_sight};
use wolfs_sim::sim::tuning::{DOOR_PASSABLE_OPEN, VIEW_HALF_ANGLE, VIEW_RANGE};
use wolfs_sim::sim::{AiState, World};

const ROOM: [&str; 6] = ["##########", "#........#", "#........#", "#........#", "#........#", "##########"];
const DOOR: [&str; 3] = ["#########", "#...D...#", "#########"];

fn mkp(grid: &[&str], e: (f64, f64, Facing), player: (f64, f64)) -> World {
    let mut w = mk(grid, vec![guard(e.0, e.1, e.2)]);
    w.player.pos = v(player.0, player.1);
    w
}

#[test]
#[ignore = "needs sim-core/levels"]
fn sees_player_in_cone_with_los() {
    let mut w = mkp(&ROOM, (2.5, 2.5, Facing::E), (7.5, 2.5));
    assert!(can_see(&w, 0));
    w.player.pos = v(6.5, 4.5);
    assert!(can_see(&w, 0));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn does_not_see_behind() {
    let w = mkp(&ROOM, (5.5, 2.5, Facing::E), (2.5, 2.5));
    assert!(!can_see(&w, 0));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn cone_edge_is_view_half_angle() {
    assert!((VIEW_HALF_ANGLE - 60f64.to_radians()).abs() < 1e-12);
    let mut w = mkp(&ROOM, (2.5, 2.5, Facing::E), (0.0, 0.0));
    let mut at = |deg: f64| {
        let a = deg.to_radians();
        w.player.pos = v(2.5 + 1.5 * a.cos(), 2.5 + 1.5 * a.sin());
        can_see(&w, 0)
    };
    assert!(at(59.0));
    assert!(at(-59.0));
    assert!(!at(61.0));
    assert!(!at(-61.0));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn does_not_see_through_closed_door() {
    let mut w = mkp(&DOOR, (1.5, 1.5, Facing::E), (7.5, 1.5));
    assert!(!can_see(&w, 0));
    w.doors[0].open = 0.5;
    assert!(!can_see(&w, 0));
    w.doors[0].open = DOOR_PASSABLE_OPEN - 0.01;
    assert!(!can_see(&w, 0));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn sees_through_open_door() {
    let mut w = mkp(&DOOR, (1.5, 1.5, Facing::E), (7.5, 1.5));
    w.doors[0].open = 1.0;
    assert!(can_see(&w, 0));
    w.doors[0].open = DOOR_PASSABLE_OPEN;
    assert!(can_see(&w, 0));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn walls_block_range_limits_dead_see_nothing() {
    let wall = mkp(&["#########", "#...#...#", "#########"], (1.5, 1.5, Facing::E), (7.5, 1.5));
    assert!(!can_see(&wall, 0));
    let long = ["#".repeat(26), format!("#{}#", ".".repeat(24)), "#".repeat(26)];
    let rows: Vec<&str> = long.iter().map(String::as_str).collect();
    let mut w = mkp(&rows, (1.5, 1.5, Facing::E), (1.5 + VIEW_RANGE - 0.5, 1.5));
    assert_eq!(VIEW_RANGE, 20.0);
    assert!(can_see(&w, 0));
    w.player.pos = v(1.5 + VIEW_RANGE + 0.5, 1.5);
    assert!(!can_see(&w, 0));
    w.player.pos = v(5.5, 1.5);
    w.enemies[0].state = AiState::Dead;
    assert!(!can_see(&w, 0));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn moving_pushwall_blocks_sight() {
    let mut w = mkp(&["#########", "#...P...#", "#########"], (1.5, 1.5, Facing::E), (7.5, 1.5));
    assert!(!can_see(&w, 0));
    w.grid.set_tile(4, 1, Tile::Empty);
    let pw = &mut w.pushwalls[0];
    pw.active = true;
    pw.dx = 1;
    pw.dy = 0;
    pw.offset = 0.5;
    assert!(!can_see(&w, 0));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn los_does_not_slip_between_walls_touching_at_a_corner() {
    let w = mkp(&["######", "#..#.#", "#.#..#", "#....#", "######"], (1.5, 3.5, Facing::E), (1.5, 3.5));
    assert!(!line_of_sight(&w, v(2.5, 1.5), v(3.5, 2.5)));
}
