//! The FFI surface (BoltFFI) and the effect router.
//!
//! Http → reqwest (Rust), Cache → rusqlite (Rust), Render → the native shell.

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

use crate::{RecipeApp, cache_handler::CacheHandler, http_handler::HttpHandler};

/// Effects that reach the shell. Only `Render`; it must keep index 0 like in `app::Effect`.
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
    serialized: Arc<Serialized<RecipeApp, Self, BincodeFfiFormat>>,
    http: Arc<HttpHandler>,
    cache: Arc<CacheHandler>,
}

impl Routes<RecipeApp> for EffectRoutes {
    fn new(router: Weak<EffectRouter<RecipeApp, Self>>) -> Self {
        Self {
            serialized: Arc::new(Serialized::new(router.clone())),
            http: Arc::new(HttpHandler::new(router.clone())),
            cache: Arc::new(CacheHandler::new(router)),
        }
    }
}

#[boltffi::export]
pub struct CoreFfi {
    router: Arc<EffectRouter<RecipeApp, EffectRoutes>>,
}

fn guarded<T>(what: &str, fallback: T, f: impl FnOnce() -> T) -> T {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(v) => v,
        Err(_) => {
            tracing::error!(what, "panic caught at the FFI boundary");
            fallback
        }
    }
}

#[boltffi::export]
#[allow(clippy::needless_pass_by_value)]
impl CoreFfi {
    pub fn new(shell: Arc<dyn CruxShell>, db_path: String) -> Self {
        crate::logging::init();
        let router = EffectRouter::new(Core::new(), move |routes: EffectRoutes| {
            move |effect| match effect {
                crate::Effect::Http(req) => routes.http.process(req),
                crate::Effect::Cache(req) => routes.cache.process(req),
                crate::Effect::Render(req) => {
                    match routes.serialized.serialize(Effect::Render(req)) {
                        Ok(bytes) => shell.process_effects(bytes),
                        Err(e) => tracing::error!(error = %e, "render serialize failed"),
                    }
                }
            }
        });
        router.routes.cache.open(db_path);
        Self { router }
    }

    /// `false` if the event could not be decoded or the core panicked.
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

    /// Measure only: a panic with no `catch_unwind`, to see what BoltFFI does with it.
    pub fn panic_unguarded(&self) {
        panic!("M0: provoked panic, not guarded");
    }
}
