//! Platform-free game logic of Wolfsschanze (port of the pure parts of `src/game`, `src/ui`, `src/tactics`,
//! `src/platform` and the event consumers of `src/render` and `src/audio`). Nothing here touches the browser: the web
//! crate wires these to the DOM, Web Audio, localStorage and fetch.

pub mod image;
pub mod audio_route;
pub mod dev;
pub mod feedback;
pub mod flow;
pub mod frame;
pub mod input;
pub mod jsnum;
pub mod options;
pub mod save;
pub mod session;
pub mod store;
pub mod tactics;
pub mod tactics_host;
pub mod ui;
pub mod viewport;
