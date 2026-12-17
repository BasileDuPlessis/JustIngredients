//! The tokio runtime of the executors, on a thread of its own.
//!
//! The runtime is never dropped from inside one of its tasks (tokio panics then): the thread
//! owns it, and dropping [`Runtime`] only tells the thread to stop. Tasks still running are
//! dropped with it, their callbacks never called: that only happens when the core goes away.

use std::{future::Future, io};

use tokio::{runtime::Handle, sync::oneshot};

pub struct Runtime {
    handle: Handle,
    _stop: oneshot::Sender<()>,
}

impl Runtime {
    /// # Errors
    ///
    /// If the runtime or its thread could not be created.
    pub fn start() -> io::Result<Self> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let handle = runtime.handle().clone();
        let (stop, stopped) = oneshot::channel::<()>();
        std::thread::Builder::new()
            .name("ji-effects".into())
            .spawn(move || {
                // Ends when `stop` is dropped; the runtime is dropped here, outside any task
                let _ = runtime.block_on(stopped);
            })?;
        Ok(Self {
            handle,
            _stop: stop,
        })
    }

    /// Runs `task`, and then `done` with its output; if `task` panics, `done` gets `fallback`.
    pub fn run<T: Send + 'static>(
        &self,
        task: impl Future<Output = T> + Send + 'static,
        fallback: impl FnOnce() -> T + Send + 'static,
        done: impl FnOnce(T) + Send + 'static,
    ) {
        let inner = self.handle.spawn(task);
        self.handle.spawn(async move {
            let output = inner.await.unwrap_or_else(|error| {
                tracing::error!(%error, "an effect task failed");
                fallback()
            });
            done(output);
        });
    }
}
