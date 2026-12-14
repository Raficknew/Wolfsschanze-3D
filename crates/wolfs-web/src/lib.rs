//! Wolfsschanze in the browser (port of `src/main.ts` and `src/game.ts`). `app` is the game, platform-free and tested
//! natively; `browser` wires it to the page: events, the animation frame loop, pointer lock, localStorage
//! (`store`), the tactics server (`tactics_io`) and the wgpu canvas (`gpu`).

pub mod app;
pub mod browser;
pub mod gpu;
pub mod iris;
pub mod store;
pub mod tactics_io;

use wasm_bindgen::prelude::wasm_bindgen;

/// Starts the game on the page's `#game` canvas. Called once by web/main.js after the module is initialised.
#[wasm_bindgen]
pub fn start() -> Result<(), wasm_bindgen::JsValue> {
    browser::start()
}
