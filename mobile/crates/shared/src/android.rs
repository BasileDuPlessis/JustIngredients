//! Android only: TLS certificates are checked by the system (`rustls-platform-verifier`, used
//! by reqwest), which reaches the JVM through a `Context`. The app calls
//! `com.justingredients.app.Tls.init(context)` once, before creating the core; without it every
//! request fails (the verifier panics, the router answers « offline »).
//!
//! A plain JNI function, not a BoltFFI export: BoltFFI does not carry JVM objects.

use jni::{
    EnvUnowned, Outcome,
    objects::{JClass, JObject},
};

/// `Tls.init(context: Context): Boolean`, `@JvmStatic` in a Kotlin `object`. `false` if the
/// verifier could not be set up; it is then logged. Calling it again does nothing.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_justingredients_app_Tls_init<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    context: JObject<'caller>,
) -> bool {
    crate::logging::init();
    // `with_env` catches panics: none unwinds into the JVM.
    let outcome = env
        .with_env(|env| rustls_platform_verifier::android::init_with_env(env, context))
        .into_outcome();
    match outcome {
        Outcome::Ok(()) => true,
        Outcome::Err(e) => {
            tracing::error!(error = %e, "TLS verifier setup failed");
            false
        }
        Outcome::Panic(_) => {
            tracing::error!("TLS verifier setup panicked");
            false
        }
    }
}
