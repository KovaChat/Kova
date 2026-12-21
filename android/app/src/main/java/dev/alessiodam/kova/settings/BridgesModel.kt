package dev.alessiodam.kova.settings

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.alessiodam.kova.core.Bridge
import dev.alessiodam.kova.core.BridgeCommand
import dev.alessiodam.kova.core.BridgeEvent
import dev.alessiodam.kova.core.BridgeStep
import dev.alessiodam.kova.core.ClientInterface
import dev.alessiodam.kova.core.Problem

data class OpenBridge(val bridge: Bridge, val step: BridgeStep? = null)

@Stable
class BridgesModel(private val client: ClientInterface, private val failed: (Problem) -> Unit) {
    var known by mutableStateOf<List<Bridge>?>(null)
        private set
    var opened by mutableStateOf<OpenBridge?>(null)
        private set

    fun handle(event: BridgeEvent) {
        when (event) {
            is BridgeEvent.Bridges -> known = event.value
            is BridgeEvent.State -> known = known?.map {
                if (it.network == event.network) it.copy(state = event.state) else it
            }
            is BridgeEvent.Step -> opened = opened?.let {
                val shows = it.step != null && it.bridge.network == event.network
                if (shows) it.copy(step = event.step) else it
            }
            is BridgeEvent.Failed -> failed(event.value)
        }
    }

    fun open(bridge: Bridge) {
        opened = OpenBridge(bridge)
    }

    fun connect(method: String) {
        opened?.let {
            client.bridges(BridgeCommand.Connect(it.bridge.network, method))
            opened = it.copy(step = BridgeStep.Working)
        }
    }

    fun answer(text: String) {
        val answer = text.trim()
        if (answer.isNotEmpty()) {
            client.bridges(BridgeCommand.Answer(answer))
            opened = opened?.copy(step = BridgeStep.Working)
        }
    }

    fun close() {
        client.bridges(BridgeCommand.Cancel)
        opened = null
    }
}
