package dev.alessiodam.kova.login

import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import dev.alessiodam.kova.core.LoginMethods
import dev.alessiodam.kova.recordingClient
import org.junit.Assert.assertEquals
import org.junit.Test

class LoginStateTest {
    private val calls = mutableListOf<String>()
    private val methods =
        LoginMethods("localhost", true, false, false, false, false, true, emptyList())
    private val state = LoginState(recordingClient(calls::add))

    @Test
    fun differentPasswordsAreNeverSent() {
        state.discovered(methods)
        state.show(LoginPage.Register)
        state.user.setTextAndPlaceCursorAtEnd("alice")
        state.password.setTextAndPlaceCursorAtEnd("one")
        state.repeat.setTextAndPlaceCursorAtEnd("two")
        state.submit()
        assertEquals("The two passwords are not the same.", state.error)
        state.repeat.setTextAndPlaceCursorAtEnd("one")
        state.submit()
        state.submit()
        assertEquals(listOf("register"), calls)
    }

    @Test
    fun theSuggestedHomeserverOpensRegistrationOnlyIfItTakesNewAccounts() {
        state.registerAtSuggested()
        assertEquals(listOf("discoverLogin"), calls)
        assertEquals(SUGGESTED_HOMESERVER, state.homeserver.text.toString())
        state.discovered(methods)
        assertEquals(LoginPage.Register, state.page)
        state.changeHomeserver()
        state.registerAtSuggested()
        state.discovered(methods.copy(registration = false))
        assertEquals(LoginPage.LogIn, state.page)
        assertEquals(
            "localhost takes no new accounts right now. Try another homeserver.",
            state.error,
        )
    }

    @Test
    fun anotherHomeserverAfterAFailedSuggestionOpensLogIn() {
        state.registerAtSuggested()
        state.failed("Offline")
        state.submit()
        state.discovered(methods)
        assertEquals(LoginPage.LogIn, state.page)
    }

    @Test
    fun backLeavesOneStepAtATime() {
        state.discovered(methods)
        state.show(LoginPage.Reset)
        state.back()
        assertEquals(LoginPage.LogIn to methods, state.page to state.methods)
        state.back()
        assertEquals(null, state.methods)
        assertEquals(false, state.goesBack)
    }
}
