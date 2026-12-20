package dev.alessiodam.kova.chat

import androidx.compose.foundation.combinedClickable
import androidx.compose.runtime.Composable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier

const val MENU_LABEL = "Message menu"

val LocalMessageMenu = staticCompositionLocalOf<(() -> Unit)?> { null }

@Composable
fun Modifier.messageTap(
    label: String? = null,
    enabled: Boolean = true,
    onTap: () -> Unit,
): Modifier {
    val menu = LocalMessageMenu.current
    return combinedClickable(
        enabled = enabled || menu != null,
        onClickLabel = label.takeIf { enabled },
        onLongClickLabel = MENU_LABEL.takeIf { menu != null },
        onLongClick = menu,
        onClick = { if (enabled) onTap() },
    )
}
