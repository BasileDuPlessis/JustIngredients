package com.justingredients.app

import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.ConnectivityManager
import android.net.Network
import android.os.Bundle
import android.util.Log
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.browser.customtabs.CustomTabsIntent
import androidx.core.net.toUri
import androidx.compose.runtime.getValue
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import com.justingredients.app.ui.JustIngredientsScreens
import com.justingredients.app.ui.JustIngredientsTheme
import com.justingredients.core.BrowserOutput
import com.justingredients.core.Event
import kotlinx.coroutines.launch

/**
 * The only activity. Draws the view and runs what needs an activity: the sign-in tab (Custom
 * Tabs, back through the App Link on /app/callback, `singleTask`) and keeping the screen on.
 */
class MainActivity : ComponentActivity() {
    private val core get() = (application as JustIngredientsApp).core
    private var started = false

    /// Each new network (one at registration too) is told to the core, which reloads only what
    /// was offline.
    private val network = object : ConnectivityManager.NetworkCallback() {
        override fun onAvailable(network: Network) {
            runOnUiThread { core.send(Event.Online) }
        }
    }
    // The tab was asked for and this activity has not paused yet: not "open" until it has.
    private var tabStarting = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        // A language changed (phone or app settings) recreates the activity: the core follows.
        core.send(Event.SetLocale(getString(R.string.core_locale)))
        // Started before: the process lived on, this is a new activity (rotation, reopened).
        started = savedInstanceState != null
        intent?.let(::handleLink)

        setContent {
            val view by core.view.collectAsStateWithLifecycle()
            JustIngredientsTheme {
                JustIngredientsScreens(view = view, send = core::send)
            }
        }

        lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                launch { core.keepAwake.collect(::keepScreenOn) }
                launch {
                    core.browser.collect { request ->
                        if (request != null && !request.open && !tabStarting) openTab(request.url)
                    }
                }
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handleLink(intent)
    }

    override fun onStart() {
        super.onStart()
        // Back in the foreground: the core refreshes the list. Not at launch (Start does it).
        if (started) core.send(Event.Resume)
        started = true
        getSystemService(ConnectivityManager::class.java)?.registerDefaultNetworkCallback(network)
    }

    override fun onStop() {
        super.onStop()
        getSystemService(ConnectivityManager::class.java)?.unregisterNetworkCallback(network)
    }

    override fun onPause() {
        super.onPause()
        if (tabStarting) core.browserOpened()
        tabStarting = false
    }

    override fun onResume() {
        super.onResume()
        // Back from the tab without the callback (closed, or back pressed): cancelled. A
        // callback arrives in onNewIntent, before onResume, and has already answered.
        if (core.browser.value?.open == true) core.browserBack(BrowserOutput.Cancelled)
    }

    private fun handleLink(intent: Intent) {
        if (intent.action != Intent.ACTION_VIEW) return
        intent.dataString?.let(core::callback)
        // Handled once: a recreated activity must not replay it.
        intent.action = null
        intent.data = null
    }

    private fun openTab(url: String) {
        try {
            CustomTabsIntent.Builder().setShowTitle(true).build().launchUrl(this, url.toUri())
            tabStarting = true
        } catch (e: ActivityNotFoundException) {
            Log.e(Core.TAG, "no browser to sign in")
            core.browserBack(BrowserOutput.Failed)
        }
    }

    private fun keepScreenOn(on: Boolean) {
        if (on) {
            window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        } else {
            window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        }
    }
}
