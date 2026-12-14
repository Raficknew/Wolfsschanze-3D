//! The decision log of the dev overlay (port of `src/tactics/log.ts`).

use wolfs_sim::core::{Vec2, js_round};
use wolfs_sim::sim::{AiState, ORDER_IDS, OrderId, SimEvent, SquadAdvice};

use super::state::DecisionRequest;
use super::state_name;

/// What the plain FSM was doing for one living squad member at send time.
#[derive(Clone, Debug, PartialEq)]
pub struct VanillaMember {
    pub id: usize,
    pub state: AiState,
    /// The last node of its path, if it had one.
    pub goal: Option<Vec2>,
}

/// One decision as the tactics log shows it. `tick` is the world tick at which the advice was handed to the game;
/// `latency_ms` is wall time from send to answer; `chosen` comes from the matching `OrderChosen` event.
#[derive(Clone, Debug, PartialEq)]
pub struct DecisionLogEntry {
    pub tick: i64,
    pub squad: usize,
    pub latency_ms: f64,
    pub request: DecisionRequest,
    pub probs: SquadAdvice,
    pub chosen: Option<OrderId>,
    pub vanilla: Vec<VanillaMember>,
}

/// At most this many entries are kept and drawn.
pub const LOG_ENTRIES: usize = 6;
/// Each formatted line is at most this many characters.
pub const LOG_LINE_MAX: usize = 52;

const ORDER_LABELS: [&str; 6] = ["ho", "pu", "fl", "am", "fb", "ra"];

/// A probability as two digits of percent, 1 capped at 99; '--' when missing or not a finite number.
fn pct(p: f64) -> String {
    if !p.is_finite() {
        return "--".to_string();
    }
    format!("{:02}", js_round(p * 100.0).clamp(0.0, 99.0) as i64)
}

fn clip(s: String) -> String {
    let n = s.chars().count();
    if n <= LOG_LINE_MAX { s } else { format!("{}+", s.chars().take(LOG_LINE_MAX - 1).collect::<String>()) }
}

/// The entry as three ASCII lines of at most LOG_LINE_MAX characters: `t<tick> s<squad> <latency>ms > <chosen or ->`,
/// the order and aggression probabilities in percent, and what the plain FSM was doing.
pub fn format_log_lines(e: &DecisionLogEntry) -> [String; 3] {
    let chosen = e.chosen.map_or("-", super::order_name);
    let head = format!("t{} s{} {}ms > {}", e.tick, e.squad, crate::jsnum::js_num(js_round(e.latency_ms)), chosen);
    let orders: Vec<String> = ORDER_IDS.iter().enumerate().map(|(i, _)| format!("{}{}", ORDER_LABELS[i], pct(e.probs.order[i]))).collect();
    let ag: Vec<String> = match e.probs.aggression {
        Some(a) => a.iter().map(|v| pct(*v)).collect(),
        None => Vec::new(),
    };
    let probs = format!("{} ag{}", orders.join(" "), ag.join("/"));
    let members: Vec<String> = e
        .vanilla
        .iter()
        .map(|m| match m.goal {
            Some(g) => format!("{} {}>{},{}", m.id, state_name(m.state), g.x.floor() as i64, g.y.floor() as i64),
            None => format!("{} {}", m.id, state_name(m.state)),
        })
        .collect();
    let fsm = format!("fsm {}", if members.is_empty() { "-".to_string() } else { members.join("  ") });
    [clip(head), clip(probs), clip(fsm)]
}

/// The last LOG_ENTRIES decisions, for the dev overlay.
#[derive(Clone, Debug, Default)]
pub struct TacticsLog {
    entries: Vec<DecisionLogEntry>,
    recorded: u64,
}

impl TacticsLog {
    pub fn new() -> Self {
        Self::default()
    }

    /// Every decision recorded since this log was made (never reset, not capped).
    pub fn total(&self) -> u64 {
        self.recorded
    }

    /// Keeps a copy of `e`; the oldest entry goes once there are more than LOG_ENTRIES.
    pub fn record(&mut self, e: DecisionLogEntry) {
        self.recorded += 1;
        self.entries.push(e);
        if self.entries.len() > LOG_ENTRIES {
            self.entries.remove(0);
        }
    }

    /// Each `OrderChosen` fills `chosen` on the newest entry of its squad that has none yet.
    pub fn track(&mut self, events: &[SimEvent]) {
        for ev in events {
            let SimEvent::OrderChosen { squad, order } = ev else { continue };
            if let Some(e) = self.entries.iter_mut().rev().find(|e| e.squad == *squad && e.chosen.is_none()) {
                e.chosen = Some(*order);
            }
        }
    }

    /// The newest `n` entries, oldest first.
    pub fn recent(&self, n: usize) -> &[DecisionLogEntry] {
        &self.entries[self.entries.len().saturating_sub(n)..]
    }
}
