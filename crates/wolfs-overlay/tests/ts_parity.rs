//! Pixel parity with the TypeScript original. `fixtures/ts_scenes.json` lists 44 scenes (HUD at several health values,
//! glances and winces, every crosshair with hit and kill marks, messages, every screen, the dev readouts) with the
//! FNV-1a hash of the RGB frame the TypeScript functions (`drawCrosshair`, `drawHud`, `MessageTracker.draw`,
//! `drawScreen`, `drawFrameTime`, `drawTacticsHeader`, in that order) drew over an opaque test pattern. Each scene is
//! drawn here with the Rust functions in the same order over the same pattern; the hashes must match exactly.

use serde_json::Value;
use wolfs_game::feedback::{HitMark, MessageMark};
use wolfs_game::image::RgbaImage;
use wolfs_game::options::Options;
use wolfs_game::tactics::TacticsStatus;
use wolfs_game::ui::menu::UiState;
use wolfs_game::ui::screens::{OptionsFrom, Screen};
use wolfs_game::ui::summary::SummaryRow;
use wolfs_overlay::*;
use wolfs_sim::core::Vec2;
use wolfs_sim::sim::{Keys, Player, WeaponId};

fn weapon(s: &str) -> WeaponId {
    match s { "knife" => WeaponId::Knife, "pistol" => WeaponId::Pistol, "lmg" => WeaponId::Lmg, _ => WeaponId::Hmg }
}
fn status(s: &str) -> TacticsStatus {
    match s { "off" => TacticsStatus::Off, "checking" => TacticsStatus::Checking, "connected" => TacticsStatus::Connected, "noServer" => TacticsStatus::NoServer, _ => TacticsStatus::Denied }
}
fn bg(x: u32, y: u32) -> [u8; 4] {
    [((x * 7 + y * 3) & 255) as u8, ((x * 5) & 255) as u8, ((y * 11) & 255) as u8, 255]
}

#[test]
fn overlay_matches_the_typescript_original_pixel_for_pixel() {
    let index: Value = serde_json::from_str(include_str!("fixtures/ts_scenes.json")).unwrap();
    let mut bad = Vec::new();
    for s in index.as_array().unwrap() {
        let name = s["name"].as_str().unwrap();
        let mut img = RgbaImage::new(320, 184);
        for y in 0..184 { for x in 0..320 { img.put(x as i32, y as i32, bg(x, y)); } }
        let player = s.get("player").map(|p| Player {
            pos: Vec2::default(), angle: 0.0,
            health: p["health"].as_i64().unwrap() as i32, ammo: p["ammo"].as_i64().unwrap() as i32,
            weapons: p["weapons"].as_array().unwrap().iter().map(|w| weapon(w.as_str().unwrap())).collect(),
            current: weapon(p["current"].as_str().unwrap()),
            keys: Keys { brass: p["keys"]["brass"].as_bool().unwrap(), iron: p["keys"]["iron"].as_bool().unwrap() },
            cooldown: 0.0, fire_held: false, fire_pending: false, last_shot_tick: 0, last_shot_weapon: WeaponId::Knife, god: false, moved: false,
        });
        if let Some(w) = s.get("crosshair").and_then(|v| v.as_str()) {
            let hit = s.get("hit").map(|h| HitMark { kill: h["kill"].as_bool().unwrap(), strength: h["strength"].as_f64().unwrap() });
            crosshair::draw_crosshair(&mut img, weapon(w), hit);
        }
        if let Some(p) = &player {
            hud::draw_hud(&mut img, p, s.get("wince").and_then(|v| v.as_bool()).unwrap_or(false), s.get("gaze").and_then(|v| v.as_i64()).unwrap_or(0) as i8);
        }
        if let Some(m) = s.get("message") {
            let text: &'static str = Box::leak(m["text"].as_str().unwrap().to_string().into_boxed_str());
            messages::draw_message(&mut img, &MessageMark { text, alpha: m["alpha"].as_f64().unwrap() });
        }
        let rows: Vec<SummaryRow>;
        if let Some(u) = s.get("ui") {
            let screen = match u["screen"].as_str().unwrap() { "title" => Screen::Title, "intro" => Screen::Intro, "playing" => Screen::Playing, "paused" => Screen::Paused, "dead" => Screen::Dead, "summary" => Screen::Summary, _ => Screen::Options };
            let o = &u["options"];
            let ui = UiState { screen, sel: u["sel"].as_u64().unwrap() as usize,
                options_from: if u["optionsFrom"] == "title" { OptionsFrom::Title } else { OptionsFrom::Paused },
                has_save: u["hasSave"].as_bool().unwrap(),
                options: Options { gamma: o["gamma"].as_f64().unwrap(), sensitivity: o["sensitivity"].as_f64().unwrap(), volume: o["volume"].as_f64().unwrap(), tactical_ai: o.get("tacticalAi").and_then(|v| v.as_bool()).unwrap_or(false) },
                since: 0.0 };
            let info_v = s.get("info");
            rows = info_v.and_then(|i| i.get("summary")).map(|sm| sm["rows"].as_array().unwrap().iter().map(|r| SummaryRow { label: Box::leak(r["label"].as_str().unwrap().to_string().into_boxed_str()), value: r["value"].as_str().unwrap().to_string() }).collect()).unwrap_or_default();
            let info = ScreenInfo {
                summary: info_v.and_then(|i| i.get("summary")).map(|sm| SummaryInfo { name: sm["name"].as_str().unwrap(), rows: &rows }),
                death_text_visible: info_v.and_then(|i| i.get("deathCam")).map(|d| d["textVisible"].as_bool().unwrap()),
                tactics: info_v.and_then(|i| i.get("tactics")).map(|t| status(t.as_str().unwrap())),
            };
            let dim = screens::screen_dim(&ui, &info);
            if dim < 1.0 { canvas::scale_rows(&mut img, 0, 160, dim); }
            screens::draw_screen(&mut img, &ui, &info);
        }
        if let Some(ms) = s.get("frameMs").and_then(|v| v.as_f64()) { screens::draw_frame_time(&mut img, ms); }
        if let Some(h) = s.get("header") {
            screens::draw_tactics_header(&mut img, &TacticsHeader { status: status(h["status"].as_str().unwrap()), squads: h["squads"].as_u64().unwrap() as usize, total: h["total"].as_u64().unwrap() });
        }
        let mut h: u32 = 0x811c_9dc5;
        for px in img.data.chunks(4) {
            for &b in &px[..3] {
                h ^= u32::from(b);
                h = h.wrapping_mul(0x0100_0193);
            }
        }
        if format!("{h:08x}") != s["rgbFnv"].as_str().unwrap() {
            bad.push(name.to_string());
        }
    }
    assert!(bad.is_empty(), "scenes that differ from the TypeScript frames: {bad:?}");
}
