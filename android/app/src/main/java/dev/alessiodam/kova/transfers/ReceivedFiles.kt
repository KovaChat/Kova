package dev.alessiodam.kova.transfers

import android.content.Context
import android.net.Uri
import androidx.compose.runtime.key
import androidx.core.content.edit

class ReceivedFiles(context: Context, private val userId: String) {
    private val file = context.getSharedPreferences("received_files", Context.MODE_PRIVATE)

    fun address(id: String): Uri? = file.getString(key(id), null)?.let(Uri::parse)

    fun keep(id: String, address: Uri) = file.edit { putString(key(id), "$address") }

    fun forget(id: String) = file.edit { remove(key(id)) }

    fun keepOnly(ids: Collection<String>) {
        val wanted = ids.mapTo(HashSet(), ::key)
        file.edit {
            file.all.keys.filter { it.startsWith(key("")) && it !in wanted }.forEach(::remove)
        }
    }

    private fun key(id: String) = "$userId $id"
}
