//! Writes PNG previews of the overlay (HUD at several health values, crosshairs, every screen) to
//! /tmp/overlay-previews, composited over a dark grey stand-in for the 3D view and scaled 3x.
//! `cargo run -p wolfs-overlay --example previews`

use std::fs::File;
use std::io::BufWriter;
use std::rc::Rc;

use wolfs_game::feedback::{HitMark, MessageMark};
use wolfs_game::image::RgbaImage;
use wolfs_game::options::DEFAULT_OPTIONS;
use wolfs_game::tactics::TacticsStatus;
use wolfs_game::ui::menu::{UiState, initial_ui};
use wolfs_game::ui::screens::{OptionsFrom, Screen};
use wolfs_game::ui::summary::summary_rows;
use wolfs_overlay::*;
use wolfs_sim::level::{data, parse_level};
use wolfs_sim::sim::{WeaponId, World, create_world, default_loadout};

const OUT: &str = "/tmp/overlay-previews";
const SCALE: u32 = 3;

fn save(name: &str, img: &RgbaImage, dim: f32) {
    let (w, h) = (img.width * SCALE, img.height * SCALE);
    let mut px = vec![0u8; (w * h * 3) as usize];
    for y in 0..h {
        for x in 0..w {
            let (sx, sy) = (x / SCALE, y / SCALE);
            let o = img.get(sx, sy);
            // The 3D view stand-in: a dark grey checker, dimmed like the renderer would.
            let base = if ((sx / 8) + (sy / 8)) % 2 == 0 { 70.0 } else { 54.0 };
            let v = if sy < OVERLAY_VIEW_H { base * f64::from(dim) } else { 0.0 };
            let a = f64::from(o[3]) / 255.0;
            let i = ((y * w + x) * 3) as usize;
            for c in 0..3 {
                px[i + c] = (f64::from(o[c]) * a + v * (1.0 - a)).round() as u8;
            }
        }
    }
    let file = File::create(format!("{OUT}/{name}.png")).unwrap();
    let mut enc = png::Encoder::new(BufWriter::new(file), w, h);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&px).unwrap();
}

fn world() -> World {
    let level = Rc::new(parse_level(data::level_1()).unwrap());
    create_world(level, 1, &default_loadout())
}

fn frame(name: &str, input: &OverlayInput) {
    let mut img = RgbaImage::new(OVERLAY_W, OVERLAY_H);
    let out = draw_overlay(&mut img, input);
    save(name, &img, out.dim);
}

fn base<'a>(w: &'a World) -> OverlayInput<'a> {
    OverlayInput {
        world: Some(w),
        time: 0.0,
        hud: true,
        crosshair: true,
        hit: None,
        message: None,
        wince: false,
        screen: None,
        frame_time_ms: None,
        tactics_log: None,
    }
}

fn main() {
    std::fs::create_dir_all(OUT).unwrap();
    let mut w = world();
    for h in [100, 70, 50, 30, 10, 0] {
        w.player.health = h;
        frame(&format!("hud-{h:03}"), &base(&w));
    }
    w.player.health = 85;
    frame("hud-wince", &OverlayInput { wince: true, ..base(&w) });
    w.player.weapons = vec![WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg, WeaponId::Hmg];
    w.player.current = WeaponId::Hmg;
    w.player.keys.brass = true;
    w.player.keys.iron = true;
    frame("hud-all-kill", &OverlayInput { hit: Some(HitMark { kill: true, strength: 1.0 }), ..base(&w) });
    w.player.ammo = 0;
    w.player.current = WeaponId::Knife;
    frame("hud-no-ammo", &OverlayInput {
        message: Some(MessageMark { text: wolfs_game::ui::text::LIFT_LOCKED, alpha: 1.0 }),
        ..base(&w)
    });

    let w = world();
    let rows = summary_rows(&w.stats, 187.0);
    let ui = initial_ui(DEFAULT_OPTIONS, true, 0.0);
    let screens: Vec<(&str, UiState, ScreenInfo)> = vec![
        ("screen-title", ui, ScreenInfo::default()),
        ("screen-intro", UiState { screen: Screen::Intro, ..ui }, ScreenInfo::default()),
        ("screen-playing", UiState { screen: Screen::Playing, ..ui }, ScreenInfo::default()),
        ("screen-paused", UiState { screen: Screen::Paused, ..ui }, ScreenInfo::default()),
        (
            "screen-options",
            UiState { screen: Screen::Options, options_from: OptionsFrom::Paused, sel: 3, ..ui },
            ScreenInfo { tactics: Some(TacticsStatus::Checking), ..Default::default() },
        ),
        ("screen-dead", UiState { screen: Screen::Dead, ..ui }, ScreenInfo::default()),
        (
            "screen-summary",
            UiState { screen: Screen::Summary, ..ui },
            ScreenInfo { summary: Some(SummaryInfo { name: &w.level.source.name, rows: &rows }), ..Default::default() },
        ),
    ];
    for (name, ui, info) in &screens {
        let world = if matches!(ui.screen, Screen::Title | Screen::Intro) { None } else { Some(&w) };
        frame(name, &OverlayInput { world, hud: world.is_some(), crosshair: world.is_some(), screen: Some((ui, info)), ..base(&w) });
    }
    frame("dev-readouts", &OverlayInput {
        frame_time_ms: Some(16.65),
        tactics_log: Some(TacticsOverlay { header: TacticsHeader { status: TacticsStatus::NoServer, squads: 2, total: 17 }, entries: &[] }),
        ..base(&w)
    });
    println!("previews in {OUT}");
}
