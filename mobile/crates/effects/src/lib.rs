//! Rust executors plugged into the effect router of `shared` (plan §6): `Http` with reqwest,
//! `Cache` with rusqlite, `Random` with the system's generator.
//!
//! They know nothing of Crux requests: each takes an operation and a `done` callback, called
//! exactly once with the output, on a background thread, never inside the call that asked.
//! The router binds `done` to the core. No executor panics; a failure becomes an output
//! (`HttpError`, `CacheOutput::Failed`, no bytes), and the core turns it into a state.

pub mod cache;
pub mod http;
pub mod random;
mod runtime;

pub use cache::Cache;
pub use http::{Http, HttpConfig};
pub use runtime::Runtime;
