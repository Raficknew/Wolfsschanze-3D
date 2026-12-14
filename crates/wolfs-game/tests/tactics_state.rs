//! Port of tests/tactics/benchFixtures.test.ts: the requests of the saved fixtures in tools/tactics-server/fixtures
//! must come out byte for byte as the TypeScript game wrote them. Needs the running sim (create_world, can_see, flood).

use std::rc::Rc;

use wolfs_game::tactics::state::build_request;
use wolfs_sim::core::{Vec2, atan2};
use wolfs_sim::level::{data, parse_level};
use wolfs_sim::sim::ai::perception::can_see;
use wolfs_sim::sim::ai::tactics::squad_of;
use wolfs_sim::sim::{AiState, PlayerShot, World, create_world, default_loadout};

fn fixture(name: &str) -> String {
    let path = format!("{}/../../tools/tactics-server/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(path).expect("fixture exists")
}

/// TEST_LEVEL at tick 600. Guards: 0 at (5.5, 1.5), 1 at (16.5, 1.5), 2 at (14.5, 6.5).
fn test_level() -> World {
    let mut w = create_world(Rc::new(parse_level(data::test_level()).unwrap()), 1, &default_loadout());
    w.tick = 600;
    w
}

fn face(w: &mut World, i: usize, x: f64, y: f64) {
    let e = &mut w.enemies[i];
    e.angle = atan2(y - e.pos.y, x - e.pos.x);
}

fn pair(w: &mut World, a: usize, b: usize) {
    w.enemies[a].partner = Some(b);
    w.enemies[b].partner = Some(a);
}

#[test]
#[ignore = "needs sim"]
fn lone_chase_fixture() {
    let mut w = test_level();
    assert_eq!(w.enemies[0].pos, Vec2::new(5.5, 1.5));
    w.player.pos = Vec2::new(3.5, 2.5);
    w.enemies[0].state = AiState::Chase;
    w.enemies[0].health = 17;
    face(&mut w, 0, 3.5, 2.5);
    w.enemies[0].last_seen = Some(w.player.pos);
    assert!(can_see(&w, 0));
    let req = build_request(&w, squad_of(&w.enemies[0]));
    assert_eq!(req.state.members.len(), 1);
    assert_eq!(format!("{}\n", req.to_json_pretty()), fixture("lone-chase.json"));
}

#[test]
#[ignore = "needs sim"]
fn pair_heard_fixture() {
    let mut w = test_level();
    w.enemies[2].pos = Vec2::new(17.5, 2.5);
    pair(&mut w, 1, 2);
    w.player.pos = Vec2::new(3.5, 2.5);
    for (tick, heard) in [(400, true), (560, true), (575, true), (590, false), (595, true)] {
        w.player_shots.push(PlayerShot { tick, heard, weight: 1.0 });
    }
    for i in [1, 2] {
        w.enemies[i].state = AiState::Alerted;
        w.enemies[i].last_seen = Some(Vec2::new(3.5, 2.5));
        face(&mut w, i, 3.5, 2.5);
        assert!(!can_see(&w, i));
    }
    let req = build_request(&w, squad_of(&w.enemies[1]));
    assert_eq!(req.state.heard_shots_last_3s, 3);
    assert_eq!(req.state.partner_alive, Some(true));
    assert_eq!(format!("{}\n", req.to_json_pretty()), fixture("pair-heard.json"));
}

#[test]
#[ignore = "needs sim"]
fn pair_alarm_fixture() {
    let mut w = test_level();
    w.enemies[2].pos = Vec2::new(6.5, 2.5);
    pair(&mut w, 0, 2);
    w.enemies[2].state = AiState::Dead;
    w.enemies[2].health = 0;
    w.enemies[2].death_tick = 480;
    w.alarm.active = true;
    w.alarm.tick = 500;
    w.player.pos = Vec2::new(15.5, 2.5);
    w.enemies[0].state = AiState::Search;
    w.enemies[0].health = 13;
    w.enemies[0].last_seen = Some(Vec2::new(9.5, 2.5));
    face(&mut w, 0, 9.5, 2.5);
    assert!(!can_see(&w, 0));
    let req = build_request(&w, squad_of(&w.enemies[0]));
    assert_eq!(req.state.partner_alive, Some(false));
    assert!(req.state.alarm_switch_steps.is_some());
    assert_eq!(format!("{}\n", req.to_json_pretty()), fixture("pair-alarm.json"));
}
