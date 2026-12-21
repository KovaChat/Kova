package dev.alessiodam.kova.login

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Glyph
import dev.alessiodam.kova.ui.Text
import dev.alessiodam.kova.ui.TextLink
import dev.alessiodam.kova.ui.Wordmark

private val FormWidth = 420.dp

@Composable
fun LoginScreen(state: LoginState, onScan: () -> Unit = {}, onBack: (() -> Unit)? = null) {
    BackHandler(enabled = state.goesBack || onBack != null) {
        if (state.goesBack) state.back() else onBack?.invoke()
    }
    AuthPage {
        Intro(state)
        state.notice?.let { Notice(it) }
        LoginForm(state, onScan)
        state.error?.let { Problem(it) }
        LoginLinks(state)
        onBack?.let { TextLink("Back to your account", it) }
    }
}

@Composable
fun AuthPage(content: @Composable ColumnScope.() -> Unit) {
    BoxWithConstraints(
        Modifier
            .fillMaxSize()
            .background(Palette.Background)
            .safeDrawingPadding(),
    ) {
        val viewport = maxHeight
        Box(
            Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState()),
            contentAlignment = Alignment.TopCenter,
        ) {
            Column(
                Modifier
                    .heightIn(min = viewport)
                    .widthIn(max = FormWidth)
                    .fillMaxWidth()
                    .padding(Sizes.Padding * 1.5f),
                verticalArrangement = Arrangement.spacedBy(
                    Sizes.Padding,
                    Alignment.CenterVertically,
                ),
            ) {
                Wordmark(Modifier.padding(bottom = Sizes.Padding))
                content()
            }
        }
    }
}

@Composable
fun PageIntro(title: String, hint: String) {
    Column(verticalArrangement = Arrangement.spacedBy(Sizes.Gap / 2)) {
        Text(title, Modifier.semantics { heading() }, style = LocalType.current.page)
        Text(hint, color = Palette.Muted)
    }
}

@Composable
fun Problem(message: String) {
    Row(
        Modifier.semantics { liveRegion = LiveRegionMode.Polite },
        horizontalArrangement = Arrangement.spacedBy(Sizes.Gap),
    ) {
        Glyph(Icons.AlertCircle, color = Palette.Error)
        Text(message, color = Palette.Error)
    }
}

@Composable
private fun Intro(state: LoginState) {
    val methods = state.methods
    val ended = state.ended
    when {
        ended != null && ended.again -> PageIntro(
            "Log in again",
            "Your session as ${ended.userId} has ended. Your messages and encryption keys are still on this device.",
        )
        state.code != null -> PageIntro(
            "Log in with a code",
            "Enter this code on a phone or computer where you are logged in to your account.",
        )
        state.page == LoginPage.Welcome -> PageIntro(
            "Welcome to Kova",
            "Kova is a chat app for Matrix, an open network that no single company owns.",
        )
        state.page == LoginPage.Register && state.onSuggested -> PageIntro(
            "Create an account",
            "Your account lives on $SUGGESTED_HOMESERVER, a free homeserver. You can talk to everyone on Matrix with it.",
        )
        methods == null -> PageIntro(
            "Log in to Matrix",
            "Your homeserver is where your account lives, like matrix.org. Kova asks it how you can log in.",
        )
        state.page == LoginPage.LogIn -> PageIntro("Log in", "On ${methods.homeserver}")
        state.page == LoginPage.Register ->
            PageIntro("Create an account", "On ${methods.homeserver}")
        else -> PageIntro(
            "Set a new password",
            "Your homeserver sends a link to the email address of your account. Open it, then come back here.",
        )
    }
}

@Composable
private fun Notice(message: String) {
    Text(
        message,
        Modifier
            .fillMaxWidth()
            .clip(Shapes.Small)
            .background(Palette.Field)
            .padding(Sizes.FieldPadding),
    )
}

@Composable
private fun LoginLinks(state: LoginState) {
    val methods = state.methods
    FlowRow(horizontalArrangement = Arrangement.spacedBy(Sizes.Padding)) {
        if (state.busy == LoginBusy.Browser || state.code != null) {
            TextLink("Cancel", state::cancel)
            return@FlowRow
        }
        if (methods == null) {
            if (state.again) {
                TextLink("Use another account", state::changeHomeserver)
            } else if (state.page != LoginPage.Welcome) {
                TextLink("Back", state::welcome)
            }
            return@FlowRow
        }
        if (state.page != LoginPage.LogIn) {
            TextLink("Back to log in", { state.show(LoginPage.LogIn) })
        } else {
            if (!state.again && methods.takesNewAccounts) {
                TextLink("Create an account", { state.show(LoginPage.Register) })
            }
            if (methods.password && !state.withPassword) {
                TextLink("Log in with a password", { state.withPassword = true })
            } else if (methods.password && !methods.oauth && !state.again) {
                TextLink("Forgot password?", { state.show(LoginPage.Reset) })
            }
        }
        TextLink(
            if (state.again) "Use another account" else "Change homeserver",
            state::changeHomeserver,
        )
    }
}
