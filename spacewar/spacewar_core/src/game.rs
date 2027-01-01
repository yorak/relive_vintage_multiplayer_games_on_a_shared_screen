//! `Game` — main state machine, physics and rendering orchestration.
//!
//! A single frame of gameplay (`Game::tick`) performs, in order:
//!   1. Decay the FIFO (phosphor persistence).
//!   2. Update every active entity (ship, torpedo, hyperspace, explosion).
//!   3. Run the O(N²/2) pairwise collision test.
//!   4. Emit the background (scrolling stars + central star).
//!   5. Check for game-over and schedule a restart.
//!
//! No allocation, no `std`, deterministic given identical inputs and seed.

use crate::math::fp_mul;
use crate::outline::{decode_outline, ShapePoints, OT1, OT2};
use crate::rng::Rng;
#[cfg(feature = "stars")]
use crate::stars::{MAG_INTENSITY, STARS};
use crate::traits::Display;
use crate::trig::{cos_q15, sin_q15};
use crate::types::*;

// ─── Historic constants (Spacewar! 4.8) ───────────────────────────────

/// `maa` — angular acceleration per frame. Source: `spacewar4_8pt1` line
/// 13, `maa = 40` octal = **32** decimal. (The 3.1 source has `maa = 10`
/// octal = 8 — different game version, different constant.)
pub const ANGULAR_ACCEL: i16 = 32;
/// `foo` — initial fuel (compteur `-20000₈` → 8192).
pub const FUEL_INITIAL: i16 = 8192;
/// Max torpedoes per player (`tno = 41₈ - 1 = 32`).
pub const TORPEDOES_PER_SHIP: u8 = 32;
/// Reload frames between two torpedoes (`rlt = 20₈ = 16`).
pub const TORP_RELOAD: u8 = 16;
/// Torpedo life in frames (`tlf = 140₈ = 96`).
pub const TORP_LIFE: u8 = 96;
/// Maximum hyperspace uses per match (`mhs = 10₈ = 8`).
pub const HYPERSPACE_MAX: u8 = 8;
/// Hyperspace hidden phase duration (`hd1 = 40₈ = 32`).
pub const HYPER_HIDDEN_FRAMES: u8 = 32;
/// Hyperspace re-entry phase duration (`hd2 = 100₈ = 64`).
pub const HYPER_REENTRY_FRAMES: u8 = 64;
/// Hyperspace cooldown after success (`hd3 = 200₈ = 128`).
pub const HYPER_COOLDOWN_FRAMES: u8 = 128;
/// Per-jump uncertainty increment (`hur = 40000₈ = 16384`).
pub const HYPER_UNCERT_INC: i32 = 16384;
/// Major collision threshold (Chebyshev), `me1 = 6000₈ = 3072`.
pub const HIT_MAJOR: Fp = 3072;
/// Sum threshold (Manhattan), `me1 + me2 = 11000₈ = 4608`.
pub const HIT_SUM: Fp = 4608;
/// Central-star capture squared radius.
///
/// Source (pt2 lines 355-376): after the careful 36-bit `mul` + `scr`
/// sequence, AC holds `r² >> 16` (PDP-1 36-bit product shifted into 18-
/// bit AC).  The comparison `sub str; sma i sza-skp; jmp pof` then
/// triggers the crash when `(r² >> 16) < str`, where `str = 100₈ = 64`.
/// Threshold `r² < 64 × 2^16 = 2048²` PDP-1 units, so the capture
/// *radius* is **2048 / 131072 = 1.56 %** of a half-screen — about
/// 7 px on a 960-wide window.  In my Q16.16 world that r² corresponds
/// to `fp_mul(r,r) < (0.0156)² × FP_ONE = 16 Fp`.
pub const STAR_CAPTURE_R2: Fp = 16;
/// Shift applied to the thrust components (`sac = sar 4s` → /16).
pub const THRUST_SHIFT: u8 = 4;
/// Restart delay after a ship is destroyed.  64 frames ≈ 2.5 s at
/// 26 Hz — enough for the explosion to play out plus a brief pause.
pub const RESTART_DELAY: i16 = 64;

/// Initial ship angles — from the PDP-1 source (pt2 lines 612-618).
///
/// `lac (144420 / dac nth` sets ONLY ship 1's angle.  Ship 2's angle
/// (`nth+1`) is never written and stays at 0 after the `clear`.
///
/// Convention: at θ=0 the nose points +y (up).
///
///   Ship 1 at (+0.5, +0.5): θ = 144420₈ = 51472 dec → 0x3244 u16 ≈ 70.7°.
///     Nose direction ≈ (−0.94, +0.33) — facing left-and-up, NOT at the star.
///   Ship 2 at (−0.5, −0.5): θ = 0 → nose points straight up (+y),
///     NOT at the star either.
///
/// Neither ship starts facing the central star — players must manoeuvre
/// before they can engage.  This matches the original gameplay feel.
const SHIP1_INITIAL_ANGLE: Angle = 0x3244;
const SHIP2_INITIAL_ANGLE: Angle = 0x0000;

// ─── Game state ───────────────────────────────────────────────────────

pub struct Game {
    pub entities: EntityTable,
    pub scores: Scores,
    pub player_count: usize,
    pub rng: Rng,
    pub restart_timer: i16, // >0 means a restart is pending
    pub scroll_x: u16,      // 0..8192 position of starfield scroll
    pub scroll_redraw_c: u8,
    pub scroll_move_c: u8,
    pub star_phase: u8, // which 1/4 of the catalogue to redraw this cycle
    pub sense_sw: u8,
    pub shape_needle: ShapePoints,
    pub shape_wedge: ShapePoints,
    /// Frame counter, useful for backends wanting to time effects.
    pub frame: u32,
    /// Set when a player reaches 10 points. The value is the zero-based
    /// player index. Cleared when the next match is constructed.
    pub match_winner: Option<u8>,
}

impl Default for Game {
    fn default() -> Self {
        Self::new()
    }
}

impl Game {
    /// Construct the unchanged classic two-player game.
    pub fn new() -> Self {
        Self::with_player_count(2)
    }

    /// Construct a local free-for-all with 2..=MAX_PLAYERS participants.
    pub fn with_player_count(player_count: usize) -> Self {
        assert!((2..=MAX_PLAYERS).contains(&player_count));
        let shape_needle = decode_outline(OT1);
        let shape_wedge = decode_outline(OT2);
        let mut g = Self {
            entities: [Entity::None; NUM_SLOTS],
            scores: [0; MAX_PLAYERS],
            player_count,
            rng: Rng::new(),
            restart_timer: 0,
            scroll_x: 0,
            scroll_redraw_c: 0,
            scroll_move_c: 0,
            star_phase: 0,
            sense_sw: 0,
            shape_needle,
            shape_wedge,
            frame: 0,
            match_winner: None,
        };
        g.reset_match();
        g
    }

    /// Reset the current round while retaining scores and the player roster.
    pub fn reset_match(&mut self) {
        self.entities = [Entity::None; NUM_SLOTS];
        for player in 0..self.player_count {
            self.entities[player] = Self::spawn_ship(player);
        }
        self.restart_timer = 0;
    }

    /// Deterministic spawn state. The first two entries are byte-for-byte
    /// compatible with the classic game; additional players use fixed points.
    fn spawn_ship(player: usize) -> Entity {
        let half = FP_ONE / 2;
        let edge = FP_ONE * 3 / 4;
        let (x, y, angle) = match player {
            0 => (half, half, SHIP1_INITIAL_ANGLE),
            1 => (-half, -half, SHIP2_INITIAL_ANGLE),
            2 => (-half, half, ANGLE_HALF),
            3 => (half, -half, ANGLE_QUARTER),
            4 => (0, edge, ANGLE_HALF),
            5 => (0, -edge, 0),
            6 => (edge, 0, ANGLE_QUARTER),
            _ => (-edge, 0, ANGLE_HALF.wrapping_add(ANGLE_QUARTER)),
        };
        Entity::Ship {
            x,
            y,
            dx: 0,
            dy: 0,
            angle,
            omega: 0,
            fuel: FUEL_INITIAL,
            torpedoes: TORPEDOES_PER_SHIP,
            reload_timer: 0,
            hyperspaces_left: HYPERSPACE_MAX,
            hyperspace_cool: 0,
            hyperspace_uncert: 0,
            prev_control: 0,
            shape: if player % 2 == 0 { ShapeId::Needle } else { ShapeId::Wedge },
            flame_seed: match player {
                0 => 0xa1b2,
                1 => 0xc3d4,
                _ => 0xa1b2u16.wrapping_add((player as u16).wrapping_mul(0x1e31)),
            },
        }
    }

    /// Execute one frame's worth of game logic.
    ///
    /// - `controls` holds the current 4-bit control word for each player.
    /// - `display` receives every phosphorescent point this frame via
    ///   its `plot` method.  The display implementation decides how to
    ///   persist / bloom / colourise them (see `spacewar_phosphor`).
    pub fn tick<D: Display>(&mut self, controls: Controls, display: &mut D) {
        self.frame = self.frame.wrapping_add(1);

        display.begin_frame();

        // 1. Update all entities. We iterate by index and mutate in place.
        for i in 0..NUM_SLOTS {
            if matches!(self.entities[i], Entity::None) {
                continue;
            }
            display.set_tint(Tint::for_player(entity_owner(i, &self.entities[i])));
            match self.entities[i] {
                Entity::None => {}
                Entity::Ship { .. } => self.ship_update(i, controls, display),
                Entity::Torpedo { .. } => self.torpedo_update(i, display),
                Entity::HyperspaceHidden { .. } => self.hyper_hidden_update(i),
                Entity::HyperspaceReentry { .. } => self.hyper_reentry_update(i, display),
                Entity::Explosion { .. } => self.explosion_update(i, display),
            }
        }
        display.set_tint(Tint::Default);

        // 2. Collisions.
        self.detect_collisions();

        // 3. Background rendering.
        #[cfg(feature = "stars")]
        self.render_starfield(display);
        self.render_central_star(display);

        // 4. Game-over handling.
        self.check_game_over();

        display.end_frame();
    }

    // ───────────────────────────────────────────────────────────────
    // Ship update
    // ───────────────────────────────────────────────────────────────

    fn ship_update<D: Display>(&mut self, idx: usize, controls: Controls, display: &mut D) {
        // Destructure the ship entity (Entity is Copy, so this is cheap).
        let (
            mut x,
            mut y,
            mut dx,
            mut dy,
            mut angle,
            mut omega,
            mut fuel,
            mut torpedoes,
            mut reload_timer,
            hyperspaces_left,
            mut hyperspace_cool,
            hyperspace_uncert,
            prev_control,
            shape,
            flame_seed,
        ) = match self.entities[idx] {
            Entity::Ship {
                x,
                y,
                dx,
                dy,
                angle,
                omega,
                fuel,
                torpedoes,
                reload_timer,
                hyperspaces_left,
                hyperspace_cool,
                hyperspace_uncert,
                prev_control,
                shape,
                flame_seed,
            } => (
                x,
                y,
                dx,
                dy,
                angle,
                omega,
                fuel,
                torpedoes,
                reload_timer,
                hyperspaces_left,
                hyperspace_cool,
                hyperspace_uncert,
                prev_control,
                shape,
                flame_seed,
            ),
            _ => return,
        };

        let cw = controls.words[idx];

        // --- (a) Hyperspace trigger: both rotate bits pressed on this
        //         frame, rising edge vs the previous frame. ---
        let edge = cw & !prev_control;
        let both_rotate = CW_CCW | CW_CW;
        if (edge & both_rotate) == both_rotate && hyperspace_cool == 0 && hyperspaces_left > 0 {
            // Save snapshot and switch the slot to HyperspaceHidden.
            let saved = SavedShip {
                x,
                y,
                fuel,
                torpedoes,
                hyperspaces_left: hyperspaces_left - 1,
                hyperspace_uncert,
                shape,
            };
            self.entities[idx] = Entity::HyperspaceHidden {
                timer: HYPER_HIDDEN_FRAMES,
                owner: idx as u8,
                saved,
            };
            return;
        }

        // --- (b) Rotation ---
        if cw & CW_CCW != 0 {
            omega = omega.saturating_add(ANGULAR_ACCEL);
        }
        if cw & CW_CW != 0 {
            omega = omega.saturating_sub(ANGULAR_ACCEL);
        }
        if self.sense_sw & SW1_NO_INERTIA != 0 {
            // Fixed rotation step, no inertia.
            omega = 0;
            if cw & CW_CCW != 0 {
                angle = angle.wrapping_add(256);
            }
            if cw & CW_CW != 0 {
                angle = angle.wrapping_sub(256);
            }
        } else {
            // Integrate omega into angle (omega is signed, angle wraps u16).
            angle = angle.wrapping_add(omega as u16);
        }

        // --- (c) Gravity towards the central star ---
        let mut ax: Fp = 0;
        let mut ay: Fp = 0;
        if self.sense_sw & SW6_NO_GRAVITY == 0 {
            let r2 = fp_mul(x, x).saturating_add(fp_mul(y, y));
            if r2 < STAR_CAPTURE_R2 {
                self.handle_ship_in_star(idx);
                return;
            }
            // Proper Newtonian gravity: a = -pos / r³ (so magnitude ∝ 1/r²).
            // Previous code did -pos/r² which is actually a 1/r falloff and
            // was pulling ships in far too aggressively from a distance.
            // Source: 4.8 `integrate` macro (lines around 1360 of pt1) ≈
            // `lac pos; scr 10s; div r³; sar 6s` — i.e. pos-component over
            // r³, shifted by `grv = sar 6s`.
            let inv_r = crate::math::inv_sqrt_q16(x, y); // 1/r   Q16.16
            let inv_r2 = fp_mul(inv_r, inv_r); // 1/r²  Q16.16
            let inv_r3 = fp_mul(inv_r2, inv_r); // 1/r³  Q16.16
            let inv_r3 = if self.sense_sw & SW2_LIGHT_STAR != 0 {
                // SW2 (F2) = "light central star".  PDP-1 `szs i 20 ; scr 2s`
                // (pt2 line 385-386) skips an additional `scr 2s` (i.e. /4)
                // on the r³ divisor when SS2 is set — making the divisor
                // 4× larger and therefore gravity 4× weaker.
                inv_r3 >> 2
            } else {
                inv_r3
            };
            // `grv = sar 6s` in the source — BUT the PDP-1 `integrate`
            // macro also shifts the position right 10 bits before the
            // division by r³ (`scr 9s + scr 1s`), plus a variable shift
            // via `varsft/undosft` that depends on the magnitude of r².
            // Since we compute 1/r³ directly in Q16.16 without that whole
            // normalisation dance, a straight `>> 6` gives a gravity ~16×
            // too strong. Empirically `>> 10` reproduces a ~6 s radial
            // free-fall from (0.5, 0.5), matching period-of-orbit
            // accounts of the original game (5–10 s).
            // Gravity must be symmetric regardless of quadrant.
            // Computing fp_mul on signed values then >> 10 introduces
            // a 1-bit asymmetry (arithmetic shift rounds toward −∞).
            // Fix: compute magnitude on absolute values, then negate.
            let gx = fp_mul(x.wrapping_abs(), inv_r3) >> 10;
            let gy = fp_mul(y.wrapping_abs(), inv_r3) >> 10;
            ax = if x > 0 { -gx } else { gx };
            ay = if y > 0 { -gy } else { gy };
        }

        // --- (d) Thrust ---
        if cw & CW_THRUST != 0 && fuel > 0 {
            // Nose direction at angle `a` is `(-sin(a), cos(a))` (matches
            // the outline rotation matrix used in `emit_ship_outline`).
            let s = sin_q15(angle) as Fp; // ±32767
            let c = cos_q15(angle) as Fp;
            ax = ax.saturating_sub(s >> THRUST_SHIFT);
            ay = ay.saturating_add(c >> THRUST_SHIFT);
            fuel -= 1;
        }

        // --- (e) Euler integration ---
        dx = dx.saturating_add(sar_sym(ax, 3));
        dy = dy.saturating_add(sar_sym(ay, 3));
        x = wrap_fp(x.wrapping_add(sar_sym(dx, 3)));
        y = wrap_fp(y.wrapping_add(sar_sym(dy, 3)));

        // --- (f) Ship outline into the FIFO ---
        let shape_points = match shape {
            ShapeId::Needle => &self.shape_needle,
            ShapeId::Wedge => &self.shape_wedge,
        };
        Self::emit_ship_outline(display, x, y, angle, shape_points);
        let (step_x, step_y) = (sar_sym(dx, 3), sar_sym(dy, 3));
        for_each_outline_point(x, y, angle, shape_points, |px, py| {
            display.trail(px, py, step_x, step_y, 255);
        });

        // --- (g) Engine flame ---
        if cw & CW_THRUST != 0 && fuel > 0 {
            Self::emit_flame(display, &mut self.rng, x, y, angle);
        }

        // --- (h) Torpedo launch ---
        reload_timer = reload_timer.saturating_sub(1);
        let fire_edge = (cw & CW_FIRE) != 0 && (prev_control & CW_FIRE) == 0;
        let fire_auto = (self.sense_sw & SW3_AUTO_FIRE != 0) && (cw & CW_FIRE != 0);
        let fire_now = (fire_edge || fire_auto) && reload_timer == 0 && torpedoes > 0;

        if fire_now
            && self.launch_torpedo(idx as u8, x, y, angle, dx, dy)
        {
            torpedoes -= 1;
            reload_timer = TORP_RELOAD;
        }

        // --- (i) Decrement hyperspace cooldown ---
        hyperspace_cool = hyperspace_cool.saturating_sub(1);

        // --- (j) Write back the mutated state ---
        self.entities[idx] = Entity::Ship {
            x,
            y,
            dx,
            dy,
            angle,
            omega,
            fuel,
            torpedoes,
            reload_timer,
            hyperspaces_left,
            hyperspace_cool,
            hyperspace_uncert,
            prev_control: cw,
            shape,
            flame_seed,
        };
    }

    /// Emit all vertices of a ship's silhouette after rotation/translation.
    fn emit_ship_outline<D: Display>(
        display: &mut D,
        cx: Fp,
        cy: Fp,
        angle: Angle,
        shape: &ShapePoints,
    ) {
        for_each_outline_point(cx, cy, angle, shape, |px, py| display.plot(px, py, 255));
    }

    /// Engine flame — a straight trail of dots extending rearward from
    /// the ship's tail. Reproduces 4.8 `sq6`..`sq9`:
    ///
    /// ```text
    /// ranct sar 9s, sar 4s, .src    ; .src = |rand >> 13| ∈ 0..15
    /// scale .sn, 8s, .ssn           ; .ssn = sin >> 8
    /// scale .cs, 8s, .scn           ; .scn = cos >> 8
    /// sq7, count i mfu, st2         ; -- fuel--
    ///      dzm i mfu
    ///      jmp sq9
    /// st2, yincr .sx1, .sy1, sub    ; sx1 += ssn, sy1 -= scn  (rearward)
    ///      dispt i, .sy1            ; display dot
    ///      count .src, sq7          ; loop .src times
    /// ```
    ///
    /// The dots ACCUMULATE (no reset inside the loop), producing a
    /// line of N contiguous points from the ship's tail going backward.
    /// With the phosphor trail this looks like a continuous flame.
    fn emit_flame<D: Display>(display: &mut D, rng: &mut Rng, cx: Fp, cy: Fp, angle: Angle) {
        // sin/cos in Q1.15 (±32767). `>> 8` → step ≈ ±128 Q1.15 units.
        // Convert to Fp (Q16.16) by shifting left 1 (Q1.15 → Q16.16 is ×2).
        let s = sin_q15(angle) as i32;
        let c = cos_q15(angle) as i32;
        let step_x = (s >> 8) << 1; // +sin/256, in Fp
        let step_y = -((c >> 8) << 1); // -cos/256, in Fp (= "rearward y")

        // Starting point: ship tail (one ship-half backward from centre).
        // In 4.8 `.sx1 = mx1 - 2*(sin >> 5)` at flame time; equivalent Fp
        // offset is ≈ 2048 Q1.15 = 4096 Fp in the back direction.
        let mut x = cx.wrapping_add((s * 2048) >> 14);
        let mut y = cy.wrapping_sub((c * 2048) >> 14);

        // Random count 0..=15 — the `ranct` macro with `sar 9s`/`sar 4s`
        // yields |rand >> 13|.
        let count = ((rng.next18() >> 13) & 0xF) as usize;

        for _ in 0..count {
            x = x.wrapping_add(step_x);
            y = y.wrapping_add(step_y);
            display.plot(x, y, 220);
        }
    }

    /// Try to install a torpedo in the first free slot. Returns `true` on success.
    fn launch_torpedo(
        &mut self,
        owner: u8,
        ship_x: Fp,
        ship_y: Fp,
        angle: Angle,
        ship_dx: Fp,
        ship_dy: Fp,
    ) -> bool {
        // Player slots are reserved; only the shared tail can hold torpedoes.
        let slot = (self.player_count..NUM_SLOTS)
            .find(|&i| matches!(self.entities[i], Entity::None));
        let Some(slot) = slot else {
            return false;
        };

        let s = sin_q15(angle) as Fp;
        let c = cos_q15(angle) as Fp;

        // Nose direction is (-sin, cos). Offset the spawn by ~1/32 screen-width
        // forward so the torpedo doesn't collide with its launcher on frame 0.
        const NOSE_OFFSET_Q15: Fp = 2048;
        let nose_dx = -((s * NOSE_OFFSET_Q15) >> 14); // Q15 * Q15 >> 14 ≈ Q16
        let nose_dy = (c * NOSE_OFFSET_Q15) >> 14;
        let tx = wrap_fp(ship_x.wrapping_add(nose_dx));
        let ty = wrap_fp(ship_y.wrapping_add(nose_dy));

        // Initial velocity: inherit ship velocity, then add (-sin, cos) × tvl.
        // Source (pt1 line 15): `tvl, 7, sar 4s` → PDP-1 adds sin/16, cos/16.
        // On PDP-1 sin ranges in 18-bit (±131071) and half-screen = 131072,
        // so sin/16 max = 8192 units = 6.25 % of half-screen per frame.
        // In my world sin is Q1.15 (±32767) but half-screen = FP_ONE = 65536,
        // i.e. the sin range is *half* the half-screen (not equal to it like
        // on the PDP-1).  To hit the same 6.25 %/frame velocity ratio I need
        // (sin>>4)<<1 = sin>>3 in Fp units — not sin>>4, which would only
        // give 3.125 %/frame (half the historical speed).
        let torp_dx = ship_dx.saturating_sub(s >> 3);
        let torp_dy = ship_dy.saturating_add(c >> 3);

        self.entities[slot] = Entity::Torpedo {
            x: tx,
            y: ty,
            dx: torp_dx,
            dy: torp_dy,
            life: TORP_LIFE,
            owner,
        };
        true
    }

    // ───────────────────────────────────────────────────────────────
    // Star capture (ship immersion)
    // ───────────────────────────────────────────────────────────────

    fn handle_ship_in_star(&mut self, idx: usize) {
        if self.sense_sw & SW5_STAR_WARP != 0 {
            // Respawn at the ship's own starting corner.
            //
            // The PDP-1 original (pt2 line 539) sets x = y = 377777₈,
            // which falls outside the circular CRT — the ship vanishes
            // momentarily, then drifts back under gravity.  On our
            // rectangular screen that point is visible and looks odd,
            // so we send each ship back to its initial position instead.
            if let Entity::Ship { x, y, dx, dy, angle, omega, .. } = &mut self.entities[idx] {
                if let Entity::Ship { x: sx, y: sy, angle: initial_angle, .. } = Self::spawn_ship(idx) {
                    *x = sx;
                    *y = sy;
                    *angle = initial_angle;
                }
                *dx = 0;
                *dy = 0;
                *omega = 0;
            }
        } else {
            // Normal behaviour: explode.
            let (x, y, dx, dy) = if let Entity::Ship { x, y, dx, dy, .. } = self.entities[idx] {
                (x, y, dx, dy)
            } else {
                return;
            };
            self.entities[idx] = Entity::Explosion {
                x,
                y,
                dx: dx >> 3,
                dy: dy >> 3,
                age: 0,
                duration: 16,
                rng: self.rng.next_u16(),
                owner: idx as u8,
            };
        }
    }

    // ───────────────────────────────────────────────────────────────
    // Torpedo update
    // ───────────────────────────────────────────────────────────────

    fn torpedo_update<D: Display>(&mut self, idx: usize, display: &mut D) {
        let (mut x, mut y, mut dx, mut dy, mut life, owner) = match self.entities[idx] {
            Entity::Torpedo {
                x,
                y,
                dx,
                dy,
                life,
                owner,
            } => (x, y, dx, dy, life, owner),
            _ => return,
        };

        if life == 0 {
            // End of life → small puff explosion.
            //
            // Source (pt2 lines 206-210, `tcr` routine):
            //     count i ma1, tc1    ; life expired?
            //     lac (mex 400000     ; yes → switch to explosion routine
            //     dac i ml1
            //     law i 2             ; explosion duration = 2 frames
            //     dac i ma1
            //     law 20              ; mb1 = 16 → ~2 particles/frame
            //
            // The original replaces the torpedo with a tiny 2-frame
            // explosion.  We mirror that with a short `Entity::Explosion`.
            self.entities[idx] = Entity::Explosion {
                x,
                y,
                dx: dx >> 3,
                dy: dy >> 3,
                age: 0,
                duration: 4, // brief puff (~150 ms at 26 Hz)
                rng: self.rng.next_u16(),
                owner,
            };
            return;
        }

        // "Space warpage" — a famously weird Spacewar feature where
        // torpedoes are deflected as if the central star warped
        // spacetime around them.
        //
        // Source (pt2 lines 219-233, the `tc1` routine):
        //     tc1, lac i mx1    ; AC = torp x
        //          sar 9s       ; AC >>= 9
        //          xct the      ; `the = sar 9s` by default → total 18
        //     mdy, add ndy      ; dy += AC   (≈ 0 with default `the`)
        //          dac i mdy
        //          sar 3s
        //          add i my1
        //          dac i my1    ; y  = y + dy >> 3
        //          sar 9s       ; AC = (new y) >> 9
        //          xct the
        //     mdx, add ndx      ; dx += AC
        //          dac i mdx
        //          sar 3s
        //          add i mx1
        //          dac i mx1    ; x  = x + dx >> 3
        //
        // With the shipped `the = sar 9s` the effective shift is 18,
        // which zeroes out on 18-bit words: **warpage is DISABLED by
        // default in 4.8**.  To enable it, players overwrote `the` in
        // memory (typically to `cma`, 1's-complement negate), giving
        // an attractive curl that sends torpedoes into clockwise orbits
        // around the central star with a ~15 s period.
        //
        // I expose this as a sense-switch (F7 `SW7_NO_TORP_WARP`,
        // default *clear* = warpage ON).  I also gate it on SW6 being
        // clear: no central star → no warpage, as requested.
        let warp_active =
            self.sense_sw & SW6_NO_GRAVITY == 0 && self.sense_sw & SW7_NO_TORP_WARP == 0;

        // dy → y  (interleaved like the PDP-1)
        if warp_active {
            dy = dy.wrapping_sub(x >> 9); // "cma" form → -x/512 per frame
        }
        y = wrap_fp(y.wrapping_add(dy >> 3));

        // dx → x  (using the NEW y, per source order)
        if warp_active {
            dx = dx.wrapping_sub(y >> 9);
        }
        x = wrap_fp(x.wrapping_add(dx >> 3));

        life -= 1;

        display.plot(x, y, 220);

        self.entities[idx] = Entity::Torpedo {
            x,
            y,
            dx,
            dy,
            life,
            owner,
        };
    }

    // ───────────────────────────────────────────────────────────────
    // Explosion update
    // ───────────────────────────────────────────────────────────────

    fn explosion_update<D: Display>(&mut self, idx: usize, display: &mut D) {
        let (mut x, mut y, dx, dy, mut age, duration, mut prng, owner) = match self.entities[idx] {
            Entity::Explosion {
                x,
                y,
                dx,
                dy,
                age,
                duration,
                rng,
                owner,
            } => (x, y, dx, dy, age, duration, rng, owner),
            _ => return,
        };

        age += 1;
        if age >= duration {
            self.entities[idx] = Entity::None;
            return;
        }

        // Drift with inherited velocity (amortised /8 applied at creation).
        x = wrap_fp(x.wrapping_add(dx));
        y = wrap_fp(y.wrapping_add(dy));

        // Number of particles decreases with age.
        let remaining = duration - age;
        let n_particles = (remaining / 2).max(1);
        // Spread grows a bit then shrinks; simple linear model: peak at mid-age.
        let half = duration / 2;
        let spread_scale = if age <= half {
            age as i32 * (FP_ONE / 40) / (half as i32).max(1)
        } else {
            (duration - age) as i32 * (FP_ONE / 40) / (half as i32).max(1)
        };

        for _ in 0..n_particles {
            prng = prng.wrapping_mul(25173).wrapping_add(13849);
            let rx = ((prng as i16) as i32).wrapping_mul(spread_scale) >> 15;
            let ry = (((prng >> 8) as i16) as i32).wrapping_mul(spread_scale) >> 15;
            display.plot(x.wrapping_add(rx), y.wrapping_add(ry), 220);
        }

        self.entities[idx] = Entity::Explosion {
            x,
            y,
            dx,
            dy,
            age,
            duration,
            rng: prng,
            owner,
        };
    }

    // ───────────────────────────────────────────────────────────────
    // Hyperspace
    // ───────────────────────────────────────────────────────────────

    fn hyper_hidden_update(&mut self, idx: usize) {
        let (timer, owner, saved) = match self.entities[idx] {
            Entity::HyperspaceHidden {
                timer,
                owner,
                saved,
            } => (timer, owner, saved),
            _ => return,
        };

        if timer > 0 {
            self.entities[idx] = Entity::HyperspaceHidden {
                timer: timer - 1,
                owner,
                saved,
            };
            return;
        }

        // Timer expired → randomise a new landing spot around the saved
        // position.  Source (pt2 `hp1`, lines 243-251):
        //
        //     random          ; AC = random 18-bit
        //     scr 9s          ; spread across AC:IO
        //     sir 9s
        //     xct hr1         ; hr1 = scl 9s  → net identity-ish
        //     add i mx1       ; AC += saved_x
        //     dac i mx1       ; new x = saved_x + random_offset
        //     swap
        //     add i my1
        //     dac i my1       ; new y = saved_y + random_offset_2
        //
        // The net displacement on PDP-1 is roughly ±half-screen in each
        // axis — and since my world wraps at ±FP_ONE (= half-screen),
        // a `next_signed() >> 1` offset (±~FP_ONE ≈ ±half-screen)
        // re-distributes the ship anywhere on the toroidal playfield.
        //
        // Velocity is zeroed here, matching `dzm i mdx; dzm i mdy`.
        // The re-entry phase (hp3) will give it a fresh random velocity
        // at scale `hr2 = scl 4s`.
        let dx_off = self.rng.next_signed() >> 1;
        let dy_off = self.rng.next_signed() >> 1;
        let new_x = wrap_fp(saved.x.wrapping_add(dx_off));
        let new_y = wrap_fp(saved.y.wrapping_add(dy_off));

        // Re-entry random velocity (hr2 = scl 4s → ~±1/32 screen/frame,
        // modest kick).  Angle is also randomised.
        let vx = self.rng.next_signed() >> 10; // ±~128 Fp/frame
        let vy = self.rng.next_signed() >> 10;
        let ang = self.rng.next_u16() as Angle;

        self.entities[idx] = Entity::HyperspaceReentry {
            x: new_x,
            y: new_y,
            dx: vx,
            dy: vy,
            angle: ang,
            timer: HYPER_REENTRY_FRAMES,
            owner,
            saved,
        };
    }

    fn hyper_reentry_update<D: Display>(&mut self, idx: usize, display: &mut D) {
        let (x, y, dx, dy, angle, timer, owner, saved) = match self.entities[idx] {
            Entity::HyperspaceReentry {
                x,
                y,
                dx,
                dy,
                angle,
                timer,
                owner,
                saved,
            } => (x, y, dx, dy, angle, timer, owner, saved),
            _ => return,
        };

        // During the re-entry flicker, draw the ship outline so the
        // player can see where they will materialise.  The PDP-1 only
        // plotted a single dot here, but the P7 phosphor persistence
        // made it visually prominent; without phosphor, a lone pixel
        // is virtually invisible.  Drawing the outline every other
        // frame gives a clear blink effect on all display backends.
        if (self.frame >> 2) & 1 == 0 {
            let shape_points = match saved.shape {
                ShapeId::Needle => &self.shape_needle,
                ShapeId::Wedge => &self.shape_wedge,
            };
            Self::emit_ship_outline(display, x, y, angle, shape_points);
        }

        if timer > 0 {
            self.entities[idx] = Entity::HyperspaceReentry {
                x,
                y,
                dx,
                dy,
                angle,
                timer: timer - 1,
                owner,
                saved,
            };
            return;
        }

        // Timer expired → breakout test.
        let new_uncert = saved.hyperspace_uncert.saturating_add(HYPER_UNCERT_INC);
        let rand_neg = self.rng.next_negative(); // ∈ [-131071, 0]
        let sum = rand_neg.saturating_add(new_uncert);

        if sum >= 0 {
            // Failure → explosion.
            self.entities[idx] = Entity::Explosion {
                x,
                y,
                dx: 0,
                dy: 0,
                age: 0,
                duration: 20,
                rng: self.rng.next_u16(),
                owner,
            };
        } else {
            // Success → restore a normal ship.
            self.entities[owner as usize] = Entity::Ship {
                x,
                y,
                dx,
                dy,
                angle,
                omega: 0,
                fuel: saved.fuel,
                torpedoes: saved.torpedoes,
                reload_timer: 0,
                hyperspaces_left: saved.hyperspaces_left,
                hyperspace_cool: HYPER_COOLDOWN_FRAMES,
                hyperspace_uncert: new_uncert,
                prev_control: 0,
                shape: saved.shape,
                flame_seed: self.rng.next_u16(),
            };
            // Every player owns a reserved slot for the whole round.
            if owner as usize != idx {
                self.entities[idx] = Entity::None;
            }
        }
    }

    // ───────────────────────────────────────────────────────────────
    // Collision detection — octagonal (|dx|<m ∧ |dy|<m ∧ |dx|+|dy|<m+m/2)
    // ───────────────────────────────────────────────────────────────

    fn detect_collisions(&mut self) {
        // Gather collidable coordinates. A ship, torpedo or re-entering
        // ship can collide; explosions and hidden-phase ships cannot.
        for i in 0..NUM_SLOTS {
            let Some((xi, yi)) = collidable_pos(&self.entities[i]) else {
                continue;
            };

            for j in (i + 1)..NUM_SLOTS {
                let Some((xj, yj)) = collidable_pos(&self.entities[j]) else {
                    continue;
                };

                // Toroidal distance: take minimum of direct and wrap-around.
                let dx_raw = xi.wrapping_sub(xj);
                let dx = torus_abs(dx_raw);
                let dy_raw = yi.wrapping_sub(yj);
                let dy = torus_abs(dy_raw);

                if dx < HIT_MAJOR && dy < HIT_MAJOR && dx + dy < HIT_SUM {
                    self.explode_pair(i, j);
                    // Entity i is now an Explosion — no point checking any
                    // further j's against a stale position.
                    break;
                }
            }
        }
    }

    fn explode_pair(&mut self, i: usize, j: usize) {
        let (xi, yi, dxi, dyi) = velocity_and_pos(&self.entities[i]);
        let (xj, yj, dxj, dyj) = velocity_and_pos(&self.entities[j]);
        let oi = entity_owner(i, &self.entities[i]);
        let oj = entity_owner(j, &self.entities[j]);
        self.entities[i] = Entity::Explosion {
            x: xi,
            y: yi,
            dx: dxi >> 3,
            dy: dyi >> 3,
            age: 0,
            duration: 20,
            rng: self.rng.next_u16(),
            owner: oi,
        };
        self.entities[j] = Entity::Explosion {
            x: xj,
            y: yj,
            dx: dxj >> 3,
            dy: dyj >> 3,
            age: 0,
            duration: 20,
            rng: self.rng.next_u16(),
            owner: oj,
        };
    }

    // ───────────────────────────────────────────────────────────────
    // Starfield + central star
    // ───────────────────────────────────────────────────────────────

    #[cfg(feature = "stars")]
    fn render_starfield<D: Display>(&mut self, display: &mut D) {
        if self.sense_sw & SW4_NO_STARFIELD != 0 {
            return;
        }

        // Historic cadence (4.8 `bck`): only every 3rd game frame do we
        // even consider drawing stars (`isp bcc`).
        self.scroll_redraw_c = self.scroll_redraw_c.wrapping_add(1);
        if self.scroll_redraw_c < 3 {
            return;
        }
        self.scroll_redraw_c = 0;

        // Twinkling — each call draws only ¼ of the catalogue (the stars
        // whose index has the current phase).  Over 4 consecutive draw
        // cycles (~460 ms) every star gets exactly one redraw; between
        // draws the phosphor fades visibly, so stars flicker individually
        // rather than all glowing in lockstep.  This matches the PDP-1
        // `dislis` walk, which only renders the subset of the catalogue
        // whose X is within the current `fpr` window.
        self.star_phase = (self.star_phase + 1) & 0x3;
        let phase = self.star_phase as usize;

        for (i, &(sx, sy, mag)) in STARS.iter().enumerate() {
            if (i & 0x3) != phase {
                continue;
            }
            // Wrapped RA coordinate in [0, 8192).
            let wrapped = (sx as i32 - self.scroll_x as i32).rem_euclid(8192);
            let x_fp = (wrapped - 4096) * 16;
            let y_fp = (sy as i32) * 128;
            let intensity = MAG_INTENSITY[mag as usize];
            display.plot(x_fp, y_fp, intensity);
        }

        // Scroll cadence.  `render_starfield` only reaches this point once
        // every 3 game-frames (the early `scroll_redraw_c < 3` return
        // gates us).  Advancing one RA unit per call gives ~8.7 steps/s,
        // i.e. ~1.0 px/s on a 960-wide window — visibly drifting without
        // feeling frenetic.  The PDP-1 stock cadence (1 unit / 32 frames)
        // would only give ~0.1 px/s here, which is imperceptible.
        self.scroll_x = (self.scroll_x + 1) % 8192;
    }

    fn render_central_star<D: Display>(&mut self, display: &mut D) {
        if self.sense_sw & SW6_NO_GRAVITY != 0 {
            return;
        }

        // Faithful to 4.8 `blp` → `bpt` → `starp`:
        //   * `starp` macro does  `add .bx / swap / add .by / swap / dpy`,
        //     WITHOUT clearing AC+IO between iterations. So the positions
        //     ACCUMULATE: dot 1 is at (bx, by), dot 2 at (2bx, 2by), etc.
        //   * `bds` is `repeat 10, starp`, then the mirror block
        //     `cma; swap; cma; swap; jmp bjm` negates AC+IO and runs the
        //     whole thing again in the opposite direction.
        //   * `bpt` jumps into `bds` at a random offset so between 1 and
        //     10 starps actually execute per direction.
        //
        // Net effect: each frame draws a RADIAL LINE of dots passing
        // through the origin, in a random direction. Over ~1 s of phosphor
        // persistence this produces a soft diffuse cross, rotating frame
        // to frame. This is the "+" glyph of the classical Spacewar star.
        let bx = self.rng.next_signed() >> 9; // ≈ ±0.4 % of screen per step
        let by = self.rng.next_signed() >> 9;

        // 4.8 gets N = 10 minus `random >> 15 & 3`, i.e. 7..=10 dots per
        // direction. We reproduce that.
        let skip = ((self.rng.next18() >> 15) & 0x3) as i32;
        let n = 10 - skip;

        let mut ax: Fp = 0;
        let mut ay: Fp = 0;
        for _ in 0..n {
            ax = ax.wrapping_add(bx);
            ay = ay.wrapping_add(by);
            display.plot(ax, ay, 255);
            display.plot(ax.wrapping_neg(), ay.wrapping_neg(), 255);
        }
    }

    // ───────────────────────────────────────────────────────────────
    // Game-over handling
    // ───────────────────────────────────────────────────────────────

    fn check_game_over(&mut self) {
        let mut alive = 0;
        let mut survivor = None;
        for player in 0..self.player_count {
            if is_alive(&self.entities[player]) {
                alive += 1;
                survivor = Some(player);
            }
        }

        // With any roster size, a round ends only when fewer than two
        // players remain. The sole survivor scores; a draw scores nothing.
        if alive > 1 {
            return;
        }

        if self.restart_timer == 0 {
            if let Some(player) = survivor {
                self.scores[player] = self.scores[player].saturating_add(1);
            }
            if let Some(winner) = (0..self.player_count).find(|&p| self.scores[p] >= 10) {
                self.match_winner = Some(winner as u8);
                self.scores = [0; MAX_PLAYERS];
            }
            self.restart_timer = RESTART_DELAY;
        }
        self.restart_timer -= 1;
        if self.restart_timer <= 0 {
            self.reset_match();
        }
    }
}

// ─── Helpers (module-private) ─────────────────────────────────────────

/// Call `f` with the world position of every vertex of a ship's silhouette.
fn for_each_outline_point(
    cx: Fp,
    cy: Fp,
    angle: Angle,
    shape: &ShapePoints,
    mut f: impl FnMut(Fp, Fp),
) {
    let s = sin_q15(angle) as i32;
    let c = cos_q15(angle) as i32;
    for &(vx, vy) in &shape.vertices[..shape.count as usize] {
        let (vx, vy) = (vx as i32, vy as i32);
        // Rotate: (vx, vy) -> (vx*c - vy*s, vx*s + vy*c). Q15 × Q15 = Q30.
        // Shift right 15 to get back to Q15 body units.
        let rx = (vx.wrapping_mul(c) - vy.wrapping_mul(s)) >> 15;
        let ry = (vx.wrapping_mul(s) + vy.wrapping_mul(c)) >> 15;
        // rx, ry are in Q1.15 → convert to Q16.16 by shifting left 1.
        f(cx.wrapping_add(rx << 1), cy.wrapping_add(ry << 1));
    }
}

/// Arithmetic right shift that rounds toward zero (symmetric), matching
/// the PDP-1's one's-complement shift behaviour.  Two's-complement `>>`
/// rounds toward −∞, which creates a 1-bit asymmetry between positive
/// and negative operands — enough for gravity to pull one ship harder
/// than the other over hundreds of frames.
#[inline]
fn sar_sym(v: i32, n: u32) -> i32 {
    if v >= 0 { v >> n } else { -((-v) >> n) }
}

fn is_alive(e: &Entity) -> bool {
    matches!(
        e,
        Entity::Ship { .. } | Entity::HyperspaceHidden { .. } | Entity::HyperspaceReentry { .. }
    )
}

fn collidable_pos(e: &Entity) -> Option<(Fp, Fp)> {
    match *e {
        Entity::Ship { x, y, .. } => Some((x, y)),
        Entity::Torpedo { x, y, .. } => Some((x, y)),
        Entity::HyperspaceReentry { x, y, .. } => Some((x, y)),
        _ => None,
    }
}

fn velocity_and_pos(e: &Entity) -> (Fp, Fp, Fp, Fp) {
    match *e {
        Entity::Ship { x, y, dx, dy, .. } => (x, y, dx, dy),
        Entity::Torpedo { x, y, dx, dy, .. } => (x, y, dx, dy),
        Entity::HyperspaceReentry { x, y, dx, dy, .. } => (x, y, dx, dy),
        _ => (0, 0, 0, 0),
    }
}

/// Determine which player owns an entity at slot `idx`.
/// Ships use their slot index; torpedoes and hyperspace entries carry
/// an explicit `owner` field; explosions carry one too.
fn entity_owner(idx: usize, e: &Entity) -> u8 {
    match *e {
        Entity::Ship { .. } => idx as u8,
        Entity::Torpedo { owner, .. } => owner,
        Entity::HyperspaceHidden { owner, .. } => owner,
        Entity::HyperspaceReentry { owner, .. } => owner,
        Entity::Explosion { owner, .. } => owner,
        Entity::None => 0,
    }
}

/// Absolute value on the torus: if `d` is past half the screen, the other
/// way around is shorter. This gives proper wraparound collisions.
fn torus_abs(d: Fp) -> Fp {
    let a = d.wrapping_abs();
    let width = FP_WIDTH;
    if a > width / 2 {
        width - a
    } else {
        a
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_game() -> Game {
        Game::new()
    }

    /// Tests only care about game state mutations, not the rendering
    /// stream.  `NoOpDisplay` discards every `plot()` it receives.
    struct NoOpDisplay;
    impl Display for NoOpDisplay {
        fn begin_frame(&mut self) {}
        fn plot(&mut self, _x: Fp, _y: Fp, _intensity: u8) {}
        fn end_frame(&mut self) {}
    }

    #[test]
    fn new_game_has_two_ships() {
        let g = make_game();
        assert!(matches!(g.entities[0], Entity::Ship { .. }));
        assert!(matches!(g.entities[1], Entity::Ship { .. }));
        for i in 2..NUM_SLOTS {
            assert!(matches!(g.entities[i], Entity::None));
        }
    }

    #[test]
    fn tick_runs_without_panic() {
        let mut g = make_game();
        let mut display = NoOpDisplay;
        for _ in 0..120 {
            g.tick(Controls::default(), &mut display);
        }
        // Ships should still be alive after 2 s of inactivity.
        // (They may drift / hit the star, but let's at least make sure we
        // haven't blown up the state machine — both slots should either be
        // Ship, HyperspaceReentry or None — the latter only if gravity
        // killed them, which is plausible.)
        // Not asserting anything strict here; the key is no panic.
    }

    #[test]
    fn idle_ship_moves_under_gravity() {
        let mut g = make_game();
        let mut display = NoOpDisplay;
        let (x0, y0) = if let Entity::Ship { x, y, .. } = g.entities[0] {
            (x, y)
        } else {
            panic!();
        };

        for _ in 0..60 {
            g.tick(Controls::default(), &mut display);
        }

        // Ship 0 may have died by star, but if still alive, it should have
        // moved (gravity pulls it towards the centre).
        if let Entity::Ship { x, y, .. } = g.entities[0] {
            assert!(x != x0 || y != y0, "expected some motion");
        }
    }

    #[test]
    fn fire_spawns_torpedo() {
        let mut g = make_game();
        g.sense_sw = 0;
        let mut display = NoOpDisplay;

        // One tick with no fire, to initialise prev_control.
        g.tick(Controls::default(), &mut display);
        // Now rising-edge fire on player 1.
        let ctl = Controls::from_two(CW_FIRE, 0);
        g.tick(ctl, &mut display);

        let n_torps = g
            .entities
            .iter()
            .filter(|e| matches!(e, Entity::Torpedo { .. }))
            .count();
        assert!(
            n_torps >= 1,
            "expected at least one torpedo, got {}",
            n_torps
        );
    }

    #[test]
    fn fire_held_does_not_autofire_without_sw3() {
        let mut g = make_game();
        let mut display = NoOpDisplay;

        // Hold fire for many frames. Only one torpedo should spawn (plus
        // none more because prev_control persists).
        let ctl = Controls::from_two(CW_FIRE, 0);
        for _ in 0..20 {
            g.tick(ctl, &mut display);
        }
        let n_torps = g
            .entities
            .iter()
            .filter(|e| matches!(e, Entity::Torpedo { .. }))
            .count();
        assert!(n_torps <= 1, "expected ≤1 torpedo, got {}", n_torps);
    }

    #[test]
    fn hyperspace_edge_triggers() {
        let mut g = make_game();
        let mut display = NoOpDisplay;
        // Baseline tick with no input.
        g.tick(Controls::default(), &mut display);

        // Press CCW + CW (hyperspace).
        let ctl = Controls::from_two(CW_CCW | CW_CW, 0);
        g.tick(ctl, &mut display);

        assert!(matches!(
            g.entities[0],
            Entity::HyperspaceHidden { .. } | Entity::HyperspaceReentry { .. }
        ));
    }

    #[test]
    fn classic_spawn_is_unchanged() {
        let g = make_game();
        assert_eq!(g.player_count, 2);
        assert_eq!(g.scores, [0; MAX_PLAYERS]);
        assert!(matches!(
            g.entities[0],
            Entity::Ship {
                x: FP_HALF,
                y: FP_HALF,
                angle: SHIP1_INITIAL_ANGLE,
                shape: ShapeId::Needle,
                flame_seed: 0xa1b2,
                ..
            }
        ));
        assert!(matches!(
            g.entities[1],
            Entity::Ship {
                x,
                y,
                angle: SHIP2_INITIAL_ANGLE,
                shape: ShapeId::Wedge,
                flame_seed: 0xc3d4,
                ..
            } if x == -FP_HALF && y == -FP_HALF
        ));
    }

    #[test]
    fn multiplayer_spawns_only_the_requested_roster() {
        for count in [4, 8] {
            let g = Game::with_player_count(count);
            assert_eq!(g.player_count, count);
            for slot in 0..NUM_SLOTS {
                if slot < count {
                    assert!(matches!(g.entities[slot], Entity::Ship { .. }));
                } else {
                    assert!(matches!(g.entities[slot], Entity::None));
                }
            }
        }
    }

    #[test]
    fn every_player_gets_an_independent_control_word() {
        let mut g = Game::with_player_count(4);
        let mut display = NoOpDisplay;
        g.tick(Controls::default(), &mut display);
        let mut controls = Controls::default();
        controls.words[2] = CW_FIRE;
        g.tick(controls, &mut display);
        assert!(g.entities.iter().any(|e| matches!(
            e,
            Entity::Torpedo { owner: 2, .. }
        )));
        for owner in [0, 1, 3] {
            assert!(!g.entities.iter().any(|e| matches!(
                e,
                Entity::Torpedo { owner: o, .. } if *o == owner
            )));
        }
    }

    #[test]
    fn all_players_can_allocate_torpedoes_outside_reserved_slots() {
        let mut g = Game::with_player_count(4);
        let mut display = NoOpDisplay;
        g.tick(Controls::default(), &mut display);
        let mut controls = Controls::default();
        for word in &mut controls.words[..4] {
            *word = CW_FIRE;
        }
        g.tick(controls, &mut display);
        for owner in 0..4u8 {
            assert!(g.entities[4..].iter().any(|e| matches!(
                e,
                Entity::Torpedo { owner: o, .. } if *o == owner
            )));
        }
        assert!(g.entities[..4].iter().all(|e| matches!(e, Entity::Ship { .. })));
    }

    #[test]
    fn multiplayer_round_continues_with_two_survivors() {
        let mut g = Game::with_player_count(4);
        g.entities[2] = Entity::None;
        g.entities[3] = Entity::None;
        g.check_game_over();
        assert_eq!(g.restart_timer, 0);
        assert_eq!(g.scores, [0; MAX_PLAYERS]);
    }

    #[test]
    fn sole_survivor_scores_exactly_once() {
        let mut g = Game::with_player_count(4);
        for player in 1..4 {
            g.entities[player] = Entity::None;
        }
        g.check_game_over();
        assert_eq!(g.scores[0], 1);
        assert_eq!(g.scores[1..], [0; MAX_PLAYERS - 1]);
        let after = g.scores;
        g.check_game_over();
        assert_eq!(g.scores, after);
    }

    #[test]
    #[should_panic]
    fn rejects_too_few_players() {
        let _ = Game::with_player_count(1);
    }

    #[test]
    #[should_panic]
    fn rejects_too_many_players() {
        let _ = Game::with_player_count(MAX_PLAYERS + 1);
    }
}
