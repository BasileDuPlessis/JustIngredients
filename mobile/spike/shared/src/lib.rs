//! M0 spike — throwaway.
pub mod app;
pub mod cache;
#[cfg(feature = "ffi")]
mod cache_handler;
#[cfg(feature = "ffi")]
mod ffi;
#[cfg(feature = "ffi")]
mod http_handler;
#[cfg(feature = "ffi")]
mod logging;

pub use app::*;
pub use cache::{CacheOp, CacheOutput};

#[cfg(feature = "ffi")]
pub use ffi::{CoreFfi, CruxShell};

#[cfg(feature = "ffi")]
boltffi::scaffolding!();
