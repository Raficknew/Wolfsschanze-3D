//! Ports of tests/game/{flow,dev,devCheats,devStore}.test.ts, tests/ui/{summary,deathGuard}.test.ts.

use wolfs_game::dev::*;
use wolfs_game::feedback::{DEATH_TEXT_SEC, death_cam};
use wolfs_game::flow::{Effect, lock_granted, loop_change, screen_change};
use wolfs_game::options::DEFAULT_OPTIONS;
use wolfs_game::ui::menu::{ANY_KEY_GUARD_SEC, UiAction, enter_from_play, enter_screen, initial_ui, ui_key, ui_pointer};
use wolfs_game::ui::screens::Screen;
use wolfs_game::ui::summary::{format_time, summary_rows};
use wolfs_sim::core::Vec2;
use wolfs_sim::sim::tuning::AMMO_MAX;
use wolfs_sim::sim::{Keys, Player, Stats, WeaponId, default_loadout};

use Effect as E;
use Screen as S;

const SCREENS: [Screen; 7] = [S::Title, S::Intro, S::Playing, S::Paused, S::Dead, S::Summary, S::Options];

fn fx(prev: Screen, next: Screen, a: Option<UiAction>) -> Vec<Effect> {
    screen_change(prev, next, a)
}

#[test]
fn new_game_and_continue() {
    assert_eq!(fx(S::Title, S::Intro, Some(UiAction::NewGame)), [E::NewSession, E::ResetLevel, E::ExitLock]);
    assert_eq!(
        fx(S::Title, S::Playing, Some(UiAction::Continue)),
        [E::ContinueSession, E::ResetLevel, E::Blur, E::RequestLock]
    );
}

#[test]
fn intro_death_summary_and_leaving_play() {
    assert_eq!(fx(S::Intro, S::Playing, Some(UiAction::AnyKey)), [E::Blur, E::RequestLock]);
    assert_eq!(fx(S::Dead, S::Playing, Some(UiAction::AnyKey)), [E::RestartLevel, E::ResetLevel, E::Blur, E::RequestLock]);
    assert_eq!(fx(S::Summary, S::Playing, Some(UiAction::AnyKey)), [E::NextLevel, E::ResetLevel, E::Blur, E::RequestLock]);
    assert_eq!(fx(S::Playing, S::Paused, None), [E::Blur, E::Freeze, E::ExitLock]);
    assert_eq!(fx(S::Playing, S::Dead, None), [E::Blur, E::Freeze]);
    assert_eq!(fx(S::Playing, S::Summary, None), [E::Blur, E::Freeze]);
}

#[test]
fn resume_quit_and_options() {
    assert_eq!(fx(S::Paused, S::Playing, Some(UiAction::Resume)), [E::Blur, E::RequestLock]);
    assert_eq!(fx(S::Paused, S::Playing, None), [E::Blur, E::RequestLock]);
    assert_eq!(fx(S::Paused, S::Title, Some(UiAction::Quit)), [E::DropSession, E::ResetLevel, E::RefreshSave, E::ExitLock]);
    assert_eq!(fx(S::Title, S::Options, None), [E::ExitLock]);
    assert_eq!(fx(S::Options, S::Title, None), [E::RefreshSave, E::ExitLock]);
    assert_eq!(fx(S::Paused, S::Options, None), [E::ExitLock]);
    assert_eq!(fx(S::Options, S::Paused, None), [E::ExitLock]);
    assert_eq!(fx(S::Options, S::Options, Some(UiAction::Options)), [E::ApplyOptions]);
    assert_eq!(fx(S::Playing, S::Playing, Some(UiAction::Lock)), [E::RequestLock]);
    assert!(fx(S::Title, S::Title, None).is_empty());
    assert!(fx(S::Dead, S::Dead, None).is_empty());
}

#[test]
fn every_level_change_resets_and_only_level_changes_do() {
    let actions = [
        None,
        Some(UiAction::NewGame),
        Some(UiAction::Continue),
        Some(UiAction::Resume),
        Some(UiAction::Quit),
        Some(UiAction::AnyKey),
        Some(UiAction::Lock),
        Some(UiAction::Options),
    ];
    for p in SCREENS {
        for n in SCREENS {
            for a in actions {
                let e = screen_change(p, n, a);
                let level_change = matches!(a, Some(UiAction::NewGame | UiAction::Continue | UiAction::Quit))
                    || (a == Some(UiAction::AnyKey) && (p == S::Dead || p == S::Summary));
                assert_eq!(e.contains(&E::ResetLevel), level_change, "{p:?}->{n:?} {a:?}");
                assert_eq!(e.contains(&E::Blur), p != n && (p == S::Playing || n == S::Playing), "{p:?}->{n:?} {a:?}");
                assert!(!(e.contains(&E::RequestLock) && e.contains(&E::ExitLock)));
            }
        }
    }
}

#[test]
fn lock_granted_effects() {
    assert_eq!(lock_granted(S::Playing), [E::Blur]);
    assert!(lock_granted(S::Dead).is_empty());
    assert!(lock_granted(S::Summary).is_empty());
    for s in [S::Title, S::Intro, S::Paused, S::Options] {
        assert_eq!(lock_granted(s), [E::ExitLock]);
    }
}

#[test]
fn loop_change_siren_only_while_playing() {
    for n in [S::Paused, S::Dead, S::Summary] {
        assert_eq!(loop_change(S::Playing, n), [E::MuteLoops]);
    }
    for p in [S::Paused, S::Intro, S::Title, S::Dead, S::Summary] {
        assert_eq!(loop_change(p, S::Playing), [E::ResumeLoops]);
    }
    for p in SCREENS {
        for n in SCREENS {
            let e = loop_change(p, n);
            if p == n || (p != S::Playing && n != S::Playing) {
                assert!(e.is_empty(), "{p:?}->{n:?}");
            } else {
                assert_eq!(e, [if n == S::Playing { E::ResumeLoops } else { E::MuteLoops }]);
            }
        }
    }
}

#[test]
fn dev_flags_parse_query() {
    let f = |e, s| DevFlags { enabled: e, sprites: s };
    assert_eq!(dev_flags(""), f(false, false));
    assert_eq!(dev_flags("?dev"), f(true, false));
    assert_eq!(dev_flags("?dev=1"), f(true, false));
    assert_eq!(dev_flags("?dev=sprites"), f(true, true));
    assert_eq!(dev_flags("?give=all&dev"), f(true, false));
    assert_eq!(dev_flags("?level=boss"), f(false, false));
}

fn player() -> Player {
    let l = default_loadout();
    Player {
        pos: Vec2::new(1.5, 1.5),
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
    }
}

#[test]
fn give_all_and_toggle_god() {
    let mut p = player();
    p.ammo = 3;
    p.current = WeaponId::Knife;
    give_all(&mut p);
    assert_eq!(p.weapons, [WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg, WeaponId::Hmg]);
    assert_eq!(p.ammo, AMMO_MAX);
    assert_eq!(AMMO_MAX, 99);
    assert_eq!(p.current, WeaponId::Knife);
    assert_eq!(default_loadout().weapons, [WeaponId::Knife, WeaponId::Pistol]);
    let mut p = player();
    assert!(!p.god);
    assert!(toggle_god(&mut p));
    assert!(p.god);
    assert!(!toggle_god(&mut p));
}

#[test]
fn entry_for_and_frame_smoothing() {
    assert_eq!(entry_for("?dev=sprites"), Entry::Sprites);
    assert_eq!(entry_for("?give=all&dev=sprites"), Entry::Sprites);
    for s in ["?dev", "?dev=1", "", "?level=boss"] {
        assert_eq!(entry_for(s), Entry::Game, "{s}");
    }
    assert_eq!(smooth_frame_ms(0.0, 20.0), 20.0);
    assert!((smooth_frame_ms(20.0, 10.0) - 19.0).abs() < 1e-10);
    assert_eq!(smooth_frame_ms(16.0, 16.0), 16.0);
}

#[test]
fn session_store_choice_and_dev_cheats() {
    assert!(!session_uses_memory_store(false, false, false));
    assert!(session_uses_memory_store(true, false, false));
    assert!(session_uses_memory_store(false, true, false));
    assert!(session_uses_memory_store(false, false, true));
    assert_eq!(dev_cheat("F1", true), Some(DevCheat::GiveAll));
    assert_eq!(dev_cheat("F2", true), Some(DevCheat::God));
    assert_eq!(dev_cheat("F3", true), Some(DevCheat::FrameTime));
    assert_eq!(dev_cheat("F4", true), Some(DevCheat::TacticsLog));
    for c in ["F1", "F2", "F3"] {
        assert_eq!(dev_cheat(c, false), None);
    }
    for c in ["F12", "KeyF", "Digit1", "Escape"] {
        assert_eq!(dev_cheat(c, true), None);
    }
}

#[test]
fn dev_loadout_and_levels_from_search() {
    let l = dev_loadout("?give=all").unwrap();
    assert_eq!(l.ammo, AMMO_MAX);
    assert_eq!(l.health, 100);
    assert_eq!(l.current, WeaponId::Pistol);
    assert_eq!(l.weapons.len(), 4);
    assert_eq!(dev_loadout("?give=some"), None);
    assert_eq!(dev_levels("?level=boss&give=all"), DevLevels::BossArena);
    assert_eq!(dev_levels("?level=1"), DevLevels::Campaign);
    assert_eq!(param(&query_params("?a=x%20y+z"), "a"), Some("x y z"));
}

#[test]
fn summary_format() {
    assert_eq!(format_time(0.0), "0:00");
    assert_eq!(format_time(75.4), "1:15");
    assert_eq!(format_time(59.99), "0:59");
    assert_eq!(format_time(3600.0), "60:00");
    assert_eq!(format_time(-5.0), "0:00");
    assert_eq!(format_time(f64::NAN), "0:00");
    assert_eq!(format_time(f64::INFINITY), "0:00");
    let rows = summary_rows(&Stats { kills: 3, enemies: 7, secrets: 1, secrets_total: 2 }, 75.4);
    let got: Vec<(&str, &str)> = rows.iter().map(|r| (r.label, r.value.as_str())).collect();
    assert_eq!(got, [("Time", "1:15"), ("Kills", "3/7"), ("Secrets", "1/2")]);
}

#[test]
fn death_screen_waits_for_the_death_camera() {
    let t0 = 100.0;
    let playing = || enter_screen(initial_ui(DEFAULT_OPTIONS, true, t0 - 5.0), S::Playing, t0 - 5.0);
    let ui = enter_from_play(playing(), S::Dead, t0);
    assert_eq!(ui.screen, S::Dead);
    assert!((ui.since - (t0 + DEATH_TEXT_SEC)).abs() < 1e-12);
    assert!(death_cam(ui.since - t0 + 1e-9).text_visible);
    assert!(!death_cam(ui.since - t0 - 0.01).text_visible);
    for t in [t0 + 0.1, t0 + ANY_KEY_GUARD_SEC + 0.01, t0 + DEATH_TEXT_SEC, t0 + DEATH_TEXT_SEC + ANY_KEY_GUARD_SEC - 0.01] {
        let k = ui_key(ui, "KeyW", false, t);
        assert_eq!((k.ui, k.action), (ui, None));
        let c = ui_pointer(ui, 160.0, 90.0, true, t);
        assert_eq!((c.ui, c.action), (ui, None));
    }
    let late = t0 + DEATH_TEXT_SEC + ANY_KEY_GUARD_SEC + 0.01;
    let k = ui_key(ui, "KeyW", false, late);
    assert_eq!((k.ui.screen, k.action), (S::Playing, Some(UiAction::AnyKey)));
    let c = ui_pointer(ui, 160.0, 90.0, true, late);
    assert_eq!((c.ui.screen, c.action), (S::Playing, Some(UiAction::AnyKey)));
    assert_eq!(enter_from_play(playing(), S::Paused, t0), enter_screen(playing(), S::Paused, t0));
    assert_eq!(enter_from_play(playing(), S::Summary, t0), enter_screen(playing(), S::Summary, t0));
}
