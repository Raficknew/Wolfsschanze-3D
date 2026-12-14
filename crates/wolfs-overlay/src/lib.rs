//! The 2D overlay of Wolfsschanze, drawn on the CPU in vector ink (tiny-skia) into an RGBA image that the renderer
//! composites over the 3D view: the HUD bar, the crosshair and hit confirm, the message line, the menu and game
//! screens, and the dev readouts. Transparent wherever the 3D view shows through.
//!
//! Everything is laid out in the original 320x184 logical screen (the menus' `layout_items`, the HUD slots and the
//! mouse hit boxes all use it unchanged) and drawn at OVERLAY_SCALE texels per logical pixel, anti-aliased, in the
//! paper-and-ink look of the 1930s cartoon the 3D view and the characters share.

pub mod crosshair;
pub mod font;
pub mod hud;
pub mod icons;
pub mod lettering;
pub mod messages;
pub mod pen;
pub mod portrait;
pub mod screens;
pub mod style;

use std::cell::RefCell;

use tiny_skia::Pixmap;
use wolfs_game::feedback::{HitMark, MessageMark, portrait_gaze};
use wolfs_game::image::RgbaImage;
use wolfs_game::tactics::log::DecisionLogEntry;
use wolfs_game::ui::font::{SCREEN_H, SCREEN_W, VIEW_H};
use wolfs_game::ui::menu::UiState;
use wolfs_sim::sim::World;

pub use screens::{ScreenInfo, SummaryInfo, TacticsHeader};

/// Texels of the overlay image per logical pixel.
pub const OVERLAY_SCALE: u32 = 4;
/// Logical size of the overlay: 160 view rows plus the 24-row HUD bar.
pub const LOGICAL_W: u32 = SCREEN_W as u32;
pub const LOGICAL_H: u32 = SCREEN_H as u32;
/// Size of the overlay image in texels.
pub const OVERLAY_W: u32 = LOGICAL_W * OVERLAY_SCALE;
pub const OVERLAY_H: u32 = LOGICAL_H * OVERLAY_SCALE;
/// Logical rows of the 3D view; the HUD bar covers the rest.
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

/// The pixmap drawn into (kept between frames so a frame allocates nothing), the signature of the last frame drawn
/// and its finished image, so a frame that shows exactly what the last one did costs a copy, not a redraw.
struct Cache {
    pix: Option<Pixmap>,
    key: String,
    out: Vec<u8>,
    dim: f32,
}

thread_local! {
    static CACHE: RefCell<Cache> = const { RefCell::new(Cache { pix: None, key: String::new(), out: Vec::new(), dim: 1.0 }) };
}

/// Everything a frame's pixels depend on, as text: equal signatures draw equal images.
fn signature(input: &OverlayInput) -> String {
    use std::fmt::Write;
    let mut k = String::new();
    if let (true, Some(w)) = (input.crosshair, input.world) {
        let _ = write!(k, "x{:?}{:?}|", w.player.current, input.hit);
    }
    if let (true, Some(w)) = (input.hud, input.world) {
        let p = &w.player;
        let pose = portrait::portrait_pose(p.health, input.wince, portrait_gaze(input.time));
        let _ = write!(k, "h{} {} {:?} {:?} {:?} {:?}|", p.health, p.ammo, p.weapons, p.current, p.keys, pose);
    }
    if let Some(m) = &input.message {
        let _ = write!(k, "m{}{}|", m.text, m.alpha);
    }
    if let Some((ui, info)) = input.screen {
        let _ = write!(k, "s{ui:?}{info:?}|");
    }
    if let Some(ms) = input.frame_time_ms {
        let _ = write!(k, "f{}|", screens::to_fixed_1(ms));
    }
    if let Some(t) = &input.tactics_log {
        let _ = write!(k, "t{:?}{:?}|", t.header, t.entries);
    }
    k
}

/// Draws one overlay frame into `img` (OVERLAY_W x OVERLAY_H, overwritten; straight alpha). Order: crosshair, HUD,
/// message, screen (darkening what was drawn in the view rows before it, as the screen darkens the frozen frame),
/// frame time, tactics header and log.
pub fn draw_overlay(img: &mut RgbaImage, input: &OverlayInput) -> OverlayOutput {
    assert_eq!((img.width, img.height), (OVERLAY_W, OVERLAY_H), "the overlay is {OVERLAY_W}x{OVERLAY_H}");
    let key = signature(input);
    CACHE.with(|cell| {
        let mut c = cell.borrow_mut();
        if !c.out.is_empty() && c.key == key {
            if img.data != c.out {
                img.data.copy_from_slice(&c.out);
            }
            return OverlayOutput { dim: c.dim };
        }
        let mut pix = c.pix.take().unwrap_or_else(|| Pixmap::new(OVERLAY_W, OVERLAY_H).expect("pixmap"));
        pix.fill(tiny_skia::Color::TRANSPARENT);
        let mut pen = pen::Pen::new(pix, OVERLAY_SCALE as f32);
        let out = draw_into(&mut pen, input);
        pen::unpremultiply_into(&pen.pix, &mut img.data);
        c.pix = Some(pen.pix);
        c.out.clone_from(&img.data);
        c.key = key;
        c.dim = out.dim;
        out
    })
}

fn draw_into(pen: &mut pen::Pen, input: &OverlayInput) -> OverlayOutput {
    if let (true, Some(w)) = (input.crosshair, input.world) {
        crosshair::draw_crosshair(pen, w.player.current, input.hit);
    }
    if let (true, Some(w)) = (input.hud, input.world) {
        hud::draw_hud(pen, &w.player, input.wince, portrait_gaze(input.time));
    }
    if let Some(m) = &input.message {
        messages::draw_message(pen, m);
    }
    let mut dim = 1.0;
    if let Some((ui, info)) = input.screen {
        dim = screens::screen_dim(ui, info);
        if dim < 1.0 {
            pen.darken_rows(0.0, VIEW_H as f32, dim as f32);
        }
        screens::draw_screen(pen, ui, info);
    }
    if let Some(ms) = input.frame_time_ms {
        screens::draw_frame_time(pen, ms);
    }
    if let Some(t) = &input.tactics_log {
        screens::draw_tactics_header(pen, &t.header);
        screens::draw_tactics_log(pen, t.entries);
    }
    OverlayOutput { dim: dim as f32 }
}
