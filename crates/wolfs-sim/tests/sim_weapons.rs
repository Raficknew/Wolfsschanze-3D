//! Port of tests/sim/weapons.test.ts.
mod sim_support;
use sim_support::*;
use std::f64::consts::PI;
use wolfs_sim::core::{Rng, v2};
use wolfs_sim::level::{Facing, LevelObject};
use wolfs_sim::sim::hash::hash_world;
use wolfs_sim::sim::weapons::{HitscanResult, hitscan, weapon_spec};
use wolfs_sim::sim::*;

const CORRIDOR: [&str; 3] = ["##########################", "#........................#", "##########################"];

fn fire() -> Command {
    Command { fire: true, ..idle() }
}
fn press() -> Command {
    Command { fire_pressed: true, ..idle() }
}

fn mkw(objects: Vec<LevelObject>, loadout: &Loadout, grid: &[&str], seed: u32) -> World {
    mk_with(grid, 1.0, 1.0, objects, Facing::E, seed, loadout)
}
fn mkd(objects: Vec<LevelObject>) -> World {
    mkw(objects, &default_loadout(), &CORRIDOR, 7)
}
fn lo(ammo: i32, weapons: &[WeaponId], current: WeaponId) -> Loadout {
    Loadout { health: 100, ammo, weapons: weapons.to_vec(), current }
}
fn knife() -> Loadout {
    lo(16, &[WeaponId::Knife, WeaponId::Pistol], WeaponId::Knife)
}
fn guard_at(x: f64, f: Facing) -> LevelObject {
    guard(x, 1.5, f)
}
fn lamp_at(x: f64, y: f64) -> LevelObject {
    light(x, y)
}

fn run_ev(w: &mut World, cmd: &Command, n: usize) -> Vec<SimEvent> {
    let mut out = Vec::new();
    for _ in 0..n {
        step(w, cmd);
        out.extend(take_events(w));
    }
    out
}
fn shots(ev: &[SimEvent]) -> Vec<SimEvent> {
    ev.iter().filter(|e| matches!(e, SimEvent::Shot { .. })).cloned().collect()
}
fn hits(ev: &[SimEvent]) -> Vec<i32> {
    ev.iter().filter_map(|e| if let SimEvent::Hit { dmg, .. } = e { Some(*dmg) } else { None }).collect()
}
fn ticks_of(cd: f64) -> usize {
    (cd * 60.0).round() as usize
}

#[test]
#[ignore = "needs ai"]
fn pistol_consumes_ammo_and_respects_cooldown() {
    let n = ticks_of(weapon_spec(WeaponId::Pistol).cooldown);
    let mut w = mkd(vec![]);
    let ev = run_ev(&mut w, &fire(), 1);
    assert_eq!(w.player.ammo, 15);
    assert_eq!(shots(&ev), vec![SimEvent::Shot { by: Actor::Player, weapon: WeaponId::Pistol, pos: v2(1.5, 1.5) }]);
    run_ev(&mut w, &idle(), 1);
    assert!(shots(&run_ev(&mut w, &fire(), 1)).is_empty());
    assert_eq!(w.player.ammo, 15);
    run_ev(&mut w, &idle(), n - 4);
    assert!(shots(&run_ev(&mut w, &idle(), 1)).is_empty());
    assert_eq!(shots(&run_ev(&mut w, &idle(), 1)).len(), 1);
    assert_eq!(w.player.ammo, 14);
}

#[test]
#[ignore = "needs ai"]
fn pistol_fires_again_one_cooldown_later() {
    let n = ticks_of(weapon_spec(WeaponId::Pistol).cooldown);
    let mut w = mkd(vec![]);
    run_ev(&mut w, &fire(), 1);
    run_ev(&mut w, &idle(), n - 1);
    assert_eq!(shots(&run_ev(&mut w, &fire(), 1)).len(), 1);
}

#[test]
#[ignore = "needs ai"]
fn pistol_does_not_autofire() {
    let mut w = mkd(vec![]);
    assert_eq!(shots(&run_ev(&mut w, &fire(), 60)).len(), 1);
    assert_eq!(w.player.ammo, 15);
}

#[test]
#[ignore = "needs ai"]
fn auto_weapon_fires_while_held() {
    let mut w = mkw(vec![], &lo(50, &[WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg], WeaponId::Lmg), &CORRIDOR, 7);
    let ev = run_ev(&mut w, &fire(), 60);
    let s = shots(&ev);
    assert_eq!(s.len(), 8);
    assert!(s.iter().all(|e| matches!(e, SimEvent::Shot { weapon: WeaponId::Lmg, .. })));
    assert_eq!(w.player.ammo, 42);
    assert!(shots(&run_ev(&mut w, &idle(), 10)).is_empty());
}

#[test]
#[ignore = "needs ai"]
fn hmg_keeps_14_per_second() {
    let mut w = mkw(vec![], &lo(99, &[WeaponId::Knife, WeaponId::Hmg], WeaponId::Hmg), &CORRIDOR, 7);
    assert_eq!(shots(&run_ev(&mut w, &fire(), 60)).len(), 14);
    assert!(w.player.cooldown >= 0.0);
}

#[test]
#[ignore = "needs ai"]
fn no_ammo_falls_back_to_knife() {
    let mut w = mkw(vec![], &lo(1, &[WeaponId::Knife, WeaponId::Pistol], WeaponId::Pistol), &CORRIDOR, 7);
    assert_eq!(shots(&run_ev(&mut w, &fire(), 1)).len(), 1);
    assert_eq!(w.player.ammo, 0);
    assert_eq!(w.player.current, WeaponId::Knife);
    let mut l = mkw(vec![], &lo(3, &[WeaponId::Knife, WeaponId::Lmg], WeaponId::Lmg), &CORRIDOR, 7);
    assert_eq!(shots(&run_ev(&mut l, &fire(), 60)).len(), 3);
    assert_eq!(l.player.ammo, 0);
    assert_eq!(l.player.current, WeaponId::Knife);
}

#[test]
#[ignore = "needs ai"]
fn selecting_empty_firearm_ignored() {
    let mut w = mkw(vec![], &lo(0, &[WeaponId::Knife, WeaponId::Pistol], WeaponId::Knife), &CORRIDOR, 7);
    run_ev(&mut w, &Command { select: Some(WeaponId::Pistol), ..idle() }, 1);
    assert_eq!(w.player.current, WeaponId::Knife);
}

#[test]
#[ignore = "needs ai"]
fn backstab_kills_unalerted_enemy() {
    let mut w = mkw(vec![guard_at(3.5, Facing::E)], &knife(), &CORRIDOR, 7);
    w.player.pos = v2(2.6, 1.5);
    let ev = run_ev(&mut w, &fire(), 1);
    assert_eq!(w.enemies[0].state, AiState::Dead);
    assert_eq!(w.enemies[0].health, 0);
    assert!(ev.contains(&SimEvent::Hit { target: Actor::Enemy(0), dmg: 25 }));
    assert_eq!(hits(&ev).len(), 1);
    assert!(ev.contains(&SimEvent::Death { enemy: 0 }));
    assert_eq!(w.stats.kills, 1);
}

#[test]
#[ignore = "needs ai"]
fn backstab_works_on_patrol() {
    let mut w = mkw(vec![guard_at(3.5, Facing::E)], &knife(), &CORRIDOR, 7);
    w.enemies[0].state = AiState::Patrol;
    w.player.pos = v2(2.6, 1.5);
    run_ev(&mut w, &fire(), 1);
    assert_eq!(w.enemies[0].state, AiState::Dead);
}

#[test]
#[ignore = "needs ai"]
fn knife_from_front_normal_damage() {
    let mut w = mkw(vec![guard_at(3.5, Facing::W)], &knife(), &CORRIDOR, 7);
    w.player.pos = v2(2.6, 1.5);
    let ev = run_ev(&mut w, &fire(), 1);
    let h = hits(&ev)[0];
    assert!((10..=18).contains(&h));
    assert_eq!(w.enemies[0].health, 25 - h);
    assert_ne!(w.enemies[0].state, AiState::Dead);
    assert!(!ev.iter().any(|e| matches!(e, SimEvent::Death { .. })));
}

#[test]
#[ignore = "needs ai"]
fn knife_from_front_kills_in_two_or_three() {
    let cd = (weapon_spec(WeaponId::Knife).cooldown * 60.0).ceil() as usize;
    let mut seen = std::collections::BTreeSet::new();
    for seed in 1..=40 {
        let mut w = mkw(vec![guard_at(3.5, Facing::W)], &knife(), &CORRIDOR, seed);
        w.player.pos = v2(2.6, 1.5);
        let mut ev = Vec::new();
        let mut stabs = 0;
        while w.enemies[0].state != AiState::Dead && stabs < 5 {
            let before = w.enemies[0].health;
            ev.extend(run_ev(&mut w, &fire(), 1));
            stabs += 1;
            assert!(w.enemies[0].health < before);
            if stabs == 1 {
                assert_ne!(w.enemies[0].state, AiState::Dead);
            }
            ev.extend(run_ev(&mut w, &idle(), cd));
            assert_eq!(w.enemies[0].pos, v2(3.5, 1.5));
        }
        assert_eq!(w.enemies[0].state, AiState::Dead);
        assert!((2..=3).contains(&stabs));
        let deaths: Vec<_> = ev.iter().filter(|e| matches!(e, SimEvent::Death { .. })).collect();
        assert_eq!(deaths, vec![&SimEvent::Death { enemy: 0 }]);
        assert_eq!(w.stats.kills, 1);
        seen.insert(stabs);
    }
    assert_eq!(seen.into_iter().collect::<Vec<_>>(), vec![2, 3]);
}

#[test]
#[ignore = "needs ai"]
fn alerted_enemy_not_backstabbable() {
    let mut w = mkw(vec![guard_at(3.5, Facing::E)], &knife(), &CORRIDOR, 7);
    w.enemies[0].state = AiState::Alerted;
    w.player.pos = v2(2.6, 1.5);
    let ev = run_ev(&mut w, &fire(), 1);
    assert_ne!(w.enemies[0].state, AiState::Dead);
    assert_eq!(w.enemies[0].health, 25 - hits(&ev)[0]);
    assert!(w.enemies[0].health > 0);
    assert!(hits(&ev)[0] <= 18);
}

#[test]
#[ignore = "needs ai"]
fn knife_is_silent() {
    let mut w = mkw(vec![guard_at(3.5, Facing::W)], &knife(), &CORRIDOR, 7);
    w.player.pos = v2(2.6, 1.5);
    let ev = run_ev(&mut w, &fire(), 1);
    assert_eq!(hits(&ev).len(), 1);
    assert!(shots(&ev).is_empty());
    assert_eq!(w.player.ammo, 16);
    let mut miss = mkw(vec![], &knife(), &CORRIDOR, 7);
    assert!(shots(&run_ev(&mut miss, &fire(), 1)).is_empty());
}

#[test]
#[ignore = "needs ai"]
fn knife_reaches_one_tile() {
    let mut w = mkw(vec![guard_at(3.5, Facing::W)], &knife(), &CORRIDOR, 7);
    w.player.pos = v2(2.1, 1.5);
    assert!(hits(&run_ev(&mut w, &fire(), 1)).is_empty());
}

#[test]
#[ignore = "needs ai"]
fn knife_never_hits_lamps() {
    let mut w = mkw(vec![lamp_at(2.2, 1.5)], &knife(), &CORRIDOR, 7);
    let ev = run_ev(&mut w, &fire(), 1);
    assert!(!w.lights[0].broken);
    assert!(!ev.iter().any(|e| matches!(e, SimEvent::LampBroken { .. })));
}

#[test]
#[ignore = "needs ai"]
fn shot_breaks_lamp_only_without_enemy_hit() {
    let mut w = mkd(vec![guard_at(4.5, Facing::W), lamp_at(7.5, 1.5)]);
    let first = run_ev(&mut w, &fire(), 1);
    assert_eq!(hits(&first).len(), 1);
    assert!(!w.lights[0].broken);
    w.enemies[0].state = AiState::Dead;
    run_ev(&mut w, &idle(), 25);
    let second = run_ev(&mut w, &fire(), 1);
    assert!(hits(&second).is_empty());
    assert!(second.contains(&SimEvent::LampBroken { light: 0 }));
    assert!(w.lights[0].broken);
    run_ev(&mut w, &idle(), 25);
    assert!(!run_ev(&mut w, &fire(), 1).iter().any(|e| matches!(e, SimEvent::LampBroken { .. })));
}

#[test]
#[ignore = "needs ai"]
fn select_unowned_ignored() {
    let mut w = mkd(vec![]);
    run_ev(&mut w, &Command { select: Some(WeaponId::Lmg), ..idle() }, 1);
    assert_eq!(w.player.current, WeaponId::Pistol);
    run_ev(&mut w, &Command { select: Some(WeaponId::Knife), ..idle() }, 1);
    assert_eq!(w.player.current, WeaponId::Knife);
    run_ev(&mut w, &Command { select: Some(WeaponId::Pistol), ..idle() }, 1);
    assert_eq!(w.player.current, WeaponId::Pistol);
}

#[test]
#[ignore = "needs ai"]
fn damage_falls_off_with_distance() {
    let seed = 11;
    let dmg_at = |x: f64| -> (i32, f64) {
        let mut w = mkw(vec![guard_at(x, Facing::W)], &default_loadout(), &CORRIDOR, seed);
        let ev = run_ev(&mut w, &fire(), 1);
        let mut r = Rng::new(seed);
        let s = weapon_spec(WeaponId::Pistol).spread;
        let angle = r.range(-s / 2.0, s / 2.0);
        let h = hitscan(&mkw(vec![guard_at(x, Facing::W)], &default_loadout(), &CORRIDOR, seed), v2(1.5, 1.5), angle, 40.0);
        let HitscanResult::Enemy { dist, .. } = h else { panic!("expected enemy") };
        (hits(&ev)[0], dist)
    };
    let mut r = Rng::new(seed);
    r.next();
    let base = r.range(12.0, 21.0).floor();
    let near = dmg_at(3.5);
    let mid = dmg_at(10.5);
    let far = dmg_at(22.5);
    let js_round = |x: f64| wolfs_sim::core::js_round(x) as i32;
    assert_eq!(near.0, 1.max(js_round(base * (1.0 - near.1 / 20.0))));
    assert_eq!(mid.0, 1.max(js_round(base * (1.0 - mid.1 / 20.0))));
    assert_eq!(far.0, 1.max(js_round(base * 0.5)));
    assert!(near.0 > far.0);
    assert!(near.0 >= mid.0);
}

#[test]
#[ignore = "needs ai"]
fn lethal_hit_kills() {
    let mut w = mkd(vec![guard_at(4.5, Facing::W)]);
    w.enemies[0].health = 3;
    let ev = run_ev(&mut w, &fire(), 1);
    assert_eq!(w.enemies[0].state, AiState::Dead);
    assert_eq!(w.enemies[0].health, 0);
    assert!(ev.contains(&SimEvent::Death { enemy: 0 }));
    assert_eq!(w.stats.kills, 1);
}

#[test]
#[ignore = "needs ai"]
fn last_shot_tick_records_knife() {
    let mut w = mkw(vec![], &knife(), &CORRIDOR, 7);
    assert!(w.player.last_shot_tick < -1000);
    run_ev(&mut w, &idle(), 3);
    run_ev(&mut w, &fire(), 1);
    assert_eq!(w.player.last_shot_tick, 3);
}

#[test]
#[ignore = "needs ai"]
fn last_shot_weapon_keeps_firearm() {
    let mut w = mkw(vec![], &lo(1, &[WeaponId::Knife, WeaponId::Pistol], WeaponId::Pistol), &CORRIDOR, 7);
    run_ev(&mut w, &fire(), 1);
    assert_eq!(w.player.current, WeaponId::Knife);
    assert_eq!(w.player.last_shot_weapon, WeaponId::Pistol);
}

#[test]
#[ignore = "needs ai"]
fn spread_is_deterministic() {
    let l = lo(99, &[WeaponId::Knife, WeaponId::Hmg], WeaponId::Hmg);
    let mut a = mkw(vec![], &l, &CORRIDOR, 7);
    let mut b = mkw(vec![], &l, &CORRIDOR, 7);
    let before = a.rng.state();
    run_ev(&mut a, &fire(), 30);
    run_ev(&mut b, &fire(), 30);
    assert_ne!(a.rng.state(), before);
    assert_eq!(hash_world(&a), hash_world(&b));
}

// ---- hitscan ----

const DOOR: [&str; 3] = ["#########", "#...D...#", "#########"];

#[test]
#[ignore = "needs ai"]
fn hitscan_returns_range() {
    assert_eq!(hitscan(&mkd(vec![]), v2(1.5, 1.5), 0.0, 2.0), HitscanResult::Wall { dist: 2.0 });
}

#[test]
#[ignore = "needs ai"]
fn hitscan_stops_at_wall() {
    let HitscanResult::Wall { dist } = hitscan(&mkd(vec![]), v2(1.5, 1.5), PI, 40.0) else { panic!() };
    assert_close(dist, 0.5, 2);
}

#[test]
#[ignore = "needs ai"]
fn hitscan_door_plane() {
    let mut w = mkw(vec![guard_at(6.5, Facing::W)], &default_loadout(), &DOOR, 7);
    let HitscanResult::Wall { dist } = hitscan(&w, v2(1.5, 1.5), 0.0, 40.0) else { panic!() };
    assert_close(dist, 3.0, 2);
    w.doors[0].open = 0.95;
    assert!(matches!(hitscan(&w, v2(1.5, 1.5), 0.0, 40.0), HitscanResult::Wall { .. }));
    w.doors[0].open = 1.0;
    let HitscanResult::Enemy { dist, .. } = hitscan(&w, v2(1.5, 1.5), 0.0, 40.0) else { panic!() };
    assert_close(dist, 4.7, 2);
}

#[test]
#[ignore = "needs ai"]
fn hitscan_nearest_living_enemy() {
    let mut w = mkd(vec![guard_at(6.5, Facing::W), guard_at(4.5, Facing::W)]);
    assert!(matches!(hitscan(&w, v2(1.5, 1.5), 0.0, 40.0), HitscanResult::Enemy { id: 1, .. }));
    w.enemies[1].state = AiState::Dead;
    assert!(matches!(hitscan(&w, v2(1.5, 1.5), 0.0, 40.0), HitscanResult::Enemy { id: 0, .. }));
}

#[test]
#[ignore = "needs ai"]
fn hitscan_lamp_radius() {
    assert_eq!(hitscan(&mkd(vec![lamp_at(6.5, 1.57)]), v2(1.5, 1.5), 0.0, 40.0), HitscanResult::Lamp { id: 0 });
    assert!(matches!(hitscan(&mkd(vec![lamp_at(6.5, 1.59)]), v2(1.5, 1.5), 0.0, 40.0), HitscanResult::Wall { .. }));
}

#[test]
#[ignore = "needs ai"]
fn hitscan_lamp_hidden_cases() {
    let grid = ["#########", "#...#...#", "#########"];
    assert!(matches!(
        hitscan(&mkw(vec![lamp_at(6.5, 1.5)], &default_loadout(), &grid, 7), v2(1.5, 1.5), 0.0, 40.0),
        HitscanResult::Wall { .. }
    ));
    assert!(matches!(hitscan(&mkd(vec![lamp_at(1.2, 1.5)]), v2(1.5, 1.5), 0.0, 40.0), HitscanResult::Wall { .. }));
    let mut w = mkd(vec![lamp_at(6.5, 1.5)]);
    w.lights[0].broken = true;
    assert!(matches!(hitscan(&w, v2(1.5, 1.5), 0.0, 40.0), HitscanResult::Wall { .. }));
}

// ---- click buffering ----

#[test]
#[ignore = "needs ai"]
fn click_during_cooldown_buffered() {
    let n = ticks_of(weapon_spec(WeaponId::Pistol).cooldown);
    let mut w = mkd(vec![]);
    assert_eq!(shots(&run_ev(&mut w, &fire(), 1)).len(), 1);
    run_ev(&mut w, &idle(), 1);
    assert!(shots(&run_ev(&mut w, &press(), 1)).is_empty());
    assert!(shots(&run_ev(&mut w, &idle(), n - 3)).is_empty());
    let ev = run_ev(&mut w, &idle(), 1);
    assert_eq!(shots(&ev).len(), 1);
    assert_eq!(w.player.last_shot_tick, n as i64);
    assert_eq!(w.player.ammo, 14);
}

#[test]
#[ignore = "needs ai"]
fn one_click_buffered_per_cooldown() {
    let n = ticks_of(weapon_spec(WeaponId::Pistol).cooldown);
    let mut w = mkd(vec![]);
    let mut ev = run_ev(&mut w, &fire(), 1);
    ev.extend(run_ev(&mut w, &press(), n - 1));
    ev.extend(run_ev(&mut w, &idle(), 3 * n));
    assert_eq!(shots(&ev).len(), 2);
    assert_eq!(w.player.ammo, 14);
}

#[test]
#[ignore = "needs ai"]
fn fire_pressed_fires_without_held() {
    let mut w = mkd(vec![]);
    assert_eq!(shots(&run_ev(&mut w, &press(), 1)).len(), 1);
    assert_eq!(w.player.ammo, 15);
    let mut k = mkw(vec![guard_at(3.5, Facing::W)], &knife(), &CORRIDOR, 7);
    k.player.pos = v2(2.6, 1.5);
    assert_eq!(hits(&run_ev(&mut k, &press(), 1)).len(), 1);
    assert_eq!(k.player.last_shot_tick, 0);
}

#[test]
#[ignore = "needs ai"]
fn pistol_four_per_second_when_clicked_fast() {
    let shot_ticks = |cmd_at: &dyn Fn(usize) -> Command| -> Vec<usize> {
        let mut w = mkd(vec![]);
        (0..60).filter(|&i| !shots(&run_ev(&mut w, &cmd_at(i), 1)).is_empty()).collect()
    };
    assert_eq!(shot_ticks(&|_| Command { fire: true, fire_pressed: true, ..idle() }), vec![0, 15, 30, 45]);
    assert_eq!(shot_ticks(&|i| Command { fire: i % 2 == 0, ..idle() }), vec![0, 15, 30, 45]);
}

#[test]
#[ignore = "needs ai"]
fn knife_swings_every_03s() {
    let mut w = mkw(vec![], &knife(), &CORRIDOR, 7);
    let mut swings = Vec::new();
    for i in 0..60 {
        run_ev(&mut w, &press(), 1);
        if w.player.last_shot_tick == i {
            swings.push(i);
        }
    }
    assert_eq!(swings, vec![0, 18, 36, 54]);
}

#[test]
#[ignore = "needs ai"]
fn weapon_switch_clears_buffer() {
    let mut w = mkd(vec![]);
    run_ev(&mut w, &fire(), 1);
    run_ev(&mut w, &press(), 1);
    run_ev(&mut w, &Command { select: Some(WeaponId::Knife), ..idle() }, 1);
    run_ev(&mut w, &idle(), 40);
    assert_eq!(w.player.current, WeaponId::Knife);
    assert_eq!(w.player.last_shot_tick, 0);
}
