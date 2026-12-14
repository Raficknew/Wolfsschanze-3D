use std::fmt;

use super::{LevelObject, LevelSource, Rect, Tile, WallTex, decor_rect};
use crate::core::{Vec2, fl};

/// A parsed level. Immutable once built; the per-level lookups the simulation needs (decor footprints by tile,
/// solid decor tiles, the tiles in front of alarm switches) are computed here once.
#[derive(Clone, Debug, PartialEq)]
pub struct ParsedLevel {
    pub source: LevelSource,
    pub width: i32,
    pub height: i32,
    pub tiles: Vec<Tile>,
    /// Wall texture per tile; Concrete for '#', ConcreteSecret for 'P'.
    pub tex: Vec<WallTex>,
    /// Footprints of solid decor, indexed by every tile they overlap (decor whose centre is not on an empty tile is
    /// left out: it blocks nothing).
    pub(crate) decor_index: Vec<Vec<Rect>>,
    /// 1 on tiles holding solid decor (any tile type), for planning.
    pub(crate) solid_decor: Vec<u8>,
    /// Centres of the empty tiles 4-adjacent to an alarm switch, row-major.
    pub(crate) switch_fronts: Vec<Vec2>,
}

impl ParsedLevel {
    pub fn tile(&self, x: i32, y: i32) -> Tile {
        self.tiles[(y * self.width + x) as usize]
    }

    pub fn in_grid(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.width && y < self.height
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LevelParseError {
    pub message: String,
    pub x: i32,
    pub y: i32,
}

impl fmt::Display for LevelParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (x={}, y={})", self.message, self.x, self.y)
    }
}

impl std::error::Error for LevelParseError {}

fn legend(ch: char) -> Option<(Tile, WallTex)> {
    Some(match ch {
        '.' => (Tile::Empty, WallTex::Concrete),
        '#' => (Tile::Wall, WallTex::Concrete),
        'W' => (Tile::Wall, WallTex::Wood),
        'S' => (Tile::Wall, WallTex::Steel),
        'D' => (Tile::Door, WallTex::Door),
        'B' => (Tile::BrassDoor, WallTex::BrassDoor),
        'I' => (Tile::IronDoor, WallTex::IronDoor),
        'P' => (Tile::Pushwall, WallTex::ConcreteSecret),
        'E' => (Tile::Elevator, WallTex::Elevator),
        'A' => (Tile::AlarmSwitch, WallTex::AlarmSwitch),
        _ => return None,
    })
}

/// Characters allowed on the outer border: solid and not openable.
fn border_char(ch: char) -> bool {
    matches!(ch, '#' | 'W' | 'S' | 'E' | 'A')
}

fn err(message: impl Into<String>, x: i32, y: i32) -> LevelParseError {
    LevelParseError { message: message.into(), x, y }
}

/// Parses a text level into flat tile/texture arrays.
pub fn parse_level(src: LevelSource) -> Result<ParsedLevel, LevelParseError> {
    let height = src.grid.len() as i32;
    if height == 0 {
        return Err(err("Empty grid", 0, 0));
    }
    let width = src.grid[0].chars().count() as i32;
    if width == 0 {
        return Err(err("Empty grid", 0, 0));
    }
    let mut tiles = Vec::with_capacity((width * height) as usize);
    let mut tex = Vec::with_capacity((width * height) as usize);
    for (y, row) in src.grid.iter().enumerate() {
        let y = y as i32;
        let chars: Vec<char> = row.chars().collect();
        if chars.len() as i32 != width {
            return Err(err(format!("Ragged row: length {}, expected {}", chars.len(), width), chars.len() as i32, y));
        }
        for (x, &ch) in chars.iter().enumerate() {
            let x = x as i32;
            let Some((t, tx)) = legend(ch) else {
                return Err(err(format!("Unknown grid char '{ch}'"), x, y));
            };
            let on_border = x == 0 || y == 0 || x == width - 1 || y == height - 1;
            if on_border && !border_char(ch) {
                return Err(err(format!("Open border tile '{ch}'"), x, y));
            }
            tiles.push(t);
            tex.push(tx);
        }
    }

    let require_empty = |what: &str, px: f64, py: f64| -> Result<(), LevelParseError> {
        let tx = fl(px);
        let ty = fl(py);
        if !(tx >= 0 && tx < width && ty >= 0 && ty < height) {
            return Err(err(format!("{what} outside the grid"), tx, ty));
        }
        if tiles[(ty * width + tx) as usize] != Tile::Empty {
            return Err(err(format!("{what} inside a non-empty tile"), tx, ty));
        }
        Ok(())
    };
    require_empty("Player start", src.player.x, src.player.y)?;
    for o in &src.objects {
        let p = o.pos();
        require_empty(&format!("Object '{}'", o.type_name()), p.x, p.y)?;
    }

    let mut level = ParsedLevel {
        source: src,
        width,
        height,
        tiles,
        tex,
        decor_index: Vec::new(),
        solid_decor: Vec::new(),
        switch_fronts: Vec::new(),
    };
    level.decor_index = build_decor_index(&level);
    level.solid_decor = build_solid_decor(&level);
    level.switch_fronts = build_switch_fronts(&level);
    Ok(level)
}

fn build_decor_index(level: &ParsedLevel) -> Vec<Vec<Rect>> {
    let (w, h) = (level.width, level.height);
    let mut index: Vec<Vec<Rect>> = vec![Vec::new(); (w * h) as usize];
    for o in &level.source.objects {
        let LevelObject::Decor(d) = o else { continue };
        if !d.solid {
            continue;
        }
        let cx = fl(d.x);
        let cy = fl(d.y);
        if cx < 0 || cy < 0 || cx >= w || cy >= h || level.tile(cx, cy) != Tile::Empty {
            continue;
        }
        let r = decor_rect(d);
        let tx1 = (w - 1).min(r.x1.ceil() as i32 - 1);
        let ty1 = (h - 1).min(r.y1.ceil() as i32 - 1);
        for ty in 0.max(fl(r.y0))..=ty1 {
            for tx in 0.max(fl(r.x0))..=tx1 {
                index[(ty * w + tx) as usize].push(r);
            }
        }
    }
    index
}

fn build_solid_decor(level: &ParsedLevel) -> Vec<u8> {
    let mut m = vec![0u8; (level.width * level.height) as usize];
    for o in &level.source.objects {
        let LevelObject::Decor(d) = o else { continue };
        if !d.solid {
            continue;
        }
        let x = fl(d.x);
        let y = fl(d.y);
        if level.in_grid(x, y) {
            m[(y * level.width + x) as usize] = 1;
        }
    }
    m
}

fn build_switch_fronts(level: &ParsedLevel) -> Vec<Vec2> {
    let (w, h) = (level.width, level.height);
    let mut front = vec![false; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            if level.tile(x, y) != Tile::AlarmSwitch {
                continue;
            }
            for (nx, ny) in [(x + 1, y), (x, y + 1), (x - 1, y), (x, y - 1)] {
                if level.in_grid(nx, ny) && level.tile(nx, ny) == Tile::Empty {
                    front[(ny * w + nx) as usize] = true;
                }
            }
        }
    }
    front
        .iter()
        .enumerate()
        .filter(|(_, f)| **f)
        .map(|(i, _)| {
            let i = i as i32;
            Vec2::new(f64::from(i % w) + 0.5, f64::from(i / w) + 0.5)
        })
        .collect()
}
