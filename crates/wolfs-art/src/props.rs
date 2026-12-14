//! First-person weapons, pickups, decor and lamp fixtures. Stage-2 placeholders until the real drawings replace them.

use wolfs_render::sprites::{FrameArt, SpriteKey, placeholder_frames};

pub fn frames() -> Vec<FrameArt> {
    placeholder_frames().into_iter().filter(|f| !matches!(f.key, SpriteKey::Enemy { .. })).collect()
}
