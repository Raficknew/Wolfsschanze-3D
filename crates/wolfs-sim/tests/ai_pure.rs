//! AI functions that need no other sim module, on hand-built worlds (no create_world): squads and the advice draw,
//! order expiry and hold distances, state bookkeeping and partner pairing.
use std::rc::Rc;

use wolfs_sim::core::{DT, Rng, Vec2, js_round};
use wolfs_sim::level::{Facing, Grid, LevelSource, PlayerStart, parse_level};
use wolfs_sim::sim::ai::fsm::assign_partners;
use wolfs_sim::sim::ai::state::{is_fighting_state, is_on_duty, set_state, start_chase};
use wolfs_sim::sim::ai::tactics::{apply_advice, chase_hold_dist, expire_order, squad_of, squads};
use wolfs_sim::sim::tuning::{AGGR_HOLD, CHASE_HOLD_DIST, ORDER_TTL, enemy_health};
use wolfs_sim::sim::{
    ActiveOrder, ActorKind, AiState, AlarmState, Enemy, Home, Keys, ORDER_IDS, OrderId, Player, SimEvent,
    SquadAdvice, Stats, Status, WeaponId, World,
};

fn raw_enemy(id: usize, kind: ActorKind, x: f64, y: f64) -> Enemy {
    Enemy {
        id,
        kind,
        pos: Vec2::new(x, y),
        angle: 0.0,
        health: enemy_health(kind),
        state: AiState::Stand,
        state_time: 0.0,
        patrol: vec![],
        patrol_idx: 0,
        patrol_dir: 1,
        path: vec![],
        last_seen: None,
        reaction: 0.0,
        cooldown: 0.0,
        shots: 0,
        partner: None,
        boss_id: None,
        repath: 0.0,
        blocked: 0.0,
        blocked_by: None,
        give_way: 0.0,
        stall: 0.0,
        walk: 0.0,
        moved: false,
        last_shot_tick: -1_000_000_000,
        death_tick: -1_000_000_000,
        run_to: None,
        wander: None,
        pause: 0.0,
        home: Home { pos: Vec2::new(x, y), angle: 0.0, patrol: vec![] },
        return_home: false,
        yields: 0,
        owner: None,
        boss: None,
        order: None,
    }
}

/// The HALL of tactics.test.ts with its three guards: 0 and 1 partners, 2 alone.
fn hall_world(seed: u32) -> World {
    let src = LevelSource {
        id: "t".into(),
        name: "T".into(),
        grid: ["##############", "#............#", "#............#", "#............#", "##############"]
            .iter()
            .map(|s| s.to_string())
            .collect(),
        objects: vec![],
        player: PlayerStart { x: 6.0, y: 2.0, facing: Facing::E },
    };
    let level = Rc::new(parse_level(src).unwrap());
    let mut enemies = vec![
        raw_enemy(0, ActorKind::Guard, 2.5, 1.5),
        raw_enemy(1, ActorKind::Guard, 3.5, 1.5),
        raw_enemy(2, ActorKind::Guard, 11.5, 3.5),
    ];
    assign_partners(&mut enemies);
    World {
        tick: 0,
        rng: Rng::new(seed),
        grid: Grid::new(&level),
        level,
        player: Player {
            pos: Vec2::new(6.5, 2.5),
            angle: 0.0,
            health: 100,
            ammo: 16,
            weapons: vec![WeaponId::Knife, WeaponId::Pistol],
            current: WeaponId::Pistol,
            keys: Keys::default(),
            cooldown: 0.0,
            fire_held: false,
            fire_pending: false,
            last_shot_tick: -1_000_000_000,
            last_shot_weapon: WeaponId::Pistol,
            god: false,
            moved: false,
        },
        enemies,
        doors: vec![],
        pushwalls: vec![],
        pickups: vec![],
        lights: vec![],
        alarm: AlarmState { active: false, tick: 0, locked: false },
        player_shots: vec![],
        events: vec![],
        status: Status::Playing,
        stats: Stats::default(),
    }
}

fn weights(order: &[(OrderId, f64)]) -> [f64; 6] {
    let mut out = [0.0; 6];
    for &(id, wt) in order {
        out[ORDER_IDS.iter().position(|&o| o == id).unwrap()] = wt;
    }
    out
}

fn only(squad: usize, order: OrderId) -> SquadAdvice {
    SquadAdvice { squad, order: weights(&[(order, 1.0)]), aggression: Some([0.0, 1.0, 0.0]) }
}

#[test]
fn partners_pair_nearest_within_partner_dist() {
    let w = hall_world(5);
    assert_eq!(w.enemies[0].partner, Some(1));
    assert_eq!(w.enemies[1].partner, Some(0));
    assert_eq!(w.enemies[2].partner, None);
    assert_eq!(squad_of(&w.enemies[1]), 0);
    assert_eq!(squad_of(&w.enemies[2]), 2);
}

#[test]
fn bosses_are_never_partnered() {
    let mut es = vec![raw_enemy(0, ActorKind::Boss, 2.5, 1.5), raw_enemy(1, ActorKind::Guard, 3.5, 1.5)];
    assign_partners(&mut es);
    assert!(es.iter().all(|e| e.partner.is_none()));
}

#[test]
fn squads_are_the_fighting_ones_ascending() {
    let mut w = hall_world(5);
    assert!(squads(&w).is_empty());
    w.enemies[2].state = AiState::Search;
    w.enemies[1].state = AiState::Pain;
    assert_eq!(squads(&w), vec![0, 2]);
    w.enemies[1].owner = Some(9);
    assert_eq!(squads(&w), vec![2]);
}

#[test]
fn idle_and_unknown_squads_draw_nothing() {
    let mut w = hall_world(5);
    apply_advice(&mut w, &[only(0, OrderId::Push), only(2, OrderId::Flank), only(99, OrderId::Push)]);
    assert_eq!(w.rng.state(), 5);
    assert!(w.events.is_empty());
    w.enemies[0].state = AiState::Chase;
    apply_advice(&mut w, &[only(2, OrderId::Push), only(1, OrderId::Push)]);
    assert_eq!(w.rng.state(), 5);
    assert!(w.enemies.iter().all(|e| e.order.is_none()));
}

#[test]
fn draw_follows_the_cumulative_distribution() {
    let mut w = hall_world(5);
    w.enemies[0].state = AiState::Chase;
    let mut seq = Rng::new(w.rng.state());
    for _ in 0..50 {
        let ro = seq.next();
        let ra = seq.next();
        apply_advice(
            &mut w,
            &[SquadAdvice {
                squad: 0,
                order: weights(&[(OrderId::Push, 30.0), (OrderId::Flank, 10.0)]),
                aggression: Some([2.0, 2.0, 0.0]),
            }],
        );
        let ev = std::mem::take(&mut w.events);
        let expect = if ro < 0.75 { OrderId::Push } else { OrderId::Flank };
        assert_eq!(ev, vec![SimEvent::OrderChosen { squad: 0, order: expect }]);
        assert_eq!(w.enemies[0].order.as_ref().unwrap().aggression, if ra < 0.5 { 0 } else { 1 });
        // Partner 1 stands (on duty): it gets nothing.
        assert!(w.enemies[1].order.is_none());
    }
    assert_eq!(w.rng.state(), seq.state());
}

#[test]
fn junk_weights_are_dropped() {
    let mut w = hall_world(5);
    w.enemies[0].state = AiState::Chase;
    w.enemies[1].state = AiState::Search;
    let bad = weights(&[(OrderId::Hold, f64::NAN), (OrderId::Push, f64::INFINITY), (OrderId::Flank, -1.0)]);
    apply_advice(&mut w, &[SquadAdvice { squad: 0, order: bad, aggression: Some([1.0, 1.0, 1.0]) }]);
    assert_eq!(w.rng.state(), 5);
    assert!(w.events.is_empty());
    let mut amb = bad;
    amb[3] = 1e-9;
    apply_advice(&mut w, &[SquadAdvice { squad: 0, order: amb, aggression: Some([0.0, 0.0, 7.0]) }]);
    let until = js_round(ORDER_TTL / DT) as i64;
    let want = Some(ActiveOrder { kind: OrderId::Ambush, aggression: 2, target: None, face: None, until });
    assert_eq!(w.enemies[0].order, want);
    assert_eq!(w.enemies[1].order, want);
}

#[test]
fn invalid_aggression_means_normal_without_a_draw() {
    for aggression in [Some([0.0, 0.0, 0.0]), Some([f64::NAN, -2.0, f64::INFINITY]), None] {
        let mut w = hall_world(5);
        w.enemies[0].state = AiState::Chase;
        let mut seq = Rng::new(5);
        seq.next();
        apply_advice(&mut w, &[SquadAdvice { squad: 0, order: weights(&[(OrderId::Flank, 1.0)]), aggression }]);
        assert_eq!(w.rng.state(), seq.state());
        assert_eq!(w.enemies[0].order.as_ref().unwrap().aggression, 1);
    }
}

#[test]
fn first_advice_per_squad_counts_and_hold_clears() {
    let mut w = hall_world(5);
    w.enemies[0].state = AiState::Attack;
    w.enemies[1].state = AiState::Pain;
    apply_advice(&mut w, &[only(0, OrderId::RaiseAlarm), only(0, OrderId::FallBack)]);
    let mut seq = Rng::new(5);
    seq.next();
    seq.next();
    assert_eq!(w.rng.state(), seq.state());
    assert_eq!(w.enemies[1].order.as_ref().unwrap().kind, OrderId::RaiseAlarm);
    apply_advice(&mut w, &[only(0, OrderId::Hold)]);
    assert!(w.enemies[0].order.is_none() && w.enemies[1].order.is_none());
    assert_eq!(w.events.last(), Some(&SimEvent::OrderChosen { squad: 0, order: OrderId::Hold }));
}

#[test]
fn orders_expire_at_until() {
    let mut w = hall_world(5);
    w.enemies[0].order = Some(ActiveOrder { kind: OrderId::Push, aggression: 1, target: None, face: None, until: 10 });
    w.tick = 9;
    expire_order(&mut w, 0);
    assert!(w.enemies[0].order.is_some());
    w.tick = 10;
    expire_order(&mut w, 0);
    assert!(w.enemies[0].order.is_none());
}

#[test]
fn hold_distance_follows_the_order() {
    let mut e = raw_enemy(0, ActorKind::Guard, 1.5, 1.5);
    assert_eq!(chase_hold_dist(&e), CHASE_HOLD_DIST);
    for (agg, f) in AGGR_HOLD.iter().enumerate() {
        e.order = Some(ActiveOrder { kind: OrderId::Push, aggression: agg as u8, target: None, face: None, until: 0 });
        assert_eq!(chase_hold_dist(&e), CHASE_HOLD_DIST * f);
    }
    e.order = Some(ActiveOrder { kind: OrderId::FallBack, aggression: 2, target: None, face: None, until: 0 });
    assert_eq!(chase_hold_dist(&e), CHASE_HOLD_DIST * AGGR_HOLD[0]);
    for k in [OrderId::Flank, OrderId::Ambush, OrderId::RaiseAlarm] {
        e.order = Some(ActiveOrder { kind: k, aggression: 2, target: None, face: None, until: 0 });
        assert_eq!(chase_hold_dist(&e), CHASE_HOLD_DIST);
    }
}

#[test]
fn set_state_drops_what_the_new_state_does_not_keep() {
    let mut e = raw_enemy(0, ActorKind::Guard, 1.5, 1.5);
    let full = |e: &mut Enemy| {
        e.state_time = 3.0;
        e.yields = 2;
        e.blocked = 1.0;
        e.blocked_by = Some(4);
        e.give_way = 0.3;
        e.stall = 0.4;
        e.run_to = Some(Vec2::new(2.5, 2.5));
        e.wander = Some(Vec2::new(3.5, 3.5));
        e.pause = 1.0;
        e.return_home = true;
        e.order = Some(ActiveOrder { kind: OrderId::Push, aggression: 1, target: None, face: None, until: 9 });
    };
    full(&mut e);
    set_state(&mut e, AiState::Pain);
    assert_eq!((e.state_time, e.yields, e.blocked, e.blocked_by, e.give_way, e.stall), (0.0, 0, 0.0, None, 0.0, 0.0));
    assert!(e.run_to.is_some() && e.wander.is_none() && e.pause == 0.0 && !e.return_home && e.order.is_some());
    full(&mut e);
    set_state(&mut e, AiState::Search);
    assert!(e.run_to.is_none() && e.wander.is_some() && e.return_home && e.order.is_some());
    full(&mut e);
    set_state(&mut e, AiState::RunToAlarm);
    assert!(e.run_to.is_some() && e.order.is_none());
    full(&mut e);
    start_chase(&mut e);
    assert!(e.path.is_empty() && e.repath == 0.0 && e.order.is_some() && e.run_to.is_none());
}

#[test]
fn duty_and_fighting_states() {
    let mut e = raw_enemy(0, ActorKind::Guard, 1.5, 1.5);
    for (s, duty, fight) in [
        (AiState::Stand, true, false),
        (AiState::Patrol, true, false),
        (AiState::Return, true, false),
        (AiState::Alerted, false, true),
        (AiState::Chase, false, true),
        (AiState::Search, false, true),
        (AiState::Attack, false, true),
        (AiState::Pain, false, true),
        (AiState::RunToAlarm, false, false),
        (AiState::Dead, false, false),
    ] {
        e.state = s;
        assert_eq!(is_on_duty(&e), duty, "{s:?}");
        assert_eq!(is_fighting_state(s), fight, "{s:?}");
    }
}
