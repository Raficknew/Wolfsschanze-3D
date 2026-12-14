//! The screens: what each one covers, where its texts and items are, the selection mark, the sliders, the Tactical
//! AI line, the dim, and the dev readouts. (Replaces the pixel-colour tests of the TS port with the same behaviours.)

mod common;
use common::*;
use wolfs_game::feedback::{MESSAGE_Y, MessageMark};
use wolfs_game::image::RgbaImage;
use wolfs_game::options::{DEFAULT_OPTIONS, Options};
use wolfs_game::tactics::TacticsStatus;
use wolfs_game::ui::font::text_width;
use wolfs_game::ui::menu::{ItemId, UiBox, UiState, enter_screen, initial_ui, layout_items};
use wolfs_game::ui::screens::{OptionsFrom, Screen};
use wolfs_game::ui::summary::summary_rows;
use wolfs_game::ui::text;
use wolfs_overlay::screens::*;
use wolfs_overlay::*;
use wolfs_sim::sim::Stats;

fn ui(screen: Screen, f: impl FnOnce(&mut UiState)) -> UiState {
    let mut u = enter_screen(initial_ui(DEFAULT_OPTIONS, true, 0.0), screen, 0.0);
    f(&mut u);
    u
}

/// The screen over a world with the HUD and crosshair, as in play.
fn over_world(u: &UiState, info: &ScreenInfo) -> (RgbaImage, f32) {
    let w = world();
    let mut img = RgbaImage::new(OVERLAY_W, OVERLAY_H);
    let out = draw_overlay(&mut img, &OverlayInput { world: Some(&w), hud: true, crosshair: true, screen: Some((u, info)), ..blank() });
    (img, out.dim)
}

fn alone(u: &UiState, info: &ScreenInfo) -> RgbaImage {
    draw(&OverlayInput { screen: Some((u, info)), ..blank() })
}

fn rbox(b: UiBox) -> R {
    R(b.x as f32, b.y as f32, (b.x + b.w) as f32, (b.y + b.h) as f32)
}

fn label_r(x: i32, y: i32, s: &str) -> R {
    R(x as f32 - 0.5, y as f32 - 0.5, (x + text_width(s, 1)) as f32 + 0.5, (y + 8) as f32 + 0.5)
}

fn ink(img: &RgbaImage, r: R) -> usize {
    count(img, r, |p| p[3] == 255 && lum(p) < 60.0)
}

#[test]
fn title_intro_and_options_from_the_title_cover_the_whole_frame() {
    for u in [ui(Screen::Title, |_| {}), ui(Screen::Intro, |_| {}), ui(Screen::Options, |u| u.options_from = OptionsFrom::Title)] {
        let img = alone(&u, &ScreenInfo::default());
        assert_eq!(count(&img, ALL, |p| p[3] == 255), ALL.texels().count(), "{:?}", u.screen);
        assert!(clears_frame(&u));
    }
    assert!(!clears_frame(&ui(Screen::Options, |u| u.options_from = OptionsFrom::Paused)));
}

#[test]
fn every_menu_label_is_inked_inside_its_hit_box() {
    for u in [ui(Screen::Title, |_| {}), ui(Screen::Paused, |_| {}), ui(Screen::Options, |u| u.options_from = OptionsFrom::Paused)] {
        let img = over_world(&u, &ScreenInfo::default()).0;
        for item in layout_items(u.screen, u.has_save).into_iter().filter(|i| i.enabled) {
            let r = label_r(item.x, item.y, item.label);
            assert!(count(&img, r, |p| lum(p) < 140.0) > 40, "{:?} {:?}", u.screen, item.id);
            let hb = rbox(item.hit);
            assert!(r.0 >= hb.0 - 1.0 && r.2 <= hb.2 + 1.0, "{:?}: label inside its hit box", item.id);
        }
    }
}

#[test]
fn the_selected_item_gets_the_pointing_hand_and_moves_with_the_selection() {
    let items = layout_items(Screen::Paused, true);
    let hand = |n: usize| R(items[n].x as f32 - 11.5, items[n].y as f32 - 1.0, items[n].x as f32 - 1.5, items[n].y as f32 + 8.0);
    let a = over_world(&ui(Screen::Paused, |u| u.sel = 0), &ScreenInfo::default()).0;
    let b = over_world(&ui(Screen::Paused, |u| u.sel = 1), &ScreenInfo::default()).0;
    let marked = |img: &RgbaImage, n| ink(img, hand(n));
    assert!(marked(&a, 0) > 20 && marked(&a, 1) == 0);
    assert!(marked(&b, 1) > 20 && marked(&b, 0) == 0);
    // The selected label is inked heavier and darker than the others.
    let dark = |img: &RgbaImage, n: usize| ink(img, label_r(items[n].x, items[n].y, items[n].label));
    assert!(dark(&a, 0) > dark(&b, 0));
}

#[test]
fn the_preview_is_lighter_than_the_enabled_items_and_its_note_shows() {
    let u = ui(Screen::Title, |_| {});
    let img = alone(&u, &ScreenInfo::default());
    let items = layout_items(Screen::Title, true);
    let prev = items.iter().find(|i| i.id == ItemId::Preview).unwrap();
    let cont = items.iter().find(|i| i.id == ItemId::Continue).unwrap();
    let darkest = |r: R| r.texels().map(|(x, y)| lum(img.get(x, y))).fold(255.0_f32, f32::min);
    assert!(darkest(label_r(prev.x, prev.y, prev.label)) > darkest(label_r(cont.x, cont.y, cont.label)) + 40.0);
    let (nx, ny) = prev.note_at.unwrap();
    assert!(count(&img, label_r(nx, ny, prev.note.unwrap()), |p| lum(p) < 150.0) > 40);
}

#[test]
fn intro_draws_every_wrapped_line_and_the_prompt() {
    let img = alone(&ui(Screen::Intro, |_| {}), &ScreenInfo::default());
    // Paper lettering on the ink card: bright texels in the text block and at the prompt.
    let prompt = R(100.0, 163.0, 220.0, 172.0);
    assert!(count(&img, prompt, |p| lum(p) > 120.0) > 50);
    assert!(count(&img, R(20.0, 20.0, 300.0, 150.0), |p| lum(p) > 200.0) > 2000);
    for p in text::INTRO {
        let lines = wrap_text(p, 280);
        assert!(lines.iter().all(|l| text_width(l, 1) <= 280));
        assert_eq!(lines.join(" "), p);
    }
    assert!(text::INTRO.iter().any(|p| p.contains("Dąb")));
}

#[test]
fn the_dim_for_every_screen() {
    let info = ScreenInfo::default();
    let cam = |v| ScreenInfo { death_text_visible: Some(v), ..ScreenInfo::default() };
    let cases: Vec<(UiState, ScreenInfo, f64)> = vec![
        (ui(Screen::Title, |_| {}), info, 1.0),
        (ui(Screen::Intro, |_| {}), info, 1.0),
        (ui(Screen::Playing, |_| {}), info, 1.0),
        (ui(Screen::Paused, |_| {}), info, SCREEN_DIM),
        (ui(Screen::Summary, |_| {}), info, SCREEN_DIM),
        (ui(Screen::Dead, |_| {}), info, SCREEN_DIM),
        (ui(Screen::Dead, |_| {}), cam(false), 1.0),
        (ui(Screen::Dead, |_| {}), cam(true), 1.0),
        (ui(Screen::Options, |u| u.options_from = OptionsFrom::Paused), info, SCREEN_DIM),
        (ui(Screen::Options, |u| u.options_from = OptionsFrom::Title), info, 1.0),
    ];
    for (u, i, want) in &cases {
        assert_eq!(screen_dim(u, i), *want, "{:?}", u.screen);
        assert_eq!(over_world(u, i).1, *want as f32, "{:?}", u.screen);
    }
}

#[test]
fn a_dimming_screen_darkens_what_was_drawn_in_the_view_before_it() {
    // The message line sits above the pause card; under the pause it is darkened like the frozen view.
    let msg = Some(MessageMark { text: text::LIFT_LOCKED, alpha: 1.0 });
    let plain = draw(&OverlayInput { message: msg, ..blank() });
    let u = ui(Screen::Paused, |_| {});
    let info = ScreenInfo::default();
    let paused = draw(&OverlayInput { message: msg, screen: Some((&u, &info)), ..blank() });
    let above_card = R(0.0, 0.0, 320.0, 26.0);
    let mut seen = 0;
    for (x, y) in above_card.texels() {
        let (a, b) = (plain.get(x, y), paused.get(x, y));
        if a[3] == 255 && lum(a) > 150.0 {
            seen += 1;
            assert_eq!(b[3], 255);
            assert!((lum(b) - lum(a) * SCREEN_DIM as f32).abs() < 2.0, "{a:?} -> {b:?}");
        }
    }
    assert!(seen > 100);
}

#[test]
fn death_text_shows_at_once_without_the_camera_and_only_when_visible_with_it() {
    let u = ui(Screen::Dead, |_| {});
    let text_r = R(40.0, 70.0, 280.0, 88.0);
    for (info, shows) in [
        (ScreenInfo::default(), true),
        (ScreenInfo { death_text_visible: Some(false), ..ScreenInfo::default() }, false),
        (ScreenInfo { death_text_visible: Some(true), ..ScreenInfo::default() }, true),
    ] {
        let img = alone(&u, &info);
        assert_eq!(drawn(&img, text_r) > 1000, shows, "{info:?}");
        if !shows {
            assert_eq!(drawn(&img, ALL), 0);
        }
    }
}

#[test]
fn cards_over_the_view_stay_inside_the_view_and_click_to_play_is_a_banner_at_its_row() {
    for u in [ui(Screen::Paused, |_| {}), ui(Screen::Summary, |_| {}), ui(Screen::Dead, |_| {}), ui(Screen::Playing, |_| {}), ui(Screen::Options, |u| u.options_from = OptionsFrom::Paused)] {
        let rows = summary_rows(&Stats { kills: 3, enemies: 7, secrets: 1, secrets_total: 2 }, 754.0);
        let info = ScreenInfo { summary: Some(SummaryInfo { name: "Gatehouse", rows: &rows }), ..ScreenInfo::default() };
        let b = drawn_box(&alone(&u, &info)).unwrap();
        assert!(inside(b, VIEW), "{:?}: {b:?}", u.screen);
    }
    let b = drawn_box(&alone(&ui(Screen::Playing, |_| {}), &ScreenInfo::default())).unwrap();
    assert!(b.1 > CLICK_TO_PLAY_Y as f32 - 8.0 && b.3 < CLICK_TO_PLAY_Y as f32 + 18.0, "{b:?}");
}

#[test]
fn the_slider_fill_grows_with_the_value() {
    let opts = |g: f64| Options { gamma: g, ..DEFAULT_OPTIONS };
    let track = layout_items(Screen::Options, true)[0].track.unwrap();
    let r = R(track.x as f32, track.y as f32, (track.x + track.w) as f32, (track.y + track.h) as f32);
    let filled = |g| {
        let u = ui(Screen::Options, |u| {
            u.options_from = OptionsFrom::Paused;
            u.options = opts(g);
            u.sel = 4;
        });
        count(&alone(&u, &ScreenInfo::default()), r, |p| p[3] == 255 && lum(p) < 90.0)
    };
    let (lo, hi) = wolfs_game::options::option_range(wolfs_game::options::OptionKey::Gamma);
    let (a, b, c) = (filled(lo), filled((lo + hi) / 2.0), filled(hi));
    assert!(a < b && b < c, "{a} {b} {c}");
}

#[test]
fn tactical_ai_shows_off_or_on_and_a_status_line_except_off() {
    let items = layout_items(Screen::Options, true);
    let toggle = items.iter().find(|i| i.id == ItemId::TacticalAi).unwrap();
    let (vx, vy) = toggle.value_at.unwrap();
    let (nx, ny) = toggle.note_at.unwrap();
    let value_r = label_r(vx, vy, text::ON);
    let status_r = label_r(nx, ny, text::TACTICS_DENIED);
    let at = |on: bool, s: Option<TacticsStatus>| {
        let u = ui(Screen::Options, |u| {
            u.options_from = OptionsFrom::Paused;
            u.options.tactical_ai = on;
        });
        alone(&u, &ScreenInfo { tactics: s, ..ScreenInfo::default() })
    };
    let (off, on) = (at(false, None), at(true, None));
    assert!(changed(&off, &on, value_r) > 50);
    let lettered = |img: &RgbaImage| count(img, value_r, |p| p[3] == 255 && lum(p) < 110.0);
    assert!(lettered(&on) > lettered(&off), "\"On (local)\" is longer than \"Off\"");
    let none = at(true, Some(TacticsStatus::Off));
    for s in [TacticsStatus::Checking, TacticsStatus::Connected, TacticsStatus::NoServer, TacticsStatus::Denied] {
        assert!(changed(&none, &at(true, Some(s)), status_r) > 50, "{s:?}");
    }
    assert_eq!(changed(&none, &on, ALL), 0);
}

#[test]
fn message_draws_centred_in_the_upper_view_clear_of_the_crosshair_and_fades() {
    let img = draw(&OverlayInput { message: Some(MessageMark { text: text::LIFT_LOCKED, alpha: 1.0 }), ..blank() });
    let b = drawn_box(&img).unwrap();
    let w = text_width(text::LIFT_LOCKED, 1) as f32;
    assert!((b.0 + b.2) / 2.0 - 160.0 < 1.5 && (b.2 - b.0) < w + 3.0 && (b.2 - b.0) > w - 1.0, "{b:?}");
    assert!(b.1 >= MESSAGE_Y as f32 - 1.0 && b.3 < 60.0);
    let faded = draw(&OverlayInput { message: Some(MessageMark { text: text::LIFT_LOCKED, alpha: 0.3 }), ..blank() });
    let max_a = |img: &RgbaImage| ALL.texels().map(|(x, y)| img.get(x, y)[3]).max().unwrap();
    assert_eq!(max_a(&img), 255);
    assert!(max_a(&faded) <= 77);
}

#[test]
fn frame_time_draws_to_one_decimal_in_the_top_left_corner() {
    let img = draw(&OverlayInput { frame_time_ms: Some(16.66), ..blank() });
    let b = drawn_box(&img).unwrap();
    assert!(inside(b, R(0.0, 0.0, 2.0 + text_width("16.7 ms", 1) as f32 + 1.5, 11.0)), "{b:?}");
    assert_eq!(to_fixed_1(16.66), "16.7");
    assert_eq!(to_fixed_1(0.25), "0.3");
    assert_eq!(to_fixed_1(0.35), "0.3"); // 0.35 is a hair below in binary
    assert_eq!(to_fixed_1(9.95), "9.9");
    assert_eq!(to_fixed_1(99.96), "100.0");
    assert_eq!(to_fixed_1(0.0), "0.0");
}

#[test]
fn tactics_header_draws_right_aligned_at_the_top_and_the_log_below_it() {
    let h = TacticsHeader { status: TacticsStatus::Connected, squads: 12, total: 98765 };
    assert_eq!(tactics_header_text(&h), "AI connected  squads 12  decisions 98765");
    assert_eq!(tactics_header_text(&TacticsHeader { status: TacticsStatus::NoServer, squads: 0, total: 0 }), "AI no server  squads 0  decisions 0");
    assert_eq!(tactics_header_text(&TacticsHeader { status: TacticsStatus::Denied, squads: 0, total: 0 }), "AI blocked  squads 0  decisions 0");
    let img = draw(&OverlayInput { tactics_log: Some(TacticsOverlay { header: h, entries: &[] }), ..blank() });
    let b = drawn_box(&img).unwrap();
    let left = 320.0 - 2.0 - text_width(&tactics_header_text(&h), 1) as f32;
    assert!(b.0 >= left - 1.0 && b.2 <= 320.0 && b.3 <= TACTICS_LOG_Y as f32, "{b:?}");
}

#[test]
fn draw_overlay_is_transparent_when_nothing_shows_and_has_the_overlay_size() {
    assert_eq!((OVERLAY_W, OVERLAY_H), (320 * OVERLAY_SCALE, 184 * OVERLAY_SCALE));
    let img = draw(&blank());
    assert_eq!(drawn(&img, ALL), 0);
    // A second frame after a busy one is clean again (the pixmap is reused).
    let w = world();
    let _ = draw(&hud_of(&w));
    assert_eq!(drawn(&draw(&blank()), ALL), 0);
}
