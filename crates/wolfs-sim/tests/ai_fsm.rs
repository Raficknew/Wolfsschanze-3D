//! Port of tests/sim/ai/fsm.test.ts.
mod ai_support;

use std::collections::BTreeSet;
use std::rc::Rc;

use ai_support::*;
use wolfs_sim::core::{Rng, Vec2, js_round};
use wolfs_sim::level::{BossId, EnemyKind, Facing, LevelObject, Tile, parse_level};
use wolfs_sim::sim::ai::perception::line_of_sight;
use wolfs_sim::sim::hash::hash_world;
use wolfs_sim::sim::tuning::*;
use wolfs_sim::sim::{
    ActorKind, AiState, Command, DoorState, SimEvent, World, create_world, default_loadout, step, take_events,
};

const HALL: [&str; 5] = ["############", "#..........#", "#..........#", "#..........#", "############"];

fn mkf(grid: &[&str], objects: Vec<LevelObject>, player: (f64, f64), seed: u32) -> World {
    world_with(grid, objects, (player.0, player.1, Facing::E), seed, &default_loadout())
}

fn run(w: &mut World, n: usize) -> Vec<SimEvent> {
    let mut out = Vec::new();
    for _ in 0..n {
        step(w, &Command::default());
        out.extend(take_events(w));
    }
    out
}

fn alerts(ev: &[SimEvent]) -> Vec<SimEvent> {
    ev.iter().filter(|e| matches!(e, SimEvent::Alert { .. })).cloned().collect()
}

fn until_state(w: &mut World, s: AiState) {
    for _ in 0..1200 {
        if w.enemies[0].state == s {
            break;
        }
        run(w, 1);
    }
    assert_eq!(w.enemies[0].state, s);
}

fn dist(p: Vec2, q: Vec2) -> f64 {
    (p.x - q.x).hypot(p.y - q.y)
}

fn g(x: f64, y: f64, f: Facing) -> LevelObject {
    guard(x, y, f)
}

fn gp(x: f64, y: f64, f: Facing, wps: &[(f64, f64)]) -> LevelObject {
    patrol(EnemyKind::Guard, x, y, f, wps)
}

#[test]
#[ignore = "needs sim-core/levels"]
fn patrol_loops_waypoints() {
    let grid = ["##########", "#........#", "#........#", "##########", "#.########", "##########"];
    let mut w = mkf(&grid, vec![gp(2.5, 1.5, Facing::E, &[(7.2, 1.9), (7.5, 2.5), (2.5, 2.5)])], (1.0, 4.0), 3);
    assert_eq!(w.enemies[0].state, AiState::Patrol);
    assert_eq!(w.enemies[0].patrol, vec![v(7.5, 1.5), v(7.5, 2.5), v(2.5, 2.5)]);
    let mut visits: Vec<usize> = Vec::new();
    for _ in 0..60 * 30 {
        step(&mut w, &Command::default());
        let e = &w.enemies[0];
        if let Some(at) = e.patrol.iter().position(|p| dist(*p, e.pos) < 1e-6)
            && visits.last() != Some(&at)
        {
            visits.push(at);
        }
    }
    assert_eq!(&visits[..7], &[0, 1, 2, 0, 1, 2, 0]);
    assert_eq!(w.enemies[0].state, AiState::Patrol);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn alert_propagates_to_partner() {
    let mut w = mkf(&HALL, vec![g(6.5, 2.5, Facing::W), g(7.5, 2.5, Facing::E), g(10.5, 1.5, Facing::E)], (1.0, 2.0), 3);
    assert_eq!(w.enemies[0].partner, Some(1));
    assert_eq!(w.enemies[1].partner, Some(0));
    assert_eq!(w.enemies[2].partner, None);
    let ev = run(&mut w, 1);
    assert_eq!(w.enemies[0].state, AiState::Alerted);
    assert_eq!(w.enemies[1].state, AiState::Alerted);
    assert_eq!(w.enemies[2].state, AiState::Stand);
    assert_eq!(alerts(&ev), vec![SimEvent::Alert { enemy: 0 }, SimEvent::Alert { enemy: 1 }]);
    assert_eq!(w.enemies[1].last_seen, Some(w.player.pos));
    for e in &w.enemies[..2] {
        assert!(e.reaction >= REACTION.0 && e.reaction < REACTION.1);
    }
    assert_ne!(w.enemies[0].reaction, w.enemies[1].reaction);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn reaction_delay_before_chase() {
    let mut w = mkf(&HALL, vec![g(9.5, 2.5, Facing::W)], (1.0, 2.0), 3);
    let ev = run(&mut w, 1);
    assert_eq!(alerts(&ev), vec![SimEvent::Alert { enemy: 0 }]);
    assert_eq!(w.enemies[0].state, AiState::Alerted);
    let start = w.enemies[0].pos;
    let mut ticks = 1;
    while w.enemies[0].state == AiState::Alerted && ticks < 200 {
        run(&mut w, 1);
        ticks += 1;
        if w.enemies[0].state == AiState::Alerted {
            assert_eq!(w.enemies[0].pos, start);
        }
    }
    assert!(matches!(w.enemies[0].state, AiState::Chase | AiState::Attack));
    let secs = f64::from(ticks) / 60.0;
    assert!(secs >= w.enemies[0].reaction && secs <= w.enemies[0].reaction + 3.0 / 60.0);
    assert!(alerts(&run(&mut w, 30)).is_empty());
    assert_ne!(w.enemies[0].state, AiState::Alerted);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn pairs_partners_greedily_boss_never() {
    let grid = ["############", "#..........#", "#..........#", "#..........#", "#..........#", "############"];
    let w = mkf(
        &grid,
        vec![
            g(2.5, 1.5, Facing::E),
            g(4.5, 1.5, Facing::E),
            g(5.5, 1.5, Facing::E),
            enemy(EnemyKind::Dog, 7.5, 1.5, Facing::E),
            boss(9.5, 4.5, Facing::W, (1, 1, 10, 4)),
            enemy(EnemyKind::Soldier, 9.5, 3.5, Facing::E),
        ],
        (1.0, 2.0),
        3,
    );
    let partners: Vec<Option<usize>> = w.enemies.iter().map(|e| e.partner).collect();
    assert_eq!(partners, vec![Some(1), Some(0), Some(3), Some(2), None, None]);
    assert_eq!(w.enemies[4].boss_id, Some(BossId::Ratzenhuber));
    assert_eq!(w.enemies[0].boss_id, None);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn chase_holds_within_chase_hold_dist() {
    let mut w = mkf(&HALL, vec![g(9.5, 2.5, Facing::W)], (1.0, 2.0), 3);
    for _ in 0..60 * 6 + 30 {
        run(&mut w, 1);
        assert!(dist(w.enemies[0].pos, w.player.pos) > CHASE_HOLD_DIST - enemy_speed(ActorKind::Guard) / 60.0 - 1e-9);
    }
    assert!(dist(w.enemies[0].pos, w.player.pos) <= ENEMY_ATTACK_RANGE);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn repaths_at_most_every_repath_interval() {
    let row = format!("#{}#", ".".repeat(28));
    let edge = "#".repeat(30);
    let grid = [edge.as_str(), row.as_str(), row.as_str(), row.as_str(), edge.as_str()];
    let mut w = mkf(&grid, vec![g(18.5, 2.5, Facing::W)], (1.0, 2.0), 3);
    until_state(&mut w, AiState::Chase);
    let mut changes: Vec<i64> = Vec::new();
    let mut path = w.enemies[0].path.clone();
    for i in 0..240 {
        w.player.pos = v(1.5 + f64::from(i % 2) * 0.01, 1.5 + f64::from(i % 3));
        run(&mut w, 1);
        let now = &w.enemies[0].path;
        // TS compares array identity; a shifted path is a suffix of the old one, a new plan is not.
        if !path.ends_with(now) {
            changes.push(w.tick);
        }
        path = now.clone();
    }
    assert!(changes.len() > 3);
    for k in 1..changes.len() {
        assert!(changes[k] - changes[k - 1] >= js_round(REPATH_INTERVAL * 60.0) as i64);
    }
}

const POCKET_HALL: [&str; 7] =
    ["############", "#..........#", "#..........#", "#..........#", "############", "#.##########", "############"];

#[test]
#[ignore = "needs sim-core/levels"]
fn loses_the_player_searches_then_stands() {
    let mut w = mkf(&POCKET_HALL, vec![g(9.5, 2.5, Facing::W)], (1.0, 2.0), 3);
    until_state(&mut w, AiState::Chase);
    run(&mut w, 10);
    let seen = w.player.pos;
    w.player.pos = v(1.5, 5.5);
    let mut ticks = 0;
    while matches!(w.enemies[0].state, AiState::Chase | AiState::Attack) && ticks < 600 {
        run(&mut w, 1);
        ticks += 1;
    }
    assert_eq!(w.enemies[0].state, AiState::Search);
    assert_eq!(tile_of(w.enemies[0].pos), tile_of(seen));
    let at = w.enemies[0].pos;
    let mut angles = BTreeSet::new();
    let mut search_ticks = 0;
    while w.enemies[0].state == AiState::Search && search_ticks < 600 {
        run(&mut w, 1);
        angles.insert(js_round(w.enemies[0].angle * 10.0) as i64);
        search_ticks += 1;
    }
    assert_eq!(w.enemies[0].state, AiState::Stand);
    let secs = f64::from(search_ticks) / 60.0;
    assert!((SEARCH_TIME..=SEARCH_TIME + 3.0 / 60.0).contains(&secs));
    assert!(angles.len() > 20);
    assert_eq!(w.enemies[0].pos, at);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn a_searcher_that_sees_the_player_chases_without_a_new_alert() {
    let mut w = mkf(&POCKET_HALL, vec![g(9.5, 2.5, Facing::W)], (1.0, 2.0), 3);
    until_state(&mut w, AiState::Chase);
    w.player.pos = v(1.5, 5.5);
    until_state(&mut w, AiState::Search);
    w.player.pos = v(6.5, 2.5);
    let mut ev = Vec::new();
    let mut n = 0;
    while w.enemies[0].state == AiState::Search && n < 300 {
        ev.extend(run(&mut w, 1));
        n += 1;
    }
    assert_eq!(w.enemies[0].state, AiState::Chase);
    assert!(alerts(&ev).is_empty());
}

#[test]
#[ignore = "needs sim-core/levels"]
fn opens_an_unlocked_door_and_waits() {
    let grid = ["##########", "#...#....#", "#...D....#", "#...#....#", "##########", "#.########", "##########"];
    let mut w = mkf(&grid, vec![gp(2.5, 2.5, Facing::E, &[(7.5, 2.5)])], (1.0, 5.0), 3);
    let mut ev = Vec::new();
    for _ in 0..440 {
        ev.extend(run(&mut w, 1));
        let e = &w.enemies[0];
        if e.pos.x + ENEMY_RADIUS > 4.0 && e.pos.x - ENEMY_RADIUS < 5.0 {
            assert!(w.doors[0].open >= DOOR_PASSABLE_OPEN);
        }
    }
    let opened: Vec<SimEvent> = ev.into_iter().filter(|x| matches!(x, SimEvent::Door { open: true, .. })).collect();
    assert_eq!(opened, vec![SimEvent::Door { x: 4, y: 2, open: true }]);
    assert_eq!(w.enemies[0].pos, v(7.5, 2.5));
    assert!(matches!(w.doors[0].state, DoorState::Open | DoorState::Closing | DoorState::Closed));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn never_walks_through_a_locked_door() {
    let grid = ["##########", "#...#....#", "#...B....#", "#...#....#", "##########", "#.########", "##########"];
    let mut w = mkf(&grid, vec![gp(2.5, 2.5, Facing::E, &[(7.5, 2.5)])], (1.0, 5.0), 3);
    let ev = run(&mut w, 600);
    assert!(!ev.iter().any(|x| matches!(x, SimEvent::Door { .. })));
    assert!(w.enemies[0].pos.x < 4.0);
    assert_eq!(w.doors[0].state, DoorState::Closed);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn is_deterministic_with_enemies_chasing() {
    let objects = vec![
        g(5.5, 1.5, Facing::W),
        enemy(EnemyKind::Soldier, 5.5, 3.5, Facing::W),
        patrol(EnemyKind::Dog, 11.5, 2.5, Facing::W, &[(9.5, 1.5), (9.5, 3.5)]),
    ];
    let src = source(
        &["##############", "#......#.....#", "#......D.....#", "#......#.....#", "##############"],
        objects,
        (1.0, 2.0, Facing::E),
    );
    let mut r = Rng::new(99);
    let mut cmds = Vec::new();
    for _ in 0..900 {
        let mut pick = || ((r.next() * 3.0).floor() - 1.0) as i8;
        let forward = pick();
        let strafe = pick();
        let turn = (r.next() - 0.5) * 0.2;
        let use_ = r.next() < 0.05;
        cmds.push(Command { forward, strafe, turn, use_, ..Command::default() });
    }
    let sim = || {
        let mut w = create_world(Rc::new(parse_level(src.clone()).unwrap()), 5, &default_loadout());
        let mut states = BTreeSet::new();
        for c in &cmds {
            step(&mut w, c);
            take_events(&mut w);
            for e in &w.enemies {
                states.insert(format!("{:?}", e.state));
            }
        }
        (hash_world(&w), states)
    };
    let a = sim();
    let b = sim();
    assert_eq!(a.0, b.0);
    assert!(a.1.contains("Chase"));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn two_chasers_in_a_one_tile_corridor_neither_overlap_nor_deadlock() {
    let grid = ["##################", "#...#########....#", "#................#", "#...#########....#", "##################"];
    let mut w = mkf(&grid, vec![g(13.5, 1.5, Facing::S), g(13.5, 3.5, Facing::N)], (1.0, 2.0), 3);
    let p = w.player.pos;
    for e in &mut w.enemies {
        e.state = AiState::Chase;
        e.last_seen = Some(p);
    }
    let mut reached = -1;
    for i in 0..60 * 15 {
        run(&mut w, 1);
        let (a, b) = (w.enemies[0].pos, w.enemies[1].pos);
        assert!(dist(a, b) >= 2.0 * ENEMY_RADIUS - 1e-9);
        for e in [a, b] {
            assert!(dist(e, w.player.pos) >= ENEMY_RADIUS + PLAYER_RADIUS - 1e-9);
        }
        let front = dist(a, w.player.pos).min(dist(b, w.player.pos));
        if reached < 0 && front <= CHASE_HOLD_DIST + 0.05 {
            reached = i;
        }
    }
    assert!(reached > 0 && reached < 60 * 12);
    let back = dist(w.enemies[0].pos, w.player.pos).max(dist(w.enemies[1].pos, w.player.pos));
    assert!(back < CHASE_HOLD_DIST + 1.5);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn walk_distance_and_moved_flag() {
    let mut w = mkf(&HALL, vec![g(9.5, 2.5, Facing::W)], (1.0, 2.0), 3);
    assert_eq!(w.enemies[0].walk, 0.0);
    assert!(!w.enemies[0].moved);
    until_state(&mut w, AiState::Chase);
    run(&mut w, 30);
    assert!(w.enemies[0].moved);
    assert!((w.enemies[0].walk - (9.5 - w.enemies[0].pos.x)).abs() < 1e-6);
}

const LOCKED: [&str; 5] = ["############", "#....B.....#", "############", "#.##########", "############"];

fn closing_soon(w: &mut World) {
    let d = &mut w.doors[0];
    d.state = DoorState::Open;
    d.open = 1.0;
    d.timer = 0.5;
}

#[test]
#[ignore = "needs sim-core/levels"]
fn chase_through_a_locked_door_that_closes_searches() {
    let mut w = mkf(&LOCKED, vec![g(1.5, 1.5, Facing::E)], (1.0, 3.0), 3);
    closing_soon(&mut w);
    w.enemies[0].state = AiState::Chase;
    w.enemies[0].last_seen = Some(v(9.5, 1.5));
    let mut states = BTreeSet::new();
    for _ in 0..60 * 20 {
        run(&mut w, 1);
        states.insert(format!("{:?}", w.enemies[0].state));
        assert!(w.enemies[0].pos.x + ENEMY_RADIUS <= 5.0);
    }
    assert_eq!(w.doors[0].state, DoorState::Closed);
    assert!(states.contains("Search"));
    assert_ne!(w.enemies[0].state, AiState::Chase);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn patrol_through_a_locked_door_that_closes_moves_on() {
    let mut w = mkf(&LOCKED, vec![gp(2.5, 1.5, Facing::E, &[(9.5, 1.5), (1.5, 1.5)])], (1.0, 3.0), 3);
    closing_soon(&mut w);
    run(&mut w, 60 * 20);
    assert_eq!(w.doors[0].state, DoorState::Closed);
    assert_eq!(w.enemies[0].pos, v(1.5, 1.5));
    assert_eq!(w.enemies[0].state, AiState::Patrol);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn a_pushwall_coming_to_rest_on_the_path_is_walked_round() {
    let grid = ["##########", "#........#", "#.######.#", "#........#", "##########", "#.########", "##########"];
    let mut w = mkf(&grid, vec![gp(1.5, 1.5, Facing::E, &[(8.5, 1.5)])], (1.0, 5.0), 3);
    run(&mut w, 1);
    assert!(w.enemies[0].path.contains(&v(5.5, 1.5)));
    w.grid.set_tile(5, 1, Tile::Pushwall);
    run(&mut w, 60 * 15);
    assert_eq!(w.enemies[0].pos, v(8.5, 1.5));
}

#[test]
#[ignore = "needs sim-core/levels"]
fn an_old_jam_does_not_freeze_a_patrol() {
    let grid = ["############", "#..........#", "############", "#.##########", "############"];
    let mut w = mkf(&grid, vec![g(5.5, 1.5, Facing::E), g(2.5, 1.5, Facing::E)], (1.0, 3.0), 3);
    w.enemies[1].state = AiState::Chase;
    w.enemies[1].last_seen = Some(v(9.5, 1.5));
    run(&mut w, 60 * 9);
    assert_eq!(w.enemies[1].state, AiState::Stand);
    assert_eq!(w.enemies[1].blocked_by, None);
    let b = &mut w.enemies[0];
    b.state = AiState::Patrol;
    b.patrol = vec![v(1.5, 1.5), v(9.5, 1.5)];
    b.patrol_idx = 0;
    b.path.clear();
    let mut farthest = w.enemies[0].pos.x;
    for _ in 0..60 * 30 {
        run(&mut w, 1);
        farthest = farthest.max(w.enemies[0].pos.x);
    }
    assert_eq!(farthest, 9.5);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn alerted_enemy_keeps_facing_the_player() {
    let mut w = mkf(&HALL, vec![g(9.5, 2.5, Facing::W)], (1.0, 2.0), 3);
    run(&mut w, 1);
    assert_eq!(w.enemies[0].state, AiState::Alerted);
    let spots = [v(2.5, 1.5), v(3.5, 3.5), v(5.5, 1.5)];
    let mut i = 0;
    while w.enemies[0].state == AiState::Alerted && i < 20 {
        w.player.pos = spots[i % spots.len()];
        run(&mut w, 1);
        let e = &w.enemies[0];
        if e.state == AiState::Alerted {
            let want = (w.player.pos.y - e.pos.y).atan2(w.player.pos.x - e.pos.x);
            assert!((e.angle - want).abs() < 1e-12);
        }
        i += 1;
    }
}

const ROOMS: [&str; 7] = [
    "####################",
    "#...############...#",
    "#..................#",
    "#...############...#",
    "####################",
    "#.##################",
    "####################",
];

fn room_patrols() -> World {
    mkf(
        &ROOMS,
        vec![gp(2.5, 1.5, Facing::E, &[(17.5, 1.5), (2.5, 1.5)]), gp(17.5, 3.5, Facing::W, &[(2.5, 3.5), (17.5, 3.5)])],
        (1.0, 5.0),
        3,
    )
}

fn run_patrols(w: &mut World, ticks: usize, mut on_tick: impl FnMut(&World, usize)) {
    for i in 0..ticks {
        run(w, 1);
        assert!(dist(w.enemies[0].pos, w.enemies[1].pos) >= 2.0 * ENEMY_RADIUS - 1e-6);
        for e in &w.enemies[..2] {
            assert_eq!(e.state, AiState::Patrol);
            assert_eq!(e.give_way, 0.0);
        }
        on_tick(w, i);
    }
}

#[test]
#[ignore = "needs sim-core/levels"]
fn head_on_patrols_the_higher_id_turns_round() {
    let mut w = room_patrols();
    assert_eq!(w.enemies[0].patrol_dir, 1);
    assert_eq!(w.enemies[1].patrol_dir, 1);
    let mut reached = [BTreeSet::new(), BTreeSet::new()];
    let mut turned = false;
    run_patrols(&mut w, 60 * 40, |w, _| {
        for (k, e) in w.enemies[..2].iter().enumerate() {
            for (j, p) in e.patrol.iter().enumerate() {
                if dist(e.pos, *p) < 1e-6 {
                    reached[k].insert(j);
                }
            }
        }
        if w.enemies[1].patrol_dir == -1 {
            turned = true;
        }
    });
    assert!(reached[0].len() >= 2 && reached[1].len() >= 2);
    assert!(turned);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn head_on_corridor_patrols_are_deterministic() {
    let sim = || {
        let mut w = room_patrols();
        run(&mut w, 60 * 40);
        hash_world(&w)
    };
    assert_eq!(sim(), sim());
}

#[test]
#[ignore = "needs sim-core/levels"]
fn patrols_in_a_closed_corridor_never_deadlock() {
    let grid = ["################", "#..............#", "################", "#.##############", "################"];
    let mut w = mkf(
        &grid,
        vec![gp(1.5, 1.5, Facing::E, &[(14.5, 1.5), (1.5, 1.5)]), gp(14.5, 1.5, Facing::W, &[(1.5, 1.5), (14.5, 1.5)])],
        (1.0, 3.0),
        3,
    );
    let mut walked: Vec<f64> = w.enemies.iter().map(|e| e.walk).collect();
    run_patrols(&mut w, 60 * 40, |w, i| {
        if (i + 1) % (60 * 5) != 0 {
            return;
        }
        for (k, e) in w.enemies.iter().enumerate() {
            assert!(e.walk - walked[k] > 2.0);
            walked[k] = e.walk;
        }
    });
}

#[test]
#[ignore = "needs sim-core/levels"]
fn three_crossing_patrols_never_stand_still_long() {
    let mut w = mkf(
        &ROOMS,
        vec![
            gp(5.5, 2.5, Facing::E, &[(17.5, 2.5), (1.5, 2.5)]),
            gp(14.5, 2.5, Facing::W, &[(2.5, 3.5), (17.5, 3.5)]),
            gp(9.5, 2.5, Facing::E, &[(17.5, 1.5), (2.5, 1.5)]),
        ],
        (1.0, 5.0),
        3,
    );
    let mut still = [0usize; 3];
    let mut longest = 0;
    for _ in 0..60 * 120 {
        run(&mut w, 1);
        for (k, e) in w.enemies.iter().enumerate() {
            assert_eq!(e.state, AiState::Patrol);
            still[k] = if e.moved { 0 } else { still[k] + 1 };
            longest = longest.max(still[k]);
        }
    }
    assert!(longest <= 60 * 3);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn patrols_knotted_at_a_room_mouth_get_moving_again() {
    let mut w = mkf(
        &ROOMS,
        vec![gp(1.5, 2.5, Facing::E, &[(17.5, 2.5), (1.5, 2.5)]), gp(17.5, 3.5, Facing::W, &[(2.5, 3.5), (17.5, 3.5)])],
        (1.0, 5.0),
        3,
    );
    {
        let lo = &mut w.enemies[0];
        lo.pos = v(16.81, 2.5);
        lo.patrol_dir = -1;
        lo.patrol_idx = 0;
        lo.path = vec![v(17.5, 2.5)];
        lo.blocked = 0.3;
        lo.blocked_by = Some(1);
        lo.repath = 0.2;
    }
    {
        let hi = &mut w.enemies[1];
        hi.pos = v(17.05, 3.05);
        hi.patrol_dir = -1;
        hi.patrol_idx = 0;
        hi.path = vec![v(16.5, 2.5)];
        let mut x = 15.5;
        while x > 3.0 {
            hi.path.push(v(x, 2.5));
            x -= 1.0;
        }
        hi.path.push(v(2.5, 3.5));
        hi.blocked = 0.72;
        hi.blocked_by = Some(0);
    }
    assert!(dist(w.enemies[0].pos, w.enemies[1].pos) >= 2.0 * ENEMY_RADIUS);
    let start: Vec<Vec2> = w.enemies.iter().map(|e| e.pos).collect();
    let mut freed_at = [-1i32; 2];
    let mut still = [0usize; 2];
    let mut longest = 0;
    for i in 0..60 * 60 {
        run(&mut w, 1);
        assert!(dist(w.enemies[0].pos, w.enemies[1].pos) >= 2.0 * ENEMY_RADIUS - 1e-6);
        for (k, e) in w.enemies.iter().enumerate() {
            assert_eq!(e.state, AiState::Patrol);
            if freed_at[k] < 0 && dist(e.pos, start[k]) > 0.05 {
                freed_at[k] = i;
            }
            still[k] = if e.moved { 0 } else { still[k] + 1 };
            longest = longest.max(still[k]);
        }
    }
    for t in freed_at {
        assert!((0..=120).contains(&t));
    }
    assert!(longest <= 60 * 3);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn dropping_the_path_at_a_closed_locked_door_clears_the_jam() {
    let mut w = mkf(&LOCKED, vec![gp(4.5, 1.5, Facing::E, &[(9.5, 1.5)]), g(1.5, 1.5, Facing::W)], (1.0, 3.0), 3);
    {
        let d = &mut w.doors[0];
        d.state = DoorState::Open;
        d.open = 1.0;
        d.timer = 3.0;
    }
    run(&mut w, 1);
    assert_eq!(w.enemies[0].path[0], v(5.5, 1.5));
    {
        let d = &mut w.doors[0];
        d.state = DoorState::Closed;
        d.open = 0.0;
        d.timer = 0.0;
    }
    w.enemies[0].blocked = 0.5;
    w.enemies[0].blocked_by = Some(1);
    run(&mut w, 1);
    assert!(w.enemies[0].path.is_empty());
    assert_eq!(w.enemies[0].blocked, 0.0);
    assert_eq!(w.enemies[0].blocked_by, None);
}

#[test]
#[ignore = "needs sim-core/levels"]
fn an_alerted_enemy_turns_only_with_line_of_sight() {
    let grid = ["############", "#..........#", "#..........#", "#....##....#", "#..........#", "############"];
    let mut w = mkf(&grid, vec![g(9.5, 1.5, Facing::W)], (1.0, 1.0), 3);
    run(&mut w, 1);
    assert_eq!(w.enemies[0].state, AiState::Alerted);
    let angle0 = w.enemies[0].angle;
    let seen0 = w.enemies[0].last_seen;
    let hidden = v(4.5, 4.5);
    assert!(!line_of_sight(&w, w.enemies[0].pos, hidden));
    w.player.pos = hidden;
    for _ in 0..3 {
        run(&mut w, 1);
        assert_eq!(w.enemies[0].state, AiState::Alerted);
        assert_eq!(w.enemies[0].angle, angle0);
        assert_eq!(w.enemies[0].last_seen, seen0);
    }
    let visible = v(3.5, 2.5);
    assert!(line_of_sight(&w, w.enemies[0].pos, visible));
    w.player.pos = visible;
    run(&mut w, 1);
    let e = &w.enemies[0];
    assert_eq!(e.state, AiState::Alerted);
    assert!((e.angle - (visible.y - e.pos.y).atan2(visible.x - e.pos.x)).abs() < 1e-12);
    assert_eq!(e.last_seen, Some(visible));
}
