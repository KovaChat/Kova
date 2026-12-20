package dev.alessiodam.kova.login

import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalUriHandler
import dev.alessiodam.kova.core.AuthAnswer
import dev.alessiodam.kova.core.AuthPrompt
import dev.alessiodam.kova.core.AuthStage
import dev.alessiodam.kova.ui.Field
import dev.alessiodam.kova.ui.Keyboards
import dev.alessiodam.kova.ui.Prompt
import dev.alessiodam.kova.ui.SecretField
import dev.alessiodam.kova.ui.TextLink

private class AuthText(val title: String, val hint: String, val accept: String)

@Composable
fun AuthDialog(prompt: AuthPrompt, onAnswer: (AuthAnswer) -> Unit) {
    val stage = prompt.stage
    val input = rememberTextFieldState()
    val text = stage.text(prompt.action)
    val asks = stage.asksForText()
    val accept = {
        val typed = input.text.toString().trim()
        when {
            !asks -> onAnswer(AuthAnswer.Continue)
            typed.isNotEmpty() -> onAnswer(AuthAnswer.Text(typed))
        }
    }
    Prompt(
        title = text.title,
        accept = text.accept,
        onAccept = accept,
        onClose = { onAnswer(AuthAnswer.Cancel) },
        hint = text.hint,
        error = prompt.problem,
    ) {
        when (stage) {
            AuthStage.Password -> SecretField(input, "Account password", onDone = accept)
            AuthStage.RegistrationToken ->
                Asked(input, "Registration token", Keyboards.Name, accept)
            AuthStage.Email -> Asked(input, "Email address", Keyboards.Email, accept)
            is AuthStage.PhoneCode -> Asked(input, "Code", Keyboards.Number, accept)
            is AuthStage.Terms -> stage.value.forEach { PageLink(it.name, it.url) }
            is AuthStage.Browser -> PageLink("Open the page", stage.value)
            is AuthStage.EmailSent -> Unit
        }
    }
}

@Composable
private fun Asked(
    input: TextFieldState,
    placeholder: String,
    keyboard: KeyboardOptions,
    onDone: () -> Unit,
) = Field(input, placeholder, keyboard = keyboard, onDone = onDone)

@Composable
fun PageLink(name: String, url: String) {
    val links = LocalUriHandler.current
    TextLink(name, { links.openUri(url) })
}

private fun AuthStage.asksForText() = when (this) {
    AuthStage.Password, AuthStage.RegistrationToken, AuthStage.Email -> true
    is AuthStage.PhoneCode -> true
    is AuthStage.Terms, is AuthStage.EmailSent, is AuthStage.Browser -> false
}

private fun AuthStage.text(action: String) = when (this) {
    AuthStage.Password -> AuthText(
        "Enter your password",
        "Your homeserver asks for it to $action. It is only sent there and never stored.",
        "Confirm",
    )
    AuthStage.RegistrationToken -> AuthText(
        "Enter your token",
        "This homeserver only lets people join with a registration token from its admin.",
        "Continue",
    )
    is AuthStage.Terms -> AuthText(
        "Read the terms",
        "The homeserver asks you to accept these before you can $action.",
        "I agree",
    )
    AuthStage.Email -> AuthText(
        "Enter your email address",
        "The homeserver sends a link there to check that it is yours.",
        "Send the link",
    )
    is AuthStage.EmailSent -> AuthText(
        "Check your email",
        "Open the link we sent to $value, then continue here.",
        "Continue",
    )
    is AuthStage.PhoneCode -> AuthText(
        "Check your phone",
        "Enter the code we sent to $value.",
        "Continue",
    )
    is AuthStage.Browser -> AuthText(
        "Finish in your browser",
        "Your homeserver wants to confirm on its own page that you can $action.",
        "I'm done",
    )
}
