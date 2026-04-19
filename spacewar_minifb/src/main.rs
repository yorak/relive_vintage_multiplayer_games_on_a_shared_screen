//! Spacewar! 4.8 — minifb desktop backend.
//!
//! Implements [`WindowBackend`] for the minifb windowing library.
//! All game logic lives in `spacewar_frontend::run()`.

#![deny(unsafe_code)]

use std::time::{Duration, Instant};

use minifb::{Key, Scale, ScaleMode, Window, WindowOptions};
use spacewar_core::{
    Controls,
    CW_CCW, CW_CW, CW_FIRE, CW_THRUST,
    SW1_NO_INERTIA, SW2_LIGHT_STAR, SW3_AUTO_FIRE, SW4_NO_STARFIELD, SW5_STAR_WARP,
    SW6_NO_GRAVITY, SW7_NO_TORP_WARP,
};
use spacewar_frontend::{self, WindowBackend, FRAME_PERIOD_US};

const WINDOW_W: usize = 960;
const WINDOW_H: usize = 960;

const FRAME_PERIOD: Duration = Duration::from_micros(FRAME_PERIOD_US);

// ─────────────────────────────────────────────────────────────────────

struct Backend {
    window: Window,
    next_frame: Instant,
    sense_sw: u8,
    last_function_key: [bool; 7],
    last_esc: bool,
    last_f8: bool,
}

impl Backend {
    fn new() -> Self {
        let opts = WindowOptions {
            borderless: true,
            title: false,
            resize: false,
            scale: Scale::FitScreen,
            scale_mode: ScaleMode::AspectRatioStretch,
            topmost: true,
            ..WindowOptions::default()
        };

        let mut window =
            Window::new("Spacewar! 4.8", WINDOW_W, WINDOW_H, opts)
                .expect("failed to open minifb window");
        window.set_target_fps(0);

        Self {
            window,
            next_frame: Instant::now(),
            sense_sw: SW7_NO_TORP_WARP,
            last_function_key: [false; 7],
            last_esc: false,
            last_f8: false,
        }
    }
}

impl WindowBackend for Backend {
    fn size(&self) -> (usize, usize) {
        (WINDOW_W, WINDOW_H)
    }

    fn present(&mut self, buf: &[u32]) {
        self.window
            .update_with_buffer(buf, WINDOW_W, WINDOW_H)
            .expect("framebuffer update failed");
    }

    fn is_open(&self) -> bool {
        self.window.is_open()
    }

    fn read_controls(&mut self) -> Controls {
        let mut p1 = 0u8;
        if self.window.is_key_down(Key::X) { p1 |= CW_CCW; }
        if self.window.is_key_down(Key::C) { p1 |= CW_CW; }
        if self.window.is_key_down(Key::V) { p1 |= CW_THRUST; }
        if self.window.is_key_down(Key::B) { p1 |= CW_FIRE; }

        let mut p2 = 0u8;
        if self.window.is_key_down(Key::J) || self.window.is_key_down(Key::Left)  { p2 |= CW_CCW; }
        if self.window.is_key_down(Key::L) || self.window.is_key_down(Key::Right) { p2 |= CW_CW; }
        if self.window.is_key_down(Key::I) || self.window.is_key_down(Key::Up)    { p2 |= CW_THRUST; }
        if self.window.is_key_down(Key::K) || self.window.is_key_down(Key::Down)  { p2 |= CW_FIRE; }

        Controls { p1, p2 }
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
        edge
    }

    fn any_key_pressed(&self) -> bool {
        self.window.get_keys().iter().any(|k| !matches!(k,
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
        FRAME_PERIOD.as_micros() as u32
    }
}

fn main() {
    #[cfg(feature = "phosphor")]
    eprintln!("display: spacewar_phosphor (CRT bloom + P7 fade)");
    #[cfg(not(feature = "phosphor"))]
    eprintln!("display: spacewar_raw (cross bloom + linear fade)");

    let mut backend = Backend::new();
    spacewar_frontend::run(&mut backend);
}
