//! Menu and game screens and the dev readouts, as 1930s cartoon title cards: paper cards with a heavy ink border, a
//! fine inner rule and art-deco corners; the title over a sunburst on paper; the intro as a black silent-film
//! intertitle. The texts, the items and every position come from `wolfs_game::ui` unchanged (the mouse hit boxes of
//! `layout_items` are what the cards are built around); only the look is new.

use wolfs_game::options::option_range;
use wolfs_game::tactics::TacticsStatus;
use wolfs_game::tactics::log::{DecisionLogEntry, LOG_ENTRIES, format_log_lines};
use wolfs_game::ui::font::{GLYPH_H, SCREEN_H, SCREEN_W, VIEW_H};
use wolfs_game::ui::menu::{ItemId, LaidItem, UiState, layout_items};
use wolfs_game::ui::screens::{OptionsFrom, Screen};
use wolfs_game::ui::summary::SummaryRow;
use wolfs_game::ui::text;

use crate::font::text_width;
use crate::lettering::{self, Style};
use crate::pen::{Ink, Pen, Pt, circle, polygon, rrect};
use crate::style::{GREY, GREY_DARK, GREY_LIGHT, INK, PAPER, PAPER_DIM};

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
pub const DEAD_Y: i32 = 76;
pub const CLICK_TO_PLAY_Y: i32 = 60;
const INTRO_W: i32 = 280;
const INTRO_LINE: i32 = 10;
const INTRO_PARA: i32 = 6;
const INTRO_PROMPT_Y: i32 = 164;
const TRACK_H: f32 = 3.0;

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

/// Greedy word wrap: lines of whole words, each at most `max_w` logical units wide at scale 1.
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

// ---- Inks for each surface -----------------------------------------------------------------------------------------

/// Lettering on a paper card or the paper title.
struct OnPaper;
impl OnPaper {
    const SELECTED: Ink = INK;
    const IDLE: Ink = GREY_DARK;
    const DISABLED: Ink = GREY_LIGHT;
    const NOTE: Ink = GREY;
}

fn body(ink: Ink) -> Style {
    Style::body(ink)
}

/// A header on paper: fat ink letters with a grey drop shadow and a little bounce.
fn header_style() -> Style {
    Style { fill: INK, weight: 0.9, rim: 0.0, rim_ink: GREY_LIGHT, shadow: (0.9, 0.9), bounce: 0.25, inline: None }
}

/// The game's title: paper letters with a heavy ink rim and an ink drop shadow, bouncing like a cartoon title.
fn title_style() -> Style {
    Style { fill: PAPER, weight: 0.95, rim: 0.42, rim_ink: INK, shadow: (1.8, 1.8), bounce: 0.35, inline: None }
}

// ---- Cards and frames ----------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl Bounds {
    fn grow(self, m: f32) -> Self {
        self.grow_xy(m, m)
    }

    fn grow_xy(self, mx: f32, my: f32) -> Self {
        Self { x0: self.x0 - mx, y0: self.y0 - my, x1: self.x1 + mx, y1: self.y1 + my }
    }

    fn union(self, o: Bounds) -> Self {
        Self { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) }
    }

    fn text(x: f32, y: f32, s: &str, scale: f32) -> Self {
        Self { x0: x, y0: y, x1: x + lettering::text_w(s, scale), y1: y + (GLYPH_H + 1) as f32 * scale }
    }

    fn centred_text(y: f32, s: &str, scale: f32) -> Self {
        let w = lettering::text_w(s, scale);
        Self::text(SCREEN_W as f32 / 2.0 - w / 2.0, y, s, scale)
    }

    /// Widened to be symmetric about the screen centre (cards sit centred).
    fn centred(self) -> Self {
        let c = SCREEN_W as f32 / 2.0;
        let half = (c - self.x0).max(self.x1 - c);
        Self { x0: c - half, x1: c + half, ..self }
    }
}

/// An art-deco corner: a fan of three quarter rings and a diamond, at an inner corner (sx, sy point inwards).
fn deco_corner(pen: &mut Pen, x: f32, y: f32, sx: f32, sy: f32, ink: Ink) {
    for (k, r) in [2.2_f32, 3.6, 5.0].iter().enumerate() {
        let pts: Vec<Pt> = (0..=8)
            .map(|i| {
                let a = i as f32 / 8.0 * std::f32::consts::FRAC_PI_2;
                (x + sx * r * a.cos(), y + sy * r * a.sin())
            })
            .collect();
        pen.line(&pts, if k == 0 { 0.55 } else { 0.32 }, ink);
    }
    if let Some(p) = polygon(&[(x, y - 1.0 * sy.signum()), (x + sx, y), (x, y + sy), (x - sx * 0.0, y)]) {
        pen.fill(&p, ink);
    }
    pen.dot((x + sx * 0.9, y + sy * 0.9), 0.7, ink);
}

/// A paper title card over the view: drop shadow, paper, heavy ink border, fine inner rule, deco corners.
fn card(pen: &mut Pen, b: Bounds, paper: Ink, ink: Ink) {
    let (w, h) = (b.x1 - b.x0, b.y1 - b.y0);
    if let Some(p) = rrect(b.x0 + 2.4, b.y0 + 2.4, w, h, 3.0) {
        pen.fill(&p, INK.alpha(0.55));
    }
    if let Some(p) = rrect(b.x0, b.y0, w, h, 3.0) {
        pen.fill(&p, paper);
        if paper == PAPER || paper == PAPER_DIM {
            pen.fill_radial(&p, ((b.x0 + b.x1) / 2.0, (b.y0 + b.y1) / 2.0), w.max(h) * 0.75, PAPER.alpha(0.0), GREY_LIGHT.alpha(0.45));
        }
        pen.stroke(&p, 1.3, ink);
    }
    let i = 3.0;
    if let Some(p) = rrect(b.x0 + i, b.y0 + i, w - 2.0 * i, h - 2.0 * i, 1.6) {
        pen.stroke(&p, 0.35, ink);
    }
    let c = i + 1.6;
    deco_corner(pen, b.x0 + c, b.y0 + c, 1.0, 1.0, ink);
    deco_corner(pen, b.x1 - c, b.y0 + c, -1.0, 1.0, ink);
    deco_corner(pen, b.x0 + c, b.y1 - c, 1.0, -1.0, ink);
    deco_corner(pen, b.x1 - c, b.y1 - c, -1.0, -1.0, ink);
}

/// A one-line banner over the view: a smaller card with a double rule and a diamond at each end, no corner fans.
fn banner(pen: &mut Pen, b: Bounds, paper: Ink, ink: Ink) {
    let (w, h) = (b.x1 - b.x0, b.y1 - b.y0);
    if let Some(p) = rrect(b.x0 + 1.8, b.y0 + 1.8, w, h, 2.4) {
        pen.fill(&p, INK.alpha(0.55));
    }
    if let Some(p) = rrect(b.x0, b.y0, w, h, 2.4) {
        pen.fill(&p, paper);
        pen.stroke(&p, 1.1, ink);
    }
    if let Some(p) = rrect(b.x0 + 2.2, b.y0 + 2.2, w - 4.4, h - 4.4, 1.2) {
        pen.stroke(&p, 0.3, ink);
    }
    let cy = (b.y0 + b.y1) / 2.0;
    for x in [b.x0 + 5.0, b.x1 - 5.0] {
        if let Some(p) = polygon(&[(x, cy - 1.4), (x + 1.4, cy), (x, cy + 1.4), (x - 1.4, cy)]) {
            pen.fill(&p, ink);
        }
    }
}

/// A rule with a diamond in the middle, under a header.
fn flourish(pen: &mut Pen, cx: f32, y: f32, half: f32, ink: Ink) {
    pen.line(&[(cx - half, y), (cx - 2.6, y)], 0.4, ink);
    pen.line(&[(cx + 2.6, y), (cx + half, y)], 0.4, ink);
    if let Some(p) = polygon(&[(cx, y - 1.6), (cx + 1.6, y), (cx, y + 1.6), (cx - 1.6, y)]) {
        pen.fill(&p, ink);
    }
    pen.dot((cx - half, y), 0.6, ink);
    pen.dot((cx + half, y), 0.6, ink);
}

/// The whole frame as a paper title card: vignetted paper, a sunburst behind the title, a double ink border with
/// deco corners. (Title, options from the title.)
fn paper_screen(pen: &mut Pen, burst_at: Option<(f32, f32)>) {
    let (w, h) = (SCREEN_W as f32, SCREEN_H as f32);
    pen.rect(0.0, 0.0, w, h, PAPER_DIM);
    if let Some(c) = burst_at {
        // Alternate wedges a shade darker, radiating from behind the title.
        let n = 28;
        for i in 0..n {
            if i % 2 == 1 {
                continue;
            }
            let a0 = i as f32 / n as f32 * std::f32::consts::TAU;
            let a1 = (i + 1) as f32 / n as f32 * std::f32::consts::TAU;
            let r = 400.0;
            if let Some(p) = polygon(&[c, (c.0 + r * a0.cos(), c.1 + r * a0.sin()), (c.0 + r * a1.cos(), c.1 + r * a1.sin())]) {
                pen.fill(&p, GREY_LIGHT.alpha(0.35));
            }
        }
        if let Some(p) = circle(c, 70.0) {
            pen.fill_radial(&p, c, 70.0, PAPER.alpha(0.95), PAPER.alpha(0.0));
        }
    }
    if let Some(p) = rrect(0.0, 0.0, w, h, 0.0) {
        pen.fill_radial(&p, (w / 2.0, h / 2.0), w * 0.62, INK.alpha(0.0), INK.alpha(0.42));
    }
    border(pen, INK);
}

/// The whole frame as a black intertitle: ink, a paper double border with deco corners. (The intro.)
fn intertitle_screen(pen: &mut Pen) {
    let (w, h) = (SCREEN_W as f32, SCREEN_H as f32);
    pen.rect(0.0, 0.0, w, h, INK);
    if let Some(p) = rrect(0.0, 0.0, w, h, 0.0) {
        pen.fill_radial(&p, (w / 2.0, h / 2.0), w * 0.6, GREY_DARK.alpha(0.35), INK.alpha(0.0));
    }
    border(pen, PAPER_DIM);
}

fn border(pen: &mut Pen, ink: Ink) {
    let (w, h) = (SCREEN_W as f32, SCREEN_H as f32);
    if let Some(p) = rrect(4.0, 4.0, w - 8.0, h - 8.0, 4.0) {
        pen.stroke(&p, 1.4, ink);
    }
    if let Some(p) = rrect(7.0, 7.0, w - 14.0, h - 14.0, 2.5) {
        pen.stroke(&p, 0.4, ink);
    }
    let c = 9.0;
    deco_corner(pen, c, c, 1.0, 1.0, ink);
    deco_corner(pen, w - c, c, -1.0, 1.0, ink);
    deco_corner(pen, c, h - c, 1.0, -1.0, ink);
    deco_corner(pen, w - c, h - c, -1.0, -1.0, ink);
}

/// A white cartoon glove pointing right, its fingertip at (x, y): marks the selected item.
pub fn pointing_hand(pen: &mut Pen, x: f32, y: f32) {
    let o = |dx: f32, dy: f32| (x + dx, y + dy);
    // Cuff, palm with curled fingers, the index finger out.
    if let Some(p) = rrect(x - 8.6, y - 1.9, 1.8, 3.8, 0.5) {
        pen.shape(&p, PAPER, 0.35, INK);
    }
    if let Some(p) = crate::pen::blob(&[o(-6.9, -1.7), o(-4.0, -2.0), o(-2.6, -0.5), o(-3.0, 1.9), o(-6.6, 2.0)]) {
        pen.shape(&p, PAPER, 0.35, INK);
    }
    if let Some(p) = rrect(x - 4.0, y - 1.6, 4.0, 1.25, 0.6) {
        pen.shape(&p, PAPER, 0.35, INK);
    }
    pen.line(&[o(-5.4, 0.2), o(-3.2, 0.2)], 0.25, INK);
    pen.line(&[o(-5.4, 1.2), o(-3.3, 1.2)], 0.25, INK);
    pen.line(&[o(-8.2, -1.3), o(-8.2, 1.3)], 0.2, INK);
}

// ---- Items ---------------------------------------------------------------------------------------------------------

fn tactics_status_text(s: TacticsStatus) -> Option<&'static str> {
    match s {
        TacticsStatus::Off => None,
        TacticsStatus::Checking => Some(text::TACTICS_CHECKING),
        TacticsStatus::Connected => Some(text::TACTICS_CONNECTED),
        TacticsStatus::NoServer => Some(text::TACTICS_NO_SERVER),
        TacticsStatus::Denied => Some(text::TACTICS_DENIED),
    }
}

/// The ink of an item's label: disabled, selected or idle.
pub fn item_ink(item: &LaidItem, selected: bool) -> Ink {
    if !item.enabled {
        OnPaper::DISABLED
    } else if selected {
        OnPaper::SELECTED
    } else {
        OnPaper::IDLE
    }
}

/// The bounds of everything an item draws.
fn item_bounds(item: &LaidItem) -> Bounds {
    let mut b = Bounds::text(item.x as f32, item.y as f32, item.label, 1.0);
    b = b.union(Bounds { x0: item.hit.x as f32, y0: item.hit.y as f32, x1: (item.hit.x + item.hit.w) as f32, y1: (item.hit.y + item.hit.h) as f32 });
    if let (Some(note), Some((nx, ny))) = (item.note, item.note_at) {
        b = b.union(Bounds::text(nx as f32, ny as f32, note, 1.0));
    }
    if let Some((vx, vy)) = item.value_at {
        b = b.union(Bounds::text(vx as f32, vy as f32, text::ON, 1.0));
    }
    if item.id == ItemId::TacticalAi
        && let Some((nx, ny)) = item.note_at
    {
        b = b.union(Bounds::text(nx as f32, ny as f32, text::TACTICS_DENIED, 1.0));
    }
    b
}

fn draw_items(pen: &mut Pen, ui: &UiState, items: &[LaidItem], tactics: Option<TacticsStatus>) {
    for (n, item) in items.iter().enumerate() {
        let selected = n == ui.sel && item.enabled;
        let ink = item_ink(item, selected);
        let st = if selected { Style { weight: 0.9, ..body(ink) } } else { body(ink) };
        lettering::draw(pen, item.x as f32, item.y as f32, item.label, 1.0, &st);
        if let (Some(note), Some((nx, ny))) = (item.note, item.note_at) {
            lettering::draw(pen, nx as f32, ny as f32, note, 1.0, &body(OnPaper::NOTE));
        }
        if selected {
            pointing_hand(pen, item.x as f32 - 2.2, item.y as f32 + 3.5);
        }
        if item.id == ItemId::TacticalAi {
            let on = ui.options.tactical_ai;
            if let Some((vx, vy)) = item.value_at {
                lettering::draw(pen, vx as f32, vy as f32, if on { text::ON } else { text::OFF }, 1.0, &st);
            }
            if let (Some(status), Some((nx, ny))) = (tactics.and_then(tactics_status_text), item.note_at) {
                lettering::draw(pen, nx as f32, ny as f32, status, 1.0, &body(OnPaper::NOTE));
            }
        }
        if let (Some(track), ItemId::Option(key)) = (item.track, item.id) {
            let (lo, hi) = option_range(key);
            let t = ((ui.options.get(key) - lo) / (hi - lo)).clamp(0.0, 1.0) as f32;
            slider(pen, track.x as f32, item.y as f32 + 2.0, track.w as f32, t, selected);
        }
    }
}

/// A slider: a paper groove with an ink rim, filled `t` of the way in ink (grey when not selected), a round knob.
fn slider(pen: &mut Pen, x: f32, y: f32, w: f32, t: f32, selected: bool) {
    if let Some(p) = rrect(x, y, w, TRACK_H, TRACK_H / 2.0) {
        pen.shape(&p, PAPER, 0.4, INK);
    }
    let fill = if selected { INK } else { GREY_DARK };
    let fw = (t * w).max(0.0);
    if fw > 0.2
        && let Some(p) = rrect(x, y, fw, TRACK_H, TRACK_H / 2.0)
    {
        pen.fill(&p, fill);
    }
    if let Some(p) = circle((x + fw, y + TRACK_H / 2.0), if selected { 2.5 } else { 2.1 }) {
        pen.shape(&p, PAPER, 0.45, INK);
    }
}

// ---- Screens -------------------------------------------------------------------------------------------------------

/// Whether a screen covers the whole frame (title, intro, options opened from the title).
pub fn clears_frame(ui: &UiState) -> bool {
    matches!(ui.screen, Screen::Title | Screen::Intro) || (ui.screen == Screen::Options && ui.options_from == OptionsFrom::Title)
}

/// How much the screen darkens the 3D view: SCREEN_DIM over a frozen frame (pause, death without the death camera,
/// summary, options from the pause), 1 elsewhere.
pub fn screen_dim(ui: &UiState, info: &ScreenInfo) -> f64 {
    let death_cam = ui.screen == Screen::Dead && info.death_text_visible.is_some();
    if clears_frame(ui) || ui.screen == Screen::Playing || death_cam { 1.0 } else { SCREEN_DIM }
}

/// The card around a header and a set of items (pause, options from the pause).
fn menu_card(pen: &mut Pen, header_y: i32, header: &str, items: &[LaidItem], extra: Option<Bounds>) {
    let mut b = Bounds::centred_text(header_y as f32, header, HEADER_SCALE as f32);
    for it in items {
        b = b.union(item_bounds(it));
    }
    if let Some(e) = extra {
        b = b.union(e);
    }
    let b = b.grow(9.0).centred();
    // Keep cards inside the view rows.
    let b = Bounds { y0: b.y0.max(3.0), y1: b.y1.min(VIEW_H as f32 - 3.0), ..b };
    card(pen, b, PAPER, INK);
}

fn header(pen: &mut Pen, y: i32, s: &str, scale: i32) {
    let cx = SCREEN_W as f32 / 2.0;
    lettering::centred(pen, cx, y as f32, s, scale as f32, &header_style());
    let half = lettering::text_w(s, scale as f32) / 2.0 + 4.0;
    flourish(pen, cx, y as f32 + (GLYPH_H * scale) as f32 + 4.5, half.min(70.0), INK);
}

/// Draws the screen of `ui`. Title, intro and options from the title cover the whole frame; the other screens are
/// cards over the view (the caller dims the view, see `screen_dim`).
pub fn draw_screen(pen: &mut Pen, ui: &UiState, info: &ScreenInfo) {
    let cx = SCREEN_W as f32 / 2.0;
    match ui.screen {
        Screen::Title => {
            let title_y = TITLE_Y as f32;
            paper_screen(pen, Some((cx, title_y + 10.5)));
            lettering::centred(pen, cx, title_y, text::TITLE, TITLE_SCALE as f32, &title_style());
            let w = lettering::text_w(text::TITLE, TITLE_SCALE as f32) / 2.0;
            flourish(pen, cx, title_y + (GLYPH_H * TITLE_SCALE) as f32 + 9.0, w * 0.75, INK);
            draw_items(pen, ui, &layout_items(ui.screen, ui.has_save), None);
        }
        Screen::Intro => {
            intertitle_screen(pen);
            let paras: Vec<Vec<String>> = text::INTRO.iter().map(|p| wrap_text(p, INTRO_W)).collect();
            let lines: i32 = paras.iter().map(|p| p.len() as i32).sum();
            let h = lines * INTRO_LINE + (paras.len() as i32 - 1) * INTRO_PARA;
            let mut y = (INTRO_PROMPT_Y - h) >> 1;
            let x = (SCREEN_W - INTRO_W) >> 1;
            for p in &paras {
                for line in p {
                    lettering::draw(pen, x as f32, y as f32, line, 1.0, &body(PAPER));
                    y += INTRO_LINE;
                }
                y += INTRO_PARA;
            }
            lettering::centred(pen, cx, INTRO_PROMPT_Y as f32, text::PRESS_ANY_KEY, 1.0, &body(GREY_LIGHT));
        }
        Screen::Playing => {
            let b = Bounds::centred_text(CLICK_TO_PLAY_Y as f32, text::CLICK_TO_PLAY, 1.0).grow_xy(11.0, 4.5).centred();
            banner(pen, b, PAPER, INK);
            lettering::centred(pen, cx, CLICK_TO_PLAY_Y as f32, text::CLICK_TO_PLAY, 1.0, &body(INK));
        }
        Screen::Paused => {
            let items = layout_items(ui.screen, ui.has_save);
            menu_card(pen, HEADER_Y, text::PAUSED, &items, None);
            header(pen, HEADER_Y, text::PAUSED, HEADER_SCALE);
            draw_items(pen, ui, &items, None);
        }
        Screen::Options => {
            let items = layout_items(ui.screen, ui.has_save);
            if ui.options_from == OptionsFrom::Title {
                paper_screen(pen, None);
            } else {
                menu_card(pen, OPTIONS_HEADER_Y, text::OPTIONS, &items, None);
            }
            header(pen, OPTIONS_HEADER_Y, text::OPTIONS, HEADER_SCALE);
            draw_items(pen, ui, &items, info.tactics);
        }
        Screen::Dead => {
            if info.death_text_visible.unwrap_or(true) {
                // A black intertitle card with a paper rule.
                let b = Bounds::centred_text(DEAD_Y as f32, text::DIED, 1.0).grow_xy(11.0, 4.5).centred();
                banner(pen, b, INK, PAPER_DIM);
                lettering::centred(pen, cx, DEAD_Y as f32, text::DIED, 1.0, &body(PAPER));
            }
        }
        Screen::Summary => {
            let mut b = Bounds::centred_text(SUMMARY_HEADER_Y as f32, text::LEVEL_COMPLETE, HEADER_SCALE as f32)
                .union(Bounds::centred_text(SUMMARY_PROMPT_Y as f32, text::PRESS_ANY_KEY, 1.0))
                .union(Bounds { x0: SUMMARY_LABEL_X as f32, y0: SUMMARY_ROWS_Y as f32, x1: SUMMARY_VALUE_RIGHT as f32, y1: SUMMARY_ROWS_Y as f32 });
            if let Some(sum) = info.summary {
                b = b.union(Bounds::centred_text(SUMMARY_NAME_Y as f32, sum.name, 1.0));
            }
            card(pen, b.grow(10.0).centred(), PAPER, INK);
            header(pen, SUMMARY_HEADER_Y, text::LEVEL_COMPLETE, HEADER_SCALE);
            if let Some(sum) = info.summary {
                lettering::centred(pen, cx, SUMMARY_NAME_Y as f32, sum.name, 1.0, &body(GREY_DARK));
                for (n, r) in sum.rows.iter().enumerate() {
                    let y = (SUMMARY_ROWS_Y + n as i32 * SUMMARY_ROW_GAP) as f32;
                    lettering::draw(pen, SUMMARY_LABEL_X as f32, y, r.label, 1.0, &body(GREY_DARK));
                    let vx = SUMMARY_VALUE_RIGHT as f32 - lettering::text_w(&r.value, 1.0);
                    lettering::draw(pen, vx, y, &r.value, 1.0, &Style { weight: 0.9, ..body(INK) });
                    // Dotted leader between label and value.
                    let lx = SUMMARY_LABEL_X as f32 + lettering::text_w(r.label, 1.0) + 3.0;
                    let mut dx = lx;
                    while dx < vx - 3.0 {
                        pen.dot((dx, y + 6.0), 0.3, GREY);
                        dx += 2.5;
                    }
                }
            }
            lettering::centred(pen, cx, SUMMARY_PROMPT_Y as f32, text::PRESS_ANY_KEY, 1.0, &body(GREY));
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

fn readout() -> Style {
    Style::outlined(PAPER, INK)
}

/// Dev (F3): the smoothed frame time, e.g. "16.7 ms", top-left of the view.
pub fn draw_frame_time(pen: &mut Pen, ms: f64) {
    let s = format!("{} {}", to_fixed_1(ms), text::DEV_MS);
    lettering::draw(pen, FRAME_TIME_X as f32, FRAME_TIME_Y as f32, &s, 1.0, &readout());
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

/// F4 (dev): one line over the decision log, right-aligned at row 2 with a 2 unit margin.
pub fn draw_tactics_header(pen: &mut Pen, h: &TacticsHeader) {
    let s = tactics_header_text(h);
    let x = (SCREEN_W - TACTICS_HEADER_MARGIN - text_width(&s, 1)) as f32;
    lettering::draw(pen, x, TACTICS_HEADER_Y as f32, &s, 1.0, &readout());
}

/// Top of the F4 decision log, under the F3 readout's rows.
pub const TACTICS_LOG_Y: i32 = 12;
const TACTICS_LOG_X: i32 = 2;
const TACTICS_LOG_LINE: i32 = 8;

/// F4 (dev): the last LOG_ENTRIES decisions, oldest at the top, three lines each, the first one brighter.
pub fn draw_tactics_log(pen: &mut Pen, entries: &[DecisionLogEntry]) {
    let mut y = TACTICS_LOG_Y;
    for e in &entries[entries.len().saturating_sub(LOG_ENTRIES)..] {
        for (i, line) in format_log_lines(e).iter().enumerate() {
            let st = if i == 0 { readout() } else { Style::outlined(GREY_LIGHT, INK) };
            lettering::draw(pen, TACTICS_LOG_X as f32, y as f32, line, 1.0, &st);
            y += TACTICS_LOG_LINE;
        }
    }
}
