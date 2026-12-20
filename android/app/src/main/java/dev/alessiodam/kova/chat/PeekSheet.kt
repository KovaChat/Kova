package dev.alessiodam.kova.chat

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import dev.alessiodam.kova.core.ClientInterface
import dev.alessiodam.kova.core.Message
import dev.alessiodam.kova.core.PeekAnswer
import dev.alessiodam.kova.core.Problem
import dev.alessiodam.kova.core.RoomCommand
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.shownName
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.ButtonKind
import dev.alessiodam.kova.ui.Line
import dev.alessiodam.kova.ui.Note
import dev.alessiodam.kova.ui.Sheet
import dev.alessiodam.kova.ui.Spinner
import dev.alessiodam.kova.ui.Text

@Stable
class PeekModel(
    private val client: ClientInterface,
    val roomId: String,
    private val failed: (Problem) -> Unit,
) {
    var messages by mutableStateOf(emptyList<Message>())
        private set
    var loading by mutableStateOf(false)
        private set
    var older by mutableStateOf<String?>(null)
        private set

    fun load() {
        if (!loading) {
            loading = true
            client.room(RoomCommand.Peek(roomId, older))
        }
    }

    fun handle(answer: PeekAnswer) {
        loading = false
        when (answer) {
            is PeekAnswer.Loaded -> {
                messages = (answer.value.messages + messages).sortedBy { it.timestampMs }
                older = answer.value.older
            }
            is PeekAnswer.Failed -> failed(answer.problem)
        }
    }
}

@Composable
fun PeekSheet(state: AppState, name: String, model: PeekModel, onClosed: () -> Unit) {
    LaunchedEffect(model) { model.load() }
    Sheet(onClosed, title = name) {
        Note("Latest messages")
        if (model.older != null && !model.loading) {
            Button("Older messages", model::load, kind = ButtonKind.Quiet)
        }
        if (model.loading) {
            Spinner(Modifier.padding(Sizes.Padding))
        } else if (model.messages.isEmpty()) {
            Note("There are no messages to show.")
        }
        model.messages.forEach { message ->
            Column(Modifier.padding(horizontal = Sizes.FieldPadding, vertical = Sizes.Gap / 2)) {
                Row(horizontalArrangement = Arrangement.spacedBy(Sizes.Gap)) {
                    Line(
                        shownName(message.senderId, message.senderName),
                        Modifier
                            .weight(1f, fill = false)
                            .alignByBaseline(),
                        style = LocalType.current.strong,
                        color = Palette.sender(message.senderId),
                    )
                    Line(
                        state.clock.moment(message.timestampMs),
                        Modifier.alignByBaseline(),
                        style = LocalType.current.small,
                    )
                }
                Text(previewText(message))
            }
        }
    }
}
