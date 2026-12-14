//! Geometry: the static level mesh (floor, ceiling, wall faces), the moving parts rebuilt every frame (door slabs,
//! pushwall blocks) and billboard quads. World coordinates: x east, y south, h up in wall heights.

use bytemuck::{Pod, Zeroable};

use crate::camera::Camera;
use crate::sprites::{Atlas, Billboard};
use crate::textures::{Layer, layer_of};
use wolfs_sim::level::{ParsedLevel, Tile};
use wolfs_sim::sim::World;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable, PartialEq)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub uv: [f32; 2],
    pub normal: [f32; 3],
    /// Texture array layer (world) or 0 (billboards).
    pub layer: f32,
    /// Surface id for the outline pass.
    pub sid: f32,
}

/// Surface ids: floor, ceiling, walls by facing, door slabs. Billboards use 40 and up.
pub mod sid {
    pub const FLOOR: f32 = 1.0;
    pub const CEILING: f32 = 2.0;
    pub const DOOR: f32 = 7.0;
    pub const WEAPON: f32 = 30.0;

    /// Walls facing +x, -x, +y, -y.
    pub fn wall(nx: i32, ny: i32) -> f32 {
        match (nx, ny) {
            (1, 0) => 3.0,
            (-1, 0) => 4.0,
            (0, 1) => 5.0,
            _ => 6.0,
        }
    }
}

/// Two triangles for a quad whose corners go round its face; the winding is fixed so that the face is front-facing
/// (clockwise on screen, see the pipelines) when seen from the side `n` points to.
fn quad(out: &mut Vec<Vertex>, p: [[f32; 3]; 4], uv: [[f32; 2]; 4], n: [f32; 3], layer: f32, sid: f32) {
    let e1 = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
    let e2 = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
    let cr = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
    let along = cr[0] * n[0] + cr[1] * n[1] + cr[2] * n[2];
    let order: [usize; 6] = if along >= 0.0 { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] };
    for i in order {
        out.push(Vertex { pos: p[i], uv: uv[i], normal: n, layer, sid });
    }
}

/// True for tiles the static mesh treats as solid blocks.
fn static_solid(t: Tile) -> bool {
    matches!(t, Tile::Wall | Tile::Elevator | Tile::AlarmSwitch)
}

/// A vertical face on the border of tile (tx, ty) towards the neighbour in direction (nx, ny), seen from that
/// neighbour; `u` runs to the right as a viewer facing the face sees it.
#[allow(clippy::too_many_arguments)]
pub fn wall_face(out: &mut Vec<Vertex>, fx: f32, fy: f32, nx: i32, ny: i32, layer: f32, sid: f32, u0: f32) {
    // Centre of the face and the direction to the viewer's right: (n.y, -n.x).
    let (cx, cy) = (fx + 0.5 + nx as f32 * 0.5, fy + 0.5 + ny as f32 * 0.5);
    let (rx, ry) = (ny as f32, -nx as f32);
    let l = [cx - rx * 0.5, cy - ry * 0.5];
    let r = [cx + rx * 0.5, cy + ry * 0.5];
    let n = [nx as f32, ny as f32, 0.0];
    quad(
        out,
        [[l[0], l[1], 1.0], [r[0], r[1], 1.0], [r[0], r[1], 0.0], [l[0], l[1], 0.0]],
        [[u0, 0.0], [u0 + 1.0, 0.0], [u0 + 1.0, 1.0], [u0, 1.0]],
        n,
        layer,
        sid,
    );
}

/// Floor, ceiling and every wall face of the level as built. Doors and pushwalls are dynamic (see `dynamic`).
pub fn build_static(level: &ParsedLevel) -> Vec<Vertex> {
    let mut out = Vec::new();
    let (w, h) = (level.width, level.height);
    for ty in 0..h {
        for tx in 0..w {
            let t = level.tile(tx, ty);
            let (fx, fy) = (tx as f32, ty as f32);
            if static_solid(t) {
                let layer = layer_of(level.tex[(ty * w + tx) as usize]) as u32 as f32;
                for (nx, ny) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let (ax, ay) = (tx + nx, ty + ny);
                    if !level.in_grid(ax, ay) || static_solid(level.tile(ax, ay)) {
                        continue;
                    }
                    // The jambs of a door cell show the frame.
                    let l = if level.tile(ax, ay).is_door() { Layer::DoorFrame as u32 as f32 } else { layer };
                    wall_face(&mut out, fx, fy, nx, ny, l, sid::wall(nx, ny), 0.0);
                }
            } else {
                let uv = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
                quad(
                    &mut out,
                    [[fx, fy, 0.0], [fx + 1.0, fy, 0.0], [fx + 1.0, fy + 1.0, 0.0], [fx, fy + 1.0, 0.0]],
                    uv,
                    [0.0, 0.0, 1.0],
                    Layer::Floor as u32 as f32,
                    sid::FLOOR,
                );
                quad(
                    &mut out,
                    [[fx, fy, 1.0], [fx + 1.0, fy, 1.0], [fx + 1.0, fy + 1.0, 1.0], [fx, fy + 1.0, 1.0]],
                    uv,
                    [0.0, 0.0, -1.0],
                    Layer::Ceiling as u32 as f32,
                    sid::CEILING,
                );
            }
        }
    }
    out
}

/// True when a door's slab runs along y (plane x = tx + 0.5): both its N and S neighbours are solid, as in the
/// TypeScript renderer and hitscan.
pub fn door_plane_x(grid_tile: impl Fn(i32, i32) -> Tile, tx: i32, ty: i32) -> bool {
    grid_tile(tx, ty - 1) != Tile::Empty && grid_tile(tx, ty + 1) != Tile::Empty
}

/// Door slabs (both sides, sliding into the wall by `open`) and moving or resting pushwall blocks.
pub fn build_dynamic(world: &World) -> Vec<Vertex> {
    let mut out = Vec::new();
    let level = &world.level;
    for d in &world.doors {
        if d.open >= 1.0 {
            continue;
        }
        let layer = layer_of(level.tex[(d.y * level.width + d.x) as usize]) as u32 as f32;
        let along_y = door_plane_x(|x, y| world.grid.tile(x, y), d.x, d.y);
        let (fx, fy) = (d.x as f32, d.y as f32);
        let o = d.open as f32;
        // The slab covers the part of the plane from `o` to 1 (texture anchored to the slab: u - open).
        for side in [1.0f32, -1.0] {
            if along_y {
                let x = fx + 0.5;
                let (y0, y1) = (fy + o, fy + 1.0);
                let n = [side, 0.0, 0.0];
                // u to the viewer's right; for the +x side right is +y... see wall_face: right = (n.y, -n.x).
                let ru = -side; // y direction of "right"
                let (ya, yb) = if ru > 0.0 { (y0, y1) } else { (y1, y0) };
                let (ua, ub) = if ru > 0.0 { (0.0, 1.0 - o) } else { (1.0 - o, 0.0) };
                quad(&mut out, [[x, ya, 1.0], [x, yb, 1.0], [x, yb, 0.0], [x, ya, 0.0]], [[ua, 0.0], [ub, 0.0], [ub, 1.0], [ua, 1.0]], n, layer, sid::DOOR);
            } else {
                let y = fy + 0.5;
                let (x0, x1) = (fx + o, fx + 1.0);
                let n = [0.0, side, 0.0];
                let ru = side; // x direction of "right" = n.y
                let (xa, xb) = if ru > 0.0 { (x0, x1) } else { (x1, x0) };
                let (ua, ub) = if ru > 0.0 { (0.0, 1.0 - o) } else { (1.0 - o, 0.0) };
                quad(&mut out, [[xa, y, 1.0], [xb, y, 1.0], [xb, y, 0.0], [xa, y, 0.0]], [[ua, 0.0], [ub, 0.0], [ub, 1.0], [ua, 1.0]], n, layer, sid::DOOR);
            }
        }
    }
    for pw in &world.pushwalls {
        let bx = pw.x as f32 + pw.dx as f32 * pw.offset as f32;
        let by = pw.y as f32 + pw.dy as f32 * pw.offset as f32;
        for (nx, ny) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            wall_face(&mut out, bx, by, nx, ny, Layer::ConcreteSecret as u32 as f32, sid::wall(nx, ny), 0.0);
        }
    }
    out
}

/// Camera-facing quads for the billboards, standing on (x, y) with their bottom at `bottom`.
pub fn build_billboards(list: &[Billboard], atlas: &Atlas, cam: &Camera) -> Vec<Vertex> {
    let mut out = Vec::with_capacity(list.len() * 6);
    let (rx, ry) = cam.right();
    let (dx, dy) = cam.dir();
    for b in list {
        let Some(f) = atlas.frames.get(&b.key) else { continue };
        let hw = f.world_w as f64 / 2.0;
        let (lx, ly) = (b.x - rx * hw, b.y - ry * hw);
        let (qx, qy) = (b.x + rx * hw, b.y + ry * hw);
        let (h0, h1) = (b.bottom as f32, (b.bottom + f.world_h as f64) as f32);
        let [u0, v0, u1, v1] = f.uv;
        let (ul, ur) = if b.mirror { (u1, u0) } else { (u0, u1) };
        quad(
            &mut out,
            [[lx as f32, ly as f32, h1], [qx as f32, qy as f32, h1], [qx as f32, qy as f32, h0], [lx as f32, ly as f32, h0]],
            [[ul, v0], [ur, v0], [ur, v1], [ul, v1]],
            [-dx as f32, -dy as f32, 0.0],
            0.0,
            b.sid as f32,
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;
    use wolfs_sim::level::{data, parse_level};

    #[test]
    fn static_mesh_has_floor_ceiling_and_exposed_faces_only() {
        let level = parse_level(data::test_level()).unwrap();
        let mesh = build_static(&level);
        let open = level.tiles.iter().filter(|t| !static_solid(**t)).count();
        let mut faces = 0;
        for y in 0..level.height {
            for x in 0..level.width {
                if !static_solid(level.tile(x, y)) {
                    continue;
                }
                for (nx, ny) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    if level.in_grid(x + nx, y + ny) && !static_solid(level.tile(x + nx, y + ny)) {
                        faces += 1;
                    }
                }
            }
        }
        assert_eq!(mesh.len(), (open * 2 + faces) * 6);
    }

    #[test]
    fn door_plane_follows_the_typescript_rule() {
        let level = parse_level(data::level_1()).unwrap();
        let world = wolfs_sim::sim::create_world(Rc::new(level), 1, &wolfs_sim::sim::default_loadout());
        // Door (5,25) between the cellar and the knife corridor: walls N and S, so the slab runs along y.
        assert!(door_plane_x(|x, y| world.grid.tile(x, y), 5, 25));
        // Door (19,18) in the hub's north wall: open N and S, slab along x.
        assert!(!door_plane_x(|x, y| world.grid.tile(x, y), 19, 18));
    }

    #[test]
    fn closed_doors_and_pushwalls_make_dynamic_geometry() {
        let level = parse_level(data::level_1()).unwrap();
        let doors = level.tiles.iter().filter(|t| t.is_door()).count();
        let pushwalls = level.tiles.iter().filter(|t| **t == Tile::Pushwall).count();
        let world = wolfs_sim::sim::create_world(Rc::new(level), 1, &wolfs_sim::sim::default_loadout());
        assert_eq!(build_dynamic(&world).len(), (doors * 2 + pushwalls * 4) * 6);
    }

    #[test]
    fn wall_faces_wind_front_facing_towards_their_normal() {
        let mut v = Vec::new();
        wall_face(&mut v, 3.0, 3.0, 1, 0, 0.0, 3.0, 0.0);
        // Seen from (5, 3.5) looking west, the first triangle must be clockwise on screen.
        let cam = Camera { x: 5.0, y: 3.5, angle: std::f64::consts::PI, z: 0.5, roll: 0.0 };
        let s: Vec<(f64, f64)> = v[..3]
            .iter()
            .map(|p| {
                let c = cam.clip(p.pos[0] as f64, p.pos[1] as f64, p.pos[2] as f64);
                (c[0] / c[3], c[1] / c[3])
            })
            .collect();
        let area = (s[1].0 - s[0].0) * (s[2].1 - s[0].1) - (s[2].0 - s[0].0) * (s[1].1 - s[0].1);
        assert!(area < 0.0, "clockwise in NDC (y up) means negative signed area");
    }
}
