//! Port of tests/sim/ai/combat.test.ts.
mod ai_support;

use std::collections::BTreeSet;
use std::f64::consts::PI;

use ai_support::*;
use wolfs_sim::core::{DT, Vec2, js_round};
use wolfs_sim::level::{EnemyKind, Facing, LevelObject, PickupKind};
use wolfs_sim::sim::ai::combat::{damage_enemy, enemy_attack, hit_chance};
use wolfs_sim::sim::hash::hash_world;
use wolfs_sim::sim::tuning::*;
use wolfs_sim::sim::{
    Actor, AiState, Command, Pickup, SimEvent, Status, WeaponId, World, default_loadout, step, take_events,
};

const HALL: [&str; 7] = [
    "########################",
    "#......................#",
    "#......................#",
    "#......................#",
    "########################",
    "#.######################",
    "########################",
];
const POCKET: Vec2 = Vec2::new(1.5, 5.5);

fn mkc(objects: Vec<LevelObject>, seed: u32) -> World {
    world_with(&HALL, objects, (1.0, 2.0, Facing::E), seed, &default_loadout())
}

fn at(kind: EnemyKind, x: f64) -> LevelObject {
    enemy(kind, x, 2.5, Facing::W)
}

fn at_y(kind: EnemyKind, x: f64, y: f64) -> LevelObject {
    enemy(kind, x, y, Facing::W)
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

fn dist(w: &World, i: usize) -> f64 {
    let e = &w.enemies[i];
    (e.pos.x - w.player.pos.x).hypot(e.pos.y - w.player.pos.y)
}

fn shots_by(ev: &[SimEvent], id: usize) -> Vec<SimEvent> {
    ev.iter().filter(|x| matches!(x, SimEvent::Shot { by: Actor::Enemy(b), .. } if *b == id)).cloned().collect()
}

fn player_hits(ev: &[SimEvent]) -> Vec<i32> {
    ev.iter()
        .filter_map(|x| match x {
            SimEvent::Hit { target: Actor::Player, dmg } => Some(*dmg),
            _ => None,
        })
        .collect()
}

/// Puts enemy `i` straight into chase after a player it has seen, facing it.
fn chasing(w: &mut World, i: usize) {
    let p = w.player.pos;
    let e = &mut w.enemies[i];
    e.state = AiState::Chase;
    e.state_time = 0.0;
    e.last_seen = Some(p);
    e.angle = (p.y - e.pos.y).atan2(p.x - e.pos.x);
}

fn aim_ticks() -> usize {
    js_round(AIM_TIME * 60.0) as usize
}

#[test]
fn hit_chance_formula() {
    assert!((hit_chance(0.0, false) - 0.85).abs() < 1e-12);
    assert!((hit_chance(5.0, false) - 0.65).abs() < 1e-12);
    assert!((hit_chance(5.0, true) - 0.5).abs() < 1e-12);
    assert!((hit_chance(20.0, false) - 0.15).abs() < 1e-12);
    assert!((hit_chance(15.0, true) - 0.15).abs() < 1e-12);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn guard_shoots_when_in_los_and_cooldown_elapsed() {
    let mut w = mkc(vec![at(EnemyKind::Guard, 6.5)], 3);
    chasing(&mut w, 0);
    w.enemies[0].cooldown = 0.5;
    let before = idle(&mut w, 29);
    assert!(shots_by(&before, 0).is_empty());
    assert_eq!(w.enemies[0].state, AiState::Chase);
    idle(&mut w, 1);
    assert_eq!(w.enemies[0].state, AiState::Attack);
    let aim_at = w.enemies[0].pos;
    let aim = idle(&mut w, aim_ticks() - 1);
    assert!(shots_by(&aim, 0).is_empty());
    assert_eq!(w.enemies[0].state, AiState::Attack);
    assert_eq!(w.enemies[0].pos, aim_at);
    assert!((w.enemies[0].angle - PI).abs() < 1e-12);
    let ev = idle(&mut w, 1);
    assert_eq!(shots_by(&ev, 0), vec![SimEvent::Shot { by: Actor::Enemy(0), weapon: WeaponId::Pistol, pos: aim_at }]);
    assert_eq!(w.enemies[0].state, AiState::Chase);
    let hits = player_hits(&ev);
    assert!(hits.len() <= 1);
    if let Some(&d) = hits.first() {
        let (lo, hi) = enemy_damage(EnemyKind::Guard);
        assert!(d >= lo && d <= hi);
    }
    assert_eq!(w.player.health, 100 - hits.first().copied().unwrap_or(0));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn hit_chance_decreases_with_distance_statistically() {
    let rate = |d: f64, moving: bool| -> f64 {
        let mut w = mkc(vec![at(EnemyKind::Guard, 1.5 + d)], 12345);
        w.player.health = 1_000_000_000;
        w.player.moved = moving;
        let mut hits = 0;
        for _ in 0..2000 {
            enemy_attack(&mut w, 0);
            hits += player_hits(&take_events(&mut w)).len();
        }
        hits as f64 / 2000.0
    };
    let near = rate(2.0, false);
    let mid = rate(6.0, false);
    let far = rate(10.0, false);
    let near_moving = rate(2.0, true);
    assert!((near - 0.77).abs() < 0.035);
    assert!((mid - 0.61).abs() < 0.035);
    assert!((far - 0.45).abs() < 0.035);
    assert!((near_moving - 0.62).abs() < 0.035);
    assert!(near > mid && mid > far && near > near_moving);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn dog_bites_only_in_melee_range() {
    let mut w = mkc(vec![at(EnemyKind::Dog, 8.5)], 3);
    chasing(&mut w, 0);
    w.player.health = 1000;
    let mut bite_ticks = Vec::new();
    let mut ev = Vec::new();
    for i in 0..60 * 6 {
        let tick_ev = idle(&mut w, 1);
        let hits = player_hits(&tick_ev);
        if !hits.is_empty() {
            assert!(dist(&w, 0) <= DOG_MELEE_RANGE + 1e-9);
            let (lo, hi) = enemy_damage(EnemyKind::Dog);
            for h in hits {
                assert!(h >= lo && h <= hi);
            }
            bite_ticks.push(i);
        }
        ev.extend(tick_ev);
    }
    assert!(bite_ticks.len() >= 4);
    for k in 1..bite_ticks.len() {
        assert_eq!(bite_ticks[k] - bite_ticks[k - 1], js_round(DOG_BITE_COOLDOWN * 60.0) as i32);
    }
    assert!(dist(&w, 0) <= DOG_MELEE_RANGE);
    assert!(dist(&w, 0) > DOG_MELEE_RANGE - enemy_speed(wolfs_sim::sim::ActorKind::Dog) / 60.0 - 1e-9);
    assert!(!ev.iter().any(|x| matches!(x, SimEvent::Shot { .. })));
    assert_eq!(w.enemies[0].state, AiState::Chase);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn enemy_death_drops_ammo_and_counts_kill() {
    let mut w = mkc(vec![at(EnemyKind::Guard, 6.5), at(EnemyKind::Soldier, 8.5), at(EnemyKind::Dog, 10.5)], 3);
    assert_eq!(ENEMY_AMMO_DROP, 4);
    w.enemies[0].health = 5;
    damage_enemy(&mut w, 0, 10);
    assert_eq!(w.enemies[0].state, AiState::Dead);
    assert_eq!(w.enemies[0].health, 0);
    assert_eq!(take_events(&mut w), vec![SimEvent::Hit { target: Actor::Enemy(0), dmg: 10 }, SimEvent::Death { enemy: 0 }]);
    assert_eq!(w.stats.kills, 1);
    assert_eq!(w.pickups, vec![Pickup { kind: PickupKind::Ammo, pos: v(6.5, 2.5), taken: false, amount: Some(4) }]);
    damage_enemy(&mut w, 0, 10);
    assert_eq!(take_events(&mut w), vec![]);
    assert_eq!(w.stats.kills, 1);
    assert_eq!(w.pickups.len(), 1);
    damage_enemy(&mut w, 1, 100);
    assert_eq!(w.enemies[1].state, AiState::Dead);
    assert_eq!(w.pickups[1], Pickup { kind: PickupKind::Ammo, pos: v(8.5, 2.5), taken: false, amount: Some(4) });
    damage_enemy(&mut w, 2, 100);
    assert_eq!(w.enemies[2].state, AiState::Dead);
    assert_eq!(w.pickups.len(), 2);
    assert_eq!(w.stats.kills, 3);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn player_dies_at_zero_health() {
    let mut w = mkc(vec![at(EnemyKind::Dog, 2.3), at_y(EnemyKind::Dog, 1.5, 1.7)], 3);
    chasing(&mut w, 0);
    chasing(&mut w, 1);
    w.player.health = 3;
    let ev = idle(&mut w, 1);
    assert_eq!(w.player.health, 0);
    assert_eq!(w.status, Status::Dead);
    assert_eq!(player_hits(&ev).len(), 1);
    assert_eq!(ev.iter().filter(|x| matches!(x, SimEvent::PlayerDied)).count(), 1);
    let tick = w.tick;
    assert!(idle(&mut w, 60).is_empty());
    assert_eq!(w.tick, tick);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn god_mode_prevents_damage() {
    let mut w = mkc(
        vec![
            at(EnemyKind::Dog, 2.3),
            at_y(EnemyKind::Dog, 1.5, 1.7),
            at(EnemyKind::Guard, 5.5),
            at_y(EnemyKind::Soldier, 6.5, 3.5),
        ],
        3,
    );
    for i in 0..4 {
        chasing(&mut w, i);
    }
    w.player.god = true;
    let ev = idle(&mut w, 60 * 5);
    assert_eq!(w.player.health, 100);
    assert!(player_hits(&ev).is_empty());
    assert_eq!(w.status, Status::Playing);
    assert!(!shots_by(&ev, 2).is_empty());
    assert!(!shots_by(&ev, 3).is_empty());
}

#[test]
#[ignore = "needs sim-core/levels"]
fn pain_interrupts_attack() {
    let mut outcomes = BTreeSet::new();
    for seed in 1..=20 {
        let mut w = mkc(vec![at(EnemyKind::Soldier, 6.5)], seed);
        chasing(&mut w, 0);
        w.player.god = true;
        idle(&mut w, 1);
        assert_eq!(w.enemies[0].state, AiState::Attack);
        idle(&mut w, 5);
        let pos = w.enemies[0].pos;
        damage_enemy(&mut w, 0, 1);
        take_events(&mut w);
        if w.enemies[0].state == AiState::Pain {
            outcomes.insert("pain");
            let ev = idle(&mut w, js_round(PAIN_TIME * 60.0) as usize - 1);
            assert!(shots_by(&ev, 0).is_empty());
            assert_eq!(w.enemies[0].state, AiState::Pain);
            assert_eq!(w.enemies[0].pos, pos);
            idle(&mut w, 1);
            assert_eq!(w.enemies[0].state, AiState::Chase);
        } else {
            outcomes.insert("no pain");
            assert_eq!(w.enemies[0].state, AiState::Attack);
            let ev = idle(&mut w, aim_ticks() - 5);
            assert_eq!(shots_by(&ev, 0).len(), 1);
        }
    }
    assert_eq!(outcomes.into_iter().collect::<Vec<_>>(), vec!["no pain", "pain"]);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn guard_never_starts_an_attack_beyond_range() {
    assert_eq!(ENEMY_ATTACK_RANGE, 10.0);
    let mut w = mkc(vec![at(EnemyKind::Guard, 15.5)], 3);
    chasing(&mut w, 0);
    w.player.god = true;
    let mut started = -1;
    for i in 0..60 * 8 {
        if started >= 0 {
            break;
        }
        let d = dist(&w, 0);
        idle(&mut w, 1);
        if w.enemies[0].state == AiState::Attack {
            started = i;
            assert!(d <= ENEMY_ATTACK_RANGE);
            assert!(d > ENEMY_ATTACK_RANGE - 0.1);
        }
    }
    assert!(started > 0);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn guard_attacks_start_guard_cooldown_apart() {
    let mut w = mkc(vec![at(EnemyKind::Guard, 6.5)], 3);
    chasing(&mut w, 0);
    w.player.god = true;
    let mut ticks = Vec::new();
    for i in 0..60 * 30 {
        if !shots_by(&idle(&mut w, 1), 0).is_empty() {
            ticks.push(i as f64);
        }
    }
    let gaps: Vec<f64> = ticks.windows(2).map(|p| p[1] - p[0]).collect();
    assert!(gaps.len() > 15);
    for g in &gaps {
        assert!(*g >= GUARD_COOLDOWN.0 * 60.0);
        assert!(*g <= GUARD_COOLDOWN.1 * 60.0 + 1.0);
    }
    let distinct: BTreeSet<i64> = gaps.iter().map(|g| *g as i64).collect();
    assert!(distinct.len() > 5);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn soldier_fires_bursts() {
    let mut w = mkc(vec![at(EnemyKind::Soldier, 6.5)], 3);
    chasing(&mut w, 0);
    w.player.god = true;
    let mut ticks: Vec<i64> = Vec::new();
    for i in 0..60 * 6 {
        let s = shots_by(&idle(&mut w, 1), 0);
        assert!(s.len() <= 1);
        for x in s {
            assert!(matches!(x, SimEvent::Shot { weapon: WeaponId::Lmg, .. }));
            ticks.push(i);
        }
    }
    assert!(ticks.len() >= 9);
    let aim = aim_ticks() as i64;
    let mut b = 0;
    while b + 2 < ticks.len() {
        assert_eq!(ticks[b + 1] - ticks[b], ((AIM_TIME + SOLDIER_BURST_GAP) * 60.0 - 1e-9).ceil() as i64 - aim);
        assert_eq!(ticks[b + 2] - ticks[b], ((AIM_TIME + 2.0 * SOLDIER_BURST_GAP) * 60.0 - 1e-9).ceil() as i64 - aim);
        if b + 3 < ticks.len() {
            assert_eq!(ticks[b + 3] - ticks[b], js_round(SOLDIER_BURST_EVERY * 60.0) as i64);
        }
        b += 3;
    }
}

#[test]
#[ignore = "needs sim-core/levels"]
fn los_lost_at_fire_time_no_shot_back_to_chase() {
    let mut w = mkc(vec![at(EnemyKind::Guard, 6.5)], 3);
    chasing(&mut w, 0);
    idle(&mut w, 1);
    assert_eq!(w.enemies[0].state, AiState::Attack);
    idle(&mut w, 5);
    w.player.pos = POCKET;
    let ev = idle(&mut w, aim_ticks() - 5);
    assert!(shots_by(&ev, 0).is_empty());
    assert_eq!(w.enemies[0].state, AiState::Chase);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn dogs_bark_when_alerted_guards_do_not() {
    let mut w = mkc(vec![at(EnemyKind::Dog, 6.5), at_y(EnemyKind::Guard, 9.5, 1.5)], 3);
    let ev = idle(&mut w, 1);
    let got: Vec<SimEvent> =
        ev.into_iter().filter(|x| matches!(x, SimEvent::Alert { .. } | SimEvent::Bark { .. })).collect();
    assert_eq!(got, vec![SimEvent::Alert { enemy: 0 }, SimEvent::Bark { enemy: 0 }, SimEvent::Alert { enemy: 1 }]);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn pain_chance_is_pain_chance() {
    assert_eq!(PAIN_CHANCE, 0.5);
    assert_eq!(PAIN_TIME, 0.25);
    let mut w = mkc(vec![at(EnemyKind::Guard, 6.5)], 777);
    w.enemies[0].health = 1_000_000_000;
    let mut pains = 0;
    for _ in 0..2000 {
        w.enemies[0].state = AiState::Chase;
        damage_enemy(&mut w, 0, 1);
        if w.enemies[0].state == AiState::Pain {
            pains += 1;
        }
    }
    assert!((f64::from(pains) / 2000.0 - PAIN_CHANCE).abs() < 0.035);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn damage_makes_an_unengaged_enemy_chase() {
    for s in [AiState::Stand, AiState::Patrol, AiState::Search, AiState::Alerted] {
        let mut seen = BTreeSet::new();
        for seed in 1..=12 {
            let mut w = mkc(vec![enemy(EnemyKind::Guard, 6.5, 2.5, Facing::E)], seed);
            w.enemies[0].state = s;
            w.enemies[0].patrol = vec![v(10.5, 2.5)];
            damage_enemy(&mut w, 0, 1);
            let st = w.enemies[0].state;
            seen.insert(format!("{st:?}"));
            assert!(st == AiState::Chase || st == AiState::Pain);
            assert_eq!(w.enemies[0].last_seen, Some(w.player.pos));
            idle(&mut w, js_round(PAIN_TIME * 60.0) as usize);
            let st = w.enemies[0].state;
            assert!(st == AiState::Chase || st == AiState::Attack);
        }
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), vec!["Chase".to_string(), "Pain".to_string()]);
    }
}

#[test]
#[ignore = "needs sim-core/levels"]
fn drops_carry_amount_level_pickups_do_not() {
    let mut w = mkc(
        vec![at(EnemyKind::Guard, 6.5), at(EnemyKind::Soldier, 8.5), pickup(PickupKind::Ammo, 3.5, 1.5)],
        3,
    );
    assert_eq!(w.pickups[0].amount, None);
    damage_enemy(&mut w, 0, 100);
    damage_enemy(&mut w, 1, 100);
    let amounts: Vec<Option<i32>> = w.pickups[1..].iter().map(|p| p.amount).collect();
    assert_eq!(amounts, vec![Some(ENEMY_AMMO_DROP), Some(ENEMY_AMMO_DROP)]);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn player_killed_this_tick_cannot_use_the_elevator() {
    let mut w = world_with(
        &["######", "#...E#", "######"],
        vec![enemy(EnemyKind::Dog, 2.7, 1.5, Facing::W)],
        (3.0, 1.0, Facing::E),
        3,
        &default_loadout(),
    );
    chasing(&mut w, 0);
    w.player.health = 3;
    step(&mut w, &Command { use_: true, ..Command::default() });
    let ev = take_events(&mut w);
    assert_eq!(w.status, Status::Dead);
    assert_eq!(ev.iter().filter(|x| matches!(x, SimEvent::PlayerDied)).count(), 1);
    assert!(!ev.iter().any(|x| matches!(x, SimEvent::LevelComplete)));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn no_enemy_shoots_after_the_player_died_earlier_in_the_tick() {
    let mut w = mkc(vec![at(EnemyKind::Dog, 2.3), at(EnemyKind::Guard, 6.5)], 3);
    chasing(&mut w, 0);
    chasing(&mut w, 1);
    let g = &mut w.enemies[1];
    g.state = AiState::Attack;
    g.state_time = AIM_TIME;
    g.shots = 0;
    w.player.health = 3;
    let ev = idle(&mut w, 1);
    let died = ev.iter().position(|x| matches!(x, SimEvent::PlayerDied)).expect("died");
    assert!(!ev[died..].iter().any(|x| matches!(x, SimEvent::Shot { .. })));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn animation_ticks_start_far_in_the_past() {
    let w = mkc(vec![at(EnemyKind::Guard, 6.5)], 3);
    assert!(w.enemies[0].last_shot_tick < -1000);
    assert!(w.enemies[0].death_tick < -1000);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn an_enemy_shot_sets_last_shot_tick() {
    let mut w = mkc(vec![at(EnemyKind::Guard, 6.5)], 3);
    chasing(&mut w, 0);
    w.player.health = 1000;
    idle(&mut w, 5);
    let e = &mut w.enemies[0];
    e.state = AiState::Attack;
    e.state_time = AIM_TIME;
    e.shots = 0;
    let tick = w.tick;
    let ev = idle(&mut w, 1);
    assert_eq!(shots_by(&ev, 0).len(), 1);
    assert_eq!(w.enemies[0].last_shot_tick, tick);
    idle(&mut w, 3);
    assert_eq!(w.enemies[0].last_shot_tick, tick);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn a_dog_bite_sets_last_shot_tick() {
    let mut w = mkc(vec![at(EnemyKind::Dog, 2.3)], 3);
    chasing(&mut w, 0);
    w.player.health = 1000;
    let mut bite_tick = -1;
    for _ in 0..120 {
        if bite_tick >= 0 {
            break;
        }
        let tick = w.tick;
        if !player_hits(&idle(&mut w, 1)).is_empty() {
            bite_tick = tick;
        }
    }
    assert!(bite_tick >= 0);
    assert_eq!(w.enemies[0].last_shot_tick, bite_tick);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn the_killing_hit_sets_death_tick_once() {
    let mut w = mkc(vec![at(EnemyKind::Guard, 6.5)], 3);
    idle(&mut w, 7);
    damage_enemy(&mut w, 0, 5);
    assert_ne!(w.enemies[0].state, AiState::Dead);
    assert!(w.enemies[0].death_tick < -1000);
    damage_enemy(&mut w, 0, 1000);
    assert_eq!(w.enemies[0].state, AiState::Dead);
    assert_eq!(w.enemies[0].death_tick, 7);
    w.tick += 20;
    damage_enemy(&mut w, 0, 1000);
    assert_eq!(w.enemies[0].death_tick, 7);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn determinism_same_fight_same_hash() {
    let fight = || {
        let mut w = mkc(vec![at(EnemyKind::Guard, 6.5), at(EnemyKind::Soldier, 8.5), at(EnemyKind::Dog, 10.5)], 11);
        for i in 0..3 {
            chasing(&mut w, i);
        }
        w.player.health = 100_000;
        idle(&mut w, 600);
        damage_enemy(&mut w, 0, 1000);
        idle(&mut w, 30);
        w
    };
    let a = fight();
    let mut b = fight();
    assert!(a.enemies.iter().any(|e| e.last_shot_tick >= 0));
    assert!(a.enemies[0].death_tick > 0);
    assert_eq!(hash_world(&a), hash_world(&b));
    b.enemies[1].last_shot_tick += 1;
    assert_ne!(hash_world(&a), hash_world(&b));
    b.enemies[1].last_shot_tick -= 1;
    b.enemies[0].death_tick += 1;
    assert_ne!(hash_world(&a), hash_world(&b));
    let _ = DT;
}
