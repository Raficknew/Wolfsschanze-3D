// Entry point of the Rust build: loads the wasm module built into web/pkg (`npm run build:wasm`) and starts the game.
import init, { start } from './pkg/wolfs_web.js';

init().then(() => start());
