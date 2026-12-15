//! Port of the routing parts of tests/audio/audioSystem.test.ts and alarmOff.test.ts.

mod common;

use std::f64::consts::PI;

use wolfs_game::audio_route::*;
use wolfs_sim::core::{Vec2, hypot};
use wolfs_sim::level::LevelObject;
use wolfs_sim::sim::{Actor, ActorKind, AiState, SimEvent, WeaponId, World};

#[derive(Default)]
struct Fake {
    plays: Vec<(SfxId, f64, f64)>,
    samples: Vec<(SampleId, f64, f64, f64, SfxId)>,
    loops: Vec<bool>,
}

impl AudioSink for Fake {
    fn play(&mut self, id: SfxId, gain: f64, pan: f64) {
        self.plays.push((id, gain, pan));
    }
    fn play_sample(&mut self, id: SampleId, gain: f64, pan: f64, rate: f64, fallback: SfxId) {
        self.samples.push((id, gain, pan, rate, fallback));
    }
    fn siren(&mut self, on: bool) {
        self.loops.push(on);
    }
    fn menu_music(&mut self, _: bool) {}
    fn set_volume(&mut self, _: f64) {}
    fn unlock(&mut self) {}
}

fn route(events: &[SimEvent], w: &World, sink: &mut Fake) {
    route_events(events, w, sink, &mut || 0.0);
}

fn ids(s: &Fake) -> Vec<SfxId> {
    s.plays.iter().map(|p| p.0).collect()
}

fn shot_at(pos: Vec2, weapon: WeaponId) -> SimEvent {
    SimEvent::Shot { by: Actor::Player, weapon, pos }
}

fn close(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() < eps
}

#[test]
fn shots_route_to_weapon_sfx_with_distance_and_pan() {
    let w = common::world();
    let p = w.player.pos;
    let mut s = Fake::default();
    route(&[shot_at(p, WeaponId::Pistol)], &w, &mut s);
    route(&[shot_at(p, WeaponId::Knife)], &w, &mut s);
    assert_eq!(ids(&s), [SfxId::Pistol, SfxId::Knife]);
    let mut s = Fake::default();
    route(&[shot_at(Vec2::new(p.x + 1.0, p.y), WeaponId::Pistol), shot_at(Vec2::new(p.x + 10.0, p.y), WeaponId::Pistol)], &w, &mut s);
    assert!(close(s.plays[0].1, 1.0 / 1.15, 1e-6));
    assert!(close(s.plays[1].1, 1.0 / 2.5, 1e-6));
    // Facing east: screen right is south (+y).
    let mut s = Fake::default();
    route(&[shot_at(Vec2::new(p.x, p.y - 3.0), WeaponId::Pistol), shot_at(Vec2::new(p.x, p.y + 3.0), WeaponId::Pistol)], &w, &mut s);
    assert!(close(s.plays[0].2, -1.0, 1e-6) && close(s.plays[1].2, 1.0, 1e-6));
    // Facing south: a source to the west is on the right.
    let mut w2 = common::world();
    w2.player.angle = PI / 2.0;
    let mut s = Fake::default();
    route(&[shot_at(Vec2::new(p.x - 3.0, p.y), WeaponId::Pistol)], &w2, &mut s);
    assert!(close(s.plays[0].2, 1.0, 1e-6));
}

#[test]
fn alarm_doors_elevator() {
    let w = common::world();
    let mut s = Fake::default();
    route(&[SimEvent::Alarm], &w, &mut s);
    assert_eq!(s.loops, [true]);
    assert!(s.plays.is_empty());
    let mut s = Fake::default();
    route(&[SimEvent::Door { x: 7, y: 2, open: true }, SimEvent::Door { x: 7, y: 2, open: false }], &w, &mut s);
    assert_eq!(ids(&s), [SfxId::DoorOpen, SfxId::DoorClose]);
    let mut s = Fake::default();
    route(&[SimEvent::LevelComplete], &w, &mut s);
    assert_eq!(ids(&s), [SfxId::Elevator]);
    let mut s = Fake::default();
    route(&[SimEvent::AlarmOff], &w, &mut s);
    assert_eq!(s.loops, [false]);
    assert_eq!(s.plays, [(SfxId::Switch, 1.0, 0.0)]);
}

#[test]
fn enemy_shots_by_kind_and_hurt_only_for_player_hits() {
    let mut w = common::world();
    let pos = w.player.pos;
    w.enemies.push(common::enemy(90, ActorKind::Soldier, pos.x, pos.y, AiState::Stand));
    w.enemies.push(common::enemy(91, ActorKind::Guard, pos.x, pos.y, AiState::Stand));
    w.enemies.push(common::enemy(92, ActorKind::Boss, pos.x, pos.y, AiState::Chase));
    let mut s = Fake::default();
    route(
        &[
            SimEvent::Shot { by: Actor::Enemy(90), weapon: WeaponId::Pistol, pos },
            SimEvent::Shot { by: Actor::Enemy(91), weapon: WeaponId::Pistol, pos },
            SimEvent::Hit { target: Actor::Enemy(90), dmg: 5 },
            SimEvent::Hit { target: Actor::Player, dmg: 5 },
            SimEvent::LampBroken { light: 0 },
            SimEvent::BossDown,
            SimEvent::Shot { by: Actor::Enemy(92), weapon: WeaponId::Pistol, pos },
        ],
        &w,
        &mut s,
    );
    assert_eq!(ids(&s), [SfxId::EnemyRifle, SfxId::EnemyPistol, SfxId::Hurt, SfxId::Glass, SfxId::EnemyPistol]);
}

#[test]
fn enemy_deaths_play_recorded_samples() {
    let mut w = common::world();
    let p = w.player.pos;
    w.enemies.push(common::enemy(90, ActorKind::Guard, p.x + 4.0, p.y + 3.0, AiState::Dead));
    w.enemies.push(common::enemy(91, ActorKind::Dog, p.x + 2.0, p.y, AiState::Dead));
    let mut human = std::collections::BTreeSet::new();
    let mut dog = std::collections::BTreeSet::new();
    for r in [0.0, 0.25, 0.5, 0.75, 0.999999] {
        let mut s = Fake::default();
        route_events(&[SimEvent::Death { enemy: 90 }], &w, &mut s, &mut || r);
        assert!(s.plays.is_empty());
        let (id, gain, pan, rate, fallback) = s.samples[0];
        human.insert(format!("{id:?}"));
        assert_eq!(fallback, SfxId::Death);
        assert!(close(gain, 1.0 / (1.0 + 0.15 * 5.0), 1e-6));
        assert!(close(pan, 3.0 / 5.0, 1e-6));
        assert!((DYING_RATE_MIN..=DYING_RATE_MAX).contains(&rate));
        let mut d = Fake::default();
        route_events(&[SimEvent::Death { enemy: 91 }], &w, &mut d, &mut || r);
        assert_eq!(d.samples[0].4, SfxId::Bark);
        dog.insert(format!("{:?}", d.samples[0].0));
    }
    assert_eq!(human.into_iter().collect::<Vec<_>>(), ["Dying1", "Dying2"]);
    assert_eq!(dog.into_iter().collect::<Vec<_>>(), ["DogDying1", "DogDying2"]);
    // A missing enemy keeps the human set; the rate follows the random source.
    let mut s = Fake::default();
    route_events(&[SimEvent::Death { enemy: 4040 }], &w, &mut s, &mut || 0.0);
    assert_eq!((s.samples[0].0, s.samples[0].4), (SampleId::Dying1, SfxId::Death));
    assert!(close(s.samples[0].3, DYING_RATE_MIN, 1e-6));
    let mut s = Fake::default();
    route_events(&[SimEvent::Death { enemy: 90 }], &w, &mut s, &mut || 0.999999);
    assert!(close(s.samples[0].3, DYING_RATE_MAX, 1e-4));
    let mut s = Fake::default();
    route(&[SimEvent::PlayerDied], &w, &mut s);
    assert!(s.samples.is_empty());
    assert_eq!(s.plays, [(SfxId::PlayerDeath, 1.0, 0.0)]);
}

#[test]
fn lamp_broken_routes_to_glass_at_the_lamp() {
    let mut w = common::world();
    let lights: Vec<Vec2> =
        w.level.source.objects.iter().filter(|o| matches!(o, LevelObject::Light { .. })).map(LevelObject::pos).collect();
    assert_eq!(lights.len(), w.lights.len());
    let index = lights.len() - 2;
    let lamp = lights[index];
    w.player.pos = Vec2::new(lamp.x - 4.0, lamp.y - 3.0);
    w.player.angle = 0.0;
    let mut s = Fake::default();
    route(&[SimEvent::LampBroken { light: index }], &w, &mut s);
    assert_eq!(s.plays.len(), 1);
    assert_eq!(s.plays[0].0, SfxId::Glass);
    assert!(close(s.plays[0].1, 1.0 / (1.0 + 0.15 * 5.0), 1e-6));
    assert!(close(s.plays[0].2, 3.0 / 5.0, 1e-6));
    let mut s = Fake::default();
    route(&[SimEvent::LampBroken { light: 999 }], &w, &mut s);
    assert!(s.plays.is_empty());
}

#[test]
fn footsteps_every_step_distance_and_teleports_reset() {
    let mut w = common::world();
    let mut s = Fake::default();
    let mut fs = Footsteps::new();
    fs.update(&w, &mut s);
    let mut dist = 0.0;
    for _ in 0..50 {
        let prev = w.player.pos;
        w.player.pos.x += 0.05;
        dist += hypot(w.player.pos.x - prev.x, w.player.pos.y - prev.y);
        fs.update(&w, &mut s);
    }
    assert_eq!(STEP_DISTANCE, 0.55);
    assert!(s.plays.iter().all(|p| *p == (SfxId::Step, 1.0, 0.0)));
    assert!((s.plays.len() as i64 - (dist / STEP_DISTANCE).floor() as i64).abs() <= 1);
    assert!(!s.plays.is_empty());

    let mut w = common::world();
    let mut s = Fake::default();
    let mut fs = Footsteps::new();
    for _ in 0..30 {
        fs.update(&w, &mut s);
    }
    assert!(s.plays.is_empty());
    fs.update(&w, &mut s);
    let x0 = w.player.pos.x;
    w.player.pos.x = x0 + 0.5;
    fs.update(&w, &mut s);
    w.player.pos.x = x0 + 5.0;
    fs.update(&w, &mut s);
    w.player.pos.x = x0 + 5.3;
    fs.update(&w, &mut s);
    assert!(s.plays.is_empty());
}

#[test]
fn footsteps_while_walking_through_the_sim() {
    let mut w = wolfs_sim::sim::create_world(common::level(), 1, &wolfs_sim::sim::default_loadout());
    let mut s = Fake::default();
    let mut fs = Footsteps::new();
    fs.update(&w, &mut s);
    let walk = wolfs_sim::sim::Command { forward: 1, ..Default::default() };
    for _ in 0..50 {
        wolfs_sim::sim::step(&mut w, &walk);
        fs.update(&w, &mut s);
    }
    assert!(!s.plays.is_empty());
}
