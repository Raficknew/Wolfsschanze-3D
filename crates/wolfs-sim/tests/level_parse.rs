//! Port of tests/level/parse.test.ts and tests/level/grid.test.ts.

mod level_common;

use level_common::{parse, src, with_objects, with_player};
use wolfs_sim::level::{
    EnemyKind, Facing, Grid, LevelObject, LightColor, LightMode, PickupKind, Tile, WallTex, parse_level,
};

const LEGEND_GRID: [&str; 4] = ["#WSEA", "#.DB#", "#IP.#", "#####"];

#[test]
fn parses_legend_chars() {
    let lvl = parse(src(&LEGEND_GRID));
    assert_eq!((lvl.width, lvl.height), (5, 4));
    assert_eq!(lvl.tiles.len(), 20);
    assert_eq!(lvl.tex.len(), 20);
    let at = |x: usize, y: usize| (lvl.tiles[y * 5 + x], lvl.tex[y * 5 + x]);
    assert_eq!(at(0, 0), (Tile::Wall, WallTex::Concrete));
    assert_eq!(at(1, 0), (Tile::Wall, WallTex::Wood));
    assert_eq!(at(2, 0), (Tile::Wall, WallTex::Steel));
    assert_eq!(at(3, 0), (Tile::Elevator, WallTex::Elevator));
    assert_eq!(at(4, 0), (Tile::AlarmSwitch, WallTex::AlarmSwitch));
    assert_eq!(at(1, 1).0, Tile::Empty);
    assert_eq!(at(2, 1), (Tile::Door, WallTex::Door));
    assert_eq!(at(3, 1), (Tile::BrassDoor, WallTex::BrassDoor));
    assert_eq!(at(1, 2), (Tile::IronDoor, WallTex::IronDoor));
    assert_eq!(at(2, 2), (Tile::Pushwall, WallTex::ConcreteSecret));
    assert_eq!(at(3, 2).0, Tile::Empty);
}

#[test]
fn rejects_ragged_rows() {
    assert!(parse_level(src(&["#####", "#...", "#####"])).is_err());
}

#[test]
fn rejects_empty_grid() {
    assert!(parse_level(src(&[])).is_err());
}

#[test]
fn rejects_unknown_char_with_coordinates() {
    let e = parse_level(src(&["#####", "#.?.#", "#####"])).unwrap_err();
    assert_eq!((e.x, e.y), (2, 1));
    let msg = e.to_string();
    assert!(msg.contains('2') && msg.contains('1'));
}

#[test]
fn rejects_open_border() {
    let e = parse_level(src(&["#####", ".....", "#####"])).unwrap_err();
    assert_eq!((e.x, e.y), (0, 1));
    // Openable tiles on the border are rejected too.
    assert!(parse_level(src(&["##D##", "#...#", "#####"])).is_err());
    assert!(parse_level(src(&["#####", "#...#", "##P##"])).is_err());
}

#[test]
fn rejects_object_inside_wall() {
    let grid = ["#####", "#.#.#", "#####"];
    let e = parse_level(with_objects(src(&grid), vec![LevelObject::Pickup { kind: PickupKind::Medkit, x: 2.5, y: 1.5 }]))
        .unwrap_err();
    assert_eq!((e.x, e.y), (2, 1));
    // Lights count as objects.
    let light = LevelObject::Light { x: 2.5, y: 1.5, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false };
    assert!(parse_level(with_objects(src(&grid), vec![light])).is_err());
    // Player start in a wall.
    assert!(parse_level(with_player(src(&grid), 2.5, 1.5, Facing::N)).is_err());
    // Out of the grid.
    let far = LevelObject::Pickup { kind: PickupKind::Ammo, x: 9.5, y: 1.5 };
    assert!(parse_level(with_objects(src(&grid), vec![far])).is_err());
}

#[test]
fn accepts_objects_on_empty_tiles_and_keeps_the_source() {
    let input = with_objects(
        src(&["#####", "#...#", "#####"]),
        vec![LevelObject::Enemy { kind: EnemyKind::Guard, x: 3.2, y: 1.7, facing: Facing::W, patrol: vec![] }],
    );
    let lvl = parse(input.clone());
    assert_eq!(lvl.source, input);
}

fn grid_level() -> wolfs_sim::level::ParsedLevel {
    parse(src(&["#####", "#.D.#", "#####"]))
}

#[test]
fn grid_reads_tiles_and_dimensions() {
    let g = Grid::new(&grid_level());
    assert_eq!((g.width, g.height), (5, 3));
    assert_eq!(g.tile(1, 1), Tile::Empty);
    assert_eq!(g.tile(2, 1), Tile::Door);
    assert_eq!(g.tile(0, 0), Tile::Wall);
}

#[test]
fn grid_out_of_bounds_is_wall() {
    let g = Grid::new(&grid_level());
    for (x, y) in [(-1, 0), (0, -1), (5, 1), (1, 3)] {
        assert_eq!(g.tile(x, y), Tile::Wall);
    }
}

#[test]
fn grid_set_tile() {
    let lvl = grid_level();
    let mut g = Grid::new(&lvl);
    g.set_tile(2, 1, Tile::Empty);
    assert_eq!(g.tile(2, 1), Tile::Empty);
    // Out of bounds is ignored.
    g.set_tile(99, 99, Tile::Empty);
    // The parsed level is not mutated.
    assert_eq!(lvl.tiles[5 + 2], Tile::Door);
    assert_eq!(Grid::new(&lvl).tile(2, 1), Tile::Door);
}

#[test]
fn grid_tiles_reflect_current_tiles_row_major() {
    let mut g = Grid::new(&grid_level());
    assert_eq!(g.tiles().len(), 15);
    assert_eq!(g.tiles()[7], Tile::Door);
    g.set_tile(2, 1, Tile::Empty);
    assert_eq!(g.tiles()[7], Tile::Empty);
}
