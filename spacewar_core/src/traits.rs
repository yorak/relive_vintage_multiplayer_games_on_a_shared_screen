//! The three traits a backend must implement. The core has **no** idea
//! about windows, framebuffers, keyboards, wall clocks, threads, or file
//! systems. Everything external goes through these traits.

use crate::types::{Controls, Fp, Tint};

/// Draws the points emitted by the core each frame.
///
/// Coordinates are in Q16.16 fixed-point (`Fp`), where `±FP_ONE` spans one
/// half-screen.  The backend is responsible for mapping these world
/// coordinates to its own pixel grid, and for any CRT-like effects
/// (phosphor persistence, halo, colourisation).  The `spacewar_phosphor`
/// crate provides a ready-made implementation — backends that just want
/// a picture to blit should use it rather than re-implement the physics
/// of a Type-30 phosphor.
pub trait Display {
    /// Called once at the beginning of each frame. Typical use: advance
    /// the phosphor fade.
    fn begin_frame(&mut self);

    /// Plot a single phosphorescent point at world-space `(x, y)`.
    /// `intensity = 0` means extinct; `255` means maximum brightness.
    fn plot(&mut self, x: Fp, y: Fp, intensity: u8);

    /// A dot already plotted at `(x, y)` this frame got there by moving
    /// `(dx, dy)` since the previous one.  Displays that simulate an
    /// afterglow can use this to join the trail between the two frames; it
    /// does not light a new dot.  Ignored by default.
    fn trail(&mut self, _x: Fp, _y: Fp, _dx: Fp, _dy: Fp, _intensity: u8) {}

    /// Called once at the end of each frame.  Typical use: present the
    /// composed framebuffer to the screen.
    fn end_frame(&mut self);

    /// Change the colour tint for subsequent `plot()` calls.
    ///
    /// The default implementation is a no-op — backends that don't
    /// support per-entity colouring can ignore it.  The core calls
    /// this before drawing each ship so that different players can
    /// have distinct visual identities.
    fn set_tint(&mut self, _tint: Tint) {}
}

/// Gives the core access to user input.
pub trait Input {
    /// Read the current 4-bit control word for each player.
    fn read_controls(&mut self) -> Controls;

    /// Has the user requested to quit (window close, Escape, ...)?
    fn should_quit(&self) -> bool;

    /// Read the 6-bit sense-switch word (see `SW1_*` constants in `types`).
    fn read_sense(&self) -> u8 {
        0
    }
}

/// Provides fixed-cadence timing (60 Hz).
pub trait Clock {
    /// Block until the start of the next frame. Returns the elapsed time
    /// since the previous call, in microseconds. The core currently
    /// ignores the return value — it's exposed for metrics/logging.
    fn wait_next_frame(&mut self) -> u32;
}

/// A [`Display`] backed by a pixel buffer that can be read and cleared.
///
/// Both `spacewar_phosphor::Phosphor` and `spacewar_raw::RawDisplay`
/// implement this trait, allowing frontend code to be written generically
/// over the display backend.
pub trait Framebuffer: Display {
    /// Read-only access to the ARGB pixel buffer (`0x00RR_GGBB`).
    fn buffer(&self) -> &[u32];

    /// Mutable access for HUD overlays, scores, text, etc.
    fn buffer_mut(&mut self) -> &mut [u32];

    /// Reset the buffer to black.
    fn clear(&mut self);

    /// Dimensions `(width, height)` of the pixel buffer.
    fn size(&self) -> (usize, usize);
}
