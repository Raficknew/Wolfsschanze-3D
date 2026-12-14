//! Port of tests/sim/ai/tacticsOrders.test.ts.
mod ai_support;

use ai_support::*;
use wolfs_sim::core::{DT, Rng, Vec2, angle_to, js_round, norm_angle};
use wolfs_sim::level::{Facing, LevelObject};
use wolfs_sim::sim::ai::combat::damage_enemy;
use wolfs_sim::sim::ai::state::{set_state, start_chase};
use wolfs_sim::sim::ai::tactics::apply_advice;
use wolfs_sim::sim::alarm::trigger_alarm;
use wolfs_sim::sim::hash::hash_world;
use wolfs_sim::sim::tuning::{AGGR_HOLD, CHASE_HOLD_DIST, ORDER_TTL, SEARCH_TIME};
use wolfs_sim::sim::{
    ActiveOrder, Actor, AiState, Command, ORDER_IDS, OrderId, SimEvent, SquadAdvice, World, default_loadout, step,
    take_events,
};

const HALL: [&str; 5] = ["################", "#..............#", "#..............#", "#..............#", "################"];
const POCKET_HALL: [&str; 7] = [
    "################",
    "#..............#",
    "#..............#",
    "#..............#",
    "################",
    "#..#############",
    "################",
];
const SWITCH_HALL: [&str; 7] =
    ["############", "#..........#", "#..........#", "#..........A", "############", "#.##########", "############"];
const LONG_HALL: [&str; 5] = [
    "####################",
    "#..................#",
    "#..................#",
    "#..................#",
    "####################",
];
const LONG_POCKET: [&str; 7] = [
    "####################",
    "#..................#",
    "#..................#",
    "#..................#",
    "####################",
    "#..#################",
    "####################",
];

fn mko(grid: &[&str], objects: Vec<LevelObject>, player: (f64, f64), seed: u32) -> World {
    let mut w = world_with(grid, objects, (player.0, player.1, Facing::W), seed, &default_loadout());
    w.player.god = true;
    w
}

fn gd(x: f64, y: f64, f: Facing) -> LevelObject {
    guard(x, y, f)
}

fn dist(a: Vec2, b: Vec2) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

fn fight(w: &mut World, i: usize, cooldown: f64) {
    let p = w.player.pos;
    let e = &mut w.enemies[i];
    start_chase(e);
    e.last_seen = Some(p);
    e.cooldown = cooldown;
}

fn give(w: &mut World, i: usize, kind: OrderId, aggression: u8, until: i64) {
    w.enemies[i].order = Some(ActiveOrder { kind, aggression, target: None, face: None, until });
}

const FOREVER: i64 = 1_000_000_000;

fn pair(w: &mut World, a: usize, b: usize) {
    w.enemies[a].partner = Some(b);
    w.enemies[b].partner = Some(a);
}

fn run(w: &mut World, n: usize) -> Vec<SimEvent> {
    let mut out = Vec::new();
    for _ in 0..n {
        step(w, &Command::default());
        out.extend(take_events(w));
    }
    out
}

fn kind(w: &World, i: usize) -> Option<OrderId> {
    w.enemies[i].order.as_ref().map(|o| o.kind)
}

fn target(w: &World, i: usize) -> Option<Vec2> {
    w.enemies[i].order.as_ref().and_then(|o| o.target)
}

#[test]
#[ignore = "needs sim-core/levels"]
fn push_holds_closer_when_reckless() {
    let held = |order: Option<u8>| -> f64 {
        let mut w = mko(&HALL, vec![gd(2.5, 2.5, Facing::E)], (13.5, 2.5), 5);
        fight(&mut w, 0, 1e9);
        if let Some(a) = order {
            give(&mut w, 0, OrderId::Push, a, FOREVER);
        }
        run(&mut w, 600);
        assert_eq!(w.enemies[0].state, AiState::Chase);
        dist(w.enemies[0].pos, w.player.pos)
    };
    let vanilla = held(None);
    let step = 0.1;
    assert!(vanilla <= CHASE_HOLD_DIST && vanilla > CHASE_HOLD_DIST - step);
    assert_eq!(held(Some(1)), vanilla);
    let reckless = held(Some(2));
    assert!(reckless <= CHASE_HOLD_DIST * AGGR_HOLD[2] && reckless > CHASE_HOLD_DIST * AGGR_HOLD[2] - step);
    let cautious = held(Some(0));
    assert!(cautious <= CHASE_HOLD_DIST * AGGR_HOLD[0] && cautious > CHASE_HOLD_DIST * AGGR_HOLD[0] - step);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn push_walks_to_last_seen_in_a_search_with_the_alarm_off() {
    let mut w = mko(&POCKET_HALL, vec![gd(2.5, 2.5, Facing::W)], (1.5, 5.5), 5);
    set_state(&mut w.enemies[0], AiState::Search);
    w.enemies[0].last_seen = Some(v(8.5, 1.5));
    give(&mut w, 0, OrderId::Push, 1, FOREVER);
    let mut ticks = 0;
    while ticks < 300 && tile_of(w.enemies[0].pos) != (8, 1) {
        run(&mut w, 1);
        ticks += 1;
    }
    assert_eq!(tile_of(w.enemies[0].pos), (8, 1));
    assert_eq!(w.enemies[0].state, AiState::Search);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn fall_back_walks_to_the_partner() {
    let mut w = mko(&HALL, vec![gd(2.5, 2.5, Facing::W), gd(8.5, 2.5, Facing::E)], (14.5, 2.5), 5);
    pair(&mut w, 0, 1);
    fight(&mut w, 1, 1e9);
    give(&mut w, 1, OrderId::FallBack, 2, FOREVER);
    run(&mut w, 300);
    let a = &w.enemies[1];
    assert_eq!(tile_of(a.pos), (3, 2));
    assert_eq!(a.state, AiState::Chase);
    assert_eq!(kind(&w, 1), Some(OrderId::FallBack));
    assert_eq!(target(&w, 1), Some(v(3.5, 2.5)));
    assert!(norm_angle(a.angle - angle_to(a.pos, a.last_seen.unwrap())).abs() < 1e-9);
    assert_eq!(w.enemies[0].pos, v(2.5, 2.5));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn fall_back_retreats_with_the_player_close() {
    let make = || {
        let mut w = mko(&HALL, vec![gd(2.5, 2.5, Facing::W), gd(11.5, 2.5, Facing::E)], (13.5, 2.5), 5);
        pair(&mut w, 0, 1);
        fight(&mut w, 1, 1e9);
        w
    };
    let mut plain = make();
    let mut ordered = make();
    give(&mut ordered, 1, OrderId::FallBack, 1, FOREVER);
    let tgt = v(3.5, 2.5);
    let before = dist(ordered.enemies[1].pos, tgt);
    run(&mut plain, 30);
    run(&mut ordered, 30);
    assert_eq!(kind(&ordered, 1), Some(OrderId::FallBack));
    assert!(dist(ordered.enemies[1].pos, tgt) < before - 0.5);
    assert_ne!(ordered.enemies[1].pos, plain.enemies[1].pos);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn fall_back_without_a_living_partner_walks_to_the_post() {
    let mut w = mko(&HALL, vec![gd(2.5, 2.5, Facing::W), gd(8.5, 2.5, Facing::E)], (14.5, 2.5), 5);
    pair(&mut w, 0, 1);
    damage_enemy(&mut w, 0, 1000);
    w.enemies[1].pos = v(11.5, 2.5);
    fight(&mut w, 1, 1e9);
    give(&mut w, 1, OrderId::FallBack, 1, FOREVER);
    run(&mut w, 300);
    assert_eq!(tile_of(w.enemies[1].pos), (8, 2));
    assert_eq!(target(&w, 1), Some(v(8.5, 2.5)));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn raise_alarm_sends_exactly_one_runner() {
    let mut w = mko(&SWITCH_HALL, vec![gd(7.5, 2.5, Facing::E), gd(8.5, 2.5, Facing::E)], (1.5, 5.5), 9);
    assert_eq!(w.enemies[0].partner, Some(1));
    for i in 0..2 {
        fight(&mut w, i, 1e9);
        w.enemies[i].last_seen = Some(v(2.5, 2.5));
        give(&mut w, i, OrderId::RaiseAlarm, 1, FOREVER);
    }
    run(&mut w, 1);
    let states: Vec<AiState> = w.enemies.iter().map(|e| e.state).collect();
    assert_eq!(states, vec![AiState::Chase, AiState::RunToAlarm]);
    assert!(w.enemies.iter().all(|e| e.order.is_none()));
    let mut alarms = 0;
    for _ in 0..300 {
        alarms += run(&mut w, 1).iter().filter(|e| matches!(e, SimEvent::Alarm)).count();
        assert!(w.enemies.iter().filter(|e| e.state == AiState::RunToAlarm).count() <= 1);
    }
    assert_eq!(alarms, 1);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn raise_alarm_with_the_alarm_on_changes_nothing_but_the_order() {
    let mut w = mko(&SWITCH_HALL, vec![gd(7.5, 2.5, Facing::E), gd(8.5, 2.5, Facing::E)], (1.5, 5.5), 9);
    trigger_alarm(&mut w);
    for i in 0..2 {
        fight(&mut w, i, 1e9);
        give(&mut w, i, OrderId::RaiseAlarm, 1, FOREVER);
    }
    run(&mut w, 1);
    assert!(!w.enemies.iter().any(|e| e.state == AiState::RunToAlarm));
    assert!(w.enemies.iter().all(|e| e.order.is_none()));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn a_visible_player_is_shot_at_despite_any_order() {
    for k in [OrderId::Push, OrderId::Flank, OrderId::Ambush, OrderId::FallBack, OrderId::RaiseAlarm] {
        for aggression in 0..3u8 {
            let mut w = mko(&SWITCH_HALL, vec![gd(4.5, 3.5, Facing::E)], (9.5, 3.5), 5);
            fight(&mut w, 0, 0.0);
            give(&mut w, 0, k, aggression, FOREVER);
            run(&mut w, 1);
            assert_eq!(w.enemies[0].state, AiState::Attack, "{k:?}/{aggression}");
            assert_eq!(kind(&w, 0), Some(k), "{k:?}/{aggression}");
            let shots = run(&mut w, 30)
                .into_iter()
                .filter(|e| matches!(e, SimEvent::Shot { by: Actor::Enemy(0), .. }))
                .count();
            assert_eq!(shots, 1, "{k:?}/{aggression}");
        }
    }
}

#[test]
#[ignore = "needs sim-core/levels"]
fn an_unreachable_order_target_falls_back_to_vanilla() {
    let make = || {
        let mut w = mko(&POCKET_HALL, vec![gd(1.5, 5.5, Facing::S), gd(4.5, 1.5, Facing::E)], (14.5, 1.5), 5);
        pair(&mut w, 0, 1);
        fight(&mut w, 1, 1e9);
        w
    };
    let mut plain = make();
    let mut ordered = make();
    give(&mut ordered, 1, OrderId::FallBack, 1, FOREVER);
    run(&mut plain, 1);
    run(&mut ordered, 1);
    assert!(ordered.enemies[1].order.is_none());
    assert!(ordered.enemies[1].pos.x > 4.5);
    assert_eq!(ordered.enemies[1].pos, plain.enemies[1].pos);
    run(&mut plain, 60);
    run(&mut ordered, 60);
    assert_eq!(ordered.enemies[1].pos, plain.enemies[1].pos);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn orders_expire_after_order_ttl() {
    let mut w = mko(&HALL, vec![gd(2.5, 2.5, Facing::E)], (13.5, 2.5), 5);
    fight(&mut w, 0, 1e9);
    let until = w.tick + js_round(ORDER_TTL / DT) as i64;
    let mut order = [0.0; 6];
    order[1] = 1.0;
    let tactics = vec![SquadAdvice { squad: 0, order, aggression: Some([0.0, 0.0, 1.0]) }];
    step(&mut w, &Command { tactics, ..Command::default() });
    assert_eq!(
        w.enemies[0].order,
        Some(ActiveOrder { kind: OrderId::Push, aggression: 2, target: None, face: None, until })
    );
    while w.tick < until {
        run(&mut w, 1);
    }
    assert_eq!(w.enemies[0].state, AiState::Chase);
    assert_eq!(kind(&w, 0), Some(OrderId::Push));
    run(&mut w, 1);
    assert!(w.enemies[0].order.is_none());
}

#[test]
#[ignore = "needs sim-core/levels"]
fn set_state_and_death_clear_the_order() {
    let mut w = mko(&HALL, vec![gd(2.5, 2.5, Facing::E)], (13.5, 2.5), 5);
    for s in [AiState::Alerted, AiState::Chase, AiState::Search, AiState::Attack, AiState::Pain] {
        give(&mut w, 0, OrderId::Push, 1, FOREVER);
        set_state(&mut w.enemies[0], s);
        assert_eq!(kind(&w, 0), Some(OrderId::Push), "{s:?}");
    }
    for s in [AiState::Stand, AiState::Patrol, AiState::Return, AiState::RunToAlarm, AiState::Dead] {
        give(&mut w, 0, OrderId::Push, 1, FOREVER);
        set_state(&mut w.enemies[0], s);
        assert!(w.enemies[0].order.is_none(), "{s:?}");
    }
    fight(&mut w, 0, 1e9);
    give(&mut w, 0, OrderId::FallBack, 1, FOREVER);
    damage_enemy(&mut w, 0, 1000);
    assert_eq!(w.enemies[0].state, AiState::Dead);
    assert!(w.enemies[0].order.is_none());
}

#[test]
#[ignore = "needs sim-core/levels"]
fn flank_and_ambush_are_carried_out() {
    let make = || {
        let mut w = mko(&POCKET_HALL, vec![gd(2.5, 2.5, Facing::E)], (13.5, 2.5), 5);
        fight(&mut w, 0, 1e9);
        w
    };
    let mut plain = make();
    run(&mut plain, 400);
    let mut flank = make();
    give(&mut flank, 0, OrderId::Flank, 2, FOREVER);
    run(&mut flank, 400);
    assert_eq!(kind(&flank, 0), Some(OrderId::Flank));
    assert!(target(&flank, 0).is_some());
    assert_ne!(flank.enemies[0].pos, plain.enemies[0].pos);
    let mut ambush = make();
    give(&mut ambush, 0, OrderId::Ambush, 2, FOREVER);
    run(&mut ambush, 400);
    assert!(ambush.enemies[0].order.is_none());
    assert_eq!(ambush.enemies[0].pos, plain.enemies[0].pos);
    assert_eq!(ambush.enemies[0].state, plain.enemies[0].state);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn hold_leaves_vanilla_behaviour() {
    let make = || {
        let mut w = mko(&HALL, vec![gd(2.5, 2.5, Facing::E), gd(3.5, 2.5, Facing::E)], (13.5, 2.5), 5);
        for i in 0..2 {
            fight(&mut w, i, 0.0);
        }
        w
    };
    let mut plain = make();
    let mut held = make();
    for i in 0..2 {
        give(&mut held, i, OrderId::Push, 2, FOREVER);
    }
    let mut order = [0.0; 6];
    order[ORDER_IDS.iter().position(|&o| o == OrderId::Hold).unwrap()] = 1.0;
    apply_advice(&mut held, &[SquadAdvice { squad: 0, order, aggression: Some([0.0, 1.0, 0.0]) }]);
    take_events(&mut held);
    assert!(held.enemies.iter().all(|e| e.order.is_none()));
    plain.rng = Rng::new(held.rng.state());
    run(&mut plain, 300);
    run(&mut held, 300);
    assert_eq!(hash_world(&held), hash_world(&plain));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn both_members_falling_back_meet() {
    let mut w = mko(&LONG_HALL, vec![gd(12.5, 2.5, Facing::E), gd(2.5, 2.5, Facing::E)], (17.5, 2.5), 5);
    pair(&mut w, 0, 1);
    for i in 0..2 {
        fight(&mut w, i, 1e9);
        give(&mut w, i, OrderId::FallBack, 1, FOREVER);
    }
    let seen = w.player.pos;
    let start = [dist(w.enemies[0].pos, seen), dist(w.enemies[1].pos, seen)];
    let mut nearest = start;
    for _ in 0..600 {
        run(&mut w, 1);
        nearest[0] = nearest[0].min(dist(w.enemies[0].pos, seen));
        nearest[1] = nearest[1].min(dist(w.enemies[1].pos, seen));
    }
    assert_eq!(kind(&w, 0), Some(OrderId::FallBack));
    assert_eq!(kind(&w, 1), Some(OrderId::FallBack));
    assert_eq!(target(&w, 1), Some(v(2.5, 2.5)));
    assert!(dist(w.enemies[0].pos, w.enemies[1].pos) <= 1.5);
    assert!(nearest[0] >= start[0] - 1e-9 && nearest[1] >= start[1] - 1e-9);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn the_member_farther_from_the_threat_holds_also_as_the_lower_id() {
    let mut w = mko(&LONG_HALL, vec![gd(2.5, 2.5, Facing::E), gd(12.5, 2.5, Facing::E)], (17.5, 2.5), 5);
    pair(&mut w, 0, 1);
    for i in [1, 0] {
        fight(&mut w, i, 1e9);
        give(&mut w, i, OrderId::FallBack, 1, FOREVER);
    }
    run(&mut w, 600);
    assert_eq!(target(&w, 0), Some(v(2.5, 2.5)));
    assert_eq!(w.enemies[0].pos, v(2.5, 2.5));
    assert_eq!(target(&w, 1), Some(v(3.5, 2.5)));
    assert_eq!(tile_of(w.enemies[1].pos), (3, 2));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn the_spot_beside_the_partner_is_never_the_last_seen_tile() {
    let mut w = mko(&HALL, vec![gd(5.5, 2.5, Facing::W), gd(7.2, 2.5, Facing::W)], (13.5, 1.5), 5);
    pair(&mut w, 0, 1);
    fight(&mut w, 1, 1e9);
    w.enemies[1].last_seen = Some(v(6.5, 2.5));
    give(&mut w, 1, OrderId::FallBack, 1, FOREVER);
    run(&mut w, 1);
    assert_eq!(target(&w, 1), Some(v(5.5, 3.5)));
}

fn search_after(last_seen: Vec2, done: impl Fn(&World) -> bool) -> (usize, (i32, i32)) {
    let mut w = mko(&LONG_POCKET, vec![gd(2.5, 2.5, Facing::W)], (1.5, 5.5), 5);
    set_state(&mut w.enemies[0], AiState::Search);
    w.enemies[0].last_seen = Some(last_seen);
    let until = w.tick + js_round(ORDER_TTL / DT) as i64;
    give(&mut w, 0, OrderId::Push, 1, until);
    let mut guard_ticks = 0;
    while !done(&w) && guard_ticks < 2000 {
        run(&mut w, 1);
        guard_ticks += 1;
    }
    assert_eq!(w.enemies[0].state, AiState::Search);
    let at = tile_of(w.enemies[0].pos);
    let mut ticks = 0;
    while w.enemies[0].state == AiState::Search && ticks < 2000 {
        run(&mut w, 1);
        ticks += 1;
    }
    assert_eq!(w.enemies[0].state, AiState::Stand);
    (ticks, at)
}

fn search_ticks() -> usize {
    js_round(SEARCH_TIME / DT) as usize
}

#[test]
#[ignore = "needs sim-core/levels"]
fn search_timer_kept_when_the_order_expires_mid_walk() {
    let (ticks, at) = search_after(v(17.5, 2.5), |w| w.enemies[0].order.is_none());
    assert!(at.0 > 5 && at.0 < 17);
    assert!(ticks >= search_ticks() - 1);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn search_timer_kept_when_the_walk_arrives() {
    let (ticks, at) = search_after(v(7.5, 2.5), |w| tile_of(w.enemies[0].pos).0 == 7 && w.enemies[0].path.is_empty());
    assert_eq!(at, (7, 2));
    assert!(ticks >= search_ticks() - 1);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn raise_alarm_while_another_runs_makes_no_second_runner() {
    let mut w = mko(&SWITCH_HALL, vec![gd(2.5, 1.5, Facing::E), gd(8.5, 3.5, Facing::W)], (1.5, 5.5), 9);
    set_state(&mut w.enemies[0], AiState::RunToAlarm);
    w.enemies[0].run_to = Some(v(10.5, 3.5));
    fight(&mut w, 1, 1e9);
    w.enemies[1].last_seen = Some(v(2.5, 2.5));
    give(&mut w, 1, OrderId::RaiseAlarm, 1, FOREVER);
    assert!(!w.alarm.active);
    run(&mut w, 1);
    assert_eq!(w.enemies[0].state, AiState::RunToAlarm);
    assert_eq!(w.enemies[1].state, AiState::Chase);
    assert!(w.enemies[1].order.is_none());
    let mut alarms = 0;
    for _ in 0..600 {
        alarms += run(&mut w, 1).iter().filter(|e| matches!(e, SimEvent::Alarm)).count();
        assert!(w.enemies.iter().filter(|e| e.state == AiState::RunToAlarm).count() <= 1);
        assert_ne!(w.enemies[1].state, AiState::RunToAlarm);
    }
    assert_eq!(alarms, 1);
}
