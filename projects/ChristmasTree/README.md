<!-- SPDX-FileCopyrightText: 2026 M5Stack Technology CO LTD
     SPDX-License-Identifier: MIT -->
# Christmas Tree

A Christmas tree made of particles, turning under a night sky: about 2,400
needles in a 3D cone, a strand of twinkling lights flowing up around it,
ornaments, glints, a star that throws sparks, and snow that drifts on the wind
and piles up on the ground. Every pixel is computed in plain Rust (no crates)
and written to the 320x170 framebuffer.

| Key | Does |
| --- | --- |
| Z / C (or left / right) | Spin slower / faster, or the other way |
| SPACE | Stop or restart the spin |
| ENTER | Next lights: Classic, Warm white, Icy blue, Candy |
| F / X (or up / down) | More / less snow |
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
| `src/main.rs` | Keys, the 60 fps loop (animation runs on elapsed time), the greeting and messages |
| `src/tree.rs` | The tree: needles placed in a tiered cone (`outline`), turned and projected each frame and shaded by how much they face you; the light strand on a moving spiral; ornaments; glints; the star (ten triangles) and its sparks with gravity and drag |
| `src/snow.rs` | Flakes in two layers (far ones behind the tree, near ones in front) that sway with a changing wind, and the snow bank where landed flakes pile up and slowly melt |
| `src/sky.rs` | Gradient sky, twinkling stars, the moon |
| `src/random.rs` | A tiny xorshift generator |
| `src/display.rs`, `src/font.rs`, `src/input.rs` | Framebuffer canvas (pixels, blending, circles, triangles, text), the 8x16 font, the keyboard |

Points behind the trunk are dimmed and drawn first, points facing you are
bright and drawn last, so the lights and ornaments disappear behind the tree
as it turns. A dark green silhouette under the needles keeps the tree solid.
