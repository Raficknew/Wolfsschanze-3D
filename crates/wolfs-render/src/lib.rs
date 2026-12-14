//! Wolfsschanze 3D renderer (wgpu): the level in real 3D in a black-and-white, ink-and-paper cartoon style with
//! film effects, unlit 2D billboards for characters, pickups and decor, a screen-space weapon, and the 2D overlay.
//!
//! Two passes:
//! 1. Scene, at the target's resolution over the view area: world geometry lit per pixel by the level's lamps (each
//!    tile lists the lamps that can reach it; a grid DDA per lamp against the live tile grid casts the shadows of
//!    walls, closed doors and pushwalls), unlit alpha-tested billboards, additive lamp glows, the weapon. It writes
//!    tonemapped brightness and a surface id.
//! 2. Post: ink outlines where depth breaks or the surface id changes, a soft S-curve onto old paper and ink, film
//!    grain, flicker, vignette, gate weave, scratches and dust, an alarm throb at the edges, the death roll and
//!    darkening, the iris, menu dim and gamma, then the overlay stretched over the whole target with bilinear filtering.

pub mod camera;
pub mod lights;
pub mod mesh;
pub mod raster;
pub mod sprites;
pub mod textures;

pub use wgpu;

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

use camera::{Camera, FAR, HALF_V, NEAR, PLANE};
use lights::{LIGHTS_PER_TILE, Lamp, MAX_LIGHTS};
use mesh::Vertex;
use sprites::{Atlas, WEAPON_LEFT, WEAPON_PX};
use wolfs_game::feedback::{DeathCam, DynLight};
use wolfs_game::image::RgbaImage;
use wolfs_sim::core::Vec2;
use wolfs_sim::level::{ParsedLevel, Tile};
use wolfs_sim::sim::{Status, World};

/// Logical size of the overlay and of the original screen: 320x184, the top 160 rows the 3D view.
pub const SCREEN_W: u32 = 320;
pub const SCREEN_H: u32 = 184;
pub const VIEW_H: u32 = 160;
/// `Frame::dim` of the TypeScript pause look: the view darkened to 30%.
pub const SCREEN_DIM: f32 = 0.3;

/// Ambient light of the world (the TypeScript noir look used 0.025; the ink style needs a little more to read).
const AMBIENT: f32 = 0.09;
const FOG_DENSITY: f32 = 0.055;

/// What to draw this frame.
pub struct Frame<'a> {
    /// The world to draw; None (title, intro, options from the title) draws no 3D view, only the dark paper with
    /// the film effects and the overlay.
    pub world: Option<&'a World>,
    /// Render seconds (drives flicker, alarm pulse, grain, gaze...).
    pub time: f64,
    pub dyn_lights: &'a [DynLight],
    pub death: Option<DeathCam>,
    /// The 2D overlay (HUD bar, menus, messages, crosshair), straight alpha, of any size with the 320:184 shape of the
    /// logical screen (wolfs-overlay draws it at 4 texels per logical pixel); stretched over the whole target with
    /// bilinear filtering and composited last, untouched by the film effects. None draws no overlay.
    pub overlay: Option<&'a RgbaImage>,
    /// Brightness factor of the 3D view, for a menu over the frozen frame: 1.0 leaves it untouched, `SCREEN_DIM`
    /// (0.3) is the TypeScript pause look. The caller keeps rendering.
    pub dim: f32,
    /// Iris-out amount, 0 open .. 1 closed (level end, death).
    pub iris: f32,
    /// Options brightness (the TS gamma option).
    pub gamma: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SceneUniform {
    eye: [f32; 4],
    basis: [f32; 4],
    proj: [f32; 4],
    misc: [f32; 4],
    grid: [f32; 4],
    lights: [[f32; 4]; MAX_LIGHTS],
    dyn_lights: [[f32; 4]; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PostUniform {
    size: [f32; 4],
    a: [f32; 4],
    b: [f32; 4],
    c: [f32; 4],
    d: [f32; 4],
}

/// The weapon's idle bounce at render time `t`: (x scale, y scale, lift in view pixels). A slow rubber-hose breath,
/// about 1.1 beats a second: the gun stretches up a little and squashes back, wider when shorter, so its area stays
/// about the same.
fn weapon_bounce(t: f64) -> (f64, f64, f64) {
    let b = (t * 1.1 * std::f64::consts::TAU).sin();
    let k = 0.012 * b;
    (1.0 - k * 0.6, 1.0 + k, -0.6 * b)
}

/// Render-side weapon sway: distance walked and an eased amplitude (port of the TypeScript WeaponBob).
#[derive(Default)]
struct WeaponBob {
    last: Option<(f64, f64, f64)>,
    last_move_t: f64,
    travelled: f64,
    amp: f64,
}

impl WeaponBob {
    /// Sway in 320x160 view pixels.
    fn update(&mut self, x: f64, y: f64, t: f64) -> (f64, f64) {
        let (moved, dt) = match self.last {
            Some((lx, ly, lt)) => ((x - lx).hypot(y - ly), (t - lt).max(0.0)),
            None => (0.0, 0.0),
        };
        if self.last.is_none() {
            self.last_move_t = f64::NEG_INFINITY;
        }
        self.last = Some((x, y, t));
        if moved > 1e-6 && moved < 1.0 {
            self.travelled += moved;
            self.last_move_t = t;
        }
        let target = if t - self.last_move_t < 0.15 { 1.0 } else { 0.0 };
        self.amp += (target - self.amp) * (dt * 8.0).min(1.0);
        let phase = self.travelled / 0.55 * std::f64::consts::PI;
        (phase.sin() * 5.0 * self.amp, phase.sin().abs() * 4.0 * self.amp)
    }
}

struct LevelGpu {
    static_vb: wgpu::Buffer,
    static_count: u32,
    grid_tex: wgpu::Texture,
    list_tex: wgpu::Texture,
    lamps: Vec<Lamp>,
    width: i32,
    height: i32,
    scene_bg: wgpu::BindGroup,
}

struct Targets {
    size: (u32, u32),
    view: (u32, u32),
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
    post_bg: wgpu::BindGroup,
}

/// A growable vertex buffer rewritten every frame.
struct DynBuffer {
    buf: wgpu::Buffer,
    cap: u64,
    label: &'static str,
}

impl DynBuffer {
    fn new(device: &wgpu::Device, label: &'static str) -> Self {
        let cap = 4096;
        Self { buf: Self::alloc(device, label, cap), cap, label }
    }

    fn alloc(device: &wgpu::Device, label: &str, cap: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: cap,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn write(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, data: &[Vertex]) -> u32 {
        let bytes: &[u8] = bytemuck::cast_slice(data);
        if bytes.len() as u64 > self.cap {
            self.cap = (bytes.len() as u64).next_power_of_two();
            self.buf = Self::alloc(device, self.label, self.cap);
        }
        if !bytes.is_empty() {
            queue.write_buffer(&self.buf, 0, bytes);
        }
        data.len() as u32
    }
}

pub struct Renderer {
    target_format: wgpu::TextureFormat,
    scene_layout: wgpu::BindGroupLayout,
    post_layout: wgpu::BindGroupLayout,
    world_pipeline: wgpu::RenderPipeline,
    sprite_pipeline: wgpu::RenderPipeline,
    glow_pipeline: wgpu::RenderPipeline,
    weapon_pipeline: wgpu::RenderPipeline,
    post_pipeline: wgpu::RenderPipeline,
    scene_ub: wgpu::Buffer,
    post_ub: wgpu::Buffer,
    walls_view: wgpu::TextureView,
    wall_sampler: wgpu::Sampler,
    atlas: Atlas,
    atlas_view: wgpu::TextureView,
    weapon_view: wgpu::TextureView,
    atlas_sampler: wgpu::Sampler,
    overlay_tex: wgpu::Texture,
    overlay_size: (u32, u32),
    level: Option<LevelGpu>,
    targets: Option<Targets>,
    dynamic: DynBuffer,
    sprites_buf: DynBuffer,
    glow_buf: DynBuffer,
    weapon_buf: DynBuffer,
    bob: WeaponBob,
}

const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

fn vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    const ATTRS: [wgpu::VertexAttribute; 5] =
        wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Float32x3, 3 => Float32, 4 => Float32];
    wgpu::VertexBufferLayout { array_stride: size_of::<Vertex>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &ATTRS }
}

fn texture_entry(binding: u32, sample_type: wgpu::TextureSampleType, dim: wgpu::TextureViewDimension) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture { sample_type, view_dimension: dim, multisampled: false },
        count: None,
    }
}

fn uniform_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
        count: None,
    }
}

fn sampler_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

impl Renderer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, target_format: wgpu::TextureFormat) -> Self {
        let scene_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("scene.wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/scene.wgsl").into()),
        });
        let post_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("post.wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/post.wgsl").into()),
        });
        use wgpu::TextureSampleType as S;
        use wgpu::TextureViewDimension as D;
        let scene_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene"),
            entries: &[
                uniform_entry(0),
                texture_entry(1, S::Float { filterable: true }, D::D2Array),
                sampler_entry(2),
                texture_entry(3, S::Uint, D::D2),
                texture_entry(4, S::Uint, D::D2),
                texture_entry(5, S::Float { filterable: true }, D::D2),
                sampler_entry(6),
                texture_entry(7, S::Float { filterable: true }, D::D2),
            ],
        });
        let post_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("post"),
            entries: &[
                uniform_entry(0),
                texture_entry(1, S::Float { filterable: false }, D::D2),
                texture_entry(2, S::Float { filterable: false }, D::D2),
            ],
        });
        let scene_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene"),
            bind_group_layouts: &[Some(&scene_layout)],
            immediate_size: 0,
        });
        let post_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("post"),
            bind_group_layouts: &[Some(&post_layout)],
            immediate_size: 0,
        });

        let depth_state = |write: bool, compare: wgpu::CompareFunction| wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(write),
            depth_compare: Some(compare),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        };
        let scene_pipeline = |label: &str,
                              vs: &str,
                              fs: &str,
                              cull: Option<wgpu::Face>,
                              depth: wgpu::DepthStencilState,
                              target: wgpu::ColorTargetState| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&scene_pl),
                vertex: wgpu::VertexState {
                    module: &scene_shader,
                    entry_point: Some(vs),
                    buffers: &[Some(vertex_layout())],
                    compilation_options: Default::default(),
                },
                primitive: wgpu::PrimitiveState { front_face: wgpu::FrontFace::Cw, cull_mode: cull, ..Default::default() },
                depth_stencil: Some(depth),
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &scene_shader,
                    entry_point: Some(fs),
                    targets: &[Some(target)],
                    compilation_options: Default::default(),
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let opaque = wgpu::ColorTargetState { format: COLOR_FORMAT, blend: None, write_mask: wgpu::ColorWrites::ALL };
        let additive = wgpu::ColorTargetState {
            format: COLOR_FORMAT,
            blend: Some(wgpu::BlendState {
                color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
                alpha: wgpu::BlendComponent::OVER,
            }),
            write_mask: wgpu::ColorWrites::RED,
        };
        let world_pipeline = scene_pipeline("world", "vs_world", "fs_world", Some(wgpu::Face::Back), depth_state(true, wgpu::CompareFunction::Less), opaque.clone());
        let sprite_pipeline = scene_pipeline("sprites", "vs_world", "fs_sprite", None, depth_state(true, wgpu::CompareFunction::Less), opaque.clone());
        let glow_pipeline = scene_pipeline("glow", "vs_world", "fs_glow", None, depth_state(false, wgpu::CompareFunction::LessEqual), additive);
        let weapon_pipeline = scene_pipeline("weapon", "vs_screen", "fs_weapon", None, depth_state(true, wgpu::CompareFunction::Always), opaque);
        let post_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("post"),
            layout: Some(&post_pl),
            vertex: wgpu::VertexState { module: &post_shader, entry_point: Some("vs_full"), buffers: &[], compilation_options: Default::default() },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &post_shader,
                entry_point: Some("fs_post"),
                targets: &[Some(wgpu::ColorTargetState { format: target_format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                compilation_options: Default::default(),
            }),
            multiview_mask: None,
            cache: None,
        });

        let scene_ub = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scene uniforms"),
            size: size_of::<SceneUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let post_ub = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("post uniforms"),
            size: size_of::<PostUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Wall texture array with a box-filtered mip chain.
        let size = textures::TEX as u32;
        let mips = size.ilog2() + 1;
        let walls = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("walls"),
            size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: textures::LAYER_COUNT },
            mip_level_count: mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            // WebGL2 must know up front that this is bound as an array.
            texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
        });
        for (layer, data) in textures::build_layers().iter().enumerate() {
            for (level, mip) in textures::mip_chain(data, textures::TEX).iter().enumerate() {
                let s = size >> level;
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &walls,
                        mip_level: level as u32,
                        origin: wgpu::Origin3d { x: 0, y: 0, z: layer as u32 },
                        aspect: wgpu::TextureAspect::All,
                    },
                    mip,
                    wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(s * 4), rows_per_image: Some(s) },
                    wgpu::Extent3d { width: s, height: s, depth_or_array_layers: 1 },
                );
            }
        }
        let walls_view = walls.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
        let wall_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("walls"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let atlas_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("atlas"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let atlas = sprites::placeholder_atlas();
        let atlas_view = Self::upload_atlas(device, queue, &atlas.image);
        let weapon_view = Self::upload_atlas(device, queue, &atlas.weapons);
        let overlay_tex = Self::overlay_texture(device, SCREEN_W, SCREEN_H);

        Self {
            target_format,
            scene_layout,
            post_layout,
            world_pipeline,
            sprite_pipeline,
            glow_pipeline,
            weapon_pipeline,
            post_pipeline,
            scene_ub,
            post_ub,
            walls_view,
            wall_sampler,
            atlas,
            atlas_view,
            weapon_view,
            atlas_sampler,
            overlay_tex,
            overlay_size: (SCREEN_W, SCREEN_H),
            level: None,
            targets: None,
            dynamic: DynBuffer::new(device, "doors and pushwalls"),
            sprites_buf: DynBuffer::new(device, "billboards"),
            glow_buf: DynBuffer::new(device, "glows"),
            weapon_buf: DynBuffer::new(device, "weapon"),
            bob: WeaponBob::default(),
        }
    }

    fn upload_atlas(device: &wgpu::Device, queue: &wgpu::Queue, image: &RgbaImage) -> wgpu::TextureView {
        let tex = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("atlas"),
                size: wgpu::Extent3d { width: image.width, height: image.height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &image.data,
        );
        tex.create_view(&wgpu::TextureViewDescriptor::default())
    }

    fn overlay_texture(device: &wgpu::Device, w: u32, h: u32) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("overlay"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }

    /// Replaces the sprite art (stage 3 hands in the real atlas here). Keys missing from it are simply not drawn.
    pub fn set_atlas(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, atlas: Atlas) {
        self.atlas_view = Self::upload_atlas(device, queue, &atlas.image);
        self.weapon_view = Self::upload_atlas(device, queue, &atlas.weapons);
        self.atlas = atlas;
        if let Some(l) = self.level.as_mut() {
            l.scene_bg = Self::scene_bind_group(
                device,
                &self.scene_layout,
                &self.scene_ub,
                &self.walls_view,
                &self.wall_sampler,
                &l.grid_tex,
                &l.list_tex,
                &self.atlas_view,
                &self.atlas_sampler,
                &self.weapon_view,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn scene_bind_group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        ub: &wgpu::Buffer,
        walls: &wgpu::TextureView,
        wall_sampler: &wgpu::Sampler,
        grid: &wgpu::Texture,
        list: &wgpu::Texture,
        atlas: &wgpu::TextureView,
        atlas_sampler: &wgpu::Sampler,
        weapons: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        let gv = grid.create_view(&Default::default());
        let lv = list.create_view(&Default::default());
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(walls) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(wall_sampler) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&gv) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&lv) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(atlas) },
                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::Sampler(atlas_sampler) },
                wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(weapons) },
            ],
        })
    }

    /// Builds meshes, textures and lookups for a level; call on every level change.
    pub fn set_level(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, level: &ParsedLevel) {
        let verts = mesh::build_static(level);
        let static_vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("level"),
            contents: bytemuck::cast_slice(&verts),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let (w, h) = (level.width as u32, level.height as u32);
        let grid_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("light grid"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let lamps = lights::lamps(level);
        let lists = lights::tile_lists(level, &lamps);
        let list_bytes: Vec<u8> = lists.iter().flat_map(|l| l.iter().copied()).collect();
        debug_assert_eq!(LIGHTS_PER_TILE, 12);
        let list_tex = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("light lists"),
                size: wgpu::Extent3d { width: w * 3, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Uint,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &list_bytes,
        );
        let scene_bg = Self::scene_bind_group(
            device,
            &self.scene_layout,
            &self.scene_ub,
            &self.walls_view,
            &self.wall_sampler,
            &grid_tex,
            &list_tex,
            &self.atlas_view,
            &self.atlas_sampler,
            &self.weapon_view,
        );
        self.level = Some(LevelGpu {
            static_vb,
            static_count: verts.len() as u32,
            grid_tex,
            list_tex,
            lamps,
            width: level.width,
            height: level.height,
            scene_bg,
        });
        self.bob = WeaponBob::default();
    }

    fn ensure_targets(&mut self, device: &wgpu::Device, size: (u32, u32)) {
        if self.targets.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        let view = (size.0.max(1), ((size.1 as u64 * VIEW_H as u64) / SCREEN_H as u64).max(1) as u32);
        let make = |label, format, usage| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d { width: view.0, height: view.1, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
                .create_view(&Default::default())
        };
        let color = make("scene color", COLOR_FORMAT, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING);
        let depth = make("scene depth", DEPTH_FORMAT, wgpu::TextureUsages::RENDER_ATTACHMENT);
        let overlay_view = self.overlay_tex.create_view(&Default::default());
        let post_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("post"),
            layout: &self.post_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.post_ub.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&color) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&overlay_view) },
            ],
        });
        self.targets = Some(Targets { size, view, color, depth, post_bg });
    }

    /// Per-frame light-blocking grid: solid tiles, doors less than half open, tiles under a moving pushwall.
    fn light_grid(world: &World) -> Vec<u8> {
        let (w, h) = (world.grid.width, world.grid.height);
        let mut g = vec![0u8; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let t = world.grid.tile(x, y);
                g[(y * w + x) as usize] = u8::from(matches!(t, Tile::Wall | Tile::Elevator | Tile::AlarmSwitch | Tile::Pushwall));
            }
        }
        for d in &world.doors {
            if d.open < 0.5 {
                g[(d.y * w + d.x) as usize] = 1;
            }
        }
        for pw in &world.pushwalls {
            if pw.active {
                for k in [pw.offset.floor(), pw.offset.ceil()] {
                    let (x, y) = (pw.x + pw.dx * k as i32, pw.y + pw.dy * k as i32);
                    if x >= 0 && y >= 0 && x < w && y < h {
                        g[(y * w + x) as usize] = 1;
                    }
                }
            }
        }
        g
    }

    /// Uploads the overlay and writes the post uniforms (targets must exist for `size`).
    fn prepare_post(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, size: (u32, u32), frame: &Frame, roll: f64, alarm_pulse: f32) {
        let has_overlay = frame.overlay.is_some();
        if let Some(img) = frame.overlay {
            if (img.width, img.height) != self.overlay_size {
                self.overlay_tex = Self::overlay_texture(device, img.width, img.height);
                self.overlay_size = (img.width, img.height);
                self.targets = None;
            }
            queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &self.overlay_tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                &img.data,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(img.width * 4), rows_per_image: Some(img.height) },
                wgpu::Extent3d { width: img.width, height: img.height, depth_or_array_layers: 1 },
            );
        }
        self.ensure_targets(device, size);
        let targets = self.targets.as_ref().expect("targets");
        let zoom = if roll != 0.0 { wolfs_game::feedback::roll_zoom(roll, targets.view.0 as f64, targets.view.1 as f64) } else { 1.0 };
        let pu = PostUniform {
            size: [targets.view.0 as f32, targets.view.1 as f32, size.0 as f32, size.1 as f32],
            a: [frame.time as f32, frame.gamma, frame.dim.clamp(0.0, 4.0), frame.iris.clamp(0.0, 1.0)],
            b: [frame.death.map_or(0.0, |d| d.dark as f32), roll as f32, zoom as f32, if self.target_format.remove_srgb_suffix() != self.target_format { 1.0 } else { 0.0 }],
            c: [NEAR as f32, FAR as f32, alarm_pulse, VIEW_H as f32 / SCREEN_H as f32],
            d: [self.overlay_size.0 as f32, self.overlay_size.1 as f32, if has_overlay { 1.0 } else { 0.0 }, (targets.view.1 as f32 / 300.0).max(1.0)],
        };
        queue.write_buffer(&self.post_ub, 0, bytemuck::bytes_of(&pu));
    }

    fn post_pass(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        let targets = self.targets.as_ref().expect("targets");
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("post"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.post_pipeline);
        pass.set_bind_group(0, &targets.post_bg, &[]);
        pass.draw(0..3, 0..1);
    }

    /// No world (title, intro, options from the title): an empty, dark view under the film effects and the overlay.
    fn render_empty(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        size: (u32, u32),
        frame: &Frame,
    ) {
        self.prepare_post(device, queue, size, frame, 0.0, 0.0);
        let targets = self.targets.as_ref().expect("targets");
        {
            let _clear = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("empty scene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &targets.color,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &targets.depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        }
        self.post_pass(encoder, target);
    }

    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        size: (u32, u32),
        frame: &Frame,
    ) {
        let Some(world) = frame.world else {
            self.render_empty(device, queue, encoder, target, size, frame);
            return;
        };
        if self.level.as_ref().is_none_or(|l| l.width != world.level.width || l.height != world.level.height) {
            self.set_level(device, queue, &world.level);
        }
        self.ensure_targets(device, size);
        let cam = Camera::from_player(world, frame.death);

        // ---- Uniforms and per-frame data.
        let level = self.level.as_ref().expect("level set");
        let intensities = lights::frame_intensities(&level.lamps, world, frame.time);
        let mut lights_u = [[0.0f32; 4]; MAX_LIGHTS];
        for (i, l) in level.lamps.iter().take(MAX_LIGHTS).enumerate() {
            lights_u[i] = [l.x as f32, l.y as f32, l.z as f32, intensities[i] as f32];
        }
        let mut dyn_u = [[0.0f32; 4]; 4];
        // The death camera drops the muzzle flashes, as the original did.
        let dyn_lights: &[DynLight] = if frame.death.is_some() { &[] } else { frame.dyn_lights };
        for (i, d) in dyn_lights.iter().take(4).enumerate() {
            let lum = 0.2126 * d.color[0] + 0.7152 * d.color[1] + 0.0722 * d.color[2];
            dyn_u[i] = [d.x as f32, d.y as f32, d.radius as f32, (d.intensity * lum) as f32];
        }
        let (dx, dy) = cam.dir();
        let (rx, ry) = cam.right();
        let su = SceneUniform {
            eye: [cam.x as f32, cam.y as f32, cam.z as f32, 0.0],
            basis: [dx as f32, dy as f32, rx as f32, ry as f32],
            proj: [(1.0 / PLANE) as f32, (1.0 / HALF_V) as f32, NEAR as f32, FAR as f32],
            misc: [frame.time as f32, if world.alarm.active { 1.0 } else { 0.0 }, AMBIENT, level.lamps.len() as f32],
            grid: [level.width as f32, level.height as f32, dyn_lights.len().min(4) as f32, FOG_DENSITY],
            lights: lights_u,
            dyn_lights: dyn_u,
        };
        queue.write_buffer(&self.scene_ub, 0, bytemuck::bytes_of(&su));
        let grid = Self::light_grid(world);
        queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &level.grid_tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            &grid,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(level.width as u32), rows_per_image: Some(level.height as u32) },
            wgpu::Extent3d { width: level.width as u32, height: level.height as u32, depth_or_array_layers: 1 },
        );

        // ---- Geometry.
        let dyn_verts = mesh::build_dynamic(world);
        let cam_pos = Vec2::new(cam.x, cam.y);
        let boards = sprites::billboards(world, cam_pos);
        let mut sprite_verts = mesh::build_billboards(&boards, &self.atlas, &cam);
        // Lamp fixtures: the bulb glows with the lamp (vertex layer = 1 + on).
        let powers: Vec<f64> = level.lamps.iter().map(|l| l.power).collect();
        for (k, b) in boards.iter().enumerate() {
            if let Some(id) = b.lamp {
                let on = if powers[id] > 0.0 { (intensities[id] / powers[id]).clamp(0.0, 1.0) } else { 0.0 };
                for v in &mut sprite_verts[k * 6..k * 6 + 6] {
                    v.layer = 1.0 + on as f32;
                }
            }
        }
        let mut glow_verts = Vec::new();
        for (id, l) in level.lamps.iter().enumerate() {
            let on = (intensities[id] / l.power.max(1e-6)).clamp(0.0, 1.0);
            if on <= 0.01 {
                continue;
            }
            let r = if l.red { 0.75 } else { 0.42 };
            let (cx, cy) = (l.x - dx * 0.02, l.y - dy * 0.02);
            let (ax, ay) = (cx - rx * r, cy - ry * r);
            let (bx, by) = (cx + rx * r, cy + ry * r);
            let (h0, h1) = ((l.z - r * 0.7) as f32, (l.z + r * 0.7) as f32);
            let s = (on * if l.red { 0.55 } else { 0.32 }) as f32;
            for (p, uv) in [
                ([ax, ay, h1 as f64], [0.0, 0.0]),
                ([bx, by, h1 as f64], [1.0, 0.0]),
                ([bx, by, h0 as f64], [1.0, 1.0]),
                ([ax, ay, h1 as f64], [0.0, 0.0]),
                ([bx, by, h0 as f64], [1.0, 1.0]),
                ([ax, ay, h0 as f64], [0.0, 1.0]),
            ] {
                glow_verts.push(Vertex { pos: [p[0] as f32, p[1] as f32, p[2] as f32], uv, normal: [0.0, 0.0, 1.0], layer: s, sid: 0.0 });
            }
        }
        // Weapon in screen space: the WEAPON_PX box at 2x over the 320x160 view, at its lower right, with the walk sway
        // and a small rubber-hose breathing bounce (squash and stretch about the box's bottom centre, in rhythm).
        let mut weapon_verts = Vec::new();
        let drop = frame.death.map_or(0.0, |d| d.weapon_drop);
        if drop < 1.0 {
            let (bdx, bdy) = self.bob.update(world.player.pos.x, world.player.pos.y, frame.time);
            let key = sprites::weapon_key(world);
            if let Some(f) = self.atlas.frames.get(&key) {
                let (sx, sy, lift) = weapon_bounce(frame.time);
                let wpx = WEAPON_PX.0 as f64 * 2.0 * sx;
                let hpx = WEAPON_PX.1 as f64 * 2.0 * sy;
                let cx = (WEAPON_LEFT as f64 + WEAPON_PX.0 as f64 / 2.0) * 2.0 + bdx;
                let left = cx - wpx / 2.0;
                let top = 160.0 - hpx + bdy + lift + drop * hpx;
                let ndc = |x: f64, y: f64| [(x / 160.0 - 1.0) as f32, (1.0 - y / 80.0) as f32, 0.0];
                let [u0, v0, u1, v1] = f.uv;
                let light = if world.status == Status::Dead { 0.7 } else { 1.0 };
                for (p, uv) in [
                    (ndc(left, top), [u0, v0]),
                    (ndc(left + wpx, top), [u1, v0]),
                    (ndc(left + wpx, top + hpx), [u1, v1]),
                    (ndc(left, top), [u0, v0]),
                    (ndc(left + wpx, top + hpx), [u1, v1]),
                    (ndc(left, top + hpx), [u0, v1]),
                ] {
                    weapon_verts.push(Vertex { pos: p, uv, normal: [0.0, 0.0, 1.0], layer: light, sid: mesh::sid::WEAPON });
                }
            }
        }
        let n_dyn = self.dynamic.write(device, queue, &dyn_verts);
        let n_spr = self.sprites_buf.write(device, queue, &sprite_verts);
        let n_glow = self.glow_buf.write(device, queue, &glow_verts);
        let n_weap = self.weapon_buf.write(device, queue, &weapon_verts);

        let alarm_pulse = if world.alarm.active { (0.5 + 0.5 * (frame.time * std::f64::consts::PI).sin()) as f32 } else { 0.0 };
        self.prepare_post(device, queue, size, frame, cam.roll, alarm_pulse);
        let targets = self.targets.as_ref().expect("targets");
        let level = self.level.as_ref().expect("level set");

        // ---- Scene pass.
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &targets.color,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &targets.depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &level.scene_bg, &[]);
            pass.set_pipeline(&self.world_pipeline);
            pass.set_vertex_buffer(0, level.static_vb.slice(..));
            pass.draw(0..level.static_count, 0..1);
            if n_dyn > 0 {
                pass.set_vertex_buffer(0, self.dynamic.buf.slice(..));
                pass.draw(0..n_dyn, 0..1);
            }
            if n_spr > 0 {
                pass.set_pipeline(&self.sprite_pipeline);
                pass.set_vertex_buffer(0, self.sprites_buf.buf.slice(..));
                pass.draw(0..n_spr, 0..1);
            }
            if n_glow > 0 {
                pass.set_pipeline(&self.glow_pipeline);
                pass.set_vertex_buffer(0, self.glow_buf.buf.slice(..));
                pass.draw(0..n_glow, 0..1);
            }
            if n_weap > 0 {
                pass.set_pipeline(&self.weapon_pipeline);
                pass.set_vertex_buffer(0, self.weapon_buf.buf.slice(..));
                pass.draw(0..n_weap, 0..1);
            }
        }
        self.post_pass(encoder, target);
    }
}
