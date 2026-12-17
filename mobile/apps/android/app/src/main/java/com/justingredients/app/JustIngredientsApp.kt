package com.justingredients.app

import android.app.Application
import android.util.Log
import java.util.Locale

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
            locale = Locale.getDefault().toLanguageTag(),
        )
    }
}
