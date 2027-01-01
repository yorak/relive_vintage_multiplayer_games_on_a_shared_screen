//! Spacewar! 4.8 — softbuffer + winit desktop backend.

#![deny(unsafe_code)]

use std::collections::HashSet;
use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant};

use softbuffer::Surface;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

use spacewar_core::{
    Controls,
    CW_CCW, CW_CW, CW_FIRE, CW_THRUST,
    SW1_NO_INERTIA, SW2_LIGHT_STAR, SW3_AUTO_FIRE, SW4_NO_STARFIELD, SW5_STAR_WARP,
    SW6_NO_GRAVITY, SW7_NO_TORP_WARP,
};
use spacewar_frontend::{GameRunner, WindowBackend, FRAME_PERIOD_US};

const WINDOW_W: usize = 960;
const WINDOW_H: usize = 960;
const FRAME_PERIOD: Duration = Duration::from_micros(FRAME_PERIOD_US);

// ─────────────────────────────────────────────────────────────────────

struct Backend {
    _window: Rc<Window>,
    _context: softbuffer::Context<Rc<Window>>,
    surface: Surface<Rc<Window>, Rc<Window>>,
    keys_down: HashSet<KeyCode>,
    sense_sw: u8,
    last_function_key: [bool; 7],
    last_esc: bool,
    last_f8: bool,
    next_frame: Instant,
    open: bool,
}

impl Backend {
    fn new(event_loop: &ActiveEventLoop) -> Self {
        let attrs = Window::default_attributes()
            .with_title("Spacewar! 4.8")
            .with_inner_size(winit::dpi::LogicalSize::new(WINDOW_W as u32, WINDOW_H as u32));
        let window = Rc::new(event_loop.create_window(attrs).expect("window creation failed"));
        let context = softbuffer::Context::new(window.clone()).expect("softbuffer context failed");
        let surface = Surface::new(&context, window.clone()).expect("softbuffer surface failed");
        Self {
            _window: window, _context: context, surface,
            keys_down: HashSet::new(),
            sense_sw: SW7_NO_TORP_WARP,
            last_function_key: [false; 7],
            last_esc: false, last_f8: false,
            next_frame: Instant::now(),
            open: true,
        }
    }

    fn handle_key(&mut self, event: KeyEvent) {
        if let PhysicalKey::Code(code) = event.physical_key {
            match event.state {
                ElementState::Pressed  => { self.keys_down.insert(code); }
                ElementState::Released => { self.keys_down.remove(&code); }
            }
        }
    }

    fn is_down(&self, k: KeyCode) -> bool { self.keys_down.contains(&k) }
}

impl WindowBackend for Backend {
    fn size(&self) -> (usize, usize) { (WINDOW_W, WINDOW_H) }

    fn present(&mut self, buf: &[u32]) {
        let (w, h) = (WINDOW_W as u32, WINDOW_H as u32);
        self.surface.resize(NonZeroU32::new(w).unwrap(), NonZeroU32::new(h).unwrap())
            .expect("resize failed");
        let mut sb = self.surface.buffer_mut().expect("buffer_mut failed");
        sb.copy_from_slice(buf);
        sb.present().expect("present failed");
    }

    fn is_open(&self) -> bool { self.open }

    fn read_controls(&mut self) -> Controls {
        let mut p1 = 0u8;
        if self.is_down(KeyCode::KeyX) { p1 |= CW_CCW; }
        if self.is_down(KeyCode::KeyC) { p1 |= CW_CW; }
        if self.is_down(KeyCode::KeyV) { p1 |= CW_THRUST; }
        if self.is_down(KeyCode::KeyB) { p1 |= CW_FIRE; }
        let mut p2 = 0u8;
        if self.is_down(KeyCode::KeyJ) || self.is_down(KeyCode::ArrowLeft)  { p2 |= CW_CCW; }
        if self.is_down(KeyCode::KeyL) || self.is_down(KeyCode::ArrowRight) { p2 |= CW_CW; }
        if self.is_down(KeyCode::KeyI) || self.is_down(KeyCode::ArrowUp)    { p2 |= CW_THRUST; }
        if self.is_down(KeyCode::KeyK) || self.is_down(KeyCode::ArrowDown)  { p2 |= CW_FIRE; }
        Controls::from_two(p1, p2)
    }

    fn read_sense(&self) -> u8 { self.sense_sw }

    fn update_sense_switches(&mut self) {
        let fk = [KeyCode::F1,KeyCode::F2,KeyCode::F3,KeyCode::F4,KeyCode::F5,KeyCode::F6,KeyCode::F7];
        let masks = [SW1_NO_INERTIA,SW2_LIGHT_STAR,SW3_AUTO_FIRE,SW4_NO_STARFIELD,
                     SW5_STAR_WARP,SW6_NO_GRAVITY,SW7_NO_TORP_WARP];
        for (i, &k) in fk.iter().enumerate() {
            let p = self.is_down(k);
            if p && !self.last_function_key[i] { self.sense_sw ^= masks[i]; }
            self.last_function_key[i] = p;
        }
    }

    fn esc_pressed(&mut self) -> bool {
        let p = self.is_down(KeyCode::Escape);
        let e = p && !self.last_esc; self.last_esc = p; e
    }

    fn any_key_pressed(&self) -> bool {
        self.keys_down.iter().any(|k| !matches!(k,
            KeyCode::ShiftLeft|KeyCode::ShiftRight|KeyCode::ControlLeft|KeyCode::ControlRight|
            KeyCode::CapsLock|KeyCode::NumLock|KeyCode::ScrollLock|KeyCode::Escape))
    }

    fn f8_toggled(&mut self) -> bool {
        let p = self.is_down(KeyCode::F8);
        let t = p && !self.last_f8; self.last_f8 = p; t
    }

    fn wait_next_frame(&mut self) -> u32 {
        let now = Instant::now();
        if now < self.next_frame { std::thread::sleep(self.next_frame - now); }
        let nn = Instant::now();
        self.next_frame += FRAME_PERIOD;
        if self.next_frame < nn { self.next_frame = nn + FRAME_PERIOD; }
        FRAME_PERIOD.as_micros() as u32
    }
}

// ─────────────────────────────────────────────────────────────────────

struct App {
    state: Option<(Backend, GameRunner)>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.state.is_some() { return; }
        el.set_control_flow(ControlFlow::Poll);
        #[cfg(feature = "phosphor")]
        eprintln!("display: spacewar_phosphor (CRT bloom + P7 fade)");
        #[cfg(not(feature = "phosphor"))]
        eprintln!("display: spacewar_raw (cross bloom)");
        let backend = Backend::new(el);
        let runner = GameRunner::new(WINDOW_W, WINDOW_H);
        self.state = Some((backend, runner));
    }

    fn window_event(&mut self, _el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let Some((ref mut b, _)) = self.state {
            match event {
                WindowEvent::CloseRequested => b.open = false,
                WindowEvent::KeyboardInput { event, .. } => b.handle_key(event),
                _ => {}
            }
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if let Some((ref mut backend, ref mut runner)) = self.state {
            if !runner.step(backend) {
                el.exit();
            }
        }
    }
}

fn main() {
    let el = EventLoop::new().expect("event loop creation failed");
    let mut app = App { state: None };
    el.run_app(&mut app).expect("event loop error");
}
