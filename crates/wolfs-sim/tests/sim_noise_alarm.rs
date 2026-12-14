//! Port of the sim-core parts of tests/sim/noise.test.ts, alarm.test.ts, alarmOff.test.ts, alarmRunner.test.ts,
//! burstWeapons.test.ts and determinism.test.ts (the runner, search and return-home cases belong to the AI tests).
mod sim_support;
use sim_support::*;
use std::f64::consts::PI;
use wolfs_sim::core::{Rng, Vec2, angle_to, v2};
use wolfs_sim::level::{DecorObject, DecorSprite, EnemyKind, Facing, LevelObject, PickupKind, Tile};
use wolfs_sim::sim::alarm::{reaches_alarm_switch, trigger_alarm, update_alarm};
use wolfs_sim::sim::hash::hash_world;
use wolfs_sim::sim::noise::propagate_noise;
use wolfs_sim::sim::tuning::*;
use wolfs_sim::sim::*;

fn fire() -> Command {
    Command { fire: true, ..idle() }
}
fn run_ev(w: &mut World, n: usize, cmd: &Command) -> Vec<SimEvent> {
    let mut out = Vec::new();
    for _ in 0..n {
        step(w, cmd);
        out.extend(take_events(w));
    }
    out
}
fn clicks(w: &mut World, n: usize, every: usize) -> Vec<SimEvent> {
    let mut out = Vec::new();
    for _ in 0..n {
        out.extend(run_ev(w, 1, &fire()));
        out.extend(run_ev(w, every - 1, &idle()));
    }
    out
}
fn alarms(ev: &[SimEvent]) -> usize {
    ev.iter().filter(|e| **e == SimEvent::Alarm).count()
}
fn offs(ev: &[SimEvent]) -> usize {
    ev.iter().filter(|e| **e == SimEvent::AlarmOff).count()
}
fn mks(grid: &[&str], objects: Vec<LevelObject>, p: Vec2, lo: &Loadout, seed: u32) -> World {
    mk_with(grid, p.x, p.y, objects, Facing::E, seed, lo)
}

const HALL: [&str; 5] = ["############", "#..........#", "#..........#", "#..........#", "############"];
const ROOMS: [&str; 5] = ["#############", "#.....#.....#", "#.....D.....#", "#.....#.....#", "#############"];
const LONG: [&str; 3] = ["#################################", "#...............................#", "#################################"];
const WINDING: [&str; 7] = ["###############", "#.............#", "#############.#", "#.............#", "#.#############", "#.............#", "###############"];

fn nmk(grid: &[&str], objects: Vec<LevelObject>, p: Vec2) -> World {
    mks(grid, objects, p, &default_loadout(), 5)
}

// ---- noise ----

#[test]
#[ignore = "needs ai"]
fn noise_reaches_same_room() {
    let w = nmk(&HALL, vec![guard(9.5, 1.5, Facing::E), guard(8.5, 3.5, Facing::E)], v2(1.0, 2.0));
    assert_eq!(propagate_noise(&w, w.player.pos, NOISE_MAX_DIST), vec![0, 1]);
}

#[test]
#[ignore = "needs ai"]
fn noise_blocked_by_closed_door() {
    let mut w = nmk(&ROOMS, vec![guard(10.5, 2.5, Facing::E)], v2(1.0, 2.0));
    assert!(propagate_noise(&w, w.player.pos, NOISE_MAX_DIST).is_empty());
    w.doors[0].open = 1.0;
    w.doors[0].state = DoorState::Closing;
    assert!(propagate_noise(&w, w.player.pos, NOISE_MAX_DIST).is_empty());
    w.doors[0].open = 0.5;
    w.doors[0].state = DoorState::Opening;
    assert!(propagate_noise(&w, w.player.pos, NOISE_MAX_DIST).is_empty());
    let mut shot = nmk(&ROOMS, vec![guard(10.5, 2.5, Facing::E)], v2(1.0, 2.0));
    shot.player.angle = PI / 2.0;
    run_ev(&mut shot, 1, &fire());
    assert_eq!(shot.enemies[0].state, AiState::Stand);
}

#[test]
#[ignore = "needs ai"]
fn noise_passes_open_door() {
    let mut w = nmk(&ROOMS, vec![guard(10.5, 2.5, Facing::E)], v2(1.0, 2.0));
    w.doors[0].open = 1.0;
    w.doors[0].state = DoorState::Open;
    assert_eq!(propagate_noise(&w, w.player.pos, NOISE_MAX_DIST), vec![0]);
}

#[test]
#[ignore = "needs ai"]
fn noise_limited_by_distance() {
    assert_eq!(NOISE_MAX_DIST, 20);
    let w = nmk(&LONG, vec![guard(21.5, 1.5, Facing::E), guard(22.5, 1.5, Facing::E)], v2(1.0, 1.0));
    assert_eq!(propagate_noise(&w, w.player.pos, NOISE_MAX_DIST), vec![0]);
    assert!(propagate_noise(&w, w.player.pos, 5).is_empty());
    let wind = nmk(&WINDING, vec![guard(1.5, 5.5, Facing::E)], v2(1.0, 1.0));
    assert!(propagate_noise(&wind, wind.player.pos, NOISE_MAX_DIST).is_empty());
    assert_eq!(propagate_noise(&wind, wind.player.pos, 30), vec![0]);
}

#[test]
#[ignore = "needs ai"]
fn noise_only_living_enemies() {
    let mut w = nmk(&HALL, vec![guard(9.5, 1.5, Facing::E), guard(5.5, 3.5, Facing::E)], v2(1.0, 2.0));
    w.enemies[0].state = AiState::Dead;
    assert_eq!(propagate_noise(&w, w.player.pos, NOISE_MAX_DIST), vec![1]);
}

#[test]
#[ignore = "needs ai"]
fn knife_makes_no_noise() {
    let lo = Loadout { health: 100, ammo: 16, weapons: vec![WeaponId::Knife, WeaponId::Pistol], current: WeaponId::Knife };
    let mut w = mks(&HALL, vec![guard(9.5, 1.5, Facing::E)], v2(1.0, 2.0), &lo, 5);
    let ev = run_ev(&mut w, 1, &fire());
    assert!(!ev.iter().any(|e| matches!(e, SimEvent::Shot { .. })));
    assert_eq!(w.enemies[0].state, AiState::Stand);
    assert!(w.player_shots.is_empty());
}

#[test]
#[ignore = "needs ai (guard 0 must shoot)"]
fn enemy_shots_make_no_noise() {
    let mut w = nmk(&LONG, vec![guard(6.5, 1.5, Facing::W), guard(20.5, 1.5, Facing::E)], v2(1.0, 1.0));
    w.player.god = true;
    let ev = run_ev(&mut w, 120, &idle());
    assert!(ev.iter().any(|e| matches!(e, SimEvent::Shot { by: Actor::Enemy(0), .. })));
    assert_eq!(w.enemies[1].state, AiState::Stand);
}

#[test]
#[ignore = "needs ai"]
fn heard_guard_alerted_and_faces_shot() {
    let mut w = nmk(&HALL, vec![guard(6.5, 1.5, Facing::E)], v2(1.0, 2.0));
    let shot_pos = w.player.pos;
    let ev = run_ev(&mut w, 1, &fire());
    assert!(ev.contains(&SimEvent::Shot { by: Actor::Player, weapon: WeaponId::Pistol, pos: shot_pos }));
    let e = &w.enemies[0];
    assert_eq!(e.state, AiState::Alerted);
    assert_close(e.angle, angle_to(e.pos, shot_pos), 9);
    assert_eq!(e.last_seen, Some(shot_pos));
    assert!(e.reaction >= REACTION.0 && e.reaction < REACTION.1);
    let alerts: Vec<_> = ev.iter().filter(|x| matches!(x, SimEvent::Alert { .. })).collect();
    assert_eq!(alerts, vec![&SimEvent::Alert { enemy: 0 }]);
}

#[test]
#[ignore = "needs ai"]
fn heard_dog_barks() {
    let mut w = nmk(&HALL, vec![enemy(EnemyKind::Dog, 9.5, 1.5, Facing::E)], v2(1.0, 2.0));
    w.player.angle = PI / 2.0;
    let ev = run_ev(&mut w, 1, &fire());
    assert_eq!(w.enemies[0].state, AiState::Alerted);
    assert!(ev.contains(&SimEvent::Bark { enemy: 0 }));
}

#[test]
#[ignore = "needs ai"]
fn heard_enemy_alarms_partner() {
    let mut w = nmk(&ROOMS, vec![guard(5.5, 2.5, Facing::E), guard(7.5, 2.5, Facing::E)], v2(1.0, 2.0));
    assert_eq!(w.enemies[0].partner, Some(1));
    w.player.angle = PI / 2.0;
    let shot_pos = w.player.pos;
    let ev = run_ev(&mut w, 1, &fire());
    assert_eq!(w.enemies[0].state, AiState::Alerted);
    assert_eq!(w.enemies[1].state, AiState::Alerted);
    assert_eq!(w.enemies[1].last_seen, Some(shot_pos));
    let alerts: Vec<_> = ev.iter().filter(|x| matches!(x, SimEvent::Alert { .. })).cloned().collect();
    assert_eq!(alerts, vec![SimEvent::Alert { enemy: 0 }, SimEvent::Alert { enemy: 1 }]);
}

#[test]
#[ignore = "needs ai"]
fn chasing_enemy_learns_shot_position() {
    let mut w = nmk(&HALL, vec![guard(9.5, 1.5, Facing::E)], v2(1.0, 2.0));
    w.enemies[0].state = AiState::Chase;
    w.enemies[0].last_seen = Some(v2(10.5, 3.5));
    w.player.angle = PI / 2.0;
    let shot_pos = w.player.pos;
    let ev = run_ev(&mut w, 1, &fire());
    assert_eq!(w.enemies[0].state, AiState::Chase);
    assert_eq!(w.enemies[0].last_seen, Some(shot_pos));
    assert!(!ev.iter().any(|x| matches!(x, SimEvent::Alert { .. })));
}

#[test]
#[ignore = "needs ai"]
fn records_every_shot_and_whether_heard() {
    let mut w = nmk(&ROOMS, vec![guard(10.5, 2.5, Facing::E)], v2(1.0, 2.0));
    w.player.angle = PI / 2.0;
    run_ev(&mut w, 1, &fire());
    assert_eq!(w.player_shots, vec![PlayerShot { tick: 0, heard: false, weight: 1.0 }]);
    w.doors[0].open = 1.0;
    w.doors[0].state = DoorState::Open;
    w.doors[0].timer = 10.0;
    run_ev(&mut w, 29, &idle());
    run_ev(&mut w, 1, &fire());
    assert_eq!(
        w.player_shots,
        vec![PlayerShot { tick: 0, heard: false, weight: 1.0 }, PlayerShot { tick: 30, heard: true, weight: 1.0 }]
    );
}

#[test]
#[ignore = "needs ai"]
fn moving_pushwall_blocks_noise() {
    let mut w = nmk(&["##########", "#.P......#", "##########"], vec![guard(7.5, 1.5, Facing::E)], v2(1.0, 1.0));
    run_ev(&mut w, 1, &use_cmd());
    run_ev(&mut w, 30, &idle());
    assert!(w.pushwalls[0].active);
    assert_eq!(w.grid.tile(2, 1), Tile::Empty);
    assert!(propagate_noise(&w, w.player.pos, NOISE_MAX_DIST).is_empty());
    w.pushwalls[0].active = false;
    assert_eq!(propagate_noise(&w, w.player.pos, NOISE_MAX_DIST), vec![0]);
}

// ---- burst alarm ----

const AHALL: [&str; 7] = ["############", "#..........#", "#..........#", "#..........#", "############", "#.##########", "############"];
const SWITCH_HALL: [&str; 7] = ["############", "#..........#", "#..........#", "#..........A", "############", "#.##########", "############"];
const SWITCH_CORRIDOR: [&str; 3] = ["#################################", "#...............................A", "#################################"];

fn amk(grid: &[&str], objects: Vec<LevelObject>, p: Vec2) -> World {
    let mut w = mks(grid, objects, p, &default_loadout(), 9);
    w.player.god = true;
    w
}

#[test]
#[ignore = "needs ai"]
fn burst_of_six_triggers_alarm() {
    assert_eq!(BURST_SHOTS, 6.0);
    assert_eq!(BURST_WINDOW, 3.0);
    let mut w = amk(&AHALL, vec![guard(9.5, 1.5, Facing::E)], v2(1.0, 2.0));
    w.player.angle = PI / 2.0;
    let five = clicks(&mut w, 5, 20);
    assert_eq!(alarms(&five), 0);
    assert!(!w.alarm.active);
    let sixth = run_ev(&mut w, 1, &fire());
    assert_eq!(alarms(&sixth), 1);
    assert!(w.alarm.active);
}

#[test]
#[ignore = "needs ai"]
fn spread_shots_do_not_trigger() {
    let mut w = amk(&AHALL, vec![guard(9.5, 1.5, Facing::E)], v2(1.0, 2.0));
    w.player.angle = PI / 2.0;
    assert_eq!(alarms(&clicks(&mut w, 8, 40)), 0);
    assert!(!w.alarm.active);
}

#[test]
#[ignore = "needs ai"]
fn unheard_burst_does_not_trigger() {
    let mut w = amk(&ROOMS, vec![guard(10.5, 2.5, Facing::E)], v2(1.0, 2.0));
    w.player.angle = PI / 2.0;
    assert_eq!(alarms(&clicks(&mut w, 8, 16)), 0);
    assert!(!w.alarm.active);
}

#[test]
#[ignore = "needs ai"]
fn alarm_triggers_once() {
    let mut w = amk(&AHALL, vec![guard(9.5, 1.5, Facing::E)], v2(1.0, 2.0));
    w.player.angle = PI / 2.0;
    assert_eq!(alarms(&clicks(&mut w, 14, 16)), 1);
    let tick = w.alarm.tick;
    trigger_alarm(&mut w);
    assert_eq!(alarms(&take_events(&mut w)), 0);
    assert_eq!(w.alarm.tick, tick);
}

fn big() -> Vec<String> {
    let mut g = vec!["##############################".to_string()];
    g.extend((0..13).map(|_| "#............................#".to_string()));
    g.push("##############################".into());
    g.push("#.############################".into());
    g.push("##############################".into());
    g
}

#[test]
#[ignore = "needs ai"]
fn trigger_alarm_sends_to_search() {
    let g = big();
    let gr: Vec<&str> = g.iter().map(String::as_str).collect();
    let states = [AiState::Stand, AiState::Patrol, AiState::Alerted, AiState::RunToAlarm, AiState::Search];
    let objs = (0..states.len()).map(|i| guard(3.5 + 5.0 * i as f64, 3.5, Facing::N)).collect();
    let mut w = amk(&gr, objs, v2(1.5, 15.5));
    for (i, s) in states.iter().enumerate() {
        w.enemies[i].state = *s;
        w.enemies[i].state_time = 1.0;
    }
    w.enemies[1].patrol = vec![v2(8.5, 5.5), v2(8.5, 8.5)];
    w.tick = 42;
    trigger_alarm(&mut w);
    assert_eq!(w.alarm, AlarmState { active: true, tick: 42, locked: false });
    assert_eq!(take_events(&mut w), vec![SimEvent::Alarm]);
    assert!(w.enemies.iter().all(|e| e.state == AiState::Search));
    assert!(w.enemies[1].patrol.is_empty());
}

#[test]
#[ignore = "needs ai"]
fn trigger_alarm_keeps_fighting_states() {
    let g = big();
    let gr: Vec<&str> = g.iter().map(String::as_str).collect();
    let states = [AiState::Chase, AiState::Attack, AiState::Pain, AiState::Dead];
    let objs = (0..states.len()).map(|i| guard(3.5 + 5.0 * i as f64, 3.5, Facing::N)).collect();
    let mut w = amk(&gr, objs, v2(1.5, 15.5));
    for (i, s) in states.iter().enumerate() {
        w.enemies[i].state = *s;
        w.enemies[i].state_time = 0.1;
    }
    trigger_alarm(&mut w);
    assert_eq!(w.enemies.iter().map(|e| e.state).collect::<Vec<_>>(), states.to_vec());
    assert!(w.enemies.iter().all(|e| e.state_time == 0.1));
}

#[test]
#[ignore = "needs ai"]
fn new_world_alarm_off() {
    let w = amk(&SWITCH_HALL, vec![guard(8.5, 1.5, Facing::W)], v2(1.0, 2.0));
    assert_eq!(w.alarm, AlarmState { active: false, tick: 0, locked: false });
    assert!(w.player_shots.is_empty());
}

// ---- switch-off ----

#[test]
#[ignore = "needs ai"]
fn use_turns_alarm_off() {
    let mut w = amk(&SWITCH_HALL, vec![], v2(10.0, 3.0));
    trigger_alarm(&mut w);
    take_events(&mut w);
    let ev = run_ev(&mut w, 1, &use_cmd());
    assert_eq!(offs(&ev), 1);
    assert_eq!(alarms(&ev), 0);
    assert!(!w.alarm.active);
    let again = run_ev(&mut w, 5, &use_cmd());
    assert_eq!(offs(&again) + alarms(&again), 0);
    assert!(!w.alarm.active);
}

#[test]
#[ignore = "needs ai"]
fn use_with_alarm_off_does_nothing() {
    let mut w = amk(&SWITCH_HALL, vec![], v2(10.0, 3.0));
    assert!(run_ev(&mut w, 3, &use_cmd()).is_empty());
    assert!(!w.alarm.active);
}

#[test]
#[ignore = "needs ai"]
fn use_on_locked_alarm_does_nothing() {
    let mut w = amk(&SWITCH_HALL, vec![], v2(10.0, 3.0));
    assert!(!w.alarm.locked);
    trigger_alarm(&mut w);
    take_events(&mut w);
    w.alarm.locked = true;
    assert_eq!(offs(&run_ev(&mut w, 3, &use_cmd())), 0);
    assert!(w.alarm.active);
}

#[test]
#[ignore = "needs ai"]
fn switch_reach_like_a_door() {
    let mut far = amk(&SWITCH_HALL, vec![], v2(9.0, 3.0));
    trigger_alarm(&mut far);
    assert_eq!(offs(&run_ev(&mut far, 1, &use_cmd())), 0);
    assert!(far.alarm.active);
    let mut away = amk(&SWITCH_HALL, vec![], v2(10.0, 3.0));
    away.player.angle = PI;
    trigger_alarm(&mut away);
    assert_eq!(offs(&run_ev(&mut away, 1, &use_cmd())), 0);
    assert!(away.alarm.active);
}

#[test]
#[ignore = "needs ai"]
fn old_shots_do_not_count_after_switch_off() {
    let mut w = amk(&SWITCH_CORRIDOR, vec![guard(15.5, 1.5, Facing::W)], v2(31.0, 1.0));
    trigger_alarm(&mut w);
    take_events(&mut w);
    w.player.angle = -PI / 2.0;
    assert_eq!(alarms(&clicks(&mut w, 5, 20)), 0);
    assert_eq!(w.player_shots.len(), 5);
    w.player.angle = 0.0;
    assert_eq!(offs(&run_ev(&mut w, 1, &use_cmd())), 1);
    assert!(!w.alarm.active);
    assert!(w.player_shots.is_empty());
    w.player.angle = -PI / 2.0;
    assert_eq!(alarms(&clicks(&mut w, 5, 20)), 0);
    assert!(!w.alarm.active);
    let sixth = run_ev(&mut w, 1, &fire());
    assert_eq!(alarms(&sixth), 1);
    assert!(w.alarm.active);
    assert_eq!(w.alarm.tick, w.tick - 1);
}

// ---- reaches_alarm_switch ----

const CORNER: [&str; 6] = ["######", "#..###", "#..A##", "###.##", "###..#", "######"];

#[test]
#[ignore = "needs ai"]
fn reaches_alarm_switch_reach_rules() {
    let west = v2(2.5, 2.5);
    let mut free = amk(&CORNER, vec![], v2(1.5, 1.5));
    assert!(dist(v2(3.25, 3.3), v2(3.0, 2.5)) <= USE_RANGE);
    assert!(!reaches_alarm_switch(&free, v2(3.25, 3.3), west, None));
    assert!(reaches_alarm_switch(&free, v2(3.25, 3.3), v2(3.5, 3.5), None));
    assert!(reaches_alarm_switch(&free, v2(2.6, 2.5), west, None));
    assert!(!reaches_alarm_switch(&free, v2(1.9, 2.5), west, None));
    let taken = amk(&CORNER, vec![guard(2.5, 2.5, Facing::W)], v2(1.5, 1.5));
    assert!(reaches_alarm_switch(&taken, v2(1.9, 2.5), west, None));
    assert!(reaches_alarm_switch(&taken, v2(1.81, 2.5), west, None));
    assert!(!reaches_alarm_switch(&taken, v2(1.79, 2.5), west, None));
    assert!(!reaches_alarm_switch(&taken, v2(1.9, 2.5), west, Some(0)));
    free.player.pos = v2(2.5, 2.5);
    assert!(reaches_alarm_switch(&free, v2(1.9, 2.5), west, None));
}

#[test]
#[ignore = "needs ai"]
fn reaches_alarm_switch_touch_reach_and_sight() {
    let west = v2(2.5, 2.5);
    let free = amk(&CORNER, vec![], v2(1.5, 1.5));
    assert!(reaches_alarm_switch(&free, v2(2.56, 2.5), west, None));
    assert!(!reaches_alarm_switch(&free, v2(2.54, 2.5), west, None));
    assert!(!reaches_alarm_switch(&free, v2(2.3, 2.5), west, None));
    let taken = amk(&CORNER, vec![guard(2.5, 2.5, Facing::W)], v2(1.5, 1.5));
    assert!(dist(v2(3.25, 3.3), v2(3.0, 2.5)) <= ENEMY_SWITCH_REACH);
    assert!(!reaches_alarm_switch(&taken, v2(3.25, 3.3), west, None));
}

#[test]
fn touch_constants() {
    assert_close(ALARM_TOUCH_DIST, ENEMY_RADIUS + 0.05, 12);
    assert_eq!(ALARM_TOUCH_REACH, 0.45);
}

// ---- per-weapon burst thresholds ----

fn armed(current: WeaponId) -> Loadout {
    Loadout { health: 100, ammo: AMMO_MAX, weapons: vec![WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg, WeaponId::Hmg], current }
}
fn bmk(grid: &[&str], objects: Vec<LevelObject>, current: WeaponId) -> World {
    let mut w = mks(grid, objects, v2(1.0, 2.0), &armed(current), 9);
    w.player.god = true;
    w.player.angle = PI / 2.0;
    w
}
fn player_shots(ev: &[SimEvent]) -> usize {
    ev.iter().filter(|e| matches!(e, SimEvent::Shot { by: Actor::Player, .. })).count()
}
fn hold(w: &mut World, n: usize) -> Vec<SimEvent> {
    let mut out = Vec::new();
    let mut fired = 0;
    let mut guard_ticks = 0;
    while fired < n {
        guard_ticks += 1;
        assert!(guard_ticks <= 1000, "weapon stopped firing");
        let ev = run_ev(w, 1, &fire());
        fired += player_shots(&ev);
        out.extend(ev);
    }
    out
}
const BURST_TICKS: i64 = 180;

#[test]
fn burst_thresholds_owner_tuned() {
    assert_eq!(burst_threshold(WeaponId::Pistol), 6.0);
    assert_eq!(burst_threshold(WeaponId::Lmg), 16.0);
    assert_eq!(burst_threshold(WeaponId::Hmg), 24.0);
    assert_eq!(burst_threshold(WeaponId::Pistol), BURST_SHOTS);
}

#[test]
#[ignore = "needs ai"]
fn lmg_16th_shot_triggers() {
    let mut w = bmk(&AHALL, vec![guard(9.5, 1.5, Facing::E)], WeaponId::Lmg);
    let first = hold(&mut w, 15);
    assert_eq!(player_shots(&first), 15);
    assert_eq!(alarms(&first), 0);
    assert!(!w.alarm.active);
    assert!(w.tick < BURST_TICKS);
    assert_eq!(alarms(&hold(&mut w, 1)), 1);
    assert!(w.alarm.active);
}

#[test]
#[ignore = "needs ai"]
fn hmg_24th_shot_triggers() {
    let mut w = bmk(&AHALL, vec![guard(9.5, 1.5, Facing::E)], WeaponId::Hmg);
    let first = hold(&mut w, 23);
    assert_eq!(player_shots(&first), 23);
    assert_eq!(alarms(&first), 0);
    assert!(w.tick < BURST_TICKS);
    assert_eq!(alarms(&hold(&mut w, 1)), 1);
    assert!(w.alarm.active);
}

#[test]
#[ignore = "needs ai"]
fn mixed_fire_triggers_at_8th_lmg_shot() {
    let mut w = bmk(&AHALL, vec![guard(9.5, 1.5, Facing::E)], WeaponId::Pistol);
    assert_eq!(player_shots(&clicks(&mut w, 3, 16)), 3);
    run_ev(&mut w, 1, &Command { select: Some(WeaponId::Lmg), ..idle() });
    assert_eq!(w.player.current, WeaponId::Lmg);
    assert_eq!(alarms(&hold(&mut w, 7)), 0);
    assert!(!w.alarm.active);
    assert_eq!(alarms(&hold(&mut w, 1)), 1);
    assert!(w.tick < BURST_TICKS);
}

#[test]
#[ignore = "needs ai"]
fn short_lmg_bursts_over_window_do_not_trigger() {
    let mut w = bmk(&AHALL, vec![guard(9.5, 1.5, Facing::E)], WeaponId::Lmg);
    let mut ev = Vec::new();
    for _ in 0..4 {
        ev.extend(hold(&mut w, 6));
        ev.extend(run_ev(&mut w, 100, &idle()));
    }
    assert_eq!(player_shots(&ev), 24);
    assert_eq!(alarms(&ev), 0);
    assert!(!w.alarm.active);
}

#[test]
#[ignore = "needs ai"]
fn unheard_hmg_burst_does_not_trigger() {
    let mut w = bmk(&ROOMS, vec![guard(10.5, 2.5, Facing::E)], WeaponId::Hmg);
    assert_eq!(alarms(&hold(&mut w, 30)), 0);
    assert!(!w.alarm.active);
    assert!(w.player_shots.iter().all(|s| !s.heard));
}

#[test]
#[ignore = "needs ai"]
fn records_burst_weight() {
    let mut w = bmk(&ROOMS, vec![guard(10.5, 2.5, Facing::E)], WeaponId::Pistol);
    run_ev(&mut w, 1, &fire());
    run_ev(&mut w, 19, &Command { select: Some(WeaponId::Lmg), ..idle() });
    run_ev(&mut w, 1, &fire());
    run_ev(&mut w, 19, &Command { select: Some(WeaponId::Hmg), ..idle() });
    run_ev(&mut w, 1, &fire());
    assert_eq!(
        w.player_shots,
        vec![
            PlayerShot { tick: 0, heard: false, weight: 1.0 },
            PlayerShot { tick: 20, heard: false, weight: BURST_SHOTS / 16.0 },
            PlayerShot { tick: 40, heard: false, weight: BURST_SHOTS / 24.0 },
        ]
    );
}

#[test]
#[ignore = "needs ai"]
fn hash_covers_burst_weight() {
    let mut a = bmk(&AHALL, vec![], WeaponId::Pistol);
    let mut b = bmk(&AHALL, vec![], WeaponId::Pistol);
    a.player_shots.push(PlayerShot { tick: 0, heard: true, weight: 0.375 });
    b.player_shots.push(PlayerShot { tick: 0, heard: true, weight: 0.25 });
    assert_ne!(hash_world(&a), hash_world(&b));
}

#[test]
#[ignore = "needs ai"]
fn threshold_sum_drift_still_triggers() {
    let mut w = bmk(&AHALL, vec![], WeaponId::Pistol);
    for _ in 0..21 {
        w.player_shots.push(PlayerShot { tick: 0, heard: true, weight: BURST_SHOTS / 22.0 });
    }
    update_alarm(&mut w);
    assert!(!w.alarm.active);
    w.player_shots.push(PlayerShot { tick: 0, heard: true, weight: BURST_SHOTS / 22.0 });
    update_alarm(&mut w);
    assert!(w.alarm.active);
}

// ---- determinism ----

fn det_level() -> std::rc::Rc<wolfs_sim::level::ParsedLevel> {
    room(
        &["#########", "#...#...#", "#.D.P...#", "#...#.I.#", "#########"],
        1.0,
        1.0,
        vec![
            guard(5.5, 1.5, Facing::W),
            pickup(PickupKind::Ammo, 1.5, 3.5),
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Table, x: 3.5, y: 3.5, solid: true, facing: None }),
        ],
        Facing::E,
    )
}

fn random_commands(n: usize) -> Vec<Command> {
    let mut r = Rng::new(777);
    (0..n)
        .map(|_| {
            let mut pick = || ((r.next() * 3.0).floor() - 1.0) as i8;
            let forward = pick();
            let strafe = pick();
            let turn = (r.next() - 0.5) * 0.2;
            let fire = r.next() < 0.1;
            let use_ = r.next() < 0.1;
            Command { forward, strafe, turn, fire, use_, ..idle() }
        })
        .collect()
}

fn simulate(seed: u32, cmds: &[Command]) -> World {
    let mut w = create_world(det_level(), seed, &default_loadout());
    for c in cmds {
        step(&mut w, c);
    }
    w
}

#[test]
#[ignore = "needs ai"]
fn same_seed_same_hash() {
    let cmds = random_commands(1000);
    let a = simulate(42, &cmds);
    let b = simulate(42, &cmds);
    assert_eq!(hash_world(&a), hash_world(&b));
    let h = hash_world(&a);
    assert!(h.len() == 8 && h.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
    assert_eq!(a.tick, 1000);
}

#[test]
#[ignore = "needs ai"]
fn different_commands_different_hash() {
    let cmds = random_commands(200);
    let mut other = cmds.clone();
    other[100] = Command { forward: 1, turn: 0.3, ..idle() };
    assert_ne!(hash_world(&simulate(42, &cmds)), hash_world(&simulate(42, &other)));
}

#[test]
#[ignore = "needs ai"]
fn different_seed_different_rng() {
    let a = create_world(det_level(), 1, &default_loadout());
    let b = create_world(det_level(), 2, &default_loadout());
    assert_ne!(a.rng.state(), b.rng.state());
    assert_ne!(hash_world(&a), hash_world(&b));
}

#[test]
#[ignore = "needs ai"]
fn hash_covers_state_ignores_events() {
    let mut w = create_world(det_level(), 1, &default_loadout());
    let base = hash_world(&w);
    w.events.push(SimEvent::Alarm);
    assert_eq!(hash_world(&w), base);
    take_events(&mut w);
    w.enemies[0].health -= 1;
    assert_ne!(hash_world(&w), base);
    w.enemies[0].health += 1;
    assert_eq!(hash_world(&w), base);
    w.doors[0].open = 0.5;
    assert_ne!(hash_world(&w), base);
    w.doors[0].open = 0.0;
    w.grid.set_tile(4, 2, Tile::Empty);
    assert_ne!(hash_world(&w), base);
    w.grid.set_tile(4, 2, Tile::Pushwall);
    assert_eq!(hash_world(&w), base);
    w.rng.next();
    assert_ne!(hash_world(&w), base);
}

#[test]
#[ignore = "needs ai"]
fn hash_distinguishes_tiny_floats() {
    let mut w = create_world(det_level(), 1, &default_loadout());
    let base = hash_world(&w);
    w.player.pos.x += 1e-12;
    assert_ne!(hash_world(&w), base);
}
