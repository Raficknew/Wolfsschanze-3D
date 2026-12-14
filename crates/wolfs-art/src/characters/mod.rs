//! Guard, soldier, dog and Hans Ratzenhuber, drawn in code in 1930s rubber-hose ink: heavy outer contour, flat greys,
//! noodle limbs, big gloves, scowling heavies. Every `SpriteKey::Enemy` frame the renderer asks for.
//!
//! Figures are designed in the original sprite's pixel grid ("design units": the guard's 32x48 frame, feet on row 48)
//! and painted at `DENSITY` texels per unit. The soldier's frame is wider and the boss's bigger; both are placed by a
//! transform so the three men share one drawing.

mod dog;
mod human;
pub mod ink;

use wolfs_render::sprites::{DEATH_STAGES, FrameArt, Pose, SpriteKey, View, WALK_FRAMES, enemy_frame_px, enemy_scale};
use wolfs_sim::sim::ActorKind;

/// Texels per design unit (the stage-2 placeholders used the same, so the atlas share is unchanged).
pub const DENSITY: f32 = 4.0;

/// All poses a kind has, in atlas order: stand and walk per view, then the front-only frames.
pub fn poses() -> Vec<(View, Pose)> {
    let mut v = Vec::new();
    for view in [View::Front, View::Side, View::Back] {
        v.push((view, Pose::Stand));
        for k in 0..WALK_FRAMES {
            v.push((view, Pose::Walk(k)));
        }
    }
    for p in [Pose::Aim, Pose::Fire, Pose::Pain] {
        v.push((View::Front, p));
    }
    for s in 0..DEATH_STAGES {
        v.push((View::Front, Pose::Death(s)));
    }
    v
}

/// One enemy frame as a finished image, `enemy_frame_px(kind) * DENSITY` texels, feet on the bottom row.
pub fn draw(kind: ActorKind, view: View, pose: Pose) -> FrameArt {
    let (fw, fh) = enemy_frame_px(kind);
    let sketch = match kind {
        ActorKind::Dog => dog::draw(view, pose),
        _ => human::draw(kind, view, pose),
    };
    let world_h = enemy_scale(kind);
    FrameArt {
        key: SpriteKey::Enemy { kind, view, pose },
        image: sketch.render(fw, fh, DENSITY),
        world_w: world_h * fw / fh,
        world_h,
    }
}

pub fn frames() -> Vec<FrameArt> {
    let mut out = Vec::new();
    for kind in [ActorKind::Guard, ActorKind::Soldier, ActorKind::Dog, ActorKind::Boss] {
        for (view, pose) in poses() {
            out.push(draw(kind, view, pose));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opaque_rows(img: &wolfs_game::image::RgbaImage) -> (u32, u32) {
        let mut top = img.height;
        let mut bottom = 0;
        for y in 0..img.height {
            if (0..img.width).any(|x| img.get(x, y)[3] >= 128) {
                top = top.min(y);
                bottom = bottom.max(y);
            }
        }
        (top, bottom)
    }

    #[test]
    fn every_frame_stands_on_the_floor_and_stays_in_its_frame() {
        let mut bad = Vec::new();
        for f in frames() {
            let (top, bottom) = opaque_rows(&f.image);
            assert!(top < f.image.height, "{:?} is empty", f.key);
            // Feet (or the body lying down) reach the bottom texel rows.
            if bottom + 6 < f.image.height {
                bad.push(format!("{:?} floats: bottom {bottom} of {}", f.key, f.image.height));
            }
            // Nothing is clipped at the top or the sides: those edges stay clear.
            let edge = |x: u32, y: u32| f.image.get(x, y)[3] >= 128;
            let w = f.image.width;
            if (0..w).any(|x| edge(x, 0)) {
                bad.push(format!("{:?} touches the top", f.key));
            }
            if (0..f.image.height).any(|y| edge(0, y) || edge(w - 1, y)) {
                bad.push(format!("{:?} touches a side", f.key));
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    #[test]
    fn frames_keep_the_kind_sizes() {
        for f in frames() {
            let SpriteKey::Enemy { kind, .. } = f.key else { unreachable!() };
            let (fw, fh) = enemy_frame_px(kind);
            assert_eq!((f.image.width, f.image.height), ((fw * DENSITY) as u32, (fh * DENSITY) as u32));
            assert!((f.world_h - enemy_scale(kind)).abs() < 1e-6);
        }
    }

    #[test]
    fn outline_is_ink_and_figures_have_light_and_dark() {
        // The heavy contour: opaque texels next to transparent ones are near black; inside there is paper and grey.
        for f in frames() {
            let img = &f.image;
            let (mut edge_dark, mut edge_all, mut light) = (0u32, 0u32, 0u32);
            for y in 1..img.height - 1 {
                for x in 1..img.width - 1 {
                    let p = img.get(x, y);
                    if p[3] < 255 {
                        continue;
                    }
                    if p[0] > 200 {
                        light += 1;
                    }
                    let near_clear = [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)].iter().any(|&(a, b)| img.get(a, b)[3] == 0);
                    if near_clear {
                        edge_all += 1;
                        if p[0] < 60 {
                            edge_dark += 1;
                        }
                    }
                }
            }
            assert!(edge_all > 0 && edge_dark * 10 >= edge_all * 9, "{:?}: contour not ink ({edge_dark}/{edge_all})", f.key);
            assert!(light > 0, "{:?} has no light texels", f.key);
        }
    }
}
