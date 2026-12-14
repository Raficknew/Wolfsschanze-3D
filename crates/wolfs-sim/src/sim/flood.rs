//! Port of `src/sim/flood.ts`.
use super::World;
use crate::core::{Vec2, fl};

/// 4-neighbour offsets in a fixed order.
const DIRS: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

/// Breadth-first flood over 4-neighbour tiles from the tile of `from`. A tile is entered only if `open(x, y)` holds
/// and it is at most `max_steps` steps from the start; the start tile is always reached. Returns the step count of
/// every tile in row-major order, -1 where the flood did not reach.
pub fn flood(world: &World, from: Vec2, max_steps: i32, mut open: impl FnMut(i32, i32) -> bool) -> Vec<i16> {
    let (width, height) = (world.grid.width, world.grid.height);
    let n = (width * height) as usize;
    let mut dist = vec![-1i16; n];
    let sx = fl(from.x);
    let sy = fl(from.y);
    if sx < 0 || sy < 0 || sx >= width || sy >= height {
        return dist;
    }
    let mut queue: Vec<i32> = Vec::with_capacity(n);
    let mut head = 0;
    let start = sy * width + sx;
    dist[start as usize] = 0;
    queue.push(start);
    while head < queue.len() {
        let cur = queue[head];
        head += 1;
        let d = dist[cur as usize];
        if i32::from(d) >= max_steps {
            continue;
        }
        let cx = cur % width;
        let cy = cur / width;
        for (ox, oy) in DIRS {
            let nx = cx + ox;
            let ny = cy + oy;
            if nx < 0 || ny < 0 || nx >= width || ny >= height {
                continue;
            }
            let ni = (ny * width + nx) as usize;
            if dist[ni] >= 0 || !open(nx, ny) {
                continue;
            }
            dist[ni] = d + 1;
            queue.push(ni as i32);
        }
    }
    dist
}
