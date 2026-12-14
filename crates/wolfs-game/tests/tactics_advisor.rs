//! Port of tests/tactics/advisor.test.ts. The TypeScript client's promises and timers become a fake TacticsIo: the
//! test answers each started call through the advisor's on_* methods and moves the clock before `poll`.

mod common;

use std::cell::Cell;
use std::rc::Rc;

use serde_json::{Value, json};
use wolfs_game::tactics::advisor::*;
use wolfs_game::tactics::state::DecisionRequest;
use wolfs_game::tactics::{LoopbackPermission, TacticsStatus};
use wolfs_sim::sim::{AiState, World};

#[derive(Debug, Clone, PartialEq)]
enum Call {
    Permission(u64),
    Health(u64),
    AbortHealth(u64),
    Decide(u64),
    AbortDecide(u64),
}

#[derive(Default)]
struct FakeIo {
    clock: Rc<Cell<f64>>,
    calls: Vec<Call>,
    requests: Vec<(u64, DecisionRequest)>,
}

impl TacticsIo for FakeIo {
    fn now_ms(&self) -> f64 {
        self.clock.get()
    }
    fn query_permission(&mut self, probe: u64) {
        self.calls.push(Call::Permission(probe));
    }
    fn start_health(&mut self, probe: u64) {
        self.calls.push(Call::Health(probe));
    }
    fn abort_health(&mut self, probe: u64) {
        self.calls.push(Call::AbortHealth(probe));
    }
    fn start_decide(&mut self, flight: u64, request: &DecisionRequest) {
        self.calls.push(Call::Decide(flight));
        self.requests.push((flight, request.clone()));
    }
    fn abort_decide(&mut self, flight: u64) {
        self.calls.push(Call::AbortDecide(flight));
    }
}

type Advisor = TacticsAdvisor<FakeIo>;

fn advisor() -> (Advisor, Rc<Cell<f64>>) {
    let io = FakeIo::default();
    let clock = io.clock.clone();
    (TacticsAdvisor::new(io), clock)
}

fn last_probe(a: &Advisor, f: fn(&Call) -> Option<u64>) -> Option<u64> {
    a.io.calls.iter().rev().find_map(f)
}

fn permission_probe(a: &Advisor) -> u64 {
    last_probe(a, |c| if let Call::Permission(p) = c { Some(*p) } else { None }).expect("a permission query")
}

fn health_probe(a: &Advisor) -> Option<u64> {
    last_probe(a, |c| if let Call::Health(p) = c { Some(*p) } else { None })
}

fn health_calls(a: &Advisor) -> usize {
    a.io.calls.iter().filter(|c| matches!(c, Call::Health(_))).count()
}

fn aborted_health(a: &Advisor, probe: u64) -> bool {
    a.io.calls.contains(&Call::AbortHealth(probe))
}

fn aborted_decide(a: &Advisor, flight: u64) -> bool {
    a.io.calls.contains(&Call::AbortDecide(flight))
}

/// Answers the pending permission query and then the health check, as the TypeScript fake client does by default.
fn connect(a: &mut Advisor, perm: LoopbackPermission, ok: bool) {
    let p = permission_probe(a);
    a.on_permission(p, perm);
    if let Some(h) = health_probe(a) {
        a.on_health(h, ok);
    }
}

fn answer(hold: f64) -> Value {
    json!({ "answers": { "order": { "probabilities": { "hold": hold, "push": 1.0 - hold } },
                         "aggression": { "probabilities": { "0": 0.2, "1": 0.5, "2": 0.3 } } } })
}

#[test]
fn off_sends_nothing_and_checking_sends_nothing() {
    let (mut a, _) = advisor();
    let mut w = common::world();
    a.start_level(1);
    for t in (0..1000).step_by(60) {
        w.tick = t;
        a.tick(&w);
    }
    assert_eq!(a.status, TacticsStatus::Off);
    assert!(a.io.calls.is_empty());
    assert!(a.take(&w).is_empty());

    let (mut b, _) = advisor();
    b.enable(true);
    assert_eq!(b.status, TacticsStatus::Checking);
    let p = permission_probe(&b);
    b.on_permission(p, LoopbackPermission::Unknown);
    assert_eq!(b.status, TacticsStatus::Checking);
    b.tick(&w);
    assert!(!b.io.calls.iter().any(|c| matches!(c, Call::Decide(_))));
    let h = health_probe(&b).unwrap();
    b.enable(false);
    b.on_health(h, true);
    assert_eq!(b.status, TacticsStatus::Off);
}

#[test]
fn a_denied_permission_stops_before_the_health_check_an_unknown_one_does_not() {
    let (mut a, _) = advisor();
    a.enable(true);
    connect(&mut a, LoopbackPermission::Denied, true);
    assert_eq!(a.status, TacticsStatus::Denied);
    assert_eq!(health_calls(&a), 0);

    let (mut b, _) = advisor();
    b.enable(true);
    connect(&mut b, LoopbackPermission::Unknown, true);
    assert_eq!(b.status, TacticsStatus::Connected);

    let (mut c, _) = advisor();
    c.enable(true);
    connect(&mut c, LoopbackPermission::Unknown, false);
    assert_eq!(c.status, TacticsStatus::NoServer);
}

#[test]
fn a_hung_health_probe_gives_no_server_after_3_s_when_permission_is_granted() {
    let (mut a, clock) = advisor();
    a.enable(true);
    let p = permission_probe(&a);
    a.on_permission(p, LoopbackPermission::Granted);
    assert_eq!(health_calls(&a), 1);
    assert_eq!(HEALTH_TIMEOUT_MS, 3000.0);
    clock.set(2999.0);
    a.poll();
    assert_eq!(a.status, TacticsStatus::Checking);
    clock.set(3000.0);
    a.poll();
    assert_eq!(a.status, TacticsStatus::NoServer);
    let h = health_probe(&a).unwrap();
    assert!(aborted_health(&a, h));
    a.on_health(h, true); // a late answer of the timed-out probe writes nothing
    assert_eq!(a.status, TacticsStatus::NoServer);
    a.start_level(2); // the next level probes again
    let p2 = permission_probe(&a);
    assert_ne!(p2, p);
    a.on_permission(p2, LoopbackPermission::Granted);
    assert_eq!(health_calls(&a), 2);
    assert_eq!(a.status, TacticsStatus::Checking);
}

#[test]
fn the_probe_waits_30_s_while_the_permission_may_still_be_prompted() {
    for perm in [LoopbackPermission::Prompt, LoopbackPermission::Unknown] {
        let (mut a, clock) = advisor();
        a.enable(true);
        let p = permission_probe(&a);
        a.on_permission(p, perm);
        assert_eq!(HEALTH_PROMPT_TIMEOUT_MS, 30000.0);
        clock.set(29999.0);
        a.poll();
        assert_eq!(a.status, TacticsStatus::Checking);
        let h = health_probe(&a).unwrap();
        assert!(!aborted_health(&a, h));
        clock.set(30000.0);
        a.poll();
        assert_eq!(a.status, TacticsStatus::NoServer);
        assert!(aborted_health(&a, h));
    }
}

#[test]
fn enable_false_aborts_a_pending_health_probe() {
    let (mut a, _) = advisor();
    a.enable(true);
    let p = permission_probe(&a);
    a.on_permission(p, LoopbackPermission::Unknown);
    let h0 = health_probe(&a).unwrap();
    a.enable(false);
    assert!(aborted_health(&a, h0));
    assert_eq!(a.status, TacticsStatus::Off);
    a.on_health(h0, true);
    assert_eq!(a.status, TacticsStatus::Off);

    // enable(true) again also aborts the probe it replaces.
    a.enable(true);
    let p1 = permission_probe(&a);
    a.on_permission(p1, LoopbackPermission::Unknown);
    let h1 = health_probe(&a).unwrap();
    a.enable(true);
    assert!(aborted_health(&a, h1));
    let p2 = permission_probe(&a);
    a.on_permission(p2, LoopbackPermission::Unknown);
    let h2 = health_probe(&a).unwrap();
    a.on_health(h1, true); // the replaced probe writes nothing
    assert_eq!(a.status, TacticsStatus::Checking);
    a.on_health(h2, true);
    assert_eq!(a.status, TacticsStatus::Connected);
}

// ---- Scheduling: needs squads, can_see and flood from the sim ------------------------------------------------------

/// TEST_LEVEL with its three lone guards (ids 0, 1, 2) in chase: squads 0, 1 and 2.
fn chase_world() -> World {
    let level = std::rc::Rc::new(wolfs_sim::level::parse_level(wolfs_sim::level::data::test_level()).unwrap());
    let mut w = wolfs_sim::sim::create_world(level, 1, &wolfs_sim::sim::default_loadout());
    for e in &mut w.enemies {
        e.state = AiState::Chase;
    }
    w
}

fn connected() -> (Advisor, Rc<Cell<f64>>) {
    let (mut a, clock) = advisor();
    a.enable(true);
    connect(&mut a, LoopbackPermission::Unknown, true);
    a.start_level(1);
    assert_eq!(a.status, TacticsStatus::Connected);
    (a, clock)
}

fn decides(a: &Advisor) -> Vec<u64> {
    a.io.calls.iter().filter_map(|c| if let Call::Decide(f) = c { Some(*f) } else { None }).collect()
}

/// The squad a request asks for: the lone guard on the member's tile.
fn squad_asked(w: &World, a: &Advisor, flight: u64) -> usize {
    let req = &a.io.requests.iter().find(|(f, _)| *f == flight).unwrap().1;
    let [x, y] = req.state.members[0].tile;
    w.enemies.iter().find(|e| (e.pos.x - x).abs() <= 0.05 && (e.pos.y - y).abs() <= 0.05).unwrap().id
}

/// Ticks at the current world tick until no squad asks any more, answering each request.
fn ask_all(a: &mut Advisor, w: &World) {
    loop {
        let n = decides(a).len();
        a.tick(w);
        let d = decides(a);
        if d.len() == n {
            return;
        }
        a.on_decide(d[n], DecideOutcome::Answer(Some(answer(1.0))));
    }
}

#[test]
#[ignore = "needs sim"]
fn one_request_in_flight_across_all_squads() {
    let (mut a, _) = connected();
    let mut w = chase_world();
    a.tick(&w);
    assert_eq!(decides(&a).len(), 1);
    assert_eq!(squad_asked(&w, &a, decides(&a)[0]), 0);
    w.tick = 200;
    a.tick(&w);
    assert_eq!(decides(&a).len(), 1);
    a.on_decide(decides(&a)[0], DecideOutcome::Answer(Some(answer(1.0))));
    w.tick = 201;
    a.tick(&w);
    assert_eq!(decides(&a).len(), 2);
    assert_eq!(squad_asked(&w, &a, decides(&a)[1]), 1);
    assert_eq!(a.take(&w).iter().map(|s| s.squad).collect::<Vec<_>>(), [0]);
}

#[test]
#[ignore = "needs sim"]
fn picks_never_asked_squads_first_then_the_oldest() {
    let (mut a, _) = connected();
    let mut w = chase_world();
    let ask = |a: &mut Advisor, w: &mut World, tick: i64| -> Option<usize> {
        w.tick = tick;
        let n = decides(a).len();
        a.tick(w);
        let d = decides(a);
        if d.len() == n {
            return None;
        }
        a.on_decide(d[n], DecideOutcome::Answer(Some(answer(1.0))));
        Some(squad_asked(w, a, d[n]))
    };
    w.enemies[2].state = AiState::Stand;
    assert_eq!(ask(&mut a, &mut w, 0), Some(0));
    assert_eq!(ask(&mut a, &mut w, 0), Some(1));
    assert_eq!(ask(&mut a, &mut w, 0), None);
    assert_eq!(ask(&mut a, &mut w, 119), None);
    assert_eq!(ask(&mut a, &mut w, 120), Some(0));
    w.enemies[2].state = AiState::Chase;
    assert_eq!(ask(&mut a, &mut w, 200), Some(2));
    assert_eq!(ask(&mut a, &mut w, 210), Some(1));
    assert_eq!(ask(&mut a, &mut w, 340), Some(0));
    assert_eq!(ask(&mut a, &mut w, 340), Some(2));
    assert_eq!(ask(&mut a, &mut w, 340), Some(1));
    assert_eq!(ask(&mut a, &mut w, 340), None);
}

#[test]
#[ignore = "needs sim"]
fn timeouts_and_http_errors_free_the_slot() {
    let (mut a, clock) = connected();
    let w = chase_world();
    a.tick(&w);
    clock.set(REQUEST_TIMEOUT_MS);
    a.poll();
    let first = decides(&a)[0];
    assert!(aborted_decide(&a, first));
    a.tick(&w);
    assert_eq!(decides(&a).len(), 2);
    assert_eq!(squad_asked(&w, &a, decides(&a)[1]), 1);
    a.on_decide(first, DecideOutcome::Aborted);
    a.on_decide(decides(&a)[1], DecideOutcome::HttpError(503));
    assert_eq!(a.status, TacticsStatus::Connected);
    a.tick(&w);
    assert_eq!(squad_asked(&w, &a, decides(&a)[2]), 2);
}

#[test]
#[ignore = "needs sim"]
fn period_and_answer_age() {
    let (mut a, _) = connected();
    let mut w = chase_world();
    ask_all(&mut a, &w);
    assert_eq!(decides(&a).len(), 3);
    w.tick = 119;
    a.tick(&w);
    assert_eq!(decides(&a).len(), 3);
    w.tick = 120;
    ask_all(&mut a, &w);
    assert_eq!(decides(&a).len(), 6);

    let (mut a, _) = connected();
    let mut w = chase_world();
    ask_all(&mut a, &w);
    w.tick = 240;
    assert_eq!(a.take(&w).iter().map(|s| s.squad).collect::<Vec<_>>(), [0, 1, 2]);
    assert!(a.take(&w).is_empty());
    let (mut a, _) = connected();
    w.tick = 0;
    ask_all(&mut a, &w);
    w.tick = 241;
    assert!(a.take(&w).is_empty());
    w.tick = 240;
    assert!(a.take(&w).is_empty());
}

#[test]
#[ignore = "needs sim"]
fn a_network_error_stops_requests_until_the_next_level() {
    let (mut a, _) = connected();
    let mut w = chase_world();
    a.tick(&w);
    a.on_decide(decides(&a)[0], DecideOutcome::Network);
    assert_eq!(a.status, TacticsStatus::NoServer);
    for t in (120..1200).step_by(120) {
        w.tick = t;
        a.tick(&w);
    }
    assert_eq!(decides(&a).len(), 1);
    assert_eq!(health_calls(&a), 1);
    a.start_level(2);
    connect(&mut a, LoopbackPermission::Unknown, true);
    assert_eq!(health_calls(&a), 2);
    assert_eq!(a.status, TacticsStatus::Connected);
    w.tick = 0;
    a.tick(&w);
    assert_eq!(decides(&a).len(), 2);
    a.start_level(3);
    assert_eq!(health_calls(&a), 2);
}

#[test]
#[ignore = "needs sim"]
fn answers_from_a_previous_epoch_or_after_switching_off_are_dropped() {
    let (mut a, _) = connected();
    let w = chase_world();
    a.tick(&w);
    a.on_decide(decides(&a)[0], DecideOutcome::Answer(Some(answer(1.0))));
    a.tick(&w);
    a.start_level(2);
    let second = decides(&a)[1];
    assert!(aborted_decide(&a, second));
    a.on_decide(second, DecideOutcome::Answer(Some(answer(1.0))));
    assert!(a.take(&w).is_empty());
    assert!(a.drain_log().is_empty());
    a.tick(&w);
    assert_eq!(squad_asked(&w, &a, decides(&a)[2]), 0);
    a.start_level(3);
    a.on_decide(decides(&a)[2], DecideOutcome::Network);
    assert_eq!(a.status, TacticsStatus::Connected);

    let (mut a, _) = connected();
    a.tick(&w);
    a.on_decide(decides(&a)[0], DecideOutcome::Answer(Some(answer(1.0))));
    a.tick(&w);
    a.enable(false);
    assert_eq!(a.status, TacticsStatus::Off);
    a.on_decide(decides(&a)[1], DecideOutcome::Answer(Some(answer(1.0))));
    assert!(a.take(&w).is_empty());
}

#[test]
#[ignore = "needs sim"]
fn http_errors_and_bad_answers_are_dropped_and_logged_answers_carry_the_send_time_intent() {
    let (mut a, clock) = connected();
    let mut w = chase_world();
    clock.set(1000.0);
    w.enemies[1].path = vec![wolfs_sim::core::Vec2::new(3.5, 3.5), wolfs_sim::core::Vec2::new(4.5, 3.5)];
    w.tick = 10;
    a.tick(&w);
    a.on_decide(decides(&a)[0], DecideOutcome::HttpError(500));
    a.tick(&w);
    w.enemies[1].state = AiState::Search;
    w.enemies[1].path.clear();
    clock.set(1042.0);
    a.on_decide(decides(&a)[1], DecideOutcome::Answer(Some(json!({ "nonsense": true }))));
    a.tick(&w);
    a.on_decide(decides(&a)[2], DecideOutcome::Answer(Some(answer(0.6))));
    assert!(a.drain_log().is_empty());
    w.tick = 20;
    assert_eq!(a.take(&w).iter().map(|s| s.squad).collect::<Vec<_>>(), [2]);
    let log = a.drain_log();
    assert_eq!(log.len(), 1);
    assert_eq!((log[0].tick, log[0].squad, log[0].latency_ms), (20, 2, 0.0));
    assert_eq!(log[0].probs.order[0], 0.6);
}
