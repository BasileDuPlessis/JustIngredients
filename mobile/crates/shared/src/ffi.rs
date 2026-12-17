//! The FFI surface (BoltFFI).
//!
//! It stays tiny: send an event, resolve an effect, read the view, all as bincode bytes whose
//! Swift and Kotlin types are generated (`codegen`). No panic crosses it. The routing of the
//! effects is in `router.rs`.

use std::{path::PathBuf, sync::Arc};

use crux_core::bridge::EffectId;

use crate::router::{self, Options, Router, guarded};

/// Implemented by the shell.
#[boltffi::export]
pub trait CruxShell: Send + Sync {
    /// Serialized `Requests`. Called on any thread: the shell's own, inside `update` or
    /// `resolve`, or one of the Rust executors' (an answer from the network or the cache).
    fn process_effects(&self, bytes: Vec<u8>);
}

/// One per app process: created at launch, released when the app closes.
#[boltffi::export]
pub struct CoreFfi {
    router: Arc<Router>,
}

#[boltffi::export]
#[allow(clippy::needless_pass_by_value)]
impl CoreFfi {
    /// `data_dir`: the app's own directory, not backed up, for the cache (iOS: Application
    /// Support marked excluded from backup; Android: `noBackupFilesDir`). Empty: in memory.
    pub fn new(shell: Arc<dyn CruxShell>, data_dir: String) -> Self {
        crate::logging::init();
        let data_dir = (!data_dir.is_empty()).then(|| PathBuf::from(data_dir));
        let router = router::new(Options::new(data_dir), move |bytes| {
            shell.process_effects(bytes);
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
