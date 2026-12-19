package com.justingredients.app

import android.app.Application
import android.util.Log

/** One core per process (plan §7): created here, it lives as long as the process. */
class JustIngredientsApp : Application() {
    lateinit var core: Core
        private set

    override fun onCreate() {
        super.onCreate()
        if (!Tls.init(this)) Log.e(Core.TAG, "TLS verifier not set up: requests will fail")
        core = Core(
            dataDir = noBackupFilesDir.path,
            secureStore = SecureStore(noBackupFilesDir),
            server = BuildConfig.SERVER,
            // The language Android picked for the labels (not always the phone's first one).
            locale = getString(R.string.core_locale),
        )
    }
}
