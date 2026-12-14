//! Port of tests/sim/pickups.test.ts and tests/sim/weaponCycle.test.ts.
mod sim_support;
use sim_support::*;
use wolfs_sim::core::v2;
use wolfs_sim::level::{Facing, LevelObject, PickupKind};
use wolfs_sim::sim::pickups::update_pickups;
use wolfs_sim::sim::tuning::{AMMO_MAX, ENEMY_AMMO_DROP};
use wolfs_sim::sim::*;

const CORRIDOR: [&str; 3] = ["##########", "#........#", "##########"];

fn mkp(objects: Vec<LevelObject>, f: impl FnOnce(&mut Loadout)) -> World {
    let mut lo = default_loadout();
    f(&mut lo);
    mk_with(&CORRIDOR, 1.0, 1.0, objects, Facing::E, 1, &lo)
}

fn at(kind: PickupKind, dx: f64) -> LevelObject {
    pickup(kind, 1.5 + dx, 1.5)
}

fn run_ev(w: &mut World, cmd: &Command, n: usize) -> Vec<SimEvent> {
    let mut out = Vec::new();
    for _ in 0..n {
        step(w, cmd);
        out.extend(take_events(w));
    }
    out
}

fn pickup_events(ev: &[SimEvent]) -> Vec<SimEvent> {
    ev.iter().filter(|e| matches!(e, SimEvent::Pickup { .. })).cloned().collect()
}

#[test]
#[ignore = "needs ai"]
fn medkit_heals_and_caps() {
    let mut w = mkp(vec![at(PickupKind::Medkit, 0.0)], |l| l.health = 50);
    assert_eq!(pickup_events(&run_ev(&mut w, &idle(), 1)), vec![SimEvent::Pickup { kind: PickupKind::Medkit }]);
    assert_eq!(w.player.health, 75);
    assert!(w.pickups[0].taken);
    let mut capped = mkp(vec![at(PickupKind::Medkit, 0.0)], |l| l.health = 90);
    run_ev(&mut capped, &idle(), 1);
    assert_eq!(capped.player.health, 100);
}

#[test]
#[ignore = "needs ai"]
fn ration_heals_10() {
    let mut w = mkp(vec![at(PickupKind::Ration, 0.0)], |l| l.health = 50);
    run_ev(&mut w, &idle(), 1);
    assert_eq!(w.player.health, 60);
    let mut capped = mkp(vec![at(PickupKind::Ration, 0.0)], |l| l.health = 95);
    run_ev(&mut capped, &idle(), 1);
    assert_eq!(capped.player.health, 100);
}

#[test]
#[ignore = "needs ai"]
fn medkit_ignored_at_full_health() {
    let mut w = mkp(vec![at(PickupKind::Medkit, 0.0), at(PickupKind::Ration, 0.0)], |l| l.health = 100);
    assert!(pickup_events(&run_ev(&mut w, &idle(), 3)).is_empty());
    assert!(w.pickups.iter().all(|p| !p.taken));
    assert_eq!(w.player.health, 100);
}

#[test]
#[ignore = "needs ai"]
fn level_ammo_gives_8_capped() {
    let mut w = mkp(vec![at(PickupKind::Ammo, 0.0)], |l| l.ammo = 10);
    assert_eq!(pickup_events(&run_ev(&mut w, &idle(), 1)), vec![SimEvent::Pickup { kind: PickupKind::Ammo }]);
    assert_eq!(w.player.ammo, 18);
    let mut capped = mkp(vec![at(PickupKind::Ammo, 0.0)], |l| l.ammo = AMMO_MAX - 3);
    run_ev(&mut capped, &idle(), 1);
    assert_eq!(capped.player.ammo, AMMO_MAX);
}

#[test]
#[ignore = "needs ai"]
fn ammo_drop_uses_its_amount() {
    let mut w = mkp(vec![], |l| l.ammo = 10);
    w.pickups.push(Pickup { kind: PickupKind::Ammo, pos: v2(1.5, 1.5), taken: false, amount: Some(ENEMY_AMMO_DROP) });
    run_ev(&mut w, &idle(), 1);
    assert_eq!(w.player.ammo, 10 + ENEMY_AMMO_DROP);
    assert!(w.pickups[0].taken);
}

#[test]
#[ignore = "needs ai"]
fn ammo_ignored_at_max() {
    let mut w = mkp(vec![at(PickupKind::Ammo, 0.0)], |l| l.ammo = AMMO_MAX);
    assert!(pickup_events(&run_ev(&mut w, &idle(), 3)).is_empty());
    assert!(!w.pickups[0].taken);
    assert_eq!(w.player.ammo, AMMO_MAX);
}

#[test]
#[ignore = "needs ai"]
fn weapon_pickup_selects_weapon() {
    let mut w = mkp(vec![at(PickupKind::Lmg, 0.0)], |l| l.ammo = 5);
    assert_eq!(pickup_events(&run_ev(&mut w, &idle(), 1)), vec![SimEvent::Pickup { kind: PickupKind::Lmg }]);
    assert!(w.player.weapons.contains(&WeaponId::Lmg));
    assert_eq!(w.player.current, WeaponId::Lmg);
    assert_eq!(w.player.ammo, 15);
    let mut hmg = mkp(vec![at(PickupKind::Hmg, 0.0)], |l| l.ammo = AMMO_MAX - 4);
    run_ev(&mut hmg, &idle(), 1);
    assert_eq!(hmg.player.current, WeaponId::Hmg);
    assert_eq!(hmg.player.ammo, AMMO_MAX);
}

#[test]
#[ignore = "needs ai"]
fn new_weapon_selected_from_knife_after_dry_pool() {
    let mut w = mkp(vec![at(PickupKind::Hmg, 0.0)], |l| {
        l.ammo = 0;
        l.current = WeaponId::Knife;
    });
    run_ev(&mut w, &idle(), 1);
    assert_eq!(w.player.current, WeaponId::Hmg);
    assert_eq!(w.player.ammo, 10);
}

#[test]
#[ignore = "needs ai"]
fn weapon_pickup_drops_buffered_press() {
    let mut w = mkp(vec![at(PickupKind::Lmg, 0.0)], |_| {});
    w.player.fire_pending = true;
    w.player.cooldown = 0.2;
    run_ev(&mut w, &idle(), 1);
    assert_eq!(w.player.current, WeaponId::Lmg);
    assert!(!w.player.fire_pending);
}

#[test]
#[ignore = "needs ai"]
fn owned_weapon_gives_ammo_only() {
    let mut w = mkp(vec![at(PickupKind::Lmg, 0.0)], |l| {
        l.ammo = 20;
        l.weapons = vec![WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg];
        l.current = WeaponId::Pistol;
    });
    assert_eq!(pickup_events(&run_ev(&mut w, &idle(), 1)).len(), 1);
    assert_eq!(w.player.ammo, 30);
    assert_eq!(w.player.current, WeaponId::Pistol);
    assert_eq!(w.player.weapons, vec![WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg]);
}

#[test]
#[ignore = "needs ai"]
fn owned_weapon_not_taken_at_max() {
    let mut w = mkp(vec![at(PickupKind::Hmg, 0.0)], |l| {
        l.ammo = AMMO_MAX;
        l.weapons = vec![WeaponId::Knife, WeaponId::Pistol, WeaponId::Hmg];
        l.current = WeaponId::Pistol;
    });
    assert!(pickup_events(&run_ev(&mut w, &idle(), 3)).is_empty());
    assert!(!w.pickups[0].taken);
    assert_eq!(w.player.current, WeaponId::Pistol);
}

#[test]
#[ignore = "needs ai"]
fn new_weapon_taken_at_max() {
    let mut w = mkp(vec![at(PickupKind::Lmg, 0.0)], |l| l.ammo = AMMO_MAX);
    run_ev(&mut w, &idle(), 1);
    assert!(w.pickups[0].taken);
    assert_eq!(w.player.current, WeaponId::Lmg);
    assert_eq!(w.player.ammo, AMMO_MAX);
}

#[test]
#[ignore = "needs ai"]
fn weapons_stay_in_slot_order() {
    let mut w = mkp(vec![at(PickupKind::Hmg, 0.0), at(PickupKind::Lmg, 0.3)], |_| {});
    run_ev(&mut w, &idle(), 1);
    assert_eq!(w.player.weapons, vec![WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg, WeaponId::Hmg]);
}

#[test]
#[ignore = "needs ai"]
fn key_pickup_sets_key() {
    let mut w = mkp(vec![at(PickupKind::BrassKey, 0.0)], |_| {});
    assert_eq!(pickup_events(&run_ev(&mut w, &idle(), 1)), vec![SimEvent::Pickup { kind: PickupKind::BrassKey }]);
    assert_eq!(w.player.keys, Keys { brass: true, iron: false });
    let mut iron = mkp(vec![at(PickupKind::IronKey, 0.0)], |_| {});
    run_ev(&mut iron, &idle(), 1);
    assert_eq!(iron.player.keys, Keys { brass: false, iron: true });
}

#[test]
#[ignore = "needs ai"]
fn reaches_half_a_tile() {
    let mut w = mkp(vec![at(PickupKind::BrassKey, 0.5), at(PickupKind::IronKey, 0.55)], |_| {});
    run_ev(&mut w, &idle(), 1);
    assert_eq!(w.pickups.iter().map(|p| p.taken).collect::<Vec<_>>(), vec![true, false]);
}

#[test]
#[ignore = "needs ai"]
fn runs_after_movement() {
    let mut w = mkp(vec![at(PickupKind::Medkit, 0.53)], |l| l.health = 50);
    let ev = run_ev(&mut w, &forward(), 1);
    assert_eq!(pickup_events(&ev).len(), 1);
    assert_eq!(w.player.health, 75);
}

#[test]
#[ignore = "needs ai"]
fn pickup_taken_once() {
    let mut w = mkp(vec![at(PickupKind::Medkit, 0.0)], |l| l.health = 10);
    assert_eq!(pickup_events(&run_ev(&mut w, &idle(), 5)).len(), 1);
    assert_eq!(w.player.health, 35);
}

#[test]
#[ignore = "needs ai"]
fn no_pickups_while_dead() {
    let mut w = mkp(vec![at(PickupKind::Medkit, 0.0), at(PickupKind::BrassKey, 0.0)], |l| l.health = 50);
    w.status = Status::Dead;
    update_pickups(&mut w);
    run_ev(&mut w, &idle(), 1);
    assert!(w.pickups.iter().all(|p| !p.taken));
    assert!(w.events.is_empty());
    assert!(!w.player.keys.brass);
}

// ---- weapon cycle ----

const ALL: [WeaponId; 4] = [WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg, WeaponId::Hmg];

fn mkc(weapons: &[WeaponId], current: WeaponId, ammo: i32) -> World {
    let lo = Loadout { health: 100, ammo, weapons: weapons.to_vec(), current };
    mk_with(&["#####", "#...#", "#####"], 1.0, 1.0, vec![], Facing::E, 1, &lo)
}

fn cyc(d: i8) -> Command {
    Command { cycle: Some(d), ..idle() }
}

#[test]
#[ignore = "needs ai"]
fn cycle_next_wraps() {
    let mut w = mkc(&ALL, WeaponId::Knife, 20);
    let seen: Vec<_> = (0..4)
        .map(|_| {
            step(&mut w, &cyc(1));
            w.player.current
        })
        .collect();
    assert_eq!(seen, vec![WeaponId::Pistol, WeaponId::Lmg, WeaponId::Hmg, WeaponId::Knife]);
}

#[test]
#[ignore = "needs ai"]
fn cycle_prev_wraps() {
    let mut w = mkc(&ALL, WeaponId::Knife, 20);
    let seen: Vec<_> = (0..4)
        .map(|_| {
            step(&mut w, &cyc(-1));
            w.player.current
        })
        .collect();
    assert_eq!(seen, vec![WeaponId::Hmg, WeaponId::Lmg, WeaponId::Pistol, WeaponId::Knife]);
}

#[test]
#[ignore = "needs ai"]
fn cycle_skips_unowned() {
    let mut w = mkc(&[WeaponId::Knife, WeaponId::Pistol, WeaponId::Hmg], WeaponId::Pistol, 20);
    step(&mut w, &cyc(1));
    assert_eq!(w.player.current, WeaponId::Hmg);
    step(&mut w, &cyc(-1));
    assert_eq!(w.player.current, WeaponId::Pistol);
    step(&mut w, &cyc(-1));
    assert_eq!(w.player.current, WeaponId::Knife);
    step(&mut w, &cyc(-1));
    assert_eq!(w.player.current, WeaponId::Hmg);
}

#[test]
#[ignore = "needs ai"]
fn cycle_follows_slot_order() {
    let mut w = mkc(&[WeaponId::Hmg, WeaponId::Knife, WeaponId::Pistol], WeaponId::Knife, 20);
    step(&mut w, &cyc(1));
    assert_eq!(w.player.current, WeaponId::Pistol);
}

#[test]
#[ignore = "needs ai"]
fn cycle_single_weapon() {
    let mut w = mkc(&[WeaponId::Knife], WeaponId::Knife, 20);
    step(&mut w, &cyc(1));
    assert_eq!(w.player.current, WeaponId::Knife);
    step(&mut w, &cyc(-1));
    assert_eq!(w.player.current, WeaponId::Knife);
}

#[test]
#[ignore = "needs ai"]
fn select_wins_over_cycle() {
    let mut w = mkc(&ALL, WeaponId::Knife, 20);
    step(&mut w, &Command { select: Some(WeaponId::Hmg), cycle: Some(1), ..idle() });
    assert_eq!(w.player.current, WeaponId::Hmg);
}

#[test]
#[ignore = "needs ai"]
fn cycle_refuses_empty_firearm_like_select() {
    let mut by_select = mkc(&[WeaponId::Knife, WeaponId::Pistol], WeaponId::Knife, 0);
    step(&mut by_select, &Command { select: Some(WeaponId::Pistol), ..idle() });
    let mut by_cycle = mkc(&[WeaponId::Knife, WeaponId::Pistol], WeaponId::Knife, 0);
    step(&mut by_cycle, &cyc(1));
    assert_eq!(by_select.player.current, WeaponId::Knife);
    assert_eq!(by_cycle.player.current, by_select.player.current);
}

#[test]
#[ignore = "needs ai"]
fn cycle_switch_drops_buffered_press() {
    let mut w = mkc(&ALL, WeaponId::Pistol, 20);
    step(&mut w, &Command { fire: true, ..idle() });
    step(&mut w, &Command { fire_pressed: true, ..idle() });
    assert!(w.player.fire_pending);
    step(&mut w, &cyc(1));
    assert_eq!(w.player.current, WeaponId::Lmg);
    assert!(!w.player.fire_pending);
}
