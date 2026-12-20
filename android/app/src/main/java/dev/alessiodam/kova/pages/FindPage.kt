package dev.alessiodam.kova.pages

import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import dev.alessiodam.kova.chat.trimmed
import dev.alessiodam.kova.core.ExploreCommand
import dev.alessiodam.kova.members.nextRequestId
import dev.alessiodam.kova.rooms.RailPlace
import dev.alessiodam.kova.rooms.presenceColor
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.join
import dev.alessiodam.kova.state.lookAt
import dev.alessiodam.kova.state.openRoom
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Avatar
import dev.alessiodam.kova.ui.Field
import dev.alessiodam.kova.ui.Glyph
import dev.alessiodam.kova.ui.Keyboards
import dev.alessiodam.kova.ui.Line
import dev.alessiodam.kova.ui.ListPane
import dev.alessiodam.kova.ui.ListRow
import dev.alessiodam.kova.ui.Note
import dev.alessiodam.kova.ui.SpaceTile
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext

private const val SEARCH_DELAY_MS = 250L
private const val SHORTEST_SEARCH = 2

@Composable
fun FindPage(state: AppState, onBack: () -> Unit) {
    val input = rememberTextFieldState()
    val typed = input.trimmed()
    var request by remember { mutableStateOf(0uL) }
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) {
        state.client.loadPeople()
        focus.requestFocus()
    }
    LaunchedEffect(typed) {
        delay(SEARCH_DELAY_MS)
        val term = typed.trimStart('@', '#', '*')
        if (term.length >= SHORTEST_SEARCH) {
            request = nextRequestId()
            state.client.explore(ExploreCommand.People(request, term))
        }
    }
    val people = state.people
    val known = state.directory.known + state.directory.found(request)
    val rooms = state.rooms
    val found by produceState(emptyList<Found>(), rooms.all, known, people.nicknames, typed) {
        value = withContext(Dispatchers.Default) {
            find(findable(rooms.all, rooms.spaces, known, people.nicknames), typed)
        }
    }
    ListPane("Find a room or person", onBack, top = {
        Field(
            input,
            "Where would you like to go?",
            Modifier
                .padding(Sizes.FieldPadding)
                .focusRequester(focus),
            keyboard = Keyboards.Search,
            icon = Icons.Search,
        )
    }) {
        if (looksLikeAddress(typed)) {
            item("address") {
                ListRow(
                    if (typed.startsWith('@')) "Message $typed" else "Look at $typed",
                    onClick = {
                        if (typed.startsWith('@') && state.join(typed)) {
                            onBack()
                        } else if (state.lookAt(typed)) {
                            onBack()
                        } else {
                            state.toasts.error("Nobody was found. Enter a room address like #matrix:matrix.org, a matrix.to link, or a person like @name:matrix.org.")
                        }
                    },
                    leading = { Glyph(Icons.LogIn) },
                )
            }
        }
        items(found, { "${it.kind} ${it.id}" }) { entry ->
            ListRow(
                entry.title,
                detail = entry.detail,
                onClick = {
                    onBack()
                    open(state, entry)
                },
                leading = { FoundIcon(entry, state) },
            ) {
                if (entry.unread.isNotEmpty()) {
                    Line(entry.unread, style = LocalType.current.small, color = Palette.Text)
                }
            }
        }
        if (found.isEmpty() && !looksLikeAddress(typed)) {
            item("none") { Note("Nothing matches. Try another name.") }
        }
    }
}

private fun looksLikeAddress(typed: String) =
    (typed.startsWith('#') || typed.startsWith('@') || typed.startsWith('!')) && ':' in typed ||
        "matrix.to/" in typed || typed.startsWith("matrix:")

private fun open(state: AppState, entry: Found) {
    when (entry.kind) {
        FoundKind.Space -> state.rooms.select(RailPlace.Space(entry.id))
        FoundKind.Person -> state.join(entry.id)
        else -> state.openRoom(entry.id)
    }
}

@Composable
private fun FoundIcon(entry: Found, state: AppState) {
    when (entry.kind) {
        FoundKind.Room -> Glyph(Icons.Channel)
        FoundKind.Space -> SpaceTile(entry.title, entry.avatar, open = false)
        else -> Avatar(
            entry.seed,
            entry.avatar,
            Sizes.AvatarTimeline,
            presence = presenceColor(state.people.presence[entry.seed]?.presence),
            around = Palette.Surface,
        )
    }
}
