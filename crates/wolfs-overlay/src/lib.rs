//! The 2D overlay of Wolfsschanze, drawn on the CPU into a 320x184 RGBA image that the renderer composites over the
//! 3D view: the HUD bar, the crosshair and hit confirm, the message line, the menu and game screens, and the dev
//! readouts. Transparent wherever the 3D view shows through. Port of the drawing in `src/render/{font,hud,crosshair,
//! messages,screens}.ts` and the art of `src/art/{portrait,hudIcons}.ts`, pixel for pixel; stage 4 restyles it.

pub mod canvas;
pub mod crosshair;
pub mod font;
pub mod hud;
pub mod icons;
pub mod messages;
pub mod palette;
pub mod portrait;
pub mod screens;

use wolfs_game::feedback::{HitMark, MessageMark, portrait_gaze};
use wolfs_game::image::RgbaImage;
use wolfs_game::tactics::log::DecisionLogEntry;
use wolfs_game::ui::font::{SCREEN_H, SCREEN_W, VIEW_H};
use wolfs_game::ui::menu::UiState;
use wolfs_sim::sim::World;

pub use screens::{ScreenInfo, SummaryInfo, TacticsHeader};

/// Size of the overlay image in logical pixels: 160 view rows plus the 24-row HUD bar.
pub const OVERLAY_W: u32 = SCREEN_W as u32;
pub const OVERLAY_H: u32 = SCREEN_H as u32;
/// Rows of the 3D view; the HUD bar covers the rest.
pub const OVERLAY_VIEW_H: u32 = VIEW_H as u32;

/// The F4 dev readout: its header and the logged decisions (oldest first; the last LOG_ENTRIES are drawn).
#[derive(Clone, Copy, Debug)]
pub struct TacticsOverlay<'a> {
    pub header: TacticsHeader,
    pub entries: &'a [DecisionLogEntry],
}

/// Everything one overlay frame shows.
#[derive(Clone, Copy, Debug)]
pub struct OverlayInput<'a> {
    /// The world being played or frozen; None on the title and the intro. The HUD and the crosshair need it.
    pub world: Option<&'a World>,
    /// Render seconds (the portrait's glances follow it).
    pub time: f64,
    /// Draw the HUD bar.
    pub hud: bool,
    /// Draw the crosshair for the weapon in hand (with `hit`'s confirm ticks).
    pub crosshair: bool,
    pub hit: Option<HitMark>,
    pub message: Option<MessageMark>,
    /// The portrait winces (the player was just hit).
    pub wince: bool,
    /// The screen to draw over everything, if any, with what it shows besides the state.
    pub screen: Option<(&'a UiState, &'a ScreenInfo<'a>)>,
    /// Dev F3: the smoothed frame time in ms.
    pub frame_time_ms: Option<f64>,
    /// Dev F4: the tactics header and decision log.
    pub tactics_log: Option<TacticsOverlay<'a>>,
}

/// What the renderer must do besides compositing the image.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OverlayOutput {
    /// Brightness factor for the 3D view rows under the overlay: 1 untouched, `screens::SCREEN_DIM` (0.3) under a
    /// screen drawn over the frozen frame. The HUD rows are opaque overlay and never dimmed.
    pub dim: f32,
}

/// Draws one overlay frame into `img` (320x184; cleared to transparent first). Order as in the TS renderer: crosshair,
/// HUD, message, screen (darkening what was drawn in the view rows before it, as the TS screen darkens the frozen
/// frame), frame time, tactics header and log.
pub fn draw_overlay(img: &mut RgbaImage, input: &OverlayInput) -> OverlayOutput {
    assert_eq!((img.width, img.height), (OVERLAY_W, OVERLAY_H), "the overlay is 320x184");
    img.clear();
    if let (true, Some(w)) = (input.crosshair, input.world) {
        crosshair::draw_crosshair(img, w.player.current, input.hit);
    }
    if let (true, Some(w)) = (input.hud, input.world) {
        hud::draw_hud(img, &w.player, input.wince, portrait_gaze(input.time));
    }
    if let Some(m) = &input.message {
        messages::draw_message(img, m);
    }
    let mut dim = 1.0;
    if let Some((ui, info)) = input.screen {
        dim = screens::screen_dim(ui, info);
        if dim < 1.0 {
            canvas::scale_rows(img, 0, VIEW_H, dim);
        }
        screens::draw_screen(img, ui, info);
    }
    if let Some(ms) = input.frame_time_ms {
        screens::draw_frame_time(img, ms);
    }
    if let Some(t) = &input.tactics_log {
        screens::draw_tactics_header(img, &t.header);
        screens::draw_tactics_log(img, t.entries);
    }
    OverlayOutput { dim: dim as f32 }
}
