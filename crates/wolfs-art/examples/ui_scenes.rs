//! Full frames with the new overlay: the 3D view with the art atlas, and the vector HUD, crosshair, messages and
//! screens of wolfs-overlay composited by the renderer. `cargo run -p wolfs-art --release --example ui_scenes [dir]`
//! (native only, wgpu's GL backend; Mesa's llvmpipe without a GPU). Writes to /tmp/ui-scenes by default.

use std::rc::Rc;

use wolfs_game::feedback::{DynLight, HitMark, MessageMark, death_cam};
use wolfs_game::image::RgbaImage;
use wolfs_game::options::DEFAULT_OPTIONS;
use wolfs_game::tactics::TacticsStatus;
use wolfs_game::ui::menu::{UiState, initial_ui};
use wolfs_game::ui::screens::{OptionsFrom, Screen};
use wolfs_game::ui::summary::summary_rows;
use wolfs_overlay::{OVERLAY_H, OVERLAY_W, OverlayInput, ScreenInfo, SummaryInfo, draw_overlay};
use wolfs_render::{Frame, Renderer, wgpu};
use wolfs_sim::core::Vec2;
use wolfs_sim::level::{data, parse_level};
use wolfs_sim::sim::{AiState, WeaponId, World, create_world, default_loadout};

const W: u32 = 1280;
const H: u32 = 736;

#[derive(Clone, Copy)]
enum Ui {
    None,
    Screen(Screen, OptionsFrom, usize),
    DeathText,
}

struct Shot {
    name: &'static str,
    world: Option<World>,
    time: f64,
    death: Option<wolfs_game::feedback::DeathCam>,
    flash: bool,
    hit: Option<HitMark>,
    message: Option<&'static str>,
    wince: bool,
    ui: Ui,
}

fn level1(level: &Rc<wolfs_sim::level::ParsedLevel>, x: f64, y: f64, angle: f64) -> World {
    let mut w = create_world(level.clone(), 7, &default_loadout());
    w.player.pos = Vec2::new(x, y);
    w.player.angle = angle;
    w.tick = 600;
    w
}

fn shot(name: &'static str, world: Option<World>, time: f64) -> Shot {
    Shot { name, world, time, death: None, flash: false, hit: None, message: None, wince: false, ui: Ui::None }
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "/tmp/ui-scenes".into());
    std::fs::create_dir_all(&out).unwrap();

    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgpu::Backends::GL;
    let instance = wgpu::Instance::new(desc);
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).expect("adapter");
    eprintln!("adapter: {:?}", adapter.get_info().name);
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: None,
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
        ..Default::default()
    }))
    .expect("device");

    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut renderer = Renderer::new(&device, &queue, format);
    renderer.set_atlas(&device, &queue, wolfs_art::build_atlas());
    let level = Rc::new(parse_level(data::level_1()).unwrap());

    let mut shots = Vec::new();
    shots.push(Shot { ui: Ui::Screen(Screen::Title, OptionsFrom::Title, 0), ..shot("0-title", None, 1.0) });
    shots.push(Shot { ui: Ui::Screen(Screen::Intro, OptionsFrom::Title, 0), ..shot("1-intro", None, 1.0) });
    {
        let mut w = level1(&level, 15.4, 26.6, -0.62);
        w.enemies[1].last_shot_tick = w.tick;
        w.enemies[2].state = AiState::Dead;
        w.enemies[2].death_tick = w.tick - 100;
        w.player.last_shot_tick = w.tick - 1;
        w.player.last_shot_weapon = WeaponId::Pistol;
        shots.push(Shot { flash: true, hit: Some(HitMark { kill: false, strength: 1.0 }), ..shot("2-guard-room-fight", Some(w), 4.2) });
    }
    {
        let mut w = level1(&level, 8.5, 19.6, 0.05);
        w.player.health = 18;
        w.alarm.active = true;
        shots.push(Shot { wince: true, message: Some(wolfs_game::ui::text::LOCKED_BRASS), ..shot("3-hub-alarm-hurt", Some(w), 5.5) });
    }
    {
        let mut w = level1(&level, 29.5, 9.0, -1.22);
        w.player.weapons = vec![WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg, WeaponId::Hmg];
        w.player.current = WeaponId::Lmg;
        w.player.keys.brass = true;
        w.player.health = 64;
        shots.push(Shot { hit: Some(HitMark { kill: true, strength: 1.0 }), ..shot("4-boss-arena", Some(w), 7.0) });
    }
    shots.push(Shot { ui: Ui::Screen(Screen::Paused, OptionsFrom::Paused, 0), ..shot("5-paused", Some(level1(&level, 8.5, 19.6, 3.1)), 10.0) });
    shots.push(Shot { ui: Ui::Screen(Screen::Options, OptionsFrom::Paused, 1), ..shot("6-options", Some(level1(&level, 8.5, 19.6, 3.1)), 10.0) });
    shots.push(Shot { ui: Ui::Screen(Screen::Summary, OptionsFrom::Paused, 0), ..shot("7-summary", Some(level1(&level, 25.0, 15.5, 0.3)), 11.0) });
    {
        let mut w = level1(&level, 15.4, 26.6, -0.62);
        w.player.health = 0;
        shots.push(Shot { death: Some(death_cam(2.5)), ui: Ui::DeathText, ..shot("8-death", Some(w), 8.0) });
    }
    shots.push(Shot { ui: Ui::Screen(Screen::Playing, OptionsFrom::Paused, 0), ..shot("9-click-to-play", Some(level1(&level, 1.6, 25.5, 0.0)), 3.0) });

    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("preview"),
        size: wgpu::Extent3d { width: W, height: H, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = target.create_view(&Default::default());
    let row = (W * 4).div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: (row * H) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut overlay = RgbaImage::new(OVERLAY_W, OVERLAY_H);

    for shot in &shots {
        let at = shot.world.as_ref().map_or(Vec2::default(), |w| w.player.pos);
        let flash = [DynLight { x: at.x, y: at.y, color: [1.0, 0.9, 0.7], intensity: 3.0, radius: 4.0 }];
        let dyn_lights: &[DynLight] = if shot.flash { &flash } else { &[] };
        let base = initial_ui(DEFAULT_OPTIONS, true, 0.0);
        let rows = shot.world.as_ref().map(|w| summary_rows(&w.stats, 187.0)).unwrap_or_default();
        let name = shot.world.as_ref().map(|w| w.level.source.name.clone()).unwrap_or_default();
        let (ui, info): (Option<UiState>, ScreenInfo) = match shot.ui {
            Ui::None => (None, ScreenInfo::default()),
            Ui::Screen(screen, from, sel) => (
                Some(UiState { screen, options_from: from, sel, ..base }),
                ScreenInfo {
                    summary: Some(SummaryInfo { name: &name, rows: &rows }),
                    tactics: Some(TacticsStatus::Connected),
                    ..ScreenInfo::default()
                },
            ),
            Ui::DeathText => (Some(UiState { screen: Screen::Dead, ..base }), ScreenInfo { death_text_visible: Some(true), ..ScreenInfo::default() }),
        };
        let drawn = draw_overlay(
            &mut overlay,
            &OverlayInput {
                world: shot.world.as_ref(),
                time: shot.time,
                hud: shot.world.is_some(),
                crosshair: shot.world.is_some() && shot.death.is_none(),
                hit: shot.hit,
                message: shot.message.map(|text| MessageMark { text, alpha: 1.0 }),
                wince: shot.wince,
                screen: ui.as_ref().map(|u| (u, &info)),
                frame_time_ms: None,
                tactics_log: None,
            },
        );
        let started = std::time::Instant::now();
        let mut enc = device.create_command_encoder(&Default::default());
        renderer.render(
            &device,
            &queue,
            &mut enc,
            &view,
            (W, H),
            &Frame {
                world: shot.world.as_ref(),
                time: shot.time,
                dyn_lights,
                death: shot.death,
                overlay: Some(&overlay),
                dim: drawn.dim,
                iris: 0.0,
                gamma: 1.0,
            },
        );
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: &target, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(H) },
            },
            wgpu::Extent3d { width: W, height: H, depth_or_array_layers: 1 },
        );
        queue.submit([enc.finish()]);
        let slice = readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |r| r.expect("map"));
        device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
        let data = slice.get_mapped_range().expect("mapped").to_vec();
        readback.unmap();
        let mut pixels = Vec::with_capacity((W * H * 4) as usize);
        for y in 0..H {
            let s = (y * row) as usize;
            pixels.extend_from_slice(&data[s..s + (W * 4) as usize]);
        }
        let path = format!("{out}/{}.png", shot.name);
        let file = std::fs::File::create(&path).unwrap();
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), W, H);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(&pixels).unwrap();
        eprintln!("{path} ({:.0} ms)", started.elapsed().as_secs_f64() * 1000.0);
    }
}
