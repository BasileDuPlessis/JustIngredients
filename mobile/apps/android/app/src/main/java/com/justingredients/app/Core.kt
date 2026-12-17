package com.justingredients.app

import android.os.Handler
import android.os.Looper
import android.util.Log
import com.justingredients.core.BrowserOutput
import com.justingredients.core.CoreFfi
import com.justingredients.core.CruxShell
import com.justingredients.core.Effect
import com.justingredients.core.Event
import com.justingredients.core.ListView
import com.justingredients.core.Platform
import com.justingredients.core.Requests
import com.justingredients.core.Screen
import com.justingredients.core.SettingsView
import com.justingredients.core.SignInView
import com.justingredients.core.StartConfig
import com.justingredients.core.Units
import com.justingredients.core.Lang
import com.justingredients.core.ViewModel
import java.util.concurrent.Executors
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * The shell's half of the bridge (plan §7). It owns the Rust core, draws nothing and decides
 * nothing: it hands events over, publishes the view, and runs the effects that belong to the
 * system (SecureStore, Browser, KeepAwake). Http, Cache and Random run in Rust.
 *
 * Effect batches may arrive on any thread, inside `update` too: they are always posted to the
 * main thread, never handled inline, so the core is never re-entered.
 */
class Core(dataDir: String, private val secureStore: SecureStore, server: String, locale: String) {
    /** A sign-in page to open; `open` once the tab is shown, until it comes back. */
    data class BrowserRequest(val id: UInt, val url: String, val callback: String, val open: Boolean = false)

    private val main = Handler(Looper.getMainLooper())
    // One thread, so the session's reads and writes keep the order the core asked for.
    private val storage = Executors.newSingleThreadExecutor()

    private val ffi = CoreFfi(CruxShell { bytes -> main.post { handle(bytes) } }, dataDir)

    private val _view = MutableStateFlow(readView() ?: EMPTY)
    val view: StateFlow<ViewModel> = _view.asStateFlow()

    private val _browser = MutableStateFlow<BrowserRequest?>(null)
    val browser: StateFlow<BrowserRequest?> = _browser.asStateFlow()

    private val _keepAwake = MutableStateFlow(false)
    val keepAwake: StateFlow<Boolean> = _keepAwake.asStateFlow()

    init {
        send(Event.Start(StartConfig(server = server, platform = Platform.ANDROID, locale = locale)))
    }

    fun send(event: Event) {
        if (!ffi.update(event.bincodeSerialize())) Log.e(TAG, "the core refused an event")
    }

    /** The tab for [BrowserRequest] is on screen. */
    fun browserOpened() {
        _browser.value = _browser.value?.copy(open = true)
    }

    /** The sign-in came back: an App Link to the callback, or the tab was closed, or it failed. */
    fun browserBack(output: BrowserOutput) {
        val request = _browser.value ?: return
        _browser.value = null
        resolve(request.id, output.bincodeSerialize())
    }

    /** An App Link opened the app: the callback, if a sign-in waits for it. */
    fun callback(url: String) {
        val request = _browser.value ?: return
        if (url.startsWith(request.callback)) browserBack(BrowserOutput.Callback(url))
    }

    private fun resolve(id: UInt, bytes: ByteArray) {
        if (!ffi.resolve(id, bytes)) Log.e(TAG, "the core refused an effect's output")
    }

    private fun handle(bytes: ByteArray) {
        val requests = runCatching { Requests.bincodeDeserialize(bytes) }.getOrElse {
            Log.e(TAG, "undecodable effects", it)
            return
        }
        for (request in requests.value) {
            when (val effect = request.effect) {
                is Effect.Render -> readView()?.let { _view.value = it }
                is Effect.SecureStore -> storage.execute {
                    resolve(request.id, secureStore.run(effect.value).bincodeSerialize())
                }
                is Effect.Browser -> {
                    // A new sign-in replaces one left waiting (it is answered as cancelled).
                    _browser.value?.let { resolve(it.id, BrowserOutput.Cancelled.bincodeSerialize()) }
                    _browser.value = BrowserRequest(request.id, effect.value.url, effect.value.callback)
                }
                is Effect.KeepAwake -> _keepAwake.value = effect.value.on
                // Routed to Rust by crates/shared/src/router.rs; the generated type still lists them.
                is Effect.Http, is Effect.Cache, is Effect.Random ->
                    Log.wtf(TAG, "a Rust-side effect reached the shell")
            }
        }
    }

    private fun readView(): ViewModel? =
        runCatching { ViewModel.bincodeDeserialize(ffi.view()) }
            .onFailure { Log.e(TAG, "undecodable view", it) }
            .getOrNull()

    companion object {
        const val TAG = "JustIngredients"

        private val EMPTY = ViewModel(
            screen = Screen.STARTING,
            signIn = SignInView(busy = false),
            list = ListView(query = "", items = emptyList(), loading = false),
            recipes = emptyList(),
            settings = SettingsView(
                lang = Lang.FR, langFromAccount = true, units = Units.FRENCH, unitsFromAccount = true,
                keepAwake = false, confirmingDelete = false, deleting = false,
            ),
        )
    }
}
