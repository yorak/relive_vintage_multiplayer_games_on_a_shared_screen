//! # `spacewar_phosphor` — CRT-phosphor proxy
//!
//! A [`Display`] implementation that sits between `spacewar_core` and any
//! raster backend (minifb, SDL, wgpu, a bare-metal framebuffer, …).
//!
//! It owns an ARGB back-buffer sized `W × H` pixels and reproduces the
//! look of a PDP-1 **Type 30 CRT** painted with P7 phosphor:
//!
//!   * two-component **phosphor fade** per tick — fast blue decay
//!     (half-life ~100 ms) and slow yellow-green decay (~800 ms).  A
//!     fresh dot therefore flashes blue-white and then collapses to an
//!     amber core before extinction, exactly as photos of the original
//!     hardware show;
//!   * a **9 × 9 pure-blue bloom halo** around each plotted point, so
//!     that on high-DPI screens the "fat flash, shrinking to a dot"
//!     phase is actually perceptible;
//!   * world-to-pixel **coordinate mapping** (Q16.16 Fp with wrap →
//!     screen pixels) that backends no longer need to know about.
//!
//! ## Performance — sparse pixel list
//!
//! A 960 × 960 buffer holds 921 600 pixels, but in a typical Spacewar
//! frame only ~80 000 of them are non-black at any given time.  Scanning
//! the entire buffer each frame would waste memory bandwidth on ~840 000
//! zero-reads.
//!
//! The phosphor therefore maintains a **sparse list** (`Vec<u32>`) of
//! buffer indices that are currently non-zero.  A pixel's index is
//! pushed onto the list when it transitions from black to lit (inside
//! `blit` / `blit_blue_only`), and it is compacted out of the list when
//! `fade()` decays it back to zero.  `fade()` thus visits only the
//! pixels that actually need work — typically **×10** fewer than a full
//! scan.  The list self-compacts every frame.
//!
//! Backends simply:
//!
//! ```no_run
//! # use spacewar_core::Game;
//! # use spacewar_phosphor::Phosphor;
//! let mut phosphor = Phosphor::new(960, 960);
//! let mut game = Game::new();
//! // … per frame …
//! game.tick(Default::default(), &mut phosphor);
//! // `phosphor.buffer()` is a `&[u32]` ARGB framebuffer, ready to blit.
//! ```
//!
//! No unsafe, no dependencies beyond `spacewar_core`.  `no_std` with
//! `alloc` for the `Vec` allocations; the fade and bloom routines
//! themselves are pure integer arithmetic.

#![no_std]
#![deny(unsafe_code)]

extern crate alloc;
use alloc::vec;
use alloc::vec::Vec;

use spacewar_core::{Display, Fp, Framebuffer, Tint, FP_ONE};

// ──────────────────────────────────────────────────────────────────────
// Pre-computed 9 × 9 bloom halo offsets (centre excluded).
// ──────────────────────────────────────────────────────────────────────

/// 80 halo pixels surrounding the centre of a bloom, with their
/// Chebyshev ring index (1 = brightest, 4 = dimmest).
///
/// Ring intensities: 1 → b, 2 → 3b/4, 3 → b/2, 4 → b/4.
///
/// The table eliminates the inner 81-iteration nested loop with its
/// `abs().max()` distance calculation and `match` per pixel.
const HALO_OFFSETS: [(i8, i8, u8); 80] = [
    (-4,-4,4),(-3,-4,4),(-2,-4,4),(-1,-4,4),( 0,-4,4),( 1,-4,4),( 2,-4,4),( 3,-4,4),( 4,-4,4),
    (-4,-3,4),(-3,-3,3),(-2,-3,3),(-1,-3,3),( 0,-3,3),( 1,-3,3),( 2,-3,3),( 3,-3,3),( 4,-3,4),
    (-4,-2,4),(-3,-2,3),(-2,-2,2),(-1,-2,2),( 0,-2,2),( 1,-2,2),( 2,-2,2),( 3,-2,3),( 4,-2,4),
    (-4,-1,4),(-3,-1,3),(-2,-1,2),(-1,-1,1),( 0,-1,1),( 1,-1,1),( 2,-1,2),( 3,-1,3),( 4,-1,4),
    (-4, 0,4),(-3, 0,3),(-2, 0,2),(-1, 0,1),          ( 1, 0,1),( 2, 0,2),( 3, 0,3),( 4, 0,4),
    (-4, 1,4),(-3, 1,3),(-2, 1,2),(-1, 1,1),( 0, 1,1),( 1, 1,1),( 2, 1,2),( 3, 1,3),( 4, 1,4),
    (-4, 2,4),(-3, 2,3),(-2, 2,2),(-1, 2,2),( 0, 2,2),( 1, 2,2),( 2, 2,2),( 3, 2,3),( 4, 2,4),
    (-4, 3,4),(-3, 3,3),(-2, 3,3),(-1, 3,3),( 0, 3,3),( 1, 3,3),( 2, 3,3),( 3, 3,3),( 4, 3,4),
    (-4, 4,4),(-3, 4,4),(-2, 4,4),(-1, 4,4),( 0, 4,4),( 1, 4,4),( 2, 4,4),( 3, 4,4),( 4, 4,4),
];

// ──────────────────────────────────────────────────────────────────────
// Phosphor struct
// ──────────────────────────────────────────────────────────────────────

/// Bloom footprint: 1 centre + 80 halo = 81 pixels per `plot()` call.
pub const BLOOM_AREA: usize = 1 + HALO_OFFSETS.len();

/// R/G channel persistence at typical centre intensity (180 out of 255).
///
/// Number of `fade()` calls for a red value of 180 to reach zero under
/// the `×31/32` decay rule.  Together with [`BLOOM_AREA`] this lets
/// callers estimate the steady-state size of the active-pixel list.
pub const RG_PERSIST_FRAMES: usize = 76;

/// CRT-phosphor simulator that acts as a [`Display`] for the core.
///
/// Owns an ARGB back-buffer and a sparse list of non-black pixel
/// indices.  The buffer is faded each [`begin_frame`] (touching only
/// listed pixels) and blooms are deposited on every [`plot`] call.
/// Backends grab the buffer via [`buffer`] at the end of a tick.
///
/// [`begin_frame`]: Phosphor::begin_frame
/// [`plot`]: Phosphor::plot
/// [`buffer`]: Phosphor::buffer
pub struct Phosphor {
    buf: Vec<u32>,
    w: usize,
    h: usize,
    /// Indices into `buf` of every pixel that is currently non-black.
    /// Grown by `blit` / `blit_blue_only` when a pixel transitions
    /// 0 → non-zero; compacted by `fade` when a pixel decays to 0.
    active: Vec<u32>,
    /// Current colour tint — set by `set_tint()`, consumed by
    /// `deposit_bloom()` to select per-ship colours.
    tint: Tint,
}

impl Phosphor {
    /// Create a new phosphor buffer of size `w × h` pixels, initialised
    /// to black.  Uses `w * h / 8` as a default active-list capacity.
    ///
    /// Prefer [`with_active_hint`] when you can supply the maximum
    /// number of `plot()` calls per frame — it produces a tighter
    /// estimate.
    ///
    /// [`with_active_hint`]: Phosphor::with_active_hint
    pub fn new(w: usize, h: usize) -> Self {
        Self {
            buf: vec![0u32; w * h],
            w,
            h,
            active: Vec::with_capacity(w * h / 8),
            tint: Tint::Default,
        }
    }

    /// Create a phosphor buffer with a capacity hint derived from the
    /// maximum number of [`Display::plot()`] calls per game frame.
    ///
    /// The caller counts the worst-case plot calls from game constants
    /// (ship vertices, starfield size, torpedo slots, …).  The method
    /// combines this with its own knowledge of bloom size
    /// ([`BLOOM_AREA`] = 81 pixels) to pre-allocate the active-pixel
    /// list without runtime reallocation.
    ///
    /// The formula uses `max_plots × BLOOM_AREA` as base estimate: each
    /// plot lights up to 81 pixels, but in practice most blooms overlap
    /// (dense ship outlines) or re-excite stationary pixels (stars),
    /// keeping the true active count close to this single-frame ceiling.
    /// A small headroom (×5/4) absorbs the trail left by moving objects
    /// across a few persistence frames.
    pub fn with_active_hint(w: usize, h: usize, max_plots_per_frame: usize) -> Self {
        let capacity = (max_plots_per_frame * BLOOM_AREA * 5 / 4).min(w * h);
        Self {
            buf: vec![0u32; w * h],
            w,
            h,
            active: Vec::with_capacity(capacity),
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

    /// Mutable access if the backend wants to overlay a HUD, score, etc.
    ///
    /// **Note:** pixels written via this method bypass active-pixel
    /// tracking.  This is fine for HUD elements that are redrawn every
    /// frame (they never need to fade).  If you write transient pixels
    /// that must decay, call [`mark_active`] afterwards.
    ///
    /// [`mark_active`]: Phosphor::mark_active
    pub fn buffer_mut(&mut self) -> &mut [u32] {
        &mut self.buf
    }

    /// Manually register pixel `(px, py)` as active so that `fade()`
    /// will visit it.
    ///
    /// Only needed for pixels written through [`buffer_mut`]; all calls
    /// through the [`Display`] trait are tracked automatically.
    ///
    /// [`buffer_mut`]: Phosphor::buffer_mut
    pub fn mark_active(&mut self, px: usize, py: usize) {
        if px < self.w && py < self.h {
            let idx = (py * self.w + px) as u32;
            self.active.push(idx);
        }
    }

    /// Reset the buffer to black and empty the active list.
    pub fn clear(&mut self) {
        for p in self.buf.iter_mut() {
            *p = 0;
        }
        self.active.clear();
    }

    // ──────────────────────────────────────────────────────────────
    // CRT effects
    // ──────────────────────────────────────────────────────────────

    /// Apply one tick of **P7 phosphor fade**, visiting only active
    /// pixels.
    ///
    /// P7 is a two-component phosphor — a fast blue emitter and a slow
    /// yellow-green one.  The blue channel decays at ×13/16 per frame
    /// (half-life ≈ 3 frames ≈ 115 ms at 26 Hz), while R/G decay much
    /// more slowly at ×31/32 (half-life ≈ 22 frames ≈ 850 ms).  A
    /// freshly-excited pixel thus transitions through the characteristic
    /// blue-white → amber → extinction the Type 30 CRT is famous for.
    ///
    /// Pixels that decay to black are removed from the active list
    /// (swap-remove, O(1) per eviction).
    fn fade(&mut self) {
        let mut i = 0;
        while i < self.active.len() {
            let idx = self.active[i] as usize;
            let p = &mut self.buf[idx];
            // Should not happen in normal operation, but guard against
            // stale entries from mark_active / buffer_mut misuse.
            if *p == 0 {
                self.active.swap_remove(i);
                continue;
            }
            let r = ((*p >> 16) & 0xFF) as u16;
            let g = ((*p >> 8) & 0xFF) as u16;
            let b = (*p & 0xFF) as u16;
            let r = ((r * 31) >> 5) as u32;
            let g = ((g * 31) >> 5) as u32;
            let b = ((b * 13) >> 4) as u32;
            let v = (r << 16) | (g << 8) | b;
            *p = v;
            if v == 0 {
                self.active.swap_remove(i);
                // Don't increment — the swapped element now sits at `i`.
            } else {
                i += 1;
            }
        }
    }

    /// Map a world coordinate `(x, y)` in Q16.16 to a pixel `(px, py)`,
    /// wrapping toroidally.
    ///
    /// Y is flipped so that `+y` in the world (nose direction at θ=0)
    /// maps to "up" on the screen.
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

    /// Blend `c_rgb` into pixel at `(x, y)` using channel-wise max.
    /// If the pixel transitions from black to lit, it is added to the
    /// active list.
    #[inline]
    fn blit(&mut self, x: usize, y: usize, c_rgb: u32) {
        if x >= self.w || y >= self.h {
            return;
        }
        let idx = y * self.w + x;
        let existing = self.buf[idx];
        let nr = ((c_rgb >> 16) & 0xFF).max((existing >> 16) & 0xFF);
        let ng = ((c_rgb >> 8) & 0xFF).max((existing >> 8) & 0xFF);
        let nb = (c_rgb & 0xFF).max(existing & 0xFF);
        let new_val = (nr << 16) | (ng << 8) | nb;
        self.buf[idx] = new_val;
        // Track the pixel only on the 0 → non-zero transition.
        if existing == 0 && new_val != 0 {
            self.active.push(idx as u32);
        }
    }

    /// Fast-path blit for blue-only halo pixels (the 80 surrounding
    /// pixels of each bloom).  Since R = G = 0, only the B channel
    /// needs merging; R and G are kept from the existing pixel.
    #[inline]
    fn blit_blue_only(&mut self, x: usize, y: usize, blue: u32) {
        if x >= self.w || y >= self.h {
            return;
        }
        let idx = y * self.w + x;
        let existing = self.buf[idx];
        let nb = blue.max(existing & 0xFF);
        let new_val = (existing & 0x00FF_FF00) | nb;
        self.buf[idx] = new_val;
        if existing == 0 && new_val != 0 {
            self.active.push(idx as u32);
        }
    }

    /// Deposit a 9 × 9 CRT-style bloom centred at `(px, py)` with
    /// intensity `intensity` (0..=255).
    ///
    /// The centre and halo colours depend on the current [`Tint`]:
    ///
    ///   * **Default** — blue-white centre `(180, 210, 255)`, blue-only
    ///     halo in four falloff rings.  Decays to amber via P7 phosphor.
    ///   * **Pink** — magenta centre `(255, 80, 220)`, purple halo
    ///     `(100, 0, B)`.  Decays to warm pink.
    fn deposit_bloom(&mut self, px: usize, py: usize, intensity: u8) {
        let i = intensity as u32;

        match self.tint {
            Tint::Default => {
                // Original P7 phosphor colours.
                let r = (i * 180) / 255;
                let g = (i * 210) / 255;
                let b = i;
                self.blit(px, py, (r << 16) | (g << 8) | b);

                let blues: [u32; 4] = [b, (b * 3) >> 2, b >> 1, b >> 2];
                let w = self.w as i32;
                let h = self.h as i32;
                for &(dx, dy, ring) in &HALO_OFFSETS {
                    let blue = blues[(ring - 1) as usize];
                    if blue < 3 { continue; }
                    let nx = px as i32 + dx as i32;
                    let ny = py as i32 + dy as i32;
                    if nx >= 0 && nx < w && ny >= 0 && ny < h {
                        self.blit_blue_only(nx as usize, ny as usize, blue);
                    }
                }
            }
            Tint::Pink => {
                // Magenta centre, purple halo.
                let r = i;
                let g = (i * 80) / 255;
                let b = (i * 220) / 255;
                self.blit(px, py, (r << 16) | (g << 8) | b);

                // Halo carries both red and blue → purple tint.
                // Uses full blit (not blit_blue_only) since R > 0.
                let base_r = (i * 100) / 255;
                let blues: [u32; 4] = [b, (b * 3) >> 2, b >> 1, b >> 2];
                let reds: [u32; 4] = [base_r, (base_r * 3) >> 2, base_r >> 1, base_r >> 2];
                let w = self.w as i32;
                let h = self.h as i32;
                for &(dx, dy, ring) in &HALO_OFFSETS {
                    let ri = (ring - 1) as usize;
                    let blue = blues[ri];
                    let red = reds[ri];
                    if blue < 3 && red < 3 { continue; }
                    let nx = px as i32 + dx as i32;
                    let ny = py as i32 + dy as i32;
                    if nx >= 0 && nx < w && ny >= 0 && ny < h {
                        self.blit(nx as usize, ny as usize, (red << 16) | blue);
                    }
                }
            }
        }
    }
}

impl Display for Phosphor {
    fn begin_frame(&mut self) {
        self.fade();
    }

    fn plot(&mut self, x: Fp, y: Fp, intensity: u8) {
        if let Some((px, py)) = self.to_pixel(x, y) {
            self.deposit_bloom(px, py, intensity);
        }
    }

    fn end_frame(&mut self) { /* nothing to do: backend owns presentation */
    }

    fn set_tint(&mut self, tint: Tint) {
        self.tint = tint;
    }
}

impl Framebuffer for Phosphor {
    fn buffer(&self) -> &[u32] { Self::buffer(self) }
    fn buffer_mut(&mut self) -> &mut [u32] { Self::buffer_mut(self) }
    fn clear(&mut self) { Self::clear(self) }
    fn size(&self) -> (usize, usize) { Self::size(self) }
}

// Silence clippy about unused FP_ONE — it's documented in the header.
#[allow(dead_code)]
const _FP_ONE_DOC: Fp = FP_ONE;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fade_brings_pixel_to_black_eventually() {
        let mut p = Phosphor::new(8, 8);
        p.buf[0] = 0x00FF_FFFF; // white
        p.active.push(0);
        for _ in 0..200 {
            p.fade();
        }
        assert_eq!(
            p.buf[0] & 0x00FF_FFFF,
            0,
            "a white pixel must fade to black"
        );
    }

    #[test]
    fn fade_removes_dead_pixels_from_active() {
        let mut p = Phosphor::new(8, 8);
        p.buf[0] = 0x00010101; // just above threshold
        p.active.push(0);
        // After one fade: r=0, g=0, b=0 → pixel becomes black.
        p.fade();
        assert_eq!(p.buf[0], 0, "pixel should fade to black");
        assert!(p.active.is_empty(), "active list must be empty after pixel dies");
    }

    #[test]
    fn blit_tracks_new_pixel() {
        let mut p = Phosphor::new(8, 8);
        assert!(p.active.is_empty());
        p.blit(0, 0, 0x00FF0000);
        assert_eq!(p.active.len(), 1, "blit should add pixel to active list");
        // Second blit to same pixel should NOT add again.
        p.blit(0, 0, 0x0000FF00);
        assert_eq!(p.active.len(), 1, "re-blit should not duplicate");
    }

    #[test]
    fn blit_blue_only_tracks_new_pixel() {
        let mut p = Phosphor::new(8, 8);
        p.blit_blue_only(0, 0, 0x42);
        assert_eq!(p.active.len(), 1);
        assert_eq!(p.buf[0], 0x42);
    }

    #[test]
    fn plot_lights_a_centre_pixel() {
        let mut p = Phosphor::new(100, 100);
        p.plot(0, 0, 255);
        let idx = 50 * 100 + 50;
        assert!(p.buf[idx] > 0, "centre pixel must be non-black after plot");
    }

    #[test]
    fn bloom_spreads_over_9x9() {
        let mut p = Phosphor::new(100, 100);
        p.plot(0, 0, 255);
        let lit = p.buf.iter().filter(|&&x| (x & 0xFF) > 0).count();
        assert!(
            lit >= 40,
            "expected at least half of the 9×9 bloom to be lit, got {lit}"
        );
    }

    #[test]
    fn active_list_matches_nonzero_pixels() {
        let mut p = Phosphor::new(100, 100);
        // Plot several points.
        p.plot(0, 0, 255);
        p.plot(10000, 10000, 200);
        p.plot(-30000, 20000, 128);
        // Every non-zero pixel should be in the active list.
        let nonzero_count = p.buf.iter().filter(|&&x| x != 0).count();
        // Active list may have a few duplicates if halos overlap at zero
        // boundaries, but it must cover at least all non-zero pixels.
        assert!(
            p.active.len() >= nonzero_count,
            "active ({}) < nonzero pixels ({})",
            p.active.len(),
            nonzero_count,
        );
    }

    #[test]
    fn full_cycle_fade_empties_active() {
        let mut p = Phosphor::new(100, 100);
        p.plot(0, 0, 255);
        assert!(!p.active.is_empty());
        // Fade until everything is black.
        for _ in 0..300 {
            p.fade();
        }
        assert_eq!(
            p.buf.iter().filter(|&&x| x != 0).count(),
            0,
            "all pixels must be black"
        );
        assert!(
            p.active.is_empty(),
            "active list must be empty when buffer is all-black"
        );
    }

    #[test]
    fn blit_blue_only_preserves_rg() {
        let mut p = Phosphor::new(8, 8);
        p.buf[0] = 0x00AA_BB00;
        p.active.push(0); // already tracked
        p.blit_blue_only(0, 0, 0x42);
        let px = p.buf[0];
        assert_eq!((px >> 16) & 0xFF, 0xAA, "R must be preserved");
        assert_eq!((px >> 8) & 0xFF, 0xBB, "G must be preserved");
        assert_eq!(px & 0xFF, 0x42, "B must be the new blue value");
    }

    #[test]
    fn blit_blue_only_uses_max() {
        let mut p = Phosphor::new(8, 8);
        p.buf[0] = 0x0000_00FF;
        p.active.push(0);
        p.blit_blue_only(0, 0, 0x42);
        assert_eq!(p.buf[0] & 0xFF, 0xFF, "B must keep the higher value");
    }
}
