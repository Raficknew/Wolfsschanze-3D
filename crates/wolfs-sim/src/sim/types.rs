//! Simulation state (port of `src/sim/types.ts`). Enemy ids equal their index in `World::enemies`: enemies are only
//! ever appended (a boss's dogs), never removed.

use std::rc::Rc;

use crate::core::{Rng, Vec2};
use crate::level::{Arena, BossId, EnemyKind, Grid, ParsedLevel, PickupKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WeaponId {
    Knife,
    Pistol,
    Lmg,
    Hmg,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Command {
    /// -1, 0 or 1.
    pub forward: i8,
    /// -1, 0 or 1; +1 = right.
    pub strafe: i8,
    /// Radians added to the player angle this tick.
    pub turn: f64,
    /// Trigger held.
    pub fire: bool,
    /// Edge-triggered click since the last command.
    pub fire_pressed: bool,
    pub use_: bool,
    pub select: Option<WeaponId>,
    /// Mouse wheel step: 1 next owned weapon, -1 previous. Ignored when `select` is set.
    pub cycle: Option<i8>,
    /// Squad advice from the tactical model; empty changes nothing, not even the rng.
    pub tactics: Vec<SquadAdvice>,
}

/// Squad orders, in the order the order draw walks them (`ORDER_IDS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OrderId {
    Hold,
    Push,
    Flank,
    Ambush,
    FallBack,
    RaiseAlarm,
}

pub const ORDER_IDS: [OrderId; 6] =
    [OrderId::Hold, OrderId::Push, OrderId::Flank, OrderId::Ambush, OrderId::FallBack, OrderId::RaiseAlarm];

/// Probabilities for one squad's next order and aggression; validated and normalised by apply_advice.
#[derive(Clone, Debug, PartialEq)]
pub struct SquadAdvice {
    pub squad: usize,
    /// Raw weight per order in `ORDER_IDS` order; a missing order is 0. Non-finite and negative weights count as 0.
    pub order: [f64; 6],
    /// (cautious, normal, reckless); `None` when the model's triple was not a 3-element array (then normal).
    pub aggression: Option<[f64; 3]>,
}

/// An order drawn from squad advice, held by each fighting member until tick `until`.
#[derive(Clone, Debug, PartialEq)]
pub struct ActiveOrder {
    pub kind: OrderId,
    /// 0 cautious, 1 normal, 2 reckless.
    pub aggression: u8,
    pub target: Option<Vec2>,
    /// Where an ambush faces once at its target: the centre of its door tile.
    pub face: Option<Vec2>,
    pub until: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Loadout {
    pub health: i32,
    pub ammo: i32,
    pub weapons: Vec<WeaponId>,
    pub current: WeaponId,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Keys {
    pub brass: bool,
    pub iron: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    pub pos: Vec2,
    /// 0 = +x (east), PI/2 = +y (south).
    pub angle: f64,
    pub health: i32,
    pub ammo: i32,
    pub weapons: Vec<WeaponId>,
    pub current: WeaponId,
    pub keys: Keys,
    /// Seconds until the current weapon may attack again; never stored below 0.
    pub cooldown: f64,
    /// `cmd.fire` of the previous tick.
    pub fire_held: bool,
    /// A single-shot press arrived during cooldown and fires as soon as the weapon is ready.
    pub fire_pending: bool,
    pub last_shot_tick: i64,
    pub last_shot_weapon: WeaponId,
    pub god: bool,
    /// True if the player actually moved this tick.
    pub moved: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lock {
    None,
    Brass,
    Iron,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DoorState {
    Closed,
    Opening,
    Open,
    Closing,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Door {
    pub x: i32,
    pub y: i32,
    pub lock: Lock,
    /// 0 closed, 1 fully open.
    pub open: f64,
    pub state: DoorState,
    pub timer: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pushwall {
    pub x: i32,
    pub y: i32,
    /// Unit direction of travel (one of the four axes); (0, 0) until pushed.
    pub dx: i32,
    pub dy: i32,
    /// Distance moved, 0..2 tiles.
    pub offset: f64,
    pub active: bool,
    pub done: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AiState {
    Stand,
    Patrol,
    Alerted,
    Chase,
    Attack,
    RunToAlarm,
    Search,
    /// Walking back to the spawn position after an alarm switch-off, then stand.
    Return,
    Pain,
    Dead,
}

/// What an enemy is: one of the level's enemy kinds or a boss.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ActorKind {
    Guard,
    Soldier,
    Dog,
    Boss,
}

impl From<EnemyKind> for ActorKind {
    fn from(k: EnemyKind) -> Self {
        match k {
            EnemyKind::Guard => ActorKind::Guard,
            EnemyKind::Soldier => ActorKind::Soldier,
            EnemyKind::Dog => ActorKind::Dog,
        }
    }
}

/// The enemy's duty as create_world set it, never changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Home {
    pub pos: Vec2,
    pub angle: f64,
    pub patrol: Vec<Vec2>,
}

/// State of a boss beyond the common enemy fields.
#[derive(Clone, Debug, PartialEq)]
pub struct BossState {
    pub arena: Arena,
    pub active: bool,
    pub active_tick: i64,
    pub dogs_owed: u32,
    pub dogs_released: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Enemy {
    pub id: usize,
    pub kind: ActorKind,
    pub pos: Vec2,
    pub angle: f64,
    pub health: i32,
    pub state: AiState,
    /// Seconds spent in `state`; 0 on the tick the state was entered.
    pub state_time: f64,
    pub patrol: Vec<Vec2>,
    pub patrol_idx: usize,
    /// 1 in list order, -1 reversed.
    pub patrol_dir: i8,
    pub path: Vec<Vec2>,
    pub last_seen: Option<Vec2>,
    pub reaction: f64,
    pub cooldown: f64,
    pub shots: u32,
    pub partner: Option<usize>,
    pub boss_id: Option<BossId>,
    pub repath: f64,
    pub blocked: f64,
    pub blocked_by: Option<usize>,
    pub give_way: f64,
    pub stall: f64,
    pub walk: f64,
    pub moved: bool,
    pub last_shot_tick: i64,
    pub death_tick: i64,
    pub run_to: Option<Vec2>,
    pub wander: Option<Vec2>,
    pub pause: f64,
    pub home: Home,
    pub return_home: bool,
    pub yields: u32,
    /// A dog released by a boss: the boss's id.
    pub owner: Option<usize>,
    pub boss: Option<BossState>,
    pub order: Option<ActiveOrder>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LightState {
    pub id: usize,
    pub broken: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pickup {
    pub kind: PickupKind,
    pub pos: Vec2,
    pub taken: bool,
    /// Rounds in an ammo pickup dropped by an enemy; level-placed pickups have `None`.
    pub amount: Option<i32>,
}

/// The player, or an enemy by id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Actor {
    Player,
    Enemy(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyKind {
    Brass,
    Iron,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SimEvent {
    Shot { by: Actor, weapon: WeaponId, pos: Vec2 },
    Hit { target: Actor, dmg: i32 },
    Door { x: i32, y: i32, open: bool },
    Locked { key: KeyKind },
    Pushwall { x: i32, y: i32 },
    Pickup { kind: PickupKind },
    Alert { enemy: usize },
    Death { enemy: usize },
    Bark { enemy: usize },
    Alarm,
    AlarmOff,
    LampBroken { light: usize },
    BossDown,
    ExitLocked,
    LevelComplete,
    PlayerDied,
    /// apply_advice drew `order` for `squad` (hold included). No sound or view reacts to it.
    OrderChosen { squad: usize, order: OrderId },
}

#[derive(Clone, Debug, PartialEq)]
pub struct AlarmState {
    pub active: bool,
    /// Tick of the latest trigger.
    pub tick: i64,
    /// The player cannot switch the alarm off (nothing sets it yet).
    pub locked: bool,
}

/// A player firearm shot of the last BURST_WINDOW seconds.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerShot {
    pub tick: i64,
    pub heard: bool,
    /// What the shot counts towards BURST_SHOTS: BURST_SHOTS / burst_threshold(weapon) (1 for the pistol).
    pub weight: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Status {
    Playing,
    Dead,
    Complete,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    pub kills: u32,
    pub enemies: u32,
    pub secrets: u32,
    pub secrets_total: u32,
}

#[derive(Clone, Debug)]
pub struct World {
    pub tick: i64,
    pub rng: Rng,
    pub level: Rc<ParsedLevel>,
    pub grid: Grid,
    pub player: Player,
    pub enemies: Vec<Enemy>,
    pub doors: Vec<Door>,
    pub pushwalls: Vec<Pushwall>,
    pub pickups: Vec<Pickup>,
    pub lights: Vec<LightState>,
    pub alarm: AlarmState,
    pub player_shots: Vec<PlayerShot>,
    pub events: Vec<SimEvent>,
    pub status: Status,
    pub stats: Stats,
}
