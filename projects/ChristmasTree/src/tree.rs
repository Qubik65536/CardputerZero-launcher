// SPDX-FileCopyrightText: 2026 M5Stack Technology CO LTD
// SPDX-License-Identifier: MIT

//! The tree: a slowly turning 3D cone made of needle particles, with a strand of
//! twinkling lights flowing up a spiral, ornaments, glints, and a star on top that
//! throws sparks. Every pixel is computed here; nothing is a sprite.
//!
//! Heights `t` run from 0 (bottom) to 1 (top). A point on the tree is its height, its
//! distance from the trunk and its angle around it; each frame those are turned by
//! the spin angle and projected to the screen. Points facing us ("depth" near 1) are
//! bright and drawn last, points behind the trunk are dim and drawn first.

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
const NEEDLE_COUNT: usize = 2400;
const LIGHT_COUNT: usize = 72;
const LIGHT_TURNS: f32 = 5.0;
const LIGHT_FLOW: f32 = 0.02; // how fast the strand moves up, in tree heights per second
const ORNAMENT_COUNT: usize = 16;
const SPARKS_PER_SECOND: f32 = 60.0;
const GLINTS_PER_SECOND: f32 = 8.0;
const GLINT_LIFE: f32 = 0.35;
const SPARK_GRAVITY: f32 = 22.0; // pixels per second squared
const DEFAULT_SPIN: f32 = 0.6; // radians per second
const MAX_SPIN: f32 = 3.0;

type Rgb = (u8, u8, u8);

const NEEDLE_GREENS: [Rgb; 5] = [(24, 118, 52), (34, 139, 64), (46, 160, 78), (20, 96, 46), (70, 176, 92)];
const SNOW_TIP: Rgb = (226, 236, 252);
const TRUNK: u16 = rgb(92, 58, 32);
const BODY: u16 = rgb(8, 44, 22); // the shade between the needles
const TRUNK_SHADOW: u16 = rgb(58, 36, 20);
const STAR_GOLD: u16 = rgb(255, 214, 90);
const STAR_CORE: u16 = rgb(255, 246, 200);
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

struct Needle {
    spot: Spot,
    color: Rgb,
    phase: f32,
}

struct Ornament {
    spot: Spot,
    color: Rgb,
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
    needles: Vec<Needle>,
    ornaments: Vec<Ornament>,
    light_phases: Vec<f32>,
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

impl Tree {
    pub fn new(random: &mut Random) -> Tree {
        let needles = (0..NEEDLE_COUNT)
            .map(|_| {
                // More needles low down, where the tree is wider; most near the surface.
                let t = 1.0 - random.unit().sqrt();
                let edge = outline(t);
                let radius = edge * random.unit().powf(0.35);
                let snowy = radius > edge * 0.85 && random.unit() < 0.08;
                let color = if snowy { SNOW_TIP } else { NEEDLE_GREENS[random.index(NEEDLE_GREENS.len())] };
                Needle { spot: Spot::new(t, radius, random.range(0.0, TAU)), color, phase: random.range(0.0, TAU) }
            })
            .collect();
        let ornaments = (0..ORNAMENT_COUNT)
            .map(|index| {
                let t = random.range(0.08, 0.78);
                let color = ORNAMENT_COLORS[index % ORNAMENT_COLORS.len()];
                Ornament { spot: Spot::new(t, outline(t) * 0.95, random.range(0.0, TAU)), color }
            })
            .collect();
        let light_phases = (0..LIGHT_COUNT).map(|_| random.range(0.0, TAU)).collect();
        Tree {
            needles,
            ornaments,
            light_phases,
            sparks: Vec::new(),
            glints: Vec::new(),
            angle: 0.0,
            spin: DEFAULT_SPIN,
            paused: false,
            scheme: 0,
            spark_budget: 0.0,
            glint_budget: 0.0,
            projected: Vec::with_capacity(NEEDLE_COUNT),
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
            self.glints.push(Glint { needle: random.index(self.needles.len()), life: GLINT_LIFE });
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
        self.emit_sparks(dt, random);
        self.emit_glints(dt, random);
    }

    /// A dark green silhouette behind the needles, one triangle per tier, so the
    /// tree reads as solid instead of the sky showing through.
    fn draw_body(display: &mut Display) {
        for tier in 0..TIERS as usize {
            let bottom = tier as f32 / TIERS;
            let top = ((tier + 1) as f32 / TIERS + 0.06).min(1.0); // tiers overlap a little
            let half_width = outline(bottom) * 0.92;
            let (base_y, apex_y) = (BASE_Y - bottom * HEIGHT, BASE_Y - top * HEIGHT);
            display.fill_triangle((CENTER_X, apex_y), (CENTER_X - half_width, base_y), (CENTER_X + half_width, base_y), BODY, 170);
        }
    }

    fn draw_trunk(display: &mut Display) {
        let (x, y) = (CENTER_X as i32 - 7, BASE_Y as i32 - 8);
        display.fill_rect(x, y, 14, 16, TRUNK);
        display.fill_rect(x, y, 4, 16, TRUNK_SHADOW);
    }

    /// Needles on one side of the trunk: `front` false = behind it.
    fn draw_needles(&self, display: &mut Display, time: f32, front: bool) {
        for (needle, point) in self.needles.iter().zip(&self.projected) {
            if (point.depth >= 0.0) != front {
                continue;
            }
            let facing = (point.depth + 1.0) / 2.0;
            let shimmer = 0.92 + 0.08 * (time * 2.0 + needle.phase).sin();
            let brightness = (0.4 + 0.8 * facing) * shimmer;
            display.set_pixel(point.x as i32, point.y as i32, shade(needle.color, brightness));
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
            let twinkle = 0.55 + 0.45 * (time * 4.0 + phase).sin();
            let visibility = if front { 1.0 } else { 0.3 }; // behind the needles
            let (x, y) = (point.x as i32, point.y as i32);
            let glow = shade(color, 1.0);
            display.fill_circle(x, y, 3, glow, (60.0 * twinkle * visibility) as u8);
            display.fill_circle(x, y, 1, glow, (230.0 * twinkle * visibility) as u8);
            display.blend_pixel(x, y, WHITE, (200.0 * twinkle * visibility) as u8);
        }
    }

    fn draw_ornaments(&self, display: &mut Display, front: bool) {
        let (spin_sin, spin_cos) = self.angle.sin_cos();
        for ornament in &self.ornaments {
            let point = ornament.spot.project(spin_cos, spin_sin);
            if (point.depth >= 0.0) != front {
                continue;
            }
            let (x, y) = (point.x as i32, point.y as i32);
            let brightness = 0.35 + 0.65 * (point.depth + 1.0) / 2.0;
            display.fill_circle(x, y, if point.depth > 0.5 { 3 } else { 2 }, shade(ornament.color, brightness), 255);
            if front {
                display.blend_pixel(x - 1, y - 1, WHITE, (220.0 * brightness) as u8); // highlight
            }
        }
    }

    fn draw_glints(&self, display: &mut Display) {
        for glint in &self.glints {
            let point = self.projected[glint.needle];
            if point.depth < 0.0 {
                continue;
            }
            let alpha = (255.0 * (glint.life / GLINT_LIFE)) as u8;
            let (x, y) = (point.x as i32, point.y as i32);
            display.blend_pixel(x, y, WHITE, alpha);
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                display.blend_pixel(x + dx, y + dy, WHITE, alpha / 2);
            }
        }
    }

    fn draw_star(display: &mut Display, time: f32) {
        let (cx, cy) = Tree::star_position();
        let pulse = 0.75 + 0.25 * (time * 2.5).sin();
        display.fill_circle(cx as i32, cy as i32, 16, STAR_GOLD, (22.0 * pulse) as u8);
        display.fill_circle(cx as i32, cy as i32, 10, STAR_GOLD, (40.0 * pulse) as u8);
        // A five-pointed star: ten corners alternating between two radii, filled as
        // triangles from the center. It sways a little.
        let sway = 0.12 * (time * 1.3).sin();
        let corner = |index: usize| {
            let radius = if index.is_multiple_of(2) { 9.0 } else { 3.8 };
            let angle = -TAU / 4.0 + sway + index as f32 * TAU / 10.0;
            (cx + radius * angle.cos(), cy + radius * angle.sin())
        };
        for index in 0..10 {
            display.fill_triangle((cx, cy), corner(index), corner(index + 1), STAR_GOLD, 255);
        }
        display.fill_circle(cx as i32, cy as i32, 2, STAR_CORE, 255);
    }

    fn draw_sparks(&self, display: &mut Display) {
        for spark in &self.sparks {
            let fresh = spark.life / spark.max_life; // 1 when born, 0 when gone
            let color = blend(STAR_GOLD, WHITE, (fresh * 200.0) as u8);
            let (x, y) = (spark.x as i32, spark.y as i32);
            display.blend_pixel(x, y, color, (255.0 * fresh) as u8);
            if fresh > 0.6 {
                // Young sparks are bigger: a small cross.
                for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    display.blend_pixel(x + dx, y + dy, color, (120.0 * fresh) as u8);
                }
            }
        }
    }

    /// Draw the tree, back to front.
    pub fn draw(&self, display: &mut Display, time: f32) {
        Tree::draw_trunk(display);
        Tree::draw_body(display);
        self.draw_lights(display, time, false);
        self.draw_ornaments(display, false);
        self.draw_needles(display, time, false);
        self.draw_needles(display, time, true);
        self.draw_glints(display);
        self.draw_ornaments(display, true);
        self.draw_lights(display, time, true);
        Tree::draw_star(display, time);
        self.draw_sparks(display);
    }
}

#[cfg(test)]
mod tests {
    use super::{outline, RADIUS};

    #[test]
    fn the_outline_is_a_tiered_cone() {
        assert!((outline(0.0) - RADIUS).abs() < 0.01);
        assert!(outline(0.999) < 1.0);
        // Each tier is wider at its bottom than just below the next tier starts.
        assert!(outline(0.2) > outline(0.199));
        // Overall it narrows towards the top.
        assert!(outline(0.1) > outline(0.5) && outline(0.5) > outline(0.9));
    }
}
