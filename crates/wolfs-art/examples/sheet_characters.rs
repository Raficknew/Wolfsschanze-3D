//! Contact sheet of every enemy frame on a light and a dark ground, at 2x, plus a game-distance strip at 1/3 scale:
//! `cargo run -p wolfs-art --release --example sheet_characters [dir]` (default /tmp/art-sheets).

use wolfs_art::characters::{draw, poses};
use wolfs_game::image::RgbaImage;
use wolfs_sim::sim::ActorKind;

fn blit(dst: &mut RgbaImage, src: &RgbaImage, x0: u32, y0: u32, scale: f32, bg: u8) {
    let (w, h) = ((src.width as f32 * scale) as u32, (src.height as f32 * scale) as u32);
    for y in 0..h {
        for x in 0..w {
            let s = src.get(((x as f32 / scale) as u32).min(src.width - 1), ((y as f32 / scale) as u32).min(src.height - 1));
            // The renderer's cutout: alpha below one half is not drawn.
            let g = if s[3] >= 128 { s[0] } else { bg };
            dst.put((x0 + x) as i32, (y0 + y) as i32, [g, g, g, 255]);
        }
    }
}

fn save(img: &RgbaImage, path: &str) {
    let f = std::fs::File::create(path).expect("create");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), img.width, img.height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().expect("header").write_image_data(&img.data).expect("png");
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "/tmp/art-sheets".into());
    std::fs::create_dir_all(&dir).expect("dir");
    for kind in [ActorKind::Guard, ActorKind::Soldier, ActorKind::Dog, ActorKind::Boss] {
        let frames: Vec<_> = poses().into_iter().map(|(v, p)| draw(kind, v, p).image).collect();
        let (fw, fh) = (frames[0].width, frames[0].height);
        let cols = 8u32;
        let rows = (frames.len() as u32).div_ceil(cols);
        for (bg, name) in [(200u8, "light"), (40u8, "dark")] {
            let mut sheet = RgbaImage::new(cols * (fw + 8) + 8, rows * (fh + 8) + 8);
            for px in sheet.data.chunks_mut(4) {
                px.copy_from_slice(&[bg, bg, bg, 255]);
            }
            for (i, f) in frames.iter().enumerate() {
                let (c, r) = (i as u32 % cols, i as u32 / cols);
                blit(&mut sheet, f, 8 + c * (fw + 8), 8 + r * (fh + 8), 1.0, bg);
            }
            save(&sheet, &format!("{dir}/{kind:?}-{name}.png").to_lowercase());
        }
    }
    // Game distance: every kind's stand/walk/aim/fire at 1/3 and 1/6 on a mid-grey ground.
    let mut strip = RgbaImage::new(1100, 220);
    for px in strip.data.chunks_mut(4) {
        px.copy_from_slice(&[110, 110, 110, 255]);
    }
    let mut x = 6u32;
    for kind in [ActorKind::Guard, ActorKind::Soldier, ActorKind::Dog, ActorKind::Boss] {
        for (i, (v, p)) in poses().into_iter().enumerate() {
            if ![0usize, 1, 3, 6, 9, 10, 11, 12].contains(&i) {
                continue;
            }
            let img = draw(kind, v, p).image;
            blit(&mut strip, &img, x, 210 - img.height / 3, 1.0 / 3.0, 110);
            x += img.width / 3 + 2;
        }
        x += 8;
    }
    save(&strip, &format!("{dir}/distance.png"));
    println!("wrote {dir}");
}
