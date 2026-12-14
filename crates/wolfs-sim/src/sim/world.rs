//! Port of `src/sim/world.ts`.
use std::rc::Rc;

use super::ai::fsm::{assign_partners, update_enemies};
use super::ai::tactics::apply_advice;
use super::alarm::update_alarm;
use super::doors::update_doors;
use super::enemy::{NEVER_SHOT, new_enemy};
use super::movement::move_player;
use super::noise::hear_player_shots;
use super::pickups::update_pickups;
use super::pushwalls::update_pushwalls;
use super::use_::try_use;
use super::weapons::update_player_weapon;
use super::{
    ActorKind, AiState, AlarmState, BossState, Command, Door, DoorState, Keys, LightState, Loadout, Lock, Pickup, Player,
    Pushwall, SimEvent, Stats, Status, WeaponId, World,
};
use crate::core::{Rng, Vec2};
use crate::level::{Grid, LevelObject, LightMode, ParsedLevel, Tile};

pub const DEFAULT_LOADOUT_HEALTH: i32 = 100;

/// Health 100, ammo 16, knife and pistol, pistol in hand.
pub fn default_loadout() -> Loadout {
    Loadout { health: DEFAULT_LOADOUT_HEALTH, ammo: 16, weapons: vec![WeaponId::Knife, WeaponId::Pistol], current: WeaponId::Pistol }
}

fn tile_centre(p: Vec2) -> Vec2 {
    Vec2::new(p.x.floor() + 0.5, p.y.floor() + 0.5)
}

pub fn create_world(level: Rc<ParsedLevel>, seed: u32, loadout: &Loadout) -> World {
    let grid = Grid::new(&level);

    let mut doors = Vec::new();
    let mut pushwalls = Vec::new();
    for y in 0..level.height {
        for x in 0..level.width {
            let t = grid.tile(x, y);
            if t.is_door() {
                let lock = match t {
                    Tile::BrassDoor => Lock::Brass,
                    Tile::IronDoor => Lock::Iron,
                    _ => Lock::None,
                };
                doors.push(Door { x, y, lock, open: 0.0, state: DoorState::Closed, timer: 0.0 });
            } else if t == Tile::Pushwall {
                pushwalls.push(Pushwall { x, y, dx: 0, dy: 0, offset: 0.0, active: false, done: false });
            }
        }
    }

    let mut enemies = Vec::new();
    let mut lights = Vec::new();
    let mut pickups = Vec::new();
    for o in &level.source.objects {
        match o {
            LevelObject::Enemy { kind, x, y, facing, patrol } => {
                // Waypoints name tiles; enemies walk to the tile centres.
                let patrol: Vec<Vec2> = patrol.iter().map(|p| tile_centre(*p)).collect();
                let state = if patrol.is_empty() { AiState::Stand } else { AiState::Patrol };
                let id = enemies.len();
                enemies.push(new_enemy(id, (*kind).into(), *x, *y, facing.angle(), state, patrol));
            }
            LevelObject::Boss { id, x, y, facing, arena } => {
                let mut boss = new_enemy(enemies.len(), ActorKind::Boss, *x, *y, facing.angle(), AiState::Stand, Vec::new());
                boss.boss_id = Some(*id);
                boss.boss = Some(BossState { arena: *arena, active: false, active_tick: 0, dogs_owed: 0, dogs_released: 0 });
                enemies.push(boss);
            }
            LevelObject::Light { mode, .. } => {
                lights.push(LightState { id: lights.len(), broken: *mode == LightMode::Broken });
            }
            LevelObject::Pickup { kind, x, y } => {
                pickups.push(Pickup { kind: *kind, pos: Vec2::new(*x, *y), taken: false, amount: None });
            }
            LevelObject::Decor(_) => {}
        }
    }

    assign_partners(&mut enemies);

    let start = &level.source.player;
    let player = Player {
        pos: Vec2::new(start.x.floor() + 0.5, start.y.floor() + 0.5),
        angle: start.facing.angle(),
        health: loadout.health,
        ammo: loadout.ammo,
        weapons: loadout.weapons.clone(),
        current: loadout.current,
        keys: Keys::default(),
        cooldown: 0.0,
        fire_held: false,
        fire_pending: false,
        last_shot_tick: NEVER_SHOT,
        last_shot_weapon: loadout.current,
        god: false,
        moved: false,
    };
    let stats = Stats { kills: 0, enemies: enemies.len() as u32, secrets: 0, secrets_total: pushwalls.len() as u32 };
    World {
        tick: 0,
        rng: Rng::new(seed),
        level,
        grid,
        player,
        enemies,
        doors,
        pushwalls,
        pickups,
        lights,
        alarm: AlarmState { active: false, tick: 0, locked: false },
        player_shots: Vec::new(),
        events: Vec::new(),
        status: Status::Playing,
        stats,
    }
}

/// Advances the simulation by one fixed tick. Does nothing unless the game is still playing. Order: squad advice
/// (only when `cmd.tactics` is non-empty) → move → pickups → weapon → noise → enemies → alarm → use → doors →
/// pushwalls.
pub fn step(world: &mut World, cmd: &Command) {
    if world.status != Status::Playing {
        return;
    }
    if !cmd.tactics.is_empty() {
        apply_advice(world, &cmd.tactics);
    }
    move_player(world, cmd);
    update_pickups(world);
    let weapon_events = world.events.len();
    update_player_weapon(world, cmd);
    hear_player_shots(world, weapon_events);
    update_enemies(world);
    update_alarm(world);
    if cmd.use_ {
        try_use(world);
    }
    update_doors(world);
    update_pushwalls(world);
    world.tick += 1;
}

/// Returns the pending events and leaves the list empty.
pub fn take_events(world: &mut World) -> Vec<SimEvent> {
    std::mem::take(&mut world.events)
}
