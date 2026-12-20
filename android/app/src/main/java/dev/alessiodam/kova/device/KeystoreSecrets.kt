package dev.alessiodam.kova.device

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import androidx.core.content.edit
import dev.alessiodam.kova.core.SecretStore
import java.security.GeneralSecurityException
import java.security.KeyStore
import java.security.ProviderException
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

private const val PROVIDER = "AndroidKeyStore"
private const val KEY_NAME = "kova"
private const val FILE = "secrets"
private const val CIPHER = "AES/GCM/NoPadding"
private const val KEY_BITS = 256
private const val TAG_BITS = 128
private const val NONCE_BYTES = 12

class KeystoreSecrets(context: Context) : SecretStore {
    private val file = context.getSharedPreferences(FILE, Context.MODE_PRIVATE)

    override fun load(name: String): String? {
        val sealed = file.getString(name, null) ?: return null
        return guarded {
            val bytes = Base64.decode(sealed, Base64.NO_WRAP)
            val nonce = GCMParameterSpec(TAG_BITS, bytes, 0, NONCE_BYTES)
            val cipher = Cipher.getInstance(CIPHER)
            cipher.init(Cipher.DECRYPT_MODE, key(), nonce)
            cipher.updateAAD(name.toByteArray())
            String(cipher.doFinal(bytes, NONCE_BYTES, bytes.size - NONCE_BYTES))
        }
    }

    override fun store(name: String, value: String): Boolean = guarded {
        val cipher = Cipher.getInstance(CIPHER)
        cipher.init(Cipher.ENCRYPT_MODE, key())
        cipher.updateAAD(name.toByteArray())
        val sealed = cipher.iv + cipher.doFinal(value.toByteArray())
        file.edit().putString(name, Base64.encodeToString(sealed, Base64.NO_WRAP)).commit()
    } ?: false

    override fun delete(name: String) = file.edit(commit = true) { remove(name) }

    @Synchronized
    private fun key(): SecretKey {
        val store = KeyStore.getInstance(PROVIDER).apply { load(null) }
        (store.getKey(KEY_NAME, null) as? SecretKey)?.let { return it }
        val purposes = KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
        val spec = KeyGenParameterSpec.Builder(KEY_NAME, purposes)
            .setKeySize(KEY_BITS)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .build()
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, PROVIDER)
            .apply { init(spec) }
            .generateKey()
    }
}

private fun <T> guarded(act: () -> T): T? = try {
    act()
} catch (_: GeneralSecurityException) {
    null
} catch (_: ProviderException) {
    null
} catch (_: IllegalArgumentException) {
    null
}
