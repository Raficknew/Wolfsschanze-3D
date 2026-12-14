//! Lettering drawn in ink. The letterforms come from the 5x7 glyphs of `font` (so every string keeps the width the
//! menu layout was measured with, `text_width`), but are inked as round-ended brush strokes joining neighbouring
//! glyph cells, not as square pixels: a rounded, hand-lettered monoline. Display titles get a fat stroke, an ink
//! outline, a drop shadow and a slight rubber-hose bounce from letter to letter.

use tiny_skia::{Path, PathBuilder, Transform};

use crate::font::{GLYPH_ADVANCE, glyph};
use crate::pen::{Ink, Pen};

type Cell = (i32, i32);

/// The links between a glyph's inked cells: orthogonal neighbours, and diagonal ones where no orthogonal path
/// already joins the two cells.
fn glyph_links(rows: &[u8]) -> (Vec<Cell>, Vec<(Cell, Cell)>) {
    let on = |x: i32, y: i32| -> bool {
        (0..5).contains(&x) && y >= 0 && (y as usize) < rows.len() && rows[y as usize] & (0x10 >> x) != 0
    };
    let mut cells = Vec::new();
    let mut links = Vec::new();
    for y in 0..rows.len() as i32 {
        for x in 0..5 {
            if !on(x, y) {
                continue;
            }
            cells.push((x, y));
            if on(x + 1, y) {
                links.push(((x, y), (x + 1, y)));
            }
            if on(x, y + 1) {
                links.push(((x, y), (x, y + 1)));
            }
            if on(x + 1, y + 1) && !on(x + 1, y) && !on(x, y + 1) {
                links.push(((x, y), (x + 1, y + 1)));
            }
            if on(x - 1, y + 1) && !on(x - 1, y) && !on(x, y + 1) {
                links.push(((x, y), (x - 1, y + 1)));
            }
        }
    }
    (cells, links)
}

/// Splits the links into chains of cells: each chain runs between cells that are not simple pass-throughs (ends and
/// forks), or round a loop. Chains are drawn as smooth curves, so corners come out as brush turns.
fn chains(cells: &[Cell], links: &[(Cell, Cell)]) -> Vec<(Vec<Cell>, bool)> {
    let degree = |c: Cell| links.iter().filter(|(a, b)| *a == c || *b == c).count();
    let mut used = vec![false; links.len()];
    let mut out = Vec::new();
    let walk = |start: Cell, first: usize, used: &mut Vec<bool>| -> (Vec<Cell>, bool) {
        let mut chain = vec![start];
        let mut cur = start;
        let mut li = first;
        loop {
            used[li] = true;
            let (a, b) = links[li];
            let next = if a == cur { b } else { a };
            chain.push(next);
            if next == start {
                return (chain, true);
            }
            if degree(next) != 2 {
                return (chain, false);
            }
            let Some(n) = (0..links.len()).find(|&i| !used[i] && (links[i].0 == next || links[i].1 == next)) else {
                return (chain, false);
            };
            cur = next;
            li = n;
        }
    };
    // Open chains from ends and forks first, then whatever loops remain.
    for &c in cells {
        if degree(c) == 2 {
            continue;
        }
        while let Some(i) = (0..links.len()).find(|&i| !used[i] && (links[i].0 == c || links[i].1 == c)) {
            out.push(walk(c, i, &mut used));
        }
    }
    while let Some(i) = used.iter().position(|u| !u) {
        out.push(walk(links[i].0, i, &mut used));
    }
    for &c in cells {
        if degree(c) == 0 {
            out.push((vec![c], false));
        }
    }
    out
}

/// The centre lines of a glyph's strokes in glyph cells (one unit per cell, origin at the cell grid's top-left), or
/// None for space and characters without a glyph.
pub fn glyph_path(ch: char) -> Option<Path> {
    let rows = glyph(ch)?;
    let (cells, links) = glyph_links(rows);
    let c = |p: Cell| (p.0 as f32 + 0.5, p.1 as f32 + 0.5);
    let mut b = PathBuilder::new();
    for (chain, closed) in chains(&cells, &links) {
        let pts: Vec<(f32, f32)> = chain.iter().map(|&p| c(p)).collect();
        if pts.len() == 1 {
            // A lone cell (a dot, the foot of "!"): a tiny segment the round caps make into a dot.
            b.move_to(pts[0].0, pts[0].1);
            b.line_to(pts[0].0 + 0.02, pts[0].1);
            continue;
        }
        smooth_into(&mut b, &pts, closed);
    }
    b.finish()
}

/// Appends a curve through `pts` (Catmull-Rom with a light tension, so straight runs stay straight and corners turn
/// in about half a cell).
fn smooth_into(b: &mut PathBuilder, pts: &[(f32, f32)], closed: bool) {
    let n = if closed { pts.len() - 1 } else { pts.len() };
    let get = |i: isize| -> (f32, f32) {
        if closed {
            pts[i.rem_euclid(n as isize) as usize]
        } else {
            pts[i.clamp(0, n as isize - 1) as usize]
        }
    };
    const K: f32 = 1.0 / 7.0;
    b.move_to(pts[0].0, pts[0].1);
    let segs = if closed { n } else { n - 1 };
    for i in 0..segs as isize {
        let (p0, p1, p2, p3) = (get(i - 1), get(i), get(i + 1), get(i + 2));
        let c1 = (p1.0 + (p2.0 - p0.0) * K, p1.1 + (p2.1 - p0.1) * K);
        let c2 = (p2.0 - (p3.0 - p1.0) * K, p2.1 - (p3.1 - p1.1) * K);
        b.cubic_to(c1.0, c1.1, c2.0, c2.1, p2.0, p2.1);
    }
    if closed {
        b.close();
    }
}

/// How a run of text is inked.
#[derive(Clone, Copy, Debug)]
pub struct Style {
    pub fill: Ink,
    /// Stroke width of the letter body, in glyph cells.
    pub weight: f32,
    /// Ink rim around each letter (width in glyph cells, 0 for none).
    pub rim: f32,
    pub rim_ink: Ink,
    /// Drop shadow offset in logical units (0, 0 for none), drawn in `rim_ink`.
    pub shadow: (f32, f32),
    /// Rubber-hose bounce: per-letter lift and tilt, 0 for straight type.
    pub bounce: f32,
    /// A thin highlight line inside each stroke (display titles), or None.
    pub inline: Option<Ink>,
}

impl Style {
    /// Plain body lettering in `fill`, no rim.
    pub const fn body(fill: Ink) -> Self {
        Self { fill, weight: 0.78, rim: 0.0, rim_ink: Ink::rgb(0, 0, 0), shadow: (0.0, 0.0), bounce: 0.0, inline: None }
    }

    /// Body lettering with an ink rim, readable over the 3D view.
    pub const fn outlined(fill: Ink, rim_ink: Ink) -> Self {
        Self { fill, weight: 0.78, rim: 0.42, rim_ink, shadow: (0.0, 0.0), bounce: 0.0, inline: None }
    }
}

/// One letter's transform: cell units scaled to `scale` logical units, placed at its cell, with the bounce.
fn letter_xf(x: f32, y: f32, n: usize, scale: f32, bounce: f32) -> Transform {
    let k = n as f32;
    let lift = bounce * scale * 0.55 * (k * 1.7).sin();
    let tilt = bounce * 4.0 * (k * 2.3 + 0.6).sin();
    let gx = x + k * GLYPH_ADVANCE as f32 * scale;
    Transform::from_scale(scale, scale)
        .post_rotate_at(tilt, 2.5 * scale, 3.5 * scale)
        .post_translate(gx, y + lift)
}

/// Draws `s` with the top-left of its first glyph cell at (x, y), `scale` logical units per glyph cell.
pub fn draw(pen: &mut Pen, x: f32, y: f32, s: &str, scale: f32, st: &Style) {
    let letters: Vec<(Path, Transform)> = s
        .chars()
        .enumerate()
        .filter_map(|(n, ch)| glyph_path(ch).map(|p| (p, letter_xf(x, y, n, scale, st.bounce))))
        .collect();
    let base = pen.xf;
    let pass = |pen: &mut Pen, dx: f32, dy: f32, w: f32, ink: Ink| {
        for (p, xf) in &letters {
            pen.xf = xf.post_translate(dx, dy).post_concat(base);
            pen.stroke(p, w, ink);
        }
    };
    if st.shadow != (0.0, 0.0) {
        pass(pen, st.shadow.0, st.shadow.1, st.weight + st.rim * 2.0, st.rim_ink);
    }
    if st.rim > 0.0 {
        pass(pen, 0.0, 0.0, st.weight + st.rim * 2.0, st.rim_ink);
    }
    pass(pen, 0.0, 0.0, st.weight, st.fill);
    if let Some(hi) = st.inline {
        pass(pen, -0.12 * scale.min(1.0), -0.12 * scale.min(1.0), st.weight * 0.28, hi);
    }
    pen.xf = base;
}

/// `s` centred on `cx`.
pub fn centred(pen: &mut Pen, cx: f32, y: f32, s: &str, scale: f32, st: &Style) {
    let w = text_w(s, scale);
    draw(pen, cx - w / 2.0, y, s, scale, st);
}

/// Width of `s` in logical units at `scale` (the layout's `text_width`, as a float).
pub fn text_w(s: &str, scale: f32) -> f32 {
    let n = s.chars().count() as f32;
    if n == 0.0 { 0.0 } else { (n * GLYPH_ADVANCE as f32 - 1.0) * scale }
}
