//! Levels: the text grid format, parsing, the runtime grid, decor footprints, lamp mounts and validation
//! (port of `src/level`).

pub mod data;
mod parse;
pub mod validate;

use crate::core::{Vec2, fl};
pub use parse::{LevelParseError, ParsedLevel, parse_level};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tile {
    Empty,
    Wall,
    Door,
    BrassDoor,
    IronDoor,
    Pushwall,
    Elevator,
    AlarmSwitch,
}

impl Tile {
    pub fn is_door(self) -> bool {
        matches!(self, Tile::Door | Tile::BrassDoor | Tile::IronDoor)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WallTex {
    Concrete,
    ConcreteSecret,
    Wood,
    Steel,
    Door,
    BrassDoor,
    IronDoor,
    Elevator,
    AlarmSwitch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Facing {
    N,
    E,
    S,
    W,
}

impl Facing {
    /// Angle of the facing: 0 = east, y grows south, so N is -PI/2.
    pub fn angle(self) -> f64 {
        use std::f64::consts::PI;
        match self {
            Facing::N => -PI / 2.0,
            Facing::E => 0.0,
            Facing::S => PI / 2.0,
            Facing::W => PI,
        }
    }
}

/// Facing of a decor object whose level entry gives none.
pub const DEFAULT_DECOR_FACING: Facing = Facing::S;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EnemyKind {
    Guard,
    Soldier,
    Dog,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PickupKind {
    Medkit,
    Ration,
    Ammo,
    Lmg,
    Hmg,
    BrassKey,
    IronKey,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DecorSprite {
    Table,
    Barrel,
    Locker,
    Bunk,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightColor {
    Warm,
    Red,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightMode {
    Steady,
    Flicker,
    Broken,
}

/// Inclusive tile bounds of a boss arena.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Arena {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl Arena {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x0 && x <= self.x1 && y >= self.y0 && y <= self.y1
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BossId {
    Ratzenhuber,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DecorObject {
    pub sprite: DecorSprite,
    pub x: f64,
    pub y: f64,
    pub solid: bool,
    /// The direction the object's front faces; turns its view and its footprint. `None` means `DEFAULT_DECOR_FACING`.
    pub facing: Option<Facing>,
}

impl DecorObject {
    pub fn facing(&self) -> Facing {
        self.facing.unwrap_or(DEFAULT_DECOR_FACING)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum LevelObject {
    Enemy { kind: EnemyKind, x: f64, y: f64, facing: Facing, patrol: Vec<Vec2> },
    Boss { id: BossId, x: f64, y: f64, facing: Facing, arena: Arena },
    Light { x: f64, y: f64, color: LightColor, mode: LightMode, alarm_only: bool },
    Pickup { kind: PickupKind, x: f64, y: f64 },
    Decor(DecorObject),
}

impl LevelObject {
    pub fn pos(&self) -> Vec2 {
        match self {
            LevelObject::Enemy { x, y, .. }
            | LevelObject::Boss { x, y, .. }
            | LevelObject::Light { x, y, .. }
            | LevelObject::Pickup { x, y, .. } => Vec2::new(*x, *y),
            LevelObject::Decor(d) => Vec2::new(d.x, d.y),
        }
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            LevelObject::Enemy { .. } => "enemy",
            LevelObject::Boss { .. } => "boss",
            LevelObject::Light { .. } => "light",
            LevelObject::Pickup { .. } => "pickup",
            LevelObject::Decor(_) => "decor",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlayerStart {
    pub x: f64,
    pub y: f64,
    pub facing: Facing,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LevelSource {
    pub id: String,
    pub name: String,
    pub grid: Vec<String>,
    pub objects: Vec<LevelObject>,
    pub player: PlayerStart,
}

/// Mutable runtime view of a level's tiles (doors open, pushwalls move). Owns a copy of the tile array.
#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    pub width: i32,
    pub height: i32,
    tiles: Vec<Tile>,
}

impl Grid {
    pub fn new(level: &ParsedLevel) -> Self {
        Self { width: level.width, height: level.height, tiles: level.tiles.clone() }
    }

    fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.width && y < self.height
    }

    /// Tile at integer coordinates; anything out of bounds is a wall.
    pub fn tile(&self, x: i32, y: i32) -> Tile {
        if !self.in_bounds(x, y) {
            return Tile::Wall;
        }
        self.tiles[(y * self.width + x) as usize]
    }

    /// Sets a tile; out-of-bounds writes are ignored.
    pub fn set_tile(&mut self, x: i32, y: i32, t: Tile) {
        if self.in_bounds(x, y) {
            self.tiles[(y * self.width + x) as usize] = t;
        }
    }

    pub fn tiles(&self) -> &[Tile] {
        &self.tiles
    }
}

// ---- Decor footprints --------------------------------------------------------------------------------------------

/// Floor footprint of each decor kind in tiles: `width` across the front, `depth` front to back (art frame widths
/// times the sprite pixel size).
pub fn decor_footprint(s: DecorSprite) -> (f64, f64) {
    match s {
        DecorSprite::Table => (0.6375, 0.375),
        DecorSprite::Barrel => (0.35625, 0.35625),
        DecorSprite::Locker => (0.4875, 0.2625),
        DecorSprite::Bunk => (0.9, 0.45),
    }
}

/// Contact tolerance for footprints.
pub const FOOTPRINT_EPS: f64 = 1e-9;

/// Axis-aligned rectangle in tile coordinates, x0 < x1 and y0 < y1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

/// The floor rectangle a decor object stands on, centred on (x, y): for facing N or S the width runs along x.
pub fn decor_rect(o: &DecorObject) -> Rect {
    let (width, depth) = decor_footprint(o.sprite);
    let ns = matches!(o.facing(), Facing::N | Facing::S);
    let hx = (if ns { width } else { depth }) / 2.0;
    let hy = (if ns { depth } else { width }) / 2.0;
    Rect { x0: o.x - hx, y0: o.y - hy, x1: o.x + hx, y1: o.y + hy }
}

/// True if the decor's footprint lies within its own tile (edges on the border allowed within FOOTPRINT_EPS).
pub fn footprint_in_tile(o: &DecorObject) -> bool {
    let r = decor_rect(o);
    let tx = o.x.floor();
    let ty = o.y.floor();
    r.x0 >= tx - FOOTPRINT_EPS
        && r.x1 <= tx + 1.0 + FOOTPRINT_EPS
        && r.y0 >= ty - FOOTPRINT_EPS
        && r.y1 <= ty + 1.0 + FOOTPRINT_EPS
}

// ---- Lamp mounts -------------------------------------------------------------------------------------------------

/// A lamp sits at most this far (tiles) from the face of the wall that carries it...
pub const LIGHT_MOUNT_MAX: f64 = 0.2;
/// ...and at least this far.
pub const LIGHT_MOUNT_MIN: f64 = 0.05;

/// The carrying face's outward normal (wall towards lamp) and the distance to that face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightMount {
    pub nx: i32,
    pub ny: i32,
    pub dist: f64,
}

/// The wall face a lamp at (x, y) is mounted on, or `None` for a free-standing lamp or one closer than
/// LIGHT_MOUNT_MIN to any carrying face. Ties go to the first face in the order +x, -x, +y, -y.
pub fn light_mount(level: &ParsedLevel, x: f64, y: f64) -> Option<LightMount> {
    let (w, h) = (level.width, level.height);
    let tx = fl(x);
    let ty = fl(y);
    if tx < 0 || ty < 0 || tx >= w || ty >= h || level.tile(tx, ty) != Tile::Empty {
        return None;
    }
    let mut best: Option<LightMount> = None;
    for (nx, ny) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        let wx = tx - nx;
        let wy = ty - ny;
        if wx < 0 || wy < 0 || wx >= w || wy >= h {
            continue;
        }
        if !matches!(level.tile(wx, wy), Tile::Wall | Tile::Elevator | Tile::AlarmSwitch) {
            continue;
        }
        let (txf, tyf) = (f64::from(tx), f64::from(ty));
        let dist = if nx > 0 {
            x - txf
        } else if nx < 0 {
            txf + 1.0 - x
        } else if ny > 0 {
            y - tyf
        } else {
            tyf + 1.0 - y
        };
        if dist < LIGHT_MOUNT_MIN - 1e-9 {
            return None;
        }
        if dist > LIGHT_MOUNT_MAX + 1e-9 {
            continue;
        }
        if best.is_none_or(|b| dist < b.dist) {
            best = Some(LightMount { nx, ny, dist });
        }
    }
    best
}
