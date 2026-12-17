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

## Test in the emulator

The CardputerZero emulator shows the app inside a picture of the device, with a
keyboard you can type on or click. Build it once (it needs SDL2, SDL2_image and
FreeType: `brew install sdl2 sdl2_image freetype`, or
`apt install libsdl2-dev libsdl2-image-dev libfreetype-dev`):

```bash
cd ../CardputerZero-Emulator
cmake -S . -B build -DCMAKE_BUILD_TYPE=Release && cmake --build build -j8
cd ../ChristmasTree
```

Then run the app in it, from this directory:

```bash
EMU=../CardputerZero-Emulator/build/cardputer-zero-emu
cargo build && $EMU --fb -- target/debug/christmas-tree
```

**With your computer's keyboard**, press the keys in the table above. The device
has no arrow keys, so try Z/C and F/X as well as the arrows; S, L, ENTER, SPACE
and ESC are the same keys as on your keyboard. **With the mouse**, click the
keys on the pictured keyboard, or the ESC side button. ESC quits the app and
closes the emulator.

To open it the way the device does, from the launcher's home screen:

```bash
python3 ../../scripts/emulator_install.py .        # adds its card (rebuild with cargo build; no need to reinstall)
$EMU                                               # Z/C or arrows to its card, ENTER opens, ESC returns home
python3 ../../scripts/emulator_install.py . --remove
```

**Scripted test:** the emulator can press keys and take screenshots by itself,
at times in milliseconds (key names as SDL spells them: `s`, `l`, `Return`,
`Space`, `Left`, `Escape`, ...):

```bash
EMU_TEST_KEYS="2000:s,2300:l,2600:Return,2900:c,3200:x" \
EMU_TEST_SCREENSHOT="4500:/tmp/christmas-tree.png" EMU_TEST_QUIT_MS=5000 \
$EMU --fb -- target/debug/christmas-tree
```

That turns on heavy snow, switches the fairy lights off, picks the Gold color,
spins faster and tightens the cloud, then saves the 320x170 screen. More in
[docs/app-development/emulator.md](../../docs/app-development/emulator.md).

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
