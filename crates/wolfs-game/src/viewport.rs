//! Canvas size for the window (port of `src/platform/viewport.ts`).

use crate::ui::font::{SCREEN_H, SCREEN_W};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub css_w: f64,
    pub css_h: f64,
    pub scale: f64,
}

/// Largest 320:184 canvas that fits the window: an integer number of device pixels per game pixel when that is at
/// least 2, a fractional scale below that.
pub fn compute_viewport(win_w: f64, win_h: f64, dpr: f64) -> Viewport {
    let ratio = if dpr > 0.0 { dpr } else { 1.0 };
    let fit = ((win_w * ratio) / f64::from(SCREEN_W)).min((win_h * ratio) / f64::from(SCREEN_H));
    let whole = fit.floor();
    let scale = if whole >= 2.0 { whole } else { fit.max(0.0) };
    Viewport { css_w: (f64::from(SCREEN_W) * scale) / ratio, css_h: (f64::from(SCREEN_H) * scale) / ratio, scale }
}
