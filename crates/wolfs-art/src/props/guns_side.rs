//! The lmg (after the MP 44) and hmg (after the MG 42) drawn side on, for their pickups lying on the floor. Each is
//! drawn along a "rail": `s` runs along the barrel's top line, `v` down from it.

use super::ink::*;
use tiny_skia::Path;

const WOOD: f32 = MID + 0.05;
const WOOD_DARK: f32 = DARK + 0.02;
const METAL: f32 = DARK;
const METAL_HI: f32 = STEEL;

/// Gun space: `s` runs from the crosshair back along the barrel, `v` down from the barrel's top line.
#[derive(Clone, Copy)]
struct Rail {
    o: Pt,
    d: Pt,
    n: Pt,
    /// s at which heights reach full size.
    len: f32,
    /// Share of the height lost at the crosshair.
    taper: f32,
    /// Recoil: the gun slides back by this much along the rail.
    back: f32,
    /// Overall height multiplier (chunkier cartoon guns).
    vk: f32,
}

impl Rail {
    fn new(dir: Pt, len: f32, taper: f32, back: f32, lift_deg: f32) -> Self {
        let l = (dir.0 * dir.0 + dir.1 * dir.1).sqrt();
        let (mut dx, mut dy) = (dir.0 / l, dir.1 / l);
        // Muzzle climb: turn the barrel up (counter-clockwise on screen) about the crosshair.
        let a = -lift_deg.to_radians();
        let (c, s) = (a.cos(), a.sin());
        (dx, dy) = (dx * c - dy * s, dx * s + dy * c);
        Rail { o: (0.0, 0.0), d: (dx, dy), n: (-dy, dx), len, taper, back, vk: 1.0 }
    }

    fn k(&self, s: f32) -> f32 {
        1.0 - self.taper * (1.0 - (s / self.len).clamp(0.0, 1.0))
    }

    fn p(&self, s: f32, v: f32) -> Pt {
        let k = self.k(s) * self.vk;
        let s2 = s + self.back;
        (self.o.0 + self.d.0 * s2 + self.n.0 * v * k, self.o.1 + self.d.1 * s2 + self.n.1 * v * k)
    }

    fn pts(&self, sv: &[Pt]) -> Vec<Pt> {
        sv.iter().map(|&(s, v)| self.p(s, v)).collect()
    }

    fn soft(&self, sv: &[Pt], r: f32) -> Path {
        soft(&self.pts(sv), r)
    }

    fn line(&self, ink: &mut Ink, sv: &[Pt], w: f32, g: f32) {
        ink.line(&self.pts(sv), w, g);
    }
}

/// The lmg alone along a rail (also lying as a pickup).
fn lmg_gun(ink: &mut Ink, r: &Rail) {
    let r = *r;
    let lw = ink.line;
    // Stock (wood) behind everything else.
    let stock = r.soft(&[(60.0, 0.5), (80.0, 1.5), (81.5, 11.5), (76.0, 11.0), (62.0, 7.0)], 2.2);
    ink.shape_with(&stock, WOOD, lw, |ink, m| {
        for (a, b, c) in [((63.0, 2.4), (70.0, 3.0), (79.0, 3.3)), ((64.0, 5.0), (71.0, 6.3), (79.5, 8.0))] {
            ink.curve_in(r.p(a.0, a.1), r.p(b.0, b.1), r.p(c.0, c.1), 0.45, WOOD_DARK, m);
        }
        ink.fill_in(&r.soft(&[(78.0, 0.0), (83.0, 0.0), (83.0, 13.0), (78.5, 13.0)], 0.5), DARK, m);
        let a = r.p(64.0, 1.4);
        let b = r.p(78.0, 2.2);
        ink.curve_in(a, ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0 - 0.3), b, 0.55, PALE, m);
    });
    // Magazine: hangs under the receiver, curving forward.
    let mag = r.soft(&[(42.0, 6.0), (49.0, 6.0), (47.5, 13.0), (44.0, 19.5), (38.0, 18.0), (40.5, 11.5)], 1.6);
    ink.shape_with(&mag, METAL, lw, |ink, m| {
        for v in [9.0f32, 12.0, 15.0] {
            r.line(ink, &[(41.0 - (v - 9.0) * 0.35, v), (47.0 - (v - 9.0) * 0.45, v)], 0.4, SOOT);
        }
        let a = r.p(42.5, 7.5);
        let b = r.p(39.0, 16.5);
        ink.curve_in(a, r.p(42.0, 12.5), b, 0.5, METAL_HI, m);
    });
    // Pistol grip, raked back.
    let grip = r.soft(&[(54.0, 5.5), (60.0, 5.5), (64.0, 15.0), (57.5, 15.5)], 1.6);
    ink.shape_with(&grip, WOOD_DARK, lw, |_, _| {});
    // Receiver with the rear sight block.
    let recv = r.soft(&[(36.0, -0.6), (61.0, -0.6), (62.0, 6.6), (35.0, 6.6)], 1.2);
    ink.shape_with(&recv, METAL, lw, |ink, m| {
        ink.fill_in(&r.soft(&[(35.0, -0.6), (62.0, -0.6), (62.0, 1.3), (35.0, 1.3)], 0.3), METAL_HI, m);
        ink.fill_in(&r.soft(&[(35.0, 4.8), (62.0, 4.8), (62.0, 7.0), (35.0, 7.0)], 0.3), SOOT, m);
        // Ejection port and the cocking handle.
        ink.fill_in(&r.soft(&[(44.0, 1.5), (51.0, 1.5), (51.0, 3.5), (44.0, 3.5)], 0.4), INK, m);
        r.line(ink, &[(55.0, 3.2), (58.5, 3.2)], 0.5, INK);
    });
    ink.shape_with(&r.soft(&[(39.5, -2.6), (44.0, -2.6), (44.5, -0.4), (39.0, -0.4)], 0.6), METAL, lw * 0.75, |_, _| {});
    // Trigger guard.
    ink.shape_with(&r.soft(&[(49.0, 6.0), (55.0, 6.0), (54.5, 9.5), (50.0, 9.0)], 1.4), METAL, lw * 0.75, |ink, m| {
        ink.fill_in(&r.soft(&[(50.3, 6.8), (53.8, 6.8), (53.5, 8.4), (50.7, 8.2)], 0.6), INK, m);
    });
    // Handguard with vent holes, gas tube on top.
    let hand = r.soft(&[(19.0, -0.4), (36.5, -0.4), (36.5, 5.8), (19.0, 5.0)], 1.5);
    ink.shape_with(&hand, METAL + 0.03, lw, |ink, m| {
        ink.fill_in(&r.soft(&[(18.0, -0.4), (37.0, -0.4), (37.0, 1.0), (18.0, 1.0)], 0.3), METAL_HI, m);
        for s in [22.0f32, 26.0, 30.0] {
            let c = r.p(s, 3.0);
            ink.fill_in(&oval(c.0, c.1, 1.0, 0.75), INK, m);
        }
    });
    // Barrel and hooded front sight.
    let barrel = r.soft(&[(10.0, 0.0), (19.5, 0.0), (19.5, 2.6), (10.0, 2.6)], 0.6);
    ink.shape_with(&barrel, METAL, lw * 0.85, |ink, m| {
        ink.fill_in(&r.soft(&[(10.0, 0.0), (19.5, 0.0), (19.5, 0.8), (10.0, 0.8)], 0.2), METAL_HI, m);
    });
    ink.shape_with(&r.soft(&[(11.0, -2.4), (14.6, -2.4), (14.8, 0.4), (10.8, 0.4)], 0.9), METAL, lw * 0.7, |_, _| {});
    ink.shape_with(&r.soft(&[(9.4, -0.2), (11.0, -0.2), (11.0, 2.9), (9.4, 2.9)], 0.4), SOOT, lw * 0.6, |_, _| {});
}

/// The hmg alone along a rail (also lying as a pickup).
fn hmg_gun(ink: &mut Ink, r: &Rail, belt_rounds: usize) {
    let r = *r;
    let lw = ink.line;
    // Black stock, no wood.
    let stock = r.soft(&[(62.0, 0.0), (82.0, 1.0), (83.0, 10.0), (78.0, 10.5), (63.0, 6.5)], 2.0);
    ink.shape_with(&stock, SOOT + 0.04, lw, |ink, m| {
        let a = r.p(64.0, 1.2);
        let b = r.p(80.0, 2.0);
        ink.curve_in(a, ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0 - 0.3), b, 0.55, STEEL, m);
        r.line(ink, &[(79.5, 0.8), (80.5, 10.0)], 0.45, INK);
    });
    // Grip.
    let grip = r.soft(&[(55.0, 5.5), (61.0, 5.5), (65.0, 15.0), (58.5, 15.5)], 1.6);
    ink.shape_with(&grip, SOOT, lw, |_, _| {});
    // Receiver with the raised feed cover.
    let recv = r.soft(&[(40.0, -1.0), (63.0, -1.0), (64.0, 6.4), (39.0, 6.4)], 1.0);
    ink.shape_with(&recv, METAL, lw, |ink, m| {
        ink.fill_in(&r.soft(&[(39.0, 4.6), (64.0, 4.6), (64.0, 7.0), (39.0, 7.0)], 0.3), SOOT, m);
        r.line(ink, &[(41.0, 2.4), (62.0, 2.4)], 0.4, SOOT);
    });
    let cover = r.soft(&[(43.0, -3.4), (57.0, -3.0), (57.5, -0.6), (42.5, -0.6)], 1.0);
    ink.shape_with(&cover, METAL + 0.05, lw * 0.85, |ink, m| {
        let a = r.p(44.0, -2.6);
        let b = r.p(56.0, -2.3);
        ink.line(&[a, b], 0.55, METAL_HI);
        let _ = m;
    });
    // Trigger guard.
    ink.shape_with(&r.soft(&[(50.0, 6.0), (56.0, 6.0), (55.5, 9.5), (51.0, 9.0)], 1.4), METAL, lw * 0.75, |ink, m| {
        ink.fill_in(&r.soft(&[(51.3, 6.8), (54.8, 6.8), (54.5, 8.4), (51.7, 8.2)], 0.6), INK, m);
    });
    // Folded bipod under the jacket.
    r.line(ink, &[(18.0, 5.3), (35.0, 6.0)], 1.5, INK);
    r.line(ink, &[(18.0, 5.3), (35.0, 6.0)], 0.7, METAL);
    // Jacket with oval slots and a round hole.
    let jacket = r.soft(&[(14.5, -0.6), (40.5, -0.6), (40.5, 5.2), (14.5, 4.8)], 1.3);
    ink.shape_with(&jacket, METAL + 0.05, lw, |ink, m| {
        ink.fill_in(&r.soft(&[(14.0, -0.6), (41.0, -0.6), (41.0, 0.9), (14.0, 0.9)], 0.3), METAL_HI, m);
        ink.fill_in(&r.soft(&[(14.0, 3.6), (41.0, 3.6), (41.0, 5.6), (14.0, 5.6)], 0.3), SOOT + 0.06, m);
        for i in 0..6 {
            let c = r.p(17.5 + i as f32 * 3.6, 2.3);
            ink.fill_in(&oval(c.0, c.1, 1.15, 0.85), INK, m);
            ink.fill_in(&oval(c.0 - 0.3, c.1 - 0.25, 0.5, 0.3), SOOT + 0.1, m);
        }
        let c = r.p(38.0, 2.2);
        ink.fill_in(&circle(c.0, c.1, 0.8), INK, m);
    });
    // Sight post at the front of the jacket.
    ink.shape_with(&r.soft(&[(15.5, -3.2), (17.2, -3.2), (17.4, -0.4), (15.3, -0.4)], 0.5), METAL, lw * 0.65, |_, _| {});
    // Ringed booster and cone.
    let cone = r.soft(&[(9.0, -0.9), (14.8, -0.3), (14.8, 4.6), (9.0, 5.2)], 1.0);
    ink.shape_with(&cone, METAL, lw * 0.9, |ink, m| {
        for s in [11.0f32, 13.0] {
            r.line(ink, &[(s, -0.6), (s, 5.0)], 0.4, SOOT);
        }
        ink.fill_in(&r.soft(&[(9.0, -0.9), (14.8, -0.3), (14.8, 0.6), (9.0, 0.3)], 0.2), METAL_HI, m);
    });
    // Brass belt: separate rounds hanging on the near side from the feed tray, curving down out of the frame.
    let mut belt = Vec::new();
    for i in 0..belt_rounds {
        let t = i as f32;
        belt.push((45.5 - t * 0.9 + t * t * 0.08, 7.2 + t * 2.0));
    }
    for (i, &(s, v)) in belt.iter().enumerate() {
        // Link under, then the brass case, bullet tip forward.
        let link = r.soft(&[(s - 1.2, v - 1.0), (s + 2.8, v - 1.0), (s + 2.8, v + 1.0), (s - 1.2, v + 1.0)], 0.5);
        ink.fill(&link, SOOT);
        ink.stroke(&link, 0.45, INK);
        let case = capsule(r.p(s + 2.0, v), r.p(s - 1.4, v), 0.95 * r.k(s) * r.vk);
        ink.shape_with(&case, PALE, 0.55, |ink, m| {
            let a = r.p(s + 1.6, v - 0.45);
            let b = r.p(s - 1.0, v - 0.45);
            ink.line(&[a, b], 0.35, PAPER);
            let _ = m;
        });
        let tip = capsule(r.p(s - 1.6, v), r.p(s - 3.0, v), 0.62 * r.k(s) * r.vk);
        ink.fill(&tip, LIGHT - 0.1);
        ink.stroke(&tip, 0.4, INK);
        if i % 3 == 0 {
            let c = r.p(s + 0.5, v - 0.3);
            ink.dot(c.0, c.1, 0.3, GLOW * 0.95);
        }
    }
}

/// A long gun lying on the floor, side on, muzzle to the left: the lmg (`hmg` false) or the hmg in a frame of
/// `w` x `h` sprite pixels at `scale` texels per pixel.
pub fn lying_gun(hmg: bool, w: f32, h: f32, scale: f32) -> wolfs_game::image::RgbaImage {
    let mut ink = Ink::new(w, h, scale);
    // The gun is drawn at its first-person size and shrunk to fit: s from ~5 (hmg cone) or 9 to ~84, v -3.4 .. ~18.
    let (s0, s1, v0, v1) = if hmg { (8.5, 83.5, -3.6, 15.5) } else { (9.0, 82.0, -2.8, 20.0) };
    let k = ((w - 1.0) / (s1 - s0)).min((h - 0.8) / (v1 - v0));
    ink.line = 1.05 / k * 0.75;
    ink.place_scaled((0.5 + (w - 1.0 - (s1 - s0) * k) / 2.0, h - 0.4 - v1 * k), 0.0, k);
    let mut r = Rail::new((1.0, 0.0), 80.0, 0.0, -s0, 0.0);
    r.o = (0.0, 0.0);
    if hmg {
        hmg_gun(&mut ink, &r, 3);
    } else {
        lmg_gun(&mut ink, &r);
    }
    ink.unplace();
    ink.to_image()
}

