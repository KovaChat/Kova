package dev.alessiodam.kova.transfers

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.OpenDocument
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.chat.LineGap
import dev.alessiodam.kova.chat.SenderLine
import dev.alessiodam.kova.chat.groupGap
import dev.alessiodam.kova.chat.sizeLabel
import dev.alessiodam.kova.core.Transfer
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.LocalPreferences
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Avatar
import dev.alessiodam.kova.ui.Glyph
import dev.alessiodam.kova.ui.Line
import dev.alessiodam.kova.ui.MenuRow
import dev.alessiodam.kova.ui.Sheet
import dev.alessiodam.kova.ui.Text
import dev.alessiodam.kova.ui.TextLink

private val CardWidth = 420.dp
private val Track = 4.dp
private const val MENU_LABEL = "Menu of this file"

@Composable
fun rememberDirectSend(state: AppState, userId: String, onSent: () -> Unit): () -> Unit {
    val pick = rememberLauncherForActivityResult(OpenDocument()) { address ->
        address?.let {
            state.transfers.send(userId, it)
            onSent()
        }
    }
    return { pick.launch(arrayOf("*/*")) }
}

@Composable
fun TransferRow(state: AppState, spot: Spot, after: ULong?) {
    val model = state.transfers
    val entry = model.entries.firstOrNull { it.id == spot.id } ?: return
    val transfer = entry.transfer
    val toSelf = transfer.userId == state.people.userId
    val person = state.personName(transfer.userId)
    val own = state.rooms.view.own
    val fromMe = toSelf || !transfer.incoming
    val sender = if (fromMe) state.people.userId else transfer.userId
    val avatar = if (fromMe) own?.avatar else state.rooms.directWith(transfer.userId)?.avatar
    val name = when {
        !toSelf -> if (fromMe) own?.name.orEmpty() else person
        transfer.incoming -> OTHER_DEVICE
        else -> "This phone"
    }
    val clock = state.clock
    val near = after ?: System.currentTimeMillis().toULong()
    val sameDay = clock.day(near) == clock.day(spot.atMs)
    val look = LocalPreferences.current?.now
    val shown = state.showsTransfersOf(transfer.userId)
    LaunchedEffect(spot.id, shown) { if (shown) model.seen(spot.id) }
    val menu = if (entry.ended) {
        Modifier.combinedClickable(
            onLongClickLabel = MENU_LABEL,
            onLongClick = { state.overlay = Overlay.Transfer(transfer.id, transfer.name) },
            onClick = {},
            indication = null,
            interactionSource = null,
        )
    } else {
        Modifier
    }
    Row(
        Modifier
            .fillMaxWidth()
            .padding(top = if (spot.joined) LineGap else groupGap(look))
            .then(menu)
            .padding(horizontal = Sizes.FieldPadding),
        horizontalArrangement = Arrangement.spacedBy(Sizes.FieldPadding),
    ) {
        val avatars = look?.showAvatars != false
        if (avatars && spot.joined) {
            Spacer(Modifier.width(Sizes.AvatarTimeline))
        } else if (avatars) {
            Avatar(sender, avatar, Sizes.AvatarTimeline, Modifier.padding(top = LineGap * 2))
        }
        Column(Modifier.weight(1f)) {
            if (!spot.joined) {
                SenderLine(
                    name,
                    if (sameDay) clock.time(spot.atMs) else clock.moment(spot.atMs),
                    Palette.sender(sender),
                )
            }
            FileBlock(transfer, statusOf(entry, toSelf, person), entry.reading) { model.act(entry, it) }
        }
    }
}

@Composable
private fun FileBlock(
    transfer: Transfer,
    status: TransferStatus,
    reading: Boolean,
    onAction: (TransferAction) -> Unit,
) = Row(
    Modifier
        .padding(top = Sizes.Gap / 2)
        .widthIn(max = CardWidth)
        .fillMaxWidth()
        .clip(Shapes.Small)
        .background(Palette.Field)
        .padding(horizontal = Sizes.FieldPadding),
    horizontalArrangement = Arrangement.spacedBy(Sizes.FieldPadding),
) {
    Glyph(Icons.File, Modifier.padding(top = Sizes.Gap))
    Column(Modifier.weight(1f)) {
        Text(transfer.name, Modifier.padding(top = Sizes.Gap), lines = 2)
        if (!reading && status.progress == null) {
            Line(sizeLabel(transfer.size), style = LocalType.current.small)
        }
        status.progress?.let { Progress(it, Modifier.padding(top = Sizes.Gap)) }
        Text(
            status.text,
            Modifier
                .padding(top = Sizes.Gap / 2)
                .semantics { if (status.progress == null) liveRegion = LiveRegionMode.Polite },
            style = LocalType.current.label,
            color = if (status.failed) Palette.Error else Palette.TextSecondary,
        )
        if (status.actions.isEmpty()) {
            Spacer(Modifier.height(Sizes.Gap))
        } else {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(Sizes.Padding)) {
                status.actions.forEach { action -> TextLink(action.label, { onAction(action) }) }
            }
        }
    }
}

@Composable
private fun Progress(value: Float, modifier: Modifier) = Box(
    modifier
        .fillMaxWidth()
        .semantics { progressBarRangeInfo = ProgressBarRangeInfo(value, 0f..1f) }
        .background(Palette.Selected, Shapes.Small),
) {
    Box(
        Modifier
            .fillMaxWidth(value.coerceIn(0f, 1f))
            .height(Track)
            .background(Palette.TextSecondary, Shapes.Small),
    )
}

@Composable
fun TransferMenu(state: AppState, shown: Overlay.Transfer, onClosed: () -> Unit) =
    Sheet(onClosed, title = shown.name) { sheet ->
        MenuRow(Icons.Delete, "Remove from this device", {
            sheet.close { state.transfers.forget(shown.id) }
        }, detail = "Only this entry goes away. The file stays where it is.")
    }
