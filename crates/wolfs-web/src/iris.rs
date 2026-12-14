//! The iris of 1930s cartoons: a circle that closes on the picture at the end of a scene and opens at the start of
//! the next. Pure timing; the renderer draws it from the value (0 open, 1 closed).

use wolfs_game::feedback::{DEATH_DARK_SEC, DEATH_FALL_SEC};

/// What last moved the iris.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IrisCue {
    /// Play starts on a fresh level (new game, continue, restart, next level): the iris opens.
    LevelStart,
    /// The lift: the iris closes on the last frame, the summary appears over black.
    LevelEnd,
    /// Death: the iris closes while the death camera darkens, before the death text.
    Death,
}

/// Seconds the iris takes to open at the start of a level.
pub const IRIS_OPEN_SEC: f64 = 0.6;
/// Seconds the iris takes to close at the end of a level.
pub const IRIS_CLOSE_SEC: f64 = 0.9;

fn ease(x: f64) -> f32 {
    let x = x.clamp(0.0, 1.0);
    // Smoothstep: starts and ends gently, like a hand-cranked iris.
    (x * x * (3.0 - 2.0 * x)) as f32
}

/// The iris `since` seconds after `cue`: 0 open, 1 closed.
pub fn iris(cue: IrisCue, since: f64) -> f32 {
    match cue {
        IrisCue::LevelStart => 1.0 - ease(since / IRIS_OPEN_SEC),
        IrisCue::LevelEnd => ease(since / IRIS_CLOSE_SEC),
        // The camera falls first (DEATH_FALL_SEC), then the iris closes while the view darkens, so it is shut when
        // the death text appears.
        IrisCue::Death => ease((since - DEATH_FALL_SEC) / DEATH_DARK_SEC),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_at_level_start() {
        assert_eq!(iris(IrisCue::LevelStart, 0.0), 1.0);
        assert!(iris(IrisCue::LevelStart, IRIS_OPEN_SEC / 2.0) > 0.0);
        assert_eq!(iris(IrisCue::LevelStart, IRIS_OPEN_SEC), 0.0);
        assert_eq!(iris(IrisCue::LevelStart, 10.0), 0.0);
    }

    #[test]
    fn closes_at_level_end_and_stays_closed() {
        assert_eq!(iris(IrisCue::LevelEnd, 0.0), 0.0);
        assert_eq!(iris(IrisCue::LevelEnd, IRIS_CLOSE_SEC), 1.0);
        assert_eq!(iris(IrisCue::LevelEnd, 30.0), 1.0);
    }

    #[test]
    fn death_closes_after_the_fall_and_before_the_text() {
        assert_eq!(iris(IrisCue::Death, DEATH_FALL_SEC), 0.0);
        let mid = iris(IrisCue::Death, DEATH_FALL_SEC + DEATH_DARK_SEC / 2.0);
        assert!(mid > 0.0 && mid < 1.0);
        assert_eq!(iris(IrisCue::Death, DEATH_FALL_SEC + DEATH_DARK_SEC), 1.0);
    }

    #[test]
    fn monotonic() {
        let mut prev = 0.0;
        for i in 0..=100 {
            let v = iris(IrisCue::LevelEnd, f64::from(i) * 0.01);
            assert!(v >= prev);
            prev = v;
        }
    }
}
