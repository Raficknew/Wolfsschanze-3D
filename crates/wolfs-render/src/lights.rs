//! Lamps: their per-frame intensity (flicker, broken, alarm; a port of the TypeScript `lightIntensity`) and, per
//! tile, the short list of lamps that can reach it. The shader loops over a tile's list and tests each lamp's
//! visibility with a DDA through the live tile grid, so walls, closed doors and moving pushwalls cast shadows.

use wolfs_sim::core::fl;
use wolfs_sim::level::{LevelObject, LightColor, LightMode, ParsedLevel, Tile};
use wolfs_sim::sim::World;

/// Lamps per tile the shader looks at.
pub const LIGHTS_PER_TILE: usize = 12;
/// Reach of a lamp in tiles; the shader fades every lamp to zero here.
pub const LIGHT_RANGE: f64 = 7.5;
/// Lamps the uniform buffer holds.
pub const MAX_LIGHTS: usize = 96;
/// Marker for an empty slot in a tile's list.
pub const NO_LIGHT: u8 = 255;

/// While the alarm is on, warm lamps shine at this fraction of their calm intensity.
pub const ALARM_WARM_LEVEL: f64 = 0.25;
const ALARM_PULSE_HZ: f64 = 0.5;
const ALARM_PULSE_FLOOR: f64 = 0.5;

/// A lamp of the level, in light-object order (its index is the sim's light id).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    pub id: usize,
    pub x: f64,
    pub y: f64,
    /// Height in wall heights: warm 0.9, red 0.6.
    pub z: f64,
    pub red: bool,
    pub mode: LightMode,
    pub alarm_only: bool,
    /// Peak brightness. In black and white the red alarm lamps lose their colour, so they are given enough power to
    /// still sweep the room with light when they pulse.
    pub power: f64,
}

pub fn lamps(level: &ParsedLevel) -> Vec<Lamp> {
    let mut out = Vec::new();
    for o in &level.source.objects {
        if let LevelObject::Light { x, y, color, mode, alarm_only } = o {
            let red = *color == LightColor::Red;
            out.push(Lamp {
                id: out.len(),
                x: *x,
                y: *y,
                z: if red { 0.6 } else { 0.9 },
                red,
                mode: *mode,
                alarm_only: *alarm_only,
                power: if red { 5.0 } else { 3.4 },
            });
        }
    }
    out
}

fn hash(n: f64) -> f64 {
    let s = (n * 127.1).sin() * 43758.5453;
    s - s.floor()
}

/// Flicker factor in (0, 1]: pure function of time, light id and amount.
fn flick(t: f64, i: f64, amt: f64) -> f64 {
    let f = (t * 14.0).floor();
    let mut v = 1.0 - amt * 0.25 * hash(f + i * 3.1);
    let burst = hash((t * 0.7).floor() + i * 5.7) < amt * 0.6;
    if burst && hash(f * 0.37 + i * 17.3) < 0.5 {
        v *= 0.08;
    }
    v
}

/// Intensity of a lamp this frame: 0 when broken, flicker for faulty lamps, a 0.5 Hz pulse for alarm lamps (off while
/// the alarm is off), warm lamps at ALARM_WARM_LEVEL while it is on.
pub fn intensity(l: &Lamp, broken: bool, alarm: bool, t: f64) -> f64 {
    if l.mode == LightMode::Broken || broken {
        return 0.0;
    }
    if l.alarm_only && !alarm {
        return 0.0;
    }
    let amt = if l.mode == LightMode::Flicker {
        0.9
    } else if l.alarm_only {
        0.0
    } else {
        0.1
    };
    let mut v = flick(t, l.id as f64, amt);
    if l.alarm_only {
        let mid = (1.0 + ALARM_PULSE_FLOOR) / 2.0;
        v *= mid + (1.0 - mid) * (2.0 * std::f64::consts::PI * ALARM_PULSE_HZ * t + l.id as f64 * 0.9).sin();
    }
    if alarm && !l.alarm_only { v * l.power * ALARM_WARM_LEVEL } else { v * l.power }
}

/// Intensities of every lamp for this frame, in lamp order.
pub fn frame_intensities(lamps: &[Lamp], world: &World, t: f64) -> Vec<f64> {
    lamps.iter().map(|l| intensity(l, world.lights.get(l.id).is_some_and(|s| s.broken), world.alarm.active, t)).collect()
}

/// True if a tile stops light in the level as built (walls, elevator, switch, pushwalls in place; doors count as open
/// here, the shader closes them per frame).
fn static_blocks(level: &ParsedLevel, x: i32, y: i32) -> bool {
    !level.in_grid(x, y) || matches!(level.tile(x, y), Tile::Wall | Tile::Elevator | Tile::AlarmSwitch | Tile::Pushwall)
}

/// Grid DDA from a to b; true if no blocking tile lies between (the end tiles do not block).
pub fn clear_line(blocks: &dyn Fn(i32, i32) -> bool, a: (f64, f64), b: (f64, f64)) -> bool {
    let (mut tx, mut ty) = (fl(a.0), fl(a.1));
    let (ex, ey) = (fl(b.0), fl(b.1));
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let sx = if dx > 0.0 { 1 } else { -1 };
    let sy = if dy > 0.0 { 1 } else { -1 };
    let ddx = if dx == 0.0 { f64::INFINITY } else { (1.0 / dx).abs() };
    let ddy = if dy == 0.0 { f64::INFINITY } else { (1.0 / dy).abs() };
    let mut tmx = if dx == 0.0 { f64::INFINITY } else if dx > 0.0 { (f64::from(tx) + 1.0 - a.0) * ddx } else { (a.0 - f64::from(tx)) * ddx };
    let mut tmy = if dy == 0.0 { f64::INFINITY } else if dy > 0.0 { (f64::from(ty) + 1.0 - a.1) * ddy } else { (a.1 - f64::from(ty)) * ddy };
    let mut budget = (ex - tx).abs() + (ey - ty).abs() + 2;
    while (tx != ex || ty != ey) && budget > 0 {
        budget -= 1;
        if tmx < tmy {
            tx += sx;
            tmx += ddx;
        } else {
            ty += sy;
            tmy += ddy;
        }
        if (tx != ex || ty != ey) && blocks(tx, ty) {
            return false;
        }
    }
    true
}

/// For every tile, up to LIGHTS_PER_TILE lamps (nearest first) that are within LIGHT_RANGE of some part of the tile
/// and that see one of nine sample points of it through the static grid. Row-major, NO_LIGHT padded.
pub fn tile_lists(level: &ParsedLevel, lamps: &[Lamp]) -> Vec<[u8; LIGHTS_PER_TILE]> {
    let (w, h) = (level.width, level.height);
    let blocks = |x: i32, y: i32| static_blocks(level, x, y);
    let mut out = vec![[NO_LIGHT; LIGHTS_PER_TILE]; (w * h) as usize];
    for ty in 0..h {
        for tx in 0..w {
            let (fx, fy) = (f64::from(tx), f64::from(ty));
            // Walls get the lists of the open tiles their faces look into; a solid tile itself needs none except as
            // the start of a face lookup, which the shader does from the open side.
            let mut cand: Vec<(f64, usize)> = Vec::new();
            for l in lamps {
                let nx = l.x.clamp(fx, fx + 1.0);
                let ny = l.y.clamp(fy, fy + 1.0);
                let d = ((l.x - nx).powi(2) + (l.y - ny).powi(2)).sqrt();
                if d > LIGHT_RANGE {
                    continue;
                }
                let seen = [0.05, 0.5, 0.95].iter().any(|&sx| {
                    [0.05, 0.5, 0.95].iter().any(|&sy| clear_line(&blocks, (fx + sx, fy + sy), (l.x, l.y)))
                });
                if seen {
                    let dc = ((l.x - fx - 0.5).powi(2) + (l.y - fy - 0.5).powi(2)).sqrt();
                    cand.push((dc, l.id));
                }
            }
            cand.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let slot = &mut out[(ty * w + tx) as usize];
            for (k, (_, id)) in cand.iter().take(LIGHTS_PER_TILE).enumerate() {
                slot[k] = (*id).min(254) as u8;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use wolfs_sim::level::{data, parse_level};

    #[test]
    fn broken_and_idle_alarm_lamps_are_dark() {
        let l = Lamp { id: 0, x: 0.0, y: 0.0, z: 0.9, red: false, mode: LightMode::Broken, alarm_only: false, power: 2.0 };
        assert_eq!(intensity(&l, false, false, 1.0), 0.0);
        let red = Lamp { mode: LightMode::Steady, alarm_only: true, red: true, ..l };
        assert_eq!(intensity(&red, false, false, 1.0), 0.0);
        assert!(intensity(&red, false, true, 1.0) > 0.0);
    }

    #[test]
    fn warm_lamps_dim_to_a_quarter_in_alarm() {
        let l = Lamp { id: 3, x: 0.0, y: 0.0, z: 0.9, red: false, mode: LightMode::Steady, alarm_only: false, power: 2.0 };
        let calm = intensity(&l, false, false, 2.0);
        let alarm = intensity(&l, false, true, 2.0);
        assert!((alarm - calm * ALARM_WARM_LEVEL).abs() < 1e-12);
    }

    #[test]
    fn walls_keep_lamps_out_of_other_rooms() {
        let level = parse_level(data::level_1()).unwrap();
        let ls = lamps(&level);
        let lists = tile_lists(&level, &ls);
        // The start cellar (1-4 / 24-27) must not list a lamp of the guard room (15-21 / 22-27) behind the wall.
        let cellar = lists[(25 * level.width + 2) as usize];
        for id in cellar.iter().filter(|&&i| i != NO_LIGHT) {
            let l = &ls[*id as usize];
            assert!(l.x < 14.0, "lamp {} at ({}, {}) leaks into the cellar", l.id, l.x, l.y);
        }
        assert!(cellar.iter().any(|&i| i != NO_LIGHT), "the cellar has its own lamp");
    }
}
