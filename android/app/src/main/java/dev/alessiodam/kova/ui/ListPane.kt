package dev.alessiodam.kova.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes

@Composable
fun ListPane(
    title: String,
    onBack: () -> Unit,
    detail: String? = null,
    actions: @Composable RowScope.() -> Unit = {},
    titleFills: Boolean = true,
    list: LazyListState = rememberLazyListState(),
    top: @Composable ColumnScope.() -> Unit = {},
    content: LazyListScope.() -> Unit,
) {
    Column(
        Modifier
            .fillMaxSize()
            .background(Palette.Surface)
            .imePadding(),
    ) {
        Header(
            title,
            detail = detail,
            background = Palette.Surface,
            back = onBack,
            titleFills = titleFills,
            actions = actions,
        )
        top()
        LazyColumn(
            Modifier.fillMaxSize(),
            state = list,
            contentPadding = PaddingValues(
                start = Sizes.Gap,
                end = Sizes.Gap,
                top = Sizes.Gap,
                bottom = Sizes.Gap +
                    WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding(),
            ),
            content = content,
        )
    }
}
