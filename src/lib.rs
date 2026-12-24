//! Graphics shared by Tiny Throttle and Frottle Studio.
#![cfg(feature = "world")]

#[path = "rehearsal/readback.rs"]
pub mod readback;
pub mod world;

#[cfg(feature = "graphics")]
mod surface;
#[cfg(feature = "graphics")]
pub use surface::surface;
