package dev.alessiodam.kova.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import dev.alessiodam.kova.core.Bridge
import dev.alessiodam.kova.core.BridgeStep
import dev.alessiodam.kova.security.QrCode
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.ButtonKind
import dev.alessiodam.kova.ui.Field
import dev.alessiodam.kova.ui.Keyboards
import dev.alessiodam.kova.ui.Prompt
import dev.alessiodam.kova.ui.SecretField
import dev.alessiodam.kova.ui.Spinner
import dev.alessiodam.kova.ui.Text

private const val SECOND_SCREEN =
    "A QR code needs a second screen. You can also connect in Kova on a computer, then it works here too."

private fun words(bridge: Bridge, step: BridgeStep?): Pair<String, String> {
    val name = bridge.name
    val connect = "Connect $name"
    return when (step) {
        null -> connect to listOfNotNull(
            bridge.warning,
            "How do you want to log in to $name?",
            SECOND_SCREEN,
        ).joinToString(" ")
        BridgeStep.Working -> connect to "This can take a minute."
        is BridgeStep.Scan -> connect to step.hint
        is BridgeStep.ShowCode -> connect to step.hint
        is BridgeStep.Ask -> step.title to step.hint
        BridgeStep.Connected ->
            "$name is connected" to "Your chats show up in Kova over the next minutes."
        is BridgeStep.Failed -> "That didn't work" to step.value
    }
}

@Composable
fun BridgePrompt(model: BridgesModel, open: OpenBridge) {
    val step = open.step
    val input = remember(step) { TextFieldState() }
    val send = { model.answer(input.text.toString()) }
    val (title, hint) = words(open.bridge, step)
    val asks = step is BridgeStep.Ask && step.choices.isEmpty()
    val ended = step == BridgeStep.Connected || step is BridgeStep.Failed
    Prompt(
        title,
        when {
            asks -> "Continue"
            ended -> "Close"
            else -> "Cancel"
        },
        { if (asks) send() else model.close() },
        model::close,
        hint = hint.ifEmpty { null },
        cancel = if (asks) "Cancel" else null,
        plain = !asks && !ended,
    ) {
        Column(
            Modifier.fillMaxWidth(),
            Arrangement.spacedBy(Sizes.Gap),
            Alignment.CenterHorizontally,
        ) {
            when (step) {
                null -> open.bridge.methods.forEach { method ->
                    Button(
                        method.label,
                        { model.connect(method.id) },
                        Modifier.fillMaxWidth(),
                        kind = ButtonKind.Primary,
                    )
                }
                BridgeStep.Working -> Spinner()
                is BridgeStep.Scan -> QrCode(step.image)
                is BridgeStep.ShowCode ->
                    SelectionContainer { Text(step.code, style = LocalType.current.page) }
                is BridgeStep.Ask -> when {
                    step.choices.isNotEmpty() -> step.choices.forEach { choice ->
                        Button(choice.label, { model.answer(choice.value) }, Modifier.fillMaxWidth())
                    }
                    step.secret -> SecretField(input, "Your answer", onDone = send)
                    else -> Field(input, "Your answer", keyboard = Keyboards.Name, onDone = send)
                }
                BridgeStep.Connected, is BridgeStep.Failed -> Unit
            }
        }
    }
}
