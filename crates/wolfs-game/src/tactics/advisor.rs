//! Decides when squads ask the decision server and hands ready advice to the game (port of
//! `src/tactics/advisor.ts`).
//!
//! The TypeScript advisor awaits promises and sets timers. Here the same logic is a state machine: the advisor asks a
//! [`TacticsIo`] to start a permission query, a health check or a decision request (each tagged with an id), and the
//! platform reports the outcomes back through `on_permission`, `on_health` and `on_decide`. Timeouts run in `poll`,
//! which the game calls every frame. An outcome for an id that is no longer current is ignored, exactly where the
//! TypeScript continuations bail out on a stale flight or probe.

use std::collections::BTreeMap;

use serde_json::Value;
use wolfs_sim::sim::ai::tactics::{squad_of, squads};
use wolfs_sim::sim::{AiState, SquadAdvice, World};

use super::answer::parse_answer;
use super::log::{DecisionLogEntry, VanillaMember};
use super::state::{DecisionRequest, build_request, in_squads};
use super::{LoopbackPermission, TacticsStatus};
use crate::tactics_host::AdvisorPort;

/// A squad asks again at the earliest this many sim ticks after its previous request (2 s).
pub const REQUEST_PERIOD_TICKS: i64 = 120;
/// An answer to a request sent more than this many sim ticks before `take` is dropped (4 s).
pub const ANSWER_MAX_AGE_TICKS: i64 = 240;
/// A request not answered within this much wall time is aborted.
pub const REQUEST_TIMEOUT_MS: f64 = 3000.0;
/// A health check not answered within this much wall time gives NoServer, when the loopback permission is granted.
pub const HEALTH_TIMEOUT_MS: f64 = 3000.0;
/// The same while the permission is 'prompt' or unknown.
pub const HEALTH_PROMPT_TIMEOUT_MS: f64 = 30000.0;

/// How a decision request ended.
#[derive(Clone, Debug, PartialEq)]
pub enum DecideOutcome {
    /// The server answered with an ok status; its body as JSON, or None for a body that is not JSON.
    Answer(Option<Value>),
    /// The server answered with a non-ok HTTP status: not a network failure.
    HttpError(u16),
    /// The request was aborted (by the advisor or the platform).
    Aborted,
    /// A network failure: the server is gone.
    Network,
}

/// The platform side: network calls and the wall clock. Every start is answered once, later, through the advisor's
/// `on_*` methods with the same id; an abort means the answer may be dropped (the advisor ignores it anyway).
pub trait TacticsIo {
    /// Wall time in milliseconds (`performance.now()`); latency and timeouts are the only things measured with it.
    fn now_ms(&self) -> f64;
    /// Starts a loopback-permission query; answer with `on_permission(probe, ..)` (Unknown if it cannot tell).
    fn query_permission(&mut self, probe: u64);
    /// Starts `GET /health`; answer with `on_health(probe, ok)`.
    fn start_health(&mut self, probe: u64);
    fn abort_health(&mut self, probe: u64);
    /// Starts `POST /v1/systemone` with `request.to_json()`; answer with `on_decide(flight, ..)`.
    fn start_decide(&mut self, flight: u64, request: &DecisionRequest);
    fn abort_decide(&mut self, flight: u64);
}

#[derive(Clone, Debug)]
struct Flight {
    id: u64,
    squad: usize,
    epoch: u32,
    sent_tick: i64,
    sent_at: f64,
    request: DecisionRequest,
    vanilla: Vec<VanillaMember>,
    deadline: f64,
}

#[derive(Clone, Copy, Debug)]
struct HealthProbe {
    probe: u64,
    deadline: f64,
}

#[derive(Clone, Debug)]
struct Ready {
    advice: SquadAdvice,
    flight: Flight,
    latency_ms: f64,
}

/// What the plain FSM is doing for each living member of `squad`, in id order.
fn vanilla_of(world: &World, squad: usize) -> Vec<VanillaMember> {
    let mut v: Vec<VanillaMember> = world
        .enemies
        .iter()
        .filter(|e| in_squads(e) && e.state != AiState::Dead && squad_of(e) == squad)
        .map(|e| VanillaMember { id: e.id, state: e.state, goal: e.path.last().copied() })
        .collect();
    v.sort_by_key(|m| m.id);
    v
}

/// At most one request in flight across all squads. Scheduling is in sim ticks, so a paused game never stacks
/// requests.
#[derive(Debug)]
pub struct TacticsAdvisor<I: TacticsIo> {
    pub io: I,
    pub status: TacticsStatus,
    enabled: bool,
    epoch: u32,
    /// Bumped by every probe start and by enable(false); a probe result for an older value is ignored.
    probe: u64,
    /// The permission query of the current probe is still out.
    awaiting_permission: bool,
    health_probe: Option<HealthProbe>,
    flight: Option<Flight>,
    next_flight: u64,
    /// Sim tick of each squad's latest request in this epoch.
    last_sent: BTreeMap<usize, i64>,
    ready: BTreeMap<usize, Ready>,
    /// Decisions handed to the game, for the tactics log; drained with `drain_log`.
    log: Vec<DecisionLogEntry>,
}

impl<I: TacticsIo> TacticsAdvisor<I> {
    pub fn new(io: I) -> Self {
        Self {
            io,
            status: TacticsStatus::Off,
            enabled: false,
            epoch: 0,
            probe: 0,
            awaiting_permission: false,
            health_probe: None,
            flight: None,
            next_flight: 0,
            last_sent: BTreeMap::new(),
            ready: BTreeMap::new(),
            log: Vec::new(),
        }
    }

    /// On: drop everything, then one permission check and one health check. Off: abort and drop everything.
    pub fn enable(&mut self, on: bool) {
        self.reset();
        self.stop_probe();
        self.enabled = on;
        self.probe += 1;
        if on {
            self.check();
        } else {
            self.awaiting_permission = false;
            self.status = TacticsStatus::Off;
        }
    }

    /// A new level (or restart): drops requests, answers and periods of the previous epoch; re-probes after a failure.
    pub fn start_level(&mut self, epoch: u32) {
        self.epoch = epoch;
        self.reset();
        if self.enabled && self.status == TacticsStatus::NoServer {
            self.stop_probe();
            self.probe += 1;
            self.check();
        }
    }

    /// After a sim step, while no request is in flight: asks for one squad in a fight whose period has passed. A squad
    /// not asked in this epoch goes first (lowest id), otherwise the one asked longest ago (ties to the lower id).
    pub fn tick(&mut self, world: &World) {
        if !self.enabled || self.status != TacticsStatus::Connected || self.flight.is_some() {
            return;
        }
        let last = |s: usize| self.last_sent.get(&s).map_or(f64::NEG_INFINITY, |t| *t as f64);
        let mut due: Vec<usize> =
            squads(world).into_iter().filter(|s| world.tick as f64 - last(*s) >= REQUEST_PERIOD_TICKS as f64).collect();
        due.sort_by(|a, b| last(*a).total_cmp(&last(*b)).then(a.cmp(b)));
        for squad in due {
            let request = build_request(world, squad);
            if request.state.members.is_empty() {
                continue;
            }
            self.send(world, squad, request);
            return;
        }
    }

    /// Ready advice not older than ANSWER_MAX_AGE_TICKS, one per squad, ascending squad id; stale ones are dropped.
    pub fn take(&mut self, world: &World) -> Vec<SquadAdvice> {
        let mut out = Vec::new();
        for (squad, r) in std::mem::take(&mut self.ready) {
            if world.tick - r.flight.sent_tick > ANSWER_MAX_AGE_TICKS {
                continue;
            }
            self.log.push(DecisionLogEntry {
                tick: world.tick,
                squad,
                latency_ms: r.latency_ms,
                request: r.flight.request,
                probs: r.advice.clone(),
                chosen: None,
                vanilla: r.flight.vanilla,
            });
            out.push(r.advice);
        }
        out
    }

    /// The decisions handed out by `take` since the last call, oldest first.
    pub fn drain_log(&mut self) -> Vec<DecisionLogEntry> {
        std::mem::take(&mut self.log)
    }

    /// Runs the timeouts; call every frame.
    pub fn poll(&mut self) {
        let now = self.io.now_ms();
        if let Some(f) = &self.flight
            && now >= f.deadline
        {
            // Timeout: free the slot first, so the abort's outcome finds a stale flight and writes nothing.
            self.drop_flight();
        }
        if let Some(h) = self.health_probe
            && now >= h.deadline
        {
            self.health_probe = None;
            self.io.abort_health(h.probe);
            if h.probe == self.probe {
                self.status = TacticsStatus::NoServer;
            }
        }
    }

    fn send(&mut self, world: &World, squad: usize, request: DecisionRequest) {
        self.next_flight += 1;
        let now = self.io.now_ms();
        let flight = Flight {
            id: self.next_flight,
            squad,
            epoch: self.epoch,
            sent_tick: world.tick,
            sent_at: now,
            request,
            vanilla: vanilla_of(world, squad),
            deadline: now + REQUEST_TIMEOUT_MS,
        };
        self.last_sent.insert(squad, world.tick);
        self.io.start_decide(flight.id, &flight.request);
        self.flight = Some(flight);
    }

    /// The flight `id` if it is still the one in flight; settles it (slot freed).
    fn claim(&mut self, id: u64) -> Option<Flight> {
        if !self.enabled {
            return None;
        }
        match &self.flight {
            Some(f) if f.id == id && f.epoch == self.epoch => self.flight.take(),
            _ => None,
        }
    }

    /// The outcome of decision request `flight`.
    pub fn on_decide(&mut self, flight: u64, outcome: DecideOutcome) {
        let Some(f) = self.claim(flight) else { return };
        match outcome {
            DecideOutcome::Answer(json) => {
                let Some(advice) = json.as_ref().and_then(|j| parse_answer(j, f.squad)) else { return };
                let latency_ms = self.io.now_ms() - f.sent_at;
                self.ready.insert(f.squad, Ready { advice, flight: f, latency_ms });
            }
            DecideOutcome::HttpError(_) | DecideOutcome::Aborted => {}
            // The server is gone: stop asking until the next level or enable(true).
            DecideOutcome::Network => self.status = TacticsStatus::NoServer,
        }
    }

    /// Frees the slot and aborts the flight's request.
    fn drop_flight(&mut self) {
        if let Some(f) = self.flight.take() {
            self.io.abort_decide(f.id);
        }
    }

    fn reset(&mut self) {
        self.drop_flight();
        self.ready.clear();
        self.last_sent.clear();
    }

    /// Aborts the health check in flight.
    fn stop_probe(&mut self) {
        if let Some(h) = self.health_probe.take() {
            self.io.abort_health(h.probe);
        }
    }

    fn check(&mut self) {
        self.status = TacticsStatus::Checking;
        self.awaiting_permission = true;
        self.io.query_permission(self.probe);
    }

    /// The loopback permission for probe `probe`.
    pub fn on_permission(&mut self, probe: u64, perm: LoopbackPermission) {
        if probe != self.probe || !self.awaiting_permission {
            return;
        }
        self.awaiting_permission = false;
        if perm == LoopbackPermission::Denied {
            self.status = TacticsStatus::Denied;
            return;
        }
        let timeout = if perm == LoopbackPermission::Granted { HEALTH_TIMEOUT_MS } else { HEALTH_PROMPT_TIMEOUT_MS };
        self.health_probe = Some(HealthProbe { probe, deadline: self.io.now_ms() + timeout });
        self.io.start_health(probe);
    }

    /// The health check of probe `probe`: true when the server answered `{ ok: true }`.
    pub fn on_health(&mut self, probe: u64, ok: bool) {
        // Only the probe still in flight counts: a stopped or timed-out one was aborted.
        match self.health_probe {
            Some(h) if h.probe == probe => self.health_probe = None,
            _ => return,
        }
        if probe != self.probe {
            return;
        }
        self.status = if ok { TacticsStatus::Connected } else { TacticsStatus::NoServer };
    }
}

impl<I: TacticsIo> AdvisorPort for TacticsAdvisor<I> {
    fn status(&self) -> TacticsStatus {
        self.status
    }

    fn enable(&mut self, on: bool) {
        TacticsAdvisor::enable(self, on);
    }

    fn start_level(&mut self, epoch: u32) {
        TacticsAdvisor::start_level(self, epoch);
    }

    fn tick(&mut self, world: &World) {
        TacticsAdvisor::tick(self, world);
    }

    fn take(&mut self, world: &World) -> Vec<SquadAdvice> {
        TacticsAdvisor::take(self, world)
    }
}
