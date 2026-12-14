//! The menu state machine (port of `src/ui/menu.ts`): what a key or the mouse does on each screen, and where the
//! items are laid out in the 320x184 framebuffer. Pure; the renderer draws from `layout_items`.

use super::font::{GLYPH_H, SCREEN_W, text_width};
use super::screens::{MenuItemId, OptionsFrom, Screen, ScreenEvent, menu_items, next_screen};
use super::text;
use crate::feedback::DEATH_TEXT_SEC;
use crate::options::{OptionKey, Options, clamp_options, option_range, with_tactical_ai};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ItemId {
    NewGame,
    Continue,
    Options,
    Preview,
    Resume,
    Quit,
    Back,
    Option(OptionKey),
    TacticalAi,
}

impl From<MenuItemId> for ItemId {
    fn from(id: MenuItemId) -> Self {
        match id {
            MenuItemId::NewGame => ItemId::NewGame,
            MenuItemId::Continue => ItemId::Continue,
            MenuItemId::Options => ItemId::Options,
            MenuItemId::Preview => ItemId::Preview,
        }
    }
}

/// A rectangle in framebuffer pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UiBox {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl UiBox {
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= f64::from(self.x) && x < f64::from(self.x + self.w) && y >= f64::from(self.y) && y < f64::from(self.y + self.h)
    }
}

/// A menu item where it is drawn: label top-left (x, y), the box the mouse hits, a slider's track, where its note is
/// drawn (never hit by the mouse), and for the Tactical AI toggle where its value goes (`value_at`) and its status line
/// (`note_at`, drawn from the advisor's status).
#[derive(Clone, Debug, PartialEq)]
pub struct LaidItem {
    pub id: ItemId,
    pub label: &'static str,
    pub enabled: bool,
    pub note: Option<&'static str>,
    pub note_at: Option<(i32, i32)>,
    pub value_at: Option<(i32, i32)>,
    pub x: i32,
    pub y: i32,
    pub hit: UiBox,
    pub track: Option<UiBox>,
}

/// Screen state besides the screen itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UiState {
    pub screen: Screen,
    /// Index of the selected item in `layout_items` (menu screens only).
    pub sel: usize,
    pub options_from: OptionsFrom,
    /// The title offers Continue; set by the game each time the title opens.
    pub has_save: bool,
    pub options: Options,
    /// Time (seconds) the current screen appeared.
    pub since: f64,
}

/// What the game must do after an input. The new screen itself is in the returned state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UiAction {
    NewGame,
    Continue,
    Resume,
    Quit,
    AnyKey,
    Lock,
    Options,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UiResult {
    pub ui: UiState,
    pub action: Option<UiAction>,
}

const fn res(ui: UiState, action: Option<UiAction>) -> UiResult {
    UiResult { ui, action }
}

/// Arrow left/right step per option.
pub fn option_step(k: OptionKey) -> f64 {
    match k {
        OptionKey::Gamma => 0.05,
        OptionKey::Sensitivity => 0.1,
        OptionKey::Volume => 0.05,
    }
}

/// Intro, death and summary take input only this long after they appeared, and only a fresh press.
pub const ANY_KEY_GUARD_SEC: f64 = 0.5;

const ITEM_GAP: i32 = 14;
const ITEM_PAD_X: i32 = 12;
const NOTE_LINE: i32 = GLYPH_H + 4;
const TITLE_ITEMS_Y: i32 = 92;
const PAUSE_ITEMS_Y: i32 = 70;
const OPT_ROWS_Y: i32 = 56;
const OPT_GAP: i32 = 16;
const OPT_LABEL_X: i32 = 64;
const OPT_ROW_X: i32 = 52;
const OPT_ROW_W: i32 = 216;
pub const TRACK_X: i32 = 180;
const TRACK_W: i32 = 80;
const OPT_STATUS_DY: i32 = OPT_GAP;
const OPT_BACK_DY: i32 = 2 * OPT_GAP + 8;
const OPT_KEYS: [OptionKey; 3] = [OptionKey::Gamma, OptionKey::Sensitivity, OptionKey::Volume];

fn opt_label(k: OptionKey) -> &'static str {
    match k {
        OptionKey::Gamma => text::BRIGHTNESS,
        OptionKey::Sensitivity => text::SENSITIVITY,
        OptionKey::Volume => text::VOLUME,
    }
}

fn any_key_screen(s: Screen) -> bool {
    matches!(s, Screen::Intro | Screen::Dead | Screen::Summary)
}

struct Row {
    id: ItemId,
    label: &'static str,
    enabled: bool,
    note: Option<&'static str>,
}

/// A column of labels from row `y`, each centred on its own; boxes span the widest label plus padding.
fn column(rows: &[Row], y: i32) -> Vec<LaidItem> {
    let w = rows.iter().map(|r| text_width(r.label, 1)).max().unwrap_or(0);
    let box_x = (SCREEN_W - w) >> 1;
    rows.iter()
        .enumerate()
        .map(|(n, r)| {
            let top = y + n as i32 * ITEM_GAP;
            LaidItem {
                id: r.id,
                label: r.label,
                enabled: r.enabled,
                note: r.note,
                note_at: r.note.map(|note| ((SCREEN_W - text_width(note, 1)) >> 1, top + NOTE_LINE)),
                value_at: None,
                x: (SCREEN_W - text_width(r.label, 1)) >> 1,
                y: top,
                hit: UiBox { x: box_x - ITEM_PAD_X, y: top - 3, w: w + 2 * ITEM_PAD_X, h: GLYPH_H + 6 },
                track: None,
            }
        })
        .collect()
}

/// The items of a menu screen where they are drawn; the renderer and the mouse both read this. Empty elsewhere.
pub fn layout_items(screen: Screen, has_save: bool) -> Vec<LaidItem> {
    match screen {
        Screen::Title => {
            let rows: Vec<Row> = menu_items(has_save)
                .into_iter()
                .map(|m| Row { id: m.id.into(), label: m.label, enabled: m.enabled, note: m.note })
                .collect();
            column(&rows, TITLE_ITEMS_Y)
        }
        Screen::Paused => column(
            &[
                Row { id: ItemId::Resume, label: text::RESUME, enabled: true, note: None },
                Row { id: ItemId::Options, label: text::OPTIONS, enabled: true, note: None },
                Row { id: ItemId::Quit, label: text::QUIT, enabled: true, note: None },
            ],
            PAUSE_ITEMS_Y,
        ),
        Screen::Options => {
            let row = |id: ItemId, label: &'static str, y: i32, slider: bool| LaidItem {
                id,
                label,
                enabled: true,
                note: None,
                note_at: None,
                value_at: None,
                x: OPT_LABEL_X,
                y,
                hit: UiBox { x: OPT_ROW_X, y: y - 4, w: OPT_ROW_W, h: OPT_GAP - 1 },
                track: slider.then_some(UiBox { x: TRACK_X, y: y - 4, w: TRACK_W, h: OPT_GAP - 1 }),
            };
            let mut items: Vec<LaidItem> = OPT_KEYS
                .iter()
                .enumerate()
                .map(|(n, &k)| row(ItemId::Option(k), opt_label(k), OPT_ROWS_Y + n as i32 * OPT_GAP, true))
                .collect();
            let toggle_y = OPT_ROWS_Y + OPT_KEYS.len() as i32 * OPT_GAP;
            let mut toggle = row(ItemId::TacticalAi, text::TACTICAL_AI, toggle_y, false);
            toggle.value_at = Some((TRACK_X, toggle_y));
            toggle.note_at = Some((OPT_LABEL_X, toggle_y + OPT_STATUS_DY));
            items.push(toggle);
            items.push(row(ItemId::Back, text::BACK, toggle_y + OPT_BACK_DY, false));
            items
        }
        _ => Vec::new(),
    }
}

/// The state on page load: the title, New Game selected.
pub fn initial_ui(options: Options, has_save: bool, now: f64) -> UiState {
    UiState { screen: Screen::Title, sel: 0, options_from: OptionsFrom::Title, has_save, options, since: now }
}

/// The same state on `screen`, which appeared at `now`, with its first item selected.
pub fn enter_screen(ui: UiState, screen: Screen, now: f64) -> UiState {
    UiState { screen, sel: 0, since: now, ..ui }
}

/// The state when play stops at `now` for `screen`. Death appears DEATH_TEXT_SEC later, with its text.
pub fn enter_from_play(ui: UiState, screen: Screen, now: f64) -> UiState {
    enter_screen(ui, screen, if screen == Screen::Dead { now + DEATH_TEXT_SEC } else { now })
}

/// Rounds away float noise, so steps land on whole hundredths.
fn tidy(v: f64) -> f64 {
    wolfs_sim::core::js_round(v * 1000.0) / 1000.0
}

fn toggle_tactics(ui: UiState) -> UiResult {
    let options = with_tactical_ai(ui.options, !ui.options.tactical_ai);
    res(UiState { options, ..ui }, Some(UiAction::Options))
}

fn with_option(ui: UiState, key: OptionKey, value: f64) -> UiResult {
    let options = clamp_options(ui.options.with(key, tidy(value)));
    if options.get(key) == ui.options.get(key) {
        return res(ui, None);
    }
    res(UiState { options, ..ui }, Some(UiAction::Options))
}

/// Moves the selection by `d`, wrapping and skipping disabled items.
fn step_sel(ui: UiState, d: i32) -> UiState {
    let items = layout_items(ui.screen, ui.has_save);
    let n = items.len() as i32;
    let mut sel = ui.sel as i32;
    for _ in 0..n {
        sel = (sel + d + n) % n;
        if items[sel as usize].enabled {
            return UiState { sel: sel as usize, ..ui };
        }
    }
    ui
}

fn go(ui: UiState, screen: Screen, now: f64, action: Option<UiAction>) -> UiResult {
    res(enter_screen(ui, screen, now), action)
}

fn activate(ui: UiState, id: ItemId, now: f64) -> UiResult {
    let s = ui.screen;
    match id {
        ItemId::NewGame => go(ui, next_screen(s, ScreenEvent::NewGame, None), now, Some(UiAction::NewGame)),
        ItemId::Continue => go(ui, next_screen(s, ScreenEvent::Continue, None), now, Some(UiAction::Continue)),
        ItemId::Options => {
            let from = if s == Screen::Paused { OptionsFrom::Paused } else { OptionsFrom::Title };
            go(UiState { options_from: from, ..ui }, next_screen(s, ScreenEvent::Options, None), now, None)
        }
        ItemId::Resume => go(ui, next_screen(s, ScreenEvent::Resume, None), now, Some(UiAction::Resume)),
        ItemId::Quit => go(ui, next_screen(s, ScreenEvent::Back, None), now, Some(UiAction::Quit)),
        ItemId::Back => go(ui, next_screen(s, ScreenEvent::Back, Some(ui.options_from)), now, None),
        ItemId::TacticalAi => toggle_tactics(ui),
        _ => res(ui, None),
    }
}

/// Keys that are not "any key": modifiers, Caps Lock, Fn and the function keys.
pub fn is_any_key(code: &str) -> bool {
    const PREFIXES: [&str; 7] = ["Shift", "Control", "Alt", "Meta", "OS", "CapsLock", "Fn"];
    if PREFIXES.iter().any(|p| code.starts_with(p)) {
        return false;
    }
    let fkey = code.len() > 1 && code.starts_with('F') && code[1..].bytes().all(|b| b.is_ascii_digit());
    !fkey
}

fn any_key(ui: UiState, fresh: bool, now: f64) -> UiResult {
    if !fresh || now - ui.since < ANY_KEY_GUARD_SEC {
        return res(ui, None);
    }
    go(ui, next_screen(ui.screen, ScreenEvent::AnyKey, None), now, Some(UiAction::AnyKey))
}

/// A keydown (`code` = KeyboardEvent.code) at time `now`.
pub fn ui_key(ui: UiState, code: &str, repeat: bool, now: f64) -> UiResult {
    let s = ui.screen;
    if any_key_screen(s) {
        return any_key(ui, !repeat && is_any_key(code), now);
    }
    if s == Screen::Playing {
        return if code == "Escape" && !repeat {
            go(ui, next_screen(s, ScreenEvent::Esc, None), now, None)
        } else {
            res(ui, None)
        };
    }
    let items = layout_items(s, ui.has_save);
    let item = items.get(ui.sel);
    match code {
        "ArrowUp" => res(step_sel(ui, -1), None),
        "ArrowDown" => res(step_sel(ui, 1), None),
        "ArrowLeft" | "ArrowRight" => match item.map(|i| i.id) {
            Some(ItemId::TacticalAi) => {
                if repeat {
                    res(ui, None)
                } else {
                    toggle_tactics(ui)
                }
            }
            Some(ItemId::Option(k)) => {
                let dir = if code == "ArrowRight" { 1.0 } else { -1.0 };
                with_option(ui, k, ui.options.get(k) + dir * option_step(k))
            }
            _ => res(ui, None),
        },
        "Enter" | "NumpadEnter" | "Space" => match item {
            Some(it) if !repeat && it.enabled => activate(ui, it.id, now),
            _ => res(ui, None),
        },
        "Escape" => {
            if repeat {
                return res(ui, None);
            }
            if s == Screen::Options {
                return go(ui, next_screen(s, ScreenEvent::Esc, Some(ui.options_from)), now, None);
            }
            if s == Screen::Paused && now - ui.since >= ANY_KEY_GUARD_SEC {
                return go(ui, next_screen(s, ScreenEvent::Esc, None), now, Some(UiAction::Resume));
            }
            res(ui, None)
        }
        _ => res(ui, None),
    }
}

/// The slider value at framebuffer column `x` of `track`, on the option's step grid.
fn track_value(key: OptionKey, track: UiBox, x: f64) -> f64 {
    let (lo, hi) = option_range(key);
    let t = ((x - f64::from(track.x)) / f64::from(track.w - 1)).clamp(0.0, 1.0);
    let step = option_step(key);
    lo + wolfs_sim::core::js_round((t * (hi - lo)) / step) * step
}

/// The mouse at framebuffer pixel (x, y), `click` for a left button press.
pub fn ui_pointer(ui: UiState, x: f64, y: f64, click: bool, now: f64) -> UiResult {
    let s = ui.screen;
    if any_key_screen(s) {
        return any_key(ui, click, now);
    }
    if s == Screen::Playing {
        return res(ui, click.then_some(UiAction::Lock));
    }
    let items = layout_items(s, ui.has_save);
    let Some(n) = items.iter().position(|it| it.enabled && it.hit.contains(x, y)) else { return res(ui, None) };
    let item = &items[n];
    let selected = if n == ui.sel { ui } else { UiState { sel: n, ..ui } };
    if !click {
        return res(selected, None);
    }
    if let (Some(track), ItemId::Option(k)) = (item.track, item.id) {
        if !track.contains(x, y) {
            return res(selected, None);
        }
        return with_option(selected, k, track_value(k, track, x));
    }
    activate(selected, item.id, now)
}
