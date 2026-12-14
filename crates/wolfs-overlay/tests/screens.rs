//! Port of the drawing tests of tests/render/screens.test.ts, messages.test.ts, frameTime.test.ts,
//! tacticsHeader.test.ts and tacticsLog.test.ts, plus the overlay's own contract (transparency and `dim`).

mod common;
use common::*;
use wolfs_game::feedback::{MESSAGE_Y, MessageMark, MessageTracker};
use wolfs_game::image::RgbaImage;
use wolfs_game::options::{DEFAULT_OPTIONS, OptionKey, Options, option_range};
use wolfs_game::tactics::TacticsStatus;
use wolfs_game::tactics::log::{DecisionLogEntry, VanillaMember};
use wolfs_game::tactics::state::build_request;
use wolfs_game::ui::font::GLYPH_H;
use wolfs_game::ui::menu::{ItemId, UiState, enter_screen, initial_ui, layout_items};
use wolfs_game::ui::screens::{OptionsFrom, Screen};
use wolfs_game::ui::summary::{SummaryRow, summary_rows};
use wolfs_game::ui::text;
use wolfs_overlay::canvas::scale_rows;
use wolfs_overlay::crosshair::draw_crosshair;
use wolfs_overlay::font::text_width;
use wolfs_overlay::messages::draw_message;
use wolfs_overlay::screens::*;
use wolfs_overlay::*;
use wolfs_sim::core::Vec2;
use wolfs_sim::sim::{AiState, KeyKind, OrderId, SimEvent, SquadAdvice, Stats, WeaponId};

const VIEW_GREY: [u8; 3] = [128, 128, 128];
const HUD_GREY: [u8; 3] = [64, 64, 64];

fn summary() -> Vec<SummaryRow> {
    summary_rows(&Stats { kills: 3, enemies: 7, secrets: 1, secrets_total: 2 }, 754.0)
}
fn ui(screen: Screen, f: impl FnOnce(&mut UiState)) -> UiState {
    let mut u = enter_screen(initial_ui(DEFAULT_OPTIONS, true, 0.0), screen, 0.0);
    f(&mut u);
    u
}
fn frame() -> RgbaImage {
    let mut img = filled(VIEW_GREY);
    for y in VIEW_H..H {
        for x in 0..W {
            img.put(x, y, [64, 64, 64, 255]);
        }
    }
    img
}
/// The screen drawn the way draw_overlay does: the view rows dimmed by `screen_dim`, then the screen.
fn screen(u: &UiState, info: &ScreenInfo) -> RgbaImage {
    let mut img = frame();
    let d = screen_dim(u, info);
    if d < 1.0 {
        scale_rows(&mut img, 0, VIEW_H, d);
    }
    draw_screen(&mut img, u, info);
    img
}
fn dim(c: [u8; 3]) -> [u8; 3] {
    c.map(|v| (f64::from(v) * SCREEN_DIM).round() as u8)
}
fn boxed(img: &RgbaImage, c: [u8; 3], b: wolfs_game::ui::menu::UiBox) -> usize {
    count_in(img, c, b.x, b.y, b.w, b.h)
}

#[test]
fn title_clears_and_draws_the_title_and_every_item_in_its_box() {
    let u = ui(Screen::Title, |_| {});
    let img = screen(&u, &ScreenInfo::default());
    assert_eq!(count(&img, VIEW_GREY) + count(&img, HUD_GREY), 0);
    assert!(count(&img, SCREEN_BG) as f64 > f64::from(W * H) * 0.8);
    assert!(shows(&img, text::TITLE, TEXT_INK, 3));
    for item in layout_items(u.screen, u.has_save) {
        let n = boxed(&img, ITEM_SELECTED, item.hit) + boxed(&img, ITEM_IDLE, item.hit) + boxed(&img, ITEM_DISABLED, item.hit);
        assert!(n > 0, "{:?}", item.id);
    }
}

#[test]
fn title_selection_and_the_dim_preview_with_its_note() {
    let u = ui(Screen::Title, |u| u.sel = 1);
    let img = screen(&u, &ScreenInfo::default());
    assert!(shows(&img, text::CONTINUE, ITEM_SELECTED, 1));
    assert!(shows(&img, text::NEW_GAME, ITEM_IDLE, 1));
    assert!(shows(&img, text::OPTIONS, ITEM_IDLE, 1));
    assert!(shows(&img, text::PREVIEW, ITEM_DISABLED, 1));
    assert!(shows(&img, text::COMING_SOON, ITEM_DISABLED, 1));
    for (n, item) in layout_items(u.screen, u.has_save).iter().enumerate() {
        if n != 1 {
            assert_eq!(boxed(&img, ITEM_SELECTED, item.hit), 0);
        }
    }
    let no_save = screen(&ui(Screen::Title, |u| u.has_save = false), &ScreenInfo::default());
    assert!(!shows(&no_save, text::CONTINUE, ITEM_IDLE, 1) && !shows(&no_save, text::CONTINUE, ITEM_SELECTED, 1));
}

#[test]
fn intro_clears_and_draws_every_line_wrapped_dab_included_and_the_prompt() {
    let img = screen(&ui(Screen::Intro, |_| {}), &ScreenInfo::default());
    assert_eq!(count(&img, VIEW_GREY) + count(&img, HUD_GREY), 0);
    for p in text::INTRO {
        for line in wrap_text(p, 280) {
            assert!(shows(&img, &line, TEXT_INK, 1), "{line}");
        }
    }
    assert!(shows(&img, "Dąb,", TEXT_INK, 1));
    assert!(shows(&img, text::PRESS_ANY_KEY, ITEM_IDLE, 1));
}

#[test]
fn paused_dead_and_summary_dim_the_view_rows_only() {
    let rows = summary();
    let info = ScreenInfo { summary: Some(SummaryInfo { name: "Test Level", rows: &rows }), ..Default::default() };
    for s in [Screen::Paused, Screen::Dead, Screen::Summary] {
        let u = ui(s, |_| {});
        assert_eq!(screen_dim(&u, &info), SCREEN_DIM);
        let img = screen(&u, &info);
        assert_eq!(count(&img, VIEW_GREY), 0);
        assert_eq!(count(&img, HUD_GREY), (W * (H - VIEW_H)) as usize);
        assert_eq!(rgb(&img, 0, 0), dim(VIEW_GREY));
        assert!(count(&img, dim(VIEW_GREY)) as f64 > f64::from(W * VIEW_H) * 0.8);
    }
}

#[test]
fn paused_dead_and_summary_texts() {
    let p = screen(&ui(Screen::Paused, |_| {}), &ScreenInfo::default());
    assert!(shows(&p, text::PAUSED, TEXT_INK, 2));
    assert!(shows(&p, text::RESUME, ITEM_SELECTED, 1));
    assert!(shows(&p, text::OPTIONS, ITEM_IDLE, 1));
    assert!(shows(&p, text::QUIT, ITEM_IDLE, 1));
    assert!(shows(&screen(&ui(Screen::Dead, |_| {}), &ScreenInfo::default()), text::DIED, TEXT_INK, 1));
    let rows = summary();
    assert_eq!(rows.iter().map(|r| r.value.as_str()).collect::<Vec<_>>(), ["12:34", "3/7", "1/2"]);
    let info = ScreenInfo { summary: Some(SummaryInfo { name: "Test Level", rows: &rows }), ..Default::default() };
    let s = screen(&ui(Screen::Summary, |_| {}), &info);
    assert!(shows(&s, text::LEVEL_COMPLETE, TEXT_INK, 2));
    assert!(shows(&s, "Test Level", ITEM_IDLE, 1));
    for r in &rows {
        assert!(shows(&s, r.label, ITEM_IDLE, 1));
        assert!(shows(&s, &r.value, TEXT_INK, 1));
    }
    assert!(shows(&s, text::PRESS_ANY_KEY, ITEM_IDLE, 1));
}

#[test]
fn death_camera_leaves_the_view_undimmed_and_shows_the_text_only_when_visible() {
    let u = ui(Screen::Dead, |_| {});
    for visible in [false, true] {
        let info = ScreenInfo { death_text_visible: Some(visible), ..Default::default() };
        assert_eq!(screen_dim(&u, &info), 1.0);
        let img = screen(&u, &info);
        assert_eq!(shows(&img, text::DIED, TEXT_INK, 1), visible);
        assert!(count(&img, VIEW_GREY) as f64 > f64::from(W * VIEW_H) * 0.9);
    }
}

#[test]
fn options_clear_from_the_title_dim_from_the_pause_and_draw_labels() {
    let t = screen(&ui(Screen::Options, |u| u.options_from = OptionsFrom::Title), &ScreenInfo::default());
    assert_eq!(count(&t, VIEW_GREY) + count(&t, HUD_GREY), 0);
    let p = screen(&ui(Screen::Options, |u| u.options_from = OptionsFrom::Paused), &ScreenInfo::default());
    assert_eq!(count(&p, VIEW_GREY), 0);
    assert_eq!(rgb(&p, 0, 0), dim(VIEW_GREY));
    for img in [&t, &p] {
        assert!(shows(img, text::OPTIONS, TEXT_INK, 2));
        assert!(shows(img, text::BRIGHTNESS, ITEM_SELECTED, 1));
        assert!(shows(img, text::SENSITIVITY, ITEM_IDLE, 1));
        assert!(shows(img, text::VOLUME, ITEM_IDLE, 1));
        assert!(shows(img, text::BACK, ITEM_IDLE, 1));
    }
}

#[test]
fn the_slider_fill_grows_with_the_value() {
    let (lo, hi) = option_range(OptionKey::Gamma);
    let fills: Vec<usize> = [lo, 0.8, 1.0, 1.3, hi]
        .iter()
        .map(|&gamma| {
            let u = ui(Screen::Options, |u| {
                u.options = Options { gamma, ..DEFAULT_OPTIONS };
                u.sel = 3;
            });
            boxed(&screen(&u, &ScreenInfo::default()), SLIDER_FILL, layout_items(u.screen, u.has_save)[0].track.unwrap())
        })
        .collect();
    for i in 1..fills.len() {
        assert!(fills[i] > fills[i - 1]);
    }
}

#[test]
fn playing_without_the_lock_leaves_the_frame_and_draws_click_to_play() {
    let u = ui(Screen::Playing, |_| {});
    assert_eq!(screen_dim(&u, &ScreenInfo::default()), 1.0);
    let img = screen(&u, &ScreenInfo::default());
    assert!(shows(&img, text::CLICK_TO_PLAY, TEXT_INK, 1));
    assert!(count(&img, VIEW_GREY) as f64 > f64::from(W * VIEW_H) * 0.9);
}

#[test]
fn every_screen_draws_inside_the_frame_and_the_frozen_ones_above_the_hud() {
    let rows = summary();
    let info = ScreenInfo { summary: Some(SummaryInfo { name: "Test Level", rows: &rows }), ..Default::default() };
    let cases: [(Screen, bool, OptionsFrom); 9] = [
        (Screen::Title, true, OptionsFrom::Title),
        (Screen::Title, false, OptionsFrom::Title),
        (Screen::Intro, true, OptionsFrom::Title),
        (Screen::Playing, true, OptionsFrom::Title),
        (Screen::Paused, true, OptionsFrom::Title),
        (Screen::Dead, true, OptionsFrom::Title),
        (Screen::Summary, true, OptionsFrom::Title),
        (Screen::Options, true, OptionsFrom::Title),
        (Screen::Options, true, OptionsFrom::Paused),
    ];
    for (s, save, from) in cases {
        let u = ui(s, |u| {
            u.has_save = save;
            u.options_from = from;
        });
        if clears_frame(&u) {
            continue;
        }
        // Over the frozen frame nothing may reach the HUD rows.
        let mut img = RgbaImage::new(320, 184);
        draw_screen(&mut img, &u, &info);
        for y in VIEW_H..H {
            for x in 0..W {
                assert_eq!(rgba(&img, x, y)[3], 0, "{s:?} at {x},{y}");
            }
        }
    }
}

#[test]
fn tactical_ai_toggle_shows_off_or_on_and_the_status_line() {
    let off = screen(&ui(Screen::Options, |_| {}), &ScreenInfo::default());
    assert!(shows(&off, text::TACTICAL_AI, ITEM_IDLE, 1));
    assert!(shows(&off, text::OFF, ITEM_IDLE, 1));
    let u_on = ui(Screen::Options, |u| {
        u.options = Options { tactical_ai: true, ..DEFAULT_OPTIONS };
        u.sel = 3;
    });
    let on = screen(&u_on, &ScreenInfo::default());
    assert!(shows(&on, text::TACTICAL_AI, ITEM_SELECTED, 1));
    assert!(shows(&on, text::ON, ITEM_SELECTED, 1));
    let items = layout_items(u_on.screen, u_on.has_save);
    let toggle = items.iter().find(|i| i.id == ItemId::TacticalAi).unwrap();
    assert!(toggle.value_at.unwrap().0 + text_width(text::ON, 1) <= toggle.hit.x + toggle.hit.w);
    let back = items.iter().find(|i| i.id == ItemId::Back).unwrap().hit;
    let row_y = toggle.note_at.unwrap().1;
    assert!(row_y >= toggle.hit.y + toggle.hit.h && row_y + GLYPH_H < back.y);
    let ink = |t: Option<TacticsStatus>| count_in(&screen(&u_on, &ScreenInfo { tactics: t, ..Default::default() }), ITEM_DISABLED, 0, row_y, W, GLYPH_H + 1);
    assert!(ink(Some(TacticsStatus::Connected)) > 0);
    assert_eq!(ink(Some(TacticsStatus::Off)), 0);
    assert_eq!(ink(None), 0);
    for (status, s) in [
        (TacticsStatus::Checking, "Looking for local AI"),
        (TacticsStatus::Connected, "Local AI connected"),
        (TacticsStatus::NoServer, "No local AI server"),
        (TacticsStatus::Denied, "Browser blocked local access"),
    ] {
        assert!(s.is_ascii());
        for from in [OptionsFrom::Title, OptionsFrom::Paused] {
            let img = screen(&ui(Screen::Options, |u| u.options_from = from), &ScreenInfo { tactics: Some(status), ..Default::default() });
            assert!(shows(&img, s, ITEM_DISABLED, 1), "{status:?} {from:?}");
        }
        let p = screen(&ui(Screen::Paused, |_| {}), &ScreenInfo { tactics: Some(status), ..Default::default() });
        assert!(!shows(&p, s, ITEM_DISABLED, 1));
    }
}

#[test]
fn wrap_text_breaks_at_spaces_and_loses_no_word() {
    for p in text::INTRO {
        let lines = wrap_text(p, 200);
        assert!(lines.iter().all(|l| text_width(l, 1) <= 200));
        assert_eq!(lines.join(" "), p);
    }
    assert_eq!(wrap_text("short", 200), vec!["short"]);
}

#[test]
fn message_draws_centred_in_the_upper_view_clear_of_the_crosshair_and_fades() {
    let bg = [0x34, 0x56, 0x78];
    let mut img = filled(bg);
    draw_crosshair(&mut img, WeaponId::Hmg, None);
    let before = img.clone();
    let mut m = MessageTracker::new();
    m.track(&[SimEvent::Locked { key: KeyKind::Brass }], 10.0);
    draw_message(&mut img, &m.sample(10.0).unwrap());
    let (mut min_x, mut max_x, mut n) = (W, -1, 0);
    for y in 0..H {
        for x in 0..W {
            if rgba(&img, x, y) == rgba(&before, x, y) {
                continue;
            }
            n += 1;
            assert_eq!(rgb(&before, x, y), bg);
            assert!((MESSAGE_Y..VIEW_H / 2 - 20).contains(&y));
            min_x = min_x.min(x);
            max_x = max_x.max(x);
        }
    }
    assert!(n > 100);
    let w = text_width(text::LOCKED_BRASS, 1);
    assert_eq!(min_x, (W - w) / 2);
    assert!(max_x <= min_x + w && max_x > min_x + w - 6);
    let mut half = filled(bg);
    draw_message(&mut half, &m.sample(12.25).unwrap());
    let mut between = 0;
    for y in 0..H {
        for x in 0..W {
            if rgb(&half, x, y) != bg && rgb(&half, x, y)[0] != rgb(&img, x, y)[0] {
                between += 1;
            }
        }
    }
    assert!(between > 100);
    assert!(m.sample(13.0).is_none());
}

#[test]
fn frame_time_draws_to_one_decimal_in_the_top_left_corner() {
    let mut img = filled(VIEW_GREY);
    draw_frame_time(&mut img, 16.66);
    let mut want = filled(VIEW_GREY);
    wolfs_overlay::font::draw_text(&mut want, 0, 0, "16.7 ms", TEXT_INK, 1, 1.0);
    let mut inked = 0;
    for y in 0..H {
        for x in 0..W {
            let c = rgb(&img, x, y);
            if c == VIEW_GREY {
                continue;
            }
            assert!(x < 64 && y < 12);
            if c == TEXT_INK {
                inked += 1;
            }
        }
    }
    assert_eq!(inked, count(&want, TEXT_INK));
    assert_eq!(to_fixed_1(16.66), "16.7");
    assert_eq!(to_fixed_1(0.25), "0.3");
    assert_eq!(to_fixed_1(0.35), "0.3"); // 0.35 is a hair below in binary
    assert_eq!(to_fixed_1(9.95), "9.9");
    assert_eq!(to_fixed_1(99.96), "100.0");
    assert_eq!(to_fixed_1(0.0), "0.0");
}

#[test]
fn tactics_header_draws_right_aligned_at_the_top_clear_of_the_log() {
    let h = TacticsHeader { status: TacticsStatus::Connected, squads: 12, total: 98765 };
    assert_eq!(tactics_header_text(&h), "AI connected  squads 12  decisions 98765");
    assert_eq!(tactics_header_text(&TacticsHeader { status: TacticsStatus::NoServer, squads: 0, total: 0 }), "AI no server  squads 0  decisions 0");
    assert_eq!(tactics_header_text(&TacticsHeader { status: TacticsStatus::Denied, squads: 0, total: 0 }), "AI blocked  squads 0  decisions 0");
    let left = W - text_width(&tactics_header_text(&h), 1) - 3;
    let mut img = filled(VIEW_GREY);
    draw_tactics_header(&mut img, &h);
    let mut inked = 0;
    for y in 0..H {
        for x in 0..W {
            if rgb(&img, x, y) == VIEW_GREY {
                continue;
            }
            assert!((2..TACTICS_LOG_Y).contains(&y) && x >= left);
            inked += 1;
        }
    }
    assert!(inked > 0);
    let mut empty = filled(VIEW_GREY);
    draw_tactics_header(&mut empty, &TacticsHeader { status: TacticsStatus::Off, squads: 0, total: 0 });
    assert!(count(&empty, VIEW_GREY) < (W * H) as usize);
}

fn wide(tick: i64) -> DecisionLogEntry {
    let w = world();
    let mut order = [f64::NAN; 6];
    order[0] = 0.5;
    order[1] = 0.5;
    DecisionLogEntry {
        tick: 9_999_000 + tick,
        squad: 99,
        latency_ms: 99_999.0,
        request: build_request(&w, 0),
        probs: SquadAdvice { squad: 99, order, aggression: Some([0.3, 0.3, 0.4]) },
        chosen: Some(OrderId::RaiseAlarm),
        vanilla: vec![
            VanillaMember { id: 99, state: AiState::RunToAlarm, goal: Some(Vec2::new(63.5, 63.5)) },
            VanillaMember { id: 100, state: AiState::RunToAlarm, goal: Some(Vec2::new(63.5, 63.5)) },
        ],
    }
}

fn log(entries: &[DecisionLogEntry]) -> RgbaImage {
    let mut img = filled(VIEW_GREY);
    draw_tactics_log(&mut img, entries);
    img
}

#[test]
fn tactics_log_draws_below_the_frame_time_inside_the_view_last_6_entries_only() {
    let six: Vec<_> = (0..6).map(wide).collect();
    let img = log(&six);
    let (mut inked, mut lowest) = (0, 0);
    for y in 0..H {
        for x in 0..W {
            if rgb(&img, x, y) == VIEW_GREY {
                continue;
            }
            assert!((TACTICS_LOG_Y..VIEW_H).contains(&y));
            lowest = lowest.max(y);
            inked += 1;
        }
    }
    assert!(inked > 0 && lowest > VIEW_H - 20);
    let eight: Vec<_> = (0..8).map(wide).collect();
    assert_eq!(log(&eight), log(&eight[2..]));
    assert_eq!(log(&[]), filled(VIEW_GREY));
}

#[test]
fn draw_overlay_is_transparent_over_the_view_and_reports_the_dim() {
    let w = world();
    let mut img = RgbaImage::new(OVERLAY_W, OVERLAY_H);
    let base = OverlayInput {
        world: Some(&w),
        time: 0.0,
        hud: true,
        crosshair: true,
        hit: None,
        message: Some(MessageMark { text: text::LIFT_LOCKED, alpha: 1.0 }),
        wince: false,
        screen: None,
        frame_time_ms: None,
        tactics_log: None,
    };
    assert_eq!(draw_overlay(&mut img, &base).dim, 1.0);
    // The HUD rows are opaque, most of the view is see-through.
    for y in VIEW_H..H {
        for x in 0..W {
            assert_eq!(rgba(&img, x, y)[3], 255);
        }
    }
    let clear = (0..VIEW_H).flat_map(|y| (0..W).map(move |x| (x, y))).filter(|&(x, y)| rgba(&img, x, y)[3] == 0).count();
    assert!(clear as f64 > f64::from(W * VIEW_H) * 0.95);
    // A paused screen dims the view and darkens what the overlay drew there before it, not the HUD.
    let lit = img.clone();
    let u = ui(Screen::Paused, |_| {});
    let info = ScreenInfo::default();
    let out = draw_overlay(&mut img, &OverlayInput { screen: Some((&u, &info)), ..base });
    assert_eq!(out.dim, SCREEN_DIM as f32);
    assert_eq!(region(&img, 0, VIEW_H, W, H - VIEW_H), region(&lit, 0, VIEW_H, W, H - VIEW_H));
    let gap = wolfs_game::feedback::crosshair_gap(WeaponId::Pistol);
    let (a, b) = (rgba(&lit, 160 + gap, 80), rgba(&img, 160 + gap, 80));
    assert_eq!(b[3], a[3]);
    assert!(b[0] < a[0]);
    // The title covers everything and needs no dim.
    let t = ui(Screen::Title, |_| {});
    let out = draw_overlay(&mut img, &OverlayInput { world: None, screen: Some((&t, &info)), message: None, ..base });
    assert_eq!(out.dim, 1.0);
    assert!(img.data.chunks(4).all(|p| p[3] == 255));
    // Each call starts from a clear image.
    let out = draw_overlay(&mut img, &OverlayInput { world: None, hud: false, crosshair: false, message: None, ..base });
    assert_eq!(out.dim, 1.0);
    assert!(img.data.iter().all(|&v| v == 0));
}
