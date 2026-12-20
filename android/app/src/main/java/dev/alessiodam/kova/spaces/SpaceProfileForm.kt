package dev.alessiodam.kova.spaces

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import dev.alessiodam.kova.chat.trimmed
import dev.alessiodam.kova.compose.rememberPicturePicker
import dev.alessiodam.kova.core.AvatarChange
import dev.alessiodam.kova.core.ProfileCommand
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Field
import dev.alessiodam.kova.ui.PictureTile
import dev.alessiodam.kova.ui.SheetForm
import dev.alessiodam.kova.ui.SwitchRow

@Composable
fun SpaceProfileForm(state: AppState, space: Overlay.SpaceProfile, onClosed: () -> Unit) {
    val name = rememberTextFieldState()
    var picture by remember { mutableStateOf<AvatarChange>(AvatarChange.Keep) }
    val pick = rememberPicturePicker(state) { picture = AvatarChange.Set(it) }
    SheetForm(
        "Your profile in ${space.name}",
        "Save",
        { sheet ->
            val nickname = name.trimmed().ifEmpty { null }
            val command = ProfileCommand.SetServerProfile(space.id, nickname, picture)
            sheet.close { state.client.profile(command) }
        },
        onClosed,
        hint = "Used in this space and its rooms. Leave the nickname empty to use your global name. Changing your global name later replaces it.",
    ) {
        val chosen = (picture as? AvatarChange.Set)?.value
        Row(
            horizontalArrangement = Arrangement.spacedBy(Sizes.FieldPadding),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            PictureTile(chosen, "Choose a picture", pick)
            Field(name, "Nickname", Modifier.weight(1f))
        }
        val global = picture == AvatarChange.Remove
        SwitchRow(
            "Use global picture",
            global,
            { picture = if (it) AvatarChange.Remove else AvatarChange.Keep },
            detail = "Keeps your current picture in this space.".takeIf { chosen == null && !global },
        )
    }
}
