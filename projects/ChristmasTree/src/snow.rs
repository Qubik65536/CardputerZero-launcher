// SPDX-FileCopyrightText: 2026 M5Stack Technology CO LTD
// SPDX-License-Identifier: MIT

//! Falling snow, as glowing particles like the tree. Far flakes are small, dim and
//! slow; near ones are bigger, brighter and faster. Each sways, the wind slowly
//! changes, and a flake that reaches the ground rests there glinting for a few
//! seconds before it melts away. Nearer flakes land lower on the screen, as the
//! ground comes towards us.

use std::f32::consts::TAU;

use crate::display::Display;
use crate::random::Random;

const WIDTH: f32 = 320.0;
const MAX_FLAKES: usize = 260;
/// How much snow falls: a name and how many flakes are in the air.
const LEVELS: [(&str, usize); 3] = [("Off", 0), ("Light", 110), ("Heavy", MAX_FLAKES)];
const DEFAULT_LEVEL: usize = 1;
const FLAKE: (f32, f32, f32) = (225.0, 235.0, 255.0);
const MAX_SETTLED: usize = 400;

struct Flake {
    x: f32,
    y: f32,
    speed: f32, // pixels per second
    sway: f32,  // pixels per second
    phase: f32,
    near: bool,
    ground: f32, // the screen line where it lands
}

impl Flake {
    fn new(random: &mut Random, y: f32) -> Flake {
        let near = random.unit() < 0.3;
        Flake {
            x: random.range(0.0, WIDTH),
            y,
            speed: if near { random.range(26.0, 42.0) } else { random.range(9.0, 20.0) },
            sway: random.range(3.0, 11.0),
            phase: random.range(0.0, TAU),
            near,
            ground: if near { random.range(150.0, 169.0) } else { random.range(126.0, 150.0) },
        }
    }
}

/// A flake resting on the ground, melting.
struct Settled {
    x: f32,
    y: f32,
    life: f32, // seconds left
    max_life: f32,
    near: bool,
}

/// A near flake: a soft 3x3 ball of light, bigger than any star.
fn draw_near_flake(display: &mut Display, x: f32, y: f32, color: (f32, f32, f32), strength: f32) {
    let (x, y) = (x as i32, y as i32);
    for dy in -1..=1 {
        for dx in -1..=1 {
            let weight = match dx * dx + dy * dy {
                0 => 1.0,
                1 => 0.55,
                _ => 0.25,
            } * strength;
            display.add_light(x + dx, y + dy, color.0 * weight, color.1 * weight, color.2 * weight);
        }
    }
}

pub struct Snow {
    flakes: Vec<Flake>,
    settled: Vec<Settled>,
    level: usize,
    wind: f32,
}

impl Snow {
    pub fn new(random: &mut Random) -> Snow {
        let flakes = (0..MAX_FLAKES)
            .map(|_| {
                let y = random.range(-170.0, 160.0); // spread out, so it is snowing from the start
                Flake::new(random, y)
            })
            .collect();
        Snow { flakes, settled: Vec::new(), level: DEFAULT_LEVEL, wind: 0.0 }
    }

    /// Switch to the next amount of snow; returns its name.
    pub fn next_level(&mut self) -> &'static str {
        self.level = (self.level + 1) % LEVELS.len();
        LEVELS[self.level].0
    }

    fn active(&self) -> usize {
        LEVELS[self.level].1
    }

    pub fn update(&mut self, dt: f32, time: f32, random: &mut Random) {
        self.wind = 6.0 * (time * 0.13).sin();
        for index in 0..self.active() {
            let wind = self.wind;
            let flake = &mut self.flakes[index];
            flake.y += flake.speed * dt;
            flake.x = (flake.x + (wind + flake.sway * (time * 1.6 + flake.phase).cos()) * dt).rem_euclid(WIDTH);
            if flake.y >= flake.ground {
                if self.settled.len() < MAX_SETTLED {
                    let life = random.range(2.0, 5.0);
                    self.settled.push(Settled { x: flake.x, y: flake.ground, life, max_life: life, near: flake.near });
                }
                self.flakes[index] = Flake::new(random, -2.0);
            }
        }
        for settled in &mut self.settled {
            settled.life -= dt;
        }
        self.settled.retain(|settled| settled.life > 0.0);
    }

    /// `tint` is the tree's color; the snow takes a little of it.
    pub fn draw(&self, display: &mut Display, time: f32, tint: (f32, f32, f32)) {
        let color = (FLAKE.0 * 0.9 + tint.0 * 0.1, FLAKE.1 * 0.9 + tint.1 * 0.1, FLAKE.2 * 0.9 + tint.2 * 0.1);
        for flake in &self.flakes[..self.active()] {
            if flake.near {
                draw_near_flake(display, flake.x, flake.y, color, 0.9);
            } else {
                display.glow(flake.x, flake.y, color, 0.5);
            }
        }
        for settled in &self.settled {
            let melt = settled.life / settled.max_life;
            let glint = 0.7 + 0.3 * (time * 5.0 + settled.x).sin();
            display.glow(settled.x, settled.y, color, melt * glint * if settled.near { 0.6 } else { 0.3 });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Snow, LEVELS, MAX_SETTLED};
    use crate::random::Random;

    #[test]
    fn levels_cycle() {
        let mut snow = Snow::new(&mut Random::new(3));
        let names: Vec<_> = (0..LEVELS.len()).map(|_| snow.next_level()).collect();
        assert_eq!(names, ["Heavy", "Off", "Light"]);
    }

    #[test]
    fn flakes_land_and_melt() {
        let mut random = Random::new(3);
        let mut snow = Snow::new(&mut random);
        snow.next_level(); // heavy
        for step in 0..600 {
            snow.update(0.05, step as f32 * 0.05, &mut random); // 30 seconds
        }
        assert!(!snow.settled.is_empty() && snow.settled.len() <= MAX_SETTLED);
        assert!(snow.flakes.iter().all(|flake| flake.y < flake.ground));
    }
}
