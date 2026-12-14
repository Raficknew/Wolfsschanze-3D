//! Ports of tests/game/session.test.ts and tactics.test.ts (the host).

mod common;

use wolfs_game::save::{SaveData, load_save, write_save};
use wolfs_game::session::Session;
use wolfs_game::store::MemoryStore;
use wolfs_game::tactics::TacticsStatus;
use wolfs_game::tactics_host::{AdvisorPort, TacticsHost};
use wolfs_sim::level::*;
use wolfs_sim::sim::{Command, Loadout, SquadAdvice, Status, WeaponId, World, default_loadout};

// ---- Tactics host --------------------------------------------------------------------------------------------------

#[derive(Default)]
struct FakeAdvisor {
    advice: Vec<SquadAdvice>,
    enable: Vec<bool>,
    start_level: Vec<u32>,
    ticks: u32,
    takes: u32,
}

impl AdvisorPort for FakeAdvisor {
    fn status(&self) -> TacticsStatus {
        TacticsStatus::Off
    }
    fn enable(&mut self, on: bool) {
        self.enable.push(on);
    }
    fn start_level(&mut self, epoch: u32) {
        self.start_level.push(epoch);
    }
    fn tick(&mut self, _: &World) {
        self.ticks += 1;
    }
    fn take(&mut self, _: &World) -> Vec<SquadAdvice> {
        self.takes += 1;
        self.advice.clone()
    }
}

#[test]
fn level_change_starts_a_new_epoch_and_enable_is_called_only_on_change() {
    let mut host = TacticsHost::new(FakeAdvisor::default());
    host.level_changed();
    host.level_changed();
    host.level_changed();
    assert_eq!(host.advisor.start_level, [1, 2, 3]);
    let mut host = TacticsHost::new(FakeAdvisor::default());
    host.set_enabled(false);
    host.set_enabled(false);
    assert!(host.advisor.enable.is_empty());
    for on in [true, true, false, false, true] {
        host.set_enabled(on);
    }
    assert_eq!(host.advisor.enable, [true, false, true]);
}

#[test]
fn advice_is_attached_only_when_there_is_some_and_after_step_ticks() {
    let w = common::world();
    let cmd = Command { forward: 1, ..Command::default() };
    let mut none = TacticsHost::new(FakeAdvisor::default());
    assert_eq!(none.with_advice(cmd.clone(), &w), cmd);
    let advice = SquadAdvice { squad: 0, order: [f64::NAN, 1.0, f64::NAN, f64::NAN, f64::NAN, f64::NAN], aggression: Some([0.0, 1.0, 0.0]) };
    let mut some = TacticsHost::new(FakeAdvisor { advice: vec![advice.clone()], ..FakeAdvisor::default() });
    let got = some.with_advice(cmd.clone(), &w);
    assert_eq!(got.tactics.len(), 1);
    assert_eq!(got.forward, 1);
    some.after_step(&w);
    some.after_step(&w);
    assert_eq!(some.advisor.ticks, 2);
    assert_eq!(some.status(), TacticsStatus::Off);
}

// ---- Session -------------------------------------------------------------------------------------------------------

fn level_a() -> LevelSource {
    LevelSource {
        id: "a".into(),
        name: "A".into(),
        grid: vec!["######".into(), "#.P..#".into(), "#....#".into(), "######".into()],
        objects: vec![
            LevelObject::Enemy { kind: EnemyKind::Guard, x: 4.5, y: 2.5, facing: Facing::E, patrol: Vec::new() },
            LevelObject::Pickup { kind: PickupKind::BrassKey, x: 1.5, y: 1.5 },
        ],
        player: PlayerStart { x: 1.0, y: 1.0, facing: Facing::E },
    }
}

fn level_b() -> LevelSource {
    LevelSource {
        id: "b".into(),
        name: "B".into(),
        grid: vec!["#####".into(), "#...E".into(), "#####".into()],
        objects: Vec::new(),
        player: PlayerStart { x: 1.0, y: 1.0, facing: Facing::E },
    }
}

fn levels() -> Vec<LevelSource> {
    vec![level_a(), level_b()]
}

fn give() -> Loadout {
    Loadout { health: 100, ammo: 99, weapons: vec![WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg, WeaponId::Hmg], current: WeaponId::Pistol }
}

fn loadout_of(s: &Session) -> Loadout {
    let p = &s.world.player;
    Loadout { health: p.health, ammo: p.ammo, weapons: p.weapons.clone(), current: p.current }
}

#[test]
fn no_levels_is_an_error() {
    assert!(Session::new(Vec::new(), &mut MemoryStore::new(), None, 1, None).is_err());
}

#[test]
#[ignore = "needs sim"]
fn a_new_session_starts_the_first_level_and_saves() {
    let mut store = MemoryStore::new();
    let s = Session::new(levels(), &mut store, None, 1, None).unwrap();
    assert_eq!(s.level_index, 0);
    assert_eq!(s.world.level.source.id, "a");
    assert_eq!(s.start_loadout, default_loadout());
    assert_eq!(loadout_of(&s), default_loadout());
    assert_eq!(load_save(&store, 2), Some(SaveData { level_index: 0, loadout: default_loadout() }));
}

#[test]
#[ignore = "needs sim"]
fn boots_from_a_save_and_ignores_a_save_for_a_missing_level() {
    let from = SaveData { level_index: 1, loadout: Loadout { health: 40, ammo: 30, weapons: vec![WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg], current: WeaponId::Lmg } };
    let s = Session::new(levels(), &mut MemoryStore::new(), Some(&from), 1, None).unwrap();
    assert_eq!(s.level_index, 1);
    assert_eq!(s.world.level.source.id, "b");
    assert_eq!(s.start_loadout, from.loadout);
    assert_eq!(loadout_of(&s), from.loadout);
    let bad = SaveData { level_index: 5, loadout: give() };
    let s = Session::new(levels(), &mut MemoryStore::new(), Some(&bad), 1, None).unwrap();
    assert_eq!(s.level_index, 0);
    assert_eq!(s.start_loadout, default_loadout());
}

#[test]
#[ignore = "needs sim"]
fn restart_restores_the_start_loadout_and_reuses_the_parsed_level() {
    let mut s = Session::new(levels(), &mut MemoryStore::new(), None, 1, None).unwrap();
    let first = s.world.level.clone();
    let p = &mut s.world.player;
    p.health = 12;
    p.ammo = 0;
    p.weapons.push(WeaponId::Hmg);
    p.current = WeaponId::Knife;
    s.world.status = Status::Dead;
    s.restart_level();
    assert_eq!(s.world.status, Status::Playing);
    assert_eq!(loadout_of(&s), default_loadout());
    assert!(std::rc::Rc::ptr_eq(&s.world.level, &first));
}

#[test]
#[ignore = "needs sim"]
fn next_level_saves_and_carries_the_loadout_and_past_the_last_a_new_episode_starts() {
    let mut store = MemoryStore::new();
    let mut s = Session::new(levels(), &mut store, None, 1, None).unwrap();
    let first = s.world.level.clone();
    let p = &mut s.world.player;
    p.health = 64;
    p.ammo = 33;
    p.weapons.push(WeaponId::Lmg);
    p.current = WeaponId::Lmg;
    let carried = Loadout { health: 64, ammo: 33, weapons: vec![WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg], current: WeaponId::Lmg };
    s.next_level(&mut store);
    assert_eq!(s.level_index, 1);
    assert_eq!(load_save(&store, 2), Some(SaveData { level_index: 1, loadout: carried.clone() }));
    assert_eq!(s.start_loadout, carried);
    assert_eq!(s.level_time_sec(), 0.0);
    s.world.player.health = 5;
    s.restart_level();
    assert_eq!(loadout_of(&s), carried);
    s.next_level(&mut store);
    assert_eq!(s.level_index, 0);
    assert!(std::rc::Rc::ptr_eq(&s.world.level, &first));
    assert_eq!(loadout_of(&s), default_loadout());
    assert_eq!(load_save(&store, 2), None);
    s.restart_level();
    assert_eq!(load_save(&store, 2), None);
}

#[test]
#[ignore = "needs sim"]
fn a_single_level_campaign_wraps_onto_itself() {
    let mut store = MemoryStore::new();
    write_save(&mut store, &SaveData { level_index: 0, loadout: give() });
    let from = load_save(&store, 1);
    let mut s = Session::new(vec![level_a()], &mut store, from.as_ref(), 1, None).unwrap();
    let level = s.world.level.clone();
    s.next_level(&mut store);
    assert_eq!(s.level_index, 0);
    assert!(std::rc::Rc::ptr_eq(&s.world.level, &level));
    assert_eq!(loadout_of(&s), default_loadout());
    assert_eq!(load_save(&store, 1), None);
}

#[test]
#[ignore = "needs sim"]
fn a_dev_loadout_replaces_the_start_loadout_of_the_first_level_and_every_restart() {
    let mut store = MemoryStore::new();
    let mut s = Session::new(levels(), &mut store, None, 1, Some(give())).unwrap();
    assert_eq!(loadout_of(&s), give());
    s.world.player.ammo = 1;
    s.next_level(&mut store);
    assert_eq!(loadout_of(&s).ammo, 1);
    s.restart_level();
    assert_eq!(loadout_of(&s), give());
    s.next_level(&mut store);
    assert_eq!(loadout_of(&s), give());
}
