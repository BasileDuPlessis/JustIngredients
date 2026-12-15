//! The `Cache` operation. The core asks for it; a Rust handler (rusqlite) executes it.

use crux_core::capability::Operation;
use facet::Facet;
use serde::{Deserialize, Serialize};

use crate::app::RecipeSummary;

#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum CacheOp {
    GetRecipes,
    PutRecipes(Vec<RecipeSummary>),
}

#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum CacheOutput {
    /// `None`: nothing cached yet.
    Recipes(Option<Vec<RecipeSummary>>),
    Stored,
    /// Storage failure; the detail is logged in Rust, never shown.
    Failed,
}

impl Operation for CacheOp {
    type Output = CacheOutput;
}
