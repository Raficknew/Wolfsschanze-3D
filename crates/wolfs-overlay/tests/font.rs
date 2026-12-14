//! Port of tests/render/font.test.ts and fontOgonek.test.ts.

mod common;
use common::*;
use wolfs_game::image::RgbaImage;
use wolfs_game::ui::text;
use wolfs_overlay::font::{GLYPH_ADVANCE, GLYPH_H, GLYPH_W, draw_text, text_width};

const BG: [u8; 3] = [0x78, 0x56, 0x34];
const INK: [u8; 3] = [0xcc, 0xdd, 0xee];

/// Indices of the pixels `s` changes, drawn at (x, y).
fn inked(s: &str, x: i32, y: i32) -> Vec<i32> {
    let mut img = filled(BG);
    draw_text(&mut img, x, y, s, INK, 1, 1.0);
    let mut out = Vec::new();
    for py in 0..H {
        for px in 0..W {
            if rgb(&img, px, py) != BG {
                out.push(py * W + px);
            }
        }
    }
    out
}

#[test]
fn has_a_glyph_for_every_character_in_the_ui_text_and_every_digit() {
    let mut all = String::from("0123456789");
    for s in [
        text::TITLE, text::NEW_GAME, text::CONTINUE, text::OPTIONS, text::PREVIEW, text::COMING_SOON, text::BACK,
        text::PAUSED, text::RESUME, text::QUIT, text::CLICK_TO_PLAY, text::DIED, text::LEVEL_COMPLETE, text::TIME,
        text::KILLS, text::SECRETS, text::PRESS_ANY_KEY, text::BRIGHTNESS, text::SENSITIVITY, text::VOLUME,
        text::TACTICAL_AI, text::OFF, text::ON, text::TACTICS_CHECKING, text::TACTICS_CONNECTED, text::TACTICS_NO_SERVER,
        text::TACTICS_DENIED, text::LIFT_LOCKED, text::LOCKED_BRASS, text::LOCKED_IRON, text::DEV_ALL_WEAPONS,
        text::DEV_GOD_ON, text::DEV_GOD_OFF, text::DEV_MS,
    ] {
        all.push_str(s);
    }
    for p in text::INTRO {
        all.push_str(p);
    }
    for ch in all.chars().filter(|&c| c != ' ') {
        assert!(!inked(&ch.to_string(), 10, 10).is_empty(), "glyph for {ch:?}");
    }
}

#[test]
fn covers_printable_ascii_distinct_glyphs_inside_their_cell() {
    let mut seen = std::collections::HashSet::new();
    for code in 33u8..=126 {
        let px = inked(&(code as char).to_string(), 10, 10);
        assert!(!px.is_empty());
        for i in &px {
            let (x, y) = (i % W - 10, i / W - 10);
            assert!((0..GLYPH_W).contains(&x) && (0..=GLYPH_H).contains(&y));
        }
        seen.insert(px);
    }
    assert_eq!(seen.len(), 93, "zero and capital O share the plain oval");
}

#[test]
fn draws_space_and_unknown_characters_as_a_blank_advance() {
    assert!(inked(" ", 10, 10).is_empty());
    assert!(inked("é", 10, 10).is_empty());
    let a = inked("A", 10 + GLYPH_ADVANCE, 10);
    assert_eq!(inked("éA", 10, 10), a);
    assert_eq!(inked(" A", 10, 10), a);
}

#[test]
fn text_width_is_6_px_per_character_less_the_trailing_gap() {
    assert_eq!(GLYPH_ADVANCE, 6);
    assert_eq!(text_width("", 1), 0);
    assert_eq!(text_width("A", 1), 5);
    assert_eq!(text_width("AB", 1), 11);
    assert_eq!(text_width(text::LOCKED_BRASS, 1), text::LOCKED_BRASS.len() as i32 * 6 - 1);
}

#[test]
fn writes_the_colour_as_given_and_clips_at_every_edge() {
    let mut img = filled(BG);
    draw_text(&mut img, 10, 10, "H", INK, 1, 1.0);
    assert_eq!(rgba(&img, 10, 10), [INK[0], INK[1], INK[2], 255]);
    draw_text(&mut img, -1000, -1000, "MW#@", INK, 1, 1.0);
    draw_text(&mut img, 5000, 5000, "MW#@", INK, 1, 1.0);
    let left = inked("MW#@", -3, 5);
    assert!(!left.is_empty());
    assert!(left.iter().all(|i| i % W < 4 * GLYPH_ADVANCE));
    let right = inked("MW#@", W - 2, 5);
    assert!(!right.is_empty());
    assert!(right.iter().all(|i| i % W >= W - 2));
    assert!(inked("MW", 5, H - 3).iter().all(|i| i / W >= H - 3));
    assert!(inked("MW", 5, -4).iter().all(|i| i / W < 4));
}

#[test]
fn a_ogonek_differs_from_a_and_hangs_in_the_descender_row() {
    let a = inked("a", 10, 10);
    let og = inked("ą", 10, 10);
    assert!(og.len() > a.len());
    assert!(a.iter().all(|i| og.contains(i)));
    for i in &og {
        let (x, y) = (i % W - 10, i / W - 10);
        assert!((0..GLYPH_W).contains(&x) && (0..=GLYPH_H).contains(&y));
    }
    assert!(og.iter().any(|i| i / W - 10 == GLYPH_H));
    assert_eq!(inked("Dąb", 10, 10).len(), inked("D", 10, 10).len() + og.len() + inked("b", 10, 10).len());
}

#[test]
fn blends_at_alpha_over_opaque_and_leaves_straight_alpha_over_transparent() {
    let mut img = filled([100, 100, 100]);
    draw_text(&mut img, 10, 10, "H", [200, 0, 50], 1, 0.5);
    assert_eq!(rgba(&img, 10, 10), [150, 50, 75, 255]);
    let mut clear = RgbaImage::new(320, 184);
    draw_text(&mut clear, 10, 10, "H", [200, 0, 50], 1, 0.5);
    assert_eq!(clear.get(10, 10), [200, 0, 50, 128]);
}
