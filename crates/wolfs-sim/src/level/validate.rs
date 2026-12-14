//! Reachability and soft-lock checks of a format-valid level (port of `src/level/validate.ts`).

use super::{
    LIGHT_MOUNT_MAX, LIGHT_MOUNT_MIN, LevelObject, ParsedLevel, PickupKind, Tile, footprint_in_tile, light_mount,
};
use crate::core::fl;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IssueCode {
    ExitUnreachable,
    KeyBehindOwnDoor,
    SecretUnreachable,
    NoExit,
    BossArenaInvalid,
    PatrolUnreachable,
    DoorNotFramed,
    LightNotOnWall,
    DecorInvalid,
}

impl IssueCode {
    /// The code as the TypeScript validator names it.
    pub fn name(self) -> &'static str {
        match self {
            IssueCode::ExitUnreachable => "EXIT_UNREACHABLE",
            IssueCode::KeyBehindOwnDoor => "KEY_BEHIND_OWN_DOOR",
            IssueCode::SecretUnreachable => "SECRET_UNREACHABLE",
            IssueCode::NoExit => "NO_EXIT",
            IssueCode::BossArenaInvalid => "BOSS_ARENA_INVALID",
            IssueCode::PatrolUnreachable => "PATROL_UNREACHABLE",
            IssueCode::DoorNotFramed => "DOOR_NOT_FRAMED",
            IssueCode::LightNotOnWall => "LIGHT_NOT_ON_WALL",
            IssueCode::DecorInvalid => "DECOR_INVALID",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ValidationIssue {
    pub code: IssueCode,
    pub message: String,
    pub at: Option<(i32, i32)>,
}

const DIRS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// Flags of the empty tiles that hold a solid decor object (decor on any other tile blocks nothing).
fn solid_decor_tiles(level: &ParsedLevel) -> Vec<u8> {
    let (w, h) = (level.width, level.height);
    let mut mask = vec![0u8; (w * h) as usize];
    for o in &level.source.objects {
        let LevelObject::Decor(d) = o else { continue };
        if !d.solid {
            continue;
        }
        let x = fl(d.x);
        let y = fl(d.y);
        if x >= 0 && y >= 0 && x < w && y < h && level.tile(x, y) == Tile::Empty {
            mask[(y * w + x) as usize] = 1;
        }
    }
    mask
}

/// 4-directional flood fill from (sx, sy) over tiles accepted by `passable` and not flagged in `blocked`. The start
/// tile always counts as visited.
fn flood(level: &ParsedLevel, sx: i32, sy: i32, passable: impl Fn(Tile) -> bool, blocked: &[u8]) -> Vec<u8> {
    let (w, h) = (level.width, level.height);
    let mut seen = vec![0u8; (w * h) as usize];
    let start = (sy * w + sx) as usize;
    let mut stack = vec![start];
    seen[start] = 1;
    while let Some(cur) = stack.pop() {
        let cur = cur as i32;
        let cx = cur % w;
        let cy = cur / w;
        for (dx, dy) in DIRS {
            let nx = cx + dx;
            let ny = cy + dy;
            if nx < 0 || ny < 0 || nx >= w || ny >= h {
                continue;
            }
            let ni = (ny * w + nx) as usize;
            if seen[ni] == 1 || blocked[ni] == 1 {
                continue;
            }
            if !passable(level.tiles[ni]) {
                continue;
            }
            seen[ni] = 1;
            stack.push(ni);
        }
    }
    seen
}

/// Player-passable predicate: secrets open, locked doors only with the matching key.
fn player_passable(brass: bool, iron: bool) -> impl Fn(Tile) -> bool {
    move |t| {
        matches!(t, Tile::Empty | Tile::Door | Tile::Pushwall)
            || (t == Tile::BrassDoor && brass)
            || (t == Tile::IronDoor && iron)
    }
}

fn enemy_passable(t: Tile) -> bool {
    matches!(t, Tile::Empty | Tile::Door)
}

fn is_reached(seen: &[u8], w: i32, h: i32, x: i32, y: i32) -> bool {
    x >= 0 && y >= 0 && x < w && y < h && seen[(y * w + x) as usize] == 1
}

fn issue(code: IssueCode, message: impl Into<String>, at: Option<(i32, i32)>) -> ValidationIssue {
    ValidationIssue { code, message: message.into(), at }
}

/// Short name of a decor sprite as the TypeScript level files spell it.
fn sprite_name(s: super::DecorSprite) -> &'static str {
    match s {
        super::DecorSprite::Table => "table",
        super::DecorSprite::Barrel => "barrel",
        super::DecorSprite::Locker => "locker",
        super::DecorSprite::Bunk => "bunk",
    }
}

/// Checks reachability and soft-lock conditions of a format-valid level. Pure; returns all issues in a deterministic
/// order (empty = valid).
pub fn validate_level(level: &ParsedLevel) -> Vec<ValidationIssue> {
    let (w, h) = (level.width, level.height);
    let tiles = &level.tiles;
    let source = &level.source;
    let mut issues = Vec::new();
    let decor = solid_decor_tiles(level);

    let key_tiles = |kind: PickupKind| -> Vec<usize> {
        source
            .objects
            .iter()
            .filter_map(|o| match o {
                LevelObject::Pickup { kind: k, x, y } if *k == kind => Some((fl(*y) * w + fl(*x)) as usize),
                _ => None,
            })
            .collect()
    };
    let brass_keys = key_tiles(PickupKind::BrassKey);
    let iron_keys = key_tiles(PickupKind::IronKey);

    let sx = fl(source.player.x);
    let sy = fl(source.player.y);

    // Fixed point: locked doors open once their key tile is reachable.
    let mut has_brass = false;
    let mut has_iron = false;
    let mut reach = flood(level, sx, sy, player_passable(has_brass, has_iron), &decor);
    loop {
        let next_brass = has_brass || brass_keys.iter().any(|&i| reach[i] == 1);
        let next_iron = has_iron || iron_keys.iter().any(|&i| reach[i] == 1);
        if next_brass == has_brass && next_iron == has_iron {
            break;
        }
        has_brass = next_brass;
        has_iron = next_iron;
        reach = flood(level, sx, sy, player_passable(has_brass, has_iron), &decor);
    }

    // Exit.
    if !tiles.contains(&Tile::Elevator) {
        issues.push(issue(IssueCode::NoExit, "Level has no elevator tile", None));
    } else {
        let mut exit_reachable = false;
        for (i, t) in tiles.iter().enumerate() {
            if exit_reachable {
                break;
            }
            if *t != Tile::Elevator {
                continue;
            }
            let x = i as i32 % w;
            let y = i as i32 / w;
            exit_reachable = DIRS.iter().any(|(dx, dy)| is_reached(&reach, w, h, x + dx, y + dy));
        }
        if !exit_reachable {
            issues.push(issue(IssueCode::ExitUnreachable, "No elevator is reachable from the player start", None));
        }
    }

    // Keys sealed behind their own door type.
    let check_keys = |kind: PickupKind, idxs: &[usize]| -> Vec<ValidationIssue> {
        let with_door = if kind == PickupKind::BrassKey {
            flood(level, sx, sy, player_passable(true, has_iron), &decor)
        } else {
            flood(level, sx, sy, player_passable(has_brass, true), &decor)
        };
        let name = if kind == PickupKind::BrassKey { "brassKey" } else { "ironKey" };
        let mut out = Vec::new();
        for &i in idxs {
            if reach[i] == 1 || with_door[i] != 1 {
                continue;
            }
            let x = i as i32 % w;
            let y = i as i32 / w;
            out.push(issue(
                IssueCode::KeyBehindOwnDoor,
                format!("{name} is only reachable through its own door"),
                Some((x, y)),
            ));
        }
        out
    };
    let mut key_issues = check_keys(PickupKind::BrassKey, &brass_keys);
    key_issues.extend(check_keys(PickupKind::IronKey, &iron_keys));
    // Stable sort by (y, x), like the TypeScript comparator.
    key_issues.sort_by_key(|i| {
        let (x, y) = i.at.unwrap_or((0, 0));
        (y, x)
    });
    issues.extend(key_issues);

    // Secrets that can never be touched.
    for (i, t) in tiles.iter().enumerate() {
        if *t != Tile::Pushwall {
            continue;
        }
        let x = i as i32 % w;
        let y = i as i32 / w;
        if !DIRS.iter().any(|(dx, dy)| is_reached(&reach, w, h, x + dx, y + dy)) {
            issues.push(issue(IssueCode::SecretUnreachable, "Pushwall has no reachable neighbour", Some((x, y))));
        }
    }

    // Boss arenas and enemy patrols, in object order.
    for o in &source.objects {
        match o {
            LevelObject::Boss { x, y, arena, .. } => {
                let bx = fl(*x);
                let by = fl(*y);
                let in_grid = arena.x0 >= 0 && arena.y0 >= 0 && arena.x1 < w && arena.y1 < h;
                let ordered = arena.x0 <= arena.x1 && arena.y0 <= arena.y1;
                let boss_inside = bx >= arena.x0 && bx <= arena.x1 && by >= arena.y0 && by <= arena.y1;
                if !(in_grid && ordered && boss_inside) {
                    issues.push(issue(
                        IssueCode::BossArenaInvalid,
                        "Boss arena is outside the grid, inverted, or does not contain the boss",
                        Some((bx, by)),
                    ));
                }
            }
            LevelObject::Enemy { x, y, patrol, .. } if !patrol.is_empty() => {
                let own = flood(level, fl(*x), fl(*y), enemy_passable, &decor);
                for wp in patrol {
                    let wx = fl(wp.x);
                    let wy = fl(wp.y);
                    let ok = is_reached(&own, w, h, wx, wy) && level.tile(wx, wy) == Tile::Empty;
                    if !ok {
                        issues.push(issue(
                            IssueCode::PatrolUnreachable,
                            "Patrol waypoint is not an empty tile reachable by the enemy",
                            Some((wx, wy)),
                        ));
                    }
                }
            }
            _ => {}
        }
    }

    // Doors must slide into a frame: solid frame tiles on both sides of one axis, a passage on the other.
    let is_frame = |x: i32, y: i32| -> bool {
        if x < 0 || y < 0 || x >= w || y >= h {
            return false;
        }
        matches!(level.tile(x, y), Tile::Wall | Tile::Elevator | Tile::AlarmSwitch)
    };
    for (i, t) in tiles.iter().enumerate() {
        if !t.is_door() {
            continue;
        }
        let x = i as i32 % w;
        let y = i as i32 / w;
        let ns = is_frame(x, y - 1) && is_frame(x, y + 1);
        let ew = is_frame(x - 1, y) && is_frame(x + 1, y);
        let ns_open = !is_frame(x, y - 1) && !is_frame(x, y + 1);
        let ew_open = !is_frame(x - 1, y) && !is_frame(x + 1, y);
        if !((ns && ew_open) || (ew && ns_open)) {
            issues.push(issue(
                IssueCode::DoorNotFramed,
                "Door needs wall tiles on both sides of one axis and a passage on the other",
                Some((x, y)),
            ));
        }
    }

    // Every lamp hangs on a wall: no free-standing lights.
    for o in &source.objects {
        let LevelObject::Light { x, y, .. } = o else { continue };
        if light_mount(level, *x, *y).is_some() {
            continue;
        }
        issues.push(issue(
            IssueCode::LightNotOnWall,
            format!(
                "Light must sit in an empty tile {LIGHT_MOUNT_MIN} to {LIGHT_MOUNT_MAX} tiles from the face of a wall, elevator or alarm switch tile"
            ),
            Some((fl(*x), fl(*y))),
        ));
    }

    // Decor stands on empty floor, and solid decor never on a tile something else needs, nor with a footprint
    // reaching out of its own tile.
    let mut taken = vec![0u8; (w * h) as usize];
    let mut take = |x: f64, y: f64| {
        let tx = fl(x);
        let ty = fl(y);
        if tx >= 0 && ty >= 0 && tx < w && ty < h {
            taken[(ty * w + tx) as usize] = 1;
        }
    };
    take(source.player.x, source.player.y);
    for o in &source.objects {
        match o {
            LevelObject::Enemy { x, y, patrol, .. } => {
                take(*x, *y);
                for wp in patrol {
                    take(wp.x, wp.y);
                }
            }
            LevelObject::Boss { x, y, .. } | LevelObject::Pickup { x, y, .. } => take(*x, *y),
            _ => {}
        }
    }
    for y in 0..h {
        for x in 0..w {
            if level.tile(x, y) != Tile::AlarmSwitch {
                continue;
            }
            let (xf, yf) = (f64::from(x), f64::from(y));
            take(xf + 1.5, yf + 0.5);
            take(xf + 0.5, yf + 1.5);
            take(xf - 0.5, yf + 0.5);
            take(xf + 0.5, yf - 0.5);
        }
    }
    for o in &source.objects {
        let LevelObject::Decor(d) = o else { continue };
        let x = fl(d.x);
        let y = fl(d.y);
        let name = sprite_name(d.sprite);
        let on_floor = x >= 0 && y >= 0 && x < w && y < h && level.tile(x, y) == Tile::Empty;
        if !on_floor {
            issues.push(issue(IssueCode::DecorInvalid, format!("Decor '{name}' must stand on an empty tile"), Some((x, y))));
        } else if d.solid && taken[(y * w + x) as usize] == 1 {
            issues.push(issue(
                IssueCode::DecorInvalid,
                format!(
                    "Solid decor '{name}' shares its tile with the player start, an enemy, a pickup, a patrol waypoint or an alarm switch front"
                ),
                Some((x, y)),
            ));
        } else if d.solid && !footprint_in_tile(d) {
            issues.push(issue(
                IssueCode::DecorInvalid,
                format!("Solid decor '{name}' footprint must stay inside its tile"),
                Some((x, y)),
            ));
        }
    }

    issues
}
