package dev.alessiodam.kova.device.push

import android.content.Context
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.edit
import com.google.firebase.FirebaseApp
import com.google.firebase.messaging.FirebaseMessaging
import dev.alessiodam.kova.core.ClientInterface

private const val OWNER = "owner"

@Stable
class Push(context: Context, private val client: ClientInterface) {
    private val file = context.getSharedPreferences("push", Context.MODE_PRIVATE)
    private var current: String? = null
    val available = FirebaseApp.getApps(context).isNotEmpty()
    var failed by mutableStateOf(false)
        private set

    fun follow(userId: String, on: Boolean) {
        if (!available) return
        if (!on) return stop()
        if (current == userId) return
        current = userId
        if (file.getString(OWNER, userId) == userId) return register(userId)
        FirebaseMessaging.getInstance().deleteToken().addOnCompleteListener {
            if (current != userId) return@addOnCompleteListener
            if (it.isSuccessful) register(userId) else giveUp()
        }
    }

    fun stop() {
        current = null
        failed = false
        if (!available || !file.contains(OWNER)) return
        FirebaseMessaging.getInstance().deleteToken().addOnSuccessListener {
            if (current == null) file.edit { remove(OWNER) }
        }
    }

    fun renewed(token: String) {
        if (file.contains(OWNER)) client.registerPush(token)
    }

    private fun register(userId: String) {
        FirebaseMessaging.getInstance().token.addOnCompleteListener {
            if (current != userId) return@addOnCompleteListener
            if (!it.isSuccessful) return@addOnCompleteListener giveUp()
            failed = false
            file.edit { putString(OWNER, userId) }
            client.registerPush(it.result)
        }
    }

    private fun giveUp() {
        current = null
        failed = true
    }
}
