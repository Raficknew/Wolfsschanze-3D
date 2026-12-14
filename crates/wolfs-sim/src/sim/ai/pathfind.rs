//! Port of `src/sim/ai/pathfind.ts` (solid decor tiles live in ParsedLevel::solid_decor).
use crate::core::{Vec2, fl};
use crate::level::Tile;
use crate::sim::World;
use crate::sim::doors::{door_at, is_passable};
use crate::sim::tuning::DOOR_PASSABLE_OPEN;

const SQRT2: f64 = std::f64::consts::SQRT_2;

/// Neighbour offsets in a fixed order (orthogonals first): part of the deterministic tie-breaking.
const DIRS: [(i32, i32); 8] = [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 1), (-1, 1), (-1, -1), (1, -1)];

fn solid_decor_at(world: &World, x: i32, y: i32) -> u8 {
    world.level.solid_decor[(y * world.grid.width + x) as usize]
}

/// Walkable for planning: empty floor that is not solid decor or under a moving pushwall, an unlocked door in any
/// state, or a locked door currently open at least DOOR_PASSABLE_OPEN. (x, y) must be in the grid.
fn walkable_tile(world: &World, x: i32, y: i32) -> bool {
    match world.grid.tile(x, y) {
        Tile::Empty => solid_decor_at(world, x, y) == 0 && is_passable(world, x, y),
        Tile::Door => true,
        Tile::BrassDoor | Tile::IronDoor => door_at(world, x, y).is_some_and(|d| world.doors[d].open >= DOOR_PASSABLE_OPEN),
        _ => false,
    }
}

/// Unwalkable for planning only because it holds solid decor. (x, y) must be in the grid.
fn decor_only_tile(world: &World, x: i32, y: i32) -> bool {
    solid_decor_at(world, x, y) == 1 && world.grid.tile(x, y) == Tile::Empty && is_passable(world, x, y)
}

fn in_grid(world: &World, x: i32, y: i32) -> bool {
    x >= 0 && y >= 0 && x < world.grid.width && y < world.grid.height
}

/// decor_only_tile for a tile in the grid; anything outside the grid is not.
pub fn is_decor_only_tile(world: &World, x: i32, y: i32) -> bool {
    in_grid(world, x, y) && decor_only_tile(world, x, y)
}

/// Walkable for planning (see walkable_tile); anything outside the grid is not.
pub fn is_walkable(world: &World, x: i32, y: i32) -> bool {
    in_grid(world, x, y) && walkable_tile(world, x, y)
}

/// Binary min-heap of node indices ordered by (f, h, insertion order), exactly as the TS OpenList.
struct OpenList {
    nodes: Vec<usize>,
    f: Vec<f64>,
    h: Vec<f64>,
    seq: Vec<u64>,
    counter: u64,
}

impl OpenList {
    fn new() -> Self {
        Self { nodes: Vec::new(), f: Vec::new(), h: Vec::new(), seq: Vec::new(), counter: 0 }
    }

    fn len(&self) -> usize {
        self.nodes.len()
    }

    fn push(&mut self, node: usize, f: f64, h: f64) {
        self.nodes.push(node);
        self.f.push(f);
        self.h.push(h);
        self.seq.push(self.counter);
        self.counter += 1;
        let mut i = self.nodes.len() - 1;
        while i > 0 {
            let parent = (i - 1) >> 1;
            if !self.less(i, parent) {
                break;
            }
            self.swap(i, parent);
            i = parent;
        }
    }

    fn pop(&mut self) -> usize {
        let top = self.nodes[0];
        let last = self.nodes.len() - 1;
        self.swap(0, last);
        self.nodes.pop();
        self.f.pop();
        self.h.pop();
        self.seq.pop();
        let mut i = 0;
        loop {
            let l = 2 * i + 1;
            let r = l + 1;
            let mut m = i;
            if l < self.nodes.len() && self.less(l, m) {
                m = l;
            }
            if r < self.nodes.len() && self.less(r, m) {
                m = r;
            }
            if m == i {
                break;
            }
            self.swap(i, m);
            i = m;
        }
        top
    }

    fn less(&self, a: usize, b: usize) -> bool {
        let (fa, fb) = (self.f[a], self.f[b]);
        if fa != fb {
            return fa < fb;
        }
        let (ha, hb) = (self.h[a], self.h[b]);
        if ha != hb {
            return ha < hb;
        }
        self.seq[a] < self.seq[b]
    }

    fn swap(&mut self, a: usize, b: usize) {
        self.nodes.swap(a, b);
        self.f.swap(a, b);
        self.h.swap(a, b);
        self.seq.swap(a, b);
    }
}

/// Octile distance: exact cost on an empty 8-connected grid with diagonal cost sqrt(2).
fn octile(ax: i32, ay: i32, bx: i32, by: i32) -> f64 {
    let dx = f64::from((ax - bx).abs());
    let dy = f64::from((ay - by).abs());
    dx + dy + (SQRT2 - 2.0) * dx.min(dy)
}

/// A* from the tile of `from` to the tile of `to`, 8-directional without corner cutting. `avoid` (tile coordinates)
/// is a wall except as the start tile; `filter` rejects tiles (the goal included, the start excepted). Returns the
/// tile centres to walk through (start excluded, goal centre last; empty when both share a tile), or None when the
/// goal is not walkable or not reached within `max_nodes` expansions. A goal blocked only by solid decor is accepted.
pub fn find_path(
    world: &World,
    from: Vec2,
    to: Vec2,
    max_nodes: usize,
    avoid: Option<(i32, i32)>,
    filter: Option<&dyn Fn(i32, i32) -> bool>,
) -> Option<Vec<Vec2>> {
    let (width, height) = (world.grid.width, world.grid.height);
    let sx = fl(from.x);
    let sy = fl(from.y);
    let gx = fl(to.x);
    let gy = fl(to.y);
    if sx == gx && sy == gy {
        return Some(Vec::new());
    }
    if !in_grid(world, sx, sy) || !in_grid(world, gx, gy) {
        return None;
    }

    let n = (width * height) as usize;
    // Walkability cache: 0 unknown, 1 walkable, 2 blocked.
    let mut walk = vec![0u8; n];
    let mut walkable = |x: i32, y: i32| -> bool {
        if !in_grid(world, x, y) {
            return false;
        }
        let i = (y * width + x) as usize;
        let mut v = walk[i];
        if v == 0 {
            let avoided = avoid == Some((x, y));
            v = if !avoided && walkable_tile(world, x, y) && filter.is_none_or(|f| f(x, y)) { 1 } else { 2 };
            walk[i] = v;
        }
        v == 1
    };
    let avoided_goal = avoid == Some((gx, gy));
    let filtered_goal = filter.is_some_and(|f| !f(gx, gy));
    let decor_goal = !avoided_goal && !filtered_goal && decor_only_tile(world, gx, gy);
    if !walkable(gx, gy) && !decor_goal {
        return None;
    }

    let mut g = vec![f64::INFINITY; n];
    let mut parent = vec![usize::MAX; n];
    let mut closed = vec![false; n];
    let mut open = OpenList::new();
    let start = (sy * width + sx) as usize;
    let goal = (gy * width + gx) as usize;
    g[start] = 0.0;
    let h0 = octile(sx, sy, gx, gy);
    open.push(start, h0, h0);
    let mut expanded = 0usize;

    while open.len() > 0 {
        let cur = open.pop();
        if closed[cur] {
            continue;
        }
        if cur == goal {
            return Some(reconstruct(&parent, goal, start, width));
        }
        closed[cur] = true;
        expanded += 1;
        if expanded > max_nodes {
            return None;
        }
        let cx = cur as i32 % width;
        let cy = cur as i32 / width;
        for (ox, oy) in DIRS {
            let nx = cx + ox;
            let ny = cy + oy;
            if !walkable(nx, ny) && !(decor_goal && nx == gx && ny == gy) {
                continue;
            }
            let diagonal = ox != 0 && oy != 0;
            if diagonal && !(walkable(cx + ox, cy) && walkable(cx, cy + oy)) {
                continue;
            }
            let ni = (ny * width + nx) as usize;
            if closed[ni] {
                continue;
            }
            let ng = g[cur] + if diagonal { SQRT2 } else { 1.0 };
            if ng >= g[ni] {
                continue;
            }
            g[ni] = ng;
            parent[ni] = cur;
            let h = octile(nx, ny, gx, gy);
            open.push(ni, ng + h, h);
        }
    }
    None
}

fn reconstruct(parent: &[usize], goal: usize, start: usize, width: i32) -> Vec<Vec2> {
    let mut out = Vec::new();
    let mut i = goal;
    while i != start {
        let x = i as i32 % width;
        let y = i as i32 / width;
        out.push(Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5));
        i = parent[i];
    }
    out.reverse();
    out
}
