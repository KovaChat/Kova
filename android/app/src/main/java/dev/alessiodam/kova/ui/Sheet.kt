package dev.alessiodam.kova.ui

import androidx.activity.compose.BackHandler
import androidx.activity.compose.PredictiveBackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.Velocity
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import kotlin.math.roundToInt
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

private val GlowHeight = 128.dp
private const val GLOW_OPACITY = 0.35f
private const val BACK_PULL = 0.15f
private val HandleWidth = 32.dp
private val HandleHeight = 4.dp
private val SheetWidth = 560.dp

class SheetScope(
    val close: (then: () -> Unit) -> Unit,
    val step: (then: () -> Unit) -> Unit,
)

class SheetSteps {
    private var stepping = false

    fun start() {
        stepping = true
    }

    fun take() = stepping.also { stepping = false }
}

val LocalSheetSteps = staticCompositionLocalOf { SheetSteps() }

private fun DrawScope.drawGlow(color: Color) {
    val height = GlowHeight.toPx()
    drawRect(
        Brush.verticalGradient(listOf(color.copy(alpha = color.alpha * GLOW_OPACITY), Color.Transparent), endY = height),
        size = size.copy(height = height),
    )
}

@Composable
fun Sheet(
    onClosed: () -> Unit,
    title: String? = null,
    scrolls: Boolean = true,
    back: (() -> Unit)? = null,
    glow: Color = Color.Transparent,
    header: (@Composable () -> Unit)? = null,
    content: @Composable ColumnScope.(SheetScope) -> Unit,
) {
    val closed by rememberUpdatedState(onClosed)
    val steps = LocalSheetSteps.current
    val slide = remember { Slide(if (steps.take()) 0f else 1f) }
    var height by remember { mutableIntStateOf(1) }
    val scope = rememberCoroutineScope()
    val sheet = remember {
        SheetScope(
            close = { then ->
                scope.launch {
                    slide.to(1f)
                    closed()
                    then()
                }
            },
            step = { then ->
                steps.start()
                then()
            },
        )
    }
    val drag: (Float) -> Unit = { pixels -> slide.drag(pixels / height) }
    val settle: (Float) -> Unit = { velocity ->
        if (slide.leaves(velocity)) {
            sheet.close {}
        } else {
            scope.launch { slide.to(0f) }
        }
    }
    Dialog(
        onDismissRequest = { sheet.close {} },
        properties = DialogProperties(
            dismissOnBackPress = false,
            usePlatformDefaultWidth = false,
            decorFitsSystemWindows = false,
        ),
    ) {
        LaunchedEffect(Unit) { slide.to(0f) }
        PredictiveBackHandler { progress ->
            try {
                progress.collect { event -> slide.pull(event.progress * BACK_PULL) }
                sheet.close {}
            } catch (_: CancellationException) {
                scope.launch { slide.to(0f) }
            }
        }
        Box(Modifier.fillMaxSize()) {
            Box(
                Modifier
                    .fillMaxSize()
                    .drawBehind { drawRect(Palette.Scrim, alpha = 1f - slide.away) }
                    .clickable(interactionSource = null, indication = null) { sheet.close {} }
                    .semantics { onClick("Close") { sheet.close {}; true } }
                    .statusBarsPadding()
                    .padding(top = Sizes.Row),
                contentAlignment = Alignment.BottomCenter,
            ) {
                val bodyScroll = rememberScrollState()
                Column(
                    Modifier
                        .widthIn(max = SheetWidth)
                        .fillMaxWidth()
                        .offset { IntOffset(0, (slide.away * height).roundToInt() + Sizes.Line.roundToPx()) }
                        .onSizeChanged { height = it.height.coerceAtLeast(1) }
                        .clip(Shapes.Sheet)
                        .background(Palette.Surface)
                        .drawBehind { drawGlow(glow) }
                        .border(Sizes.Line, Palette.PopoverLine, Shapes.Sheet)
                        .clickable(interactionSource = null, indication = null) {}
                        .draggable(
                            rememberDraggableState(drag),
                            Orientation.Vertical,
                            onDragStopped = { settle(it) },
                        )
                        .nestedScroll(remember { PullDown({ slide.away }, drag, settle) })
                        .navigationBarsPadding()
                        .imePadding(),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    if (header == null) {
                        Handle()
                    }
                    title?.let { text ->
                        SheetTitle(text, back?.let { { sheet.step(it) } })
                    }
                    Column(
                        Modifier
                            .fillMaxWidth()
                            .then(if (scrolls) Modifier.verticalScroll(bodyScroll) else Modifier),
                    ) {
                        header?.let {
                            Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.TopCenter) {
                                it()
                                Handle()
                            }
                        }
                        Column(
                            Modifier
                                .fillMaxWidth()
                                .padding(horizontal = Sizes.Gap)
                                .padding(bottom = Sizes.Gap),
                        ) {
                            content(sheet)
                        }
                    }
                }
            }
            WorkingLine()
        }
    }
}

@Composable
private fun Handle() = Box(
    Modifier
        .padding(vertical = Sizes.Gap)
        .size(HandleWidth, HandleHeight)
        .background(Palette.Dim, Shapes.Small),
)

@Composable
fun SheetTitle(title: String, back: (() -> Unit)? = null) {
    back?.let { BackHandler(onBack = it) }
    Row(
        Modifier
            .fillMaxWidth()
            .padding(horizontal = Sizes.Gap)
            .padding(bottom = Sizes.Gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        back?.let { IconButton(Icons.ChevronLeft, "Back", it) }
        Text(
            title,
            Modifier
                .weight(1f)
                .padding(horizontal = if (back == null) Sizes.FieldPadding else Sizes.Gap / 2)
                .semantics { heading() },
            style = LocalType.current.title,
            lines = 2,
        )
    }
}

@Composable
fun SheetForm(
    title: String,
    accept: String?,
    onAccept: (SheetScope) -> Unit,
    onClosed: () -> Unit,
    hint: String? = null,
    enabled: Boolean = true,
    danger: Boolean = false,
    error: String? = null,
    back: (() -> Unit)? = null,
    content: @Composable ColumnScope.(SheetScope) -> Unit,
) = Sheet(onClosed, title = title, back = back) { sheet ->
    FormBody(accept, { onAccept(sheet) }, hint, enabled, danger, error) { content(sheet) }
}

@Composable
fun FormBody(
    accept: String?,
    onAccept: () -> Unit,
    hint: String? = null,
    enabled: Boolean = true,
    danger: Boolean = false,
    error: String? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(
        Modifier.padding(horizontal = Sizes.FieldPadding),
        verticalArrangement = Arrangement.spacedBy(Sizes.FieldPadding),
    ) {
        hint?.let { Text(it, style = LocalType.current.label, color = Palette.Muted) }
        content()
        error?.let { Text(it, style = LocalType.current.label, color = Palette.Error) }
        accept?.let {
            Button(
                it,
                onAccept,
                Modifier
                    .fillMaxWidth()
                    .padding(vertical = Sizes.Gap),
                kind = if (danger) ButtonKind.Danger else ButtonKind.Primary,
                enabled = enabled,
            )
        }
    }
}

private class PullDown(
    private val position: () -> Float,
    private val drag: (Float) -> Unit,
    private val settle: (Float) -> Unit,
) : NestedScrollConnection {
    override fun onPreScroll(available: Offset, source: NestedScrollSource): Offset {
        if (position() <= 0f || available.y >= 0f) {
            return Offset.Zero
        }
        drag(available.y)
        return Offset(0f, available.y)
    }

    override fun onPostScroll(
        consumed: Offset,
        available: Offset,
        source: NestedScrollSource,
    ): Offset {
        if (available.y <= 0f || source != NestedScrollSource.UserInput) {
            return Offset.Zero
        }
        drag(available.y)
        return Offset(0f, available.y)
    }

    override suspend fun onPreFling(available: Velocity): Velocity {
        if (position() <= 0f) {
            return Velocity.Zero
        }
        settle(available.y)
        return available
    }
}
