package dev.alessiodam.kova.search

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import dev.alessiodam.kova.chat.MessageEntry
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.ChatModel
import dev.alessiodam.kova.state.jumpTo
import dev.alessiodam.kova.theme.Icon
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.Choices
import dev.alessiodam.kova.ui.Field
import dev.alessiodam.kova.ui.IconButton
import dev.alessiodam.kova.ui.Keyboards
import dev.alessiodam.kova.ui.ListPane
import dev.alessiodam.kova.ui.Note
import dev.alessiodam.kova.ui.Spinner
import kotlinx.coroutines.delay

private const val SEARCH_DELAY_MS = 350L
private const val LOAD_AHEAD = 5

@Composable
fun SearchPane(state: AppState, chat: ChatModel, model: SearchModel) {
    val input = rememberTextFieldState()
    var scope by remember { mutableStateOf(SearchScope.Room) }
    var kinds by remember { mutableStateOf(emptySet<String>()) }
    val typed = input.text.toString()
    val query = remember(typed, kinds) {
        val parsed = parseQuery(typed)
        parsed.copy(
            hasImage = parsed.hasImage || "image" in kinds,
            hasFile = parsed.hasFile || "file" in kinds,
            hasLink = parsed.hasLink || "link" in kinds,
        )
    }
    LaunchedEffect(query, scope) {
        delay(SEARCH_DELAY_MS)
        model.search(query, scope)
    }
    DisposableEffect(model) { onDispose { model.stop() } }
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { focus.requestFocus() }
    val scopes = if (state.rooms.view.space == null) {
        listOf(SearchScope.Room, SearchScope.All)
    } else {
        SearchScope.entries
    }
    ListPane("Search", chat::closeSide, top = {
        Column(
            Modifier.padding(Sizes.FieldPadding),
            verticalArrangement = Arrangement.spacedBy(Sizes.Gap),
        ) {
            Row {
                Field(
                    input,
                    "Search",
                    Modifier
                        .weight(1f)
                        .focusRequester(focus),
                    keyboard = Keyboards.Search,
                    icon = Icons.Search,
                )
                val toggle = { kind: String -> kinds = if (kind in kinds) kinds - kind else kinds + kind }
                KindButton(Icons.Image, "Images", "image" in kinds) { toggle("image") }
                KindButton(Icons.File, "Files", "file" in kinds) { toggle("file") }
                KindButton(Icons.Link, "Links", "link" in kinds) { toggle("link") }
            }
            Choices(scopes.map { it.label }, scopes.indexOf(scope).coerceAtLeast(0)) {
                scope = scopes[it]
            }
        }
    }) {
        itemsIndexed(model.hits, { _, hit -> hit.roomId + hit.eventId }) { index, hit ->
            if (index >= model.hits.size - LOAD_AHEAD) {
                LaunchedEffect(model.hits.size) { model.loadMore() }
            }
            MessageEntry(
                hit.senderId,
                hit.senderName,
                hit.senderAvatar,
                state.clock.moment(hit.timestampMs),
                highlighted(hit.text, model.highlights),
                { state.jumpTo(hit.roomId, hit.eventId) },
                place = if (hit.roomId == chat.room.id) null else state.rooms.room(hit.roomId)?.name,
            )
        }
        item("end") { End(model, query) }
    }
}

@Composable
private fun End(model: SearchModel, query: Query) {
    val problem = model.problem
    when {
        problem != null -> Note(problem, color = Palette.Error)
        query.isEmpty -> Note("You can also type from:name, in:room, before:2026-12-01 or after:2026-11-01.")
        model.loading -> Spinner(Modifier.padding(Sizes.Padding))
        model.hits.isEmpty() && model.more -> Column {
            Note("Nothing in the newest messages. Older ones are not searched yet.")
            Button("Keep looking", model::loadMore, Modifier.padding(Sizes.FieldPadding))
        }
        model.hits.isEmpty() -> Note("No messages match. Try other words or fewer filters.")
    }
}

@Composable
private fun KindButton(icon: Icon, label: String, on: Boolean, onClick: () -> Unit) =
    IconButton(icon, label, onClick, selected = on)

fun highlighted(text: String, words: List<String>): AnnotatedString =
    buildAnnotatedString {
        append(text)
        words.filter { it.isNotEmpty() }.forEach { word ->
            var start = text.indexOf(word, ignoreCase = true)
            while (start >= 0) {
                addStyle(
                    SpanStyle(
                        Palette.TextBright,
                        fontWeight = FontWeight.SemiBold,
                        background = Palette.Selected,
                    ),
                    start,
                    start + word.length,
                )
                start = text.indexOf(word, start + word.length, ignoreCase = true)
            }
        }
    }
