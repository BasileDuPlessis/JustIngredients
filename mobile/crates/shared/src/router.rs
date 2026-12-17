//! The effect router (plan §7): `Render`, `SecureStore`, `Browser`, `KeepAwake` go to the
//! native shell as bincode bytes; `Http`, `Cache` and `Random` to the Rust executors of
//! `effects`, which resolve them from their own threads.
//!
//! Without the FFI, so that it is tested on Linux like the core (`tests/router.rs`).

use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    path::PathBuf,
    sync::{Arc, Weak},
};

use crux_core::{
    Core, Request,
    bridge::BincodeFfiFormat,
    capability::Operation,
    effects::{EffectRouter, ResolveSink, Routes, routes::Serialized},
    macros::effect,
    render::RenderOperation,
};
use crux_http::{HttpError, protocol::HttpResult};

use app::{BrowserOperation, KeepAwakeOperation, SecureStoreOperation};
use effects::{Cache, Http, HttpConfig, Runtime, random};

use crate::JustIngredients;

/// The effects that reach the shell, with the indices of `app::Effect` (bincode): the first
/// four variants of both enums must stay the same (checked by `tests/router.rs`).
#[effect(facet_typegen)]
pub enum Effect {
    Render(RenderOperation),
    SecureStore(SecureStoreOperation),
    Browser(BrowserOperation),
    KeepAwake(KeepAwakeOperation),
}

pub type Router = EffectRouter<JustIngredients, EffectRoutes>;

#[derive(Clone)]
pub struct EffectRoutes {
    pub serialized: Arc<Serialized<JustIngredients, Self, BincodeFfiFormat>>,
    router: Weak<Router>,
}

impl Routes<JustIngredients> for EffectRoutes {
    fn new(router: Weak<Router>) -> Self {
        Self {
            serialized: Arc::new(Serialized::new(Weak::clone(&router))),
            router,
        }
    }
}

pub struct Options {
    /// The app's own directory for the cache (not backed up); `None` keeps it in memory.
    pub data_dir: Option<PathBuf>,
    pub http: HttpConfig,
}

impl Options {
    /// A release build: `https://` only (`dev-http` lifts it, as in the core).
    #[must_use]
    pub fn new(data_dir: Option<PathBuf>) -> Self {
        Self {
            data_dir,
            http: HttpConfig {
                https_only: !cfg!(feature = "dev-http"),
                ..HttpConfig::default()
            },
        }
    }
}

/// Runs `f`; a panic is logged and gives `fallback`. After a panic in the core, the Crux core
/// is poisoned (M0, ADR 1): the shell has to create a new one.
pub fn guarded<T>(what: &str, fallback: T, f: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|_| {
        tracing::error!(what, "panic caught");
        fallback
    })
}

/// The core and its router. `shell` gets the serialized `Requests` for the native side, on
/// any thread: the shell's own, or an executor's.
pub fn new(options: Options, shell: impl Fn(Vec<u8>) + Send + Sync + 'static) -> Arc<Router> {
    EffectRouter::new(Core::new(), move |routes: EffectRoutes| {
        let executors = Executors::start(options);
        move |effect| match effect {
            app::Effect::Render(req) => to_shell(&routes, &shell, Effect::Render(req)),
            app::Effect::SecureStore(req) => to_shell(&routes, &shell, Effect::SecureStore(req)),
            app::Effect::Browser(req) => to_shell(&routes, &shell, Effect::Browser(req)),
            app::Effect::KeepAwake(req) => to_shell(&routes, &shell, Effect::KeepAwake(req)),
            app::Effect::Http(req) => executors.http(&routes.router, req),
            app::Effect::Cache(req) => executors.cache(&routes.router, req),
            app::Effect::Random(req) => executors.random(&routes.router, req),
        }
    })
}

fn to_shell(routes: &EffectRoutes, shell: &impl Fn(Vec<u8>), effect: Effect) {
    match routes.serialized.serialize(effect) {
        Ok(bytes) => shell(bytes),
        Err(e) => tracing::error!(error = %e, "effect serialize failed"),
    }
}

struct Executors {
    /// `None` if its thread could not start: HTTP and random then fail at once.
    runtime: Option<Runtime>,
    http: Http,
    cache: Cache,
}

impl Executors {
    fn start(options: Options) -> Self {
        let runtime = Runtime::start()
            .inspect_err(|error| tracing::error!(%error, "the effects runtime did not start"))
            .ok();
        Self {
            runtime,
            http: Http::new(options.http),
            cache: Cache::open(options.data_dir),
        }
    }

    fn http(&self, router: &Weak<Router>, request: Request<crux_http::protocol::HttpRequest>) {
        let (operation, done) = resolver(router, request);
        match &self.runtime {
            Some(runtime) => self.http.send(runtime, operation, done),
            None => done(HttpResult::Err(HttpError::Io("no runtime".into()))),
        }
    }

    fn cache(&self, router: &Weak<Router>, request: Request<app::CacheOperation>) {
        let (operation, done) = resolver(router, request);
        self.cache.send(operation, done);
    }

    fn random(&self, router: &Weak<Router>, request: Request<app::RandomOperation>) {
        let (operation, done) = resolver(router, request);
        match &self.runtime {
            // On the runtime, as the others: never resolved inside the call that asked
            Some(runtime) => runtime.run(async move { random::random(operation) }, Vec::new, done),
            None => done(Vec::new()),
        }
    }
}

/// The operation, and the callback that resolves its request through the router, once.
fn resolver<Op>(
    router: &Weak<Router>,
    mut request: Request<Op>,
) -> (Op, impl FnOnce(Op::Output) + Send + 'static)
where
    Op: Operation + Clone,
    Router: ResolveSink<Op>,
{
    let operation = request.operation.clone();
    let router = Weak::clone(router);
    let done = move |output: Op::Output| {
        // The core is gone (the app is closing): nothing to answer
        let Some(router) = router.upgrade() else {
            return;
        };
        guarded("resolve", (), || {
            if let Err(error) = router.resolve_request(&mut request, output) {
                tracing::error!(%error, "an effect could not be resolved");
            }
        });
    };
    (operation, done)
}
