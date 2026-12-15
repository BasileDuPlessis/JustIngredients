//! The bridge between the Crux core and the native shells (plan §7), exported by BoltFFI.

#[cfg(feature = "ffi")]
mod ffi;
#[cfg(feature = "ffi")]
mod logging;

pub use app::JustIngredients;

#[cfg(feature = "ffi")]
pub use ffi::{CoreFfi, CruxShell};

#[cfg(feature = "ffi")]
boltffi::scaffolding!();
