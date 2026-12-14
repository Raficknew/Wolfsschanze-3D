//! Port of tests/sim/ai/tacticsFlankAmbush.test.ts.
mod ai_support;

use ai_support::*;
use wolfs_sim::core::{Vec2, angle_to, norm_angle};
use wolfs_sim::level::{Facing, LevelObject};
use wolfs_sim::sim::ai::combat::damage_enemy;
use wolfs_sim::sim::ai::perception::can_see;
use wolfs_sim::sim::ai::state::{set_state, start_chase};
use wolfs_sim::sim::ai::tactics::{ambush_spot, flank_target};
use wolfs_sim::sim::{
    ActiveOrder, AiState, Command, DoorState, Lock, OrderId, World, default_loadout, step,
};

fn room() -> Vec<String> {
    let mut g = vec!["###############".to_string()];
    g.extend((0..9).map(|_| "#.............#".to_string()));
    g.extend(["###############".to_string(), "#.#############".to_string(), "###############".to_string()]);
    g
}

const DOORS: [&str; 12] = [
    "#############",
    "#.....#.....#",
    "#.....B.....#",
    "#.....#.....#",
    "#.....#.....#",
    "#.....D.....#",
    "#.....#.....#",
    "#.....#.....#",
    "#.....D.....#",
    "#############",
    "#.###########",
    "#############",
];
const POCKET_HALL: [&str; 7] = [
    "################",
    "#..............#",
    "#..............#",
    "#..............#",
    "################",
    "#..#############",
    "################",
];
const WALL_DOOR: [&str; 11] = [
    "############",
    "#..........#",
    "#..........#",
    "#..........#",
    "###D##.#####",
    "#..........#",
    "#..........#",
    "#..........#",
    "############",
    "#.##########",
    "############",
];

fn mka(grid: &[&str], objects: Vec<LevelObject>, player: (f64, f64)) -> World {
    let mut w = world_with(grid, objects, (player.0, player.1, Facing::W), 5, &default_loadout());
    w.player.god = true;
    w
}

fn mk_room(objects: Vec<LevelObject>, player: (f64, f64)) -> World {
    let r = room();
    let rows: Vec<&str> = r.iter().map(String::as_str).collect();
    mka(&rows, objects, player)
}

fn gd(x: f64, y: f64, f: Facing) -> LevelObject {
    guard(x, y, f)
}

fn facing(w: &World, i: usize, at: Vec2) -> f64 {
    let e = &w.enemies[i];
    norm_angle(e.angle - angle_to(e.pos, at)).abs()
}

fn fight(w: &mut World, i: usize, last_seen: Vec2, cooldown: f64) {
    let e = &mut w.enemies[i];
    start_chase(e);
    e.last_seen = Some(last_seen);
    e.cooldown = cooldown;
}

fn give(w: &mut World, i: usize, kind: OrderId, aggression: u8, until: i64, target: Option<Vec2>, face: Option<Vec2>) {
    w.enemies[i].order = Some(ActiveOrder { kind, aggression, target, face, until });
}

fn give1(w: &mut World, i: usize, kind: OrderId) {
    give(w, i, kind, 1, 1_000_000_000, None, None);
}

fn pair(w: &mut World, a: usize, b: usize) {
    w.enemies[a].partner = Some(b);
    w.enemies[b].partner = Some(a);
}

fn run(w: &mut World, n: usize) {
    for _ in 0..n {
        step(w, &Command::default());
    }
}

fn kind(w: &World, i: usize) -> Option<OrderId> {
    w.enemies[i].order.as_ref().map(|o| o.kind)
}

fn target(w: &World, i: usize) -> Option<Vec2> {
    w.enemies[i].order.as_ref().and_then(|o| o.target)
}

const BIG: f64 = 1e9;

#[test]
#[ignore = "needs sim-core/levels"]
fn flank_goes_to_the_far_side_from_the_partner() {
    let seen = v(7.5, 5.5);
    let flank = |partner: Vec2| -> (Vec2, Option<Vec2>) {
        let mut w = mk_room(vec![gd(partner.x, partner.y, Facing::S), gd(7.5, 9.5, Facing::E)], (1.5, 11.5));
        pair(&mut w, 1, 0);
        fight(&mut w, 1, seen, BIG);
        give1(&mut w, 1, OrderId::Flank);
        run(&mut w, 400);
        assert_eq!(w.enemies[1].state, AiState::Chase);
        assert_eq!(kind(&w, 1), Some(OrderId::Flank));
        assert!(facing(&w, 1, seen) < 1e-9);
        (w.enemies[1].pos, target(&w, 1))
    };
    let (east, east_target) = flank(v(2.5, 5.5));
    assert_eq!(tile_of(east), (9, 5));
    assert_eq!(east_target, Some(v(9.5, 5.5)));
    let (west, _) = flank(v(12.5, 5.5));
    assert_eq!(tile_of(west), (2, 5));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn flank_of_a_lone_or_widowed_enemy() {
    let seen = v(7.5, 5.5);
    let mut lone = mk_room(vec![gd(2.5, 5.5, Facing::E)], (1.5, 11.5));
    fight(&mut lone, 0, seen, BIG);
    give1(&mut lone, 0, OrderId::Flank);
    run(&mut lone, 400);
    assert_eq!(tile_of(lone.enemies[0].pos), (9, 5));

    let mut w = mk_room(vec![gd(2.5, 5.5, Facing::E), gd(12.5, 5.5, Facing::E)], (1.5, 11.5));
    pair(&mut w, 0, 1);
    damage_enemy(&mut w, 1, 1000);
    fight(&mut w, 0, seen, BIG);
    give1(&mut w, 0, OrderId::Flank);
    run(&mut w, 400);
    assert_eq!(tile_of(w.enemies[0].pos), (9, 5));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn flank_without_candidate_is_push_without_last_seen_dropped() {
    let mut w = mka(&POCKET_HALL, vec![gd(4.5, 2.5, Facing::E)], (1.5, 5.5));
    fight(&mut w, 0, v(2.5, 5.5), BIG);
    give(&mut w, 0, OrderId::Flank, 2, 5000, None, None);
    run(&mut w, 1);
    assert_eq!(
        w.enemies[0].order,
        Some(ActiveOrder { kind: OrderId::Push, aggression: 2, target: None, face: None, until: 5000 })
    );

    let mut s = mka(&POCKET_HALL, vec![gd(4.5, 2.5, Facing::E)], (1.5, 5.5));
    set_state(&mut s.enemies[0], AiState::Search);
    s.enemies[0].last_seen = None;
    give1(&mut s, 0, OrderId::Flank);
    run(&mut s, 1);
    assert!(s.enemies[0].order.is_none());
}

#[test]
#[ignore = "needs sim-core/levels"]
fn ambush_waits_beside_the_nearest_unlocked_door() {
    let mut w = mka(&DOORS, vec![gd(2.5, 5.5, Facing::E)], (1.5, 10.5));
    fight(&mut w, 0, v(9.5, 8.5), BIG);
    give1(&mut w, 0, OrderId::Ambush);
    run(&mut w, 300);
    assert_eq!(tile_of(w.enemies[0].pos), (4, 8));
    assert_eq!(kind(&w, 0), Some(OrderId::Ambush));
    assert_eq!(target(&w, 0), Some(v(4.5, 8.5)));
    let door = v(6.5, 8.5);
    assert!(facing(&w, 0, door) < 1e-9);
    assert_eq!(w.enemies[0].state, AiState::Chase);
    run(&mut w, 60);
    assert_eq!(tile_of(w.enemies[0].pos), (4, 8));
    assert!(facing(&w, 0, door) < 1e-9);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn ambush_ignores_a_locked_door_and_takes_one_tile_when_two_is_taken() {
    let mut w = mka(&DOORS, vec![gd(2.5, 4.5, Facing::E)], (1.5, 10.5));
    let brass = w.doors.iter().position(|d| d.lock == Lock::Brass).unwrap();
    let d = &mut w.doors[brass];
    d.state = DoorState::Open;
    d.open = 1.0;
    d.timer = 0.0;
    fight(&mut w, 0, v(9.5, 2.5), BIG);
    give1(&mut w, 0, OrderId::Ambush);
    run(&mut w, 300);
    assert_eq!(target(&w, 0), Some(v(4.5, 5.5)));
    assert_eq!(tile_of(w.enemies[0].pos), (4, 5));

    let mut t = mka(&DOORS, vec![gd(2.5, 7.5, Facing::E), gd(4.5, 5.5, Facing::N)], (1.5, 10.5));
    fight(&mut t, 0, v(9.5, 2.5), BIG);
    give1(&mut t, 0, OrderId::Ambush);
    run(&mut t, 1);
    assert_eq!(target(&t, 0), Some(v(5.5, 5.5)));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn ambush_with_no_door_is_dropped() {
    let make = || {
        let mut w = mka(&POCKET_HALL, vec![gd(2.5, 2.5, Facing::E)], (1.5, 5.5));
        fight(&mut w, 0, v(12.5, 2.5), BIG);
        w
    };
    let mut plain = make();
    let mut ordered = make();
    give1(&mut ordered, 0, OrderId::Ambush);
    run(&mut plain, 1);
    run(&mut ordered, 1);
    assert!(ordered.enemies[0].order.is_none());
    assert_eq!(ordered.enemies[0].pos, plain.enemies[0].pos);
    run(&mut plain, 120);
    run(&mut ordered, 120);
    assert_eq!(ordered.enemies[0].pos, plain.enemies[0].pos);
    assert_eq!(ordered.enemies[0].state, plain.enemies[0].state);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn ambush_ends_on_sight_of_the_player() {
    let make = || {
        let mut w = mka(&DOORS, vec![gd(2.5, 5.5, Facing::E)], (4.5, 3.5));
        fight(&mut w, 0, v(9.5, 8.5), BIG);
        let p = w.player.pos;
        w.enemies[0].angle = angle_to(w.enemies[0].pos, p);
        w
    };
    let mut plain = make();
    let mut ordered = make();
    give1(&mut ordered, 0, OrderId::Ambush);
    run(&mut plain, 1);
    run(&mut ordered, 1);
    assert!(ordered.enemies[0].order.is_none());
    assert_eq!(ordered.enemies[0].pos, plain.enemies[0].pos);

    let mut w = mka(&DOORS, vec![gd(2.5, 5.5, Facing::E)], (1.5, 10.5));
    fight(&mut w, 0, v(9.5, 8.5), BIG);
    give1(&mut w, 0, OrderId::Ambush);
    run(&mut w, 300);
    assert_eq!(kind(&w, 0), Some(OrderId::Ambush));
    w.player.pos = v(5.5, 8.5);
    run(&mut w, 1);
    assert!(w.enemies[0].order.is_none());

    let mut r = mka(&DOORS, vec![gd(2.5, 5.5, Facing::E)], (4.5, 3.5));
    fight(&mut r, 0, v(9.5, 8.5), 0.0);
    let p = r.player.pos;
    r.enemies[0].angle = angle_to(r.enemies[0].pos, p);
    give1(&mut r, 0, OrderId::Ambush);
    run(&mut r, 1);
    assert_eq!(r.enemies[0].state, AiState::Attack);
    assert_eq!(kind(&r, 0), Some(OrderId::Ambush));
    run(&mut r, 1);
    assert!(r.enemies[0].order.is_none());
}

#[test]
#[ignore = "needs sim-core/levels"]
fn an_unreachable_flank_or_ambush_target_falls_back_to_vanilla() {
    for k in [OrderId::Flank, OrderId::Ambush] {
        let make = || {
            let mut w = mka(&POCKET_HALL, vec![gd(4.5, 1.5, Facing::E)], (14.5, 1.5));
            fight(&mut w, 0, v(14.5, 1.5), BIG);
            w
        };
        let mut plain = make();
        let mut ordered = make();
        let face = if k == OrderId::Ambush { Some(v(2.5, 5.5)) } else { None };
        give(&mut ordered, 0, k, 1, 1_000_000_000, Some(v(1.5, 5.5)), face);
        run(&mut plain, 1);
        run(&mut ordered, 1);
        assert!(ordered.enemies[0].order.is_none(), "{k:?}");
        assert!(ordered.enemies[0].pos.x > 4.5, "{k:?}");
        assert_eq!(ordered.enemies[0].pos, plain.enemies[0].pos, "{k:?}");
        run(&mut plain, 60);
        run(&mut ordered, 60);
        assert_eq!(ordered.enemies[0].pos, plain.enemies[0].pos, "{k:?}");
    }
}

#[test]
#[ignore = "needs sim-core/levels"]
fn pair_members_ambushing_one_door_wait_on_different_tiles() {
    let mut w = mka(&DOORS, vec![gd(2.5, 5.5, Facing::W), gd(2.5, 4.5, Facing::W)], (1.5, 10.5));
    pair(&mut w, 0, 1);
    for i in 0..2 {
        fight(&mut w, i, v(9.5, 5.5), BIG);
        give1(&mut w, i, OrderId::Ambush);
    }
    run(&mut w, 1);
    assert_eq!(target(&w, 0), Some(v(4.5, 5.5)));
    assert_eq!(target(&w, 1), Some(v(5.5, 5.5)));
    run(&mut w, 300);
    assert_eq!(tile_of(w.enemies[0].pos), (4, 5));
    assert_eq!(tile_of(w.enemies[1].pos), (5, 5));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn ambush_at_a_door_in_a_horizontal_wall_waits_along_y() {
    let mut n = mka(&WALL_DOOR, vec![gd(5.5, 2.5, Facing::W)], (1.5, 9.5));
    fight(&mut n, 0, v(5.5, 6.5), BIG);
    give1(&mut n, 0, OrderId::Ambush);
    run(&mut n, 300);
    assert_eq!(target(&n, 0), Some(v(3.5, 2.5)));
    assert_eq!(n.enemies[0].order.as_ref().unwrap().face, Some(v(3.5, 4.5)));
    assert_eq!(tile_of(n.enemies[0].pos), (3, 2));
    assert!(facing(&n, 0, v(3.5, 4.5)) < 1e-9);

    let mut s = mka(&WALL_DOOR, vec![gd(5.5, 6.5, Facing::W)], (1.5, 9.5));
    fight(&mut s, 0, v(5.5, 1.5), BIG);
    give1(&mut s, 0, OrderId::Ambush);
    run(&mut s, 300);
    assert_eq!(target(&s, 0), Some(v(3.5, 6.5)));
    assert_eq!(tile_of(s.enemies[0].pos), (3, 6));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn targets_do_not_depend_on_the_unseen_player() {
    let flank_with = |player: (f64, f64)| {
        let w = mk_room(vec![gd(2.5, 5.5, Facing::W)], player);
        assert!(!can_see(&w, 0));
        flank_target(&w, 0, v(7.5, 5.5))
    };
    assert_eq!(flank_with((1.5, 11.5)), Some(v(9.5, 5.5)));
    assert_eq!(flank_with((9.5, 5.5)), Some(v(9.5, 5.5)));
    let ambush_with = |player: (f64, f64)| {
        let mut w = mka(&DOORS, vec![gd(2.5, 5.5, Facing::N)], player);
        w.enemies[0].last_seen = Some(v(9.5, 8.5));
        assert!(!can_see(&w, 0));
        ambush_spot(&w, 0).map(|(t, _)| t)
    };
    assert_eq!(ambush_with((1.5, 10.5)), Some(v(4.5, 8.5)));
    assert_eq!(ambush_with((4.5, 8.5)), Some(v(4.5, 8.5)));
}
