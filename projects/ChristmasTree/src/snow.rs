// SPDX-FileCopyrightText: 2026 M5Stack Technology CO LTD
// SPDX-License-Identifier: MIT

//! Falling snow and the snow bank it lands on. Small, slow flakes are far away and
//! fall behind the tree; big, fast ones fall in front of it. Each flake sways, the wind
//! slowly changes, and flakes that reach the ground pile up into drifts that melt
//! away again over time.

use std::f32::consts::TAU;

use crate::display::{rgb, Display};
use crate::random::Random;

const WIDTH: usize = 320;
const MAX_FLAKES: usize = 240;
const DEFAULT_FLAKES: usize = 140;
const FLAKE_STEP: usize = 40;
const GROUND_Y: f32 = 152.0;
const MAX_DRIFT: f32 = 8.0; // pixels of settled snow
const SETTLE: f32 = 0.35; // pixels added where a flake lands
const MELT: f32 = 0.12; // pixels per second
const FLAKE: u16 = rgb(240, 246, 255);
const BANK_TOP: (u8, u8, u8) = (238, 244, 255);
const BANK_BOTTOM: (u8, u8, u8) = (150, 170, 210);

struct Flake {
    x: f32,
    y: f32,
    speed: f32, // pixels per second
    sway: f32,  // pixels per second
    phase: f32,
    near: bool, // big and in front of the tree
}

impl Flake {
    fn new(random: &mut Random, y: f32) -> Flake {
        let near = random.unit() < 0.3;
        Flake {
            x: random.range(0.0, WIDTH as f32),
            y,
            speed: if near { random.range(28.0, 46.0) } else { random.range(10.0, 24.0) },
            sway: random.range(4.0, 12.0),
            phase: random.range(0.0, TAU),
            near,
        }
    }
}

/// The ground's gentle hills, before any snow lands.
fn hill(x: f32) -> f32 {
    3.0 * (x * 0.031).sin() + 2.0 * (x * 0.067 + 1.0).sin()
}

/// Mix two colors: `amount` 0 = `from`, 1 = `to`.
fn mix(from: (u8, u8, u8), to: (u8, u8, u8), amount: f32) -> u16 {
    let channel = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * amount) as u8;
    rgb(channel(from.0, to.0), channel(from.1, to.1), channel(from.2, to.2))
}

pub struct Snow {
    flakes: Vec<Flake>,
    active: usize,
    drifts: Vec<f32>, // settled snow per screen column
    wind: f32,
}

impl Snow {
    pub fn new(random: &mut Random) -> Snow {
        let flakes = (0..MAX_FLAKES)
            .map(|_| {
                let y = random.range(-170.0, 150.0); // spread out, so it is snowing from the start
                Flake::new(random, y)
            })
            .collect();
        Snow { flakes, active: DEFAULT_FLAKES, drifts: vec![0.0; WIDTH], wind: 0.0 }
    }

    /// More snow (positive `steps`) or less; returns how many flakes now fall.
    pub fn change(&mut self, steps: i32) -> usize {
        self.active = (self.active as i32 + steps * FLAKE_STEP as i32).clamp(0, MAX_FLAKES as i32) as usize;
        self.active
    }

    /// Top of the snow bank at column `x`.
    fn surface(&self, x: usize) -> f32 {
        GROUND_Y - hill(x as f32) - self.drifts[x]
    }

    /// Pile up snow where a flake lands, spread a little to the neighbours.
    fn settle(&mut self, x: usize) {
        for (offset, share) in [(-1, 0.25), (0, 0.5), (1, 0.25)] {
            let column = (x as i32 + offset).rem_euclid(WIDTH as i32) as usize;
            self.drifts[column] = (self.drifts[column] + SETTLE * share * 2.0).min(MAX_DRIFT);
        }
    }

    pub fn update(&mut self, dt: f32, time: f32, random: &mut Random) {
        self.wind = 7.0 * (time * 0.15).sin();
        for index in 0..self.active {
            let wind = self.wind;
            let flake = &mut self.flakes[index];
            flake.y += flake.speed * dt;
            flake.x = (flake.x + (wind + flake.sway * (time * 1.7 + flake.phase).cos()) * dt).rem_euclid(WIDTH as f32);
            let (column, y) = (flake.x as usize % WIDTH, flake.y);
            if y >= self.surface(column) {
                self.settle(column);
                self.flakes[index] = Flake::new(random, -2.0);
            }
        }
        for drift in &mut self.drifts {
            *drift = (*drift - MELT * dt).max(0.0);
        }
    }

    /// Flakes far away (`near` false, behind the tree) or near (in front of it).
    pub fn draw_flakes(&self, display: &mut Display, near: bool) {
        for flake in self.flakes[..self.active].iter().filter(|flake| flake.near == near) {
            let (x, y) = (flake.x as i32, flake.y as i32);
            if near {
                display.fill_circle(x, y, 1, FLAKE, 230);
            } else {
                display.blend_pixel(x, y, FLAKE, 170);
            }
        }
    }

    /// The snow bank, lighter on top and bluer in the shade below.
    pub fn draw_ground(&self, display: &mut Display) {
        let height = display.height() as f32;
        for x in 0..WIDTH {
            let top = self.surface(x);
            for y in top as i32..height as i32 {
                let depth = ((y as f32 - top) / (height - top).max(1.0)).clamp(0.0, 1.0);
                display.set_pixel(x as i32, y, mix(BANK_TOP, BANK_BOTTOM, depth));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Snow, MAX_DRIFT, MAX_FLAKES};
    use crate::random::Random;

    #[test]
    fn snow_amount_stays_in_range() {
        let mut snow = Snow::new(&mut Random::new(3));
        assert_eq!(snow.change(100), MAX_FLAKES);
        assert_eq!(snow.change(-100), 0);
    }

    #[test]
    fn drifts_pile_up_but_stay_capped() {
        let mut snow = Snow::new(&mut Random::new(3));
        for _ in 0..1000 {
            snow.settle(10);
        }
        assert!(snow.drifts.iter().all(|drift| *drift <= MAX_DRIFT));
        assert!(snow.drifts[10] == MAX_DRIFT && snow.drifts[9] > 0.0 && snow.drifts[11] > 0.0);
    }
}
