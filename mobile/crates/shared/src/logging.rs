//! `tracing` → `os_log` (iOS) / Logcat (Android). Panics are logged before unwinding.
//!
//! Only the app's crates log below `warn`: hyper and h2 trace every frame, headers included,
//! and the bearer token must not reach the system log.

use std::sync::Once;

#[cfg(any(target_os = "ios", target_os = "android"))]
fn filter() -> tracing_subscriber::filter::Targets {
    use tracing_subscriber::filter::{LevelFilter, Targets};
    let ours = if cfg!(debug_assertions) {
        LevelFilter::DEBUG
    } else {
        LevelFilter::INFO
    };
    Targets::new()
        .with_default(LevelFilter::WARN)
        .with_targets([("app", ours), ("effects", ours), ("shared", ours)])
}

static INIT: Once = Once::new();

pub fn init() {
    INIT.call_once(|| {
        #[cfg(target_os = "ios")]
        {
            use tracing_subscriber::layer::SubscriberExt as _;
            let subscriber = tracing_subscriber::registry()
                .with(tracing_oslog::OsLogger::new(
                    "com.justingredients.core",
                    "core",
                ))
                .with(filter());
            let _ = tracing::subscriber::set_global_default(subscriber);
        }
        #[cfg(target_os = "android")]
        {
            use tracing_subscriber::layer::SubscriberExt as _;
            let subscriber = tracing_subscriber::registry()
                .with(paranoid_android::layer("JustIngredients"))
                .with(filter());
            let _ = tracing::subscriber::set_global_default(subscriber);
        }

        let default_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            tracing::error!(%info, "panic");
            default_hook(info);
        }));
    });
}
