//! Port of tests/level/lightMount.test.ts.

mod level_common;

use level_common::{parse, src, with_objects};
use wolfs_sim::level::data::test_level;
use wolfs_sim::level::validate::{IssueCode, ValidationIssue, validate_level};
use wolfs_sim::level::{LIGHT_MOUNT_MAX, LIGHT_MOUNT_MIN, LevelObject, LightColor, LightMode, ParsedLevel, light_mount};

const GRID: [&str; 5] = ["#######", "#.....#", "#.....E", "#.....#", "#######"];

fn lamp(x: f64, y: f64) -> LevelObject {
    LevelObject::Light { x, y, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false }
}

fn make(lights: &[(f64, f64)]) -> ParsedLevel {
    parse(with_objects(src(&GRID), lights.iter().map(|&(x, y)| lamp(x, y)).collect()))
}

fn light_issues(lights: &[(f64, f64)]) -> Vec<ValidationIssue> {
    validate_level(&make(lights)).into_iter().filter(|i| i.code == IssueCode::LightNotOnWall).collect()
}

fn mount(level: &ParsedLevel, x: f64, y: f64) -> Option<(i32, i32, f64)> {
    light_mount(level, x, y).map(|m| (m.nx, m.ny, m.dist))
}

fn assert_mount(got: Option<(i32, i32, f64)>, nx: i32, ny: i32, dist: f64) {
    let (gx, gy, gd) = got.expect("mounted");
    assert_eq!((gx, gy), (nx, ny));
    assert!((gd - dist).abs() < 1e-9, "dist {gd} vs {dist}");
}

#[test]
fn limits() {
    assert_eq!(LIGHT_MOUNT_MAX, 0.2);
    assert_eq!(LIGHT_MOUNT_MIN, 0.05);
}

#[test]
fn finds_the_carrying_face_on_all_four_sides() {
    let level = make(&[]);
    assert_mount(mount(&level, 2.5, 1.12), 0, 1, 0.12);
    assert_mount(mount(&level, 1.5, 3.88), 0, -1, 0.12);
    assert_mount(mount(&level, 1.12, 2.5), 1, 0, 0.12);
    assert_mount(mount(&level, 5.88, 1.5), -1, 0, 0.12);
}

#[test]
fn picks_the_nearer_face_in_a_corner() {
    assert_mount(mount(&make(&[]), 1.1, 1.15), 1, 0, 0.1);
}

#[test]
fn elevator_and_alarm_switch_carry_doors_and_pushwalls_do_not() {
    let level = parse(src(&["#####", "A.D.E", "##P##", "#####"]));
    assert!(mount(&level, 1.1, 1.5).is_some());
    assert!(mount(&level, 3.9, 1.5).is_some());
    assert!(mount(&level, 1.9, 1.5).is_none());
    assert!(mount(&level, 3.1, 1.5).is_none());
    let push = parse(src(&["#####", "#..E#", "##P##", "#####"]));
    assert!(mount(&push, 2.5, 1.9).is_none());
    assert!(mount(&push, 2.5, 1.1).is_some());
}

#[test]
fn none_for_free_standing_far_or_inside_solid() {
    let level = make(&[]);
    assert!(mount(&level, 2.5, 1.5).is_none());
    assert!(mount(&level, 2.5, 1.21).is_none());
    assert!(mount(&level, 2.5, 1.2).is_some());
    assert!(mount(&level, 0.5, 1.5).is_none());
    assert!(mount(&level, -1.0, 9.0).is_none());
}

#[test]
fn validator_accepts_mounted_lamps() {
    assert_eq!(validate_level(&make(&[(2.5, 1.12), (1.12, 3.5), (5.88, 1.5)])), vec![]);
}

#[test]
fn validator_reports_free_standing_lamps_in_object_order() {
    let issues = light_issues(&[(4.5, 3.5), (2.5, 1.12), (2.5, 1.5)]);
    assert_eq!(issues.iter().map(|i| i.at).collect::<Vec<_>>(), vec![Some((4, 3)), Some((2, 1))]);
}

#[test]
fn every_test_level_lamp_is_mounted_about_0_12_from_its_face() {
    let src = test_level();
    let level = parse(src.clone());
    assert_eq!(validate_level(&level), vec![]);
    let lights: Vec<_> = src.objects.iter().filter(|o| matches!(o, LevelObject::Light { .. })).collect();
    assert_eq!(lights.len(), 9);
    for l in lights {
        let p = l.pos();
        let d = light_mount(&level, p.x, p.y).expect("mounted").dist;
        assert!((d - 0.12).abs() < 5e-7);
    }
}

#[test]
fn too_close_to_a_face_has_no_mount() {
    let level = make(&[]);
    assert!(mount(&level, 2.5, 1.04).is_none());
    assert!(mount(&level, 2.5, 1.0).is_none());
    assert_mount(mount(&level, 2.5, 1.05), 0, 1, 0.05);
    assert!(mount(&level, 1.02, 1.12).is_none());
}

#[test]
fn validator_names_both_limits_and_rejects_lamps_on_a_pushwall() {
    let too_close = light_issues(&[(2.5, 1.03)]);
    assert_eq!(too_close.len(), 1);
    assert!(too_close[0].message.contains("0.05"));
    assert!(too_close[0].message.contains("0.2"));
    let push = parse(with_objects(src(&["#####", "#..E#", "##P##", "#####"]), vec![lamp(2.5, 1.88)]));
    assert!(validate_level(&push).iter().any(|i| i.code == IssueCode::LightNotOnWall));
}
