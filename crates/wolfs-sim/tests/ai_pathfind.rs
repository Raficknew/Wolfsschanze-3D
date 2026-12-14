//! Port of tests/sim/ai/pathfind.test.ts.
mod ai_support;

use ai_support::*;
use wolfs_sim::core::Vec2;
use wolfs_sim::level::{DecorSprite, Tile};
use wolfs_sim::sim::World;
use wolfs_sim::sim::ai::pathfind::find_path;
use wolfs_sim::sim::tuning::{DOOR_PASSABLE_OPEN, MAX_PATH_NODES};

fn fp(w: &World, from: Vec2, to: Vec2) -> Option<Vec<Vec2>> {
    find_path(w, from, to, MAX_PATH_NODES, None, None)
}

/// Every node is a tile centre, consecutive nodes are 8-neighbours, no node is solid.
fn expect_well_formed(w: &World, from: Vec2, path: &[Vec2]) {
    let (mut px, mut py) = tile_of(from);
    for n in path {
        let (x, y) = tile_of(*n);
        assert_eq!(n.x, f64::from(x) + 0.5);
        assert_eq!(n.y, f64::from(y) + 0.5);
        assert_eq!((x - px).abs().max((y - py).abs()), 1);
        assert!(matches!(w.grid.tile(x, y), Tile::Empty | Tile::Door | Tile::BrassDoor | Tile::IronDoor));
        px = x;
        py = y;
    }
}

fn cost(from: Vec2, path: &[Vec2]) -> f64 {
    let mut c = 0.0;
    let mut p = from;
    for n in path {
        c += (n.x - p.x).hypot(n.y - p.y);
        p = *n;
    }
    c
}

#[test]
#[ignore = "needs sim-core/levels"]
fn path_around_wall() {
    let w = mk(&["#######", "#.....#", "####..#", "#.....#", "#######"], vec![]);
    let from = v(1.5, 1.5);
    let path = fp(&w, from, v(1.5, 3.5)).expect("path");
    expect_well_formed(&w, from, &path);
    assert_eq!(*path.last().unwrap(), v(1.5, 3.5));
    assert_eq!(path.len(), 8);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn uses_diagonals_in_open_space() {
    let w = mk(&["######", "#....#", "#....#", "#....#", "#....#", "######"], vec![]);
    assert_eq!(fp(&w, v(1.5, 1.5), v(4.5, 4.5)), Some(vec![v(2.5, 2.5), v(3.5, 3.5), v(4.5, 4.5)]));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn no_path_through_locked_door() {
    let w = mk(&["#########", "#...B...#", "#########"], vec![]);
    assert_eq!(fp(&w, v(1.5, 1.5), v(7.5, 1.5)), None);
    let mut iron = mk(&["#########", "#...I...#", "#########"], vec![]);
    iron.doors[0].open = 0.5;
    assert_eq!(fp(&iron, v(1.5, 1.5), v(7.5, 1.5)), None);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn locked_door_open_enough_is_passable() {
    let mut w = mk(&["#########", "#...B...#", "#########"], vec![]);
    w.doors[0].open = DOOR_PASSABLE_OPEN;
    let path = fp(&w, v(1.5, 1.5), v(7.5, 1.5)).expect("path");
    assert!(path.contains(&v(4.5, 1.5)));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn unlocked_closed_door_is_passable_for_planning() {
    let w = mk(&["#########", "#...D...#", "#########"], vec![]);
    let path = fp(&w, v(1.5, 1.5), v(7.5, 1.5)).expect("path");
    assert_eq!(path.len(), 6);
    assert!(path.contains(&v(4.5, 1.5)));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn no_corner_cutting() {
    let w = mk(&["#####", "#...#", "#.#.#", "#...#", "#####"], vec![]);
    let from = v(1.5, 1.5);
    let path = fp(&w, from, v(3.5, 3.5)).expect("path");
    expect_well_formed(&w, from, &path);
    let (mut px, mut py) = tile_of(from);
    for n in &path {
        let (x, y) = tile_of(*n);
        if x != px && y != py {
            assert_eq!(w.grid.tile(x, py), Tile::Empty);
            assert_eq!(w.grid.tile(px, y), Tile::Empty);
        }
        px = x;
        py = y;
    }
    assert!((cost(from, &path) - 4.0).abs() < 1e-2);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn solid_decor_is_not_walkable() {
    let w = mk(&["#######", "#.....#", "#######"], vec![decor(DecorSprite::Barrel, 3.5, 1.5, true)]);
    assert_eq!(fp(&w, v(1.5, 1.5), v(5.5, 1.5)), None);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn empty_path_inside_goal_tile_and_none_for_solid_goal() {
    let w = mk(&["#####", "#...#", "#####"], vec![]);
    assert_eq!(fp(&w, v(1.2, 1.7), v(1.5, 1.5)), Some(vec![]));
    assert_eq!(fp(&w, v(1.5, 1.5), v(4.5, 1.5)), None);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn gives_up_after_max_nodes() {
    assert_eq!(MAX_PATH_NODES, 2000);
    let size = 60;
    let mut grid = vec!["#".repeat(size)];
    for _ in 1..size - 1 {
        grid.push(format!("#{}#", ".".repeat(size - 2)));
    }
    grid.push("#".repeat(size));
    let rows: Vec<&str> = grid.iter().map(String::as_str).collect();
    let mut w = mk(&rows, vec![]);
    let s = size as f64;
    let from = v(1.5, 1.5);
    let to = v(s - 2.5, s - 2.5);
    assert!(fp(&w, from, to).is_some());
    assert_eq!(find_path(&w, from, to, 10, None, None), None);
    let n = size as i32;
    w.grid.set_tile(n - 3, n - 2, Tile::Wall);
    w.grid.set_tile(n - 2, n - 3, Tile::Wall);
    w.grid.set_tile(n - 3, n - 3, Tile::Wall);
    assert_eq!(fp(&w, from, v(s - 1.5, s - 1.5)), None);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn avoid_marks_one_extra_tile_as_blocked() {
    let w = mk(&["#######", "#.....#", "#.....#", "#######"], vec![]);
    let path = find_path(&w, v(1.5, 1.5), v(5.5, 1.5), MAX_PATH_NODES, Some((3, 1)), None).expect("path");
    assert!(!path.contains(&v(3.5, 1.5)));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn is_deterministic() {
    let w = mk(&["#########", "#.......#", "#.......#", "#.......#", "#########"], vec![]);
    assert_eq!(fp(&w, v(1.5, 1.5), v(7.5, 3.5)), fp(&w, v(1.5, 1.5), v(7.5, 3.5)));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn optional_tile_filter() {
    let w = mk(&["#######", "#.....#", "#.###.#", "#.....#", "#######"], vec![]);
    let from = v(1.5, 1.5);
    let to = v(5.5, 1.5);
    let rows12 = |_x: i32, y: i32| y <= 2;
    let path = find_path(&w, from, to, MAX_PATH_NODES, None, Some(&rows12)).expect("path");
    for n in &path {
        assert!(n.y.floor() <= 2.0);
    }
    assert_eq!(fp(&w, from, to), Some(path));
    assert_eq!(find_path(&w, from, v(1.5, 3.5), MAX_PATH_NODES, None, Some(&rows12)), None);
    let f2 = |x: i32, y: i32| y <= 2 || x == 3;
    assert_eq!(find_path(&w, from, v(3.5, 3.5), MAX_PATH_NODES, None, Some(&f2)), None);
    assert!(fp(&w, from, v(3.5, 3.5)).is_some());
}
