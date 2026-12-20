package dev.alessiodam.kova.state

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network

fun watchNetwork(context: Context, onChanged: () -> Unit) {
    val manager = context.getSystemService(ConnectivityManager::class.java)
    var current = manager.activeNetwork
    manager.registerDefaultNetworkCallback(
        object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) {
                if (network != current) {
                    current = network
                    onChanged()
                }
            }

            override fun onLost(network: Network) {
                current = null
            }
        },
    )
}
