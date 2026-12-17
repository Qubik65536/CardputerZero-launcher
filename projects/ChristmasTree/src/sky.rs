// SPDX-FileCopyrightText: 2026 M5Stack Technology CO LTD
// SPDX-License-Identifier: MIT

//! The night behind the tree: black, with faint star particles and a few brighter
//! ones that twinkle, tinted a little towards the tree's color, and now and then a
//! shooting star streaking across with a fading trail.

use crate::display::{Display, BLACK};
use crate::random::Random;

const STAR_COUNT: usize = 170;
const BRIGHT_STAR_COUNT: usize = 14;
const SHOT_GAP: (f32, f32) = (3.0, 9.0); // seconds between shooting stars
const TRAIL_POINTS: usize = 18;
const TRAIL_SPACING: f32 = 0.012; // seconds of flight between trail points

struct Star {
    x: f32,
    y: f32,
    brightness: f32, // 0..1
    bright: bool,    // one of the few big ones
    speed: f32,      // twinkle speed, radians per second
    phase: f32,
}

/// A shooting star: its head, its velocity, and how long it has left.
struct Shot {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
    max_life: f32,
}

impl Shot {
    fn new(random: &mut Random) -> Shot {
        let direction = if random.unit() < 0.5 { -1.0 } else { 1.0 };
        let (speed, angle) = (random.range(170.0, 240.0), random.range(0.3, 0.6)); // below the horizon
        let life = random.range(0.5, 0.9);
        Shot {
            x: random.range(20.0, 300.0),
            y: random.range(4.0, 50.0),
            vx: direction * speed * angle.cos(),
            vy: speed * angle.sin(),
            life,
            max_life: life,
        }
    }
}

pub struct Sky {
    stars: Vec<Star>,
    shot: Option<Shot>,
    next_shot: f32, // seconds until the next one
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
        Sky { stars, shot: None, next_shot: SHOT_GAP.0 }
    }

    pub fn update(&mut self, dt: f32, random: &mut Random) {
        if let Some(shot) = &mut self.shot {
            shot.x += shot.vx * dt;
            shot.y += shot.vy * dt;
            shot.life -= dt;
            if shot.life <= 0.0 {
                self.shot = None;
            }
        } else {
            self.next_shot -= dt;
            if self.next_shot <= 0.0 {
                self.shot = Some(Shot::new(random));
                self.next_shot = random.range(SHOT_GAP.0, SHOT_GAP.1);
            }
        }
    }

    /// The shooting star: a bright head and a trail of fading particles behind it.
    fn draw_shot(&self, display: &mut Display, color: (f32, f32, f32)) {
        let Some(shot) = &self.shot else { return };
        // Fade in quickly, fade out at the end.
        let fade = (shot.life / 0.25).min(1.0) * ((shot.max_life - shot.life) / 0.08).min(1.0);
        for point in 0..TRAIL_POINTS {
            let back = point as f32 * TRAIL_SPACING;
            let strength = (1.0 - point as f32 / TRAIL_POINTS as f32).powf(1.5) * fade;
            display.glow(shot.x - shot.vx * back, shot.y - shot.vy * back, color, strength);
        }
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
        self.draw_shot(display, color);
    }
}

#[cfg(test)]
mod tests {
    use super::Sky;
    use crate::random::Random;

    #[test]
    fn shooting_stars_come_and_go() {
        let mut random = Random::new(9);
        let mut sky = Sky::new(&mut random);
        let mut seen = 0;
        let mut was_flying = false;
        for _ in 0..(60 * 30) {
            sky.update(1.0 / 60.0, &mut random); // 30 seconds
            let flying = sky.shot.is_some();
            if flying && !was_flying {
                seen += 1;
            }
            was_flying = flying;
        }
        assert!((3..=12).contains(&seen), "{seen} shooting stars in 30 s");
    }
}
