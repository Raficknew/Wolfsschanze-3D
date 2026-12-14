//! Port of tests/level/validate.test.ts.

mod level_common;

use level_common::parse;
use wolfs_sim::core::v2;
use wolfs_sim::level::validate::{IssueCode, ValidationIssue, validate_level};
use wolfs_sim::level::{Arena, BossId, EnemyKind, Facing, LevelObject, LevelSource, ParsedLevel, PickupKind, PlayerStart};

fn make(grid: &[&str], px: f64, py: f64, objects: Vec<LevelObject>) -> ParsedLevel {
    parse(LevelSource {
        id: "t".into(),
        name: "Test".into(),
        grid: grid.iter().map(|r| (*r).to_string()).collect(),
        objects,
        player: PlayerStart { x: px, y: py, facing: Facing::E },
    })
}

fn codes(l: &ParsedLevel) -> Vec<IssueCode> {
    validate_level(l).iter().map(|i| i.code).collect()
}

fn coded(issues: &[ValidationIssue]) -> Vec<(IssueCode, Option<(i32, i32)>)> {
    issues.iter().map(|i| (i.code, i.at)).collect()
}

fn key(kind: PickupKind, x: f64, y: f64) -> LevelObject {
    LevelObject::Pickup { kind, x, y }
}

#[test]
fn valid_level_has_no_issues() {
    let level = make(&["#########", "#.D.B..E#", "#########"], 1.5, 1.5, vec![key(PickupKind::BrassKey, 3.5, 1.5)]);
    assert_eq!(validate_level(&level), vec![]);
}

#[test]
fn accepts_a_reachable_pushwall() {
    assert_eq!(validate_level(&make(&["#####", "#E.P#", "#####"], 2.5, 1.5, vec![])), vec![]);
}

#[test]
fn no_exit() {
    assert_eq!(codes(&make(&["#####", "#...#", "#####"], 1.5, 1.5, vec![])), vec![IssueCode::NoExit]);
}

#[test]
fn exit_unreachable() {
    assert_eq!(codes(&make(&["#######", "#.#.E.#", "#######"], 1.5, 1.5, vec![])), vec![IssueCode::ExitUnreachable]);
    assert_eq!(codes(&make(&["#######", "#.B.E.#", "#######"], 1.5, 1.5, vec![])), vec![IssueCode::ExitUnreachable]);
}

#[test]
fn key_behind_own_door() {
    let brass = make(&["#####", "#.B.#", "#E###"], 1.5, 1.5, vec![key(PickupKind::BrassKey, 3.5, 1.5)]);
    assert_eq!(coded(&validate_level(&brass)), vec![(IssueCode::KeyBehindOwnDoor, Some((3, 1)))]);
    let iron = make(&["#####", "#.I.#", "#E###"], 1.5, 1.5, vec![key(PickupKind::IronKey, 3.5, 1.5)]);
    assert_eq!(coded(&validate_level(&iron)), vec![(IssueCode::KeyBehindOwnDoor, Some((3, 1)))]);
}

#[test]
fn key_chain_is_solvable() {
    let level = make(
        &["###########", "#.B.I.E...#", "###########"],
        1.5,
        1.5,
        vec![key(PickupKind::BrassKey, 1.5, 1.5), key(PickupKind::IronKey, 3.5, 1.5)],
    );
    assert_eq!(validate_level(&level), vec![]);
}

#[test]
fn secret_unreachable() {
    let level = make(&["#####", "#E.##", "###P#", "#####"], 2.5, 1.5, vec![]);
    assert_eq!(coded(&validate_level(&level)), vec![(IssueCode::SecretUnreachable, Some((3, 2)))]);
}

const BOSS_GRID: [&str; 5] = ["#########", "#.......#", "#.......#", "#.....E.#", "#########"];

fn boss(x0: i32, y0: i32, x1: i32, y1: i32) -> LevelObject {
    LevelObject::Boss { id: BossId::Ratzenhuber, x: 4.5, y: 2.5, facing: Facing::W, arena: Arena { x0, y0, x1, y1 } }
}

#[test]
fn boss_arena() {
    assert_eq!(validate_level(&make(&BOSS_GRID, 1.5, 1.5, vec![boss(4, 2, 4, 2)])), vec![]);
    for b in [boss(3, 1, 9, 3), boss(6, 1, 3, 3), boss(3, 3, 6, 1), boss(5, 1, 7, 3)] {
        assert_eq!(codes(&make(&BOSS_GRID, 1.5, 1.5, vec![b])), vec![IssueCode::BossArenaInvalid]);
    }
}

const PATROL_GRID: [&str; 3] = ["#########", "#E.D.B..#", "#########"];

fn guard(patrol: &[(f64, f64)]) -> LevelObject {
    LevelObject::Enemy {
        kind: EnemyKind::Guard,
        x: 2.5,
        y: 1.5,
        facing: Facing::E,
        patrol: patrol.iter().map(|&(x, y)| v2(x, y)).collect(),
    }
}

#[test]
fn patrol_unreachable() {
    let ok = make(&PATROL_GRID, 2.5, 1.5, vec![guard(&[(4.5, 1.5), (2.5, 1.5)])]);
    assert_eq!(validate_level(&ok), vec![]);
    let bad = make(&PATROL_GRID, 2.5, 1.5, vec![guard(&[(4.5, 1.5), (6.5, 1.5), (5.5, 1.5)])]);
    assert_eq!(
        coded(&validate_level(&bad)),
        vec![(IssueCode::PatrolUnreachable, Some((6, 1))), (IssueCode::PatrolUnreachable, Some((5, 1)))]
    );
    let dog = LevelObject::Enemy { kind: EnemyKind::Dog, x: 2.5, y: 1.5, facing: Facing::E, patrol: vec![v2(4.5, 1.5)] };
    let behind_secret = make(&["#######", "#E.P..#", "#######"], 2.5, 1.5, vec![dog]);
    assert_eq!(coded(&validate_level(&behind_secret)), vec![(IssueCode::PatrolUnreachable, Some((4, 1)))]);
    let outside = make(&PATROL_GRID, 2.5, 1.5, vec![guard(&[(20.5, 1.5)])]);
    assert_eq!(codes(&outside), vec![IssueCode::PatrolUnreachable]);
}

#[test]
fn all_issues_in_a_deterministic_order_without_mutation() {
    let level = make(&["#####", "#...#", "#.P.#", "#####"], 1.5, 1.5, vec![key(PickupKind::BrassKey, 1.5, 2.5)]);
    let before = level.clone();
    let first = validate_level(&level);
    assert_eq!(first.iter().map(|i| i.code).collect::<Vec<_>>(), vec![IssueCode::NoExit]);
    assert_eq!(validate_level(&level), first);
    assert_eq!(level, before);

    let multi = make(&["#######", "#.B.#.#", "#.###P#", "#######"], 1.5, 1.5, vec![key(PickupKind::BrassKey, 3.5, 1.5)]);
    assert_eq!(codes(&multi), vec![IssueCode::NoExit, IssueCode::KeyBehindOwnDoor, IssueCode::SecretUnreachable]);
}

#[test]
fn door_frames() {
    let unframed = make(&["######", "#.D.E#", "#....#", "######"], 1.5, 1.5, vec![]);
    assert_eq!(coded(&validate_level(&unframed)), vec![(IssueCode::DoorNotFramed, Some((2, 1)))]);
    assert_eq!(validate_level(&make(&["#####", "#.D.E", "#####"], 1.5, 1.5, vec![])), vec![]);
    let ns = make(&["###", "#.#", "#B#", "#.#", "#E#", "###"], 1.5, 1.5, vec![key(PickupKind::BrassKey, 1.5, 1.5)]);
    assert_eq!(validate_level(&ns), vec![]);
    let pushwall = make(&["#####", "#.D.#", "##P##", "#.E.#", "#####"], 1.5, 1.5, vec![]);
    assert_eq!(codes(&pushwall), vec![IssueCode::DoorNotFramed]);
}
