//! # `spacewar_raw` — lightweight raw-dot Display proxy
//!
//! A [`Display`] implementation that renders game output as simple
//! coloured dots with a minimal 5-pixel cross, **without** CRT phosphor
//! simulation.  No fade, no persistence, no trails — each frame starts
//! from a clean black buffer.
//!
//! ## Sparse clear
//!
//! Rather than zeroing all 921 600 pixels every frame, the display
//! maintains a list of pixel indices that were written during the
//! previous frame.  [`begin_frame`] clears only those pixels (typically
//! ~6 000), then empties the list.  This is ~150× faster than a full
//! buffer scan.
//!
//! ## Usage
//!
//! ```no_run
//! # use spacewar_core::Game;
//! # use spacewar_raw::RawDisplay;
//! let mut display = RawDisplay::new(960, 960);
//! let mut game = Game::new();
//! // … per frame …
//! game.tick(Default::default(), &mut display);
//! // `display.buffer()` is a `&[u32]` ARGB framebuffer, ready to blit.
//! ```
//!
//! No unsafe, no dependencies beyond `spacewar_core`.

#![no_std]
#![deny(unsafe_code)]

extern crate alloc;
use alloc::vec;
use alloc::vec::Vec;

use spacewar_core::{Display, Fp, Framebuffer, Tint};

// ──────────────────────────────────────────────────────────────────────
// Constants
// ──────────────────────────────────────────────────────────────────────

/// Bloom footprint: 1 centre + 4 cardinal neighbours.
pub const BLOOM_AREA: usize = 5;

// ──────────────────────────────────────────────────────────────────────
// RawDisplay struct
// ──────────────────────────────────────────────────────────────────────

/// Lightweight raster display with sparse-clear tracking.
///
/// Owns an ARGB back-buffer and a list of pixel indices written during
/// the current frame.  [`begin_frame`] zeros only those pixels, making
/// the per-frame cost proportional to the number of dots plotted rather
/// than the total buffer size.
///
/// [`begin_frame`]: RawDisplay::begin_frame
pub struct RawDisplay {
    buf: Vec<u32>,
    w: usize,
    h: usize,
    /// Indices into `buf` of every pixel written this frame.
    /// Cleared (and the corresponding pixels zeroed) at the start of
    /// each frame.
    dirty: Vec<u32>,
    /// Current colour tint.
    tint: Tint,
}

impl RawDisplay {
    /// Create a new display of size `w × h` pixels, initialised to black.
    pub fn new(w: usize, h: usize) -> Self {
        Self {
            buf: vec![0u32; w * h],
            w,
            h,
            dirty: Vec::with_capacity(w * h / 64),
            tint: Tint::Default,
        }
    }

    /// Create a display with a pre-allocated dirty list sized from
    /// the maximum number of [`Display::plot()`] calls per game frame.
    pub fn with_active_hint(w: usize, h: usize, max_plots_per_frame: usize) -> Self {
        let capacity = max_plots_per_frame * BLOOM_AREA;
        Self {
            buf: vec![0u32; w * h],
            w,
            h,
            dirty: Vec::with_capacity(capacity),
            tint: Tint::Default,
        }
    }

    /// Dimensions of the back-buffer.
    pub fn size(&self) -> (usize, usize) {
        (self.w, self.h)
    }

    /// ARGB framebuffer, ready to blit (`0x00RR_GGBB` per pixel).
    pub fn buffer(&self) -> &[u32] {
        &self.buf
    }

    /// Mutable access for HUD overlays, scores, etc.
    pub fn buffer_mut(&mut self) -> &mut [u32] {
        &mut self.buf
    }

    /// Reset the buffer to black and empty the dirty list.
    pub fn clear(&mut self) {
        for p in self.buf.iter_mut() {
            *p = 0;
        }
        self.dirty.clear();
    }

    // ──────────────────────────────────────────────────────────────
    // Coordinate mapping
    // ──────────────────────────────────────────────────────────────

    /// Map Q16.16 coordinates to pixel position (toroidal wrap, Y-flip).
    fn to_pixel(&self, x: Fp, y: Fp) -> Option<(usize, usize)> {
        let x = spacewar_core::wrap_fp(x);
        let y = spacewar_core::wrap_fp(y);
        let x15 = (x >> 1) as i32;
        let y15 = (y >> 1) as i32;
        let px = ((x15 + 32768) * self.w as i32) >> 16;
        let py = ((32767 - y15) * self.h as i32) >> 16;
        if (0..self.w as i32).contains(&px) && (0..self.h as i32).contains(&py) {
            Some((px as usize, py as usize))
        } else {
            None
        }
    }

    // ──────────────────────────────────────────────────────────────
    // Pixel blitting with dirty tracking
    // ──────────────────────────────────────────────────────────────

    /// Write `(r, g, b)` into pixel at `(x, y)` using channel-wise max.
    /// The pixel index is recorded in the dirty list for clearing next
    /// frame.
    #[inline]
    fn blit(&mut self, x: usize, y: usize, r: u32, g: u32, b: u32) {
        if x >= self.w || y >= self.h {
            return;
        }
        let idx = y * self.w + x;
        let existing = self.buf[idx];
        let nr = ((existing >> 16) & 0xFF).max(r);
        let ng = ((existing >> 8) & 0xFF).max(g);
        let nb = (existing & 0xFF).max(b);
        self.buf[idx] = (nr << 16) | (ng << 8) | nb;
        // Always record — duplicates are fine; clearing a pixel twice
        // is cheaper than dedup bookkeeping on the hot path.
        self.dirty.push(idx as u32);
    }

    /// Deposit a 5-pixel cross at `(px, py)`.
    fn deposit_cross(&mut self, px: usize, py: usize, intensity: u8) {
        let i = intensity as u32;
        let (r, g, b) = match self.tint {
            Tint::Default => ((i * 180) / 255, (i * 210) / 255, i),
            Tint::Pink    => (i, (i * 80) / 255, (i * 220) / 255),
        };

        // Centre at full intensity.
        self.blit(px, py, r, g, b);

        // 4 cardinal neighbours at half intensity.
        let hr = r / 2;
        let hg = g / 2;
        let hb = b / 2;
        if px > 0           { self.blit(px - 1, py, hr, hg, hb); }
        if px + 1 < self.w  { self.blit(px + 1, py, hr, hg, hb); }
        if py > 0           { self.blit(px, py - 1, hr, hg, hb); }
        if py + 1 < self.h  { self.blit(px, py + 1, hr, hg, hb); }
    }
}

impl Display for RawDisplay {
    fn begin_frame(&mut self) {
        // Zero only the pixels that were written last frame.
        for &idx in &self.dirty {
            self.buf[idx as usize] = 0;
        }
        self.dirty.clear();
    }

    fn plot(&mut self, x: Fp, y: Fp, intensity: u8) {
        if let Some((px, py)) = self.to_pixel(x, y) {
            self.deposit_cross(px, py, intensity);
        }
    }

    fn end_frame(&mut self) {}

    fn set_tint(&mut self, tint: Tint) {
        self.tint = tint;
    }
}

impl Framebuffer for RawDisplay {
    fn buffer(&self) -> &[u32] { Self::buffer(self) }
    fn buffer_mut(&mut self) -> &mut [u32] { Self::buffer_mut(self) }
    fn clear(&mut self) { Self::clear(self) }
    fn size(&self) -> (usize, usize) { Self::size(self) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn begin_frame_clears_dirty_pixels() {
        let mut d = RawDisplay::new(8, 8);
        d.blit(0, 0, 0xFF, 0, 0);
        assert_ne!(d.buf[0], 0);
        assert!(!d.dirty.is_empty());
        d.begin_frame();
        assert_eq!(d.buf[0], 0, "dirty pixel must be cleared");
        assert!(d.dirty.is_empty(), "dirty list must be empty after clear");
    }

    #[test]
    fn plot_lights_cross() {
        let mut d = RawDisplay::new(100, 100);
        d.plot(0, 0, 255);
        let lit = d.buf.iter().filter(|&&x| x != 0).count();
        assert!(lit >= 5, "expected at least 5 lit pixels, got {lit}");
    }

    #[test]
    fn no_persistence_between_frames() {
        let mut d = RawDisplay::new(100, 100);
        d.plot(0, 0, 255);
        assert!(d.buf.iter().any(|&x| x != 0));
        d.begin_frame();
        assert_eq!(
            d.buf.iter().filter(|&&x| x != 0).count(),
            0,
            "no pixels should survive begin_frame"
        );
    }

    #[test]
    fn tint_pink_changes_colour() {
        let mut d = RawDisplay::new(100, 100);
        d.set_tint(Tint::Pink);
        d.plot(0, 0, 255);
        let px = d.buf[50 * 100 + 50];
        let r = (px >> 16) & 0xFF;
        let b = px & 0xFF;
        assert!(r > b, "expected R > B for pink tint, got R={r} B={b}");
    }

    #[test]
    fn dirty_list_sized_for_plots() {
        let d = RawDisplay::with_active_hint(100, 100, 200);
        assert!(d.dirty.capacity() >= 200 * BLOOM_AREA);
    }
}
