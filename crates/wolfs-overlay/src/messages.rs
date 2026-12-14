//! The in-game message line: paper lettering with an ink rim, centred at MESSAGE_Y, fading with the mark.

use wolfs_game::feedback::{MESSAGE_Y, MessageMark};
use wolfs_game::ui::font::SCREEN_W;

use crate::lettering::{self, Style};
use crate::pen::Pen;
use crate::style::{INK, PAPER};

pub fn draw_message(pen: &mut Pen, m: &MessageMark) {
    let st = Style { shadow: (0.6, 0.6), ..Style::outlined(PAPER, INK) };
    pen.layer(m.alpha as f32, |pen| lettering::centred(pen, SCREEN_W as f32 / 2.0, MESSAGE_Y as f32, m.text, 1.0, &st));
}
