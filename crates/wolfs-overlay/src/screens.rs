//! Menu and game screens and the dev readouts (port of `src/render/screens.ts`), in the HUD's colours.

use wolfs_game::image::RgbaImage;
use wolfs_game::options::option_range;
use wolfs_game::tactics::TacticsStatus;
use wolfs_game::tactics::log::{DecisionLogEntry, LOG_ENTRIES, format_log_lines};
use wolfs_game::ui::font::{SCREEN_H, SCREEN_W};
use wolfs_game::ui::menu::{ItemId, LaidItem, UiState, layout_items};
use wolfs_game::ui::screens::{OptionsFrom, Screen};
use wolfs_game::ui::summary::SummaryRow;
use wolfs_game::ui::text;

use crate::canvas::{Rgb, fill_rect};
use crate::font::{draw_text, text_width};
use crate::hud::{BAR, HUD_WARN, ICON_EMPTY, ICON_MISSING, ICON_OWNED, ICON_SELECTED, VALUE};

pub const SCREEN_BG: Rgb = BAR;
pub const TEXT_INK: Rgb = VALUE;
pub const ITEM_SELECTED: Rgb = ICON_SELECTED;
pub const ITEM_IDLE: Rgb = ICON_OWNED;
pub const ITEM_DISABLED: Rgb = ICON_EMPTY;
pub const ACCENT: Rgb = HUD_WARN;
pub const SLIDER_FILL: Rgb = ICON_OWNED;
const SLIDER_FILL_SELECTED: Rgb = ICON_SELECTED;
const SLIDER_TRACK: Rgb = ICON_MISSING;
/// Text over a frozen frame gets a 1 px shadow down and right.
const SHADOW: Rgb = [12, 11, 10];
/// Paused, death, summary and options over the pause darken the view rows to this fraction.
pub const SCREEN_DIM: f64 = 0.3;

const TITLE_Y: i32 = 36;
const TITLE_SCALE: i32 = 3;
const HEADER_SCALE: i32 = 2;
const HEADER_Y: i32 = 36;
const OPTIONS_HEADER_Y: i32 = 24;
const SUMMARY_HEADER_Y: i32 = 28;
const SUMMARY_NAME_Y: i32 = 50;
const SUMMARY_ROWS_Y: i32 = 70;
const SUMMARY_ROW_GAP: i32 = 12;
const SUMMARY_LABEL_X: i32 = 112;
const SUMMARY_VALUE_RIGHT: i32 = 208;
const SUMMARY_PROMPT_Y: i32 = 122;
const DEAD_Y: i32 = 76;
const CLICK_TO_PLAY_Y: i32 = 60;
const INTRO_W: i32 = 280;
const INTRO_LINE: i32 = 10;
const INTRO_PARA: i32 = 6;
const INTRO_PROMPT_Y: i32 = 164;
const TRACK_H: i32 = 3;

/// The finished level's name and summary rows.
#[derive(Clone, Copy, Debug)]
pub struct SummaryInfo<'a> {
    pub name: &'a str,
    pub rows: &'a [SummaryRow],
}

/// What some screens show besides the UI state.
#[derive(Clone, Copy, Debug, Default)]
pub struct ScreenInfo<'a> {
    pub summary: Option<SummaryInfo<'a>>,
    /// While the death camera runs: whether its text may show yet. The death screen then does not dim the view (the
    /// renderer has darkened it already). `None`: death dims and shows the text at once.
    pub death_text_visible: Option<bool>,
    /// The Tactical AI advisor's status, shown under its toggle on the options screen; None or Off shows nothing.
    pub tactics: Option<TacticsStatus>,
}

/// Greedy word wrap: lines of whole words, each at most `max_w` pixels wide at scale 1.
pub fn wrap_text(s: &str, max_w: i32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in s.split(' ') {
        let next = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if !line.is_empty() && text_width(&next, 1) > max_w {
            lines.push(std::mem::replace(&mut line, word.to_string()));
        } else {
            line = next;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

fn put_text(img: &mut RgbaImage, shadow: bool, x: i32, y: i32, s: &str, col: Rgb, scale: i32) {
    if shadow {
        draw_text(img, x + 1, y + 1, s, SHADOW, scale, 1.0);
    }
    draw_text(img, x, y, s, col, scale, 1.0);
}

fn centred(img: &mut RgbaImage, shadow: bool, y: i32, s: &str, col: Rgb, scale: i32) {
    put_text(img, shadow, (SCREEN_W - text_width(s, scale)) >> 1, y, s, col, scale);
}

fn tactics_status_text(s: TacticsStatus) -> Option<&'static str> {
    match s {
        TacticsStatus::Off => None,
        TacticsStatus::Checking => Some(text::TACTICS_CHECKING),
        TacticsStatus::Connected => Some(text::TACTICS_CONNECTED),
        TacticsStatus::NoServer => Some(text::TACTICS_NO_SERVER),
        TacticsStatus::Denied => Some(text::TACTICS_DENIED),
    }
}

fn draw_items(img: &mut RgbaImage, shadow: bool, ui: &UiState, items: &[LaidItem], tactics: Option<TacticsStatus>) {
    for (n, item) in items.iter().enumerate() {
        let selected = n == ui.sel && item.enabled;
        let colour = if !item.enabled {
            ITEM_DISABLED
        } else if selected {
            ITEM_SELECTED
        } else {
            ITEM_IDLE
        };
        put_text(img, shadow, item.x, item.y, item.label, colour, 1);
        if let (Some(note), Some((nx, ny))) = (item.note, item.note_at) {
            put_text(img, shadow, nx, ny, note, ITEM_DISABLED, 1);
        }
        if selected {
            fill_rect(img, item.x - 7, item.y + 3, 3, 1, ACCENT);
        }
        if item.id == ItemId::TacticalAi {
            let on = ui.options.tactical_ai;
            if let Some((vx, vy)) = item.value_at {
                put_text(img, shadow, vx, vy, if on { text::ON } else { text::OFF }, colour, 1);
            }
            if let (Some(status), Some((nx, ny))) = (tactics.and_then(tactics_status_text), item.note_at) {
                put_text(img, shadow, nx, ny, status, ITEM_DISABLED, 1);
            }
        }
        if let (Some(track), ItemId::Option(key)) = (item.track, item.id) {
            let (lo, hi) = option_range(key);
            let t = ((ui.options.get(key) - lo) / (hi - lo)).clamp(0.0, 1.0);
            let fill = (t * f64::from(track.w)).round() as i32;
            let y = item.y + 2;
            fill_rect(img, track.x, y, track.w, TRACK_H, SLIDER_TRACK);
            fill_rect(img, track.x, y, fill, TRACK_H, if selected { SLIDER_FILL_SELECTED } else { SLIDER_FILL });
        }
    }
}

/// Whether a screen clears the whole frame to SCREEN_BG (title, intro, options opened from the title).
pub fn clears_frame(ui: &UiState) -> bool {
    matches!(ui.screen, Screen::Title | Screen::Intro) || (ui.screen == Screen::Options && ui.options_from == OptionsFrom::Title)
}

/// How much the screen darkens the 3D view: SCREEN_DIM over a frozen frame (pause, death without the death camera,
/// summary, options from the pause), 1 elsewhere.
pub fn screen_dim(ui: &UiState, info: &ScreenInfo) -> f64 {
    let death_cam = ui.screen == Screen::Dead && info.death_text_visible.is_some();
    if clears_frame(ui) || ui.screen == Screen::Playing || death_cam { 1.0 } else { SCREEN_DIM }
}

/// Draws the screen of `ui`. Title, intro and options from the title clear the whole frame to SCREEN_BG first;
/// other screens draw over the view with a 1 px text shadow (the caller dims the view, see `screen_dim`).
pub fn draw_screen(img: &mut RgbaImage, ui: &UiState, info: &ScreenInfo) {
    let clear = clears_frame(ui);
    if clear {
        fill_rect(img, 0, 0, SCREEN_W, SCREEN_H, SCREEN_BG);
    }
    let shadow = !clear;
    match ui.screen {
        Screen::Title => {
            centred(img, shadow, TITLE_Y, text::TITLE, TEXT_INK, TITLE_SCALE);
            draw_items(img, shadow, ui, &layout_items(ui.screen, ui.has_save), None);
        }
        Screen::Intro => {
            let paras: Vec<Vec<String>> = text::INTRO.iter().map(|p| wrap_text(p, INTRO_W)).collect();
            let lines: i32 = paras.iter().map(|p| p.len() as i32).sum();
            let h = lines * INTRO_LINE + (paras.len() as i32 - 1) * INTRO_PARA;
            let mut y = (INTRO_PROMPT_Y - h) >> 1;
            let x = (SCREEN_W - INTRO_W) >> 1;
            for p in &paras {
                for line in p {
                    put_text(img, shadow, x, y, line, TEXT_INK, 1);
                    y += INTRO_LINE;
                }
                y += INTRO_PARA;
            }
            centred(img, shadow, INTRO_PROMPT_Y, text::PRESS_ANY_KEY, ITEM_IDLE, 1);
        }
        Screen::Playing => centred(img, shadow, CLICK_TO_PLAY_Y, text::CLICK_TO_PLAY, TEXT_INK, 1),
        Screen::Paused => {
            centred(img, shadow, HEADER_Y, text::PAUSED, TEXT_INK, HEADER_SCALE);
            draw_items(img, shadow, ui, &layout_items(ui.screen, ui.has_save), None);
        }
        Screen::Options => {
            centred(img, shadow, OPTIONS_HEADER_Y, text::OPTIONS, TEXT_INK, HEADER_SCALE);
            draw_items(img, shadow, ui, &layout_items(ui.screen, ui.has_save), info.tactics);
        }
        Screen::Dead => {
            if info.death_text_visible.unwrap_or(true) {
                centred(img, shadow, DEAD_Y, text::DIED, TEXT_INK, 1);
            }
        }
        Screen::Summary => {
            centred(img, shadow, SUMMARY_HEADER_Y, text::LEVEL_COMPLETE, TEXT_INK, HEADER_SCALE);
            if let Some(sum) = info.summary {
                centred(img, shadow, SUMMARY_NAME_Y, sum.name, ITEM_IDLE, 1);
                for (n, r) in sum.rows.iter().enumerate() {
                    let y = SUMMARY_ROWS_Y + n as i32 * SUMMARY_ROW_GAP;
                    put_text(img, shadow, SUMMARY_LABEL_X, y, r.label, ITEM_IDLE, 1);
                    put_text(img, shadow, SUMMARY_VALUE_RIGHT - text_width(&r.value, 1), y, &r.value, TEXT_INK, 1);
                }
            }
            centred(img, shadow, SUMMARY_PROMPT_Y, text::PRESS_ANY_KEY, ITEM_IDLE, 1);
        }
    }
}

/// `Number.prototype.toFixed(1)` for a finite non-negative number: halves of the exact value round up.
pub fn to_fixed_1(v: f64) -> String {
    if !v.is_finite() {
        return format!("{v}");
    }
    let neg = v < 0.0;
    // Enough digits to see the exact binary value past the first decimal.
    let s = format!("{:.60}", v.abs());
    let (int, frac) = s.split_once('.').unwrap_or((&s, ""));
    let mut digits: Vec<u8> = int.bytes().chain(frac.bytes().take(1)).map(|b| b - b'0').collect();
    let rest = &frac[1.min(frac.len())..];
    let up = rest.as_bytes().first().is_some_and(|&b| b >= b'5');
    if up {
        let mut i = digits.len();
        loop {
            if i == 0 {
                digits.insert(0, 1);
                break;
            }
            i -= 1;
            if digits[i] == 9 {
                digits[i] = 0;
            } else {
                digits[i] += 1;
                break;
            }
        }
    }
    let n = digits.len();
    let int: String = digits[..n - 1].iter().map(|d| char::from(b'0' + d)).collect();
    let sign = if neg && digits.iter().any(|&d| d != 0) { "-" } else { "" };
    format!("{sign}{int}.{}", digits[n - 1])
}

const FRAME_TIME_X: i32 = 2;
const FRAME_TIME_Y: i32 = 2;

/// Dev (F3): the smoothed frame time, e.g. "16.7 ms", top-left of the view, with a shadow.
pub fn draw_frame_time(img: &mut RgbaImage, ms: f64) {
    put_text(img, true, FRAME_TIME_X, FRAME_TIME_Y, &format!("{} {}", to_fixed_1(ms), text::DEV_MS), TEXT_INK, 1);
}

const TACTICS_HEADER_Y: i32 = 2;
const TACTICS_HEADER_MARGIN: i32 = 2;

/// What the F4 header shows: the advisor status, the squads in a fight now, the decisions logged since page load.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TacticsHeader {
    pub status: TacticsStatus,
    pub squads: usize,
    pub total: u64,
}

fn header_status(s: TacticsStatus) -> &'static str {
    match s {
        TacticsStatus::Off => "off",
        TacticsStatus::Checking => "checking",
        TacticsStatus::Connected => "connected",
        TacticsStatus::NoServer => "no server",
        TacticsStatus::Denied => "blocked",
    }
}

/// `AI <status>  squads <n>  decisions <total>`.
pub fn tactics_header_text(h: &TacticsHeader) -> String {
    format!("AI {}  squads {}  decisions {}", header_status(h.status), h.squads, h.total)
}

/// F4 (dev): one line over the decision log, right-aligned at row 2 with a 2 px margin.
pub fn draw_tactics_header(img: &mut RgbaImage, h: &TacticsHeader) {
    let s = tactics_header_text(h);
    put_text(img, true, SCREEN_W - TACTICS_HEADER_MARGIN - text_width(&s, 1), TACTICS_HEADER_Y, &s, TEXT_INK, 1);
}

/// Top of the F4 decision log, under the F3 readout's rows.
pub const TACTICS_LOG_Y: i32 = 12;
const TACTICS_LOG_X: i32 = 2;
const TACTICS_LOG_LINE: i32 = 8;

/// F4 (dev): the last LOG_ENTRIES decisions, oldest at the top, three lines each, the first in the accent colour.
pub fn draw_tactics_log(img: &mut RgbaImage, entries: &[DecisionLogEntry]) {
    let mut y = TACTICS_LOG_Y;
    for e in &entries[entries.len().saturating_sub(LOG_ENTRIES)..] {
        for (i, line) in format_log_lines(e).iter().enumerate() {
            put_text(img, true, TACTICS_LOG_X, y, line, if i == 0 { ACCENT } else { TEXT_INK }, 1);
            y += TACTICS_LOG_LINE;
        }
    }
}
