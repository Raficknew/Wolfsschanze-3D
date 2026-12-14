//! Contact sheets of every props frame (weapons, pickups, decor, lamps) on a light and a dark ground:
//! `cargo run -p wolfs-art --release --example sheet_props [dir]` (default /tmp/art-sheets). Never write into the repo.

use std::fs::File;
use std::io::BufWriter;

use wolfs_game::image::RgbaImage;
use wolfs_render::sprites::{FrameArt, SpriteKey};

fn save(path: &str, img: &RgbaImage) {
    let w = BufWriter::new(File::create(path).expect("create png"));
    let mut enc = png::Encoder::new(w, img.width, img.height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().expect("png header").write_image_data(&img.data).expect("png data");
}

/// Lays frames out in rows on a ground of grey `bg`, `zoom` x nearest.
fn sheet(frames: &[&FrameArt], bg: u8, width: u32, zoom: u32) -> RgbaImage {
    let pad = 12;
    let (mut x, mut y, mut row_h) = (pad, pad, 0);
    let mut places = Vec::new();
    for f in frames {
        let (w, h) = (f.image.width * zoom, f.image.height * zoom);
        if x + w + pad > width {
            x = pad;
            y += row_h + pad;
            row_h = 0;
        }
        places.push((x, y));
        x += w + pad;
        row_h = row_h.max(h);
    }
    let height = y + row_h + pad;
    let mut out = RgbaImage::new(width, height);
    for px in out.data.chunks_mut(4) {
        px.copy_from_slice(&[bg, bg, bg, 255]);
    }
    for (f, (ox, oy)) in frames.iter().zip(places) {
        for yy in 0..f.image.height * zoom {
            for xx in 0..f.image.width * zoom {
                let [g, _, _, a] = f.image.get(xx / zoom, yy / zoom);
                let i = (((oy + yy) * width + ox + xx) * 4) as usize;
                let a = f32::from(a) / 255.0;
                let v = (f32::from(g) * a + f32::from(bg) * (1.0 - a)).round() as u8;
                out.data[i..i + 3].copy_from_slice(&[v, v, v]);
            }
        }
    }
    out
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "/tmp/art-sheets".into());
    std::fs::create_dir_all(&dir).expect("out dir");
    let frames = wolfs_art::props::frames();
    let weapons: Vec<&FrameArt> = frames.iter().filter(|f| matches!(f.key, SpriteKey::Weapon(..))).collect();
    let small: Vec<&FrameArt> = frames.iter().filter(|f| !matches!(f.key, SpriteKey::Weapon(..))).collect();
    for (name, bg) in [("light", 200u8), ("dark", 30u8)] {
        save(&format!("{dir}/props-weapons-{name}.png"), &sheet(&weapons, bg, 2000, 1));
        save(&format!("{dir}/props-items-{name}.png"), &sheet(&small, bg, 1400, 2));
    }
    println!("wrote sheets to {dir}");
}
