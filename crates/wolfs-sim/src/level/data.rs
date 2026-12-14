//! Level data. Originally generated from the TypeScript levels of the original game; now the source of the levels,
//! edited by hand (`cargo test -p wolfs-sim --test level_levels` validates them).

#[rustfmt::skip]
use super::{
    Arena, BossId, DecorObject, DecorSprite, EnemyKind, Facing, LevelObject, LevelSource, LightColor, LightMode, PickupKind,
    PlayerStart,
};
use crate::core::v2;

/// Development level: two rooms, a corridor with doors, a secret room, an exit, an alarm switch in the left room's west
/// wall, one pickup of each kind and decor of each kind.
#[rustfmt::skip]
pub fn test_level() -> LevelSource {
    LevelSource {
        id: "test".into(),
        name: "Test Level".into(),
        grid: [
            "####################",
            "#......######......#",
            "A......D....D......E",
            "#......######......#",
            "###############P####",
            "##############...###",
            "##############...###",
            "####################",
        ]
        .iter()
        .map(|r| (*r).to_string())
        .collect(),
        objects: vec![
            LevelObject::Enemy { kind: EnemyKind::Guard, x: 5.5, y: 1.5, facing: Facing::S, patrol: vec![] },
            LevelObject::Enemy { kind: EnemyKind::Guard, x: 16.5, y: 1.5, facing: Facing::W, patrol: vec![v2(17.5, 3.5), v2(14.5, 3.5), v2(14.5, 1.5), v2(17.5, 1.5)] },
            LevelObject::Enemy { kind: EnemyKind::Guard, x: 14.5, y: 6.5, facing: Facing::N, patrol: vec![] },
            LevelObject::Light { x: 2.5, y: 1.12, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 5.5, y: 3.88, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 1.5, y: 3.88, color: LightColor::Red, mode: LightMode::Steady, alarm_only: true },
            LevelObject::Light { x: 9.5, y: 2.12, color: LightColor::Warm, mode: LightMode::Flicker, alarm_only: false },
            LevelObject::Light { x: 11.5, y: 2.88, color: LightColor::Red, mode: LightMode::Steady, alarm_only: true },
            LevelObject::Light { x: 14.5, y: 1.12, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 17.5, y: 3.88, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 13.12, y: 3.5, color: LightColor::Red, mode: LightMode::Steady, alarm_only: true },
            LevelObject::Light { x: 16.88, y: 5.5, color: LightColor::Warm, mode: LightMode::Broken, alarm_only: false },
            LevelObject::Pickup { kind: PickupKind::Medkit, x: 2.5, y: 3.5 },
            LevelObject::Pickup { kind: PickupKind::Ration, x: 3.5, y: 3.5 },
            LevelObject::Pickup { kind: PickupKind::Ammo, x: 4.5, y: 3.5 },
            LevelObject::Pickup { kind: PickupKind::BrassKey, x: 6.5, y: 1.5 },
            LevelObject::Pickup { kind: PickupKind::Lmg, x: 13.5, y: 1.5 },
            LevelObject::Pickup { kind: PickupKind::IronKey, x: 18.5, y: 3.5 },
            LevelObject::Pickup { kind: PickupKind::Hmg, x: 16.5, y: 5.5 },
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Barrel, x: 1.4, y: 1.4, solid: true, facing: None }),
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Table, x: 2.5, y: 1.5, solid: true, facing: Some(Facing::S) }),
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Locker, x: 3.5, y: 1.14125, solid: true, facing: Some(Facing::S) }),
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Bunk, x: 6.5, y: 3.765, solid: true, facing: Some(Facing::N) }),
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Barrel, x: 18.5, y: 1.5, solid: true, facing: None }),
        ],
        player: PlayerStart { x: 3.5, y: 2.5, facing: Facing::E },
    }
}

/// Level 1, "Gatehouse": the guard post at the outer gate. Dąb comes in through the coal cellar (south-west), knifes a
/// sentry, fights through the guard room, takes the brass key from the barracks, crosses the store (dogs) to the brass
/// door, picks up the light machine gun in the armoury, clears the gate hall and the sentry post, and meets Ratzenhuber
/// in the arena before the lift (north-east).
///
/// Rooms (floor rectangles, x0-x1 / y0-y1):
/// ```text
///   start cellar 1-4 / 24-27        knife corridor 6-13 / 25-26     secret 1 8-10 / 22-23
///   guard room 15-21 / 22-27        hub corridor 3-22 / 19-20       barracks 3-10 / 12-17
///   store 16-22 / 12-17             secret 2 13-14 / 14-16          lobby 24-25 / 14-16
///   armoury 27-30 / 15-19           gate hall 24-35 / 21-27         sentry post 33-34 / 16-19
///   antechamber 31-35 / 12-14       arena 27-36 / 2-10
/// ```
/// Wall textures: W (wood) rings the barracks and the guard room, S (steel) the armoury and the arena, the rest is
/// concrete; both secret walls sit in plain concrete.
#[rustfmt::skip]
pub fn level_1() -> LevelSource {
    LevelSource {
        id: "level1".into(),
        name: "Gatehouse".into(),
        grid: [
            "######################################",
            "##########################SSSSSESSSSSS",
            "##########################S..........S",
            "##########################S..........S",
            "##########################S..S....S..S",
            "##########################S..........S",
            "##########################S....SS....S",
            "##########################S..........S",
            "##########################S..S....S..S",
            "##########################S..........S",
            "##########################S..........S",
            "##WWWWWWWWWW##############SSSSSSSDSSSS",
            "##W........W####.......########.....##",
            "##W........W####.......########.....##",
            "##W........W#..#.......#..SSSSS.....##",
            "##W........W#..P..........S....S#D####",
            "##W........W#..#.......#..B....S#..###",
            "##W........W####.......###S....S#..###",
            "##WWWWWDWWWW##A####D######S....S#..###",
            "###....................###S....S#..###",
            "###....................###SSDSSS#D####",
            "##############WWWWDWWWW#............##",
            "########...###W.......W#............##",
            "########...###W.......W#............##",
            "#....####P####W.......W#...#...#....##",
            "#....D........D.......W#............##",
            "#....#........W.......W#............##",
            "#....#########W.......W#............##",
            "##############WWWWWWWWW###############",
        ]
        .iter()
        .map(|r| (*r).to_string())
        .collect(),
        objects: vec![
            LevelObject::Enemy { kind: EnemyKind::Guard, x: 12.5, y: 25.5, facing: Facing::E, patrol: vec![] },
            LevelObject::Enemy { kind: EnemyKind::Guard, x: 17.5, y: 24.5, facing: Facing::W, patrol: vec![] },
            LevelObject::Enemy { kind: EnemyKind::Guard, x: 18.5, y: 25.5, facing: Facing::S, patrol: vec![] },
            LevelObject::Enemy { kind: EnemyKind::Guard, x: 5.5, y: 15.5, facing: Facing::S, patrol: vec![] },
            LevelObject::Enemy { kind: EnemyKind::Soldier, x: 5.5, y: 16.5, facing: Facing::N, patrol: vec![] },
            LevelObject::Enemy { kind: EnemyKind::Dog, x: 19.5, y: 14.5, facing: Facing::S, patrol: vec![] },
            LevelObject::Enemy { kind: EnemyKind::Dog, x: 18.5, y: 15.5, facing: Facing::W, patrol: vec![] },
            LevelObject::Enemy { kind: EnemyKind::Soldier, x: 32.5, y: 25.5, facing: Facing::W, patrol: vec![] },
            LevelObject::Enemy { kind: EnemyKind::Soldier, x: 32.5, y: 26.5, facing: Facing::W, patrol: vec![v2(25.5, 26.5), v2(25.5, 22.5), v2(34.5, 22.5), v2(34.5, 26.5)] },
            LevelObject::Enemy { kind: EnemyKind::Guard, x: 34.5, y: 16.5, facing: Facing::S, patrol: vec![] },
            LevelObject::Boss { id: BossId::Ratzenhuber, x: 31.5, y: 3.5, facing: Facing::S, arena: Arena { x0: 27, y0: 2, x1: 36, y1: 10 } },
            LevelObject::Light { x: 2.5, y: 24.12, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 6.5, y: 25.12, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 10.5, y: 25.12, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 16.5, y: 22.12, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 21.5, y: 22.12, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 18.5, y: 27.88, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 3.12, y: 19.5, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 10.5, y: 19.12, color: LightColor::Warm, mode: LightMode::Flicker, alarm_only: false },
            LevelObject::Light { x: 17.5, y: 19.12, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 22.88, y: 20.5, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 7.5, y: 12.12, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 3.12, y: 14.5, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 9.5, y: 17.88, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 20.5, y: 12.12, color: LightColor::Warm, mode: LightMode::Broken, alarm_only: false },
            LevelObject::Light { x: 16.12, y: 14.5, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 21.5, y: 17.88, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 22.88, y: 13.5, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 25.88, y: 15.5, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 30.88, y: 16.5, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 27.12, y: 19.5, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 30.5, y: 21.12, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 29.5, y: 27.88, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 26.88, y: 24.5, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 35.88, y: 22.5, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 34.5, y: 27.88, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 34.88, y: 18.5, color: LightColor::Warm, mode: LightMode::Flicker, alarm_only: false },
            LevelObject::Light { x: 35.88, y: 13.5, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 31.5, y: 14.88, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 27.12, y: 2.5, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 36.88, y: 2.5, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 27.12, y: 6.5, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 36.88, y: 6.5, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 32.5, y: 5.88, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 27.12, y: 10.5, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 36.88, y: 10.5, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 32.5, y: 10.88, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 4.88, y: 26.5, color: LightColor::Red, mode: LightMode::Steady, alarm_only: true },
            LevelObject::Light { x: 7.5, y: 26.88, color: LightColor::Red, mode: LightMode::Steady, alarm_only: true },
            LevelObject::Light { x: 8.12, y: 23.5, color: LightColor::Red, mode: LightMode::Steady, alarm_only: true },
            LevelObject::Light { x: 15.12, y: 23.5, color: LightColor::Red, mode: LightMode::Steady, alarm_only: true },
            LevelObject::Light { x: 19.5, y: 22.12, color: LightColor::Red, mode: LightMode::Steady, alarm_only: true },
            LevelObject::Light { x: 4.5, y: 20.88, color: LightColor::Red, mode: LightMode::Steady, alarm_only: true },
            LevelObject::Light { x: 14.5, y: 20.88, color: LightColor::Red, mode: LightMode::Steady, alarm_only: true },
            LevelObject::Light { x: 21.5, y: 19.12, color: LightColor::Red, mode: LightMode::Steady, alarm_only: true },
            LevelObject::Light { x: 10.88, y: 15.5, color: LightColor::Red, mode: LightMode::Steady, alarm_only: true },
            LevelObject::Light { x: 16.12, y: 13.5, color: LightColor::Red, mode: LightMode::Steady, alarm_only: true },
            LevelObject::Light { x: 13.5, y: 16.88, color: LightColor::Red, mode: LightMode::Steady, alarm_only: true },
            LevelObject::Light { x: 24.5, y: 14.12, color: LightColor::Red, mode: LightMode::Steady, alarm_only: true },
            LevelObject::Light { x: 27.12, y: 18.5, color: LightColor::Red, mode: LightMode::Steady, alarm_only: true },
            LevelObject::Light { x: 24.12, y: 24.5, color: LightColor::Red, mode: LightMode::Steady, alarm_only: true },
            LevelObject::Light { x: 35.88, y: 24.5, color: LightColor::Red, mode: LightMode::Steady, alarm_only: true },
            LevelObject::Light { x: 33.12, y: 17.5, color: LightColor::Red, mode: LightMode::Steady, alarm_only: true },
            LevelObject::Light { x: 31.12, y: 13.5, color: LightColor::Red, mode: LightMode::Steady, alarm_only: true },
            LevelObject::Light { x: 29.5, y: 2.12, color: LightColor::Red, mode: LightMode::Steady, alarm_only: true },
            LevelObject::Light { x: 34.5, y: 2.12, color: LightColor::Red, mode: LightMode::Steady, alarm_only: true },
            LevelObject::Light { x: 29.5, y: 10.88, color: LightColor::Red, mode: LightMode::Steady, alarm_only: true },
            LevelObject::Light { x: 35.5, y: 10.88, color: LightColor::Red, mode: LightMode::Steady, alarm_only: true },
            LevelObject::Pickup { kind: PickupKind::Medkit, x: 8.5, y: 22.5 },
            LevelObject::Pickup { kind: PickupKind::Ammo, x: 10.5, y: 22.5 },
            LevelObject::Pickup { kind: PickupKind::Ammo, x: 20.5, y: 26.5 },
            LevelObject::Pickup { kind: PickupKind::Ration, x: 16.5, y: 27.5 },
            LevelObject::Pickup { kind: PickupKind::BrassKey, x: 4.5, y: 12.5 },
            LevelObject::Pickup { kind: PickupKind::Ration, x: 9.5, y: 12.5 },
            LevelObject::Pickup { kind: PickupKind::Ammo, x: 4.5, y: 16.5 },
            LevelObject::Pickup { kind: PickupKind::Ammo, x: 21.5, y: 17.5 },
            LevelObject::Pickup { kind: PickupKind::Ration, x: 16.5, y: 16.5 },
            LevelObject::Pickup { kind: PickupKind::Medkit, x: 14.5, y: 14.5 },
            LevelObject::Pickup { kind: PickupKind::Ammo, x: 14.5, y: 16.5 },
            LevelObject::Pickup { kind: PickupKind::Lmg, x: 29.5, y: 17.5 },
            LevelObject::Pickup { kind: PickupKind::Ammo, x: 30.5, y: 15.5 },
            LevelObject::Pickup { kind: PickupKind::Ammo, x: 30.5, y: 19.5 },
            LevelObject::Pickup { kind: PickupKind::Ammo, x: 24.5, y: 27.5 },
            LevelObject::Pickup { kind: PickupKind::Medkit, x: 35.5, y: 21.5 },
            LevelObject::Pickup { kind: PickupKind::Medkit, x: 31.5, y: 12.5 },
            LevelObject::Pickup { kind: PickupKind::Ration, x: 31.5, y: 14.5 },
            LevelObject::Pickup { kind: PickupKind::Ammo, x: 35.5, y: 12.5 },
            LevelObject::Pickup { kind: PickupKind::Ammo, x: 35.5, y: 14.5 },
            LevelObject::Pickup { kind: PickupKind::Medkit, x: 27.5, y: 2.5 },
            LevelObject::Pickup { kind: PickupKind::Medkit, x: 36.5, y: 2.5 },
            LevelObject::Pickup { kind: PickupKind::Ammo, x: 27.5, y: 10.5 },
            LevelObject::Pickup { kind: PickupKind::Ammo, x: 36.5, y: 10.5 },
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Barrel, x: 4.5, y: 27.5, solid: true, facing: None }),
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Barrel, x: 3.5, y: 27.6, solid: true, facing: None }),
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Barrel, x: 4.6, y: 24.4, solid: true, facing: None }),
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Table, x: 18.5, y: 26.6, solid: true, facing: Some(Facing::N) }),
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Locker, x: 21.85875, y: 23.5, solid: true, facing: Some(Facing::W) }),
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Locker, x: 21.85875, y: 24.5, solid: true, facing: Some(Facing::W) }),
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Barrel, x: 15.4, y: 27.6, solid: true, facing: None }),
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Bunk, x: 3.235, y: 13.5, solid: true, facing: Some(Facing::E) }),
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Bunk, x: 3.235, y: 15.5, solid: true, facing: Some(Facing::E) }),
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Bunk, x: 10.765, y: 16.5, solid: true, facing: Some(Facing::W) }),
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Bunk, x: 10.765, y: 14.5, solid: true, facing: Some(Facing::W) }),
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Locker, x: 6.5, y: 12.14125, solid: true, facing: Some(Facing::S) }),
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Locker, x: 5.5, y: 12.14125, solid: true, facing: Some(Facing::S) }),
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Table, x: 5.5, y: 14.5, solid: true, facing: Some(Facing::E) }),
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Barrel, x: 16.4, y: 12.4, solid: true, facing: None }),
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Barrel, x: 17.5, y: 12.4, solid: true, facing: None }),
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Barrel, x: 18.6, y: 12.4, solid: true, facing: None }),
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Barrel, x: 22.6, y: 12.4, solid: true, facing: None }),
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Barrel, x: 22.6, y: 13.5, solid: true, facing: None }),
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Barrel, x: 22.6, y: 17.6, solid: true, facing: None }),
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Barrel, x: 16.4, y: 17.6, solid: true, facing: None }),
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Locker, x: 28.5, y: 15.14125, solid: true, facing: Some(Facing::S) }),
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Locker, x: 29.5, y: 15.14125, solid: true, facing: Some(Facing::S) }),
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Table, x: 30.5, y: 17.5, solid: true, facing: Some(Facing::W) }),
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Barrel, x: 24.4, y: 21.4, solid: true, facing: None }),
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Barrel, x: 35.6, y: 27.6, solid: true, facing: None }),
            LevelObject::Decor(DecorObject { sprite: DecorSprite::Table, x: 28.5, y: 27.6, solid: true, facing: Some(Facing::N) }),
        ],
        player: PlayerStart { x: 1.5, y: 25.5, facing: Facing::E },
    }
}

/// Development level for boss 1 (Task 16, `?level=boss`): a small start room with a medkit and ammo and an alarm switch
/// in its west wall, a door, then Ratzenhuber's 8x7 arena with two pillars for cover and the elevator in the wall behind
/// him. Every area has a red alarm-only lamp near it, so the alarm his fight raises never leaves it pitch black.
/// Not in the campaign.
#[rustfmt::skip]
pub fn boss_arena_level() -> LevelSource {
    LevelSource {
        id: "bossArena".into(),
        name: "Boss Arena".into(),
        grid: [
            "##############",
            "#####........#",
            "#####...#....#",
            "#...#........#",
            "A...D........E",
            "#...#........#",
            "#####...#....#",
            "#####........#",
            "##############",
        ]
        .iter()
        .map(|r| (*r).to_string())
        .collect(),
        objects: vec![
            LevelObject::Boss { id: BossId::Ratzenhuber, x: 11.5, y: 4.5, facing: Facing::W, arena: Arena { x0: 5, y0: 1, x1: 12, y1: 7 } },
            LevelObject::Light { x: 2.5, y: 3.12, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 6.5, y: 1.12, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 10.5, y: 1.12, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 6.5, y: 7.88, color: LightColor::Warm, mode: LightMode::Flicker, alarm_only: false },
            LevelObject::Light { x: 10.5, y: 7.88, color: LightColor::Warm, mode: LightMode::Steady, alarm_only: false },
            LevelObject::Light { x: 12.88, y: 2.5, color: LightColor::Red, mode: LightMode::Steady, alarm_only: true },
            LevelObject::Light { x: 5.12, y: 6.5, color: LightColor::Red, mode: LightMode::Steady, alarm_only: true },
            LevelObject::Light { x: 8.5, y: 1.12, color: LightColor::Red, mode: LightMode::Steady, alarm_only: true },
            LevelObject::Light { x: 8.5, y: 7.88, color: LightColor::Red, mode: LightMode::Steady, alarm_only: true },
            LevelObject::Light { x: 2.5, y: 5.88, color: LightColor::Red, mode: LightMode::Steady, alarm_only: true },
            LevelObject::Pickup { kind: PickupKind::Medkit, x: 1.5, y: 3.5 },
            LevelObject::Pickup { kind: PickupKind::Ammo, x: 1.5, y: 5.5 },
        ],
        player: PlayerStart { x: 1.5, y: 4.5, facing: Facing::E },
    }
}

/// Campaign levels in play order: level 1, Gatehouse. `test_level` and `boss_arena_level` are dev levels, not in it.
pub fn campaign() -> Vec<LevelSource> {
    vec![level_1()]
}
