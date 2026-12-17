//! The bridge between the Crux core and the native shells (plan §7), exported by BoltFFI, and
//! the effect router that sends `Http`, `Cache` and `Random` to the Rust executors.

#[cfg(feature = "ffi")]
mod ffi;
#[cfg(feature = "ffi")]
mod logging;
pub mod router;

pub use app::JustIngredients;

#[cfg(feature = "ffi")]
pub use ffi::{CoreFfi, CruxShell};

#[cfg(feature = "ffi")]
boltffi::scaffolding!();
