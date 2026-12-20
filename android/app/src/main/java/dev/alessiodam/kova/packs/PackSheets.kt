package dev.alessiodam.kova.packs

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.chat.trimmed
import dev.alessiodam.kova.compose.rememberPicturePicker
import dev.alessiodam.kova.core.EmojiCommand
import dev.alessiodam.kova.core.ManagedPack
import dev.alessiodam.kova.core.PackEdit
import dev.alessiodam.kova.core.PackEntry
import dev.alessiodam.kova.core.PackRef
import dev.alessiodam.kova.core.PackUsage
import dev.alessiodam.kova.core.shortcodeProblem
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Field
import dev.alessiodam.kova.ui.FormBody
import dev.alessiodam.kova.ui.Keyboards
import dev.alessiodam.kova.ui.ListRow
import dev.alessiodam.kova.ui.MenuRow
import dev.alessiodam.kova.ui.Note
import dev.alessiodam.kova.ui.RadioRow
import dev.alessiodam.kova.ui.SectionLabel
import dev.alessiodam.kova.ui.Sheet
import dev.alessiodam.kova.ui.SheetTitle
import dev.alessiodam.kova.ui.Text

private val PreviewSize = 96.dp
private val Usages = listOf(
    PackUsage.EMOTICON to "Emoji",
    PackUsage.STICKER to "Stickers",
    PackUsage.BOTH to "Emoji and stickers",
)

fun targetTitle(move: Boolean) = if (move) "Move to" else "Copy to"

@Composable
fun PackMenu(state: AppState, pack: ManagedPack, back: () -> Unit, onClosed: () -> Unit) {
    val model = state.packs
    val ref = pack.pack
    var naming by remember { mutableStateOf(false) }
    val picture = rememberPicturePicker(state) {
        model.edit(ref, PackEdit.SetAvatar(it))
        onClosed()
    }
    Sheet(onClosed) { sheet ->
        if (naming) {
            val name = rememberTextFieldState(pack.name.orEmpty())
            SheetTitle("Rename") { naming = false }
            FormBody(
                "Save",
                { sheet.close { model.edit(ref, PackEdit.Rename(name.trimmed())) } },
                enabled = name.trimmed().isNotEmpty(),
            ) { Field(name, "Pack name") }
            return@Sheet
        }
        SheetTitle(packName(pack))
        MenuRow(Icons.Edit, "Rename", { naming = true }, opens = true)
        MenuRow(Icons.Image, "Change picture", picture)
        SectionLabel("Use as")
        Usages.forEach { (usage, label) ->
            RadioRow(label, pack.usage == usage, { model.edit(ref, PackEdit.SetUsage(usage)) })
        }
        if (ref != PackRef.Personal) {
            MenuRow(Icons.Delete, "Delete pack", {
                sheet.close {
                    state.overlay = Overlay.Confirm(
                        "Delete this pack and all its emoji for everyone?",
                        "Delete",
                        "This can't be undone.",
                        danger = true,
                    ) {
                        model.edit(ref, PackEdit.Delete)
                        back()
                    }
                }
            }, danger = true)
        }
    }
}

@Composable
fun EntrySheet(
    state: AppState,
    pack: ManagedPack,
    entry: PackEntry,
    onClosed: () -> Unit,
) {
    val model = state.packs
    val ref = pack.pack
    val code = entry.shortcode
    val body = entry.image.body.orEmpty()
    val typedCode = rememberTextFieldState(code)
    val typedBody = rememberTextFieldState(body)
    var copying by remember { mutableStateOf(false) }
    val replace = rememberPicturePicker(state) {
        model.edit(ref, PackEdit.ReplaceImage(code, it))
        onClosed()
    }
    Sheet(onClosed) { sheet ->
        if (copying) {
            SheetTitle(targetTitle(false)) { copying = false }
            PackTargets(state, ref) { to ->
                sheet.close { state.client.emoji(EmojiCommand.CopyEmoji(ref, to, listOf(code), true)) }
            }
            return@Sheet
        }
        Column(
            Modifier
                .fillMaxWidth()
                .padding(bottom = Sizes.Padding),
            verticalArrangement = Arrangement.spacedBy(Sizes.Gap),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            PackEmoji(entry, PreviewSize)
            if (!pack.editable) {
                Text(":$code:", style = LocalType.current.label)
            }
        }
        if (pack.editable) {
            val wanted = typedCode.trimmed().trim(':')
            val taken = wanted != code && pack.entries.any { it.shortcode == wanted }
            val problem = if (wanted == code) null else problemText(shortcodeProblem(wanted, taken), wanted)
            val edits = entryEdits(code, wanted, body, typedBody.trimmed())
            FormBody(
                "Save",
                { sheet.close { model.edit(ref, *edits.toTypedArray()) } },
                enabled = edits.isNotEmpty() && problem == null,
                error = problem,
            ) {
                Field(typedCode, "Shortcode", keyboard = Keyboards.Url)
                Field(typedBody, "Description")
            }
            MenuRow(Icons.Image, "Replace image", replace)
        }
        MenuRow(Icons.ImagePlus, "Copy to pack", { copying = true }, opens = true)
        if (pack.editable) {
            MenuRow(Icons.Delete, "Delete", {
                sheet.close {
                    state.overlay = Overlay.Confirm(
                        "Delete :$code: for everyone?",
                        "Delete",
                        "This can't be undone.",
                        danger = true,
                    ) { model.edit(ref, PackEdit.Remove(listOf(code))) }
                }
            }, danger = true)
        }
    }
}

fun entryEdits(code: String, wanted: String, body: String, typed: String) = buildList {
    if (typed != body) add(PackEdit.SetBody(code, typed))
    if (wanted != code) add(PackEdit.RenameEmoji(code, wanted))
}

@Composable
fun PackTargets(state: AppState, from: PackRef, onPick: (PackRef) -> Unit) {
    val packs = state.packs.library?.packs.orEmpty().filter { it.editable && it.pack != from }
    if (packs.isEmpty()) {
        Note("You can edit no other pack here.")
    }
    packs.forEach { pack ->
        ListRow(
            packName(pack),
            detail = audience(pack),
            onClick = { onPick(pack.pack) },
            leading = { PackPicture(pack) },
        )
    }
}
