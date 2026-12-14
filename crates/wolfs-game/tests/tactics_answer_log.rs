//! Ports of tests/tactics/answer.test.ts, log.test.ts and logTotal.test.ts (the parts that need no running sim).

use serde_json::{Value, json};
use wolfs_game::tactics::answer::parse_answer;
use wolfs_game::tactics::log::*;
use wolfs_game::tactics::state::{DecisionRequest, SquadState};
use wolfs_sim::core::Vec2;
use wolfs_sim::sim::{AiState, KeyKind, OrderId, SimEvent, SquadAdvice};

fn server_answer() -> Value {
    json!({
        "answers": {
            "order": {
                "type": "choice",
                "choice": "flank",
                "probabilities": { "hold": 0.05, "push": 0.2, "flank": 0.5, "ambush": 0.1, "fallBack": 0.1, "raiseAlarm": 0.05 },
                "confidence": 0.5
            },
            "aggression": {
                "type": "score",
                "score": 1,
                "legend": { "0": "cautious", "1": "normal", "2": "reckless" },
                "probabilities": { "0": 0.2, "1": 0.5, "2": 0.3 },
                "confidence": 0.5
            }
        },
        "usage": { "prompt_tokens": 480, "completion_tokens": 33 },
        "qev": { "order": 0.9, "aggression": 0.8 }
    })
}

fn with_order(p: Value) -> Value {
    let mut a = server_answer();
    a["answers"]["order"]["probabilities"] = p;
    a
}

fn with_aggression(p: Value) -> Value {
    let mut a = server_answer();
    a["answers"]["aggression"]["probabilities"] = p;
    a
}

/// The order weights as (index, value) for the ones present (NaN marks a missing one).
fn present(a: &SquadAdvice) -> Vec<(usize, f64)> {
    a.order.iter().enumerate().filter(|(_, v)| !v.is_nan()).map(|(i, v)| (i, *v)).collect()
}

#[test]
fn parse_answer_accepts_the_server_shape() {
    let a = parse_answer(&server_answer(), 3).unwrap();
    assert_eq!(a.squad, 3);
    assert_eq!(a.order, [0.05, 0.2, 0.5, 0.1, 0.1, 0.05]);
    assert_eq!(a.aggression, Some([0.2, 0.5, 0.3]));
    let wire: Value = serde_json::from_str(&server_answer().to_string()).unwrap();
    assert_eq!(parse_answer(&wire, 0).unwrap().aggression, Some([0.2, 0.5, 0.3]));
}

#[test]
fn parse_answer_keeps_a_partial_order_and_drops_unknown_keys() {
    assert_eq!(present(&parse_answer(&with_order(json!({ "push": 0.25, "ambush": 0.25 })), 1).unwrap()), [(1, 0.25), (3, 0.25)]);
    assert_eq!(present(&parse_answer(&with_order(json!({ "hold": 0, "push": 1 })), 1).unwrap()), [(0, 0.0), (1, 1.0)]);
    assert_eq!(present(&parse_answer(&with_order(json!({ "push": 0.6, "charge": 0.3, "hold": 0.1 })), 2).unwrap()), [(0, 0.1), (1, 0.6)]);
}

#[test]
fn parse_answer_rejects_bad_answers() {
    let mut bad = vec![
        Value::Null,
        json!(0),
        json!("ok"),
        json!("<!DOCTYPE html><html><body>502 Bad Gateway</body></html>"),
        json!([]),
        json!({}),
        json!({ "answers": null }),
        json!({ "answers": {} }),
        json!({ "answers": { "order": server_answer()["answers"] } }),
        with_order(json!({ "hold": f64::INFINITY })),
        with_order(json!({ "hold": -0.1, "push": 0.5 })),
        with_order(json!({ "hold": "0.5" })),
        with_order(json!({ "hold": null })),
        with_order(json!({})),
        with_order(json!({ "charge": 0.7, "retreat": 0.3 })),
        with_aggression(json!({ "0": 0.5, "1": 0.5 })),
        with_aggression(json!({})),
        with_order(json!({ "hold": 1.2 })),
        with_aggression(json!({ "0": 0.1, "1": 1.5, "2": 0.1 })),
    ];
    for q in ["order", "aggression"] {
        let mut a = server_answer();
        a["answers"].as_object_mut().unwrap().remove(q);
        bad.push(a);
        let mut b = server_answer();
        b["answers"][q].as_object_mut().unwrap().remove("probabilities");
        bad.push(b);
        let mut c = server_answer();
        c["answers"][q]["probabilities"] = json!([0.2, 0.5, 0.3]);
        bad.push(c);
    }
    for j in &bad {
        assert_eq!(parse_answer(j, 0), None, "{j}");
    }
    // NaN cannot be written in JSON; on the wire a non-number is rejected the same way.
    assert_eq!(parse_answer(&with_order(json!({ "hold": "NaN", "push": 0.5 })), 0), None);
}

fn request() -> DecisionRequest {
    DecisionRequest {
        state: SquadState {
            situation: "No member alive.".into(),
            members: Vec::new(),
            player_seen_at: None,
            heard_shots_last_3s: 0,
            alarm_on: false,
            alarm_switch_steps: None,
            doors_within_8: 0,
            partner_alive: None,
        },
    }
}

fn entry() -> DecisionLogEntry {
    DecisionLogEntry {
        tick: 1234,
        squad: 3,
        latency_ms: 140.4,
        request: request(),
        probs: SquadAdvice { squad: 3, order: [0.42, 0.1, 0.2, 0.08, 0.1, 0.1], aggression: Some([0.2, 0.5, 0.3]) },
        chosen: None,
        vanilla: vec![
            VanillaMember { id: 3, state: AiState::Chase, goal: Some(Vec2::new(12.5, 7.5)) },
            VanillaMember { id: 4, state: AiState::Search, goal: None },
        ],
    }
}

fn within_limits(lines: &[String]) {
    for l in lines {
        assert!(l.chars().count() <= 52, "{l}");
        assert!(l.bytes().all(|b| (0x20..=0x7e).contains(&b)), "{l}");
    }
}

#[test]
fn format_log_lines_shows_probabilities_choice_and_vanilla_states() {
    let lines = format_log_lines(&DecisionLogEntry { chosen: Some(OrderId::Flank), ..entry() });
    assert_eq!(lines, ["t1234 s3 140ms > flank", "ho42 pu10 fl20 am08 fb10 ra10 ag20/50/30", "fsm 3 chase>12,7  4 search"]);
    within_limits(&lines);
    let mut order = [f64::NAN; 6];
    order[1] = 1.0;
    let lines = format_log_lines(&DecisionLogEntry {
        probs: SquadAdvice { squad: 3, order, aggression: Some([0.0, 1.0, 0.0]) },
        vanilla: Vec::new(),
        ..entry()
    });
    assert_eq!(lines, ["t1234 s3 140ms > -", "ho-- pu99 fl-- am-- fb-- ra-- ag00/99/00", "fsm -"]);
    let wide = DecisionLogEntry {
        tick: 9_999_999,
        squad: 99,
        latency_ms: 99_999.0,
        chosen: Some(OrderId::RaiseAlarm),
        vanilla: (99..102).map(|id| VanillaMember { id, state: AiState::RunToAlarm, goal: Some(Vec2::new(63.5, 63.5)) }).collect(),
        ..entry()
    };
    within_limits(&format_log_lines(&wide));
}

#[test]
fn tactics_log_keeps_the_newest_six_and_fills_chosen() {
    let mut log = TacticsLog::new();
    for t in 0..8 {
        log.record(DecisionLogEntry { tick: t, ..entry() });
    }
    assert_eq!(log.recent(LOG_ENTRIES).iter().map(|e| e.tick).collect::<Vec<_>>(), [2, 3, 4, 5, 6, 7]);
    assert_eq!(log.recent(3).iter().map(|e| e.tick).collect::<Vec<_>>(), [5, 6, 7]);
    assert_eq!(log.recent(0).len(), 0);
    assert_eq!(log.total(), 8);

    let mut log = TacticsLog::new();
    log.record(DecisionLogEntry { tick: 10, squad: 1, ..entry() });
    log.record(DecisionLogEntry { tick: 11, squad: 2, ..entry() });
    log.record(DecisionLogEntry { tick: 12, squad: 1, ..entry() });
    log.track(&[
        SimEvent::Alarm,
        SimEvent::Locked { key: KeyKind::Brass },
        SimEvent::OrderChosen { squad: 7, order: OrderId::Push },
        SimEvent::OrderChosen { squad: 1, order: OrderId::Flank },
    ]);
    let got: Vec<(i64, Option<OrderId>)> = log.recent(LOG_ENTRIES).iter().map(|e| (e.tick, e.chosen)).collect();
    assert_eq!(got, [(10, None), (11, None), (12, Some(OrderId::Flank))]);
}
