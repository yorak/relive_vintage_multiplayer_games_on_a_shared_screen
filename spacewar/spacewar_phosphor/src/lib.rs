//! # `spacewar_phosphor` — CRT-phosphor proxy
//!
//! A [`Display`] implementation that sits between `spacewar_core` and any
//! raster backend (minifb, SDL, wgpu, a bare-metal framebuffer, …).
//!
//! It reproduces the look of a PDP-1 **Type 30 CRT** with P7 phosphor.
//! P7 has two layers, and so does this simulation:
//!
//!   * **flash** — the fast blue-white emitter.  Every plotted dot gets a
//!     small bright core and a faint round halo.  It loses 40 % per frame,
//!     so it shows what is being drawn *now*;
//!   * **glow** — the slow yellow-green emitter.  Every dot also charges a
//!     wide, soft patch that saturates, so the patches a moving ship
//!     leaves in successive frames merge into one even ribbon.  Its
//!     half-life is about 0.6 s.
//!
//! A third, dim component, the **ember**, stands for the slow tail of the
//! blue emitter.  Background stars are redrawn only every 12 frames, and
//! the ember keeps them faintly blue in between.  It is hidden wherever
//! the glow is strong, so ships do not leave ghost outlines in their trail.
//!
//! All layers hold linear RGB energy with 8 fractional bits per channel,
//! and [`end_frame`] composes them into the `0x00RR_GGBB` output buffer.
//! World-to-pixel **coordinate mapping** (Q16.16 with toroidal wrap) also
//! happens here, so backends need not know about it.
//!
//! ## Performance — sparse pixel list
//!
//! Only a fraction of the 921 600 pixels of a 960 × 960 screen hold any
//! energy.  The energies of just those pixels sit in one dense array, next
//! to the list of their pixel indices (no duplicates), and a per-pixel map
//! says where each one is.  A pixel enters the list when it is charged to a
//! visible level and leaves it when it has decayed below one.  Decay thus
//! walks memory linearly and with vector instructions, which matters far more than the arithmetic: with
//! a full-screen energy array nearly every visit was a cache miss.
//!
//! ```no_run
//! # use spacewar_core::Game;
//! # use spacewar_phosphor::Phosphor;
//! let mut phosphor = Phosphor::new(960, 960);
//! let mut game = Game::new();
//! // … per frame …
//! game.tick(Default::default(), &mut phosphor);
//! // `phosphor.buffer()` is a `&[u32]` framebuffer, ready to blit.
//! ```
//!
//! No unsafe, no dependencies beyond `spacewar_core`.  `no_std` with
//! `alloc`; everything is integer arithmetic.
//!
//! [`end_frame`]: Display::end_frame

#![no_std]
#![deny(unsafe_code)]

extern crate alloc;
use alloc::vec;
use alloc::vec::Vec;

use spacewar_core::{Display, Fp, Framebuffer, Tint};

// ──────────────────────────────────────────────────────────────────────
// Tuning
// ──────────────────────────────────────────────────────────────────────

/// Kernels reach this many pixels from the dot centre.
const RADIUS: usize = 9;
/// Side of the square that holds a kernel.
const SIDE: usize = 2 * RADIUS + 1;

/// Squared support radii and exponents of the `(1 - d²/R²)^k` kernels.
const CORE_R2: u32 = 9;
const CORE_POWER: u32 = 2;
const HALO_R2: u32 = 56;
const HALO_POWER: u32 = 2;
const GLOW_R2: u32 = 90;
const GLOW_POWER: u32 = 2;

/// Peak weights out of 65536: 1.0, 0.40 and 0.14.
const CORE_PEAK: u32 = 65_535;
const HALO_PEAK: u32 = 26_214;
const GLOW_PEAK: u32 = 9_175;

/// Per-frame decay factors out of 65536: ×0.60 and ×0.957.
const FLASH_KEEP: u16 = 39_322;
const GLOW_KEEP: u16 = 62_720;
/// Constant loss per frame in 1/256 levels; makes tails reach zero.
const FLASH_LOSS: u16 = 64;
const GLOW_LOSS: u16 = 48;

/// Colour of the ember at full strength.  It decays like the glow.
const EMBER_RGB: Rgb = [110, 170, 255];

type Rgb = [u32; 3];

/// Colours of one tint at full intensity, 0..=255 per channel.
#[derive(Clone, Copy)]
struct Palette {
    core: Rgb,
    halo: Rgb,
    glow: Rgb,
    /// Peak ember level left by a dot, 0..=255.
    ember: u32,
}

fn palette(tint: Tint) -> Palette {
    let (r, g, b) = tint.rgb(255);
    match tint {
        Tint::Default => Palette {
            core: [r, g, b],
            halo: [40, 120, 255],
            glow: [70, 165, 45],
            ember: 200,
        },
        _ => Palette {
            // A quarter of the way to white.
            core: [r, g, b].map(|c| c + (255 - c) / 4),
            halo: [r, g, b],
            glow: [r, g, b].map(|c| c * 5 / 8),
            ember: 0,
        },
    }
}

/// `peak * (1 - d²/r²)^power`, zero outside the support radius.
fn kernel(d2: u32, r2: u32, power: u32, peak: u32) -> u16 {
    if d2 >= r2 {
        return 0;
    }
    let mut v = peak;
    for _ in 0..power {
        v = v * (r2 - d2) / r2;
    }
    v as u16
}

/// Energy in 1/256 levels: RGB, then the ember in the glow layer (unused
/// in the flash layer).
type Energy = [u16; 4];

/// Channels in 1/256 levels to `0x00RR_GGBB`.
#[inline(always)]
fn pack(r: u32, g: u32, b: u32) -> u32 {
    ((r & 0xFF00) << 8) | (g & 0xFF00) | (b >> 8)
}

/// Does any channel reach two output levels out of 255?  Less than that
/// cannot be seen on black, but would keep many more pixels in the list.
#[inline(always)]
fn is_visible(flash: &Energy, glow: &Energy) -> bool {
    flash.iter().chain(glow).fold(0, |acc, &v| acc | v) >= 512
}

/// Decay a whole layer.  A plain loop over one flat slice with the same
/// constants everywhere, so that the compiler vectorises it.
fn decay(layer: &mut [Energy], keep: u16, loss: u16) {
    for v in layer.as_flattened_mut() {
        *v = mul_hi(*v, keep).saturating_sub(loss);
    }
}

/// `a * b / 65536`.
#[inline(always)]
fn mul_hi(a: u16, b: u16) -> u16 {
    ((a as u32 * b as u32) >> 16) as u16
}

/// Weights (out of 65536) of one kernel pixel.
#[derive(Clone, Copy, Default)]
struct Weight {
    /// Bright centre of the flash, and the ember.
    core: u16,
    /// Faint surround of the flash.
    halo: u16,
    /// Share of the remaining gap that the glow gains.
    glow: u16,
}

/// What a deposit charges.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Dot {
    /// A dot drawn by the beam: flash, ember and glow.
    Beam,
    /// Afterglow only, between two positions of a moving dot.
    Trail,
}

/// Largest gap, in pixels, left between the glow deposits of a moving dot.
const TRAIL_STEP: i64 = 6;

/// One kernel row in the current colour and intensity.
#[derive(Clone, Copy, Default)]
struct StampRow {
    flash: [Energy; SIDE],
    /// Only the ember channel is used.
    ember: [Energy; SIDE],
    /// Ceiling of the glow; zero in the ember channel.
    ceiling: [Energy; SIDE],
    /// [`Weight::glow`] in every channel.
    weight: [[u16; 4]; SIDE],
}

impl StampRow {
    fn apply(&self, flash: &mut [Energy; SIDE], glow: &mut [Energy; SIDE]) {
        for (v, &new) in flash.as_flattened_mut().iter_mut().zip(self.flash.as_flattened()) {
            *v = (*v).max(new);
        }
        let ember = self.ember.as_flattened();
        let ceiling = self.ceiling.as_flattened();
        let weight = self.weight.as_flattened();
        for (((v, &ember), &ceiling), &weight) in
            glow.as_flattened_mut().iter_mut().zip(ember).zip(ceiling).zip(weight)
        {
            *v = (*v).max(ember) + mul_hi(ceiling.saturating_sub(*v), weight);
        }
    }
}

// ──────────────────────────────────────────────────────────────────────
// Phosphor struct
// ──────────────────────────────────────────────────────────────────────

/// Pixels in the square touched by one `plot()` call.
pub const BLOOM_AREA: usize = SIDE * SIDE;

/// CRT-phosphor simulator that acts as a [`Display`] for the core.
///
/// Call order per frame: `begin_frame` (decay), `plot` (charge),
/// `end_frame` (compose).  [`buffer`] shows the new picture only after
/// `end_frame`.
///
/// [`buffer`]: Phosphor::buffer
pub struct Phosphor {
    /// Composed output, `0x00RR_GGBB`.
    out: Vec<u32>,
    w: usize,
    h: usize,
    /// Pixel index of every charged pixel, without duplicates.
    active: Vec<u32>,
    /// Energies of the two layers, parallel to `active`.
    flash: Vec<Energy>,
    glow: Vec<Energy>,
    /// For each pixel, its position in `active` plus one; 0 when dark.
    slots: Vec<u32>,
    weights: [[Weight; SIDE]; SIDE],
    /// Each kernel row is non-zero up to this distance from its middle.
    half_widths: [usize; SIDE],
    tint: Tint,
    /// The kernel as last used, and the tint and intensity it is made for.
    stamp: [StampRow; SIDE],
    stamp_key: Option<(Tint, u8, Dot)>,
}

impl Phosphor {
    /// Create a dark screen of `w × h` pixels.
    ///
    /// Prefer [`with_active_hint`] when you know the maximum number of
    /// `plot()` calls per frame.
    ///
    /// [`with_active_hint`]: Phosphor::with_active_hint
    pub fn new(w: usize, h: usize) -> Self {
        Self::with_capacity(w, h, w * h / 8)
    }

    /// Create a dark screen, pre-allocating the active-pixel list from the
    /// maximum number of [`Display::plot()`] calls per game frame.
    ///
    /// Dots of one outline overlap heavily, which leaves room in the
    /// estimate for trails.  The list still grows if it is exceeded.
    pub fn with_active_hint(w: usize, h: usize, max_plots_per_frame: usize) -> Self {
        let capacity = max_plots_per_frame.saturating_mul(BLOOM_AREA).min(w * h);
        Self::with_capacity(w, h, capacity)
    }

    fn with_capacity(w: usize, h: usize, capacity: usize) -> Self {
        let mut weights = [[Weight::default(); SIDE]; SIDE];
        let mut half_widths = [0; SIDE];
        for (y, row) in weights.iter_mut().enumerate() {
            for (x, weight) in row.iter_mut().enumerate() {
                let d2 = (x.abs_diff(RADIUS).pow(2) + y.abs_diff(RADIUS).pow(2)) as u32;
                *weight = Weight {
                    core: kernel(d2, CORE_R2, CORE_POWER, CORE_PEAK),
                    halo: kernel(d2, HALO_R2, HALO_POWER, HALO_PEAK),
                    glow: kernel(d2, GLOW_R2, GLOW_POWER, GLOW_PEAK),
                };
                if weight.core | weight.halo | weight.glow != 0 {
                    half_widths[y] = half_widths[y].max(x.abs_diff(RADIUS));
                }
            }
        }
        Self {
            out: vec![0; w * h],
            w,
            h,
            active: Vec::with_capacity(capacity),
            flash: Vec::with_capacity(capacity),
            glow: Vec::with_capacity(capacity),
            slots: vec![0; w * h],
            weights,
            half_widths,
            tint: Tint::Default,
            stamp: [StampRow::default(); SIDE],
            stamp_key: None,
        }
    }

    /// Dimensions of the screen.
    pub fn size(&self) -> (usize, usize) {
        (self.w, self.h)
    }

    /// Composed framebuffer, ready to blit (`0x00RR_GGBB` per pixel).
    pub fn buffer(&self) -> &[u32] {
        &self.out
    }

    /// Mutable access if the backend wants to overlay a HUD, score, etc.
    ///
    /// Draw overlays after `end_frame`, every frame: the next `end_frame`
    /// recomposes the whole buffer and so erases them.
    pub fn buffer_mut(&mut self) -> &mut [u32] {
        &mut self.out
    }

    /// Extinguish all phosphor and blacken the output.
    pub fn clear(&mut self) {
        self.out.fill(0);
        self.slots.fill(0);
        self.active.clear();
        self.flash.clear();
        self.glow.clear();
    }

    /// Decay both layers by one frame and drop dark pixels from the list.
    fn fade(&mut self) {
        decay(&mut self.flash, FLASH_KEEP, FLASH_LOSS);
        decay(&mut self.glow, GLOW_KEEP, GLOW_LOSS);
        let mut i = 0;
        while i < self.active.len() {
            if is_visible(&self.flash[i], &self.glow[i]) {
                i += 1;
                continue;
            }
            // The last pixel takes the freed place and is visited next.
            self.flash.swap_remove(i);
            self.glow.swap_remove(i);
            let dark = self.active.swap_remove(i);
            self.slots[dark as usize] = 0;
            if let Some(&moved) = self.active.get(i) {
                self.slots[moved as usize] = i as u32 + 1;
            }
        }
    }

    /// Write all charged pixels to a black output.
    ///
    /// Flash hides the glow beneath it in proportion to its brightness;
    /// plain addition would turn the blue-white dots green.  Glow in turn
    /// covers the ember: both decay at the same rate, so the ember of a
    /// densely drawn ship stays hidden until its trail is gone.
    fn compose(&mut self) {
        self.out.fill(0);
        for ((&idx, flash), glow) in self.active.iter().zip(&self.flash).zip(&self.glow) {
            let [gr, gg, gb, ember] = glow.map(u32::from);
            // Most lit pixels belong to trails and hold nothing but glow.
            self.out[idx as usize] = if *flash == [0; 4] && ember == 0 {
                pack(gr, gg, gb)
            } else {
                let [fr, fg, fb, _] = flash.map(u32::from);
                let ember = ember.saturating_sub(2 * gr.max(gg).max(gb));
                let fr = fr.max((ember * EMBER_RGB[0]) >> 8);
                let fg = fg.max((ember * EMBER_RGB[1]) >> 8);
                let fb = fb.max((ember * EMBER_RGB[2]) >> 8);
                let peak = fr.max(fg).max(fb);
                let show = 65_535 - (peak + peak / 2).min(65_535);
                let mix = |f: u32, g: u32| (f + ((g * show) >> 16)).min(65_535);
                pack(mix(fr, gr), mix(fg, gg), mix(fb, gb))
            };
        }
    }

    /// Map a world coordinate `(x, y)` in Q16.16 to a pixel `(px, py)`,
    /// wrapping toroidally.
    ///
    /// Y is flipped so that `+y` in the world (nose direction at θ=0)
    /// maps to "up" on the screen.
    fn to_pixel(&self, x: Fp, y: Fp) -> Option<(usize, usize)> {
        let x15 = (spacewar_core::wrap_fp(x) >> 1) as i64;
        let y15 = (spacewar_core::wrap_fp(y) >> 1) as i64;
        let px = ((x15 + 32768) * self.w as i64) >> 16;
        let py = ((32767 - y15) * self.h as i64) >> 16;
        if (0..self.w as i64).contains(&px) && (0..self.h as i64).contains(&py) {
            Some((px as usize, py as usize))
        } else {
            None
        }
    }

    /// Prepare the kernel for the current tint and `intensity`.  Most dots
    /// use the same one as the dot before.
    fn update_stamp(&mut self, intensity: u8, dot: Dot) {
        let key = Some((self.tint, intensity, dot));
        if self.stamp_key == key {
            return;
        }
        self.stamp_key = key;
        // 0..=255 levels to 1/256 levels, scaled by intensity.
        let scale = |c: u32| (c * intensity as u32 * 256 / 255) as u16;
        let mut palette = palette(self.tint);
        if dot == Dot::Trail {
            palette.core = [0; 3];
            palette.halo = [0; 3];
            palette.ember = 0;
        }
        let core = palette.core.map(scale);
        let halo = palette.halo.map(scale);
        let ember = scale(palette.ember);
        let [r, g, b] = palette.glow.map(scale);
        for (row, weights) in self.stamp.iter_mut().zip(&self.weights) {
            for (x, weight) in weights.iter().enumerate() {
                for c in 0..3 {
                    row.flash[x][c] =
                        mul_hi(core[c], weight.core).max(mul_hi(halo[c], weight.halo));
                }
                row.ember[x][3] = mul_hi(ember, weight.core);
                row.ceiling[x] = [r, g, b, 0];
                row.weight[x] = [weight.glow; 4];
            }
        }
    }

    /// Charge the phosphor around `(px, py)`; parts of the kernel outside
    /// the screen are clipped.
    ///
    /// Flash is max-blended so that the overlapping dots of an outline
    /// stay crisp.  Glow moves a fraction of the way towards its ceiling,
    /// so repeated deposits level out instead of adding up.
    fn deposit(&mut self, px: usize, py: usize, intensity: u8, dot: Dot) {
        self.update_stamp(intensity, dot);
        let y0 = py.saturating_sub(RADIUS);
        let y1 = (py + RADIUS + 1).min(self.h);
        for y in y0..y1 {
            let half = self.half_widths[y + RADIUS - py];
            let x0 = px.saturating_sub(half);
            let x1 = (px + half + 1).min(self.w);
            let start = y * self.w + x0;
            let slots = &mut self.slots[start..start + (x1 - x0)];

            // Collect the row, update it with vector instructions, and
            // put it back.
            let first = x0 + RADIUS - px;
            let mut flash = [[0; 4]; SIDE];
            let mut glow = [[0; 4]; SIDE];
            for (x, &slot) in (first..).zip(slots.iter()) {
                if slot != 0 {
                    flash[x] = self.flash[slot as usize - 1];
                    glow[x] = self.glow[slot as usize - 1];
                }
            }
            self.stamp[y + RADIUS - py].apply(&mut flash, &mut glow);
            for (i, slot) in slots.iter_mut().enumerate() {
                let (flash, glow) = (flash[first + i], glow[first + i]);
                if *slot != 0 {
                    self.flash[*slot as usize - 1] = flash;
                    self.glow[*slot as usize - 1] = glow;
                } else if is_visible(&flash, &glow) {
                    self.active.push((start + i) as u32);
                    self.flash.push(flash);
                    self.glow.push(glow);
                    *slot = self.active.len() as u32;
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
            self.deposit(px, py, intensity, Dot::Beam);
        }
    }

    fn trail(&mut self, x: Fp, y: Fp, dx: Fp, dy: Fp, intensity: u8) {
        // World units to pixels: the screen is 2^17 units wide and high.
        let pixels = |d: Fp, size: usize| (d as i64).abs() * size as i64 / (1 << 17);
        let steps = pixels(dx, self.w).max(pixels(dy, self.h)) / TRAIL_STEP + 1;
        for i in 1..steps {
            let back = |v: Fp, d: Fp| v.wrapping_sub((d as i64 * i / steps) as Fp);
            if let Some((px, py)) = self.to_pixel(back(x, dx), back(y, dy)) {
                self.deposit(px, py, intensity, Dot::Trail);
            }
        }
    }

    fn end_frame(&mut self) {
        self.compose();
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

#[cfg(test)]
mod tests {
    use super::*;

    /// World coordinate of a pixel centre on an `n`-pixel-wide screen.
    fn world(px: usize, n: usize) -> Fp {
        (((2 * px + 1) * 65_536 / n) as Fp) - 65_536
    }

    /// Plot at pixel `(px, py)` of the screen.
    fn plot_px(p: &mut Phosphor, px: usize, py: usize) {
        let (x, y) = (world(px, p.w), -world(py, p.h));
        assert_eq!(p.to_pixel(x, y), Some((px, py)));
        p.plot(x, y, 255);
    }

    fn frame(p: &mut Phosphor, dots: &[(usize, usize)]) {
        p.begin_frame();
        for &(x, y) in dots {
            plot_px(p, x, y);
        }
        p.end_frame();
    }

    /// Flash and glow of a pixel; dark pixels have none.
    fn energy(p: &Phosphor, px: usize, py: usize) -> (Energy, Energy) {
        match p.slots[py * p.w + px] {
            0 => ([0; 4], [0; 4]),
            slot => (p.flash[slot as usize - 1], p.glow[slot as usize - 1]),
        }
    }

    fn check_list(p: &Phosphor) {
        assert_eq!(p.active.len(), p.flash.len());
        assert_eq!(p.active.len(), p.glow.len());
        for (i, &idx) in p.active.iter().enumerate() {
            // A duplicate would need two different slots for one pixel.
            assert_eq!(p.slots[idx as usize] as usize, i + 1);
        }
        let mapped = p.slots.iter().filter(|&&slot| slot != 0).count();
        assert_eq!(mapped, p.active.len());
    }

    #[test]
    fn fades_fully_to_black() {
        for tint in [Tint::Default, Tint::Pink, Tint::White] {
            let mut p = Phosphor::new(64, 64);
            p.set_tint(tint);
            for _ in 0..50 {
                frame(&mut p, &[(32, 32), (33, 32), (34, 33)]);
            }
            assert_ne!(p.buffer()[32 * 64 + 32], 0);
            for _ in 0..130 {
                frame(&mut p, &[]);
                check_list(&p);
            }
            assert!(p.buffer().iter().all(|&v| v == 0), "{tint:?} left residue");
            assert!(p.active.is_empty());
        }
    }

    #[test]
    fn active_list_has_no_duplicates_and_covers_lit_pixels() {
        let mut p = Phosphor::new(100, 100);
        for i in 0..60 {
            frame(&mut p, &[(20 + i, 40), (21 + i, 41), (50, 50), (90 - i, 60)]);
            check_list(&p);
            for (idx, &v) in p.buffer().iter().enumerate() {
                assert!(v == 0 || p.slots[idx] != 0);
            }
        }
    }

    #[test]
    fn dot_is_round() {
        let mut p = Phosphor::new(65, 65);
        frame(&mut p, &[(32, 32)]);
        let at = |x: i32, y: i32| p.buffer()[((32 + y) * 65 + 32 + x) as usize];
        for y in -10..=10 {
            for x in -10..=10 {
                assert_eq!(at(x, y), at(-x, y));
                assert_eq!(at(x, y), at(x, -y));
                assert_eq!(at(x, y), at(y, x));
            }
        }
        assert_ne!(at(6, 0), 0);
        assert_eq!(at(6, 6), 0, "the corners of the square must stay dark");
        for x in 0..9 {
            assert!(at(x, 0) & 0xFF >= at(x + 1, 0) & 0xFF, "brightness must fall outwards");
        }
    }

    #[test]
    fn default_dot_is_blue_white() {
        let mut p = Phosphor::new(65, 65);
        frame(&mut p, &[(32, 32)]);
        let v = p.buffer()[32 * 65 + 32];
        let (r, g, b) = (v >> 16, (v >> 8) & 0xFF, v & 0xFF);
        assert!(b > g && g > r && r > 150, "got {r} {g} {b}");
    }

    #[test]
    fn plots_at_the_edges_are_clipped() {
        for (w, h) in [(64, 64), (100, 37), (5, 3), (1, 1)] {
            let mut p = Phosphor::new(w, h);
            p.begin_frame();
            for x in [-65_536, -65_535, 0, 65_535, 65_536, Fp::MIN, Fp::MAX] {
                for y in [-65_536, -65_535, 0, 65_535, 65_536, Fp::MIN, Fp::MAX] {
                    p.plot(x, y, 255);
                }
            }
            p.end_frame();
            check_list(&p);
            assert_ne!(p.buffer()[0], 0);
            assert_ne!(p.buffer()[w * h - 1], 0);
        }
        // A dot on the left edge must not leak to the right one.
        let mut p = Phosphor::new(64, 64);
        frame(&mut p, &[(0, 32)]);
        assert!((0..64).all(|y| p.buffer()[y * 64 + 63] == 0));
    }

    #[test]
    fn saturated_white_does_not_overflow() {
        let mut p = Phosphor::new(64, 64);
        p.set_tint(Tint::White);
        for _ in 0..100 {
            frame(&mut p, &[(32, 32); 20]);
        }
        assert_eq!(p.buffer()[32 * 64 + 32], 0x00FE_FEFE);
    }

    #[test]
    fn flash_fades_much_faster_than_glow() {
        let mut p = Phosphor::new(64, 64);
        frame(&mut p, &[(32, 32)]);
        let before = energy(&p, 32, 32);
        for _ in 0..8 {
            frame(&mut p, &[]);
        }
        let after = energy(&p, 32, 32);
        let (flash, glow) = ((before.0[2], after.0[2]), (before.1[1], after.1[1]));
        assert!(flash.1 < flash.0 / 40, "flash {flash:?}");
        assert!(glow.1 > glow.0 / 2, "glow {glow:?}");
    }

    #[test]
    fn overlay_is_gone_after_the_next_frame() {
        let mut p = Phosphor::new(64, 64);
        frame(&mut p, &[]);
        p.buffer_mut()[5] = 0x00FF_FFFF;
        frame(&mut p, &[(32, 32)]);
        assert_eq!(p.buffer()[5], 0);
    }

    #[test]
    fn clear_resets_everything() {
        let mut p = Phosphor::new(64, 64);
        frame(&mut p, &[(32, 32)]);
        p.buffer_mut()[5] = 1;
        p.clear();
        check_list(&p);
        assert!(p.active.is_empty() && p.buffer().iter().all(|&v| v == 0));
        frame(&mut p, &[]);
        assert!(p.buffer().iter().all(|&v| v == 0));
    }

    #[test]
    fn trail_joins_the_positions_of_a_fast_dot() {
        let mut p = Phosphor::new(400, 100);
        let step = 40;
        let dx = world(200 + step, 400) - world(200, 400);
        for i in 0..8 {
            let (x, y) = (world(40 + i * step, 400), world(50, 100));
            p.begin_frame();
            p.plot(x, y, 255);
            p.trail(x, y, dx, 0, 255);
            p.end_frame();
        }
        for x in 45..240 {
            assert!((p.buffer()[50 * 400 + x] >> 8) & 0xFF > 2, "gap at {x}");
        }
        // The trail itself never flashes, and a resting dot leaves none.
        let mut p = Phosphor::new(400, 100);
        p.trail(0, 0, dx, 0, 255);
        assert!(p.flash.iter().all(|e| *e == [0; 4]));
        p.clear();
        p.trail(0, 0, 0, 0, 255);
        assert!(p.active.is_empty());
    }

    #[test]
    fn moving_ship_leaves_a_trail_without_gaps() {
        let mut p = Phosphor::new(400, 100);
        // A 20-pixel column of dots moving sideways 8 pixels per frame.
        for step in 0..40 {
            let column: Vec<_> = (0..20).map(|i| (20 + step * 8, 40 + i)).collect();
            frame(&mut p, &column);
        }
        // Skip the newest frames, where the flash is still visible.
        let green: Vec<u32> =
            (40..260).map(|x| (p.buffer()[50 * 400 + x] >> 8) & 0xFF).collect();
        for (i, pair) in green.windows(9).enumerate() {
            let (min, max) = (pair.iter().min().unwrap(), pair.iter().max().unwrap());
            assert!(*min > 10 && min * 10 >= max * 6, "gap at {}: {min}..{max}", 40 + i);
        }
        assert!(green[0] < green[219], "the old end must be dimmer");
    }
}
