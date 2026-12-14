//! The lettering: every character of the UI has a letterform, text keeps the width the layout measured, unknown
//! characters leave a blank advance, and the strokes cover every cell of the 5x7 letterforms. (Replaces the
//! pixel-for-pixel font tests of the TS port: the font is now inked as brush strokes, not blocks.)

mod common;
use common::*;
use tiny_skia::Pixmap;
use wolfs_game::ui::font::{GLYPH_ADVANCE, text_width};
use wolfs_game::ui::text;
use wolfs_overlay::font::glyph;
use wolfs_overlay::lettering::{self, Style};
use wolfs_overlay::pen::{Ink, Pen};

fn pen() -> Pen {
    Pen::new(Pixmap::new(320 * S as u32, 184 * S as u32).unwrap(), S as f32)
}

fn ink_box(p: &Pen) -> Option<R> {
    let w = p.pix.width();
    let mut bx: Option<(u32, u32, u32, u32)> = None;
    for (i, px) in p.pix.pixels().iter().enumerate() {
        if px.alpha() > 0 {
            let (x, y) = (i as u32 % w, i as u32 / w);
            bx = Some(bx.map_or((x, y, x, y), |(a, b, c, d)| (a.min(x), b.min(y), c.max(x), d.max(y))));
        }
    }
    let k = S as f32;
    bx.map(|(a, b, c, d)| R(a as f32 / k, b as f32 / k, (c + 1) as f32 / k, (d + 1) as f32 / k))
}

const BLACK: Ink = Ink::rgb(0, 0, 0);

#[test]
fn has_a_letterform_for_every_character_in_the_ui_text_and_every_digit() {
    let mut all: Vec<&str> = vec![
        text::TITLE, text::NEW_GAME, text::CONTINUE, text::OPTIONS, text::PREVIEW, text::COMING_SOON, text::BACK,
        text::PAUSED, text::RESUME, text::QUIT, text::CLICK_TO_PLAY, text::DIED, text::LEVEL_COMPLETE, text::TIME,
        text::KILLS, text::SECRETS, text::PRESS_ANY_KEY, text::BRIGHTNESS, text::SENSITIVITY, text::VOLUME,
        text::TACTICAL_AI, text::OFF, text::ON, text::TACTICS_CHECKING, text::TACTICS_CONNECTED,
        text::TACTICS_NO_SERVER, text::TACTICS_DENIED, text::LIFT_LOCKED, text::LOCKED_BRASS, text::LOCKED_IRON,
        "0123456789:/.%",
    ];
    all.extend(text::INTRO);
    for s in all {
        for ch in s.chars().filter(|c| *c != ' ') {
            assert!(glyph(ch).is_some() && lettering::glyph_path(ch).is_some(), "no letterform for {ch:?} in {s:?}");
        }
    }
}

#[test]
fn text_stays_inside_the_width_the_layout_measured() {
    for s in [text::NEW_GAME, text::TACTICS_DENIED, "WOLFSSCHANZE", "0123456789", "Dąb"] {
        for scale in [1.0, 2.0, 3.0] {
            let mut p = pen();
            lettering::draw(&mut p, 10.0, 20.0, s, scale, &Style::body(BLACK));
            let b = ink_box(&p).unwrap();
            let w = text_width(s, scale as i32) as f32;
            let m = 0.5 * scale;
            assert!(b.0 >= 10.0 - m && b.2 <= 10.0 + w + m, "{s} at {scale}: {b:?} vs width {w}");
            assert!(b.1 >= 20.0 - m && b.3 <= 20.0 + 8.0 * scale + m, "{s} at {scale}: {b:?}");
        }
    }
    assert_eq!(text_width("abc", 1), 3 * GLYPH_ADVANCE - 1);
    assert_eq!(lettering::text_w("abc", 2.0), ((3 * GLYPH_ADVANCE - 1) * 2) as f32);
}

#[test]
fn space_and_unknown_characters_leave_a_blank_advance() {
    let draw = |s: &str| {
        let mut p = pen();
        lettering::draw(&mut p, 0.0, 0.0, s, 1.0, &Style::body(BLACK));
        p.pix.data().to_vec()
    };
    assert_eq!(draw("A€B"), draw("A B"));
    assert_eq!(draw(" "), draw(""));
}

#[test]
fn every_inked_cell_of_a_letterform_is_covered_by_its_strokes() {
    for code in 33u32..=126 {
        let ch = char::from_u32(code).unwrap();
        let rows = glyph(ch).unwrap();
        let mut p = pen();
        lettering::draw(&mut p, 0.0, 0.0, &ch.to_string(), 4.0, &Style::body(BLACK));
        for (y, &bits) in rows.iter().enumerate() {
            for x in 0..5 {
                if bits & (0x10 >> x) == 0 {
                    continue;
                }
                let (tx, ty) = (((x as f32 + 0.5) * 4.0 * S as f32) as u32, ((y as f32 + 0.5) * 4.0 * S as f32) as u32);
                assert!(p.pix.pixel(tx, ty).unwrap().alpha() > 0, "{ch:?}: cell ({x}, {y}) not inked");
            }
        }
    }
}

#[test]
fn a_ogonek_differs_from_a_and_reaches_into_the_descender_row() {
    let draw = |s: &str| {
        let mut p = pen();
        lettering::draw(&mut p, 0.0, 0.0, s, 2.0, &Style::body(BLACK));
        p
    };
    let (a, o) = (draw("a"), draw("ą"));
    assert_ne!(a.pix.data(), o.pix.data());
    assert!(ink_box(&o).unwrap().3 > 7.0 * 2.0 + 0.5, "the ogonek hangs below the baseline");
    assert!(ink_box(&a).unwrap().3 <= 7.0 * 2.0 + 0.5);
}

#[test]
fn a_rim_and_a_shadow_add_ink_round_the_letters_and_opacity_scales_them() {
    let draw = |st: &Style| {
        let mut p = pen();
        lettering::draw(&mut p, 20.0, 20.0, "Hello", 1.0, st);
        p
    };
    let plain = draw(&Style::body(Ink::rgb(255, 255, 255)));
    let rimmed = draw(&Style::outlined(Ink::rgb(255, 255, 255), BLACK));
    let count = |p: &Pen| p.pix.pixels().iter().filter(|q| q.alpha() > 0).count();
    assert!(count(&rimmed) > count(&plain) * 3 / 2);
    let faint = draw(&Style::body(Ink::rgb(255, 255, 255).alpha(0.4)));
    let max_a = |p: &Pen| p.pix.pixels().iter().map(|q| q.alpha()).max().unwrap();
    assert_eq!(max_a(&plain), 255);
    assert!(max_a(&faint) <= 103);
}
