//! The in-game message line (port of `MessageTracker.draw` in `src/render/messages.ts`).

use wolfs_game::feedback::{MESSAGE_Y, MessageMark};
use wolfs_game::image::RgbaImage;
use wolfs_game::ui::font::SCREEN_W;

use crate::canvas::Rgb;
use crate::font::{draw_text, text_width};

/// Pale warm white, and a near-black shadow 1 px down and right.
const INK: Rgb = [224, 214, 198];
const SHADOW: Rgb = [12, 11, 10];

/// Draws the message centred at MESSAGE_Y with its 1 px shadow, at the mark's opacity.
pub fn draw_message(img: &mut RgbaImage, m: &MessageMark) {
    let x = (SCREEN_W - text_width(m.text, 1)).div_euclid(2);
    draw_text(img, x + 1, MESSAGE_Y + 1, m.text, SHADOW, 1, m.alpha);
    draw_text(img, x, MESSAGE_Y, m.text, INK, 1, m.alpha);
}
