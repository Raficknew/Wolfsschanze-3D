//! Port of tests/sim/ai/tactics.test.ts (squad advice). The vanilla-run cases (no advice changes nothing, the same
//! advice stream gives the same hash) are covered by the oracle runs; the audio case belongs to the game crate.
mod ai_support;

use std::rc::Rc;

use ai_support::*;
use wolfs_sim::core::{DT, Rng, js_round};
use wolfs_sim::level::{Facing, data, parse_level};
use wolfs_sim::sim::ai::tactics::{apply_advice, squad_of, squads};
use wolfs_sim::sim::hash::hash_world;
use wolfs_sim::sim::tuning::ORDER_TTL;
use wolfs_sim::sim::{
    ActiveOrder, ActorKind, AiState, Command, ORDER_IDS, OrderId, SimEvent, SquadAdvice, World, create_world,
    default_loadout, step, take_events,
};

const HALL: [&str; 5] = ["##############", "#............#", "#............#", "#............#", "##############"];

fn mkt(seed: u32) -> World {
    world_with(
        &HALL,
        vec![guard(2.5, 1.5, Facing::S), guard(3.5, 1.5, Facing::S), guard(11.5, 3.5, Facing::W)],
        (6.0, 2.0, Facing::E),
        seed,
        &default_loadout(),
    )
}

fn set_states(w: &mut World, states: &[(usize, AiState)]) {
    for &(id, s) in states {
        w.enemies[id].state = s;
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

fn order_events(events: Vec<SimEvent>) -> Vec<SimEvent> {
    events.into_iter().filter(|e| matches!(e, SimEvent::OrderChosen { .. })).collect()
}

#[test]
#[ignore = "needs sim-core/levels"]
fn advice_for_an_unknown_or_idle_squad_is_ignored() {
    let mut w = mkt(5);
    assert_eq!(squads(&w), Vec::<usize>::new());
    let before = hash_world(&w);
    apply_advice(&mut w, &[only(0, OrderId::Push), only(2, OrderId::Flank), only(99, OrderId::Push)]);
    assert_eq!(hash_world(&w), before);
    assert!(w.events.is_empty());

    set_states(&mut w, &[(0, AiState::Chase)]);
    assert_eq!(squads(&w), vec![0]);
    let rng_before = w.rng.state();
    apply_advice(&mut w, &[only(2, OrderId::Push), only(1, OrderId::Push)]);
    assert_eq!(w.rng.state(), rng_before);
    assert!(w.events.is_empty());
    assert!(w.enemies.iter().all(|e| e.order.is_none()));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn invalid_probabilities_are_ignored_valid_ones_normalised() {
    let mut w = mkt(5);
    set_states(&mut w, &[(0, AiState::Chase), (1, AiState::Search)]);
    let rng0 = w.rng.state();
    let bad = weights(&[(OrderId::Hold, f64::NAN), (OrderId::Push, f64::INFINITY), (OrderId::Flank, -1.0)]);
    apply_advice(&mut w, &[SquadAdvice { squad: 0, order: bad, aggression: Some([1.0, 1.0, 1.0]) }]);
    assert_eq!(w.rng.state(), rng0);
    assert!(w.events.is_empty());
    assert!(w.enemies[0].order.is_none());

    let mut with_ambush = bad;
    with_ambush[3] = 1e-9;
    apply_advice(&mut w, &[SquadAdvice { squad: 0, order: with_ambush, aggression: Some([0.0, 0.0, 7.0]) }]);
    assert_eq!(order_events(take_events(&mut w)), vec![SimEvent::OrderChosen { squad: 0, order: OrderId::Ambush }]);
    let until = w.tick + js_round(ORDER_TTL / DT) as i64;
    assert_eq!(
        w.enemies[0].order,
        Some(ActiveOrder { kind: OrderId::Ambush, aggression: 2, target: None, face: None, until })
    );
    assert_eq!(w.enemies[1].order, w.enemies[0].order);

    let mut w2 = mkt(5);
    set_states(&mut w2, &[(0, AiState::Chase)]);
    let mut seq = Rng::new(w2.rng.state());
    for _ in 0..50 {
        let ro = seq.next();
        let ra = seq.next();
        apply_advice(
            &mut w2,
            &[SquadAdvice {
                squad: 0,
                order: weights(&[(OrderId::Push, 30.0), (OrderId::Flank, 10.0)]),
                aggression: Some([2.0, 2.0, 0.0]),
            }],
        );
        let expect = if ro < 0.75 { OrderId::Push } else { OrderId::Flank };
        assert_eq!(order_events(take_events(&mut w2)), vec![SimEvent::OrderChosen { squad: 0, order: expect }]);
        assert_eq!(w2.enemies[0].order.as_ref().unwrap().aggression, if ra < 0.5 { 0 } else { 1 });
    }
    assert_eq!(w2.rng.state(), seq.state());
}

#[test]
#[ignore = "needs sim-core/levels"]
fn invalid_aggression_defaults_to_normal_without_a_draw() {
    for aggression in [Some([0.0, 0.0, 0.0]), Some([f64::NAN, -2.0, f64::INFINITY]), None] {
        let mut w = mkt(5);
        set_states(&mut w, &[(0, AiState::Chase)]);
        let mut seq = Rng::new(w.rng.state());
        seq.next();
        apply_advice(&mut w, &[SquadAdvice { squad: 0, order: weights(&[(OrderId::Flank, 1.0)]), aggression }]);
        assert_eq!(w.rng.state(), seq.state());
        let o = w.enemies[0].order.as_ref().unwrap();
        assert_eq!((o.kind, o.aggression), (OrderId::Flank, 1));
    }
}

#[test]
#[ignore = "needs sim-core/levels"]
fn only_the_first_advice_counts_and_hold_clears() {
    let mut w = mkt(5);
    set_states(&mut w, &[(0, AiState::Attack), (1, AiState::Pain)]);
    let mut seq = Rng::new(w.rng.state());
    apply_advice(&mut w, &[only(0, OrderId::RaiseAlarm), only(0, OrderId::FallBack)]);
    seq.next();
    seq.next();
    assert_eq!(w.rng.state(), seq.state());
    assert_eq!(order_events(take_events(&mut w)), vec![SimEvent::OrderChosen { squad: 0, order: OrderId::RaiseAlarm }]);
    assert_eq!(w.enemies[0].order.as_ref().unwrap().kind, OrderId::RaiseAlarm);
    assert_eq!(w.enemies[1].order.as_ref().unwrap().kind, OrderId::RaiseAlarm);
    apply_advice(&mut w, &[only(0, OrderId::Hold)]);
    assert_eq!(order_events(take_events(&mut w)), vec![SimEvent::OrderChosen { squad: 0, order: OrderId::Hold }]);
    assert!(w.enemies[0].order.is_none());
    assert!(w.enemies[1].order.is_none());
}

#[test]
#[ignore = "needs sim-core/levels"]
fn a_dead_member_gets_no_order() {
    let mut w = mkt(5);
    assert_eq!(w.enemies[0].partner, Some(1));
    assert_eq!(squad_of(&w.enemies[1]), 0);
    assert_eq!(squad_of(&w.enemies[2]), 2);
    set_states(&mut w, &[(0, AiState::Dead), (1, AiState::Chase), (2, AiState::Stand)]);
    assert_eq!(squads(&w), vec![0]);
    apply_advice(&mut w, &[only(0, OrderId::Flank)]);
    assert!(w.enemies[0].order.is_none());
    assert_eq!(w.enemies[1].order.as_ref().unwrap().kind, OrderId::Flank);
    assert!(w.enemies[2].order.is_none());

    let mut v2 = mkt(5);
    set_states(&mut v2, &[(0, AiState::Alerted), (1, AiState::Patrol)]);
    apply_advice(&mut v2, &[only(0, OrderId::Push)]);
    assert_eq!(v2.enemies[0].order.as_ref().unwrap().kind, OrderId::Push);
    assert!(v2.enemies[1].order.is_none());
}

#[test]
#[ignore = "needs sim-core/levels"]
fn boss_and_boss_dogs_are_never_in_squads() {
    let mut w = create_world(Rc::new(parse_level(data::boss_arena_level()).unwrap()), 4, &default_loadout());
    w.player.pos = v(7.5, 4.5);
    for _ in 0..5 {
        step(&mut w, &Command::default());
        take_events(&mut w);
    }
    let boss = w.enemies.iter().position(|e| e.kind == ActorKind::Boss).unwrap();
    let dogs: Vec<usize> = w.enemies.iter().filter(|e| e.owner == Some(boss)).map(|e| e.id).collect();
    assert_ne!(w.enemies[boss].state, AiState::Stand);
    assert!(!dogs.is_empty());
    assert!(dogs.iter().all(|&d| w.enemies[d].state == AiState::Chase));
    assert!(squads(&w).is_empty());
    let before = hash_world(&w);
    let advice: Vec<SquadAdvice> = std::iter::once(boss)
        .chain(dogs)
        .map(|id| SquadAdvice { squad: id, order: [1.0; 6], aggression: Some([1.0, 1.0, 1.0]) })
        .collect();
    apply_advice(&mut w, &advice);
    assert_eq!(hash_world(&w), before);
    assert!(w.events.is_empty());
}
