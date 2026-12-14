//! The metrics of the 5x7 pixel font that menu layout depends on (from `src/render/font.ts`), in the 320x184
//! framebuffer the layout is designed in.

/// Framebuffer the menus are laid out in.
pub const SCREEN_W: i32 = 320;
pub const SCREEN_H: i32 = 184;
pub const VIEW_H: i32 = 160;
pub const HUD_H: i32 = 24;

pub const GLYPH_W: i32 = 5;
/// From cap height to baseline; g j p q y and the comma hang one row below.
pub const GLYPH_H: i32 = 7;
/// Horizontal step per character: the glyph plus 1 px letter spacing.
pub const GLYPH_ADVANCE: i32 = GLYPH_W + 1;

/// Width in pixels of `s` drawn at `scale` (every character advances the same, unknown ones too).
pub fn text_width(s: &str, scale: i32) -> i32 {
    let n = s.chars().count() as i32;
    if n == 0 { 0 } else { (n * GLYPH_ADVANCE - 1) * scale }
}
