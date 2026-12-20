package dev.alessiodam.kova.calls

import android.content.Context
import android.content.Intent
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.OpenDocument
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridItemSpanScope
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.disabled
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.chat.text.Emoticon
import dev.alessiodam.kova.core.CallState
import dev.alessiodam.kova.core.MediaRef
import dev.alessiodam.kova.core.Sound
import dev.alessiodam.kova.core.SoundCommand
import dev.alessiodam.kova.core.SoundPack
import dev.alessiodam.kova.core.SoundPlace
import dev.alessiodam.kova.core.Soundboard
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.DISABLED_ALPHA
import dev.alessiodam.kova.ui.Glyph
import dev.alessiodam.kova.ui.Line
import dev.alessiodam.kova.ui.MenuRow
import dev.alessiodam.kova.ui.Sheet
import dev.alessiodam.kova.ui.Spinner
import dev.alessiodam.kova.ui.SwitchRow
import dev.alessiodam.kova.ui.Text
import dev.alessiodam.kova.ui.fixedSize
import dev.alessiodam.kova.ui.withColorCross

private const val FEWEST_COLUMNS = 4
private const val MXC = "mxc://"
private val TileWidth = 104.dp
private val TileHeight = 76.dp
private val SymbolSize = 28.dp
private val SymbolHeight = 36.dp
private val SoundTypes = arrayOf("audio/*", "video/*", "application/ogg")

private class PickSound : OpenDocument() {
    override fun createIntent(context: Context, input: Array<String>) =
        super.createIntent(context, input).addFlags(Intent.FLAG_ACTIVITY_NO_USER_ACTION)
}

@Composable
fun SoundPanel(state: AppState, call: CallState, modifier: Modifier) {
    val model = state.call.sounds
    val editor = model.editor
    var adding by remember { mutableStateOf<SoundPlace?>(null) }
    val picker = rememberLauncherForActivityResult(PickSound()) { address ->
        adding?.takeIf { address != null && model.open }?.let { model.add(it, checkNotNull(address)) }
        adding = null
    }
    BackHandler { if (editor == null) model.close() else model.leaveEditor() }
    Box(modifier.fillMaxSize()) {
        val board = model.board
        when {
            editor != null -> SoundEditorPane(state, call, editor)
            board == null -> Spinner(Modifier.align(Alignment.Center))
            else -> Board(state, call, board) {
                adding = it
                picker.launch(SoundTypes)
            }
        }
    }
}

@Composable
private fun Board(
    state: AppState,
    call: CallState,
    board: Soundboard,
    onAdd: (SoundPlace) -> Unit,
) {
    val model = state.call.sounds
    val sections = soundSections(board, state.placeName(board.roomId))
    var held by remember { mutableStateOf<Pair<SoundPack, Sound>?>(null) }
    var menu by remember { mutableStateOf<SoundPack?>(null) }
    val playing = call.participants.firstOrNull { it.own }?.sound != null
    BoxWithConstraints {
        val columns = (maxWidth / TileWidth).toInt().coerceAtLeast(FEWEST_COLUMNS)
        val whole: LazyGridItemSpanScope.() -> GridItemSpan = { GridItemSpan(maxLineSpan) }
        LazyVerticalGrid(
            GridCells.Fixed(columns),
            Modifier.fillMaxSize(),
            contentPadding = PaddingValues(horizontal = Sizes.Gap),
            horizontalArrangement = Arrangement.spacedBy(Sizes.Gap),
            verticalArrangement = Arrangement.spacedBy(Sizes.Gap),
        ) {
            if (call.deafened) {
                item("deafened", whole) { Hint("Turn your sound on to play sounds.") }
            }
            if (sections.all { it.sounds.isEmpty() }) {
                item("empty", whole) { Hint("This room has no sounds yet.") }
            }
            sections.forEachIndexed { index, section ->
                section.title?.let { title ->
                    item("title $index", whole, "title") {
                        PackLabel(title, section.pack?.let { { menu = it } })
                    }
                }
                items(section.sounds, { "$index ${it.shortcode}" }, contentType = { "sound" }) { sound ->
                    SoundTile(
                        sound.name,
                        selected = playing && model.played == sound,
                        enabled = !call.deafened,
                        onLongClick = section.pack?.let { { held = it to sound } },
                        onClick = { model.play(sound) },
                    ) { SoundSymbol(sound.emoji, SymbolSize) }
                }
                section.adds?.let { place ->
                    item("add $index", contentType = "sound") {
                        SoundTile("Add", onClick = { onAdd(place) }) { Glyph(Icons.Add, size = SymbolSize) }
                    }
                }
            }
        }
    }
    held?.let { (pack, sound) -> SoundMenu(state, board.roomId, pack, sound) { held = null } }
    menu?.let { pack ->
        val now = board.packs.firstOrNull { it.roomId == pack.roomId && it.stateKey == pack.stateKey } ?: pack
        Sheet({ menu = null }, title = now.name) {
            SwitchRow("Use in every call", now.everywhere, { on ->
                val place = SoundPlace(board.roomId, now.roomId, now.stateKey)
                state.client.sounds(SoundCommand.SetEverywhere(place, on))
            }, detail = "You see these sounds in calls in other rooms too.")
        }
    }
}

@Composable
private fun Hint(text: String) = Text(
    text,
    Modifier.padding(horizontal = Sizes.Gap / 2, vertical = Sizes.Gap),
    style = LocalType.current.label,
    color = Palette.Muted,
)

@Composable
private fun PackLabel(title: String, onMenu: (() -> Unit)?) = Row(
    Modifier
        .clip(Shapes.Small)
        .then(onMenu?.let { Modifier.clickable(onClickLabel = "More", onClick = it) } ?: Modifier)
        .defaultMinSize(minHeight = Sizes.Row)
        .padding(horizontal = Sizes.Gap / 2)
        .semantics(mergeDescendants = true) { heading() },
    horizontalArrangement = Arrangement.spacedBy(Sizes.Gap),
    verticalAlignment = Alignment.CenterVertically,
) {
    Line(title, Modifier.weight(1f), style = LocalType.current.heading)
    onMenu?.let { Glyph(Icons.More, size = Sizes.AvatarSmall, color = Palette.Muted) }
}

@Composable
private fun SoundTile(
    name: String,
    selected: Boolean = false,
    enabled: Boolean = true,
    onLongClick: (() -> Unit)? = null,
    onClick: () -> Unit,
    symbol: @Composable () -> Unit,
) = Column(
    Modifier
        .fillMaxWidth()
        .alpha(if (enabled) 1f else DISABLED_ALPHA)
        .clip(Shapes.Small)
        .background(if (selected) Palette.Selected else Palette.Field)
        .combinedClickable(
            role = Role.Button,
            onLongClickLabel = "Menu",
            onLongClick = onLongClick,
            onClick = { if (enabled) onClick() },
        )
        .semantics {
            this.selected = selected
            if (!enabled) disabled()
        }
        .defaultMinSize(minHeight = TileHeight)
        .padding(Sizes.Gap),
    verticalArrangement = Arrangement.spacedBy(Sizes.Gap / 2, Alignment.CenterVertically),
    horizontalAlignment = Alignment.CenterHorizontally,
) {
    Box(Modifier.height(SymbolHeight), contentAlignment = Alignment.Center) { symbol() }
    Line(name, style = LocalType.current.small, color = if (selected) Palette.TextBright else Palette.TextSecondary)
}

fun isPicture(symbol: String) = symbol.startsWith(MXC)

@Composable
fun SoundSymbol(symbol: String?, size: Dp) = when {
    symbol == null -> Glyph(Icons.Music, size = size)
    isPicture(symbol) -> Box(Modifier.size(size)) {
        Emoticon(MediaRef(symbol, null, false), "", size = size)
    }
    else -> BasicText(
        symbol.withColorCross(),
        Modifier.clearAndSetSemantics {},
        style = LocalType.current.body.copy(fontSize = fixedSize(size), lineHeight = TextUnit.Unspecified),
        softWrap = false,
    )
}

@Composable
private fun SoundMenu(
    state: AppState,
    roomId: String,
    pack: SoundPack,
    sound: Sound,
    onClosed: () -> Unit,
) {
    val client = state.client
    val place = SoundPlace(roomId, pack.roomId, pack.stateKey)
    Sheet(onClosed, title = sound.name) { sheet ->
        MenuRow(Icons.Play, "Play for me only", {
            sheet.close { client.sounds(SoundCommand.PreviewSound(sound)) }
        })
        if (pack.canEdit) {
            MenuRow(Icons.Edit, "Edit", { sheet.close { state.call.sounds.edit(place, sound) } })
            MenuRow(Icons.Delete, "Remove", {
                sheet.close {
                    state.overlay = Overlay.Confirm(
                        "Remove ${sound.name}?",
                        "Remove",
                        "The sound is gone for everyone who uses ${pack.name}.",
                        danger = true,
                    ) { client.sounds(SoundCommand.Remove(place, sound.shortcode)) }
                }
            }, danger = true)
        }
    }
}
