// SPDX-FileCopyrightText: 2026 M5Stack Technology CO LTD
// SPDX-License-Identifier: MIT

//! The night behind the tree: a gradient sky, twinkling stars and a glowing moon.

use crate::display::{blend, rgb, Display};
use crate::random::Random;

const STAR_COUNT: usize = 70;
const SKY_TOP: u16 = rgb(4, 8, 26);
const SKY_HORIZON: u16 = rgb(26, 34, 70);
const STAR: u16 = rgb(235, 240, 255);
const MOON: u16 = rgb(246, 242, 220);
const MOON_SHADOW: u16 = rgb(205, 200, 180);
const MOON_X: i32 = 286;
const MOON_Y: i32 = 30;

struct Star {
    x: i32,
    y: i32,
    brightness: f32, // 0..1
    speed: f32,      // twinkles per second, in radians
    phase: f32,
}

pub struct Sky {
    stars: Vec<Star>,
}

impl Sky {
    pub fn new(random: &mut Random) -> Sky {
        let stars = (0..STAR_COUNT)
            .map(|_| Star {
                x: random.range(0.0, 320.0) as i32,
                y: random.range(0.0, 120.0) as i32,
                brightness: random.range(0.3, 1.0),
                speed: random.range(1.0, 4.0),
                phase: random.range(0.0, std::f32::consts::TAU),
            })
            .collect();
        Sky { stars }
    }

    fn draw_moon(display: &mut Display) {
        display.fill_circle(MOON_X, MOON_Y, 18, MOON, 14);
        display.fill_circle(MOON_X, MOON_Y, 14, MOON, 26);
        display.fill_circle(MOON_X, MOON_Y, 10, MOON, 255);
        // A few soft craters.
        display.fill_circle(MOON_X - 3, MOON_Y - 2, 2, MOON_SHADOW, 160);
        display.fill_circle(MOON_X + 4, MOON_Y + 3, 3, MOON_SHADOW, 120);
        display.fill_circle(MOON_X + 2, MOON_Y - 5, 1, MOON_SHADOW, 150);
    }

    /// `time` in seconds since the start.
    pub fn draw(&self, display: &mut Display, time: f32) {
        let width = display.width() as i32;
        let height = display.height() as i32;
        for y in 0..height {
            display.fill_rect(0, y, width, 1, blend(SKY_TOP, SKY_HORIZON, (y * 255 / height) as u8));
        }
        for star in &self.stars {
            let twinkle = 0.55 + 0.45 * (time * star.speed + star.phase).sin();
            let alpha = (star.brightness * twinkle * 255.0) as u8;
            display.blend_pixel(star.x, star.y, STAR, alpha);
            if star.brightness > 0.85 && twinkle > 0.8 {
                // The brightest stars get a small cross.
                for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    display.blend_pixel(star.x + dx, star.y + dy, STAR, alpha / 3);
                }
            }
        }
        Sky::draw_moon(display);
    }
}
