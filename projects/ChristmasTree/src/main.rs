// SPDX-FileCopyrightText: 2026 M5Stack Technology CO LTD
// SPDX-License-Identifier: MIT

//! Christmas Tree: a turning tree of particles under a night sky, with flowing lights,
//! a sparkling star and falling snow, rendered pixel by pixel on the CardputerZero.
//!
//! Z/C (or left/right) change the spin, SPACE stops it, ENTER changes the lights, F/X
//! (or up/down) make it snow more or less, ESC quits.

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

use display::{rgb, Display, BLACK};
use input::{keys, Direction, KeyEvent, Keyboard};
use random::Random;
use sky::Sky;
use snow::Snow;
use tree::Tree;

const FRAME_TIME: Duration = Duration::from_millis(16); // ~60 frames per second
const MAX_STEP: f32 = 0.05; // seconds; longer pauses don't make things jump
const SPIN_STEP: f32 = 0.3; // radians per second per key press
const HINT: &str = "Z/C spin F/X snow ENTER lights";
const HINT_SECONDS: f32 = 6.0;
const MESSAGE_SECONDS: f32 = 2.0;
const GREETING: &str = "Merry Christmas";
const GREETING_COLORS: [u16; 3] = [rgb(255, 96, 96), rgb(255, 214, 96), rgb(120, 224, 120)];
const MESSAGE_TEXT: u16 = rgb(30, 40, 70);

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
                let flakes = self.snow.change(1);
                self.say(format!("Snow {flakes}"));
            }
            (Some(Direction::Down), _) => {
                let flakes = self.snow.change(-1);
                self.say(format!("Snow {flakes}"));
            }
            (None, keys::ENTER) => {
                let scheme = self.tree.next_scheme();
                self.say(format!("Lights: {scheme}"));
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
        self.tree.update(dt, &mut self.random);
        self.snow.update(dt, self.time, &mut self.random);
    }

    /// "Merry Christmas", each letter cycling through red, gold and green.
    fn draw_greeting(&self, display: &mut Display) {
        let shift = (self.time * 2.0) as usize;
        for (index, letter) in GREETING.chars().enumerate() {
            let x = 6 + index as i32 * display::CHAR_WIDTH;
            let text = letter.to_string();
            display.draw_text(x + 1, 4, &text, BLACK, 1);
            display.draw_text(x, 3, &text, GREETING_COLORS[(index + shift) % GREETING_COLORS.len()], 1);
        }
    }

    fn draw_message(&self, display: &mut Display) {
        if self.time > self.message_until {
            return;
        }
        let width = Display::text_width(&self.message, 1);
        let x = (display.width() as i32 - width) / 2;
        let y = display.height() as i32 - display::CHAR_HEIGHT - 1;
        display.draw_text(x, y, &self.message, MESSAGE_TEXT, 1);
    }

    fn draw(&self, display: &mut Display) {
        self.sky.draw(display, self.time);
        self.snow.draw_flakes(display, false);
        self.snow.draw_ground(display);
        self.tree.draw(display, self.time);
        self.snow.draw_flakes(display, true);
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
