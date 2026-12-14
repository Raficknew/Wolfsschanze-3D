//! A World built by hand from a small level, for tests of the game crate that must not wait for create_world (the
//! simulation is ported in parallel).

#![allow(dead_code)]

use std::rc::Rc;

use wolfs_sim::core::{Rng, Vec2};
use wolfs_sim::level::*;
use wolfs_sim::sim::*;

/// 12x6 room with two lamps on its north wall, a door in the middle wall and an alarm switch on the west wall.
pub fn level() -> Rc<ParsedLevel> {
    let src = LevelSource {
        id: "t".into(),
        name: "Test".into(),
        grid: vec![
            "############".into(),
            "#....#.....#".into(),
            "A....D.....#".into(),
            "#....#.....#".into(),
            "#..........#".into(),
            "############".into(),
        ],
        objects: vec![
            LevelObject::Light { x: 2.5, y: 1.12, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 8.5, y: 1.12, color: LightColor::Red, mode: LightMode::Steady, alarm_only: true },
        ],
        player: PlayerStart { x: 2.5, y: 3.5, facing: Facing::E },
    };
    Rc::new(parse_level(src).expect("test level parses"))
}

pub fn world() -> World {
    let level = level();
    let l = default_loadout();
    World {
        tick: 0,
        rng: Rng::new(1),
        grid: Grid::new(&level),
        level,
        player: Player {
            pos: Vec2::new(2.5, 3.5),
            angle: 0.0,
            health: l.health,
            ammo: l.ammo,
            weapons: l.weapons,
            current: l.current,
            keys: Keys::default(),
            cooldown: 0.0,
            fire_held: false,
            fire_pending: false,
            last_shot_tick: -1_000_000_000,
            last_shot_weapon: l.current,
            god: false,
            moved: false,
        },
        enemies: Vec::new(),
        doors: vec![Door { x: 5, y: 2, lock: Lock::None, open: 0.0, state: DoorState::Closed, timer: 0.0 }],
        pushwalls: Vec::new(),
        pickups: Vec::new(),
        lights: vec![LightState { id: 0, broken: false }, LightState { id: 1, broken: false }],
        alarm: AlarmState { active: false, tick: 0, locked: false },
        player_shots: Vec::new(),
        events: Vec::new(),
        status: Status::Playing,
        stats: Stats::default(),
    }
}

pub fn enemy(id: usize, kind: ActorKind, x: f64, y: f64, state: AiState) -> Enemy {
    Enemy {
        id,
        kind,
        pos: Vec2::new(x, y),
        angle: 0.0,
        health: 10,
        state,
        state_time: 0.0,
        patrol: Vec::new(),
        patrol_idx: 0,
        patrol_dir: 1,
        path: Vec::new(),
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
        home: Home { pos: Vec2::new(x, y), angle: 0.0, patrol: Vec::new() },
        return_home: false,
        yields: 0,
        owner: None,
        boss: None,
        order: None,
    }
}
