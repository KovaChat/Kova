package dev.alessiodam.kova.login

import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.platform.LocalContext
import java.net.Inet6Address
import java.net.InetAddress
import java.net.UnknownHostException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

const val NETWORK_PERMISSION_SINCE = 37
private const val PRIVATE_IPV6 = 0xfc
private const val PRIVATE_IPV6_MASK = 0xfe
private const val REFUSED =
    "Kova needs access to your local network to reach this homeserver. You can allow it in the settings of your phone."

@Composable
fun discoverWithAccess(state: LoginState): () -> Unit {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val ask = rememberLauncherForActivityResult(RequestPermission()) { allowed ->
        if (allowed) state.submit() else state.failed(REFUSED)
    }
    return {
        val host = hostOf(state.homeserver.text.toString())
        scope.launch {
            val missing = Build.VERSION.SDK_INT >= NETWORK_PERMISSION_SINCE &&
                context.checkSelfPermission(Manifest.permission.ACCESS_LOCAL_NETWORK) !=
                PackageManager.PERMISSION_GRANTED
            if (missing && host.isNotEmpty() && withContext(Dispatchers.IO) { isLocal(host) }) {
                ask.launch(Manifest.permission.ACCESS_LOCAL_NETWORK)
            } else {
                state.submit()
            }
        }
    }
}

fun hostOf(homeserver: String): String {
    val authority = homeserver.trim().substringAfter("://").substringBefore('/')
    return if (authority.startsWith('[')) {
        authority.substringAfter('[').substringBefore(']')
    } else {
        authority.substringBefore(':')
    }
}

fun isLocal(host: String): Boolean = try {
    InetAddress.getAllByName(host).any { address ->
        address.isSiteLocalAddress || address.isLinkLocalAddress || isPrivateIpv6(address)
    }
} catch (_: UnknownHostException) {
    false
}

private fun isPrivateIpv6(address: InetAddress) = address is Inet6Address &&
    address.address[0].toInt() and PRIVATE_IPV6_MASK == PRIVATE_IPV6
