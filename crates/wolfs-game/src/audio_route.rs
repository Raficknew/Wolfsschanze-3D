//! Which sound each sim event makes, how loud and where (port of `routeEvents`, `distanceGain`, `panFor` and
//! `createFootsteps` from `src/audio/audioSystem.ts`). The sound itself is played by a sink (Web Audio in the web
//! crate).

use wolfs_sim::core::{Vec2, cos, hypot, sin};
use wolfs_sim::level::LevelObject;
use wolfs_sim::sim::{ActorKind, Actor, SimEvent, WeaponId, World};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SfxId {
    Knife,
    Pistol,
    Lmg,
    Hmg,
    EnemyPistol,
    EnemyRifle,
    DoorOpen,
    DoorClose,
    Locked,
    Pushwall,
    Pickup,
    Alert,
    Death,
    PlayerDeath,
    Glass,
    Bark,
    Hurt,
    Siren,
    Switch,
    Step,
    Elevator,
}

impl SfxId {
    /// The recipe name in the TypeScript original (`SfxId`).
    pub fn name(self) -> &'static str {
        match self {
            SfxId::Knife => "knife",
            SfxId::Pistol => "pistol",
            SfxId::Lmg => "lmg",
            SfxId::Hmg => "hmg",
            SfxId::EnemyPistol => "enemyPistol",
            SfxId::EnemyRifle => "enemyRifle",
            SfxId::DoorOpen => "doorOpen",
            SfxId::DoorClose => "doorClose",
            SfxId::Locked => "locked",
            SfxId::Pushwall => "pushwall",
            SfxId::Pickup => "pickup",
            SfxId::Alert => "alert",
            SfxId::Death => "death",
            SfxId::PlayerDeath => "playerDeath",
            SfxId::Glass => "glass",
            SfxId::Bark => "bark",
            SfxId::Hurt => "hurt",
            SfxId::Siren => "siren",
            SfxId::Switch => "switch",
            SfxId::Step => "step",
            SfxId::Elevator => "elevator",
        }
    }
}

/// The recorded death cries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SampleId {
    Dying1,
    Dying2,
    DogDying1,
    DogDying2,
}

pub const DYING_SAMPLES: [SampleId; 2] = [SampleId::Dying1, SampleId::Dying2];
pub const DOG_DYING_SAMPLES: [SampleId; 2] = [SampleId::DogDying1, SampleId::DogDying2];

/// Where sounds go.
pub trait AudioSink {
    fn play(&mut self, id: SfxId, gain: f64, pan: f64);
    /// Plays a recorded sample at playback rate `rate`; while it is not decoded the sink plays `fallback`.
    fn play_sample(&mut self, id: SampleId, gain: f64, pan: f64, rate: f64, fallback: SfxId);
    /// The siren loop on or off.
    fn siren(&mut self, on: bool);
    /// The title-menu music on or off (fades). No default: a sink that forwards to another must forward this too
    /// (a default no-op once swallowed the music in the browser sink).
    fn menu_music(&mut self, on: bool);
    fn set_volume(&mut self, v: f64);
    /// Creates/resumes the audio context; must be called from a user gesture.
    fn unlock(&mut self);
}

/// Distance the player travels per footstep, in tiles.
pub const STEP_DISTANCE: f64 = 0.55;
const TELEPORT_JUMP: f64 = 1.0;

/// Distance attenuation: 1 at the listener, falling off with distance (tiles).
pub fn distance_gain(d: f64) -> f64 {
    1.0 / (1.0 + 0.15 * d)
}

/// Stereo pan in [-1, 1]; the right vector (-sin a, cos a) is screen right.
pub fn pan_for(listener: Vec2, angle: f64, src: Vec2) -> f64 {
    let dx = src.x - listener.x;
    let dy = src.y - listener.y;
    let d = hypot(dx, dy);
    if d < 1e-6 {
        return 0.0;
    }
    ((dx * -sin(angle) + dy * cos(angle)) / d).clamp(-1.0, 1.0)
}

fn play_at(sink: &mut dyn AudioSink, world: &World, id: SfxId, at: Vec2) {
    let p = &world.player;
    let d = hypot(at.x - p.pos.x, at.y - p.pos.y);
    sink.play(id, distance_gain(d), pan_for(p.pos, p.angle, at));
}

/// Playback-rate spread of the recorded death cries, so repeated kills differ.
pub const DYING_RATE_MIN: f64 = 0.94;
pub const DYING_RATE_MAX: f64 = 1.06;

/// Position of the i-th light (world.lights[i] is the i-th light object of the level).
fn light_pos(world: &World, index: usize) -> Option<Vec2> {
    world
        .level
        .source
        .objects
        .iter()
        .filter(|o| matches!(o, LevelObject::Light { .. }))
        .nth(index)
        .map(LevelObject::pos)
}

fn weapon_sfx(w: WeaponId) -> SfxId {
    match w {
        WeaponId::Knife => SfxId::Knife,
        WeaponId::Pistol => SfxId::Pistol,
        WeaponId::Lmg => SfxId::Lmg,
        WeaponId::Hmg => SfxId::Hmg,
    }
}

/// Maps sim events to sink calls. Deterministic except for the choice and playback rate of the recorded death cry,
/// which come from `rand` (uniform in [0, 1)).
pub fn route_events(events: &[SimEvent], world: &World, sink: &mut dyn AudioSink, rand: &mut dyn FnMut() -> f64) {
    let player = world.player.pos;
    let enemy = |id: usize| world.enemies.iter().find(|e| e.id == id);
    let enemy_pos = |id: usize| enemy(id).map_or(player, |e| e.pos);
    for e in events {
        match e {
            SimEvent::Shot { by, weapon, pos } => match by {
                Actor::Player => play_at(sink, world, weapon_sfx(*weapon), *pos),
                Actor::Enemy(id) => {
                    // The boss carries a pistol.
                    let rifle = enemy(*id).is_some_and(|en| en.kind == ActorKind::Soldier);
                    play_at(sink, world, if rifle { SfxId::EnemyRifle } else { SfxId::EnemyPistol }, *pos);
                }
            },
            SimEvent::Hit { target: Actor::Player, .. } => play_at(sink, world, SfxId::Hurt, player),
            SimEvent::Door { x, y, open } => play_at(
                sink,
                world,
                if *open { SfxId::DoorOpen } else { SfxId::DoorClose },
                Vec2::new(f64::from(*x) + 0.5, f64::from(*y) + 0.5),
            ),
            SimEvent::Locked { .. } | SimEvent::ExitLocked => play_at(sink, world, SfxId::Locked, player),
            SimEvent::Pushwall { x, y } => {
                play_at(sink, world, SfxId::Pushwall, Vec2::new(f64::from(*x) + 0.5, f64::from(*y) + 0.5));
            }
            SimEvent::Pickup { .. } => play_at(sink, world, SfxId::Pickup, player),
            SimEvent::Alert { enemy: id } => play_at(sink, world, SfxId::Alert, enemy_pos(*id)),
            SimEvent::Death { enemy: id } => {
                let at = enemy_pos(*id);
                let p = &world.player;
                // Dead enemies stay in the list; a missing one keeps the human cries.
                let is_dog = enemy(*id).is_some_and(|en| en.kind == ActorKind::Dog);
                let set = if is_dog { &DOG_DYING_SAMPLES } else { &DYING_SAMPLES };
                let pick = ((rand() * set.len() as f64).floor() as usize).min(set.len() - 1);
                let rate = DYING_RATE_MIN + rand() * (DYING_RATE_MAX - DYING_RATE_MIN);
                let d = hypot(at.x - p.pos.x, at.y - p.pos.y);
                let fallback = if is_dog { SfxId::Bark } else { SfxId::Death };
                sink.play_sample(set[pick], distance_gain(d), pan_for(p.pos, p.angle, at), rate, fallback);
            }
            SimEvent::Bark { enemy: id } => play_at(sink, world, SfxId::Bark, enemy_pos(*id)),
            SimEvent::Alarm => sink.siren(true),
            SimEvent::AlarmOff => {
                // The player is at the switch, so the clunk plays at the player.
                sink.siren(false);
                play_at(sink, world, SfxId::Switch, player);
            }
            SimEvent::LevelComplete => play_at(sink, world, SfxId::Elevator, player),
            SimEvent::PlayerDied => play_at(sink, world, SfxId::PlayerDeath, player),
            SimEvent::LampBroken { light } => {
                if let Some(at) = light_pos(world, *light) {
                    play_at(sink, world, SfxId::Glass, at);
                }
            }
            // Hits on enemies, bossDown, orderChosen: silent.
            _ => {}
        }
    }
}

/// Player footsteps from distance travelled; the simulation is not involved.
#[derive(Clone, Debug, Default)]
pub struct Footsteps {
    last: Option<Vec2>,
    acc: f64,
}

impl Footsteps {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update(&mut self, world: &World, sink: &mut dyn AudioSink) {
        let pos = world.player.pos;
        if let Some(last) = self.last {
            let d = hypot(pos.x - last.x, pos.y - last.y);
            if d > TELEPORT_JUMP {
                self.acc = 0.0;
            } else {
                self.acc += d;
                while self.acc >= STEP_DISTANCE {
                    self.acc -= STEP_DISTANCE;
                    sink.play(SfxId::Step, 1.0, 0.0);
                }
            }
        }
        self.last = Some(pos);
    }

    pub fn reset(&mut self) {
        self.last = None;
        self.acc = 0.0;
    }
}
