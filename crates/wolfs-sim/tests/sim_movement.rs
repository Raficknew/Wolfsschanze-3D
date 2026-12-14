//! Port of tests/sim/movement.test.ts.
mod sim_support;
use sim_support::*;
use std::f64::consts::PI;
use wolfs_sim::core::{DT, v2};
use wolfs_sim::level::{BossId, DecorObject, DecorSprite, EnemyKind, Facing, LevelObject, LightColor, LightMode, PickupKind, Arena, Tile};
use wolfs_sim::sim::movement::move_player_by;
use wolfs_sim::sim::tuning::{PLAYER_RADIUS, PLAYER_SPEED};
use wolfs_sim::sim::*;

const BIG: [&str; 8] = ["###########", "#.........#", "#.........#", "#.........#", "#.........#", "#.........#", "#.........#", "###########"];

#[test]
#[ignore = "needs ai"]
fn create_world_places_player_at_tile_centre() {
    let w = create_world(room(&BIG, 3.0, 2.0, vec![], Facing::S), 1, &default_loadout());
    assert_eq!(w.player.pos, v2(3.5, 2.5));
    assert_close(w.player.angle, PI / 2.0, 12);
    assert_eq!(w.status, Status::Playing);
    assert_eq!(w.tick, 0);
}

#[test]
#[ignore = "needs ai"]
fn create_world_copies_loadout() {
    let lo = default_loadout();
    let mut w = create_world(room(&BIG, 1.0, 1.0, vec![], Facing::E), 1, &lo);
    w.player.weapons.push(WeaponId::Lmg);
    assert_eq!(lo.weapons, vec![WeaponId::Knife, WeaponId::Pistol]);
}

#[test]
#[ignore = "needs ai"]
fn create_world_builds_everything() {
    let objects = vec![
        guard(1.5, 1.5, Facing::W),
        LevelObject::Enemy { kind: EnemyKind::Dog, x: 3.5, y: 1.5, facing: Facing::N, patrol: vec![v2(3.5, 2.5)] },
        LevelObject::Boss { id: BossId::Ratzenhuber, x: 5.5, y: 2.5, facing: Facing::W, arena: Arena { x0: 1, y0: 1, x1: 5, y1: 2 } },
        LevelObject::Light { x: 1.5, y: 2.5, color: LightColor::Warm, mode: LightMode::Broken, alarm_only: false },
        LevelObject::Light { x: 5.5, y: 1.5, color: LightColor::Red, mode: LightMode::Steady, alarm_only: false },
        pickup(PickupKind::Medkit, 3.5, 2.5),
    ];
    let w = create_world(room(&["#######", "#.D.B.#", "#.P.I.#", "#######"], 1.0, 2.0, objects, Facing::E), 5, &default_loadout());
    let doors: Vec<_> = w.doors.iter().map(|d| (d.x, d.y, d.lock)).collect();
    assert_eq!(doors, vec![(2, 1, Lock::None), (4, 1, Lock::Brass), (4, 2, Lock::Iron)]);
    assert_eq!(w.pushwalls.len(), 1);
    let es: Vec<_> = w.enemies.iter().map(|e| (e.id, e.kind, e.health, e.state)).collect();
    assert_eq!(
        es,
        vec![(0, ActorKind::Guard, 25, AiState::Stand), (1, ActorKind::Dog, 15, AiState::Patrol), (2, ActorKind::Boss, 400, AiState::Stand)]
    );
    assert_eq!(w.lights, vec![LightState { id: 0, broken: true }, LightState { id: 1, broken: false }]);
    assert_eq!(w.pickups, vec![Pickup { kind: PickupKind::Medkit, pos: v2(3.5, 2.5), taken: false, amount: None }]);
    assert_eq!(w.stats, Stats { kills: 0, enemies: 3, secrets: 0, secrets_total: 1 });
}

#[test]
#[ignore = "needs ai"]
fn moves_forward_at_player_speed() {
    let mut w = mk(&BIG, 1.0, 3.0, vec![]);
    let x0 = w.player.pos.x;
    run(&mut w, &forward(), 60);
    assert_close(w.player.pos.x - x0, PLAYER_SPEED, 6);
    assert_close(w.player.pos.y, 3.5, 9);
    assert_eq!(w.tick, 60);
}

#[test]
#[ignore = "needs ai"]
fn strafe_is_perpendicular() {
    let mut w = mk(&BIG, 3.0, 1.0, vec![]);
    run(&mut w, &Command { strafe: 1, ..idle() }, 30);
    assert_close(w.player.pos.x, 3.5, 9);
    assert_close(w.player.pos.y - 1.5, PLAYER_SPEED / 2.0, 6);
}

#[test]
#[ignore = "needs ai"]
fn diagonal_is_not_faster() {
    let mut w = mk(&BIG, 2.0, 2.0, vec![]);
    run(&mut w, &Command { forward: 1, strafe: 1, ..idle() }, 30);
    assert_close(dist(w.player.pos, v2(2.5, 2.5)), PLAYER_SPEED / 2.0, 6);
}

#[test]
#[ignore = "needs ai"]
fn turn_is_added_and_normalized() {
    let mut w = create_world(room(&BIG, 2.0, 2.0, vec![], Facing::W), 1, &default_loadout());
    step(&mut w, &Command { turn: 0.5, ..idle() });
    assert_close(w.player.angle, PI + 0.5 - 2.0 * PI, 12);
}

#[test]
#[ignore = "needs ai"]
fn slides_along_wall() {
    let mut w = mk(&BIG, 9.0, 2.0, vec![]);
    w.player.angle = PI / 4.0;
    run(&mut w, &forward(), 60);
    assert_close(w.player.pos.x, 10.0 - PLAYER_RADIUS, 9);
    let expected_dy = PLAYER_SPEED * DT * (PI / 4.0).sin() * 60.0;
    assert!((w.player.pos.y - 2.5 - expected_dy).abs() < expected_dy * 0.01);
}

#[test]
#[ignore = "needs ai"]
fn stops_exactly_at_wall_face() {
    let mut w = mk(&BIG, 1.0, 3.0, vec![]);
    run(&mut w, &forward(), 200);
    assert_close(w.player.pos.x, 10.0 - PLAYER_RADIUS, 9);
    assert_close(w.player.pos.y, 3.5, 9);
}

#[test]
#[ignore = "needs ai"]
fn fast_movement_never_enters_wall() {
    let mut w = mk(&BIG, 5.0, 3.0, vec![]);
    w.player.angle = PI / 4.0;
    for _ in 0..600 {
        step(&mut w, &forward());
        let (x, y) = (w.player.pos.x, w.player.pos.y);
        assert_eq!(w.grid.tile(x.floor() as i32, y.floor() as i32), Tile::Empty);
        assert!((1.0 + PLAYER_RADIUS - 1e-9..=10.0 - PLAYER_RADIUS + 1e-9).contains(&x));
        assert!((1.0 + PLAYER_RADIUS - 1e-9..=7.0 - PLAYER_RADIUS + 1e-9).contains(&y));
    }
    assert!((w.player.pos.x - (10.0 - PLAYER_RADIUS)).abs() < 0.01);
    assert!((w.player.pos.y - (7.0 - PLAYER_RADIUS)).abs() < 0.01);
}

#[test]
#[ignore = "needs ai"]
fn large_displacement_uses_substeps() {
    let mut w = mk(&BIG, 8.0, 3.0, vec![]);
    move_player_by(&mut w, 1.5, 0.0);
    assert_close(w.player.pos.x, 10.0 - PLAYER_RADIUS, 9);
    assert_close(w.player.pos.y, 3.5, 9);
    let mut thin = mk(&["#######", "#..#..#", "#######"], 1.0, 1.0, vec![]);
    move_player_by(&mut thin, 4.0, 0.0);
    assert_close(thin.player.pos.x, 3.0 - PLAYER_RADIUS, 9);
}

#[test]
#[ignore = "needs ai"]
fn slides_past_convex_corner() {
    let grid = ["###########", "#.........#", "#.........#", "#.........#", "#....#....#", "#.........#", "#.........#", "#.........#", "###########"];
    for a in [0.75, 0.785, 0.82_f64] {
        let mut w = mk(&grid, 1.0, 1.0, vec![]);
        w.player.pos = v2(5.0 - 3.0 * a.cos(), 4.0 - 3.0 * a.sin());
        w.player.angle = a;
        run(&mut w, &forward(), 180);
        let (x, y) = (w.player.pos.x, w.player.pos.y);
        assert!(x >= 6.25 - 1e-9 || y >= 5.25 - 1e-9);
    }
}

#[test]
#[ignore = "needs ai"]
fn overlapping_closed_door_moving_away() {
    let g = ["#####", "#.D.#", "#####"];
    let mut east = mk(&g, 1.0, 1.0, vec![]);
    east.player.pos = v2(3.1, 1.5);
    move_player_by(&mut east, 0.05, 0.0);
    assert_close(east.player.pos.x, 3.15, 9);
    assert!(east.player.pos.x > 3.0);
    let mut west = mk(&g, 1.0, 1.0, vec![]);
    west.player.pos = v2(1.9, 1.5);
    move_player_by(&mut west, -0.05, 0.0);
    assert_close(west.player.pos.x, 1.85, 9);
    assert!(west.player.pos.x < 2.0);
}

#[test]
#[ignore = "needs ai"]
fn overlapping_wall_moving_in_does_not_advance() {
    let g = ["#####", "#.#.#", "#####"];
    let mut west = mk(&g, 1.0, 1.0, vec![]);
    west.player.pos = v2(1.9, 1.5);
    move_player_by(&mut west, 0.05, 0.0);
    assert_close(west.player.pos.x, 1.9, 9);
    let mut east = mk(&g, 3.0, 1.0, vec![]);
    east.player.pos = v2(3.1, 1.5);
    move_player_by(&mut east, -0.05, 0.0);
    assert_close(east.player.pos.x, 3.1, 9);
}

#[test]
#[ignore = "needs ai"]
fn door_blocks_until_open_09() {
    let mut w = mk(&["#####", "#.D.#", "#####"], 1.0, 1.0, vec![]);
    run(&mut w, &forward(), 60);
    assert!(w.player.pos.x <= 2.0 - PLAYER_RADIUS + 1e-9);
    w.doors[0].open = 0.89;
    run(&mut w, &forward(), 30);
    assert!(w.player.pos.x < 2.0);
    w.doors[0].open = 0.9;
    run(&mut w, &forward(), 60);
    assert!(w.player.pos.x > 3.0);
}

#[test]
#[ignore = "needs ai"]
fn solid_decor_blocks_non_solid_does_not() {
    let g = ["#######", "#.....#", "#######"];
    let mut solid = mk(&g, 1.0, 1.0, vec![decor(DecorSprite::Barrel, 3.5, 1.5, None)]);
    run(&mut solid, &forward(), 120);
    assert_close(solid.player.pos.x, 3.5 - 0.35625 / 2.0 - PLAYER_RADIUS, 9);
    let soft = LevelObject::Decor(DecorObject { sprite: DecorSprite::Barrel, x: 3.5, y: 1.5, solid: false, facing: None });
    let mut soft = mk(&g, 1.0, 1.0, vec![soft]);
    run(&mut soft, &forward(), 120);
    assert!(soft.player.pos.x > 4.0);
}

#[test]
#[ignore = "needs ai"]
fn step_does_nothing_when_not_playing() {
    let mut w = mk(&BIG, 1.0, 3.0, vec![]);
    w.status = Status::Dead;
    run(&mut w, &Command { forward: 1, turn: 0.3, ..idle() }, 10);
    assert_eq!(w.tick, 0);
    assert_eq!(w.player.pos, v2(1.5, 3.5));
    assert_eq!(w.player.angle, 0.0);
}

#[test]
#[ignore = "needs ai"]
fn take_events_drains() {
    let mut w = mk(&BIG, 1.0, 3.0, vec![]);
    w.events.push(SimEvent::Alarm);
    assert_eq!(take_events(&mut w), vec![SimEvent::Alarm]);
    assert!(w.events.is_empty());
    assert!(take_events(&mut w).is_empty());
}
