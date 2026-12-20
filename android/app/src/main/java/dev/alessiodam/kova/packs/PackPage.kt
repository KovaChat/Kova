package dev.alessiodam.kova.packs

import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.OpenMultipleDocuments
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridItemSpanScope
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.chat.text.Emoticon
import dev.alessiodam.kova.chat.trimmed
import dev.alessiodam.kova.compose.copyForUpload
import dev.alessiodam.kova.compose.rememberPicturePicker
import dev.alessiodam.kova.core.EmojiCommand
import dev.alessiodam.kova.core.ManagedPack
import dev.alessiodam.kova.core.PackEdit
import dev.alessiodam.kova.core.PackEntry
import dev.alessiodam.kova.core.PackRef
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.ButtonKind
import dev.alessiodam.kova.ui.Field
import dev.alessiodam.kova.ui.Header
import dev.alessiodam.kova.ui.IconButton
import dev.alessiodam.kova.ui.Keyboards
import dev.alessiodam.kova.ui.Line
import dev.alessiodam.kova.ui.Note
import dev.alessiodam.kova.ui.Sheet
import dev.alessiodam.kova.ui.SwitchRow
import dev.alessiodam.kova.ui.Text

private const val SEARCH_FROM = 20
private val TileWidth = 80.dp
private val TileHeight = 76.dp
private val EmojiSize = 40.dp

@Composable
fun PackPage(state: AppState, pack: ManagedPack, back: () -> Unit) {
    val ref = pack.pack
    val search = rememberTextFieldState()
    var marked by remember { mutableStateOf(emptySet<String>()) }
    var chosen by remember { mutableStateOf<PackEntry?>(null) }
    var moving by remember { mutableStateOf<Boolean?>(null) }
    var menu by remember { mutableStateOf(false) }
    val selected = pack.entries.map { it.shortcode }.filter(marked::contains)
    val picking = selected.isNotEmpty()
    val searchable = pack.entries.size >= SEARCH_FROM
    val shown = found(pack.entries, if (searchable) search.trimmed() else "")
    val toggle = { code: String -> marked = if (code in marked) marked - code else marked + code }
    val whole: LazyGridItemSpanScope.() -> GridItemSpan = { GridItemSpan(maxLineSpan) }
    val bottom = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
    Column(
        Modifier
            .fillMaxSize()
            .background(Palette.Background)
            .imePadding(),
    ) {
        Header(packName(pack), back = back) {
            if (pack.editable) {
                IconButton(Icons.More, "More", { menu = true })
            }
        }
        LazyVerticalGrid(
            GridCells.Adaptive(TileWidth),
            Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = Sizes.Gap, end = Sizes.Gap, bottom = Sizes.Gap + bottom),
            horizontalArrangement = Arrangement.spacedBy(Sizes.Gap / 2),
            verticalArrangement = Arrangement.spacedBy(Sizes.Gap / 2),
        ) {
            item("pack", whole) { PackHead(state, pack) }
            if (picking) {
                stickyHeader("picking") {
                    PickingBar(
                        selected.size,
                        pack.editable,
                        { marked = emptySet() },
                        { moving = it },
                    ) {
                        state.overlay = Overlay.Confirm(
                            "Delete ${selected.size} emoji for everyone?",
                            "Delete",
                            "This can't be undone.",
                            danger = true,
                        ) {
                            state.packs.edit(ref, PackEdit.Remove(selected))
                            marked = emptySet()
                        }
                    }
                }
            } else if (searchable) {
                item("search", whole) {
                    Field(search, "Search this pack", keyboard = Keyboards.Search, icon = Icons.Search)
                }
            }
            if (shown.isEmpty()) {
                item("empty", whole) {
                    Note(when {
                    pack.entries.isNotEmpty() -> "No emoji match."
                    pack.editable -> "No emoji yet. Tap Add images."
                    else -> "This pack is empty."
                })
                }
            }
            items(shown, { it.shortcode }, contentType = { "emoji" }) { entry ->
                val code = entry.shortcode
                EmojiTile(entry, code in marked, { toggle(code) }) {
                    if (picking) toggle(code) else chosen = entry
                }
            }
        }
    }
    BackHandler(picking) { marked = emptySet() }
    chosen?.let { EntrySheet(state, pack, it) { chosen = null } }
    if (menu) {
        PackMenu(state, pack, back) { menu = false }
    }
    moving?.let { move ->
        Sheet({ moving = null }, title = targetTitle(move)) { sheet ->
            PackTargets(state, ref) { to ->
                sheet.close {
                    state.client.emoji(EmojiCommand.CopyEmoji(ref, to, selected, !move))
                    marked = emptySet()
                }
            }
        }
    }
}

fun found(entries: List<PackEntry>, wanted: String) = entries.filter {
    it.shortcode.contains(wanted.trim(':'), true) || it.image.body.orEmpty().contains(wanted, true)
}

@Composable
private fun PackHead(state: AppState, pack: ManagedPack) {
    val model = state.packs
    val ref = pack.pack
    val context = LocalContext.current
    val images = rememberLauncherForActivityResult(OpenMultipleDocuments()) { picked ->
        if (picked.isNotEmpty()) {
            state.launch { model.upload(pack, picked.mapNotNull { copyForUpload(context, it) }) }
        }
    }
    val picture = rememberPicturePicker(state) { model.edit(ref, PackEdit.SetAvatar(it)) }
    Column(
        Modifier.padding(vertical = Sizes.Gap),
        verticalArrangement = Arrangement.spacedBy(Sizes.Gap),
    ) {
        Row(
            Modifier.padding(Sizes.Gap),
            horizontalArrangement = Arrangement.spacedBy(Sizes.Padding),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            val change = Modifier
                .clip(Shapes.Small)
                .clickable(role = Role.Button, onClick = picture)
                .semantics { contentDescription = "Change picture" }
            PackPicture(pack, Sizes.AvatarCard, if (pack.editable) change else Modifier)
            Column {
                Text(packName(pack), style = LocalType.current.title, lines = 2)
                Text(audience(pack), style = LocalType.current.label, color = Palette.Muted)
            }
        }
        if (pack.editable) {
            Button(
                model.progress ?: "Add images",
                { images.launch(arrayOf("image/*")) },
                Modifier.fillMaxWidth(),
                kind = ButtonKind.Primary,
                enabled = model.progress == null,
            )
        }
        if (ref != PackRef.Personal) {
            SwitchRow("Use in every room", pack.enabledGlobally, {
                state.client.emoji(EmojiCommand.EnablePack(ref, it))
            })
        }
    }
}

@Composable
private fun PickingBar(
    count: Int,
    editable: Boolean,
    onClear: () -> Unit,
    onCopy: (move: Boolean) -> Unit,
    onDelete: () -> Unit,
) = Row(
    Modifier
        .fillMaxWidth()
        .background(Palette.Background)
        .clip(Shapes.Small)
        .background(Palette.Field),
    verticalAlignment = Alignment.CenterVertically,
) {
    IconButton(Icons.Close, "Clear the selection", onClear)
    Line("$count selected", Modifier.weight(1f))
    IconButton(Icons.Copy, "Copy to", { onCopy(false) })
    if (editable) {
        IconButton(Icons.FolderMove, "Move to", { onCopy(true) })
        IconButton(Icons.Delete, "Delete", onDelete, color = Palette.Error)
    }
}

@Composable
private fun EmojiTile(
    entry: PackEntry,
    marked: Boolean,
    onHold: () -> Unit,
    onClick: () -> Unit,
) = Column(
    Modifier
        .fillMaxWidth()
        .clip(Shapes.Small)
        .background(if (marked) Palette.Selected else Palette.Background)
        .combinedClickable(
            role = Role.Button,
            onLongClickLabel = "Pick",
            onLongClick = onHold,
            onClick = onClick,
        )
        .semantics { selected = marked }
        .defaultMinSize(minHeight = TileHeight)
        .padding(Sizes.Gap / 2),
    verticalArrangement = Arrangement.spacedBy(Sizes.Gap / 2, Alignment.CenterVertically),
    horizontalAlignment = Alignment.CenterHorizontally,
) {
    PackEmoji(entry, EmojiSize)
    Line(entry.shortcode, style = LocalType.current.small)
}

@Composable
fun PackEmoji(entry: PackEntry, size: Dp) = Box(Modifier.size(size)) {
    entry.emoji.media?.let { Emoticon(it, "", size = size) }
}
