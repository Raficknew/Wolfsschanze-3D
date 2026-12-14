//! The renderer preview scenes drawn with the real art atlas: `cargo run -p wolfs-art --release --example scenes [dir]`.

//! Renders preview frames of level 1 offscreen to PNG (native only, wgpu's GL backend; on a machine without a GPU
//! Mesa's llvmpipe does the work). Usage: `cargo run -p wolfs-render --release --example preview [out_dir]`.

use std::rc::Rc;

use wolfs_game::feedback::{DynLight, death_cam};
use wolfs_game::image::RgbaImage;
use wolfs_render::{Frame, Renderer, wgpu};
use wolfs_sim::core::Vec2;
use wolfs_sim::level::{data, parse_level};
use wolfs_sim::sim::{AiState, WeaponId, World, create_world, default_loadout};

const W: u32 = 960;
const H: u32 = 552;

struct Shot {
    name: &'static str,
    world: Option<World>,
    time: f64,
    death: Option<wolfs_game::feedback::DeathCam>,
    iris: f32,
    dim: f32,
    flash: bool,
}

fn level1(level: &Rc<wolfs_sim::level::ParsedLevel>, x: f64, y: f64, angle: f64) -> World {
    let mut w = create_world(level.clone(), 7, &default_loadout());
    w.player.pos = Vec2::new(x, y);
    w.player.angle = angle;
    w.tick = 600;
    w
}

fn hud_bar() -> RgbaImage {
    // A stand-in for the overlay worker's HUD: the bar under the view and a crosshair.
    let mut img = RgbaImage::new(320, 184);
    for y in 160..184 {
        for x in 0..320 {
            img.put(x, y, if y == 160 { [70, 64, 58, 255] } else { [28, 26, 24, 255] });
        }
    }
    for d in [-4, -3, 3, 4] {
        img.put(160 + d, 80, [235, 228, 210, 255]);
        img.put(160, 80 + d, [235, 228, 210, 255]);
    }
    img
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "/tmp/art-previews".into());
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
    shots.push(Shot { name: "0-title-no-world", world: None, time: 1.0, death: None, iris: 0.0, dim: 1.0, flash: false });
    shots.push(Shot { name: "1-start-cellar", world: Some(level1(&level, 1.6, 25.5, 0.0)), time: 3.0, death: None, iris: 0.0, dim: 1.0, flash: false });
    {
        let mut w = level1(&level, 15.4, 26.6, -0.62);
        // One guard firing, one dead on the floor.
        w.enemies[1].last_shot_tick = w.tick;
        w.enemies[2].state = AiState::Dead;
        w.enemies[2].death_tick = w.tick - 100;
        shots.push(Shot { name: "2-guard-room", world: Some(w), time: 4.2, death: None, iris: 0.0, dim: 1.0, flash: true });
    }
    {
        let mut w = level1(&level, 8.5, 19.6, 0.05);
        w.alarm.active = true;
        shots.push(Shot { name: "3-hub-alarm", world: Some(w), time: 5.0, death: None, iris: 0.0, dim: 1.0, flash: false });
    }
    shots.push(Shot { name: "3b-hub-calm", world: Some(level1(&level, 8.5, 19.6, 0.05)), time: 5.0, death: None, iris: 0.0, dim: 1.0, flash: false });
    {
        let mut w = level1(&level, 8.5, 19.6, 0.05);
        w.alarm.active = true;
        shots.push(Shot { name: "3c-hub-alarm-peak", world: Some(w), time: 5.5, death: None, iris: 0.0, dim: 1.0, flash: false });
    }
    shots.push(Shot { name: "4-store-dogs", world: Some(level1(&level, 17.0, 16.6, -0.9)), time: 6.0, death: None, iris: 0.0, dim: 1.0, flash: false });
    {
        let mut w = level1(&level, 29.5, 9.0, -1.22);
        w.player.weapons.push(wolfs_sim::sim::WeaponId::Lmg);
        w.player.current = wolfs_sim::sim::WeaponId::Lmg;
        shots.push(Shot { name: "5-boss-arena", world: Some(w), time: 7.0, death: None, iris: 0.0, dim: 1.0, flash: false });
    }
    shots.push(Shot { name: "6-death-cam", world: Some(level1(&level, 15.4, 26.6, -0.62)), time: 8.0, death: Some(death_cam(0.9)), iris: 0.0, dim: 1.0, flash: false });
    shots.push(Shot { name: "7-iris", world: Some(level1(&level, 1.6, 25.5, 0.0)), time: 9.0, death: None, iris: 0.55, dim: 1.0, flash: false });
    shots.push(Shot { name: "8-pause-dim", world: Some(level1(&level, 8.5, 19.6, 3.1)), time: 10.0, death: None, iris: 0.0, dim: wolfs_render::SCREEN_DIM, flash: false });
    shots.push(Shot { name: "9-armoury", world: Some(level1(&level, 25.0, 15.5, 0.3)), time: 11.0, death: None, iris: 0.0, dim: 1.0, flash: false });

    // Props: the test level's left room holds every pickup kind and all four decor kinds; then each weapon in hand.
    let test = Rc::new(parse_level(data::test_level()).unwrap());
    shots.push(Shot { name: "p1-props-room", world: Some(level1(&test, 6.2, 3.2, -2.75)), time: 12.0, death: None, iris: 0.0, dim: 1.0, flash: false });
    shots.push(Shot { name: "p2-props-close", world: Some(level1(&test, 3.0, 2.7, -1.75)), time: 12.5, death: None, iris: 0.0, dim: 1.0, flash: false });
    for (i, id) in [WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg, WeaponId::Hmg].into_iter().enumerate() {
        for fire in [false, true] {
            let mut w = level1(&level, 25.0, 15.5, 0.3);
            w.player.weapons = vec![WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg, WeaponId::Hmg];
            w.player.current = id;
            if fire {
                w.player.last_shot_tick = w.tick - 1;
                w.player.last_shot_weapon = id;
            }
            let name: &'static str = Box::leak(format!("w{}-{:?}{}", i, id, if fire { "-fire" } else { "" }).into_boxed_str());
            shots.push(Shot { name, world: Some(w), time: 13.0, death: None, iris: 0.0, dim: 1.0, flash: fire && id != WeaponId::Knife });
        }
    }

    // SCENES_ONLY=w renders only the shots whose name starts with it (e.g. the weapons).
    if let Ok(only) = std::env::var("SCENES_ONLY") {
        shots.retain(|s| s.name.starts_with(only.as_str()));
    }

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
    let overlay = hud_bar();

    for shot in &shots {
        let at = shot.world.as_ref().map_or(Vec2::default(), |w| w.player.pos);
        let flash = [DynLight { x: at.x, y: at.y, color: [1.0, 0.9, 0.7], intensity: 3.0, radius: 4.0 }];
        let dyn_lights: &[DynLight] = if shot.flash { &flash } else { &[] };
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
                dim: shot.dim,
                iris: shot.iris,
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
