//! Port of `src/sim/decorCollision.ts` (the per-level index lives in ParsedLevel::decor_index).
use super::World;
use super::actor_collision::Axis;
use crate::core::{Vec2, fl};
use crate::level::FOOTPRINT_EPS as EPS;

/// Limits a move of the square body at `pos` (half-size `r`) along `axis` to the coordinate `to` so that it does not
/// run into a solid decor footprint. A move that starts outside a footprint stops exactly at its face; touching a face
/// (within EPS) is not an overlap. A move that starts overlapping is allowed when it leads away from the footprint's
/// centre along the axis and refused when it leads towards it.
pub fn clamp_against_decor(world: &World, pos: Vec2, r: f64, axis: Axis, to: f64) -> f64 {
    let from = axis.of(pos);
    if to == from {
        return to;
    }
    let level = &*world.level;
    let index = &level.decor_index;
    let (width, height) = (level.width, level.height);
    let other = axis.other(pos);
    let forward = to > from;
    let a_max = if axis == Axis::X { width - 1 } else { height - 1 };
    let o_max = if axis == Axis::X { height - 1 } else { width - 1 };
    let a0 = 0.max(fl(from.min(to) - r));
    let a1 = a_max.min((from.max(to) + r).ceil() as i32 - 1);
    let o0 = 0.max(fl(other - r));
    let o1 = o_max.min((other + r).ceil() as i32 - 1);
    let mut value = to;
    for a in a0..=a1 {
        for o in o0..=o1 {
            let i = if axis == Axis::X { o * width + a } else { a * width + o };
            for rect in &index[i as usize] {
                let (lo, hi, olo, ohi) = if axis == Axis::X {
                    (rect.x0, rect.x1, rect.y0, rect.y1)
                } else {
                    (rect.y0, rect.y1, rect.x0, rect.x1)
                };
                // Beside the footprint on the other axis (or flush with it): no contact.
                if other + r <= olo + EPS || other - r >= ohi - EPS {
                    continue;
                }
                let limit;
                if from + r > lo + EPS && from - r < hi - EPS {
                    // Already overlapping: refuse only a move towards the footprint's centre.
                    if (to - from) * ((lo + hi) / 2.0 - from) <= 0.0 {
                        continue;
                    }
                    limit = from;
                } else if forward {
                    if from - r >= hi - EPS {
                        continue;
                    }
                    limit = from.max(lo - r);
                } else {
                    if from + r <= lo + EPS {
                        continue;
                    }
                    limit = from.min(hi + r);
                }
                if if forward { limit < value } else { limit > value } {
                    value = limit;
                }
            }
        }
    }
    value
}
