//! The camera, exactly as the TypeScript raycaster defined it: `dir = (cos a, sin a)` with y pointing south, screen
//! right along `plane = (-dir.y, dir.x) * 0.66`, eye height `z` in wall heights (0.5 normally), horizon fixed in the
//! middle of the view, and a height `h` at perpendicular depth `d` on row `H/2 + (z - h) * H / d`. On a wider or
//! taller target the same frustum is stretched, as the original's 320x160 view was stretched to the window.

use wolfs_game::feedback::DeathCam;
use wolfs_sim::sim::World;

/// Eye height in wall heights.
pub const EYE_Z: f64 = 0.5;
/// Half-width of the screen plane at depth 1 (tan of half the horizontal field of view).
pub const PLANE: f64 = 0.66;
/// Half-height of the screen plane at depth 1, in view heights: H/2 rows per H/d (tan of half the vertical FOV).
pub const HALF_V: f64 = 0.5;
pub const NEAR: f64 = 0.02;
pub const FAR: f64 = 80.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub x: f64,
    pub y: f64,
    pub angle: f64,
    /// Eye height in wall heights.
    pub z: f64,
    /// Screen roll in radians, clockwise (the death camera).
    pub roll: f64,
}

impl Camera {
    pub fn from_player(world: &World, death: Option<DeathCam>) -> Self {
        let p = &world.player;
        Self { x: p.pos.x, y: p.pos.y, angle: p.angle, z: death.map_or(EYE_Z, |d| d.z), roll: death.map_or(0.0, |d| d.roll) }
    }

    pub fn dir(&self) -> (f64, f64) {
        (self.angle.cos(), self.angle.sin())
    }

    /// Unit vector towards screen right.
    pub fn right(&self) -> (f64, f64) {
        let (dx, dy) = self.dir();
        (-dy, dx)
    }

    /// Perpendicular depth and screen-right offset of a ground point.
    pub fn depth_right(&self, x: f64, y: f64) -> (f64, f64) {
        let (dx, dy) = self.dir();
        let (rx, ry) = self.right();
        let (vx, vy) = (x - self.x, y - self.y);
        (vx * dx + vy * dy, vx * rx + vy * ry)
    }

    /// Clip-space position of world point (x, y) at height h, as the shaders compute it (depth range 0..1).
    pub fn clip(&self, x: f64, y: f64, h: f64) -> [f64; 4] {
        let (d, r) = self.depth_right(x, y);
        [r / PLANE, (h - self.z) / HALF_V, FAR * (d - NEAR) / (FAR - NEAR), d]
    }

    /// The TypeScript row formula: row of height `h` at perpendicular depth `d` in a view `view_h` rows high.
    pub fn row(&self, h: f64, d: f64, view_h: f64) -> f64 {
        view_h / 2.0 + (self.z - h) * view_h / d
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cam() -> Camera {
        Camera { x: 2.5, y: 3.5, angle: 0.3, z: EYE_Z, roll: 0.0 }
    }

    /// Row on a view `view_h` high from the clip position (NDC y up, rows down).
    fn row_from_clip(c: [f64; 4], view_h: f64) -> f64 {
        view_h / 2.0 - (c[1] / c[3]) * view_h / 2.0
    }

    #[test]
    fn projection_matches_the_typescript_row_formula() {
        let c = cam();
        let (dx, dy) = c.dir();
        for &(dist, h) in &[(1.0, 0.0), (3.0, 1.0), (2.2, 0.5), (7.0, 0.9)] {
            let (x, y) = (c.x + dx * dist, c.y + dy * dist);
            let clip = c.clip(x, y, h);
            assert!((row_from_clip(clip, 160.0) - c.row(h, dist, 160.0)).abs() < 1e-9);
        }
    }

    #[test]
    fn plane_edge_lands_on_the_screen_edge() {
        let c = cam();
        let (dx, dy) = c.dir();
        let (rx, ry) = c.right();
        let (x, y) = (c.x + dx * 2.0 + rx * 2.0 * PLANE, c.y + dy * 2.0 + ry * 2.0 * PLANE);
        let clip = c.clip(x, y, 0.5);
        assert!((clip[0] / clip[3] - 1.0).abs() < 1e-12);
    }

    #[test]
    fn camera_follows_the_death_cam() {
        let level = wolfs_sim::level::parse_level(wolfs_sim::level::data::test_level()).unwrap();
        let world = wolfs_sim::sim::create_world(std::rc::Rc::new(level), 1, &wolfs_sim::sim::default_loadout());
        let d = wolfs_game::feedback::death_cam(10.0);
        let c = Camera::from_player(&world, Some(d));
        assert_eq!(c.z, d.z);
        assert_eq!(c.roll, d.roll);
        assert_eq!(Camera::from_player(&world, None).z, EYE_Z);
    }
}
