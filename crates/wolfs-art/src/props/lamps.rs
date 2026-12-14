//! Lamp fixtures as billboards. The bulb sits at 37.5 % from the top, exactly at the light's height; its glass is
//! drawn brighter than 0.85, which the renderer turns into the lamp's own glow (on, flickering, broken or pulsing).

use super::ink::*;
use wolfs_game::image::RgbaImage;

/// The fixture frame in local units; drawn at `LAMP_SCALE` texels per unit (64 x 64).
const UNITS: f32 = 16.0;
const LAMP_SCALE: f32 = 4.0;
const BULB_Y: f32 = UNITS * 0.375;

pub fn draw(red: bool) -> RgbaImage {
    let mut ink = Ink::new(UNITS, UNITS, LAMP_SCALE);
    ink.line = 0.8;
    if red { alarm_lamp(&mut ink) } else { warm_lamp(&mut ink) }
    ink.to_image()
}

/// A bare bulb under a stepped enamel shade hanging from a short stem.
fn warm_lamp(ink: &mut Ink) {
    let lw = ink.line;
    let c = UNITS / 2.0;
    // Stem.
    ink.line(&[(c, 0.0), (c, BULB_Y - 4.0)], 1.6, INK);
    ink.line(&[(c - 0.2, 0.0), (c - 0.2, BULB_Y - 4.0)], 0.6, MID);
    // Bulb under the shade, with a socket band.
    let bulb = blob(&[(c, BULB_Y - 2.4), (c + 3.3, BULB_Y - 0.8), (c + 3.1, BULB_Y + 2.4), (c, BULB_Y + 4.2), (c - 3.1, BULB_Y + 2.4), (c - 3.3, BULB_Y - 0.8)]);
    ink.shape_with(&bulb, GLOW, lw * 0.8, |ink, m| {
        ink.line(&[(c - 0.8, BULB_Y - 0.4), (c - 0.4, BULB_Y + 2.0), (c + 0.5, BULB_Y - 0.1)], 0.4, PAPER + 0.08);
        let _ = m;
    });
    // Shade: a wide stepped cone, dark enamel outside, its rim catching light.
    let shade = soft(&[(c - 1.4, BULB_Y - 4.8), (c + 1.4, BULB_Y - 4.8), (c + 2.8, BULB_Y - 3.4), (c + 6.0, BULB_Y - 0.6), (c - 6.0, BULB_Y - 0.6), (c - 2.8, BULB_Y - 3.4)], 0.8);
    ink.shape_with(&shade, DARK, lw, |ink, m| {
        ink.line(&[(c - 3.2, BULB_Y - 3.0), (c + 3.2, BULB_Y - 3.0)], 0.4, INK);
        ink.curve_in((c - 5.6, BULB_Y - 0.9), (c - 3.6, BULB_Y - 2.2), (c - 1.6, BULB_Y - 4.0), 0.5, STEEL, m);
        ink.fill_in(&poly(&[(c - 7.0, BULB_Y - 1.1), (c + 7.0, BULB_Y - 1.1), (c + 7.0, BULB_Y), (c - 7.0, BULB_Y)]), MID, m);
    });
}

/// A caged glass dome on a round collar: the alarm lamp.
fn alarm_lamp(ink: &mut Ink) {
    let lw = ink.line;
    let c = UNITS / 2.0;
    let y = BULB_Y + 0.6;
    // Collar plate behind the dome.
    ink.shape_with(&oval(c, y + 3.6, 5.2, 1.6), DARK, lw * 0.8, |ink, m| ink.fill_in(&oval(c, y + 3.0, 4.6, 0.8), MID, m));
    // Glass dome.
    let dome = blob(&[(c - 4.4, y + 3.4), (c - 4.2, y - 0.6), (c - 2.4, y - 3.6), (c, y - 4.2), (c + 2.4, y - 3.6), (c + 4.2, y - 0.6), (c + 4.4, y + 3.4)]);
    ink.shape_with(&dome, GLOW, lw, |ink, m| {
        ink.curve_in((c - 2.8, y + 1.6), (c - 2.6, y - 2.2), (c - 0.6, y - 3.0), 0.7, PAPER + 0.08, m);
    });
    // Guard bars over the glass, and the ring that holds them.
    for k in [-0.55f32, 0.0, 0.55] {
        ink.curve((c + k * 4.6, y + 3.2), (c + k * 5.4, y - 1.6), (c, y - 4.4), 0.9, INK);
    }
    ink.curve((c - 4.4, y + 0.6), (c, y - 0.4), (c + 4.4, y + 0.6), 0.8, INK);
    ink.shape_with(&rrect(c - 4.9, y + 2.8, 9.8, 1.4, 0.6), SOOT, lw * 0.6, |_, _| {});
}
