//! The overlay's inks: the paper white and ink black of the 3D view's film look, and a few greys between. No colour
//! anywhere, like the view under it.

use crate::pen::Ink;

/// Ink black, as the view's outlines.
pub const INK: Ink = Ink::rgb(16, 14, 12);
/// Paper white, as the view's highlights.
pub const PAPER: Ink = Ink::rgb(240, 233, 216);
/// Paper in shadow: card backgrounds, aged paper.
pub const PAPER_DIM: Ink = Ink::rgb(214, 205, 186);
pub const GREY_LIGHT: Ink = Ink::rgb(176, 168, 152);
pub const GREY: Ink = Ink::rgb(124, 118, 106);
pub const GREY_DARK: Ink = Ink::rgb(78, 73, 66);
/// The HUD bar: charcoal, a shade above ink.
pub const BAR: Ink = Ink::rgb(30, 28, 25);
/// A slot or shape that is not there (missing weapon, key not owned): just visible on the bar.
pub const GHOST: Ink = Ink::rgb(56, 52, 47);
