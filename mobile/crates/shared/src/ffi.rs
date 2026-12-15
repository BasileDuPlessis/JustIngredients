//! The FFI surface (BoltFFI) and the effect router.
//!
//! The surface stays tiny: send an event, resolve an effect, read the view, all as bincode
//! bytes whose Swift and Kotlin types are generated (`codegen`). No panic crosses it.
//! Routes: `Render` → the native shell; `Http` and `Cache` → `effects` (M6).

use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Weak},
};

use crux_core::{
    Core,
    bridge::{BincodeFfiFormat, EffectId},
    effects::{EffectRouter, Routes, routes::Serialized},
    macros::effect,
    render::RenderOperation,
};

use crate::JustIngredients;

/// The effects that reach the shell, with the indices of `app::Effect` (bincode).
#[effect(facet_typegen)]
pub enum Effect {
    Render(RenderOperation),
}

/// Implemented by the shell.
#[boltffi::export]
pub trait CruxShell: Send + Sync {
    /// Serialized `Requests`. May be called on any thread, also from inside `update`.
    fn process_effects(&self, bytes: Vec<u8>);
}

#[derive(Clone)]
struct EffectRoutes {
    serialized: Arc<Serialized<JustIngredients, Self, BincodeFfiFormat>>,
}

impl Routes<JustIngredients> for EffectRoutes {
    fn new(router: Weak<EffectRouter<JustIngredients, Self>>) -> Self {
        Self {
            serialized: Arc::new(Serialized::new(router)),
        }
    }
}

/// One per app process: created at launch, released when the app closes.
#[boltffi::export]
pub struct CoreFfi {
    router: Arc<EffectRouter<JustIngredients, EffectRoutes>>,
}

/// A panic in the core must not cross the FFI. After a caught panic the Crux core is poisoned
/// (M0, ADR 1): the shell has to create a new `CoreFfi`.
fn guarded<T>(what: &str, fallback: T, f: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|_| {
        tracing::error!(what, "panic caught at the FFI boundary");
        fallback
    })
}

#[boltffi::export]
#[allow(clippy::needless_pass_by_value)]
impl CoreFfi {
    pub fn new(shell: Arc<dyn CruxShell>) -> Self {
        crate::logging::init();
        let router = EffectRouter::new(Core::new(), move |routes: EffectRoutes| {
            move |effect| match effect {
                app::Effect::Render(req) => {
                    match routes.serialized.serialize(Effect::Render(req)) {
                        Ok(bytes) => shell.process_effects(bytes),
                        Err(e) => tracing::error!(error = %e, "render serialize failed"),
                    }
                }
            }
        });
        Self { router }
    }

    /// `false` if the event could not be decoded or the core panicked.
    #[must_use]
    pub fn update(&self, data: &[u8]) -> bool {
        guarded("update", false, || {
            self.router
                .routes
                .serialized
                .update(data)
                .inspect_err(|e| tracing::error!(error = %e, "update failed"))
                .is_ok()
        })
    }

    /// `false` if the output could not be decoded, the effect is unknown or the core panicked.
    #[must_use]
    pub fn resolve(&self, effect_id: u32, data: &[u8]) -> bool {
        guarded("resolve", false, || {
            self.router
                .routes
                .serialized
                .resolve(EffectId(effect_id), data)
                .inspect_err(|e| tracing::error!(error = %e, "resolve failed"))
                .is_ok()
        })
    }

    /// Serialized `ViewModel`; empty if it could not be produced.
    #[must_use]
    pub fn view(&self) -> Vec<u8> {
        guarded("view", Vec::new(), || {
            self.router
                .routes
                .serialized
                .view()
                .inspect_err(|e| tracing::error!(error = %e, "view failed"))
                .unwrap_or_default()
        })
    }
}
