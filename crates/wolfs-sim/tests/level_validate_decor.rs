//! Port of tests/level/validateDecor.test.ts.

mod level_common;

use level_common::parse;
use wolfs_sim::core::v2;
use wolfs_sim::level::validate::{IssueCode, validate_level};
use wolfs_sim::level::{
    Arena, BossId, DecorObject, DecorSprite, EnemyKind, Facing, LevelObject, LevelSource, ParsedLevel, PickupKind,
    PlayerStart,
};

fn make(grid: &[&str], px: f64, py: f64, objects: Vec<LevelObject>) -> ParsedLevel {
    parse(LevelSource {
        id: "t".into(),
        name: "Test".into(),
        grid: grid.iter().map(|r| (*r).to_string()).collect(),
        objects,
        player: PlayerStart { x: px, y: py, facing: Facing::E },
    })
}

fn decor_of(sprite: DecorSprite, x: f64, y: f64, solid: bool, facing: Option<Facing>) -> LevelObject {
    LevelObject::Decor(DecorObject { sprite, x, y, solid, facing })
}

fn decor(x: f64, y: f64, solid: bool) -> LevelObject {
    decor_of(DecorSprite::Barrel, x, y, solid, None)
}

fn codes(l: &ParsedLevel) -> Vec<IssueCode> {
    validate_level(l).iter().map(|i| i.code).collect()
}

type Found = Vec<(IssueCode, Option<(i32, i32)>)>;

fn found(level: &ParsedLevel) -> Found {
    validate_level(level).iter().filter(|i| i.code == IssueCode::DecorInvalid).map(|i| (i.code, i.at)).collect()
}

const D: IssueCode = IssueCode::DecorInvalid;

#[test]
fn solid_decor_beside_the_route_and_non_solid_on_it() {
    let level = make(
        &["#######", "#.....#", "#....E#", "#######"],
        1.5,
        1.5,
        vec![decor_of(DecorSprite::Table, 3.5, 1.5, true, None), decor_of(DecorSprite::Bunk, 2.5, 2.5, false, None)],
    );
    assert_eq!(validate_level(&level), vec![]);
}

#[test]
fn solid_decor_plugging_the_only_corridor() {
    let grid = ["#######", "#....E#", "#######"];
    assert_eq!(codes(&make(&grid, 1.5, 1.5, vec![decor(3.5, 1.5, true)])), vec![IssueCode::ExitUnreachable]);
    assert_eq!(codes(&make(&grid, 1.5, 1.5, vec![decor(3.5, 1.5, false)])), vec![]);
    let front = make(&["#####", "#..E#", "#####"], 1.5, 1.5, vec![decor(2.5, 1.5, true)]);
    assert_eq!(codes(&front), vec![IssueCode::ExitUnreachable]);
}

#[test]
fn a_key_behind_solid_decor_does_not_open_its_door() {
    let key = LevelObject::Pickup { kind: PickupKind::BrassKey, x: 1.5, y: 1.5 };
    let locker = decor_of(DecorSprite::Locker, 2.5, 1.5, true, None);
    let open = make(&["#########", "#......E#", "#########"], 3.5, 1.5, vec![key.clone(), locker.clone()]);
    assert_eq!(validate_level(&open), vec![]);
    let locked = make(&["#########", "#....B.E#", "#########"], 3.5, 1.5, vec![key, locker]);
    assert_eq!(codes(&locked), vec![IssueCode::ExitUnreachable]);
}

#[test]
fn solid_decor_sealing_off_a_pushwall() {
    let grid = ["######", "#E..P#", "######"];
    assert_eq!(codes(&make(&grid, 2.5, 1.5, vec![decor(3.5, 1.5, true)])), vec![IssueCode::SecretUnreachable]);
    assert_eq!(codes(&make(&grid, 2.5, 1.5, vec![decor(3.5, 1.5, false)])), vec![]);
}

#[test]
fn solid_decor_cutting_a_patrol_route() {
    let grid = ["#########", "#E......#", "#########"];
    let guard = || LevelObject::Enemy { kind: EnemyKind::Guard, x: 3.5, y: 1.5, facing: Facing::E, patrol: vec![v2(7.5, 1.5)] };
    let blocked = validate_level(&make(&grid, 2.5, 1.5, vec![guard(), decor(5.5, 1.5, true)]));
    assert_eq!(blocked.iter().map(|i| (i.code, i.at)).collect::<Vec<_>>(), vec![(IssueCode::PatrolUnreachable, Some((7, 1)))]);
    assert_eq!(codes(&make(&grid, 2.5, 1.5, vec![guard(), decor(5.5, 1.5, false)])), vec![]);
}

const GRID: [&str; 5] = ["#######", "#E....#", "###D###", "#.....#", "#######"];

fn invalid(objects: Vec<LevelObject>) -> Found {
    found(&make(&GRID, 2.5, 1.5, objects))
}

/// The parser rejects objects off empty tiles, so these levels are put together by hand: the validator must not rely
/// on the parser having run.
fn unparsed(objects: Vec<LevelObject>) -> Found {
    let mut level = make(&GRID, 2.5, 1.5, vec![]);
    level.source.objects = objects;
    found(&level)
}

#[test]
fn decor_invalid_placements() {
    assert_eq!(validate_level(&make(&GRID, 2.5, 1.5, vec![decor(4.5, 1.5, true), decor(5.5, 3.5, false)])), vec![]);
    assert_eq!(unparsed(vec![decor(0.5, 1.5, true)]), vec![(D, Some((0, 1)))]);
    assert_eq!(unparsed(vec![decor(0.5, 1.5, false)]), vec![(D, Some((0, 1)))]);
    assert_eq!(unparsed(vec![decor(3.5, 2.5, false)]), vec![(D, Some((3, 2)))]);
    assert_eq!(unparsed(vec![decor(1.5, 1.5, true)]), vec![(D, Some((1, 1)))]);
    assert_eq!(unparsed(vec![decor(9.5, 1.5, true)]), vec![(D, Some((9, 1)))]);
    assert_eq!(unparsed(vec![decor(2.5, -0.5, true)]), vec![(D, Some((2, -1)))]);
}

#[test]
fn solid_decor_on_spawn_pickup_and_waypoint_tiles() {
    assert_eq!(invalid(vec![decor(2.2, 1.8, true)]), vec![(D, Some((2, 1)))]);
    assert_eq!(invalid(vec![decor(2.2, 1.8, false)]), vec![]);

    let guard = LevelObject::Enemy { kind: EnemyKind::Guard, x: 4.5, y: 1.5, facing: Facing::W, patrol: vec![] };
    assert_eq!(invalid(vec![guard.clone(), decor(4.5, 1.5, true)]), vec![(D, Some((4, 1)))]);
    assert_eq!(invalid(vec![decor(4.5, 1.5, false), guard]), vec![]);

    let boss = LevelObject::Boss {
        id: BossId::Ratzenhuber,
        x: 4.5,
        y: 1.5,
        facing: Facing::W,
        arena: Arena { x0: 1, y0: 1, x1: 5, y1: 2 },
    };
    assert_eq!(invalid(vec![boss, decor(4.5, 1.5, true)]), vec![(D, Some((4, 1)))]);

    let medkit = LevelObject::Pickup { kind: PickupKind::Medkit, x: 5.5, y: 1.5 };
    assert_eq!(invalid(vec![decor(5.3, 1.3, true), medkit.clone()]), vec![(D, Some((5, 1)))]);
    assert_eq!(invalid(vec![decor(5.3, 1.3, false), medkit]), vec![]);

    let patroller = LevelObject::Enemy {
        kind: EnemyKind::Guard,
        x: 4.5,
        y: 1.5,
        facing: Facing::W,
        patrol: vec![v2(5.5, 1.5), v2(3.5, 1.5)],
    };
    assert_eq!(invalid(vec![patroller.clone(), decor(3.5, 1.5, true)]), vec![(D, Some((3, 1)))]);
    assert_eq!(invalid(vec![patroller, decor(3.5, 1.5, false)]), vec![]);
}

#[test]
fn one_issue_per_offending_decor_in_object_order() {
    assert_eq!(
        unparsed(vec![decor(0.5, 0.5, true), decor(4.5, 1.5, true), decor(2.5, 1.5, true)]),
        vec![(D, Some((0, 0))), (D, Some((2, 1)))]
    );
}

const BUNK_GRID: [&str; 6] = ["#######", "#E....#", "###D###", "#.....#", "#.....#", "#######"];

fn bunk_found(x: f64, y: f64, facing: Facing, solid: bool) -> Found {
    found(&make(&BUNK_GRID, 2.5, 1.5, vec![decor_of(DecorSprite::Bunk, x, y, solid, Some(facing))]))
}

#[test]
fn footprint_leaving_its_tile() {
    assert_eq!(bunk_found(3.05, 3.5, Facing::N, true), vec![(D, Some((3, 3)))]);
    assert_eq!(bunk_found(3.5, 3.3, Facing::E, true), vec![(D, Some((3, 3)))]);
    assert_eq!(bunk_found(3.45, 3.5, Facing::N, true), vec![]);
    assert_eq!(bunk_found(3.5, 3.45, Facing::E, true), vec![]);
    assert_eq!(bunk_found(3.05, 3.5, Facing::N, false), vec![]);
}

#[test]
fn solid_decor_in_front_of_an_alarm_switch() {
    let grid = ["#######", "A.....#", "#....E#", "#######"];
    let f = |o| found(&make(&grid, 4.5, 1.5, vec![o]));
    assert_eq!(f(decor(1.5, 1.5, true)), vec![(D, Some((1, 1)))]);
    assert_eq!(f(decor(1.5, 1.5, false)), vec![]);
    assert_eq!(f(decor(2.5, 1.5, true)), vec![]);
}
