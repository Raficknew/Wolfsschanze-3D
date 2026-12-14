# CLAUDE.md

Guidance for Claude when working in this repository.

**Wolfsschanze 3D** is a browser FPS in Rust: WebAssembly, real 3D with wgpu, drawn in the black-and-white style of
1930s rubber-hose cartoons. It is Rafał Kamiński's fork of Wolfsschanze by Tomasz Miller (MIT): the same game (story,
levels, weapons, enemies, sound, menus), ported from TypeScript to Rust with a new look. It runs on localhost only;
nothing is deployed.

## Commands

```bash
cargo test --workspace                                 # all tests, including the golden runs of the original
cargo clippy --workspace --all-targets -- -D warnings  # the lint; must be clean
npm run dev            # build the wasm module (cargo + wasm-bindgen) and serve web/ with Vite on localhost
npm run build          # static build to dist-web/
npm run test:e2e       # build, serve and run the Playwright smoke test in Chromium
cargo run -p wolfs-art --release --example scenes /tmp/scenes   # level scenes with the art, offscreen to PNG
cargo run -p wolfs-art --release --example ui_scenes            # full frames with HUD and menus, to /tmp/ui-scenes
cargo run -p wolfs-art --release --example sheet_characters     # contact sheets, to /tmp/art-sheets
cargo run -p wolfs-overlay --release --example previews         # overlay screens alone, to /tmp/ui-previews
python3 -m unittest tools/tactics-server/test_server.py tools/tactics-server/test_bench.py
```

Prerequisites for the browser build: `rustup target add wasm32-unknown-unknown`, `cargo install wasm-bindgen-cli
--version 0.2.130 --locked` (must match the `wasm-bindgen` crate in Cargo.lock), Node.js 24 and `npm ci`.

A change is done when `cargo clippy` and `cargo test --workspace` pass and CI is green (the `web` job is the only place
the wasm build and the browser smoke test run when the wasm target cannot be installed locally, for example in a cloud
session whose network blocks static.rust-lang.org).

Dev URLs: `?give=all` (all weapons, full ammo), `?level=boss` (boss arena alone), `?dev` (F1 all weapons, F2 god mode,
F3 frame time, F4 tactical AI log). Dev sessions save to memory only.

## Crates

| Crate | What it is |
| --- | --- |
| `wolfs-sim` | Deterministic simulation: core (fixed step, rng, maths), levels (format, parser, validator, level data), movement, collision, doors, pushwalls, weapons, pickups, noise, alarm, enemy AI, squad orders, the boss. No platform code. |
| `wolfs-game` | Platform-free game logic: session and autosave, options, menu state machine and layout, screen flow effects, input to commands, dev flags, tactics advisor (behind a `TacticsIo` trait), event consumers (messages, hit marks, muzzle flashes, wince, death camera, audio routing behind an `AudioSink` trait), `RgbaImage`. |
| `wolfs-render` | wgpu renderer: level meshes, lamp lighting with grid-DDA shadows, unlit billboards, the screen-space weapon, the ink/film post pass, overlay compositing. Sprite keys and the atlas format live in `sprites.rs`. |
| `wolfs-art` | Every sprite drawn in code with tiny-skia: `characters/` (guard, soldier, dog, Ratzenhuber), `props/` (first-person weapons, pickups, decor, lamps). `build_atlas()` packs them. |
| `wolfs-overlay` | HUD, crosshair, messages, menu screens and dev readouts drawn in vector ink at 4x into an `RgbaImage`; layout and hit boxes stay in the 320x184 logical space of `wolfs_game::ui::menu`. |
| `wolfs-audio` | The synthesized effects, the recorded death cries and the Web Audio sink (`WebAudioSink`, an `AudioSink`). |
| `wolfs-web` | The browser shell: canvas and wgpu surface, frame loop, DOM input, pointer lock, localStorage store, fetch-based tactics client. Entry `start()`; the page is `web/`. |

Dependencies point down the table: `wolfs-sim` depends on nothing of ours, `wolfs-web` on everything.

## Simulation rules (easy to break)

- **Deterministic and pure.** No clocks, no platform randomness, no I/O in `wolfs-sim`. All randomness comes from
  `World::rng` (mulberry32). The same seed and commands give the same run on every target.
- **Maths through `wolfs_sim::core`.** Use `core::{sin, cos, atan2, hypot, js_round, js_sign}`, never the `f64`
  methods: they are V8's algorithms (fdlibm sin/cos, Kahan hypot, JS rounding), which keeps runs bit-identical to the
  original. `sqrt`, `floor`, `ceil`, `abs` from std are fine.
- **Golden runs.** `crates/wolfs-sim/tests/oracle/*.json` are runs recorded from the TypeScript original (commands plus
  a fingerprint of the whole world per tick); `tests/oracle.rs` replays them. Any change to vanilla play breaks them,
  so such a change must be deliberate and agreed; then re-record the fixtures from the Rust sim and say so.
- **Enemy ids equal their index** in `World::enemies`; enemies are only appended (a boss's dogs), never removed. Loops
  that mutate the world use indices, and `update_enemies` uses `while i < len` so dogs released mid-tick are visited.
- **Events** leave the sim only through `World::events`. Drain them once per tick with `take_events` and pass the same
  slice to every consumer (audio routing, flashes, hit marks, messages, wince).
- All gameplay numbers live in `sim/tuning.rs`. Distances are tiles; y grows south; angle 0 is east.
- Level data is `level/data.rs`; `validate_level` must report nothing for every shipped level (tested).

## Look

- Black and white with a warm paper tint, bold ink outlines, flat greys, film grain, flicker, vignette, gate weave,
  occasional scratches, an iris on level end and death. Characters, pickups and decor are 2D billboards that are not lit
  by lamps; the world is lit by the level's wall lamps with shadows.
- All art is drawn in code. No image files and no generated images, except `docs/screenshot.png`, a frame of the
  game's own renderer.
- Inspired by 1930s rubber-hose cartoons and MOUSE: P.I. For Hire, but nothing is copied from that game: no
  characters, names or assets.
- Rafał judges visuals and sound himself; tests cannot. Before showing anything, render previews offscreen to /tmp
  (never into the repo), look at them, and fix what is off.
- The atlas must fit 2048x2048 (WebGL2's minimum), checked by `wolfs-art`'s tests.

## Content

- UI and in-game text are English. The hero is Roman Mielnik "Dąb". Bosses are satirical parodies of Third Reich
  figures; Ratzenhuber's cap badge is a single key in a ring.
- No swastikas, runes, eagles or real insignia, not even suggestive shapes. No names, assets or maps from Wolfenstein
  3D. No gore: cartoon stars and ink, not blood.
- Sound is synthesized, except the four death-cry recordings in `crates/wolfs-audio/assets/` by the original author.
  Never edit or re-encode them; add no other recorded or downloaded audio without asking.

## Working rules

- Work on a branch and push it; `main` changes only with Rafał's OK. Commits use Conventional Commits.
- Add no dependency without asking; pin new ones to a version. Pin GitHub Actions to commit SHAs with a version comment.
- The Rust toolchain is 1.97.0 (CI installs it explicitly).
- Never edit or delete an existing test to make it pass.
- Problems found outside the current task get reported, not fixed in passing.

Project skills in `.claude/skills/` (`audio-design`, `fps-shooter`, `game-ai`, `game-feel`, `level-design`,
`performance-optimization`) hold domain guidance; they are third-party files under their own license (see
`THIRD_PARTY_NOTICES.md`).
