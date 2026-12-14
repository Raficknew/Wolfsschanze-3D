//! STAND-IN for the render worker's crate, with the agreed API only, so wolfs-web compiles in its own worktree.
//! Dropped at merge in favour of the real crate.

pub use wgpu;

use wolfs_game::feedback::{DeathCam, DynLight};
use wolfs_game::image::RgbaImage;
use wolfs_sim::level::ParsedLevel;
use wolfs_sim::sim::World;

/// What one frame shows.
pub struct Frame<'a> {
    /// None: no world (title, options from the title), only the overlay over black.
    pub world: Option<&'a World>,
    /// Render seconds (lamp flicker, alarm pulse, film effects).
    pub time: f64,
    pub dyn_lights: &'a [DynLight],
    pub death: Option<DeathCam>,
    /// The 2D overlay (HUD, screens, messages, crosshair), composited over the view.
    pub overlay: Option<&'a RgbaImage>,
    /// Share of the view's brightness the screen takes away (pause, death, summary).
    pub dim: f32,
    /// Iris: 0 open, 1 closed.
    pub iris: f32,
    pub gamma: f32,
}

pub struct Renderer;

impl Renderer {
    pub fn new(_device: &wgpu::Device, _queue: &wgpu::Queue, _format: wgpu::TextureFormat) -> Self {
        Renderer
    }

    pub fn set_level(&mut self, _device: &wgpu::Device, _queue: &wgpu::Queue, _level: &ParsedLevel) {}

    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        _device: &wgpu::Device,
        _queue: &wgpu::Queue,
        _encoder: &mut wgpu::CommandEncoder,
        _target: &wgpu::TextureView,
        _size: (u32, u32),
        _frame: &Frame,
    ) {
    }
}
