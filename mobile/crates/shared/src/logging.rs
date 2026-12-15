//! `tracing` → `os_log` (iOS) / Logcat (Android). Panics are logged before unwinding.

use std::sync::Once;

static INIT: Once = Once::new();

pub fn init() {
    INIT.call_once(|| {
        #[cfg(target_os = "ios")]
        {
            use tracing_subscriber::layer::SubscriberExt as _;
            let subscriber = tracing_subscriber::registry().with(tracing_oslog::OsLogger::new(
                "com.justingredients.core",
                "core",
            ));
            let _ = tracing::subscriber::set_global_default(subscriber);
        }
        #[cfg(target_os = "android")]
        {
            use tracing_subscriber::layer::SubscriberExt as _;
            let subscriber =
                tracing_subscriber::registry().with(paranoid_android::layer("JustIngredients"));
            let _ = tracing::subscriber::set_global_default(subscriber);
        }

        let default_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            tracing::error!(%info, "panic");
            default_hook(info);
        }));
    });
}
