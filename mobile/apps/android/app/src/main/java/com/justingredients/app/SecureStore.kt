package com.justingredients.app

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Log
import com.justingredients.core.SecureStoreOperation
import com.justingredients.core.SecureStoreOutput
import com.justingredients.core.Session
import java.io.File
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * The `SecureStore` effect: the session (two tokens), encrypted with an AES-GCM key that never
 * leaves the Android Keystore, in a file of `noBackupFilesDir`. Blocking: run off the main thread.
 *
 * A file that no longer decrypts (key lost, file damaged) is deleted and read as no session:
 * the person signs in again.
 */
class SecureStore(dir: File) {
    private val file = File(dir, "session.bin")

    fun run(op: SecureStoreOperation): SecureStoreOutput = try {
        when (op) {
            is SecureStoreOperation.Load -> SecureStoreOutput.Loaded(load())
            is SecureStoreOperation.Save -> { save(op.value); SecureStoreOutput.Done }
            is SecureStoreOperation.Delete -> { file.delete(); SecureStoreOutput.Done }
        }
    } catch (e: Exception) {
        Log.e(Core.TAG, "secure store failed: ${e.javaClass.simpleName}")
        SecureStoreOutput.Failed
    }

    private fun load(): Session? {
        if (!file.exists()) return null
        // Outside the try: a Keystore that fails for a moment (seen at boot on some phones)
        // answers Failed and keeps the file, instead of signing the person out for good
        val key = key()
        return try {
            val bytes = file.readBytes()
            val cipher = Cipher.getInstance(TRANSFORMATION)
            cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(128, bytes, 0, IV_SIZE))
            Session.bincodeDeserialize(cipher.doFinal(bytes, IV_SIZE, bytes.size - IV_SIZE))
        } catch (e: Exception) {
            Log.w(Core.TAG, "saved session unreadable, dropped: ${e.javaClass.simpleName}")
            file.delete()
            null
        }
    }

    private fun save(session: Session) {
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.ENCRYPT_MODE, key())
        val sealed = cipher.iv + cipher.doFinal(session.bincodeSerialize())
        val tmp = File(file.parentFile, "${file.name}.tmp")
        tmp.writeBytes(sealed)
        if (!tmp.renameTo(file)) error("rename failed")
    }

    private fun key(): SecretKey {
        val store = KeyStore.getInstance(KEYSTORE).apply { load(null) }
        (store.getKey(ALIAS, null) as? SecretKey)?.let { return it }
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE)
        generator.init(
            KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build(),
        )
        return generator.generateKey()
    }

    private companion object {
        const val KEYSTORE = "AndroidKeyStore"
        const val ALIAS = "session"
        const val TRANSFORMATION = "AES/GCM/NoPadding"
        const val IV_SIZE = 12
    }
}
