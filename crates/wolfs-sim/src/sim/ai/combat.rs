//! Port of `src/sim/ai/combat.ts`.
use super::perception::line_of_sight;
use super::state::{activate_boss, is_on_duty, set_state, start_chase};
use crate::core::{DT, angle_to, hypot};
use crate::level::{EnemyKind, PickupKind};
use crate::sim::tuning::{
    AIM_TIME, BOSS_PISTOL_COOLDOWN, BOSS_PISTOL_DMG, DOG_BITE_COOLDOWN, ENEMY_AMMO_DROP, ENEMY_ATTACK_RANGE,
    GUARD_COOLDOWN, HIT_CHANCE_BASE, HIT_CHANCE_MAX, HIT_CHANCE_MIN, HIT_CHANCE_MOVING, HIT_CHANCE_PER_TILE,
    PAIN_CHANCE, PAIN_TIME, SOLDIER_BURST_EVERY, SOLDIER_BURST_GAP, SOLDIER_BURST_SHOTS, enemy_damage,
};
use crate::sim::{Actor, ActorKind, AiState, Enemy, Pickup, SimEvent, Status, WeaponId, World};

/// Absorbs float drift in timers counted down or up in steps of DT.
const TIME_EPS: f64 = 1e-9;

fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    hi.min(lo.max(v))
}

/// Chance that an enemy shot from `dist` tiles hits the player.
pub fn hit_chance(dist: f64, player_moving: bool) -> f64 {
    clamp(
        HIT_CHANCE_BASE - dist * HIT_CHANCE_PER_TILE - if player_moving { HIT_CHANCE_MOVING } else { 0.0 },
        HIT_CHANCE_MIN,
        HIT_CHANCE_MAX,
    )
}

/// Integer damage from an inclusive range, drawn with the world rng.
fn roll_damage(world: &mut World, (min, max): (i32, i32)) -> i32 {
    world.rng.range(f64::from(min), f64::from(max) + 1.0).floor() as i32
}

/// Damages the player unless god mode is on or the game is no longer being played. At zero health the player dies.
pub fn damage_player(world: &mut World, dmg: i32) {
    if world.player.god || world.status != Status::Playing {
        return;
    }
    world.player.health -= dmg;
    world.events.push(SimEvent::Hit { target: Actor::Player, dmg });
    if world.player.health <= 0 {
        world.player.health = 0;
        world.status = Status::Dead;
        world.events.push(SimEvent::PlayerDied);
    }
}

/// Damages enemy `id`: a lethal hit kills it once (death, kill, a guard's or soldier's ammo drop, a boss's bossDown);
/// a non-lethal hit puts it in pain with PAIN_CHANCE, otherwise an enemy not yet fighting chases at once. A boss never
/// enters pain: a hit activates him. Dead or missing enemies are ignored.
pub fn damage_enemy(world: &mut World, id: usize, dmg: i32) {
    let Some(e) = world.enemies.get_mut(id) else { return };
    if e.state == AiState::Dead {
        return;
    }
    e.health -= dmg;
    world.events.push(SimEvent::Hit { target: Actor::Enemy(id), dmg });
    let tick = world.tick;
    let e = &mut world.enemies[id];
    if e.health <= 0 {
        e.health = 0;
        set_state(e, AiState::Dead);
        e.death_tick = tick;
        e.path.clear();
        let (kind, pos) = (e.kind, e.pos);
        world.events.push(SimEvent::Death { enemy: id });
        world.stats.kills += 1;
        if kind == ActorKind::Guard || kind == ActorKind::Soldier {
            world.pickups.push(Pickup { kind: PickupKind::Ammo, pos, taken: false, amount: Some(ENEMY_AMMO_DROP) });
        }
        if kind == ActorKind::Boss {
            world.events.push(SimEvent::BossDown);
        }
        return;
    }
    if e.kind == ActorKind::Boss {
        activate_boss(world, id);
        return;
    }
    let p = world.player.pos;
    let pain = world.rng.next() < PAIN_CHANCE;
    let e = &mut world.enemies[id];
    let unengaged = is_on_duty(e) || e.state == AiState::Search || e.state == AiState::Alerted;
    if pain || unengaged {
        e.last_seen = Some(p);
    }
    if pain {
        set_state(e, AiState::Pain);
        e.path.clear();
    } else if unengaged {
        start_chase(e);
    }
}

/// One attack of enemy `ei` on the player, without range or sight checks: a shot with a hit roll, or a dog's bite
/// that always hits. Records `last_shot_tick`.
pub fn enemy_attack(world: &mut World, ei: usize) {
    if world.status != Status::Playing {
        return;
    }
    let tick = world.tick;
    let e = &mut world.enemies[ei];
    e.last_shot_tick = tick;
    let (kind, pos) = (e.kind, e.pos);
    if kind == ActorKind::Dog {
        let dmg = roll_damage(world, enemy_damage(EnemyKind::Dog));
        damage_player(world, dmg);
        return;
    }
    world.events.push(SimEvent::Shot {
        by: Actor::Enemy(ei),
        weapon: if kind == ActorKind::Soldier { WeaponId::Lmg } else { WeaponId::Pistol },
        pos,
    });
    let p = &world.player;
    let d = hypot(p.pos.x - pos.x, p.pos.y - pos.y);
    let moved = p.moved;
    let range = match kind {
        ActorKind::Boss => BOSS_PISTOL_DMG,
        ActorKind::Soldier => enemy_damage(EnemyKind::Soldier),
        _ => enemy_damage(EnemyKind::Guard),
    };
    if world.rng.next() < hit_chance(d, moved) {
        let dmg = roll_damage(world, range);
        damage_player(world, dmg);
    }
}

/// True if the enemy's attack cooldown has run out.
pub fn attack_ready(e: &Enemy) -> bool {
    e.cooldown <= TIME_EPS
}

/// With the cooldown ready and the player within ENEMY_ATTACK_RANGE, a guard, soldier or boss stops and starts an
/// attack; the cooldown is set now. Returns true when an attack started.
pub fn try_start_attack(world: &mut World, ei: usize) -> bool {
    let e = &world.enemies[ei];
    if e.kind == ActorKind::Dog || !attack_ready(e) {
        return false;
    }
    let p = world.player.pos;
    if hypot(p.x - e.pos.x, p.y - e.pos.y) > ENEMY_ATTACK_RANGE {
        return false;
    }
    let e = &mut world.enemies[ei];
    set_state(e, AiState::Attack);
    e.angle = angle_to(e.pos, p);
    e.shots = 0;
    let cooldown = match e.kind {
        ActorKind::Soldier => SOLDIER_BURST_EVERY,
        ActorKind::Boss => BOSS_PISTOL_COOLDOWN,
        _ => world.rng.range(GUARD_COOLDOWN.0, GUARD_COOLDOWN.1),
    };
    world.enemies[ei].cooldown = cooldown;
    true
}

/// Attack state tick: stand still, face the player while in sight; AIM_TIME after the start fire (a soldier fires a
/// burst); no line of sight when a shot is due, or the last shot fired: back to chase.
pub fn update_attack(world: &mut World, ei: usize) {
    let p = world.player.pos;
    let los = line_of_sight(world, world.enemies[ei].pos, p);
    let e = &mut world.enemies[ei];
    if los {
        e.angle = angle_to(e.pos, p);
        e.last_seen = Some(p);
    }
    let due = AIM_TIME + f64::from(e.shots) * SOLDIER_BURST_GAP;
    if e.state_time + DT < due - TIME_EPS {
        return;
    }
    if !los {
        start_chase(e);
        return;
    }
    enemy_attack(world, ei);
    let e = &mut world.enemies[ei];
    e.shots += 1;
    let shots = if e.kind == ActorKind::Soldier { SOLDIER_BURST_SHOTS } else { 1 };
    if e.shots >= shots {
        start_chase(e);
    }
}

/// A dog in bite range with line of sight bites whenever its cooldown is ready.
pub fn dog_bite(world: &mut World, ei: usize) {
    if !attack_ready(&world.enemies[ei]) {
        return;
    }
    enemy_attack(world, ei);
    world.enemies[ei].cooldown = DOG_BITE_COOLDOWN;
}

/// Pain state tick: after PAIN_TIME chase, or a runner for the alarm runs on (unless the alarm went on meanwhile).
pub fn update_pain(world: &mut World, ei: usize) {
    let alarm_active = world.alarm.active;
    let e = &mut world.enemies[ei];
    if e.state_time + DT < PAIN_TIME - TIME_EPS {
        return;
    }
    if e.run_to.is_some() && !alarm_active {
        set_state(e, AiState::RunToAlarm);
        e.path.clear();
        e.repath = 0.0;
        return;
    }
    start_chase(e);
}
