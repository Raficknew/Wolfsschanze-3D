import { defineConfig } from 'vite';

// The Rust build of the game (crates/wolfs-web). Run from the repository root: `npm run dev:rust` builds the wasm
// module into web/pkg and serves web/ on localhost; `npm run build:rust` writes dist-web/.
export default defineConfig({
  root: 'web',
  base: '/',
  // The recorded death cries, served next to the page (the audio crate fetches them from "./").
  publicDir: '../crates/wolfs-audio/assets',
  build: { outDir: '../dist-web', emptyOutDir: true },
});
