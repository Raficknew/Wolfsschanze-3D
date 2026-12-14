//! The tactical AI on the game side (port of `src/tactics`): what a squad knows (`state`), the server's answer
//! (`answer`), the decision log (`log`) and the advisor that schedules requests (`advisor`). Outside the sim: it reads
//! the world and never writes it.

pub mod advisor;
pub mod answer;
pub mod log;
pub mod state;

use wolfs_sim::sim::{ActorKind, AiState, OrderId};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TacticsStatus {
    Off,
    Checking,
    Connected,
    NoServer,
    Denied,
}

impl TacticsStatus {
    pub fn name(self) -> &'static str {
        match self {
            TacticsStatus::Off => "off",
            TacticsStatus::Checking => "checking",
            TacticsStatus::Connected => "connected",
            TacticsStatus::NoServer => "noServer",
            TacticsStatus::Denied => "denied",
        }
    }
}

/// The browser's loopback-network permission, if the client can tell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LoopbackPermission {
    Granted,
    Denied,
    Prompt,
    Unknown,
}

/// The TypeScript name of an order (`OrderId`).
pub fn order_name(o: OrderId) -> &'static str {
    match o {
        OrderId::Hold => "hold",
        OrderId::Push => "push",
        OrderId::Flank => "flank",
        OrderId::Ambush => "ambush",
        OrderId::FallBack => "fallBack",
        OrderId::RaiseAlarm => "raiseAlarm",
    }
}

/// The TypeScript name of an AI state (`AiState`).
pub fn state_name(s: AiState) -> &'static str {
    match s {
        AiState::Stand => "stand",
        AiState::Patrol => "patrol",
        AiState::Alerted => "alerted",
        AiState::Chase => "chase",
        AiState::Attack => "attack",
        AiState::RunToAlarm => "runToAlarm",
        AiState::Search => "search",
        AiState::Return => "return",
        AiState::Pain => "pain",
        AiState::Dead => "dead",
    }
}

/// The TypeScript name of an enemy kind.
pub fn kind_name(k: ActorKind) -> &'static str {
    match k {
        ActorKind::Guard => "guard",
        ActorKind::Soldier => "soldier",
        ActorKind::Dog => "dog",
        ActorKind::Boss => "boss",
    }
}
