//! All UI and in-game text (port of `src/ui/text.ts`). English only; the hero's name "Dąb" is the one non-ASCII
//! character.

use wolfs_sim::sim::KeyKind;

pub const TITLE: &str = "WOLFSSCHANZE";
pub const NEW_GAME: &str = "New Game";
pub const CONTINUE: &str = "Continue";
pub const OPTIONS: &str = "Options";
pub const PREVIEW: &str = "Preview";
pub const COMING_SOON: &str = "Coming soon";
pub const BACK: &str = "Back";
pub const PAUSED: &str = "Paused";
pub const RESUME: &str = "Resume";
pub const QUIT: &str = "Quit to title";
pub const CLICK_TO_PLAY: &str = "Click to play";
pub const DIED: &str = "You died. Press any key to retry.";
pub const LEVEL_COMPLETE: &str = "Level complete";
pub const TIME: &str = "Time";
pub const KILLS: &str = "Kills";
pub const SECRETS: &str = "Secrets";
pub const PRESS_ANY_KEY: &str = "Press any key";
pub const BRIGHTNESS: &str = "Brightness";
pub const SENSITIVITY: &str = "Mouse sensitivity";
pub const VOLUME: &str = "Volume";
pub const TACTICAL_AI: &str = "Tactical AI";
pub const OFF: &str = "Off";
pub const ON: &str = "On (local)";
pub const TACTICS_CHECKING: &str = "Looking for local AI";
pub const TACTICS_CONNECTED: &str = "Local AI connected";
pub const TACTICS_NO_SERVER: &str = "No local AI server";
pub const TACTICS_DENIED: &str = "Browser blocked local access";
pub const LIFT_LOCKED: &str = "The lift is locked.";
pub const LOCKED_BRASS: &str = "Locked. You need the brass key.";
pub const LOCKED_IRON: &str = "Locked. You need the iron key.";
pub const DEV_ALL_WEAPONS: &str = "All weapons";
pub const DEV_GOD_ON: &str = "God mode on";
pub const DEV_GOD_OFF: &str = "God mode off";
pub const DEV_MS: &str = "ms";
pub const INTRO: [&str; 5] = [
    "Summer, 1944.",
    "Roman Mielnik, called Dąb, crosses the forest line in the dark.",
    "Ahead lies the Wolfsschanze, the headquarters in the woods.",
    "No orders, no backup. Only what he can carry.",
    "Find the way down, and do not be seen.",
];

/// The message for a door that needs a key the player lacks.
pub fn locked_text(kind: KeyKind) -> &'static str {
    match kind {
        KeyKind::Brass => LOCKED_BRASS,
        KeyKind::Iron => LOCKED_IRON,
    }
}
