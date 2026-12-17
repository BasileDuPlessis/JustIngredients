package com.justingredients.app

import android.content.Context

/** Lets the Rust HTTP client check certificates with Android's trust store (crates/shared/src/android.rs). */
object Tls {
    init {
        System.loadLibrary("shared")
    }

    /** Once, before the core's first request. `false`: every request will fail as offline. */
    @JvmStatic
    external fun init(context: Context): Boolean
}
