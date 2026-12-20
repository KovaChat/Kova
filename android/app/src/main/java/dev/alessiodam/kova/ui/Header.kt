package dev.alessiodam.kova.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import dev.alessiodam.kova.theme.Icon
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes

@Composable
fun Header(
    title: String,
    modifier: Modifier = Modifier,
    detail: String? = null,
    background: Color = Palette.Background,
    back: (() -> Unit)? = null,
    backIcon: Icon = Icons.ChevronLeft,
    backLabel: String = "Back",
    onTitle: (() -> Unit)? = null,
    titleFills: Boolean = true,
    picture: (@Composable () -> Unit)? = null,
    actions: @Composable RowScope.() -> Unit = {},
) {
    Column(
        modifier
            .background(background)
            .statusBarsPadding(),
    ) {
        Row(
            Modifier
                .fillMaxWidth()
                .heightIn(min = Sizes.Header)
                .height(IntrinsicSize.Min)
                .padding(horizontal = Sizes.Gap / 2),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            back?.let { IconButton(backIcon, backLabel, it) }
            picture?.invoke()
            val press = onTitle?.let { Modifier.clickable(onClick = it) } ?: Modifier
            Column(
                (if (titleFills) Modifier.weight(1f) else Modifier)
                    .fillMaxHeight()
                    .then(press)
                    .padding(horizontal = Sizes.Gap)
                    .semantics(mergeDescendants = true) { heading() },
                verticalArrangement = Arrangement.Center,
            ) {
                Line(title, style = LocalType.current.title)
                if (!detail.isNullOrEmpty()) {
                    Line(detail, style = LocalType.current.small)
                }
            }
            actions()
        }
    }
}
