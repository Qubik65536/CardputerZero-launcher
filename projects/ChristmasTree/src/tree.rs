// SPDX-FileCopyrightText: 2026 M5Stack Technology CO LTD
// SPDX-License-Identifier: MIT

//! The tree: a turning cloud of glowing particles. Most of them scatter around a
//! spiral ribbon that climbs a cone, a faint haze fills the cone, more spill out
//! across the ground in rings, a pulsing crown glows at the top, and sparkles drift
//! up off the ribbon. Fairy lights in Christmas colors sit along the ribbon, with a
//! wave of brightness chasing up the tree.
//!
//! Particles add their light to the screen instead of covering it, so where many
//! overlap (the ribbon, the crown) they glow towards white, like light does. That
//! also means the drawing order doesn't matter. Particles facing us are brighter
//! than those behind the trunk.
//!
//! A particle has a height `t` (0 at the ground, 1 at the top), a distance from the
//! trunk and an angle around it; each frame the angle is turned by the spin and the
//! point projected to the screen, looking at the tree slightly from above.

use std::f32::consts::TAU;

use crate::display::Display;
use crate::random::Random;

const CENTER_X: f32 = 160.0;
const BASE_Y: f32 = 130.0;
const HEIGHT: f32 = 108.0;
const RADIUS: f32 = 48.0;
/// How much nearer points sit lower on the screen: we look at the tree slightly from above.
const TILT: f32 = 0.3;
const TURNS: f32 = 7.0; // loops of the ribbon
const RIBBON_COUNT: usize = 3400;
const HAZE_COUNT: usize = 900;
const GROUND_COUNT: usize = 2600;
const CROWN_COUNT: usize = 240;
const GROUND_REACH: f32 = 165.0; // farthest a ground particle lies from the trunk
const SPARKLES_PER_SECOND: f32 = 30.0;
const DEFAULT_SPIN: f32 = 0.5; // radians per second
const MAX_SPIN: f32 = 3.0;
const MIN_SPREAD: f32 = 0.25;
const MAX_SPREAD: f32 = 2.5;
const LIGHT_COUNT: usize = 44;
const LIGHT_COLORS: [(f32, f32, f32); 5] =
    [(255.0, 70.0, 70.0), (255.0, 200.0, 80.0), (90.0, 230.0, 110.0), (90.0, 150.0, 255.0), (255.0, 235.0, 200.0)];
const CHASE_SPEED: f32 = 2.5; // radians per second of the brightness wave
const CHASE_WAVES: f32 = 18.0; // waves along the whole ribbon

type Rgb = (f32, f32, f32);

/// How a theme colors the particles (they whiten where they overlap).
#[derive(Clone, Copy)]
enum Paint {
    Solid(Rgb),
    /// From the first color at the ground to the second at the top.
    Gradient(Rgb, Rgb),
}

/// Color themes, in the order ENTER cycles through them.
const THEMES: [(&str, Paint); 6] = [
    ("Lavender", Paint::Solid((196.0, 150.0, 255.0))),
    ("Gold", Paint::Solid((255.0, 196.0, 100.0))),
    ("Ice", Paint::Solid((130.0, 196.0, 255.0))),
    ("Rose", Paint::Solid((255.0, 130.0, 190.0))),
    ("Mint", Paint::Solid((120.0, 240.0, 180.0))),
    ("Dusk", Paint::Gradient((86.0, 114.0, 139.0), (255.0, 126.0, 48.0))), // #56728B to #FF7E30
];

fn mix(from: Rgb, to: Rgb, amount: f32) -> Rgb {
    (from.0 + (to.0 - from.0) * amount, from.1 + (to.1 - from.1) * amount, from.2 + (to.2 - from.2) * amount)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Ribbon,
    Haze,
    Ground,
    Crown,
}

struct Particle {
    kind: Kind,
    t: f32,
    radius: f32, // distance from the trunk before the cloud spread is applied
    scatter: f32, // how far it strays from the ribbon, in standard deviations ...
    sigma: f32,   // ... of this many pixels (times the spread setting)
    lift: f32,    // pixels up or down from its height
    cos: f32,     // of its angle around the trunk
    sin: f32,
    brightness: f32,
    white: f32, // 0..1: how much whiter than the theme color
    phase: f32,
}

/// A sparkle drifting up from the ribbon, already in screen coordinates.
/// A fairy light on the ribbon.
struct Light {
    along: f32, // 0 at the bottom .. 1 at the top of the ribbon
    color: (f32, f32, f32),
    phase: f32,
}

struct Sparkle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32, // seconds left
    max_life: f32,
}

/// Where the ribbon is at `along` (0 at the bottom .. 1 at the top).
fn ribbon_point(along: f32) -> (f32, f32, f32) {
    let t = along * 0.96;
    (t, RADIUS * (1.0 - t), along * TURNS * TAU)
}

/// A position along the ribbon, more often low down where its loops are longer.
fn ribbon_along(random: &mut Random) -> f32 {
    loop {
        let along = random.unit();
        if random.unit() * 1.15 < (1.0 - along) + 0.15 {
            return along;
        }
    }
}

fn particle(kind: Kind, t: f32, radius: f32, angle: f32) -> Particle {
    Particle {
        kind,
        t,
        radius,
        scatter: 0.0,
        sigma: 0.0,
        lift: 0.0,
        cos: angle.cos(),
        sin: angle.sin(),
        brightness: 0.5,
        white: 0.0,
        phase: 0.0,
    }
}

/// A ribbon particle: `core` ones sit tight on the spiral and glow brightly, the
/// others form the softer cloud around it, which grows towards the bottom.
fn make_ribbon(random: &mut Random, core: bool) -> Particle {
    let (t, radius, angle) = ribbon_point(ribbon_along(random));
    let low = 1.0 - t; // 1 at the bottom, 0 at the top
    let mut ribbon = particle(Kind::Ribbon, t, radius, angle);
    ribbon.scatter = random.normal();
    if core {
        ribbon.sigma = 0.6 + 1.0 * low;
        ribbon.lift = random.normal() * (0.6 + 0.8 * low);
        ribbon.brightness = random.range(0.45, 0.85);
        ribbon.white = random.unit().powi(2) * 0.7;
    } else {
        ribbon.sigma = 2.0 + 7.0 * low;
        ribbon.lift = random.normal() * (1.5 + 4.0 * low);
        ribbon.brightness = random.range(0.15, 0.45);
        ribbon.white = random.unit().powi(3) * 0.4;
    }
    ribbon.phase = random.range(0.0, TAU);
    ribbon
}

fn make_haze(random: &mut Random) -> Particle {
    let t = 1.0 - random.unit().sqrt();
    let mut haze = particle(Kind::Haze, t, RADIUS * (1.0 - t) * random.unit().sqrt(), random.range(0.0, TAU));
    haze.brightness = random.range(0.1, 0.3);
    haze.phase = random.range(0.0, TAU);
    haze
}

fn make_ground(random: &mut Random, index: usize) -> Particle {
    let radius = if index.is_multiple_of(3) {
        // Rings around the foot of the tree, where the ribbon would go on spiralling.
        RADIUS * (1.05 + 0.3 * (index % 4) as f32) + random.normal() * 2.5
    } else {
        // A wide, fading spill of particles.
        (RADIUS * 0.6 - random.unit().ln() * 34.0).min(GROUND_REACH)
    };
    let mut ground = particle(Kind::Ground, 0.0, radius, random.range(0.0, TAU));
    let ring = index.is_multiple_of(3);
    ground.lift = random.normal() * if ring { 0.8 } else { 1.5 };
    let fade = (-(radius - RADIUS).max(0.0) / 70.0).exp();
    ground.brightness = if ring { 0.75 * fade } else { 0.5 * fade }.max(0.08);
    ground.white = random.unit().powi(3) * 0.4;
    ground.phase = random.range(0.0, TAU);
    ground
}

fn make_crown(random: &mut Random) -> Particle {
    let mut crown = particle(Kind::Crown, 1.0, random.normal().abs() * 3.2, random.range(0.0, TAU));
    crown.lift = random.normal() * 3.2 + 4.0;
    crown.brightness = random.range(0.4, 0.9);
    crown.white = random.range(0.2, 0.7);
    crown.phase = random.range(0.0, TAU);
    crown
}

pub struct Tree {
    particles: Vec<Particle>,
    sparkles: Vec<Sparkle>,
    angle: f32,
    spin: f32,
    paused: bool,
    spread: f32,
    theme: usize,
    sparkle_budget: f32,
    lights: Vec<Light>,
    lights_on: bool,
}

impl Tree {
    pub fn new(random: &mut Random) -> Tree {
        let mut particles = Vec::with_capacity(RIBBON_COUNT + HAZE_COUNT + GROUND_COUNT + CROWN_COUNT);
        particles.extend((0..RIBBON_COUNT).map(|index| make_ribbon(random, index % 5 < 2)));
        particles.extend((0..HAZE_COUNT).map(|_| make_haze(random)));
        particles.extend((0..GROUND_COUNT).map(|index| make_ground(random, index)));
        particles.extend((0..CROWN_COUNT).map(|_| make_crown(random)));
        Tree {
            particles,
            sparkles: Vec::new(),
            angle: 0.0,
            spin: DEFAULT_SPIN,
            paused: false,
            spread: 1.0,
            theme: 0,
            sparkle_budget: 0.0,
            lights: (0..LIGHT_COUNT)
                .map(|index| Light {
                    // Evenly along the ribbon, a little jittered, stopping below the crown.
                    along: ((index as f32 + random.range(0.2, 0.8)) / LIGHT_COUNT as f32) * 0.92,
                    color: LIGHT_COLORS[index % LIGHT_COLORS.len()],
                    phase: random.range(0.0, 0.8),
                })
                .collect(),
            lights_on: true,
        }
    }

    /// The current theme's color at height `t` (0 ground .. 1 top; a gradient theme
    /// changes along it, the others don't).
    pub fn color_at(&self, t: f32) -> Rgb {
        match THEMES[self.theme].1 {
            Paint::Solid(color) => color,
            Paint::Gradient(bottom, top) => mix(bottom, top, t.clamp(0.0, 1.0)),
        }
    }

    /// The current theme's middle color, for the rest of the scene.
    pub fn color(&self) -> Rgb {
        self.color_at(0.5)
    }

    /// Spin faster (positive `step`) or the other way; returns the new speed.
    pub fn change_spin(&mut self, step: f32) -> f32 {
        self.spin = (self.spin + step).clamp(-MAX_SPIN, MAX_SPIN);
        self.paused = false;
        self.spin
    }

    /// Stop or restart the spin; returns true if it is now spinning.
    pub fn toggle_spin(&mut self) -> bool {
        self.paused = !self.paused;
        !self.paused
    }

    /// A looser (positive `step`) or tighter cloud around the ribbon; returns the spread.
    pub fn change_spread(&mut self, step: f32) -> f32 {
        self.spread = (self.spread + step).clamp(MIN_SPREAD, MAX_SPREAD);
        self.spread
    }

    /// Switch to the next color theme; returns its name.
    /// Turn the fairy lights on or off; returns true if they are now on.
    pub fn toggle_lights(&mut self) -> bool {
        self.lights_on = !self.lights_on;
        self.lights_on
    }

    pub fn next_theme(&mut self) -> &'static str {
        self.theme = (self.theme + 1) % THEMES.len();
        THEMES[self.theme].0
    }

    /// Screen position of a particle and how much it faces us (-1 behind .. 1 front).
    fn project(&self, particle: &Particle, spin_cos: f32, spin_sin: f32) -> (f32, f32, f32) {
        // Rotate by the spin angle: cos(a + b) and sin(a + b) without calling cos/sin again.
        let cos = particle.cos * spin_cos - particle.sin * spin_sin;
        let sin = particle.sin * spin_cos + particle.cos * spin_sin;
        let radius = particle.radius + particle.scatter * particle.sigma * self.spread;
        let lift = if particle.kind == Kind::Crown { particle.lift } else { particle.lift * self.spread };
        let z = radius * sin;
        (CENTER_X + radius * cos, BASE_Y - particle.t * HEIGHT - lift + z * TILT, sin)
    }

    fn emit_sparkles(&mut self, dt: f32, random: &mut Random) {
        self.sparkle_budget += SPARKLES_PER_SECOND * dt;
        let (spin_sin, spin_cos) = self.angle.sin_cos();
        while self.sparkle_budget >= 1.0 {
            self.sparkle_budget -= 1.0;
            let source = &self.particles[random.index(RIBBON_COUNT)];
            let (x, y, depth) = self.project(source, spin_cos, spin_sin);
            if depth < 0.0 {
                continue; // only from the side facing us
            }
            let life = random.range(1.2, 2.8);
            self.sparkles.push(Sparkle {
                x,
                y,
                vx: random.normal() * 3.0,
                vy: -random.range(5.0, 14.0),
                life,
                max_life: life,
            });
        }
        for sparkle in &mut self.sparkles {
            sparkle.x += sparkle.vx * dt;
            sparkle.y += sparkle.vy * dt;
            sparkle.life -= dt;
        }
        self.sparkles.retain(|sparkle| sparkle.life > 0.0);
    }

    /// Advance the animation by `dt` seconds.
    pub fn update(&mut self, dt: f32, random: &mut Random) {
        if !self.paused {
            self.angle = (self.angle + self.spin * dt) % TAU;
        }
        self.emit_sparkles(dt, random);
    }

    /// The fairy lights: each a particle of its own color (painted over the ribbon,
    /// so the color stays true) with a soft halo of added light, brightened by a
    /// wave that chases up the ribbon, and dimmed when behind the trunk.
    fn draw_lights(&self, display: &mut Display, time: f32, spin_cos: f32, spin_sin: f32) {
        for light in &self.lights {
            let (t, radius, angle) = ribbon_point(light.along);
            let mut point = particle(Kind::Ribbon, t, radius + 2.0, angle); // just outside the ribbon
            point.lift = 1.0;
            let (x, y, depth) = self.project(&point, spin_cos, spin_sin);
            let wave = 0.5 + 0.5 * (time * CHASE_SPEED - light.along * CHASE_WAVES + light.phase).sin();
            let strength = (0.45 + 0.75 * wave * wave) * if depth >= 0.0 { 1.0 } else { 0.3 };
            let halo = strength * 0.3;
            for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0), (-2.0, 0.0), (2.0, 0.0), (0.0, -2.0), (0.0, 2.0)] {
                display.glow(x + dx, y + dy, light.color, halo);
            }
            let core = |scale: f32| (light.color.0 * scale, light.color.1 * scale, light.color.2 * scale);
            for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                display.put(x + dx, y + dy, core(strength * 0.8));
            }
            display.put(x, y, core(strength.min(1.0) + 0.15)); // a touch whiter in the middle
        }
    }

    pub fn draw(&self, display: &mut Display, time: f32) {
        let (spin_sin, spin_cos) = self.angle.sin_cos();
        let pulse = 0.8 + 0.2 * (time * 2.2).sin();
        for particle in &self.particles {
            let (x, y, depth) = self.project(particle, spin_cos, spin_sin);
            let facing = 0.4 + 0.6 * (depth + 1.0) / 2.0;
            let twinkle = 0.8 + 0.2 * (time * 3.0 + particle.phase).sin();
            let crown = if particle.kind == Kind::Crown { pulse } else { 1.0 };
            let base = self.color_at(particle.t);
            let whiten = |channel: f32| channel + (255.0 - channel) * particle.white;
            let color = (whiten(base.0), whiten(base.1), whiten(base.2));
            display.glow(x, y, color, particle.brightness * facing * twinkle * crown);
        }
        if self.lights_on {
            self.draw_lights(display, time, spin_cos, spin_sin);
        }
        for sparkle in &self.sparkles {
            let fade = sparkle.life / sparkle.max_life;
            let height = (BASE_Y - sparkle.y) / HEIGHT;
            display.glow(sparkle.x, sparkle.y, self.color_at(height), 0.8 * fade);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ribbon_point, Tree, MAX_SPREAD, MIN_SPREAD, RADIUS, TURNS};
    use crate::random::Random;
    use std::f32::consts::TAU;

    #[test]
    fn the_ribbon_spirals_up_a_cone() {
        let (t, radius, angle) = ribbon_point(0.0);
        assert!(t == 0.0 && (radius - RADIUS).abs() < 0.01 && angle == 0.0);
        let (t, radius, angle) = ribbon_point(1.0);
        assert!(t > 0.9 && radius < RADIUS * 0.1 && (angle - TURNS * TAU).abs() < 0.01);
    }

    #[test]
    fn the_dusk_gradient_runs_from_ground_to_top() {
        let mut tree = Tree::new(&mut Random::new(5));
        assert_eq!(tree.color_at(0.0), tree.color_at(1.0)); // Lavender: one color
        while tree.next_theme() != "Dusk" {}
        assert_eq!(tree.color_at(0.0), (86.0, 114.0, 139.0)); // #56728B
        assert_eq!(tree.color_at(1.0), (255.0, 126.0, 48.0)); // #FF7E30
        assert_eq!(tree.color_at(2.0), tree.color_at(1.0)); // above the top: still the top color
    }

    #[test]
    fn spread_stays_in_range() {
        let mut tree = Tree::new(&mut Random::new(5));
        assert_eq!(tree.change_spread(100.0), MAX_SPREAD);
        assert_eq!(tree.change_spread(-100.0), MIN_SPREAD);
    }
}
