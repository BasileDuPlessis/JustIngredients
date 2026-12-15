package com.justingredients.spike

import android.os.Handler
import android.os.Looper
import android.util.Log
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/** Owns the Rust core. Effect batches may arrive on any thread; they are always posted to main. */
class Core(dbPath: String) {
    private val main = Handler(Looper.getMainLooper())

    // post(), never run inline: a batch sent from inside update() must not re-enter the core.
    private val ffi = CoreFfi(object : CruxShell {
        override fun processEffects(bytes: ByteArray) {
            main.post { handle(bytes) }
        }
    }, dbPath)

    private val _view = MutableStateFlow(readView() ?: ViewModel(false, false, null, "", emptyList(), 0u))
    val view: StateFlow<ViewModel> = _view.asStateFlow()

    fun send(event: Event) {
        if (!ffi.update(event.bincodeSerialize())) Log.e(TAG, "core refused the event")
    }

    fun panicUnguarded() = ffi.panicUnguarded()

    private fun handle(bytes: ByteArray) {
        val requests = runCatching { Requests.bincodeDeserialize(bytes) }.getOrElse {
            Log.e(TAG, "undecodable effects", it)
            return
        }
        for (request in requests.value) {
            when (request.effect) {
                is Effect.Render -> readView()?.let { _view.value = it }
                // Routed to Rust; the generated type still lists them (crux #623).
                is Effect.Http, is Effect.Cache -> Log.wtf(TAG, "Rust-side effect reached the shell")
            }
        }
    }

    private fun readView(): ViewModel? = runCatching { ViewModel.bincodeDeserialize(ffi.view()) }.getOrNull()

    companion object { private const val TAG = "Shell" }
}
