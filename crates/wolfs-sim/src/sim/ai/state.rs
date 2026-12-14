//! Port of `src/sim/ai/state.ts`.
use crate::core::{Vec2, angle_to};
use crate::sim::tuning::{BOSS_DOGS_ALIVE, REACTION};
use crate::sim::{ActorKind, AiState, Enemy, SimEvent, World};

/// States in which an enemy is fighting: alerted, chase, search, attack, pain. The only ones in which it holds a squad
/// order.
pub fn is_fighting_state(s: AiState) -> bool {
    matches!(s, AiState::Alerted | AiState::Chase | AiState::Search | AiState::Attack | AiState::Pain)
}

/// Enters a state and drops the bookkeeping of the previous one (see the TS doc of setState): jam/stall state and the
/// give-way count always; `run_to` outside runToAlarm and pain; wander, pause and return_home outside search; the
/// squad order outside the fighting states.
pub fn set_state(e: &mut Enemy, s: AiState) {
    e.state = s;
    e.state_time = 0.0;
    e.yields = 0;
    e.blocked = 0.0;
    e.blocked_by = None;
    e.give_way = 0.0;
    e.stall = 0.0;
    if s != AiState::RunToAlarm && s != AiState::Pain {
        e.run_to = None;
    }
    if s != AiState::Search {
        e.wander = None;
        e.pause = 0.0;
        e.return_home = false;
    }
    if !is_fighting_state(s) {
        e.order = None;
    }
}

/// True if the enemy is at its duty and not yet fighting: stand, patrol or return.
pub fn is_on_duty(e: &Enemy) -> bool {
    matches!(e.state, AiState::Stand | AiState::Patrol | AiState::Return)
}

/// Activates a boss once and for good: he chases, knows where the player is, emits `alert` and owes his first dogs.
/// Does nothing for any other enemy or a boss already active or dead.
pub fn activate_boss(world: &mut World, ei: usize) {
    let tick = world.tick;
    let p = world.player.pos;
    let e = &mut world.enemies[ei];
    let Some(b) = e.boss.as_mut() else { return };
    if b.active || e.state == AiState::Dead {
        return;
    }
    b.active = true;
    b.active_tick = tick;
    b.dogs_owed = BOSS_DOGS_ALIVE as u32;
    start_chase(e);
    e.last_seen = Some(p);
    let id = e.id;
    world.events.push(SimEvent::Alert { enemy: id });
}

/// Enters chase with no path, so the next chase tick plans one at once.
pub fn start_chase(e: &mut Enemy) {
    set_state(e, AiState::Chase);
    e.path.clear();
    e.repath = 0.0;
}

/// First sight, a partner's alarm or a heard shot: face `at` (the player's position by default), remember it as
/// `last_seen`, draw the reaction delay and emit `alert` (and a dog's `bark`).
pub fn become_alerted(world: &mut World, ei: usize, at: Option<Vec2>) {
    let at = at.unwrap_or(world.player.pos);
    set_state(&mut world.enemies[ei], AiState::Alerted);
    let reaction = world.rng.range(REACTION.0, REACTION.1);
    let e = &mut world.enemies[ei];
    e.reaction = reaction;
    e.last_seen = Some(at);
    e.angle = angle_to(e.pos, at);
    e.path.clear();
    let (id, dog) = (e.id, e.kind == ActorKind::Dog);
    world.events.push(SimEvent::Alert { enemy: id });
    if dog {
        world.events.push(SimEvent::Bark { enemy: id });
    }
}
