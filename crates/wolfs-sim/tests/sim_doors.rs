//! Port of tests/sim/doors.test.ts, pushwalls.test.ts and use.test.ts.
mod sim_support;
use sim_support::*;
use wolfs_sim::level::{Facing, Tile};
use wolfs_sim::sim::doors::{is_passable, update_doors};
use wolfs_sim::sim::movement::{is_blocked_tile, move_player_by};
use wolfs_sim::sim::tuning::{DOOR_HOLD, DOOR_PASSABLE_OPEN};
use wolfs_sim::sim::use_::try_use;
use wolfs_sim::sim::*;

const TICKS_OPEN: usize = 31;
fn ticks_hold() -> usize {
    (DOOR_HOLD * 60.0).ceil() as usize + 2
}

fn corridor(cell: char, objects: Vec<wolfs_sim::level::LevelObject>) -> World {
    let row = format!("#.{cell}...#");
    mk(&["#######", &row, "#######"], 1.0, 1.0, objects)
}

#[test]
#[ignore = "needs ai"]
fn use_opens_door() {
    let mut w = corridor('D', vec![]);
    step(&mut w, &use_cmd());
    assert_eq!(w.doors[0].state, DoorState::Opening);
    assert!(take_events(&mut w).contains(&SimEvent::Door { x: 2, y: 1, open: true }));
    run(&mut w, &idle(), TICKS_OPEN);
    assert_eq!(w.doors[0].open, 1.0);
    assert_eq!(w.doors[0].state, DoorState::Open);
    assert!(w.doors[0].open >= DOOR_PASSABLE_OPEN);
}

#[test]
#[ignore = "needs ai"]
fn door_opens_in_half_a_second() {
    let mut w = corridor('D', vec![]);
    step(&mut w, &use_cmd());
    run(&mut w, &idle(), 28);
    assert_eq!(w.doors[0].state, DoorState::Opening);
    run(&mut w, &idle(), 4);
    assert_eq!(w.doors[0].state, DoorState::Open);
}

#[test]
#[ignore = "needs ai"]
fn use_on_open_door_resets_hold() {
    let mut w = corridor('D', vec![]);
    step(&mut w, &use_cmd());
    run(&mut w, &idle(), TICKS_OPEN + 120);
    let before = w.doors[0].timer;
    step(&mut w, &use_cmd());
    assert_eq!(w.doors[0].state, DoorState::Open);
    assert!(w.doors[0].timer > before);
}

#[test]
#[ignore = "needs ai"]
fn use_on_closing_door_reopens() {
    let mut w = corridor('D', vec![]);
    step(&mut w, &use_cmd());
    run(&mut w, &idle(), TICKS_OPEN + ticks_hold());
    assert_eq!(w.doors[0].state, DoorState::Closing);
    step(&mut w, &use_cmd());
    assert_eq!(w.doors[0].state, DoorState::Opening);
}

#[test]
#[ignore = "needs ai"]
fn door_auto_closes() {
    let mut w = corridor('D', vec![]);
    step(&mut w, &use_cmd());
    run(&mut w, &idle(), TICKS_OPEN);
    take_events(&mut w);
    run(&mut w, &idle(), ticks_hold());
    assert!(take_events(&mut w).contains(&SimEvent::Door { x: 2, y: 1, open: false }));
    run(&mut w, &idle(), TICKS_OPEN);
    assert_eq!(w.doors[0].open, 0.0);
    assert_eq!(w.doors[0].state, DoorState::Closed);
}

#[test]
#[ignore = "needs ai"]
fn door_stays_open_while_player_in_it() {
    let mut w = corridor('D', vec![]);
    step(&mut w, &use_cmd());
    run(&mut w, &idle(), TICKS_OPEN);
    w.player.pos.x = 2.5;
    run(&mut w, &idle(), ticks_hold() + 120);
    assert_eq!(w.doors[0].state, DoorState::Open);
    w.player.pos.x = 1.5;
    run(&mut w, &idle(), 3);
    assert_eq!(w.doors[0].state, DoorState::Closing);
}

#[test]
#[ignore = "needs ai"]
fn door_stays_open_for_living_enemy_closes_for_dead() {
    let mut w = corridor('D', vec![guard(4.5, 1.5, Facing::W)]);
    w.enemies[0].pos.x = 2.5;
    step(&mut w, &use_cmd());
    run(&mut w, &idle(), TICKS_OPEN + ticks_hold() + 120);
    assert_eq!(w.doors[0].state, DoorState::Open);
    w.enemies[0].state = AiState::Dead;
    run(&mut w, &idle(), 3);
    assert_eq!(w.doors[0].state, DoorState::Closing);
}

#[test]
#[ignore = "needs ai"]
fn closing_door_reopens_when_entered() {
    let mut w = corridor('D', vec![]);
    step(&mut w, &use_cmd());
    run(&mut w, &idle(), TICKS_OPEN + ticks_hold());
    assert_eq!(w.doors[0].state, DoorState::Closing);
    w.player.pos.x = 2.5;
    update_doors(&mut w);
    assert_eq!(w.doors[0].state, DoorState::Opening);
}

#[test]
#[ignore = "needs ai"]
fn locked_door_without_key() {
    let mut w = corridor('B', vec![]);
    step(&mut w, &use_cmd());
    assert_eq!(take_events(&mut w), vec![SimEvent::Locked { key: KeyKind::Brass }]);
    assert_eq!(w.doors[0].state, DoorState::Closed);
}

#[test]
#[ignore = "needs ai"]
fn wrong_key_does_not_open_iron_door() {
    let mut w = corridor('I', vec![]);
    w.player.keys.brass = true;
    step(&mut w, &use_cmd());
    assert_eq!(take_events(&mut w), vec![SimEvent::Locked { key: KeyKind::Iron }]);
    assert_eq!(w.doors[0].state, DoorState::Closed);
}

#[test]
#[ignore = "needs ai"]
fn locked_door_opens_with_key() {
    let mut w = corridor('B', vec![]);
    w.player.keys.brass = true;
    step(&mut w, &use_cmd());
    assert_eq!(w.doors[0].state, DoorState::Opening);
    assert_eq!(take_events(&mut w), vec![SimEvent::Door { x: 2, y: 1, open: true }]);
    assert!(w.player.keys.brass);
}

// ---- pushwalls ----

fn hall(objects: Vec<wolfs_sim::level::LevelObject>) -> World {
    mk(&["#######", "#.P..##", "#######"], 1.0, 1.0, objects)
}

#[test]
#[ignore = "needs ai"]
fn pushwall_moves_two_tiles_and_counts_secret() {
    let mut w = hall(vec![]);
    step(&mut w, &use_cmd());
    assert_eq!(w.stats.secrets, 1);
    assert!(take_events(&mut w).contains(&SimEvent::Pushwall { x: 2, y: 1 }));
    assert_eq!((w.pushwalls[0].dx, w.pushwalls[0].dy), (1, 0));
    assert!(w.pushwalls[0].active);
    assert_eq!(w.grid.tile(2, 1), Tile::Empty);
    run(&mut w, &idle(), 130);
    let p = w.pushwalls[0].clone();
    assert!(p.done && !p.active);
    assert_eq!(p.offset, 2.0);
    assert_eq!(w.stats.secrets, 1);
    assert_eq!(w.grid.tile(4, 1), Tile::Pushwall);
    assert!(is_blocked_tile(&w, 4, 1));
    assert!(!is_blocked_tile(&w, 2, 1));
    w.player.pos.x = 3.5;
    move_player_by(&mut w, 2.0, 0.0);
    assert_close(w.player.pos.x, 4.0 - 0.25, 9);
    w.player.pos.x = 1.5;
    move_player_by(&mut w, 1.0, 0.0);
    assert!(w.player.pos.x > 2.4);
}

#[test]
#[ignore = "needs ai"]
fn moving_block_is_impassable() {
    let mut w = hall(vec![]);
    step(&mut w, &use_cmd());
    run(&mut w, &idle(), 30);
    assert!(!is_passable(&w, 2, 1));
    assert!(!is_passable(&w, 3, 1));
    assert!(is_passable(&w, 4, 1));
}

#[test]
#[ignore = "needs ai"]
fn pushwall_stops_before_player() {
    let mut w = hall(vec![]);
    step(&mut w, &use_cmd());
    w.player.pos.x = 4.5;
    run(&mut w, &idle(), 130);
    assert!(w.pushwalls[0].done);
    assert_eq!(w.pushwalls[0].offset, 1.0);
    assert_eq!(w.grid.tile(3, 1), Tile::Pushwall);
    assert!(is_blocked_tile(&w, 3, 1));
}

#[test]
#[ignore = "needs ai"]
fn pushwall_stops_before_enemy() {
    let mut w = hall(vec![guard(4.5, 1.5, Facing::W)]);
    step(&mut w, &use_cmd());
    run(&mut w, &idle(), 130);
    assert_eq!(w.pushwalls[0].offset, 1.0);
    assert_eq!(w.grid.tile(3, 1), Tile::Pushwall);
}

#[test]
#[ignore = "needs ai"]
fn pushwall_does_not_start_if_blocked() {
    let mut w = mk(&["#####", "#.P##", "#####"], 1.0, 1.0, vec![]);
    step(&mut w, &use_cmd());
    assert_eq!(w.stats.secrets, 0);
    assert!(!w.pushwalls[0].active);
    assert_eq!(w.grid.tile(2, 1), Tile::Pushwall);
    assert!(take_events(&mut w).is_empty());
}

#[test]
#[ignore = "needs ai"]
fn pushwall_cannot_be_reused() {
    let mut w = hall(vec![]);
    step(&mut w, &use_cmd());
    run(&mut w, &idle(), 130);
    take_events(&mut w);
    w.player.pos.x = 3.5;
    step(&mut w, &use_cmd());
    assert_eq!(w.stats.secrets, 1);
    assert!(take_events(&mut w).is_empty());
    assert_eq!(w.grid.tile(4, 1), Tile::Pushwall);
    assert!(w.pushwalls[0].done);
}

// ---- use ----

#[test]
#[ignore = "needs ai"]
fn elevator_completes_level() {
    let mut w = mk(&["####", "#.E#", "####"], 1.0, 1.0, vec![]);
    step(&mut w, &use_cmd());
    assert_eq!(w.status, Status::Complete);
    assert!(take_events(&mut w).contains(&SimEvent::LevelComplete));
}

#[test]
#[ignore = "needs ai"]
fn use_with_nothing_ahead() {
    let mut w = mk(&["#######", "#.....#", "#####D#", "#######"], 1.0, 1.0, vec![]);
    step(&mut w, &use_cmd());
    assert!(take_events(&mut w).is_empty());
    assert_eq!(w.status, Status::Playing);
}

#[test]
#[ignore = "needs ai"]
fn use_target_within_range() {
    let mut w = mk(&["#######", "#..D..#", "#######"], 1.0, 1.0, vec![]);
    step(&mut w, &use_cmd());
    assert_eq!(w.doors[0].state, DoorState::Closed);
    assert!(take_events(&mut w).is_empty());
}

#[test]
#[ignore = "needs ai"]
fn use_hits_wall_first() {
    let mut w = mk(&["####", "#.##", "####"], 1.0, 1.0, vec![]);
    try_use(&mut w);
    assert!(take_events(&mut w).is_empty());
}

#[test]
#[ignore = "needs ai"]
fn no_use_without_command() {
    let mut w = mk(&["####", "#.E#", "####"], 1.0, 1.0, vec![]);
    step(&mut w, &idle());
    assert_eq!(w.status, Status::Playing);
}
