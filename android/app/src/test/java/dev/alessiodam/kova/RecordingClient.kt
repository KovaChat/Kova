package dev.alessiodam.kova

import dev.alessiodam.kova.core.ClientInterface
import java.lang.reflect.Proxy

fun recordingClient(onCall: (String) -> Unit): ClientInterface {
    val type = ClientInterface::class.java
    return Proxy.newProxyInstance(type.classLoader, arrayOf(type)) { _, method, _ ->
        onCall(method.name)
    } as ClientInterface
}
