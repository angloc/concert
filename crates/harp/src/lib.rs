//! Compatibility host for prepared harp recordings.
pub use concert_instruments::{Request, Stereo};

#[cfg(all(target_arch = "wasm32", feature = "worker"))]
#[path = "../../stereo/wasm.rs"]
mod wasm;
