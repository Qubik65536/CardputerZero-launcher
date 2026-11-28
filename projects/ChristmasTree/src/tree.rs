// SPDX-FileCopyrightText: 2026 M5Stack Technology CO LTD
// SPDX-License-Identifier: MIT

//! The tree, made entirely of particles: a slowly turning 3D cone of needles around
//! a trunk of bark particles, a strand of twinkling lights flowing up a spiral,
//! ornaments, glints, and a star of gold particles that throws sparks. There are no
//! filled shapes: every part is points (some drawn as a soft 3x3 splat).
//!
//! Heights `t` run from 0 (bottom of the branches) to 1 (top). A point on the tree
//! is its height, its distance from the trunk and its angle around it; each frame
//! those are turned by the spin angle and projected to the screen. Points facing us
//! ("depth" near 1) are bright and drawn last, points behind the trunk are dim and
//! drawn first, and points deep inside the branches are darker than the tips.

use std::f32::consts::TAU;

use crate::display::{blend, rgb, Display, WHITE};
use crate::random::Random;

const CENTER_X: f32 = 160.0;
const BASE_Y: f32 = 146.0;
const HEIGHT: f32 = 116.0;
const RADIUS: f32 = 58.0;
/// How much nearer points sit lower on the screen: we look at the tree slightly from above.
const TILT: f32 = 0.18;
const TIERS: f32 = 5.0;
const NEEDLE_COUNT: usize = 5200;
const BARK_COUNT: usize = 320;
const TRUNK_RADIUS: f32 = 6.0;
const TRUNK_BOTTOM: f32 = -0.07; // below the lowest branches, in tree heights
const TRUNK_TOP: f32 = 0.08;
const LIGHT_COUNT: usize = 72;
const LIGHT_TURNS: f32 = 5.0;
const LIGHT_FLOW: f32 = 0.02; // how fast the strand moves up, in tree heights per second
const ORNAMENT_COUNT: usize = 16;
const STAR_PARTICLES: usize = 170;
const HALO_PARTICLES: usize = 70;
const STAR_OUTER: f32 = 9.5;
const STAR_INNER: f32 = 3.9;
const SPARKS_PER_SECOND: f32 = 60.0;
const GLINTS_PER_SECOND: f32 = 8.0;
const GLINT_LIFE: f32 = 0.35;
const SPARK_GRAVITY: f32 = 22.0; // pixels per second squared
const DEFAULT_SPIN: f32 = 0.6; // radians per second
const MAX_SPIN: f32 = 3.0;

type Rgb = (u8, u8, u8);

const NEEDLE_GREENS: [Rgb; 5] = [(24, 118, 52), (34, 139, 64), (46, 160, 78), (20, 96, 46), (70, 176, 92)];
const SNOW_TIP: Rgb = (226, 236, 252);
const BARK: [Rgb; 3] = [(96, 60, 34), (118, 76, 44), (70, 44, 24)];
const STAR_GOLD: u16 = rgb(255, 214, 90);
const STAR_CORE: u16 = rgb(255, 248, 210);
const ORNAMENT_COLORS: [Rgb; 4] = [(220, 40, 52), (240, 190, 60), (60, 112, 232), (205, 212, 224)];

/// Light strand color schemes: a name and the colors that repeat along the strand.
const SCHEMES: [(&str, &[Rgb]); 4] = [
    ("Classic", &[(255, 64, 64), (255, 204, 64), (72, 224, 96), (84, 150, 255), (232, 96, 255)]),
    ("Warm white", &[(255, 214, 150)]),
    ("Icy blue", &[(140, 200, 255), (226, 240, 255)]),
    ("Candy", &[(255, 52, 72), (255, 240, 240)]),
];

/// Radius of the tree's outline at height `t`: a cone made of tiers of branches,
/// each wider at its bottom than at its top.
pub fn outline(t: f32) -> f32 {
    let tier = 1.0 - (t * TIERS).fract(); // 1 at the bottom of a tier, 0 at its top
    RADIUS * (1.0 - t) * (0.68 + 0.32 * tier)
}

/// Scale a color by `brightness` (0..1, may go a little above 1 to whiten).
fn shade((red, green, blue): Rgb, brightness: f32) -> u16 {
    let scale = |channel: u8| (channel as f32 * brightness).clamp(0.0, 255.0) as u8;
    rgb(scale(red), scale(green), scale(blue))
}

/// Draw one particle at (x, y) with opacity `alpha` (0..1). `spread` 1 is a single
/// pixel, 2 adds a soft cross around it, 3 a soft 3x3 splat with a faint halo.
fn splat(display: &mut Display, x: f32, y: f32, color: u16, alpha: f32, spread: u8) {
    let (x, y) = (x as i32, y as i32);
    let level = |fraction: f32| (alpha * fraction * 255.0).clamp(0.0, 255.0) as u8;
    display.blend_pixel(x, y, color, level(1.0));
    if spread >= 2 {
        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            display.blend_pixel(x + dx, y + dy, color, level(0.45));
        }
    }
    if spread >= 3 {
        for (dx, dy) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
            display.blend_pixel(x + dx, y + dy, color, level(0.25));
        }
        for (dx, dy) in [(-2, 0), (2, 0), (0, -2), (0, 2)] {
            display.blend_pixel(x + dx, y + dy, color, level(0.12));
        }
    }
}

/// Is (x, y) inside the polygon? (Even-odd rule: count edge crossings of a ray.)
fn inside(polygon: &[(f32, f32)], x: f32, y: f32) -> bool {
    let mut result = false;
    let mut previous = polygon[polygon.len() - 1];
    for &point in polygon {
        if (point.1 > y) != (previous.1 > y) && x < (previous.0 - point.0) * (y - point.1) / (previous.1 - point.1) + point.0
        {
            result = !result;
        }
        previous = point;
    }
    result
}

/// The ten corners of a five-pointed star around (0, 0), pointing up.
fn star_corners() -> Vec<(f32, f32)> {
    (0..10)
        .map(|index| {
            let radius = if index % 2 == 0 { STAR_OUTER } else { STAR_INNER };
            let angle = -TAU / 4.0 + index as f32 * TAU / 10.0;
            (radius * angle.cos(), radius * angle.sin())
        })
        .collect()
}

/// Where a point of the tree lands on the screen, and how much it faces us.
#[derive(Clone, Copy)]
struct Projected {
    x: f32,
    y: f32,
    depth: f32, // -1 (behind the trunk) .. 1 (facing us)
}

/// A point on the tree's surface or inside it, turned by the spin.
struct Spot {
    t: f32,
    radius: f32,
    cos: f32, // of its angle around the trunk
    sin: f32,
}

impl Spot {
    fn new(t: f32, radius: f32, angle: f32) -> Spot {
        Spot { t, radius, cos: angle.cos(), sin: angle.sin() }
    }

    fn project(&self, spin_cos: f32, spin_sin: f32) -> Projected {
        // Rotate by the spin angle: cos(a + b) and sin(a + b) without calling cos/sin again.
        let cos = self.cos * spin_cos - self.sin * spin_sin;
        let sin = self.sin * spin_cos + self.cos * spin_sin;
        let z = self.radius * sin;
        Projected { x: CENTER_X + self.radius * cos, y: BASE_Y - self.t * HEIGHT + z * TILT, depth: sin }
    }
}

/// A needle or a bark particle.
struct Needle {
    spot: Spot,
    color: Rgb,
    outer: f32, // 0 at the trunk .. 1 at the tip of a branch: inner ones are in shadow
    phase: f32,
}

struct Ornament {
    spot: Spot,
    color: Rgb,
}

/// A particle of the star, at (x, y) from its center before the star sways.
struct StarParticle {
    x: f32,
    y: f32,
    phase: f32,
}

/// A faint particle circling the star.
struct HaloParticle {
    angle: f32,
    radius: f32,
    speed: f32, // radians per second
    alpha: f32,
}

struct Spark {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32, // seconds left
    max_life: f32,
}

struct Glint {
    needle: usize,
    life: f32,
}

pub struct Tree {
    needles: Vec<Needle>, // NEEDLE_COUNT needles, then the bark
    ornaments: Vec<Ornament>,
    light_phases: Vec<f32>,
    star: Vec<StarParticle>,
    halo: Vec<HaloParticle>,
    sparks: Vec<Spark>,
    glints: Vec<Glint>,
    angle: f32,
    spin: f32,
    paused: bool,
    scheme: usize,
    spark_budget: f32,
    glint_budget: f32,
    projected: Vec<Projected>, // this frame's needle positions, in needle order
}

fn make_needles(random: &mut Random) -> Vec<Needle> {
    let mut needles: Vec<Needle> = (0..NEEDLE_COUNT)
        .map(|_| {
            // More needles low down, where the tree is wider; most towards the tips.
            let t = 1.0 - random.unit().sqrt();
            let edge = outline(t);
            let outer = random.unit().powf(0.4);
            let snowy = outer > 0.85 && random.unit() < 0.08;
            let color = if snowy { SNOW_TIP } else { NEEDLE_GREENS[random.index(NEEDLE_GREENS.len())] };
            Needle { spot: Spot::new(t, edge * outer, random.range(0.0, TAU)), color, outer, phase: random.range(0.0, TAU) }
        })
        .collect();
    needles.extend((0..BARK_COUNT).map(|_| {
        let t = random.range(TRUNK_BOTTOM, TRUNK_TOP);
        let outer = random.unit().powf(0.3);
        let spot = Spot::new(t, TRUNK_RADIUS * outer, random.range(0.0, TAU));
        Needle { spot, color: BARK[random.index(BARK.len())], outer, phase: random.range(0.0, TAU) }
    }));
    needles
}

fn make_star(random: &mut Random) -> Vec<StarParticle> {
    let corners = star_corners();
    let mut particles = Vec::with_capacity(STAR_PARTICLES);
    while particles.len() < STAR_PARTICLES {
        let (x, y) = (random.range(-STAR_OUTER, STAR_OUTER), random.range(-STAR_OUTER, STAR_OUTER));
        if inside(&corners, x, y) {
            particles.push(StarParticle { x, y, phase: random.range(0.0, TAU) });
        }
    }
    particles
}

impl Tree {
    pub fn new(random: &mut Random) -> Tree {
        let needles = make_needles(random);
        let ornaments = (0..ORNAMENT_COUNT)
            .map(|index| {
                let t = random.range(0.08, 0.78);
                let color = ORNAMENT_COLORS[index % ORNAMENT_COLORS.len()];
                Ornament { spot: Spot::new(t, outline(t) * 0.95, random.range(0.0, TAU)), color }
            })
            .collect();
        let light_phases = (0..LIGHT_COUNT).map(|_| random.range(0.0, TAU)).collect();
        let star = make_star(random);
        let halo = (0..HALO_PARTICLES)
            .map(|_| HaloParticle {
                angle: random.range(0.0, TAU),
                radius: random.range(STAR_OUTER, STAR_OUTER + 8.0),
                speed: random.range(-0.8, 0.8),
                alpha: random.range(0.15, 0.45),
            })
            .collect();
        Tree {
            needles,
            ornaments,
            light_phases,
            star,
            halo,
            sparks: Vec::new(),
            glints: Vec::new(),
            angle: 0.0,
            spin: DEFAULT_SPIN,
            paused: false,
            scheme: 0,
            spark_budget: 0.0,
            glint_budget: 0.0,
            projected: Vec::with_capacity(NEEDLE_COUNT + BARK_COUNT),
        }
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

    /// Switch to the next light scheme; returns its name.
    pub fn next_scheme(&mut self) -> &'static str {
        self.scheme = (self.scheme + 1) % SCHEMES.len();
        SCHEMES[self.scheme].0
    }

    fn star_position() -> (f32, f32) {
        (CENTER_X, BASE_Y - HEIGHT - 4.0)
    }

    fn emit_sparks(&mut self, dt: f32, random: &mut Random) {
        self.spark_budget += SPARKS_PER_SECOND * dt;
        let (star_x, star_y) = Tree::star_position();
        while self.spark_budget >= 1.0 {
            self.spark_budget -= 1.0;
            let direction = random.range(0.0, TAU);
            let speed = random.range(8.0, 38.0);
            let life = random.range(0.6, 1.6);
            self.sparks.push(Spark {
                x: star_x + direction.cos() * 3.0,
                y: star_y + direction.sin() * 3.0,
                vx: direction.cos() * speed,
                vy: direction.sin() * speed - 10.0,
                life,
                max_life: life,
            });
        }
        for spark in &mut self.sparks {
            spark.x += spark.vx * dt;
            spark.y += spark.vy * dt;
            spark.vy += SPARK_GRAVITY * dt;
            spark.vx *= 1.0 - 0.8 * dt; // air drag
            spark.life -= dt;
        }
        self.sparks.retain(|spark| spark.life > 0.0);
    }

    fn emit_glints(&mut self, dt: f32, random: &mut Random) {
        self.glint_budget += GLINTS_PER_SECOND * dt;
        while self.glint_budget >= 1.0 {
            self.glint_budget -= 1.0;
            self.glints.push(Glint { needle: random.index(NEEDLE_COUNT), life: GLINT_LIFE });
        }
        for glint in &mut self.glints {
            glint.life -= dt;
        }
        self.glints.retain(|glint| glint.life > 0.0);
    }

    /// Advance the animation by `dt` seconds.
    pub fn update(&mut self, dt: f32, random: &mut Random) {
        if !self.paused {
            self.angle = (self.angle + self.spin * dt) % TAU;
        }
        let (spin_sin, spin_cos) = self.angle.sin_cos();
        self.projected.clear();
        self.projected.extend(self.needles.iter().map(|needle| needle.spot.project(spin_cos, spin_sin)));
        for particle in &mut self.halo {
            particle.angle = (particle.angle + particle.speed * dt) % TAU;
        }
        self.emit_sparks(dt, random);
        self.emit_glints(dt, random);
    }

    /// Needles and bark on one side of the trunk: `front` false = behind it.
    fn draw_needles(&self, display: &mut Display, time: f32, front: bool) {
        for (needle, point) in self.needles.iter().zip(&self.projected) {
            if (point.depth >= 0.0) != front {
                continue;
            }
            let facing = (point.depth + 1.0) / 2.0;
            let shimmer = 0.92 + 0.08 * (time * 2.0 + needle.phase).sin();
            let shadow = 0.45 + 0.55 * needle.outer; // deep inside the branches is darker
            let brightness = (0.4 + 0.8 * facing) * shimmer * shadow;
            let color = shade(needle.color, brightness);
            if front && needle.outer > 0.8 && point.depth > 0.4 {
                // The tips facing us are a touch bigger, so the tree reads as full.
                splat(display, point.x, point.y, color, 1.0, 2);
            } else {
                display.set_pixel(point.x as i32, point.y as i32, color);
            }
        }
    }

    /// Light number `index` along the strand: its position and color right now.
    fn light(&self, index: usize, time: f32, spin_cos: f32, spin_sin: f32) -> (Projected, Rgb) {
        let along = (index as f32 / LIGHT_COUNT as f32 + time * LIGHT_FLOW).fract();
        let t = 0.03 + along * 0.9;
        let spot = Spot::new(t, outline(t) + 1.5, along * LIGHT_TURNS * TAU);
        let colors = SCHEMES[self.scheme].1;
        (spot.project(spin_cos, spin_sin), colors[index % colors.len()])
    }

    fn draw_lights(&self, display: &mut Display, time: f32, front: bool) {
        let (spin_sin, spin_cos) = self.angle.sin_cos();
        for (index, phase) in self.light_phases.iter().enumerate() {
            let (point, color) = self.light(index, time, spin_cos, spin_sin);
            if (point.depth >= 0.0) != front {
                continue;
            }
            let twinkle = 0.7 + 0.3 * (time * 4.0 + phase).sin();
            let visibility = if front { 1.0 } else { 0.3 }; // behind the needles
            let glow = shade(color, 1.15);
            // A bright particle inside two rings of glow particles.
            for (radius, count, alpha) in [(1.6, 6, 0.7), (3.0, 10, 0.3)] {
                for step in 0..count {
                    let angle = step as f32 * TAU / count as f32 + time;
                    let (x, y) = (point.x + radius * angle.cos(), point.y + radius * angle.sin());
                    splat(display, x, y, glow, alpha * twinkle * visibility, 1);
                }
            }
            splat(display, point.x, point.y, glow, twinkle * visibility, 2);
            splat(display, point.x, point.y, WHITE, 0.85 * twinkle * visibility, 1);
        }
    }

    fn draw_ornaments(&self, display: &mut Display, front: bool) {
        let (spin_sin, spin_cos) = self.angle.sin_cos();
        for ornament in &self.ornaments {
            let point = ornament.spot.project(spin_cos, spin_sin);
            if (point.depth >= 0.0) != front {
                continue;
            }
            let brightness = 0.35 + 0.65 * (point.depth + 1.0) / 2.0;
            // A bauble: a small ball of particles, lit from the top left, with a
            // white highlight particle.
            let (x, y) = (point.x as i32, point.y as i32);
            for dy in -2..=2 {
                for dx in -2..=2 {
                    if dx * dx + dy * dy > 5 {
                        continue;
                    }
                    let light = 1.0 - (dx + dy) as f32 * 0.12;
                    display.set_pixel(x + dx, y + dy, shade(ornament.color, brightness * light));
                }
            }
            if front {
                display.blend_pixel(x - 1, y - 1, WHITE, (230.0 * brightness) as u8);
            }
        }
    }

    fn draw_glints(&self, display: &mut Display) {
        for glint in &self.glints {
            let point = self.projected[glint.needle];
            if point.depth >= 0.0 {
                splat(display, point.x, point.y, WHITE, glint.life / GLINT_LIFE, 2);
            }
        }
    }

    /// The star: particles filling a five-pointed star that sways a little, brighter
    /// towards its center, with a halo of faint particles circling it.
    fn draw_star(&self, display: &mut Display, time: f32) {
        let (cx, cy) = Tree::star_position();
        let pulse = 0.75 + 0.25 * (time * 2.5).sin();
        for particle in &self.halo {
            let (x, y) = (cx + particle.radius * particle.angle.cos(), cy + particle.radius * particle.angle.sin());
            splat(display, x, y, STAR_GOLD, particle.alpha * pulse, 1);
        }
        let (sway_sin, sway_cos) = (0.12 * (time * 1.3).sin()).sin_cos();
        for particle in &self.star {
            let x = cx + particle.x * sway_cos - particle.y * sway_sin;
            let y = cy + particle.x * sway_sin + particle.y * sway_cos;
            let center = 1.0 - (particle.x.hypot(particle.y) / STAR_OUTER).min(1.0);
            let color = blend(STAR_GOLD, STAR_CORE, (center * 255.0) as u8);
            let twinkle = 0.8 + 0.2 * (time * 5.0 + particle.phase).sin();
            splat(display, x, y, color, twinkle, if center > 0.5 { 2 } else { 1 });
        }
    }

    fn draw_sparks(&self, display: &mut Display) {
        for spark in &self.sparks {
            let fresh = spark.life / spark.max_life; // 1 when born, 0 when gone
            let color = blend(STAR_GOLD, WHITE, (fresh * 200.0) as u8);
            splat(display, spark.x, spark.y, color, fresh, if fresh > 0.6 { 2 } else { 1 });
        }
    }

    /// Draw the tree, back to front.
    pub fn draw(&self, display: &mut Display, time: f32) {
        self.draw_lights(display, time, false);
        self.draw_ornaments(display, false);
        self.draw_needles(display, time, false);
        self.draw_needles(display, time, true);
        self.draw_glints(display);
        self.draw_ornaments(display, true);
        self.draw_lights(display, time, true);
        self.draw_star(display, time);
        self.draw_sparks(display);
    }
}

#[cfg(test)]
mod tests {
    use super::{inside, outline, star_corners, RADIUS};

    #[test]
    fn the_outline_is_a_tiered_cone() {
        assert!((outline(0.0) - RADIUS).abs() < 0.01);
        assert!(outline(0.999) < 1.0);
        // Each tier is wider at its bottom than just below the next tier starts.
        assert!(outline(0.2) > outline(0.199));
        // Overall it narrows towards the top.
        assert!(outline(0.1) > outline(0.5) && outline(0.5) > outline(0.9));
    }

    #[test]
    fn star_particles_fill_the_star() {
        let star = star_corners();
        assert!(inside(&star, 0.0, 0.0)); // center
        assert!(inside(&star, 0.0, -8.0)); // up into the top point
        assert!(!inside(&star, 0.0, 8.0)); // between the two lower points
        assert!(!inside(&star, 9.0, 9.0)); // outside
    }
}
