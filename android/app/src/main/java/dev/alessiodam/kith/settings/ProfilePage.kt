package dev.alessiodam.kith.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.ui.text.TextStyle
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.layout.layout
import androidx.compose.ui.unit.Dp
import dev.alessiodam.kith.theme.Icons
import dev.alessiodam.kith.ui.IconButton
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import dev.alessiodam.kith.compose.rememberPicturePicker
import dev.alessiodam.kith.core.AvatarChange
import dev.alessiodam.kith.core.PictureSlot
import dev.alessiodam.kith.core.OwnProfile
import dev.alessiodam.kith.core.ProfileCommand
import dev.alessiodam.kith.members.Banner
import dev.alessiodam.kith.state.AppState
import dev.alessiodam.kith.theme.LocalType
import dev.alessiodam.kith.theme.Palette
import dev.alessiodam.kith.theme.Shapes
import dev.alessiodam.kith.theme.Sizes
import dev.alessiodam.kith.ui.Avatar
import dev.alessiodam.kith.ui.Button
import dev.alessiodam.kith.ui.ButtonKind
import dev.alessiodam.kith.ui.Field
import dev.alessiodam.kith.ui.Keyboards
import dev.alessiodam.kith.ui.Note
import dev.alessiodam.kith.ui.Separator
import dev.alessiodam.kith.ui.SwitchRow
import dev.alessiodam.kith.ui.Text
import dev.alessiodam.kith.ui.avatarShape

private val PortraitSize = 88.dp
private val BannerOverlap = 40.dp
private const val BANNER_RATIO = 3f

@Composable
fun ProfilePage(state: AppState, back: () -> Unit) {
    val own = state.people.own
    val support = state.people.support
    val editor = state.people.editor
    val client = state.client
    val changes = editor.changes()
    SettingsPage("Profile", "How other people see you. Your name and picture are public on your homeserver.", back, bottom = {
        if (changes.isNotEmpty()) {
            SaveBar(editor::reset) { if (editor.check()) changes.forEach(client::profile) }
        }
    }) {
        if (own == null) {
            Note("Loading your profile.")
            return@SettingsPage
        }
        var editing by remember { mutableStateOf<Editing?>(null) }
        val done = { editing = null }
        val type = LocalType.current
        val editable = @Composable { which: Editing, field: TextFieldState, placeholder: String, style: TextStyle ->
            Editable(field, placeholder, style, editing == which, { editing = which }, done)
        }
        Column(
            Modifier
                .padding(vertical = Sizes.Gap)
                .clip(Shapes.Panel)
                .background(Palette.Surface)
                .padding(bottom = Sizes.FieldPadding),
            verticalArrangement = Arrangement.spacedBy(Sizes.Padding),
        ) {
            OwnBanner(state, own, support?.banner == true)
            Column(
                Modifier
                    .padding(horizontal = Sizes.FieldPadding)
                    .pullUp(BannerOverlap),
                verticalArrangement = Arrangement.spacedBy(Sizes.Gap / 2),
            ) {
                Row(horizontalArrangement = Arrangement.spacedBy(Sizes.Gap)) {
                    OwnPicture(state, own, support?.avatar != false)
                    if (support?.presence != false) {
                        Box(
                            Modifier
                                .padding(top = BannerOverlap + Sizes.Gap)
                                .background(Palette.Field, Shapes.Bubble)
                                .padding(horizontal = Sizes.Gap, vertical = Sizes.Gap / 2),
                        ) { editable(Editing.Status, editor.status, "What are you up to?", type.body) }
                    }
                }
                if (support?.displayName != false) {
                    editable(Editing.Name, editor.name, "Display name", type.title)
                } else {
                    Text(own.name.orEmpty(), style = type.title)
                }
                if (support?.pronouns == true) {
                    editable(Editing.Pronouns, editor.pronouns, "Pronouns, like they/them", type.label)
                }
                SelectionContainer {
                    Text(own.userId, style = LocalType.current.small, color = Palette.Muted, lines = 2)
                }
            }
        }
        Column(
            Modifier.padding(Sizes.FieldPadding),
            verticalArrangement = Arrangement.spacedBy(Sizes.Padding),
        ) {
            if (support?.presence != false) {
                Group("Status") {
                    PresenceRows(own.presence) { client.profile(ProfileCommand.SetPresence(it, own.status)) }
                }
            }
            if (support?.timeZone == true) {
                Column {
                    SwitchRow(
                        "Show my local time",
                        editor.showsTime,
                        { editor.showsTime = it },
                        detail = "People see what time it is for you.",
                    )
                    if (editor.showsTime) {
                        Field(editor.timeZone, "Europe/Rome", keyboard = Keyboards.Url)
                    }
                    editor.problem?.let { Note(it, color = Palette.Error) }
                }
            }
        }
    }
}

private enum class Editing { Name, Pronouns, Status }

@Composable
private fun Editable(
    field: TextFieldState,
    placeholder: String,
    style: TextStyle,
    editing: Boolean,
    onEdit: () -> Unit,
    onDone: () -> Unit,
) {
    if (editing) {
        val focus = remember { FocusRequester() }
        Field(field, placeholder, Modifier.focusRequester(focus), keyboard = Keyboards.Name, onDone = onDone)
        LaunchedEffect(Unit) { focus.requestFocus() }
        return
    }
    val text = field.text.toString().trim()
    Text(
        text.ifEmpty { placeholder },
        Modifier
            .clip(Shapes.Small)
            .clickable(onClickLabel = "Edit", onClick = onEdit)
            .padding(vertical = Sizes.Gap / 2),
        style,
        if (text.isEmpty()) Palette.Muted else Palette.Text,
    )
}

private fun Modifier.pullUp(by: Dp) = layout { measurable, constraints ->
    val placeable = measurable.measure(constraints)
    val pixels = by.roundToPx()
    layout(placeable.width, placeable.height - pixels) { placeable.place(0, -pixels) }
}

@Composable
private fun RemoveBadge(label: String, onClick: () -> Unit, modifier: Modifier) = IconButton(
    Icons.Delete,
    label,
    onClick,
    modifier.background(Palette.Selected, CircleShape),
)

@Composable
private fun rememberCroppedPicker(state: AppState, slot: PictureSlot): () -> Unit {
    var picked by remember { mutableStateOf<String?>(null) }
    picked?.let { path ->
        Cropper(
            slot,
            path,
            onDone = { crop ->
                picked = null
                state.client.profile(ProfileCommand.SetCropped(slot, path, crop))
            },
            onFailed = {
                picked = null
                state.toasts.error("Couldn't read that picture.")
            },
            onCancel = { picked = null },
        )
    }
    return rememberPicturePicker(state) { picked = it }
}

@Composable
private fun OwnPicture(state: AppState, own: OwnProfile, editable: Boolean) {
    val send = { change: AvatarChange -> state.client.profile(ProfileCommand.SetAvatar(change)) }
    val pick = rememberCroppedPicker(state, PictureSlot.AVATAR)
    val change = Modifier
        .clip(avatarShape())
        .clickable(role = Role.Button, onClickLabel = "Change picture", onClick = pick)
    Box {
        Avatar(own.userId, own.avatar, PortraitSize, if (editable) change else Modifier, around = Palette.Surface)
        if (editable && own.avatar != null) {
            RemoveBadge("Remove picture", { send(AvatarChange.Remove) }, Modifier.align(Alignment.TopEnd))
        }
    }
}

@Composable
private fun OwnBanner(state: AppState, own: OwnProfile, editable: Boolean) {
    val send = { path: String? -> state.client.profile(ProfileCommand.SetBanner(path)) }
    val pick = rememberCroppedPicker(state, PictureSlot.BANNER)
    Box(
        Modifier
            .fillMaxWidth()
            .aspectRatio(BANNER_RATIO)
            .background(Palette.sender(own.userId))
            .then(
                if (editable) {
                    Modifier.clickable(
                        role = Role.Button,
                        onClickLabel = if (own.banner == null) "Add banner" else "Change banner",
                        onClick = pick,
                    )
                } else {
                    Modifier
                },
            ),
    ) {
        own.banner?.let { Banner(it, shape = RectangleShape) }
        if (editable && own.banner != null) {
            RemoveBadge(
                "Remove banner",
                { send(null) },
                Modifier
                    .align(Alignment.TopEnd)
                    .padding(Sizes.Gap),
            )
        }
    }
}

@Composable
private fun SaveBar(onReset: () -> Unit, onSave: () -> Unit) = Column(
    Modifier
        .fillMaxWidth()
        .background(Palette.Surface),
) {
    Separator()
    Row(
        Modifier
            .fillMaxWidth()
            .navigationBarsPadding()
            .padding(Sizes.Gap),
        horizontalArrangement = Arrangement.spacedBy(Sizes.Gap, Alignment.End),
    ) {
        Button("Reset", onReset, kind = ButtonKind.Quiet)
        Button("Save", onSave, kind = ButtonKind.Primary)
    }
}
