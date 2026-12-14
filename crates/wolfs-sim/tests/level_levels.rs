//! Port of tests/level/levels.test.ts, testLevel.test.ts and bossArena.test.ts.

mod level_common;

use std::rc::Rc;

use level_common::parse;
use wolfs_sim::core::{cos, hypot, sin};
use wolfs_sim::level::data::{boss_arena_level, campaign, level_1, test_level};
use wolfs_sim::level::validate::validate_level;
use wolfs_sim::level::{
    BossId, Facing, LevelObject, LightColor, LightMode, ParsedLevel, PickupKind, Tile,
};

#[test]
fn all_levels_validate_with_no_issues() {
    let mut all = vec![test_level(), boss_arena_level(), level_1()];
    all.extend(campaign());
    for l in all {
        let id = l.id.clone();
        assert_eq!((id.clone(), validate_level(&parse(l))), (id, vec![]));
    }
}

#[test]
fn the_campaign_is_level_1_alone() {
    assert_eq!(campaign(), vec![level_1()]);
    assert!(!campaign().contains(&test_level()));
    assert!(!campaign().contains(&boss_arena_level()));
}

#[test]
fn every_test_level_door_is_framed() {
    let level = parse(test_level());
    let solid = |x: i32, y: i32| -> bool {
        if !level.in_grid(x, y) {
            return false;
        }
        let t = level.tile(x, y);
        t != Tile::Empty && !t.is_door()
    };
    let mut doors = 0;
    for y in 0..level.height {
        for x in 0..level.width {
            if !level.tile(x, y).is_door() {
                continue;
            }
            doors += 1;
            assert!((solid(x, y - 1) && solid(x, y + 1)) || (solid(x - 1, y) && solid(x + 1, y)));
        }
    }
    assert!(doors > 0);
}

fn tile_of(l: &ParsedLevel, x: i32, y: i32) -> Option<Tile> {
    l.in_grid(x, y).then(|| l.tile(x, y))
}

#[test]
fn boss_arena_level_layout() {
    let src = boss_arena_level();
    let level = parse(src.clone());
    let bosses: Vec<_> = src.objects.iter().filter(|o| matches!(o, LevelObject::Boss { .. })).collect();
    assert_eq!(bosses.len(), 1);
    let LevelObject::Boss { id, arena, .. } = bosses[0] else { unreachable!() };
    assert_eq!(*id, BossId::Ratzenhuber);
    assert_eq!(arena.x1 - arena.x0 + 1, 8);
    assert_eq!(arena.y1 - arena.y0 + 1, 7);
    let mut elevator_on_wall = false;
    for y in arena.y0 - 1..=arena.y1 + 1 {
        for x in arena.x0 - 1..=arena.x1 + 1 {
            let on_border = x == arena.x0 - 1 || x == arena.x1 + 1 || y == arena.y0 - 1 || y == arena.y1 + 1;
            if on_border && tile_of(&level, x, y) == Some(Tile::Elevator) {
                elevator_on_wall = true;
            }
        }
    }
    assert!(elevator_on_wall);
    let kinds: Vec<_> = src.objects.iter().filter_map(|o| if let LevelObject::Pickup { kind, .. } = o { Some(*kind) } else { None }).collect();
    assert!(kinds.contains(&PickupKind::Medkit) && kinds.contains(&PickupKind::Ammo));
    let lights: Vec<_> = src.objects.iter().filter_map(|o| match o {
        LevelObject::Light { x, y, color, alarm_only, .. } => Some((*x, *y, *color, *alarm_only)),
        _ => None,
    }).collect();
    assert!(lights.iter().any(|l| l.2 == LightColor::Warm));
    assert!(lights.iter().any(|l| l.2 == LightColor::Red && l.3));

    // An alarm switch in the start room and a red alarm lamp near every area.
    let switches: Vec<_> = (0..level.height)
        .flat_map(|y| (0..level.width).map(move |x| (x, y)))
        .filter(|&(x, y)| level.tile(x, y) == Tile::AlarmSwitch)
        .collect();
    assert_eq!(switches.len(), 1);
    let (sx, sy) = switches[0];
    assert!(sx <= 4 && (2..=6).contains(&sy));
    let reds: Vec<_> = lights.iter().filter(|l| l.2 == LightColor::Red && l.3).collect();
    assert!(reds.iter().filter(|l| l.0 >= 1.0 && l.0 < 4.0 && l.1 >= 3.0 && l.1 < 6.0).count() >= 1);
    assert!(reds.iter().filter(|l| l.0 >= 5.0 && l.0 < 13.0 && l.1 >= 1.0 && l.1 < 8.0).count() >= 4);
}

// ---- Level 1 ----------------------------------------------------------------------------------------------------

fn lvl() -> ParsedLevel {
    parse(level_1())
}

/// 4-neighbour flood from the player start; pushwalls count as walls, doors as open.
fn reached_from_start(l: &ParsedLevel) -> Vec<u8> {
    let (w, h) = (l.width, l.height);
    let mut reached = vec![0u8; (w * h) as usize];
    let start = (l.source.player.y.floor() as i32 * w + l.source.player.x.floor() as i32) as usize;
    reached[start] = 1;
    let mut queue = vec![start];
    let mut head = 0;
    while head < queue.len() {
        let c = queue[head] as i32;
        head += 1;
        let (cx, cy) = (c % w, c / w);
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (nx, ny) = (cx + dx, cy + dy);
            if nx < 0 || ny < 0 || nx >= w || ny >= h {
                continue;
            }
            let n = (ny * w + nx) as usize;
            if reached[n] == 1 || !(l.tiles[n] == Tile::Empty || l.tiles[n].is_door()) {
                continue;
            }
            reached[n] = 1;
            queue.push(n);
        }
    }
    reached
}

#[test]
fn level_1_fits_in_40x40() {
    let l = lvl();
    assert!(l.width <= 40 && l.height <= 40);
}

#[test]
fn level_1_has_a_boss_with_an_arena_and_the_elevator_on_its_ring() {
    let l = lvl();
    let bosses: Vec<_> = l.source.objects.iter().filter(|o| matches!(o, LevelObject::Boss { .. })).collect();
    assert_eq!(bosses.len(), 1);
    let LevelObject::Boss { x, y, arena, .. } = bosses[0] else { unreachable!() };
    assert!(*x >= f64::from(arena.x0) && *x < f64::from(arena.x1 + 1));
    assert!(*y >= f64::from(arena.y0) && *y < f64::from(arena.y1 + 1));
    let mut on_ring = false;
    for yy in arena.y0 - 1..=arena.y1 + 1 {
        for xx in arena.x0 - 1..=arena.x1 + 1 {
            let ring = xx == arena.x0 - 1 || xx == arena.x1 + 1 || yy == arena.y0 - 1 || yy == arena.y1 + 1;
            if ring && tile_of(&l, xx, yy) == Some(Tile::Elevator) {
                on_ring = true;
            }
        }
    }
    assert!(on_ring);
}

#[test]
fn level_1_has_back_facing_enemies_and_an_alarm_switch() {
    let l = lvl();
    // Enemy position -> the door tile the player enters that enemy's room through.
    let pairs = [((12.5, 25.5, Facing::E), (5, 25)), ((5.5, 16.5, Facing::N), (7, 18))];
    for ((ex, ey, ef), (dx, dy)) in pairs {
        let e = l.source.objects.iter().find_map(|o| match o {
            LevelObject::Enemy { x, y, facing, .. } if *x == ex && *y == ey => Some(*facing),
            _ => None,
        });
        assert_eq!(e, Some(ef));
        assert_eq!(l.tile(dx, dy), Tile::Door);
        let a = ef.angle();
        let dot = cos(a) * (f64::from(dx) + 0.5 - ex) + sin(a) * (f64::from(dy) + 0.5 - ey);
        assert!(dot < 0.0);
    }
    assert!(l.tiles.iter().filter(|t| **t == Tile::AlarmSwitch).count() >= 1);
}

#[test]
fn level_1_has_two_secrets_with_hidden_medkits_and_ammo() {
    let l = lvl();
    assert!(l.tiles.iter().filter(|t| **t == Tile::Pushwall).count() >= 2);
    let reached = reached_from_start(&l);
    let hidden = |k: PickupKind| {
        l.source
            .objects
            .iter()
            .filter(|o| match o {
                LevelObject::Pickup { kind, x, y } => {
                    *kind == k && reached[(y.floor() as i32 * l.width + x.floor() as i32) as usize] == 0
                }
                _ => false,
            })
            .count()
    };
    assert!(hidden(PickupKind::Medkit) >= 2);
    assert!(hidden(PickupKind::Ammo) >= 2);
}

#[test]
fn level_1_lights_every_floor_tile_within_4_tiles_of_a_working_warm_lamp() {
    let l = lvl();
    let reached = reached_from_start(&l);
    let lamps: Vec<(f64, f64)> = l
        .source
        .objects
        .iter()
        .filter_map(|o| match o {
            LevelObject::Light { x, y, color: LightColor::Warm, mode, .. } if *mode != LightMode::Broken => Some((*x, *y)),
            _ => None,
        })
        .collect();
    let clear = |ax: f64, ay: f64, bx: f64, by: f64| -> bool {
        let n = (hypot(bx - ax, by - ay) / 0.01).ceil() as i32;
        (0..=n).all(|i| {
            let x = ax + ((bx - ax) * f64::from(i)) / f64::from(n);
            let y = ay + ((by - ay) * f64::from(i)) / f64::from(n);
            tile_of(&l, x.floor() as i32, y.floor() as i32) == Some(Tile::Empty)
        })
    };
    let mut dark = Vec::new();
    for y in 0..l.height {
        for x in 0..l.width {
            if l.tile(x, y) != Tile::Empty || reached[(y * l.width + x) as usize] == 0 {
                continue;
            }
            let (cx, cy) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
            if !lamps.iter().any(|&(lx, ly)| hypot(lx - cx, ly - cy) <= 4.0 && clear(cx, cy, lx, ly)) {
                dark.push((x, y));
            }
        }
    }
    assert_eq!(dark, vec![], "floor tiles farther than 4 from a working warm lamp");
}

#[test]
fn level_1_lamps() {
    let src = level_1();
    let lights: Vec<_> = src
        .objects
        .iter()
        .filter_map(|o| match o {
            LevelObject::Light { color, mode, alarm_only, .. } => Some((*color, *mode, *alarm_only)),
            _ => None,
        })
        .collect();
    let warm: Vec<_> = lights.iter().filter(|l| l.0 == LightColor::Warm).collect();
    assert_eq!(warm.len(), 36);
    assert_eq!(warm.iter().filter(|l| l.1 == LightMode::Flicker).count(), 2);
    assert_eq!(warm.iter().filter(|l| l.1 == LightMode::Broken).count(), 1);
    assert!(lights.iter().any(|l| l.0 == LightColor::Red && l.2));
}

#[test]
fn level_1_has_the_brass_key_a_brass_door_and_the_lmg() {
    let l = lvl();
    let has = |k: PickupKind| l.source.objects.iter().any(|o| matches!(o, LevelObject::Pickup { kind, .. } if *kind == k));
    assert!(has(PickupKind::BrassKey));
    assert!(has(PickupKind::Lmg));
    assert!(l.tiles.contains(&Tile::BrassDoor));
}

#[test]
#[ignore = "needs sim-core and ai"]
fn level_1_barracks_pair_one_sees_the_player_at_the_door() {
    use wolfs_sim::sim::ai::perception::can_see;
    use wolfs_sim::sim::{ActorKind, DoorState, create_world, default_loadout};
    let mut world = create_world(Rc::new(lvl()), 1, &default_loadout());
    let in_barracks = |p: wolfs_sim::core::Vec2| p.x >= 3.0 && p.x < 11.0 && p.y >= 12.0 && p.y < 18.0;
    let guard = world.enemies.iter().find(|e| e.kind == ActorKind::Guard && in_barracks(e.pos)).unwrap().id;
    let soldier = world.enemies.iter().find(|e| e.kind == ActorKind::Soldier && in_barracks(e.pos)).unwrap().id;
    assert_eq!(world.enemies[guard].partner, Some(soldier));
    assert_eq!(world.enemies[soldier].partner, Some(guard));
    let door = world.doors.iter_mut().find(|d| d.x == 7 && d.y == 18).unwrap();
    door.open = 1.0;
    door.state = DoorState::Open;
    door.timer = 1e9;
    world.player.pos = wolfs_sim::core::v2(7.5, 17.5);
    assert!(can_see(&world, guard));
    assert!(!can_see(&world, soldier));
}

#[test]
#[ignore = "needs sim-core and ai"]
fn level_1_has_4_alert_pairs() {
    use wolfs_sim::sim::{ActorKind, create_world, default_loadout};
    let world = create_world(Rc::new(lvl()), 1, &default_loadout());
    let pairs: Vec<_> = world.enemies.iter().filter(|e| e.partner.is_some_and(|p| p > e.id)).collect();
    assert_eq!(pairs.len(), 4);
    for e in &pairs {
        assert_eq!(world.enemies[e.partner.unwrap()].partner, Some(e.id));
    }
    assert_eq!(world.enemies.iter().filter(|e| e.kind != ActorKind::Boss && e.partner.is_none()).count(), 2);
    assert_eq!(world.enemies.iter().filter(|e| e.kind == ActorKind::Dog).count(), 2);
}
