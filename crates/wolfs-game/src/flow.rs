//! The side effects of every input result (port of `src/game/flow.ts`); the game only runs them, in order.

use crate::ui::menu::UiAction;
use crate::ui::screens::Screen;

/// Session: start a new one, continue the saved one, drop it, restart its level, go to its next level. `ResetLevel`:
/// fresh per-level trackers, footsteps, siren off. `ApplyOptions`: apply live and save. `RefreshSave`: reread whether
/// Continue is offered. `Blur`: drop held input. `Freeze`: render the world once more as the frozen frame. Lock:
/// request it, or release it if held. Loops: `MuteLoops` silences the siren, `ResumeLoops` sets it to the alarm.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Effect {
    NewSession,
    ContinueSession,
    DropSession,
    RestartLevel,
    NextLevel,
    ResetLevel,
    ApplyOptions,
    RefreshSave,
    Blur,
    Freeze,
    RequestLock,
    ExitLock,
    MuteLoops,
    ResumeLoops,
}

/// Screens drawn over the frozen last frame of play.
pub const FROZEN_SCREENS: [Screen; 3] = [Screen::Paused, Screen::Dead, Screen::Summary];
/// Death and the summary keep the pointer lock.
pub const KEEPS_LOCK: [Screen; 2] = [Screen::Dead, Screen::Summary];

/// The effects of going from `prev` to `next` with `action`: the action's own first, then those of the screen change.
pub fn screen_change(prev: Screen, next: Screen, action: Option<UiAction>) -> Vec<Effect> {
    let mut e = Vec::new();
    match action {
        Some(UiAction::NewGame) => e.extend([Effect::NewSession, Effect::ResetLevel]),
        Some(UiAction::Continue) => e.extend([Effect::ContinueSession, Effect::ResetLevel]),
        Some(UiAction::Quit) => e.extend([Effect::DropSession, Effect::ResetLevel]),
        Some(UiAction::AnyKey) => {
            if prev == Screen::Dead {
                e.extend([Effect::RestartLevel, Effect::ResetLevel]);
            } else if prev == Screen::Summary {
                e.extend([Effect::NextLevel, Effect::ResetLevel]);
            }
        }
        Some(UiAction::Options) => e.push(Effect::ApplyOptions),
        _ => {}
    }
    let changed = next != prev;
    if changed && next == Screen::Title {
        e.push(Effect::RefreshSave);
    }
    if changed && (prev == Screen::Playing || next == Screen::Playing) {
        e.push(Effect::Blur);
    }
    if changed && prev == Screen::Playing && FROZEN_SCREENS.contains(&next) {
        e.push(Effect::Freeze);
    }
    if next == Screen::Playing && (changed || action == Some(UiAction::Lock)) {
        e.push(Effect::RequestLock);
    } else if changed && next != Screen::Playing && !KEEPS_LOCK.contains(&next) {
        e.push(Effect::ExitLock);
    }
    e
}

/// The loop effects of going from `prev` to `next`, run after those of `screen_change`.
pub fn loop_change(prev: Screen, next: Screen) -> Vec<Effect> {
    if prev == next {
        return Vec::new();
    }
    if next == Screen::Playing {
        return vec![Effect::ResumeLoops];
    }
    if prev == Screen::Playing { vec![Effect::MuteLoops] } else { Vec::new() }
}

/// The pointer lock was granted on `screen`.
pub fn lock_granted(screen: Screen) -> Vec<Effect> {
    if screen == Screen::Playing {
        return vec![Effect::Blur];
    }
    if KEEPS_LOCK.contains(&screen) { Vec::new() } else { vec![Effect::ExitLock] }
}
