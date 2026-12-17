// SPDX-FileCopyrightText: 2026 M5Stack Technology CO LTD
// SPDX-License-Identifier: MIT

//! The night behind the tree: black, with faint star particles and a few brighter
//! ones that twinkle, tinted a little towards the tree's color.

use crate::display::{Display, BLACK};
use crate::random::Random;

const STAR_COUNT: usize = 170;
const BRIGHT_STAR_COUNT: usize = 14;

struct Star {
    x: f32,
    y: f32,
    brightness: f32, // 0..1
    bright: bool,    // one of the few big ones
    speed: f32,      // twinkle speed, radians per second
    phase: f32,
}

pub struct Sky {
    stars: Vec<Star>,
}

impl Sky {
    pub fn new(random: &mut Random) -> Sky {
        let stars = (0..STAR_COUNT + BRIGHT_STAR_COUNT)
            .map(|index| {
                let bright = index < BRIGHT_STAR_COUNT;
                Star {
                    x: random.range(0.0, 320.0),
                    y: random.range(0.0, 150.0),
                    brightness: if bright { random.range(0.6, 1.0) } else { random.range(0.08, 0.4) },
                    bright,
                    speed: random.range(0.8, 3.0),
                    phase: random.range(0.0, std::f32::consts::TAU),
                }
            })
            .collect();
        Sky { stars }
    }

    /// `tint` is the tree's color; `time` in seconds since the start.
    pub fn draw(&self, display: &mut Display, time: f32, tint: (f32, f32, f32)) {
        display.fill_rect(0, 0, display.width() as i32, display.height() as i32, BLACK);
        // Mostly white, a quarter of the way towards the tint.
        let color = (255.0 * 0.75 + tint.0 * 0.25, 255.0 * 0.75 + tint.1 * 0.25, 255.0 * 0.75 + tint.2 * 0.25);
        for star in &self.stars {
            let twinkle = 0.6 + 0.4 * (time * star.speed + star.phase).sin();
            let light = star.brightness * twinkle;
            let (x, y) = (star.x as i32, star.y as i32);
            display.add_light(x, y, color.0 * light, color.1 * light, color.2 * light);
            if star.bright {
                let halo = light * 0.35;
                for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    display.add_light(x + dx, y + dy, color.0 * halo, color.1 * halo, color.2 * halo);
                }
            }
        }
    }
}
