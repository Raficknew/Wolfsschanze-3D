//! Port of `src/sim/alarm.ts` (the switch fronts live in ParsedLevel::switch_fronts).
use super::World;
use crate::core::Vec2;

pub const LEN_EPS: f64 = 1e-9;

#[derive(Clone, Debug, PartialEq)]
pub struct AlarmRoute {
    pub goal: Vec2,
    pub path: Vec<Vec2>,
    pub length: f64,
}

/// Shortest route from enemy `ei` to a tile in front of an alarm switch within ALARM_SWITCH_MAX_PATH.
pub fn alarm_route(world: &World, ei: usize) -> Option<AlarmRoute> {
    let _ = (world, ei);
    todo!()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AlarmTouch {
    pub pos: Vec2,
    pub angle: f64,
}

pub fn alarm_touch(world: &World, goal: Vec2) -> Option<AlarmTouch> {
    let _ = (world, goal);
    todo!()
}
/// `self_`: the running enemy, excluded from the goal-tile occupancy check.
pub fn reaches_alarm_switch(world: &World, pos: Vec2, goal: Vec2, self_: Option<usize>) -> bool {
    let _ = (world, pos, goal, self_);
    todo!()
}
pub fn touches_alarm_switch(world: &World, pos: Vec2, goal: Vec2) -> bool {
    let _ = (world, pos, goal);
    todo!()
}
pub fn trigger_alarm(world: &mut World) {
    let _ = world;
    todo!()
}
pub fn update_alarm(world: &mut World) {
    let _ = world;
    todo!()
}
pub fn switch_alarm_off(world: &mut World) {
    let _ = world;
    todo!()
}
