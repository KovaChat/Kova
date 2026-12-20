package dev.alessiodam.kova.pages

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import dev.alessiodam.kova.chat.trimmed
import dev.alessiodam.kova.core.ExploreCommand
import dev.alessiodam.kova.core.FieldValue
import dev.alessiodam.kova.core.FoundAnswer
import dev.alessiodam.kova.core.Network
import dev.alessiodam.kova.members.nextRequestId
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.join
import dev.alessiodam.kova.state.lookAt
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.Choices
import dev.alessiodam.kova.ui.Field
import dev.alessiodam.kova.ui.Keyboards
import dev.alessiodam.kova.ui.ListRow
import dev.alessiodam.kova.ui.Note
import dev.alessiodam.kova.ui.Spinner

@Composable
fun NetworkSearch(state: AppState, network: Network, onDone: () -> Unit) {
    val directory = state.directory
    var rooms by remember(network) { mutableStateOf(true) }
    val wanted = if (rooms) network.roomFields else network.personFields
    val fields = remember(network, rooms) {
        val preset = network.preset.associate { it.id to it.name }
        wanted.map { it to TextFieldState(preset[it.key].orEmpty()) }
    }
    val find = {
        val id = nextRequestId()
        directory.findOnNetwork(id)
        val values = fields.map { (field, input) -> FieldValue(field.key, input.trimmed()) }
            .filter { it.value.isNotEmpty() }
        state.client.explore(ExploreCommand.FindOnNetwork(id, network.protocol, rooms, values))
    }
    Column(verticalArrangement = Arrangement.spacedBy(Sizes.Gap)) {
        Choices(listOf("Find a room", "Find a person"), if (rooms) 0 else 1) { rooms = it == 0 }
        fields.forEach { (field, input) ->
            val hint = if (field.placeholder.isEmpty()) {
                field.key
            } else {
                "${field.key}, like ${field.placeholder}"
            }
            Field(input, hint, keyboard = Keyboards.Url, onDone = find)
        }
        Button("Find", find, enabled = fields.isNotEmpty())
        when (val found = directory.onNetwork) {
            null -> if (directory.searchingNetwork) Spinner()
            is FoundAnswer.Failed -> Note(found.problem.message, color = Palette.Error)
            is FoundAnswer.Loaded -> {
                if (found.value.isEmpty()) {
                    Note("Nobody and nothing found there.")
                }
                found.value.forEach { address ->
                    ListRow(address) {
                        Button(if (address.startsWith('@')) "Message" else "Open", {
                            onDone()
                            if (address.startsWith('@')) state.join(address) else state.lookAt(address)
                        })
                    }
                }
            }
        }
    }
}
