// SPDX-FileCopyrightText: 2026 M5Stack Technology CO LTD
// SPDX-License-Identifier: MIT

//! Christmas Tree: a turning cloud of glowing particles spiralling up into a tree,
//! under a starry sky with falling snow, rendered pixel by pixel on the CardputerZero.
//!
//! Z/C (or left/right) change the spin, SPACE stops it, ENTER changes the color, F/X
//! (or up/down) make the cloud looser or tighter, S changes the snow, L turns the
//! fairy lights on or off, ESC quits.

mod display;
mod font;
mod input;
mod random;
mod sky;
mod snow;
mod tree;

use std::process::ExitCode;
use std::thread;
use std::time::{Duration, Instant};

use display::{rgb, Display};
use input::{keys, Direction, KeyEvent, Keyboard};
use random::Random;
use sky::Sky;
use snow::Snow;
use tree::Tree;

const FRAME_TIME: Duration = Duration::from_millis(16); // ~60 frames per second
const MAX_STEP: f32 = 0.05; // seconds; longer pauses don't make things jump
const SPIN_STEP: f32 = 0.3; // radians per second per key press
const SPREAD_STEP: f32 = 0.25;
const HINT: &str = "Z/C spin F/X cloud S snow ENTER color";
const HINT_SECONDS: f32 = 6.0;
const MESSAGE_SECONDS: f32 = 2.0;
const GREETING: &str = "Merry Christmas";
const YEAR: &str = "2026";
const TAG: &str = "0x4A0000"; // on the right, centered on the greeting's two lines
const TEXT_MARGIN: i32 = 10;
const GREETING_Y: i32 = 60;
const LINE_SPACING: i32 = 18;

struct App {
    random: Random,
    sky: Sky,
    tree: Tree,
    snow: Snow,
    time: f32,
    message: String, // shown at the bottom until message_until
    message_until: f32,
    running: bool,
}

impl App {
    fn new() -> App {
        let mut random = Random::new(0x1225_2025);
        let sky = Sky::new(&mut random);
        let tree = Tree::new(&mut random);
        let snow = Snow::new(&mut random);
        App { random, sky, tree, snow, time: 0.0, message: HINT.to_string(), message_until: HINT_SECONDS, running: true }
    }

    fn say(&mut self, message: String) {
        self.message = message;
        self.message_until = self.time + MESSAGE_SECONDS;
    }

    fn handle_key(&mut self, event: KeyEvent) {
        if !event.is_down() {
            return;
        }
        match (input::direction(event.code), event.code) {
            (Some(Direction::Left), _) => {
                let spin = self.tree.change_spin(-SPIN_STEP);
                self.say(format!("Spin {spin:+.1}"));
            }
            (Some(Direction::Right), _) => {
                let spin = self.tree.change_spin(SPIN_STEP);
                self.say(format!("Spin {spin:+.1}"));
            }
            (Some(Direction::Up), _) => {
                let spread = self.tree.change_spread(SPREAD_STEP);
                self.say(format!("Cloud {spread:.2}"));
            }
            (Some(Direction::Down), _) => {
                let spread = self.tree.change_spread(-SPREAD_STEP);
                self.say(format!("Cloud {spread:.2}"));
            }
            (None, keys::ENTER) => {
                let theme = self.tree.next_theme();
                self.say(format!("Color: {theme}"));
            }
            (None, keys::L) => {
                let on = self.tree.toggle_lights();
                self.say(format!("Lights {}", if on { "on" } else { "off" }));
            }
            (None, keys::S) => {
                let level = self.snow.next_level();
                self.say(format!("Snow: {level}"));
            }
            (None, keys::SPACE) => {
                let spinning = self.tree.toggle_spin();
                self.say(if spinning { "Spinning" } else { "Paused" }.to_string());
            }
            // Quit on a short ESC press. (Holding ESC for 3 s makes the launcher kill the app.)
            (None, keys::ESC) => self.running = false,
            _ => {
                self.message = HINT.to_string();
                self.message_until = self.time + HINT_SECONDS;
            }
        }
    }

    fn update(&mut self, dt: f32) {
        self.time += dt;
        self.sky.update(dt, &mut self.random);
        self.tree.update(dt, &mut self.random);
        self.snow.update(dt, self.time, &mut self.random);
    }

    /// The text color: the tree's color at `t` (0..1), a little whiter.
    fn text_color(&self, t: f32, strength: f32) -> u16 {
        let (red, green, blue) = self.tree.color_at(t);
        let channel = |value: f32| ((value + (255.0 - value) * 0.3) * strength) as u8;
        rgb(channel(red), channel(green), channel(blue))
    }

    /// Text in the theme's colors: with a gradient theme each letter takes the color a
    /// step further along it, left to right.
    fn draw_theme_text(&self, display: &mut Display, x: i32, y: i32, text: &str, strength: f32) {
        let last = (text.len().max(2) - 1) as f32;
        for (index, letter) in text.char_indices() {
            let color = self.text_color(index as f32 / last, strength);
            display.draw_text(x + index as i32 * display::CHAR_WIDTH, y, &letter.to_string(), color, 1);
        }
    }

    /// "Merry Christmas" and the year on the left like a card, and the tag on the
    /// right: the same distance from the edge, vertically centered on the two lines.
    fn draw_greeting(&self, display: &mut Display) {
        let glow = 0.85 + 0.15 * (self.time * 1.5).sin();
        self.draw_theme_text(display, TEXT_MARGIN, GREETING_Y, GREETING, glow);
        self.draw_theme_text(display, TEXT_MARGIN, GREETING_Y + LINE_SPACING, YEAR, 0.7 * glow);
        let block_height = LINE_SPACING + display::CHAR_HEIGHT;
        let tag_y = GREETING_Y + (block_height - display::CHAR_HEIGHT) / 2;
        let tag_x = display.width() as i32 - TEXT_MARGIN - Display::text_width(TAG, 1);
        self.draw_theme_text(display, tag_x, tag_y, TAG, glow);
    }

    fn draw_message(&self, display: &mut Display) {
        if self.time > self.message_until {
            return;
        }
        let width = Display::text_width(&self.message, 1);
        let x = (display.width() as i32 - width) / 2;
        let y = display.height() as i32 - display::CHAR_HEIGHT - 1;
        self.draw_theme_text(display, x, y, &self.message, 0.9);
    }

    fn draw(&self, display: &mut Display) {
        self.sky.draw(display, self.time, self.tree.color());
        self.tree.draw(display, self.time);
        self.snow.draw(display, self.time, self.tree.color());
        self.draw_greeting(display);
        self.draw_message(display);
    }
}

fn run() -> std::io::Result<()> {
    let mut display = Display::open()?;
    let keyboard = Keyboard::open()?;
    let mut app = App::new();
    let mut last = Instant::now();
    while app.running {
        while let Some(event) = keyboard.poll() {
            app.handle_key(event);
        }
        let now = Instant::now();
        app.update((now - last).as_secs_f32().min(MAX_STEP));
        last = now;
        app.draw(&mut display);
        display.present()?;
        thread::sleep(FRAME_TIME);
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("christmas-tree: {error}");
            ExitCode::FAILURE
        }
    }
}
