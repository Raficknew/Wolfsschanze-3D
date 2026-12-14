//! Pixel writes into the overlay image. Drawn pixels are straight-alpha RGBA; blending uses the "over" operator, so
//! over an opaque pixel it gives exactly the TypeScript result `round(dst * (1 - a) + c * a)` per channel, and over a
//! transparent one it leaves colour `c` at alpha `a` for the renderer to composite.

use wolfs_game::image::RgbaImage;

pub type Rgb = [u8; 3];

/// An opaque pixel; outside the image nothing happens.
#[inline]
pub fn set(img: &mut RgbaImage, x: i32, y: i32, c: Rgb) {
    img.put(x, y, [c[0], c[1], c[2], 255]);
}

/// Fills a rectangle with an opaque colour, clipped to the image.
pub fn fill_rect(img: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, c: Rgb) {
    for j in y.max(0)..(y + h).min(img.height as i32) {
        for i in x.max(0)..(x + w).min(img.width as i32) {
            set(img, i, j, c);
        }
    }
}

/// `c` at `alpha` (0..1) over the pixel at (x, y); outside the image nothing happens.
pub fn blend(img: &mut RgbaImage, x: i32, y: i32, c: Rgb, alpha: f64) {
    if x < 0 || y < 0 || x >= img.width as i32 || y >= img.height as i32 {
        return;
    }
    if alpha >= 1.0 {
        set(img, x, y, c);
        return;
    }
    if alpha <= 0.0 {
        return;
    }
    let d = img.get(x as u32, y as u32);
    let da = f64::from(d[3]) / 255.0;
    let k = 1.0 - alpha;
    if da >= 1.0 {
        let ch = |i: usize| (f64::from(d[i]) * k + f64::from(c[i]) * alpha).round() as u8;
        img.put(x, y, [ch(0), ch(1), ch(2), 255]);
        return;
    }
    let oa = alpha + da * k;
    let ch = |i: usize| ((f64::from(c[i]) * alpha + f64::from(d[i]) * da * k) / oa).round().clamp(0.0, 255.0) as u8;
    img.put(x, y, [ch(0), ch(1), ch(2), (oa * 255.0).round() as u8]);
}

/// Every channel of `c` times `k`, rounded (the TS `shade`/`scaled`).
pub fn shade(c: Rgb, k: f64) -> Rgb {
    let ch = |v: u8| (f64::from(v) * k).round() as u8;
    [ch(c[0]), ch(c[1]), ch(c[2])]
}

/// Darkens the colour of every drawn pixel in rows `y0..y1` by `k`, alpha kept.
pub fn scale_rows(img: &mut RgbaImage, y0: i32, y1: i32, k: f64) {
    let w = img.width as usize;
    for y in y0.max(0)..y1.min(img.height as i32) {
        for x in 0..w {
            let i = (y as usize * w + x) * 4;
            if img.data[i + 3] == 0 {
                continue;
            }
            for c in 0..3 {
                img.data[i + c] = (f64::from(img.data[i + c]) * k).round() as u8;
            }
        }
    }
}
