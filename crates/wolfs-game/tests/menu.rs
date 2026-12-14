//! Ports of tests/ui/menu.test.ts, menuCentre.test.ts (layout parts) and screens.test.ts.

use wolfs_game::options::{DEFAULT_OPTIONS, OptionKey, Options, option_range};
use wolfs_game::ui::font::{GLYPH_H, SCREEN_H, SCREEN_W, text_width};
use wolfs_game::ui::menu::*;
use wolfs_game::ui::screens::{MenuItemId, OptionsFrom, Screen, ScreenEvent, menu_items, next_screen};
use wolfs_game::ui::text;
use wolfs_sim::sim::KeyKind;

use OptionKey as K;
use Screen as S;

const T0: f64 = 100.0;
const LATE: f64 = T0 + ANY_KEY_GUARD_SEC + 0.01;

fn at(screen: Screen) -> UiState {
    enter_screen(initial_ui(DEFAULT_OPTIONS, true, T0), screen, T0)
}

fn ids(ui: UiState) -> Vec<ItemId> {
    layout_items(ui.screen, ui.has_save).iter().map(|i| i.id).collect()
}

fn sel_id(ui: UiState) -> ItemId {
    layout_items(ui.screen, ui.has_save)[ui.sel].id
}

fn keys(mut ui: UiState, codes: &[&str]) -> UiState {
    for c in codes {
        ui = ui_key(ui, c, false, LATE).ui;
    }
    ui
}

fn centre(b: UiBox) -> (f64, f64) {
    (f64::from(b.x + (b.w >> 1)), f64::from(b.y + (b.h >> 1)))
}

fn none(ui: UiState) -> UiResult {
    UiResult { ui, action: None }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-10
}

#[test]
fn starts_on_the_title_with_new_game_selected() {
    let ui = initial_ui(DEFAULT_OPTIONS, true, T0);
    assert_eq!(ui.screen, S::Title);
    assert_eq!(sel_id(ui), ItemId::NewGame);
    assert_eq!(ui.since, T0);
}

#[test]
fn title_lists_continue_only_with_a_save() {
    assert_eq!(ids(UiState { has_save: true, ..at(S::Title) }), [ItemId::NewGame, ItemId::Continue, ItemId::Options, ItemId::Preview]);
    assert_eq!(ids(UiState { has_save: false, ..at(S::Title) }), [ItemId::NewGame, ItemId::Options, ItemId::Preview]);
    let items = layout_items(S::Title, true);
    let preview = items.last().unwrap();
    assert!(!preview.enabled);
    assert_eq!(preview.note, Some("Coming soon"));
}

#[test]
fn arrows_move_and_wrap_skipping_preview() {
    let mut ui = at(S::Title);
    ui = keys(ui, &["ArrowDown"]);
    assert_eq!(sel_id(ui), ItemId::Continue);
    ui = keys(ui, &["ArrowDown"]);
    assert_eq!(sel_id(ui), ItemId::Options);
    ui = keys(ui, &["ArrowDown"]);
    assert_eq!(sel_id(ui), ItemId::NewGame);
    ui = keys(ui, &["ArrowUp"]);
    assert_eq!(sel_id(ui), ItemId::Options);
    assert_eq!(sel_id(keys(UiState { has_save: false, ..at(S::Title) }, &["ArrowDown"])), ItemId::Options);
}

#[test]
fn enter_or_space_activates_title_items() {
    let ng = ui_key(at(S::Title), "Enter", false, LATE);
    assert_eq!(ng.action, Some(UiAction::NewGame));
    assert_eq!(ng.ui.screen, S::Intro);
    assert_eq!(ng.ui.since, LATE);
    let cont = ui_key(keys(at(S::Title), &["ArrowDown"]), "Space", false, LATE);
    assert_eq!((cont.action, cont.ui.screen), (Some(UiAction::Continue), S::Playing));
    let opt = ui_key(keys(at(S::Title), &["ArrowUp"]), "NumpadEnter", false, LATE);
    assert_eq!(opt.action, None);
    assert_eq!(opt.ui.screen, S::Options);
    assert_eq!(opt.ui.options_from, OptionsFrom::Title);
    assert_eq!(sel_id(opt.ui), ItemId::Option(K::Gamma));
}

#[test]
fn disabled_preview_cannot_be_activated_or_selected_with_the_mouse() {
    let ui = at(S::Title);
    let preview = layout_items(S::Title, true).last().unwrap().clone();
    let (x, y) = centre(preview.hit);
    assert_eq!(ui_pointer(ui, x, y, false, LATE).ui.sel, ui.sel);
    let click = ui_pointer(ui, x, y, true, LATE);
    assert_eq!((click.action, click.ui.screen), (None, S::Title));
}

#[test]
fn pointer_hover_selects_and_click_activates() {
    let ui = at(S::Title);
    let items = layout_items(S::Title, true);
    for (n, item) in items.iter().enumerate() {
        if !item.enabled {
            continue;
        }
        let (x, y) = centre(item.hit);
        assert_eq!(ui_pointer(ui, x, y, false, LATE).ui.sel, n);
    }
    let cont = items.iter().find(|i| i.id == ItemId::Continue).unwrap();
    let (x, y) = centre(cont.hit);
    let r = ui_pointer(ui, x, y, true, LATE);
    assert_eq!((r.action, r.ui.screen), (Some(UiAction::Continue), S::Playing));
    assert_eq!(ui_pointer(ui, 2.0, 2.0, true, LATE), none(ui));
}

#[test]
fn boxes_inside_the_framebuffer_and_disjoint() {
    for s in [S::Title, S::Paused, S::Options] {
        let items = layout_items(s, true);
        assert!(!items.is_empty());
        for it in &items {
            for b in [Some(it.hit), it.track].into_iter().flatten() {
                assert!(b.x >= 0 && b.y >= 0 && b.x + b.w <= SCREEN_W && b.y + b.h <= SCREEN_H);
            }
        }
        for i in 0..items.len() {
            for j in i + 1..items.len() {
                let (a, b) = (items[i].hit, items[j].hit);
                assert!(a.y + a.h <= b.y || b.y + b.h <= a.y || a.x + a.w <= b.x || b.x + b.w <= a.x);
            }
        }
    }
}

#[test]
fn pause_menu() {
    assert_eq!(ids(at(S::Paused)), [ItemId::Resume, ItemId::Options, ItemId::Quit]);
    let labels: Vec<&str> = layout_items(S::Paused, true).iter().map(|i| i.label).collect();
    assert_eq!(labels, ["Resume", "Options", "Quit to title"]);
    let res = ui_key(at(S::Paused), "Enter", false, LATE);
    assert_eq!((res.ui.screen, res.action), (S::Playing, Some(UiAction::Resume)));
    let quit = ui_key(keys(at(S::Paused), &["ArrowUp"]), "Enter", false, LATE);
    assert_eq!((quit.ui.screen, quit.action), (S::Title, Some(UiAction::Quit)));
    let opt = ui_key(keys(at(S::Paused), &["ArrowDown"]), "Enter", false, LATE);
    assert_eq!((opt.ui.screen, opt.ui.options_from, opt.action), (S::Options, OptionsFrom::Paused, None));
    let early = ui_key(at(S::Paused), "Escape", false, T0 + 0.1);
    assert_eq!((early.ui.screen, early.action), (S::Paused, None));
    let late = ui_key(at(S::Paused), "Escape", false, LATE);
    assert_eq!((late.ui.screen, late.action), (S::Playing, Some(UiAction::Resume)));
}

#[test]
fn options_lists_sliders_toggle_and_back() {
    let items = layout_items(S::Options, true);
    let got: Vec<ItemId> = items.iter().map(|i| i.id).collect();
    assert_eq!(
        got,
        [ItemId::Option(K::Gamma), ItemId::Option(K::Sensitivity), ItemId::Option(K::Volume), ItemId::TacticalAi, ItemId::Back]
    );
    let labels: Vec<&str> = items.iter().map(|i| i.label).collect();
    assert_eq!(labels, ["Brightness", "Mouse sensitivity", "Volume", "Tactical AI", "Back"]);
    assert!(items[..3].iter().all(|i| i.track.is_some()));
    assert!(items[3].track.is_none());
}

#[test]
fn left_and_right_step_options() {
    assert_eq!((option_step(K::Gamma), option_step(K::Sensitivity), option_step(K::Volume)), (0.05, 0.1, 0.05));
    let up = ui_key(at(S::Options), "ArrowRight", false, LATE);
    assert_eq!(up.action, Some(UiAction::Options));
    assert!(close(up.ui.options.gamma, 1.05));
    let sens = ui_key(keys(at(S::Options), &["ArrowDown"]), "ArrowLeft", false, LATE);
    assert!(close(sens.ui.options.sensitivity, 0.9));
    let vol = ui_key(keys(at(S::Options), &["ArrowDown", "ArrowDown"]), "ArrowLeft", false, LATE);
    assert!(close(vol.ui.options.volume, 0.75));
    assert_eq!(vol.ui.options.gamma, DEFAULT_OPTIONS.gamma);
}

#[test]
fn steps_clamp_and_land_on_whole_steps() {
    let mut ui = at(S::Options);
    for _ in 0..40 {
        ui = keys(ui, &["ArrowRight"]);
    }
    assert_eq!(ui.options.gamma, option_range(K::Gamma).1);
    assert_eq!(ui_key(ui, "ArrowRight", false, LATE).action, None);
    for _ in 0..40 {
        ui = keys(ui, &["ArrowLeft"]);
    }
    assert_eq!(ui.options.gamma, option_range(K::Gamma).0);
    ui = keys(ui, &["ArrowRight", "ArrowRight", "ArrowRight"]);
    assert_eq!(ui.options.gamma, 0.75);
    let mut v = keys(at(S::Options), &["ArrowDown", "ArrowDown"]);
    for _ in 0..30 {
        v = keys(v, &["ArrowLeft"]);
    }
    assert_eq!(v.options.volume, 0.0);
}

#[test]
fn back_and_esc_return_to_where_options_were_opened() {
    for from in [OptionsFrom::Title, OptionsFrom::Paused] {
        let ui = UiState { options_from: from, ..at(S::Options) };
        assert_eq!(ui_key(ui, "Escape", false, LATE).ui.screen, from.screen());
        let back = ui_key(keys(ui, &["ArrowUp"]), "Enter", false, LATE);
        assert_eq!((back.ui.screen, back.action), (from.screen(), None));
    }
}

#[test]
fn enter_on_a_slider_and_arrows_on_back_do_nothing() {
    let ui = at(S::Options);
    assert_eq!(ui_key(ui, "Enter", false, LATE), none(ui));
    let back = keys(ui, &["ArrowUp"]);
    assert_eq!(ui_key(back, "ArrowRight", false, LATE), none(back));
}

#[test]
fn click_on_a_track_sets_the_value() {
    let ui = at(S::Options);
    let items = layout_items(S::Options, true);
    let t = items.iter().find(|i| i.id == ItemId::Option(K::Volume)).unwrap().track.unwrap();
    let y = f64::from(t.y + (t.h >> 1));
    let left = ui_pointer(ui, f64::from(t.x), y, true, LATE);
    assert_eq!(left.action, Some(UiAction::Options));
    assert_eq!(left.ui.options.volume, 0.0);
    assert_eq!(sel_id(left.ui), ItemId::Option(K::Volume));
    assert_eq!(ui_pointer(ui, f64::from(t.x + t.w - 1), y, true, LATE).ui.options.volume, 1.0);
    let mx = f64::from(t.x) + wolfs_sim::core::js_round(f64::from(t.w - 1) / 2.0);
    let mid = ui_pointer(ui, mx, y, true, LATE).ui.options.volume;
    assert!((0.45..=0.55).contains(&mid));
    assert!((mid / 0.05 - (mid / 0.05).round()).abs() < 1e-9);
    let g = items.iter().find(|i| i.id == ItemId::Option(K::Gamma)).unwrap().track.unwrap();
    assert_eq!(ui_pointer(ui, f64::from(g.x + g.w - 1), f64::from(g.y), true, LATE).ui.options.gamma, option_range(K::Gamma).1);
}

#[test]
fn tactical_ai_toggle_by_keys_and_mouse() {
    let ui = keys(at(S::Options), &["ArrowDown", "ArrowDown", "ArrowDown"]);
    assert_eq!(sel_id(ui), ItemId::TacticalAi);
    let item = layout_items(S::Options, true)[ui.sel].clone();
    assert_eq!(item.label, "Tactical AI");
    assert!(item.track.is_none());
    for code in ["Enter", "Space", "ArrowLeft", "ArrowRight"] {
        let on = ui_key(ui, code, false, LATE);
        assert_eq!((on.action, on.ui.options.tactical_ai, on.ui.screen), (Some(UiAction::Options), true, S::Options), "{code}");
        let off = ui_key(on.ui, code, false, LATE);
        assert_eq!((off.action, off.ui.options.tactical_ai), (Some(UiAction::Options), false), "{code}");
    }
    let (x, y) = centre(item.hit);
    let click = ui_pointer(at(S::Options), x, y, true, LATE);
    assert_eq!((click.action, click.ui.options.tactical_ai, sel_id(click.ui)), (Some(UiAction::Options), true, ItemId::TacticalAi));
    let unclick = ui_pointer(click.ui, f64::from(item.hit.x + 1), f64::from(item.hit.y + 1), true, LATE);
    assert_eq!(unclick.action, Some(UiAction::Options));
    assert!(!unclick.ui.options.tactical_ai);
    let back = keys(ui, &["ArrowDown"]);
    assert_eq!(sel_id(back), ItemId::Back);
    assert_eq!(ui_key(back, "Enter", false, LATE).ui.screen, S::Title);
    // A held arrow does not flap it.
    assert_eq!(ui_key(ui, "ArrowRight", true, LATE), none(ui));
}

#[test]
fn moving_a_slider_keeps_the_toggle_on() {
    let ui = UiState { options: Options { tactical_ai: true, ..DEFAULT_OPTIONS }, ..at(S::Options) };
    let r = ui_key(ui, "ArrowRight", false, LATE);
    assert_eq!(r.action, Some(UiAction::Options));
    assert!(close(r.ui.options.gamma, 1.05));
    assert!(r.ui.options.tactical_ai);
    let vol = layout_items(S::Options, true).iter().find(|i| i.id == ItemId::Option(K::Volume)).unwrap().track.unwrap();
    assert!(ui_pointer(ui, f64::from(vol.x), f64::from(vol.y + 1), true, LATE).ui.options.tactical_ai);
}

#[test]
fn any_key_screens_need_a_fresh_key_or_click_after_the_guard() {
    assert_eq!(ANY_KEY_GUARD_SEC, 0.5);
    for s in [S::Dead, S::Summary, S::Intro] {
        let ui = at(s);
        assert_eq!(ui_key(ui, "KeyW", false, T0 + 0.2), none(ui));
        assert_eq!(ui_pointer(ui, 160.0, 90.0, true, T0 + 0.2), none(ui));
        assert_eq!(ui_key(ui, "KeyW", true, LATE), none(ui));
        assert_eq!(ui_pointer(ui, 160.0, 90.0, false, LATE), none(ui));
        let key = ui_key(ui, "KeyW", false, LATE);
        assert_eq!((key.ui.screen, key.action), (S::Playing, Some(UiAction::AnyKey)));
        let click = ui_pointer(ui, 160.0, 90.0, true, LATE);
        assert_eq!((click.ui.screen, click.action), (S::Playing, Some(UiAction::AnyKey)));
    }
}

#[test]
fn any_key_screens_ignore_modifiers_and_function_keys() {
    let mods = [
        "ShiftLeft", "ShiftRight", "ControlLeft", "ControlRight", "AltLeft", "AltRight", "MetaLeft", "MetaRight", "CapsLock",
        "Fn", "FnLock", "F1", "F2", "F3", "F5", "F10", "F12",
    ];
    for s in [S::Dead, S::Summary, S::Intro] {
        let ui = at(s);
        for code in mods {
            assert_eq!(ui_key(ui, code, false, LATE), none(ui), "{s:?} {code}");
        }
        for code in ["KeyR", "Space", "Enter", "Escape", "Digit1", "ArrowUp", "KeyF"] {
            assert_eq!(ui_key(ui, code, false, LATE).action, Some(UiAction::AnyKey), "{s:?} {code}");
        }
    }
}

#[test]
fn playing_without_the_lock() {
    let ui = at(S::Playing);
    assert_eq!(ui_pointer(ui, 160.0, 90.0, true, LATE), UiResult { ui, action: Some(UiAction::Lock) });
    assert_eq!(ui_pointer(ui, 160.0, 90.0, false, LATE), none(ui));
    let esc = ui_key(ui, "Escape", false, LATE);
    assert_eq!((esc.ui.screen, esc.action, esc.ui.since), (S::Paused, None, LATE));
    assert_eq!(ui_key(ui, "KeyW", false, LATE), none(ui));
}

// ---- menuCentre.test.ts (layout only; drawing is the renderer's) -------------------------------------------------

#[test]
fn title_and_pause_labels_are_centred_and_hit_at_their_middle() {
    for (screen, has_save) in [(S::Title, true), (S::Title, false), (S::Paused, true)] {
        let ui = UiState { has_save, ..at(screen) };
        let items = layout_items(screen, has_save);
        for (n, item) in items.iter().enumerate() {
            let c = f64::from(item.x) + f64::from(text_width(item.label, 1)) / 2.0;
            assert!((c - f64::from(SCREEN_W) / 2.0).abs() <= 1.0, "{:?}", item.id);
            let x = f64::from(item.x + (text_width(item.label, 1) >> 1));
            let y = f64::from(item.y + (GLYPH_H >> 1));
            let hover = ui_pointer(UiState { sel: if n == 0 { 1 } else { 0 }, ..ui }, x, y, false, LATE);
            if !item.enabled {
                assert_ne!(hover.ui.sel, n);
                continue;
            }
            assert_eq!(hover.ui.sel, n);
            let click = ui_pointer(ui, x, y, true, LATE);
            assert!(!(click.ui == ui && click.action.is_none()), "{:?}", item.id);
        }
    }
}

#[test]
fn coming_soon_is_centred_on_its_own_line_under_preview() {
    for has_save in [true, false] {
        let ui = UiState { has_save, ..at(S::Title) };
        let items = layout_items(S::Title, has_save);
        let preview = items.iter().find(|i| i.id == ItemId::Preview).unwrap();
        assert_eq!(preview.note, Some(text::COMING_SOON));
        let (nx, ny) = preview.note_at.unwrap();
        let nw = text_width(text::COMING_SOON, 1);
        assert!((f64::from(nx) + f64::from(nw) / 2.0 - f64::from(SCREEN_W) / 2.0).abs() <= 1.0);
        assert!(ny >= preview.hit.y + preview.hit.h);
        assert!(ny - preview.y <= 2 * GLYPH_H);
        assert!(nx >= 0 && ny + GLYPH_H < SCREEN_H);
        for it in &items {
            let b = it.hit;
            let overlaps = nx < b.x + b.w && nx + nw > b.x && ny < b.y + b.h && ny + GLYPH_H + 1 > b.y;
            assert!(!overlaps, "{:?}", it.id);
        }
        let (mx, my) = (f64::from(nx + (nw >> 1)), f64::from(ny + (GLYPH_H >> 1)));
        assert_eq!(ui_pointer(ui, mx, my, false, LATE), none(ui));
        assert_eq!(ui_pointer(ui, mx, my, true, LATE), none(ui));
    }
}

// ---- screens.test.ts -----------------------------------------------------------------------------------------------

#[test]
fn screen_transitions() {
    use ScreenEvent as E;
    assert_eq!(next_screen(S::Title, E::NewGame, None), S::Intro);
    assert_eq!(next_screen(S::Title, E::Continue, None), S::Playing);
    assert_eq!(next_screen(S::Title, E::Options, None), S::Options);
    assert_eq!(next_screen(S::Intro, E::Start, None), S::Playing);
    assert_eq!(next_screen(S::Intro, E::AnyKey, None), S::Playing);
    assert_eq!(next_screen(S::Playing, E::Esc, None), S::Paused);
    assert_eq!(next_screen(S::Paused, E::Esc, None), S::Playing);
    assert_eq!(next_screen(S::Paused, E::Resume, None), S::Playing);
    assert_eq!(next_screen(S::Paused, E::Options, None), S::Options);
    assert_eq!(next_screen(S::Paused, E::Back, None), S::Title);
    assert_eq!(next_screen(next_screen(S::Playing, E::Died, None), E::AnyKey, None), S::Playing);
    assert_eq!(next_screen(S::Playing, E::LevelComplete, None), S::Summary);
    assert_eq!(next_screen(S::Summary, E::AnyKey, None), S::Playing);
    assert_eq!(next_screen(S::Options, E::Back, None), S::Title);
    assert_eq!(next_screen(S::Options, E::Back, Some(OptionsFrom::Paused)), S::Paused);
    assert_eq!(next_screen(S::Options, E::Esc, Some(OptionsFrom::Paused)), S::Paused);
    assert_eq!(next_screen(S::Options, E::Esc, Some(OptionsFrom::Title)), S::Title);
    assert_eq!(next_screen(S::Title, E::Died, None), S::Title);
    assert_eq!(next_screen(S::Dead, E::Esc, None), S::Dead);
}

#[test]
fn continue_hidden_without_save() {
    let ids: Vec<MenuItemId> = menu_items(false).iter().map(|m| m.id).collect();
    assert_eq!(ids, [MenuItemId::NewGame, MenuItemId::Options, MenuItemId::Preview]);
    let items = menu_items(true);
    let labels: Vec<&str> = items.iter().map(|m| m.label).collect();
    assert_eq!(labels, ["New Game", "Continue", "Options", "Preview"]);
    assert!(!items[3].enabled);
    assert_eq!(items[3].note, Some("Coming soon"));
    assert!(items[..3].iter().all(|m| m.enabled));
}

#[test]
fn text_is_ascii_english() {
    let all = [
        text::TITLE, text::NEW_GAME, text::CONTINUE, text::OPTIONS, text::PREVIEW, text::COMING_SOON, text::BACK, text::PAUSED,
        text::RESUME, text::QUIT, text::CLICK_TO_PLAY, text::DIED, text::LEVEL_COMPLETE, text::TIME, text::KILLS, text::SECRETS,
        text::PRESS_ANY_KEY, text::BRIGHTNESS, text::SENSITIVITY, text::VOLUME, text::TACTICAL_AI, text::OFF, text::ON,
        text::TACTICS_CHECKING, text::TACTICS_CONNECTED, text::TACTICS_NO_SERVER, text::TACTICS_DENIED, text::LIFT_LOCKED,
        text::LOCKED_BRASS, text::LOCKED_IRON, text::DEV_ALL_WEAPONS, text::DEV_GOD_ON, text::DEV_GOD_OFF, text::DEV_MS,
    ];
    for s in all.iter().chain(text::INTRO.iter()) {
        assert!(s.replace("Dąb", "Dab").bytes().all(|b| (0x20..=0x7e).contains(&b)), "{s}");
    }
    assert_eq!(text::locked_text(KeyKind::Brass), "Locked. You need the brass key.");
    assert_eq!(text::locked_text(KeyKind::Iron), "Locked. You need the iron key.");
    assert_eq!(text::LIFT_LOCKED, "The lift is locked.");
}

#[test]
fn menu_music_plays_on_the_title_its_options_and_the_intro_only() {
    use wolfs_game::ui::screens::{OptionsFrom, Screen, menu_music_on};
    for from in [OptionsFrom::Title, OptionsFrom::Paused] {
        assert!(menu_music_on(Screen::Title, from));
        assert!(menu_music_on(Screen::Intro, from));
        for s in [Screen::Playing, Screen::Paused, Screen::Dead, Screen::Summary] {
            assert!(!menu_music_on(s, from), "{s:?}");
        }
    }
    assert!(menu_music_on(Screen::Options, OptionsFrom::Title));
    assert!(!menu_music_on(Screen::Options, OptionsFrom::Paused), "options over a paused game stay quiet");
}
