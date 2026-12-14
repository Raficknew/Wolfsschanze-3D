//! Port of tests/sim/actorCollision.test.ts and tests/sim/decorCollision.test.ts.
mod sim_support;
use sim_support::*;
use wolfs_sim::core::{Vec2, v2};
use wolfs_sim::level::{DecorSprite, Facing};
use wolfs_sim::sim::movement::{is_blocked_tile, move_enemy_by, move_player_by};
use wolfs_sim::sim::tuning::{DOOR_HOLD, ENEMY_RADIUS, PLAYER_RADIUS};
use wolfs_sim::sim::*;

const ROOM: [&str; 6] = ["##########", "#........#", "#........#", "#........#", "#........#", "##########"];
const PE: f64 = PLAYER_RADIUS + ENEMY_RADIUS;
const EE: f64 = 2.0 * ENEMY_RADIUS;
const EPS: f64 = 1e-9;

#[test]
#[ignore = "needs ai"]
fn player_cannot_walk_through_living_enemy() {
    let mut w = mk(&ROOM, 2.0, 2.0, vec![guard(5.5, 2.5, Facing::E)]);
    for _ in 0..120 {
        step(&mut w, &forward());
        assert!(dist(w.player.pos, w.enemies[0].pos) >= PE - EPS);
    }
    assert_close(w.player.pos.x, 5.5 - PE, 9);
    assert_eq!(w.player.pos.y, 2.5);
    assert_eq!(w.enemies[0].pos, v2(5.5, 2.5));
}

#[test]
#[ignore = "needs ai"]
fn player_slides_along_enemy() {
    let mut w = mk(&ROOM, 2.0, 2.0, vec![guard(5.5, 2.5, Facing::E)]);
    w.player.pos = v2(4.8, 2.3);
    for _ in 0..100 {
        move_player_by(&mut w, 0.03, -0.01);
        assert!(dist(w.player.pos, w.enemies[0].pos) >= PE - EPS);
    }
    assert_close(w.player.pos.y, 1.3, 9);
    assert!(w.player.pos.x > 6.0);
}

#[test]
#[ignore = "needs ai"]
fn player_walks_over_dead_body() {
    let mut w = mk(&ROOM, 2.0, 2.0, vec![guard(5.5, 2.5, Facing::E)]);
    w.enemies[0].state = AiState::Dead;
    run(&mut w, &forward(), 100);
    assert!(w.player.pos.x > 6.5);
}

#[test]
#[ignore = "needs ai"]
fn overlap_move_away_allowed_deeper_refused() {
    let mut w = mk(&ROOM, 2.0, 2.0, vec![guard(5.5, 2.5, Facing::E)]);
    w.player.pos = v2(5.2, 2.5);
    move_player_by(&mut w, 0.05, 0.0);
    assert_eq!(w.player.pos, v2(5.2, 2.5));
    move_player_by(&mut w, -0.05, 0.0);
    assert_close(w.player.pos.x, 5.15, 12);
}

#[test]
#[ignore = "needs ai"]
fn enemy_stops_at_player() {
    let mut w = mk(&ROOM, 2.0, 2.0, vec![guard(5.5, 2.5, Facing::W)]);
    let before = w.player.pos;
    for _ in 0..100 {
        move_enemy_by(&mut w, 0, -0.05, 0.0);
        assert!(dist(w.enemies[0].pos, w.player.pos) >= PE - EPS);
    }
    assert_close(w.enemies[0].pos.x, 2.5 + PE, 9);
    assert_eq!(w.player.pos, before);
}

#[test]
#[ignore = "needs ai"]
fn enemies_do_not_overlap() {
    let mut w = mk(&ROOM, 1.0, 4.0, vec![guard(2.5, 2.5, Facing::E), guard(6.5, 2.7, Facing::W)]);
    for _ in 0..100 {
        move_enemy_by(&mut w, 0, 0.05, 0.002);
        move_enemy_by(&mut w, 1, -0.05, 0.0);
        assert!(dist(w.enemies[0].pos, w.enemies[1].pos) >= EE - EPS);
    }
    w.enemies[1].state = AiState::Dead;
    let x = w.enemies[0].pos.x;
    move_enemy_by(&mut w, 0, 0.05, 0.0);
    assert_close(w.enemies[0].pos.x, x + 0.05, 12);
}

#[test]
#[ignore = "needs ai"]
fn door_stays_open_while_enemy_stands_in_it() {
    let mut w = mk(&["#######", "#.D...#", "#######"], 1.0, 1.0, vec![guard(4.5, 1.5, Facing::E)]);
    w.enemies[0].pos = v2(2.5, 1.5);
    step(&mut w, &use_cmd());
    run(&mut w, &idle(), (60.0 * (DOOR_HOLD + 3.0)) as usize);
    assert_eq!(w.doors[0].state, DoorState::Open);
    assert_eq!(w.enemies[0].state, AiState::Stand);
    w.enemies[0].pos = v2(4.5, 1.5);
    run(&mut w, &idle(), 3);
    assert_eq!(w.doors[0].state, DoorState::Closing);
}

// ---- decor ----

const BIG: [&str; 8] = ["###########", "#.........#", "#.........#", "#.........#", "#.........#", "#.........#", "#.........#", "###########"];
const BARREL_HALF: f64 = 0.35625 / 2.0;

fn push(w: &mut World, dx: f64, dy: f64, n: usize) {
    for _ in 0..n {
        move_player_by(w, dx, dy);
    }
}

#[test]
#[ignore = "needs ai"]
fn walks_past_barrel_beside_its_footprint() {
    let mut w = mk(&["#######", "#.....#", "#######"], 1.0, 1.0, vec![decor(DecorSprite::Barrel, 3.5, 1.2, None)]);
    move_player_by(&mut w, 0.0, 0.25);
    assert_eq!(w.player.pos.y, 1.75);
    run(&mut w, &forward(), 120);
    assert!(w.player.pos.x > 4.5);
    assert_eq!(w.player.pos.y, 1.75);
}

#[test]
#[ignore = "needs ai"]
fn is_blocked_tile_ignores_decor() {
    let w = mk(&["#######", "#.....#", "#######"], 1.0, 1.0, vec![decor(DecorSprite::Barrel, 3.5, 1.5, None)]);
    assert!(!is_blocked_tile(&w, 3, 1));
}

#[test]
#[ignore = "needs ai"]
fn stops_at_face_from_four_sides() {
    let (cx, cy) = (5.5, 3.5);
    let cases: [(Vec2, (f64, f64), bool, f64); 4] = [
        (v2(2.5, cy), (0.05, 0.0), true, cx - BARREL_HALF - PLAYER_RADIUS),
        (v2(8.5, cy), (-0.05, 0.0), true, cx + BARREL_HALF + PLAYER_RADIUS),
        (v2(cx, 1.5), (0.0, 0.05), false, cy - BARREL_HALF - PLAYER_RADIUS),
        (v2(cx, 6.5), (0.0, -0.05), false, cy + BARREL_HALF + PLAYER_RADIUS),
    ];
    for (from, d, along_x, stop) in cases {
        let mut w = mk(&BIG, 1.0, 1.0, vec![decor(DecorSprite::Barrel, cx, cy, None)]);
        w.player.pos = from;
        push(&mut w, d.0, d.1, 120);
        let (a, o, fo) = if along_x { (w.player.pos.x, w.player.pos.y, from.y) } else { (w.player.pos.y, w.player.pos.x, from.x) };
        assert!((a - stop).abs() < EPS, "{d:?}");
        assert_eq!(o, fo);
    }
}

#[test]
#[ignore = "needs ai"]
fn facing_e_w_swaps_width_and_depth() {
    let (cx, cy) = (5.5, 3.5);
    let mut from_west = mk(&BIG, 1.0, 1.0, vec![decor(DecorSprite::Table, cx, cy, Some(Facing::E))]);
    from_west.player.pos = v2(2.5, cy);
    push(&mut from_west, 0.05, 0.0, 120);
    assert!((from_west.player.pos.x - (cx - 0.375 / 2.0 - PLAYER_RADIUS)).abs() < EPS);
    let mut from_north = mk(&BIG, 1.0, 1.0, vec![decor(DecorSprite::Table, cx, cy, Some(Facing::W))]);
    from_north.player.pos = v2(cx, 1.5);
    push(&mut from_north, 0.0, 0.05, 120);
    assert!((from_north.player.pos.y - (cy - 0.6375 / 2.0 - PLAYER_RADIUS)).abs() < EPS);
    let mut south = mk(&BIG, 1.0, 1.0, vec![decor(DecorSprite::Table, cx, cy, Some(Facing::S))]);
    south.player.pos = v2(2.5, cy);
    push(&mut south, 0.05, 0.0, 120);
    assert!((south.player.pos.x - (cx - 0.6375 / 2.0 - PLAYER_RADIUS)).abs() < EPS);
}

#[test]
#[ignore = "needs ai"]
fn footprint_crossing_into_neighbour_blocks_there() {
    let mut w = mk(&BIG, 1.0, 1.0, vec![decor(DecorSprite::Bunk, 5.2, 3.5, Some(Facing::N))]);
    w.player.pos = v2(4.55, 1.5);
    push(&mut w, 0.0, 0.05, 120);
    assert!((w.player.pos.y - (3.5 - 0.45 / 2.0 - PLAYER_RADIUS)).abs() < EPS);
}

#[test]
#[ignore = "needs ai"]
fn stops_moving_enemy_at_face() {
    let mut w = mk(&BIG, 1.0, 6.0, vec![decor(DecorSprite::Barrel, 5.5, 3.5, None), guard(2.5, 3.5, Facing::E)]);
    for _ in 0..120 {
        move_enemy_by(&mut w, 0, 0.05, 0.0);
    }
    assert!((w.enemies[0].pos.x - (5.5 - BARREL_HALF - ENEMY_RADIUS)).abs() < EPS);
    assert_eq!(w.enemies[0].pos.y, 3.5);
}

#[test]
#[ignore = "needs ai"]
fn sliding_along_face_keeps_parallel_component() {
    let (cx, cy) = (5.5, 3.5);
    let mut w = mk(&BIG, 1.0, 1.0, vec![decor(DecorSprite::Barrel, cx, cy, None)]);
    let face = cx - BARREL_HALF - PLAYER_RADIUS;
    w.player.pos = v2(face - 0.01, cy - 0.1);
    move_player_by(&mut w, 0.05, 0.02);
    assert!((w.player.pos.x - face).abs() < EPS);
    assert_close(w.player.pos.y, cy - 0.08, 12);
    move_player_by(&mut w, 0.05, 0.02);
    assert!((w.player.pos.x - face).abs() < EPS);
    assert_close(w.player.pos.y, cy - 0.06, 12);
    move_player_by(&mut w, 0.05, -0.02);
    assert_close(w.player.pos.y, cy - 0.08, 12);
    push(&mut w, 0.05, 0.05, 40);
    assert!(w.player.pos.x > cx + 1.0);
}

#[test]
#[ignore = "needs ai"]
fn overlapping_body_not_trapped() {
    let (cx, cy) = (5.5, 3.5);
    let mut w = mk(&BIG, 1.0, 1.0, vec![decor(DecorSprite::Barrel, cx, cy, None)]);
    let start = v2(cx - BARREL_HALF - PLAYER_RADIUS + 0.1, cy);
    w.player.pos = start;
    move_player_by(&mut w, 0.05, 0.0);
    assert_eq!(w.player.pos.x, start.x);
    move_player_by(&mut w, -0.05, 0.0);
    assert_close(w.player.pos.x, start.x - 0.05, 12);
    push(&mut w, -0.05, 0.0, 10);
    assert!(w.player.pos.x < start.x - 0.4);
}
