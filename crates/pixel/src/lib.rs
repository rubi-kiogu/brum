//! Brum pixel editing. A [`Surface`] is a grid of shared tiles: copying one costs a few pointers, and a
//! brush stroke copies only the tiles it touches, so undo snapshots stay cheap. Everything here is pure
//! Rust with no UI and no document (it builds for wasm).
//!
//! Written for Brum from scratch (no code was taken from PhotoCraft or any other product).
#![forbid(unsafe_code)]
#![doc(test(attr(forbid(unsafe_code))))]

pub mod adjust;
pub mod brush;
pub mod cache;
pub mod fill;
pub mod png;
pub mod region;
pub mod surface;

pub use adjust::Adjust;
pub use region::Region;
pub use surface::{Surface, SurfaceError};
