//! Spacewar! 4.8 — minifb desktop backend.
//!
//! Implements [`WindowBackend`] for the minifb windowing library.
//! All game logic lives in `spacewar_frontend::run()`.

#![deny(unsafe_code)]

use std::time::{Duration, Instant};

use minifb::{Key, Window};
use spacewar_core::{
    Controls,
    CW_CCW, CW_CW, CW_FIRE, CW_THRUST,
    SW1_NO_INERTIA, SW2_LIGHT_STAR, SW3_AUTO_FIRE, SW4_NO_STARFIELD, SW5_STAR_WARP,
    SW6_NO_GRAVITY, SW7_NO_TORP_WARP,
};
use spacewar_desktop::{open_window, Arrow, Button, Letterbox, PadEvent, PadSlots, Pads};
use spacewar_frontend::{self, WindowBackend, FRAME_PERIOD_US};

const WINDOW_W: usize = 960;
const WINDOW_H: usize = 960;

const FRAME_PERIOD: Duration = Duration::from_micros(FRAME_PERIOD_US);

// ─────────────────────────────────────────────────────────────────────

struct Backend {
    window: Window,
    letterbox: Letterbox,
    pads: Pads,
    slots: PadSlots,
    /// Whether the game has read the controls since the last pad poll. It
    /// does so only during play, so this tells play from the other screens.
    controls_read: bool,
    next_frame: Instant,
    sense_sw: u8,
    last_function_key: [bool; 7],
    last_esc: bool,
    last_f8: bool,
    rounds: u8,
}

impl Backend {
    fn new(windowed: bool, rounds: u8) -> Self {
        let window = open_window("Spacewar! 4.8", WINDOW_W, WINDOW_H, windowed)
            .expect("failed to open minifb window");

        Self {
            window,
            letterbox: Letterbox::new(WINDOW_W, WINDOW_H),
            pads: Pads::new(),
            slots: PadSlots::default(),
            controls_read: false,
            next_frame: Instant::now(),
            sense_sw: SW7_NO_TORP_WARP,
            last_function_key: [false; 7],
            last_esc: false,
            last_f8: false,
            rounds,
        }
    }

    /// Runs once per frame on every screen, from `wait_next_frame`.
    fn poll_pads(&mut self) {
        self.pads.poll();
        for event in self.pads.events() {
            match *event {
                PadEvent::Pressed { button: Button::Select, .. } => {}
                PadEvent::Pressed { pad, .. } => self.slots.press(pad),
                PadEvent::Disconnected { pad } => self.slots.disconnect(pad),
            }
        }
        if !self.controls_read {
            self.slots.disarm();
        }
        self.controls_read = false;
    }
}

impl WindowBackend for Backend {
    fn size(&self) -> (usize, usize) {
        (WINDOW_W, WINDOW_H)
    }

    fn present(&mut self, buf: &[u32]) {
        self.letterbox
            .present(&mut self.window, buf)
            .expect("framebuffer update failed");
    }

    fn is_open(&self) -> bool {
        self.window.is_open()
    }

    fn rounds(&self) -> u8 {
        self.rounds
    }

    fn read_controls(&mut self) -> Controls {
        let mut p1 = 0u8;
        if self.window.is_key_down(Key::X) { p1 |= CW_CCW; }
        if self.window.is_key_down(Key::C) { p1 |= CW_CW; }
        if self.window.is_key_down(Key::V) { p1 |= CW_THRUST; }
        if self.window.is_key_down(Key::B) { p1 |= CW_FIRE; }

        let arrow = |key, arrow| self.window.is_key_down(key) && !self.pads.owns_arrow(arrow);
        let mut p2 = 0u8;
        if self.window.is_key_down(Key::J) || arrow(Key::Left, Arrow::Left)  { p2 |= CW_CCW; }
        if self.window.is_key_down(Key::L) || arrow(Key::Right, Arrow::Right) { p2 |= CW_CW; }
        if self.window.is_key_down(Key::I) || arrow(Key::Up, Arrow::Up)    { p2 |= CW_THRUST; }
        if self.window.is_key_down(Key::K) || arrow(Key::Down, Arrow::Down)  { p2 |= CW_FIRE; }

        self.controls_read = true;
        let [pad1, pad2] = self.slots.words(|pad| self.pads.word(pad));
        Controls::from_two(p1 | pad1, p2 | pad2)
    }

    fn title_notes(&self) -> &[&str] {
        &[
            "CONTROLLERS",
            "First two to press a button play as 1 and 2",
            "PS3:  D-pad/stick turn   R2/up thrust   Cross fire   Triangle hyperspace   Select quit",
            "Wiimote sideways:  D-pad turn   1/up thrust   2 fire   A/B hyperspace   Minus quit",
        ]
    }

    fn read_sense(&self) -> u8 {
        self.sense_sw
    }

    fn update_sense_switches(&mut self) {
        let fkeys = [Key::F1, Key::F2, Key::F3, Key::F4, Key::F5, Key::F6, Key::F7];
        let masks = [
            SW1_NO_INERTIA, SW2_LIGHT_STAR, SW3_AUTO_FIRE, SW4_NO_STARFIELD,
            SW5_STAR_WARP, SW6_NO_GRAVITY, SW7_NO_TORP_WARP,
        ];
        for (i, &k) in fkeys.iter().enumerate() {
            let pressed = self.window.is_key_down(k);
            if pressed && !self.last_function_key[i] {
                self.sense_sw ^= masks[i];
            }
            self.last_function_key[i] = pressed;
        }
    }

    fn esc_pressed(&mut self) -> bool {
        let pressed = self.window.is_key_down(Key::Escape);
        let edge = pressed && !self.last_esc;
        self.last_esc = pressed;
        edge || self.pads.back_pressed(|_| true)
    }

    fn any_key_pressed(&self) -> bool {
        let pad_pressed = self.pads.events().iter()
            .any(|event| matches!(event, PadEvent::Pressed { button, .. } if *button != Button::Select));
        pad_pressed || self.window.get_keys().iter().any(|k| !matches!(k,
            Key::LeftShift | Key::RightShift |
            Key::LeftCtrl | Key::RightCtrl |
            Key::CapsLock | Key::NumLock | Key::ScrollLock |
            Key::Escape
        ))
    }

    fn f8_toggled(&mut self) -> bool {
        let pressed = self.window.is_key_down(Key::F8);
        let toggled = pressed && !self.last_f8;
        self.last_f8 = pressed;
        toggled
    }

    fn wait_next_frame(&mut self) -> u32 {
        let now = Instant::now();
        if now < self.next_frame {
            std::thread::sleep(self.next_frame - now);
        }
        let new_now = Instant::now();
        self.next_frame += FRAME_PERIOD;
        if self.next_frame < new_now {
            self.next_frame = new_now + FRAME_PERIOD;
        }
        self.poll_pads();
        FRAME_PERIOD.as_micros() as u32
    }
}

fn print_help() {
    println!("Spacewar! 4.8 (two players)\n");
    println!("Usage: spacewar [--windowed] [--rounds N]\n");
    println!("--rounds N: a match of 1-31 rounds, plus one while the lead is tied; default: endless.");
    println!("Player 1: X/C rotate, V thrust, B fire. Player 2: J/L, I, K or the arrow keys.");
    println!("The first two gamepads to press a button also steer players 1 and 2:");
    println!("D-pad/left stick rotates, R2/D-pad up thrusts, South fires.");
    println!("Triangle/North is hyperspace, Select leaves the game or quits.");
    println!("Keyboard: both rotation keys together for hyperspace, Escape quits.");
}

fn main() {
    let mut windowed = false;
    let mut rounds = 0;
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--windowed" => windowed = true,
            "--rounds" => match arguments.next().and_then(|n| n.parse().ok()) {
                Some(n @ 1..=31) => rounds = n,
                _ => {
                    eprintln!("--rounds needs a number from 1 to 31");
                    std::process::exit(2);
                }
            },
            "-h" | "--help" => {
                print_help();
                return;
            }
            _ => {
                eprintln!("unknown argument: {argument}");
                print_help();
                std::process::exit(2);
            }
        }
    }

    #[cfg(feature = "phosphor")]
    eprintln!("display: spacewar_phosphor (CRT bloom + P7 fade)");
    #[cfg(not(feature = "phosphor"))]
    eprintln!("display: spacewar_raw (cross bloom + linear fade)");

    let mut backend = Backend::new(windowed, rounds);
    spacewar_frontend::run(&mut backend);
}
