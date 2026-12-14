//! What a squad knows, for the tactical decision model (port of `src/tactics/state.ts`). The JSON a request turns
//! into is the one the TypeScript game sent (key order and number format included).

use std::collections::BTreeSet;

use serde::Serialize;
use wolfs_sim::core::{DT, Vec2, hypot, js_round};
use wolfs_sim::level::Tile;
use wolfs_sim::sim::ai::pathfind::is_walkable;
use wolfs_sim::sim::ai::perception::can_see;
use wolfs_sim::sim::ai::tactics::squad_of;
use wolfs_sim::sim::flood::flood;
use wolfs_sim::sim::tuning::BURST_WINDOW;
use wolfs_sim::sim::{ActorKind, AiState, Enemy, World};

use super::{kind_name, state_name};
use crate::jsnum::JsNum;

/// One living member, as the model sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct MemberState {
    pub kind: ActorKind,
    /// Rounded to an integer.
    pub health: i32,
    pub state: AiState,
    /// Position in tiles, rounded to 0.1.
    pub tile: [f64; 2],
    pub sees_player: bool,
    /// Where this member last saw (or heard, or was told of) the player.
    pub last_seen: Option<[f64; 2]>,
    pub distance_to_last_seen: Option<f64>,
}

/// What a squad knows. Built only from the squad's own perception.
#[derive(Clone, Debug, PartialEq)]
pub struct SquadState {
    /// A short English summary of the fields below.
    pub situation: String,
    /// Living members only, in id order.
    pub members: Vec<MemberState>,
    /// The player's position, present only while a living member sees him.
    pub player_seen_at: Option<[f64; 2]>,
    /// Player firearm shots of the last BURST_WINDOW that any enemy heard (garrison-wide).
    pub heard_shots_last_3s: u32,
    pub alarm_on: bool,
    /// BFS steps from the nearest living member to the tile in front of the nearest alarm switch.
    pub alarm_switch_steps: Option<i32>,
    /// Doors enemies can pass within DOOR_STEPS BFS steps of any living member.
    pub doors_within_8: usize,
    /// An alert pair: whether both are alive; None for a lone enemy.
    pub partner_alive: Option<bool>,
}

/// The body of a decision request: `{ state, questions }` (the questions are always QUESTIONS).
#[derive(Clone, Debug, PartialEq)]
pub struct DecisionRequest {
    pub state: SquadState,
}

// ---- JSON --------------------------------------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MemberJson {
    kind: &'static str,
    health: i32,
    state: &'static str,
    tile: [JsNum; 2],
    sees_player: bool,
    last_seen: Option<[JsNum; 2]>,
    distance_to_last_seen: Option<JsNum>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StateJson<'a> {
    situation: &'a str,
    members: Vec<MemberJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    player_seen_at: Option<[JsNum; 2]>,
    #[serde(rename = "heardShotsLast3s")]
    heard_shots_last_3s: u32,
    alarm: &'static str,
    alarm_switch_steps: Option<i32>,
    #[serde(rename = "doorsWithin8")]
    doors_within_8: usize,
    partner_alive: Option<bool>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OrderCriteria {
    hold: &'static str,
    push: &'static str,
    flank: &'static str,
    ambush: &'static str,
    fall_back: &'static str,
    raise_alarm: &'static str,
}

#[derive(Serialize)]
struct ChoiceQuestion {
    #[serde(rename = "type")]
    kind: &'static str,
    instructions: &'static str,
    criteria: OrderCriteria,
}

#[derive(Serialize)]
struct ScoreQuestion {
    #[serde(rename = "type")]
    kind: &'static str,
    instructions: &'static str,
    criteria: [&'static str; 3],
}

#[derive(Serialize)]
struct Questions {
    order: ChoiceQuestion,
    aggression: ScoreQuestion,
}

#[derive(Serialize)]
struct RequestJson<'a> {
    state: StateJson<'a>,
    questions: Questions,
}

/// The questions sent with every request: order criteria in ORDER_IDS order, aggression levels 0 cautious, 1 normal,
/// 2 reckless.
fn questions() -> Questions {
    Questions {
        order: ChoiceQuestion {
            kind: "choice",
            instructions: "Choose the squad order for the next few seconds of the gunfight.",
            criteria: OrderCriteria {
                hold: "Keep fighting as now: chase, shoot, search.",
                push: "Close in on the player and press the attack.",
                flank: "Circle round to the player's last known spot from another side.",
                ambush: "Wait beside the nearest door and shoot whoever comes through.",
                fall_back: "Pull back to the partner or post and keep distance.",
                raise_alarm: "Run to the alarm switch and raise the alarm.",
            },
        },
        aggression: ScoreQuestion {
            kind: "score",
            instructions: "How much risk the squad should take.",
            criteria: [
                "Cautious: keep distance, stay alive.",
                "Normal: fight steadily.",
                "Reckless: get close, ignore losses.",
            ],
        },
    }
}

fn pair(v: [f64; 2]) -> [JsNum; 2] {
    [JsNum(v[0]), JsNum(v[1])]
}

impl DecisionRequest {
    fn json(&self) -> RequestJson<'_> {
        let s = &self.state;
        RequestJson {
            state: StateJson {
                situation: &s.situation,
                members: s
                    .members
                    .iter()
                    .map(|m| MemberJson {
                        kind: kind_name(m.kind),
                        health: m.health,
                        state: state_name(m.state),
                        tile: pair(m.tile),
                        sees_player: m.sees_player,
                        last_seen: m.last_seen.map(pair),
                        distance_to_last_seen: m.distance_to_last_seen.map(JsNum),
                    })
                    .collect(),
                player_seen_at: s.player_seen_at.map(pair),
                heard_shots_last_3s: s.heard_shots_last_3s,
                alarm: if s.alarm_on { "on" } else { "off" },
                alarm_switch_steps: s.alarm_switch_steps,
                doors_within_8: s.doors_within_8,
                partner_alive: s.partner_alive,
            },
            questions: questions(),
        }
    }

    /// `JSON.stringify(request)`: the body POSTed to the decision server.
    pub fn to_json(&self) -> String {
        serde_json::to_string(&self.json()).expect("a request always serializes")
    }

    /// `JSON.stringify(request, null, 2)`: the format of the bench fixtures.
    pub fn to_json_pretty(&self) -> String {
        serde_json::to_string_pretty(&self.json()).expect("a request always serializes")
    }
}

// ---- Building ----------------------------------------------------------------------------------------------------

/// BFS radius for `doors_within_8`.
const DOOR_STEPS: i32 = 8;

fn heard_ticks() -> i64 {
    js_round(BURST_WINDOW / DT) as i64
}

fn r1(v: f64) -> f64 {
    js_round(v * 10.0) / 10.0
}

fn pos(p: Vec2) -> [f64; 2] {
    [r1(p.x), r1(p.y)]
}

/// The boss and the dogs he releases never form or join a squad.
pub fn in_squads(e: &Enemy) -> bool {
    e.kind != ActorKind::Boss && e.owner.is_none()
}

/// Empty tiles 4-adjacent to an alarm switch, row-major indices.
fn switch_fronts(world: &World) -> Vec<usize> {
    let (w, h) = (world.grid.width, world.grid.height);
    let mut fronts = Vec::new();
    for y in 0..h {
        for x in 0..w {
            if world.grid.tile(x, y) != Tile::Empty {
                continue;
            }
            let sw = |nx: i32, ny: i32| world.grid.tile(nx, ny) == Tile::AlarmSwitch;
            if sw(x + 1, y) || sw(x, y + 1) || sw(x - 1, y) || sw(x, y - 1) {
                fronts.push((y * w + x) as usize);
            }
        }
    }
    fronts
}

fn situation(s: &SquadState, total: usize) -> String {
    if s.members.is_empty() {
        return "No member alive.".to_string();
    }
    let seen = if s.player_seen_at.is_some() {
        "player in sight"
    } else if s.members.iter().any(|m| m.last_seen.is_some()) {
        "player out of sight"
    } else {
        "player never seen"
    };
    let mut parts = vec![
        format!("{} of {} alive", s.members.len(), total),
        seen.to_string(),
        format!("{} shots heard", s.heard_shots_last_3s),
        format!("alarm {}", if s.alarm_on { "on" } else { "off" }),
    ];
    if let Some(n) = s.alarm_switch_steps {
        parts.push(format!("switch {n} steps away"));
    }
    parts.push(format!("{} doors near", s.doors_within_8));
    format!("{}.", parts.join(", "))
}

/// The request for `squad` (a squad_of id). Pure: reads the world, changes nothing, draws no rng. A squad with no
/// living member (or an unknown id) gives an empty `members` list.
pub fn build_request(world: &World, squad: usize) -> DecisionRequest {
    let mut all: Vec<&Enemy> = world.enemies.iter().filter(|e| in_squads(e) && squad_of(e) == squad).collect();
    all.sort_by_key(|e| e.id);
    let living: Vec<&Enemy> = all.iter().copied().filter(|e| e.state != AiState::Dead).collect();

    let mut seen = false;
    let members: Vec<MemberState> = living
        .iter()
        .map(|e| {
            let sees = can_see(world, e.id);
            seen |= sees;
            MemberState {
                kind: e.kind,
                health: js_round(f64::from(e.health)) as i32,
                state: e.state,
                tile: pos(e.pos),
                sees_player: sees,
                last_seen: e.last_seen.map(pos),
                distance_to_last_seen: e.last_seen.map(|ls| r1(hypot(ls.x - e.pos.x, ls.y - e.pos.y))),
            }
        })
        .collect();

    // Garrison-wide: `heard` is set when any enemy heard the shot.
    let ht = heard_ticks();
    let heard = world.player_shots.iter().filter(|s| s.heard && world.tick - s.tick < ht).count() as u32;

    let w = world.grid.width;
    let fronts = if living.is_empty() { Vec::new() } else { switch_fronts(world) };
    let mut switch_steps: Option<i32> = None;
    let mut doors = BTreeSet::new();
    for e in &living {
        let near = flood(world, e.pos, DOOR_STEPS, |x, y| is_walkable(world, x, y));
        for (i, d) in near.iter().enumerate() {
            let (x, y) = (i as i32 % w, i as i32 / w);
            if *d >= 0 && world.grid.tile(x, y).is_door() {
                doors.insert(i);
            }
        }
        if fronts.is_empty() {
            continue;
        }
        let far = flood(world, e.pos, world.grid.width * world.grid.height, |x, y| is_walkable(world, x, y));
        for f in &fronts {
            let d = i32::from(far[*f]);
            if d >= 0 {
                switch_steps = Some(switch_steps.map_or(d, |s| s.min(d)));
            }
        }
    }

    let partner_alive = if all.len() < 2 { None } else { Some(living.len() == all.len()) };
    let mut state = SquadState {
        situation: String::new(),
        members,
        player_seen_at: seen.then(|| pos(world.player.pos)),
        heard_shots_last_3s: heard,
        alarm_on: world.alarm.active,
        alarm_switch_steps: switch_steps,
        doors_within_8: doors.len(),
        partner_alive,
    };
    state.situation = situation(&state, all.len());
    DecisionRequest { state }
}
