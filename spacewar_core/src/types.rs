//! Fundamental types shared across the whole core.

/// Fixed-point Q16.16 coordinate. Screen = `[-FP_ONE, +FP_ONE)`.
/// Toroidal wraparound is done explicitly by [`wrap_fp`].
pub type Fp = i32;
pub const FP_ONE: Fp = 1 << 16;
pub const FP_HALF: Fp = 1 << 15;
pub const FP_SCREEN_MIN: Fp = -FP_ONE;
pub const FP_SCREEN_MAX: Fp = FP_ONE - 1;
/// Total screen width in Fp = 2 * FP_ONE = 131072.
pub const FP_WIDTH: Fp = FP_ONE * 2;

/// Binary angle: 0 = 0 rad, 65536 ≡ 0 (wraparound natural).
/// Convention PDP-1: at θ = 0 the nose points towards +y (top of screen).
pub type Angle = u16;
pub const ANGLE_QUARTER: Angle = 16384;
pub const ANGLE_HALF: Angle = 32768;

/// Ship silhouette identifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ShapeId {
    Needle = 0,
    Wedge = 1,
}

/// Snapshot of a ship's state across an hyperspace jump.
/// `x`/`y` are the ship's position at the moment it entered hyperspace —
/// they're the anchor around which the PDP-1's `hp1` randomises the new
/// landing spot (via `add i mx1` after the random displacement).
#[derive(Clone, Copy, Debug)]
pub struct SavedShip {
    pub x: Fp,
    pub y: Fp,
    pub fuel: i16,
    pub torpedoes: u8,
    pub hyperspaces_left: u8,
    pub hyperspace_uncert: i32,
    pub shape: ShapeId,
}

/// One entry of the historic `mtb` table. Polymorphism by tagged enum.
#[derive(Clone, Copy, Debug)]
pub enum Entity {
    /// Empty slot, skipped by the engine.
    None,
    /// Active ship controlled by a player.
    Ship {
        x: Fp,
        y: Fp,
        dx: Fp,
        dy: Fp,
        angle: Angle,
        omega: i16,
        fuel: i16,
        torpedoes: u8,
        reload_timer: u8,
        hyperspaces_left: u8,
        hyperspace_cool: u8,
        hyperspace_uncert: i32,
        prev_control: u8,
        shape: ShapeId,
        flame_seed: u16,
    },
    /// Torpedo in flight.
    Torpedo {
        x: Fp,
        y: Fp,
        dx: Fp,
        dy: Fp,
        life: u8,
        owner: u8,
    },
    /// Phase 1 of hyperspace: invisible, non-colliding.
    HyperspaceHidden {
        timer: u8,
        owner: u8,
        saved: SavedShip,
    },
    /// Phase 2 of hyperspace: breakout test (possibly fails).
    HyperspaceReentry {
        x: Fp,
        y: Fp,
        dx: Fp,
        dy: Fp,
        angle: Angle,
        timer: u8,
        owner: u8,
        saved: SavedShip,
    },
    /// Expanding cloud of particles.
    Explosion {
        x: Fp,
        y: Fp,
        dx: Fp,
        dy: Fp,
        age: u8,
        duration: u8,
        rng: u16,
        /// Player who owns this explosion (0 or 1), for tint colouring.
        owner: u8,
    },
}

/// Historic PDP-1 table size (`nob = 30`).
pub const NUM_SLOTS: usize = 30;
pub type EntityTable = [Entity; NUM_SLOTS];

//
// --------- Controls & sense switches -----------------------------------
//

/// Control bit layout — 4 bits per player, shared between 3.1 and 4.8.
pub const CW_CCW: u8 = 1 << 3;
pub const CW_CW: u8 = 1 << 2;
pub const CW_FIRE: u8 = 1 << 1;
pub const CW_THRUST: u8 = 1 << 0;

#[derive(Clone, Copy, Default, Debug)]
pub struct Controls {
    pub p1: u8,
    pub p2: u8,
}

/// Sense switches SW1..SW6 (see §6.4 of the spec).
pub const SW1_NO_INERTIA: u8 = 1 << 0; // rotation without angular inertia
pub const SW2_LIGHT_STAR: u8 = 1 << 1; // weaker star (no gravity capture)
pub const SW3_AUTO_FIRE: u8 = 1 << 2; // fire without edge detection
pub const SW4_NO_STARFIELD: u8 = 1 << 3; // disable background stars
pub const SW5_STAR_WARP: u8 = 1 << 4; // star teleports instead of killing
pub const SW6_NO_GRAVITY: u8 = 1 << 5; // disable gravity AND central star display
pub const SW7_NO_TORP_WARP: u8 = 1 << 6; // disable torpedo space-warpage (default off
                                         // = warpage ACTIVE, so torpedoes curve)

//
// --------- Colour tint for per-ship rendering ----------------------------
//

/// Colour tint applied to subsequent `Display::plot()` calls.
///
/// The default phosphor emits blue-white → amber (P7 CRT). The `Pink`
/// variant produces a magenta flash → warm pink trail with purple halo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Tint {
    /// Original P7 phosphor: blue-white centre, blue halo, amber decay.
    #[default]
    Default = 0,
    /// Pink-magenta centre, purple halo, warm-pink decay.
    Pink = 1,
}

//
// --------- Wrap helpers ------------------------------------------------
//

/// Wrap a Q16.16 coordinate to the toroidal screen range `[-FP_ONE, +FP_ONE)`.
#[inline]
pub fn wrap_fp(v: Fp) -> Fp {
    // Map v into [0, FP_WIDTH) then shift back.
    // FP_WIDTH = 2^17, so the bitmask `FP_WIDTH - 1` is equivalent to
    // `rem_euclid(FP_WIDTH)` but compiles to a single AND instruction
    // instead of a branch + idiv.  Called hundreds of times per frame
    // (once per `plot` in the phosphor proxy).
    let shifted = v.wrapping_add(FP_ONE);
    let m = shifted & (FP_WIDTH - 1);
    m - FP_ONE
}

//
// --------- (phosphor FIFO was here; moved to spacewar_phosphor crate) --

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_identity_in_range() {
        assert_eq!(wrap_fp(0), 0);
        assert_eq!(wrap_fp(FP_HALF), FP_HALF);
        assert_eq!(wrap_fp(-FP_HALF), -FP_HALF);
        assert_eq!(wrap_fp(FP_ONE - 1), FP_ONE - 1);
        assert_eq!(wrap_fp(-FP_ONE), -FP_ONE);
    }

    #[test]
    fn wrap_overflow_right() {
        assert_eq!(wrap_fp(FP_ONE), -FP_ONE);
        assert_eq!(wrap_fp(FP_ONE + 10), -FP_ONE + 10);
    }

    #[test]
    fn wrap_overflow_left() {
        assert_eq!(wrap_fp(-FP_ONE - 10), FP_ONE - 10);
    }
}
