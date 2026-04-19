//! Spacewar! 4.8 — core (`no_std`, zero-dep, fixed-point)
//!
//! This crate contains the game logic, physics, RNG, trigonometry table,
//! outline decoder and star catalog — all with no allocations and no
//! dependency on `std`, `alloc` or `libm`.
//!
//! The core exposes three traits (`Display`, `Input`, `Clock`) that backends
//! must implement. See `spacewar_minifb` for a reference backend.
//!
//! All constants match the Spacewar! 4.8 assembly source (see the spec).
//!
//! The crate is `no_std` outside of `#[cfg(test)]`; tests run under the
//! normal `std` test harness so they can use assertions, `println!`, etc.
#![cfg_attr(not(test), no_std)]
#![deny(unsafe_code)]
#![allow(clippy::too_many_arguments)]
#![allow(clippy::needless_range_loop)]

pub mod game;
pub mod math;
pub mod outline;
pub mod rng;
#[cfg(feature = "stars")]
pub mod stars;
pub mod traits;
pub mod trig;
pub mod types;

// Re-exports for ergonomic use: `use spacewar_core::*`.
pub use game::Game;
pub use traits::{Clock, Display, Framebuffer, Input};
pub use types::*;
