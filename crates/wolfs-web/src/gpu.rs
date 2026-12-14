//! The wgpu device and the canvas surface the renderer draws into.

use wolfs_render::wgpu;
use wolfs_render::{Frame, Renderer};

/// Device, queue, the configured canvas surface and the renderer.
pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub surface: wgpu::Surface<'static>,
    pub config: wgpu::SurfaceConfiguration,
    pub renderer: Renderer,
}

impl Gpu {
    /// Matches the surface to the canvas's buffer size (device pixels), when it changed.
    pub fn resize(&mut self, width: u32, height: u32) {
        let (width, height) = (width.max(1), height.max(1));
        if self.config.width != width || self.config.height != height {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.device, &self.config);
        }
    }

    /// Draws one frame and presents it. A frame the surface cannot give (outdated, lost, a timeout, a hidden page)
    /// reconfigures where that helps and is skipped.
    pub fn draw(&mut self, frame: &Frame) {
        let texture = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
            _ => return,
        };
        let view = texture.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
        let size = (self.config.width, self.config.height);
        self.renderer.render(&self.device, &self.queue, &mut encoder, &view, size, frame);
        self.queue.submit([encoder.finish()]);
        self.queue.present(texture);
    }
}

/// Opens the GPU on `canvas`: WebGPU where the browser has it, WebGL2 otherwise.
#[cfg(target_arch = "wasm32")]
pub async fn init(canvas: web_sys::HtmlCanvasElement, width: u32, height: u32) -> Result<Gpu, String> {
    let desc = wgpu::InstanceDescriptor {
        backends: wgpu::Backends::BROWSER_WEBGPU | wgpu::Backends::GL,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    };
    let instance = wgpu::util::new_instance_with_webgpu_detection(desc).await;
    let surface = instance.create_surface(wgpu::SurfaceTarget::Canvas(canvas)).map_err(|e| e.to_string())?;
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: Some(&surface),
            ..Default::default()
        })
        .await
        .map_err(|e| e.to_string())?;
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor {
            label: Some("wolfsschanze"),
            required_limits: wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
            ..Default::default()
        })
        .await
        .map_err(|e| e.to_string())?;
    let config = surface
        .get_default_config(&adapter, width.max(1), height.max(1))
        .ok_or_else(|| "the canvas surface is not supported by this adapter".to_string())?;
    surface.configure(&device, &config);
    let mut renderer = Renderer::new(&device, &queue, config.format);
    renderer.set_atlas(&device, &queue, wolfs_art::build_atlas());
    Ok(Gpu { device, queue, surface, config, renderer })
}

/// Outside the browser there is no canvas to draw on (native builds only type-check the web crate).
#[cfg(not(target_arch = "wasm32"))]
pub async fn init(_canvas: web_sys::HtmlCanvasElement, _width: u32, _height: u32) -> Result<Gpu, String> {
    Err("wolfs-web draws only in the browser (wasm32)".to_string())
}
