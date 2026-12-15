//! # domain
//!
//! The business rules of JustIngredients, written once and used by the server (bot, MCP, `/v1`)
//! and by the mobile core (`specs/tasks/mobile-app.md` §3.1): units and their spellings,
//! conversion between mass and volume, the unit views, scaling, the parts of a recipe and the
//! reading of a typed ingredient line. Pure: no database, no network, no async; it builds for
//! `wasm32-unknown-unknown`.

// No panic outside tests (IMP-018), as in the server: on the phone a panic would cross the FFI.
// Errors go up with `?`; the few constant patterns that cannot fail say so with an `allow`.
#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::unreachable,
        clippy::cast_possible_wrap
    )
)]

pub mod conversion;
pub mod recipe_parts;
pub mod scaling;
pub mod text;
pub mod text_processing;
pub mod unit_view;
pub mod units;
pub mod validation;

pub use text_processing::MeasurementMatch;
