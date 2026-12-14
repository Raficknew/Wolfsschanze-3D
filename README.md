# Wolfsschanze 3D

A first-person shooter for the browser in the style of 1930s rubber-hose cartoons: black-and-white ink, film grain and
an iris-out at the end of every reel. Written in Rust, compiled to WebAssembly and drawn in real 3D with wgpu. You play
Roman Mielnik "Dąb", fighting through a guarded gatehouse to the lift.

A fork of [Wolfsschanze](#credits) by Tomasz Miller: the same game (story, levels, weapons, enemies, sound and menus),
rewritten in Rust with a new look.

![Level 1, the guard room: a guard fires, the pistol in hand, the HUD below](docs/screenshot.png)

## Features

- Real 3D levels from the original grid, lit by wall-mounted lamps with live shadows (doors and moving walls included),
  in ink-outlined black and white with grain, flicker, vignette and an iris.
- Characters, weapons, pickups and furniture drawn in code as rubber-hose cartoons; no image files.
- Guards, soldiers, dogs and a boss, Hans Ratzenhuber, with sight, hearing, alarms and searches.
- Doors, keys, secret pushwalls, pickups and four weapons: knife, pistol, light and heavy machine gun.
- Synthesized sound effects, positional by distance and side.
- Deterministic, seeded simulation at a fixed 60 Hz step, bit-identical to the TypeScript original.
- Optional tactical AI: enemy squads can take orders from a local model server (see below).

## Play locally

The game runs on localhost. Prerequisites, once: Rust (rustup) and Node.js 24, then

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked   # must match the wasm-bindgen crate in Cargo.lock
npm ci
```

Then one command builds the WebAssembly module and starts the page:

```bash
npm run dev
```

Open the address Vite prints (usually `http://localhost:5173`) and choose New Game. The mouse locks when play starts;
if it does not, click the view. `npm run build` writes a static build to `dist-web/`.

| Action | Control |
| --- | --- |
| Move, strafe | W A S D |
| Turn | Mouse |
| Fire | Left click |
| Use (doors, switches, lift) | Space |
| Weapon | 1–4 or mouse wheel |
| Pause | Esc |

Dev URLs:

- `?give=all` starts with every weapon and full ammo.
- `?level=boss` plays the boss arena alone.
- `?dev` enables cheats: F1 all weapons, F2 god mode, F3 frame time, F4 tactical AI log.

Dev sessions never write the real autosave.

## Tests

```bash
cargo test --workspace                              # unit, integration and the golden runs of the original
cargo clippy --workspace --all-targets -- -D warnings
npm run test:e2e                                    # builds the game and runs a Playwright smoke test in Chromium
```

Art previews render offscreen (no GPU needed, Mesa works) to PNG:

```bash
cargo run -p wolfs-art --release --example scenes /tmp/scenes      # level scenes with the art
cargo run -p wolfs-art --release --example ui_scenes                # full frames with HUD and menus
```

## Tactical AI server (optional)

A small local server in `tools/tactics-server` lets an on-device model choose squad orders. It listens on
`127.0.0.1` only and needs Apple Silicon. Setup and model choice are in
[`tools/tactics-server/README.md`](tools/tactics-server/README.md). Turn it on in Options → Tactical AI.

## Content

All art is drawn in code and all sound is synthesized, except the enemy death cries, which are recordings by the
original author. The look is inspired by 1930s cartoons and by MOUSE: P.I. For Hire, but every design is original;
nothing is taken from that game. Bosses are satirical parodies of Third Reich figures. There are no swastikas, runes
or real insignia. The game uses no names, assets or maps from Wolfenstein 3D and is not affiliated with it.

## Credits

Original game, design, levels, sound and recordings: Wolfsschanze by Tomasz Miller (MIT License). Rust port, 3D
renderer and the rubber-hose art: this fork.

## License

MIT, see [`LICENSE`](LICENSE). Third-party agent skill files keep their own licenses, see
[`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).
