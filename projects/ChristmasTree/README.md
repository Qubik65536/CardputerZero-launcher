<!-- SPDX-FileCopyrightText: 2026 M5Stack Technology CO LTD
     SPDX-License-Identifier: MIT -->
# Christmas Tree

A Christmas tree made of a glowing cloud of particles, turning under a starry
sky: about 7,000 particles scattered around a spiral ribbon that climbs a cone,
a faint haze inside it, rings that spread across the ground, a pulsing crown on
top, sparkles drifting up off the ribbon, and fairy lights in Christmas colors
along it, with snow falling and shooting stars crossing the sky. Particles add up their light, so
where many overlap the tree glows towards white. Every pixel is computed in
plain Rust (no crates) and written to the 320x170 framebuffer.

| Key | Does |
| --- | --- |
| Z / C (or left / right) | Spin slower / faster, or the other way |
| SPACE | Stop or restart the spin |
| ENTER | Next color: Lavender, Gold, Ice, Rose, Mint, and Dusk, a gradient from #56728B at the ground to #FF7E30 at the top |
| F / X (or up / down) | Looser / tighter cloud around the ribbon |
| S | Snow: Off, Light, Heavy |
| L | Fairy lights on / off |
| ESC | Quit |

Made from the `rust-fb` template; [docs/app-development/rust.md](../../docs/app-development/rust.md)
covers the toolchain and [framebuffer apps](../../docs/app-development/framebuffer-apps.md)
the drawing model.

## Run on your computer

```bash
../../scripts/fbsim/build.sh                       # once: builds the simulator (needs SDL2)
../../scripts/fbsim/fbsim -- cargo run             # or: cargo run --release for full speed
cargo test
```

In the device emulator (build it once, see `docs/app-development/emulator.md`):

```bash
cargo build && ../../projects/CardputerZero-Emulator/build/cardputer-zero-emu --fb -- target/debug/christmas-tree
```

## Build for the device

```bash
cargo build --release --target aarch64-unknown-linux-gnu
python3 ../../scripts/package_app.py .              # -> packages/christmas-tree_0.1.0_arm64.deb
scp packages/*.deb pi@<device>: && ssh pi@<device> sudo dpkg -i christmas-tree_0.1.0_arm64.deb
```

## How it is drawn

| File | What |
| --- | --- |
| `src/main.rs` | Keys, the 60 fps loop (animation runs on elapsed time), the greeting ("Merry Christmas" and the year on the left, `0x4A0000` on the right, centered on those two lines) and messages |
| `src/tree.rs` | The particles: the ribbon (a bright core tight on the spiral and a softer cloud that widens towards the bottom), the haze, the ground rings and spill, the crown, the sparkles and the fairy lights (painted in their own color with a halo of added light, so they stay red, gold, green and blue on any theme); each frame they are turned by the spin, projected, and added to the screen, brighter when they face you |
| `src/snow.rs` | Snowflakes in two layers (small, slow and dim far away; big, soft and fast nearby) that sway in a changing wind, land on the ground and glint while they melt |
| `src/sky.rs` | Black sky with faint and bright star particles, tinted towards the tree's color, and a shooting star every few seconds (a bright head with a fading trail) |
| `src/random.rs` | A tiny xorshift generator, with normally distributed numbers for the cloud |
| `src/display.rs`, `src/font.rs`, `src/input.rs` | Framebuffer canvas (rectangles, additive light and `glow`, text), the 8x16 font, the keyboard |

Each particle adds its light to the pixel it lands on (`add_light` in
`display.rs`) instead of covering it, so the drawing order doesn't matter and
dense places glow. Bright particles spill a little light into their neighbours.
The cloud's scatter is stored per particle in standard deviations, so F/X can
widen or tighten the whole cloud at once.
