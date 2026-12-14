//! The game's sprite art, drawn in code in the 1930s rubber-hose ink style (no image files, no generated images):
//! every frame the renderer's atlas needs (`wolfs_render::sprites::SpriteKey`).
//!
//! `characters` draws the guard, soldier, dog and Ratzenhuber; `props` draws the first-person weapons, pickups, decor
//! and lamp fixtures. Each returns finished frames; `build_atlas` packs them.

pub mod characters;
pub mod props;

use wolfs_render::sprites::{Atlas, FrameArt, pack_frames};

/// Every frame of the art set.
pub fn frames() -> Vec<FrameArt> {
    let mut v = characters::frames();
    v.extend(props::frames());
    v
}

/// The packed atlas for `Renderer::set_atlas`.
pub fn build_atlas() -> Atlas {
    pack_frames(frames())
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    #[test]
    fn covers_every_key_the_renderer_asks_for_exactly_once() {
        let want: HashSet<_> = wolfs_render::sprites::placeholder_frames().into_iter().map(|f| f.key).collect();
        let got: Vec<_> = super::frames().into_iter().map(|f| f.key).collect();
        let set: HashSet<_> = got.iter().copied().collect();
        assert_eq!(got.len(), set.len(), "a key is drawn twice");
        assert_eq!(set, want);
    }

    #[test]
    fn atlas_fits_webgl2() {
        let a = super::build_atlas();
        assert!(a.image.width <= 2048 && a.image.height <= 2048, "{}x{}", a.image.width, a.image.height);
        assert!(a.weapons.width <= 2048 && a.weapons.height <= 2048, "weapons {}x{}", a.weapons.width, a.weapons.height);
    }
}
