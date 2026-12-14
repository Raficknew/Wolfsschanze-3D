//! STAND-IN for the overlay worker's crate, with the API wolfs-web uses; dropped at merge.

use wolfs_game::feedback::{DeathCam, HitMark, MessageMark};
use wolfs_game::image::RgbaImage;
use wolfs_game::tactics::TacticsStatus;
use wolfs_game::tactics::log::DecisionLogEntry;
use wolfs_game::ui::menu::UiState;
use wolfs_game::ui::summary::SummaryRow;
use wolfs_sim::sim::World;

/// The summary's level name and rows.
#[derive(Clone, Debug, PartialEq)]
pub struct SummaryInfo {
    pub name: String,
    pub rows: Vec<SummaryRow>,
}

/// Screen extras (port of `ScreenInfo` in src/render/screens.ts).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScreenInfo {
    pub tactics: Option<TacticsStatus>,
    pub summary: Option<SummaryInfo>,
    pub death_cam: Option<DeathCam>,
}

/// F4: the tactical decision log and its header.
#[derive(Clone, Copy, Debug)]
pub struct TacticsLogView<'a> {
    pub status: TacticsStatus,
    pub squads: usize,
    pub total: u64,
    pub recent: &'a [DecisionLogEntry],
}

pub struct OverlayInput<'a> {
    /// The world whose HUD to draw (None: no HUD).
    pub world: Option<&'a World>,
    pub time: f64,
    pub hud: bool,
    pub crosshair: bool,
    pub hit: Option<HitMark>,
    pub message: Option<MessageMark>,
    pub wince: bool,
    pub screen: Option<(&'a UiState, &'a ScreenInfo)>,
    pub frame_time_ms: Option<f64>,
    pub tactics_log: Option<TacticsLogView<'a>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OverlayOutput {
    /// Share of the view's brightness the screen takes away.
    pub dim: f32,
}

pub fn draw_overlay(_img: &mut RgbaImage, _input: &OverlayInput) -> OverlayOutput {
    OverlayOutput::default()
}
