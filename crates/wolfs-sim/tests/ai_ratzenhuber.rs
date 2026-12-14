//! Port of tests/sim/ai/ratzenhuber.test.ts.
mod ai_support;

use std::collections::BTreeSet;
use std::f64::consts::PI;
use std::rc::Rc;

use ai_support::*;
use wolfs_sim::core::{DT, Vec2, js_round};
use wolfs_sim::level::{Facing, Tile, data, parse_level};
use wolfs_sim::sim::ai::combat::damage_enemy;
use wolfs_sim::sim::ai::perception::can_see;
use wolfs_sim::sim::alarm::{switch_alarm_off, trigger_alarm};
use wolfs_sim::sim::hash::hash_world;
use wolfs_sim::sim::tuning::*;
use wolfs_sim::sim::{
    Actor, ActorKind, AiState, Command, DoorState, SimEvent, Status, WeaponId, World, create_world, default_loadout,
    step, take_events,
};

const GRID: [&str; 9] = [
    "##############",
    "#####........#",
    "#####........#",
    "#...#........#",
    "#...D........E",
    "#...#........#",
    "#####........#",
    "#####........#",
    "##############",
];

fn mkb(seed: u32) -> World {
    world_with(&GRID, vec![boss(11.5, 4.5, Facing::W, (5, 1, 12, 7))], (1.0, 4.0, Facing::E), seed, &default_loadout())
}

fn run(w: &mut World, n: usize, cmd: &Command) -> Vec<SimEvent> {
    let mut out = Vec::new();
    for _ in 0..n {
        step(w, cmd);
        out.extend(take_events(w));
    }
    out
}

fn idle(w: &mut World, n: usize) -> Vec<SimEvent> {
    run(w, n, &Command::default())
}

fn boss_i(w: &World) -> usize {
    w.enemies.iter().position(|e| e.kind == ActorKind::Boss).unwrap()
}

fn dogs_of(w: &World) -> Vec<usize> {
    let b = boss_i(w);
    w.enemies.iter().filter(|e| e.owner == Some(b)).map(|e| e.id).collect()
}

fn alive_dogs(w: &World) -> Vec<usize> {
    dogs_of(w).into_iter().filter(|&d| w.enemies[d].state != AiState::Dead).collect()
}

fn in_arena(p: Vec2) -> bool {
    let (x, y) = tile_of(p);
    (5..=12).contains(&x) && (1..=7).contains(&y)
}

fn ticks(s: f64) -> usize {
    js_round(s / DT) as usize
}

fn active(w: &World) -> bool {
    w.enemies[boss_i(w)].boss.as_ref().unwrap().active
}

fn open_door_with_player(w: &mut World) {
    let d = &mut w.doors[0];
    d.open = 1.0;
    d.state = DoorState::Open;
    d.timer = DOOR_HOLD;
    w.player.pos = v(4.5, 4.5);
}

fn enter_behind(w: &mut World) {
    w.player.pos = v(12.5, 1.5);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn stands_inactive_until_the_player_enters_the_arena() {
    let mut w = mkb(4);
    let b = boss_i(&w);
    let angle = w.enemies[b].angle;
    assert!(idle(&mut w, ticks(5.0)).is_empty());
    assert!(!active(&w));
    assert_eq!(w.enemies[b].state, AiState::Stand);
    assert_eq!(w.enemies[b].pos, v(11.5, 4.5));
    assert_eq!(w.enemies[b].angle, angle);
    assert_eq!(w.enemies.len(), 1);
    enter_behind(&mut w);
    assert!(!can_see(&w, b));
    idle(&mut w, 1);
    assert!(active(&w));
    assert_ne!(w.enemies[b].state, AiState::Stand);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn activates_when_he_sees_the_player_outside_the_arena() {
    let mut w = mkb(4);
    open_door_with_player(&mut w);
    assert!(!in_arena(w.player.pos));
    assert!(can_see(&w, boss_i(&w)));
    idle(&mut w, 1);
    assert!(active(&w));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn activates_when_he_hears_a_player_shot() {
    let mut w = mkb(4);
    let d = &mut w.doors[0];
    d.open = 1.0;
    d.state = DoorState::Open;
    d.timer = DOOR_HOLD;
    w.player.pos = v(1.5, 3.5);
    w.player.angle = PI;
    idle(&mut w, 1);
    assert!(!active(&w));
    assert!(!can_see(&w, boss_i(&w)));
    let ev = run(&mut w, 1, &Command { fire: true, fire_pressed: true, ..Command::default() });
    assert!(ev.iter().any(|e| matches!(e, SimEvent::Shot { by: Actor::Player, .. })));
    assert!(active(&w));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn activates_on_damage_and_never_goes_back() {
    let mut w = mkb(4);
    w.player.god = true;
    let b = boss_i(&w);
    damage_enemy(&mut w, b, 5);
    assert!(active(&w));
    assert_eq!(w.enemies[b].health, 395);
    idle(&mut w, ticks(30.0));
    assert!(active(&w));
    assert_ne!(w.enemies[b].state, AiState::Stand);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn releases_two_dogs_on_activation() {
    let mut w = mkb(4);
    enter_behind(&mut w);
    let ev = idle(&mut w, 1);
    let dogs = dogs_of(&w);
    assert_eq!(dogs, vec![1, 2]);
    assert_eq!(w.stats.enemies, 3);
    let mut tiles = BTreeSet::new();
    for &d in &dogs {
        let e = &w.enemies[d];
        assert_eq!(e.kind, ActorKind::Dog);
        assert!(matches!(e.state, AiState::Chase | AiState::Attack));
        assert!(in_arena(e.pos));
        let (x, y) = tile_of(e.pos);
        assert_eq!(w.grid.tile(x, y), Tile::Empty);
        assert!((e.pos.x - 11.5).hypot(e.pos.y - 4.5) < 1.6);
        tiles.insert((x, y));
        assert!(ev.contains(&SimEvent::Bark { enemy: d }));
    }
    assert_eq!(tiles.len(), 2);
    assert!(!tiles.contains(&(11, 4)));
    assert!(!tiles.contains(&(12, 1)));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn next_dog_only_after_the_interval() {
    let mut w = mkb(4);
    enter_behind(&mut w);
    w.player.god = true;
    idle(&mut w, 1);
    let d0 = dogs_of(&w)[0];
    damage_enemy(&mut w, d0, 999);
    assert_eq!(alive_dogs(&w).len(), 1);
    idle(&mut w, ticks(BOSS_DOG_INTERVAL) - 1);
    assert_eq!(dogs_of(&w).len(), 2);
    assert_eq!(alive_dogs(&w).len(), 1);
    let ev = idle(&mut w, 1);
    assert_eq!(dogs_of(&w).len(), 3);
    assert_eq!(alive_dogs(&w).len(), 2);
    assert!(ev.contains(&SimEvent::Bark { enemy: 3 }));
    assert_eq!(w.stats.enemies, 4);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn at_most_two_alive_and_six_in_total() {
    let mut w = mkb(4);
    enter_behind(&mut w);
    w.player.god = true;
    let mut max_alive = 0;
    for t in 0..ticks(100.0) {
        idle(&mut w, 1);
        max_alive = max_alive.max(alive_dogs(&w).len());
        if t % ticks(3.0) == 0
            && let Some(&d) = alive_dogs(&w).first()
        {
            damage_enemy(&mut w, d, 999);
        }
    }
    assert_eq!(max_alive, 2);
    assert_eq!(dogs_of(&w).len(), 6);
    assert_eq!(w.stats.enemies, 7);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn his_dogs_fight_on_after_his_death() {
    let mut w = mkb(4);
    enter_behind(&mut w);
    w.player.god = true;
    idle(&mut w, 1);
    let b = boss_i(&w);
    damage_enemy(&mut w, b, 1000);
    idle(&mut w, ticks(2.0));
    for d in dogs_of(&w) {
        assert!(matches!(w.enemies[d].state, AiState::Chase | AiState::Attack));
    }
    idle(&mut w, ticks(20.0));
    assert_eq!(dogs_of(&w).len(), 2);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn shoots_with_his_pistol() {
    let mut w = mkb(4);
    w.player.pos = v(6.5, 4.5);
    w.player.health = 1_000_000;
    idle(&mut w, 1);
    for d in dogs_of(&w) {
        damage_enemy(&mut w, d, 999);
    }
    let b = boss_i(&w);
    let mut shot_ticks = Vec::new();
    let mut hits = Vec::new();
    for _ in 0..ticks(10.0) {
        let tick = w.tick;
        for e in idle(&mut w, 1) {
            match e {
                SimEvent::Shot { by: Actor::Enemy(id), weapon, .. } if id == b => {
                    assert_eq!(weapon, WeaponId::Pistol);
                    shot_ticks.push(tick);
                }
                SimEvent::Hit { target: Actor::Player, dmg } => hits.push(dmg),
                _ => {}
            }
        }
    }
    assert!(shot_ticks.len() >= 10);
    for k in 1..shot_ticks.len() {
        assert!(shot_ticks[k] - shot_ticks[k - 1] >= ticks(BOSS_PISTOL_COOLDOWN) as i64);
    }
    assert_eq!(w.enemies[b].last_shot_tick, *shot_ticks.last().unwrap());
    assert!(!hits.is_empty());
    assert!(hits.iter().all(|&h| (6..=12).contains(&h)));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn stays_inside_his_arena() {
    let mut w = mkb(4);
    open_door_with_player(&mut w);
    w.player.god = true;
    let mut closest = f64::INFINITY;
    for t in 0..ticks(40.0) {
        if t == ticks(15.0) {
            w.player.pos = v(3.5, 5.5);
        }
        if t == ticks(25.0) {
            w.player.pos = v(1.5, 3.5);
        }
        idle(&mut w, 1);
        let b = &w.enemies[boss_i(&w)];
        assert!(in_arena(b.pos));
        closest = closest.min((b.pos.x - w.player.pos.x).hypot(b.pos.y - w.player.pos.y));
    }
    assert!(closest < 2.1);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn keeps_to_arena_tiles_where_the_shortcut_runs_outside() {
    let mut w = world_with(
        &["##############", "#............#", "#......#.....#", "#......#.....#", "#............#", "##############"],
        vec![boss(9.5, 3.5, Facing::W, (5, 1, 10, 3))],
        (2.0, 3.0, Facing::E),
        4,
        &default_loadout(),
    );
    w.player.god = true;
    damage_enemy(&mut w, 0, 1);
    let inside = |p: Vec2| p.x >= 5.0 && p.x < 11.0 && p.y >= 1.0 && p.y < 4.0;
    for _ in 0..ticks(15.0) {
        idle(&mut w, 1);
        assert!(inside(w.enemies[0].pos));
    }
    assert_eq!(tile_of(w.enemies[0].pos), (5, 3));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn never_enters_pain() {
    let mut w = mkb(4);
    enter_behind(&mut w);
    w.player.god = true;
    idle(&mut w, 1);
    let b = boss_i(&w);
    for _ in 0..30 {
        damage_enemy(&mut w, b, 5);
        assert_ne!(w.enemies[b].state, AiState::Pain);
        idle(&mut w, 1);
        assert_ne!(w.enemies[b].state, AiState::Pain);
    }
    assert_eq!(w.enemies[b].health, 400 - 150);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn is_never_backstabbed() {
    let mut w = mkb(4);
    let b = boss_i(&w);
    w.player.pos = v(12.3, 4.5);
    w.player.angle = PI;
    assert!(!active(&w));
    run(&mut w, 1, &Command { select: Some(WeaponId::Knife), fire: true, fire_pressed: true, ..Command::default() });
    let e = &w.enemies[b];
    assert_ne!(e.state, AiState::Dead);
    assert!(e.health < 400 && e.health >= 400 - 18);
    assert_ne!(e.state, AiState::Pain);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn the_alarm_leaves_him_as_he_is() {
    let mut w = mkb(4);
    let b = boss_i(&w);
    trigger_alarm(&mut w);
    assert_eq!(w.enemies[b].state, AiState::Stand);
    assert!(!active(&w));
    switch_alarm_off(&mut w);
    enter_behind(&mut w);
    idle(&mut w, 1);
    let state = w.enemies[b].state;
    trigger_alarm(&mut w);
    assert_eq!(w.enemies[b].state, state);
    switch_alarm_off(&mut w);
    assert_eq!(w.enemies[b].state, state);
    assert!(active(&w));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn elevator_locked_while_he_lives() {
    let mut w = mkb(4);
    w.player.god = true;
    w.player.pos = v(12.5, 4.5);
    w.player.angle = 0.0;
    let use_cmd = Command { use_: true, ..Command::default() };
    let locked = run(&mut w, 1, &use_cmd);
    assert_eq!(locked.iter().filter(|e| matches!(e, SimEvent::ExitLocked)).count(), 1);
    assert!(!locked.contains(&SimEvent::LevelComplete));
    assert_eq!(w.status, Status::Playing);
    let pickups = w.pickups.len();
    let b = boss_i(&w);
    damage_enemy(&mut w, b, 1000);
    damage_enemy(&mut w, b, 1000);
    let mut ev = take_events(&mut w);
    ev.extend(idle(&mut w, 10));
    assert_eq!(ev.iter().filter(|e| matches!(e, SimEvent::BossDown)).count(), 1);
    assert!(ev.contains(&SimEvent::Death { enemy: b }));
    assert_eq!(w.pickups.len(), pickups);
    assert_eq!(w.stats.kills, 1);
    let done = run(&mut w, 1, &use_cmd);
    assert!(done.contains(&SimEvent::LevelComplete));
    assert!(!done.contains(&SimEvent::ExitLocked));
    assert_eq!(w.status, Status::Complete);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn dev_arena_is_deterministic() {
    let scripted = |seed: u32| {
        let mut w = create_world(Rc::new(parse_level(data::boss_arena_level()).unwrap()), seed, &default_loadout());
        w.player.god = true;
        for i in 0..1800 {
            let cmd = Command {
                forward: 1,
                turn: (f64::from(i) / 40.0).sin() * 0.02,
                fire: i % 25 < 2,
                use_: i % 30 == 0,
                ..Command::default()
            };
            step(&mut w, &cmd);
            take_events(&mut w);
        }
        w
    };
    let a = scripted(11);
    let b = scripted(11);
    assert!(active(&a));
    assert!(!dogs_of(&a).is_empty());
    assert_eq!(hash_world(&a), hash_world(&b));
}
