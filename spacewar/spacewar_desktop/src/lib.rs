//! Shared desktop support for the minifb frontends: a window that really is
//! fullscreen, and gamepad input that tolerates worn, drifting sticks.

#![deny(unsafe_code)]

mod hyperspace;
mod letterbox;
mod pads;
mod slots;
mod stick;
mod wiimote;
mod window;

pub use gilrs::Button;
pub use hyperspace::HyperspaceButton;
pub use letterbox::Letterbox;
pub use pads::{PadEvent, Pads};
pub use slots::{InputGate, PadSlots};
pub use stick::{StickFilter, Turn};
pub use wiimote::Arrow;
pub use window::open_window;
