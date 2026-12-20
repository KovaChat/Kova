package dev.alessiodam.kova.rooms

import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.theme.Icon
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Glyph
import dev.alessiodam.kova.ui.Line
import dev.alessiodam.kova.ui.SpaceTile
import dev.alessiodam.kova.ui.fixedSize

private const val JOINING_ALPHA = 0.45f
private val ItemHeight = 56.dp
private val MarkSize = 8.dp
private val MarkInset = 4.dp
private val CountSize = 12.dp

@Composable
fun Rail(view: RoomsView, actions: RoomsActions, modifier: Modifier = Modifier) {
    LazyColumn(
        modifier
            .fillMaxHeight()
            .width(Sizes.Rail)
            .background(Palette.Background),
        contentPadding = PaddingValues(vertical = Sizes.Gap / 2),
        verticalArrangement = Arrangement.spacedBy(Sizes.Gap / 4),
    ) {
        items(view.navigation.rail, key = { it.place.toString() }) { item ->
            RailTile(item, open = item.place == view.place, actions)
        }
        items(view.arriving, key = { "joining ${it.address}" }) { ArrivingTile(it) }
        if (view.navigation.rail.isNotEmpty()) {
            item("add") {
                IconTile(Icons.Add, "Create or join a space", open = false, actions.addSpace)
            }
        }
    }
}

@Composable
private fun RailTile(item: RailItem, open: Boolean, actions: RoomsActions) {
    val state = when {
        item.mentions > 0 -> ", ${item.mentions} mentions"
        item.unread -> ", unread"
        else -> ""
    }
    Box(
        Modifier
            .fillMaxWidth()
            .height(ItemHeight)
            .combinedClickable(
                role = Role.Tab,
                onLongClick = item.place.space?.let {
                    {
                        actions.select(item.place)
                        actions.spaceMenu()
                    }
                },
            ) { actions.select(item.place) }
            .clearAndSetSemantics {
                contentDescription = item.name + state
                selected = open
            },
        contentAlignment = Alignment.Center,
    ) {
        when (item.place) {
            RailPlace.Direct -> Tile(Icons.Message, open, bright = open || item.unread)
            RailPlace.Rooms -> Tile(Icons.Channel, open, bright = open || item.unread)
            is RailPlace.Space -> SpaceTile(item.name, item.avatar, open)
        }
        if (item.mentions > 0) {
            Line(
                item.mentions.toString(),
                Modifier
                    .align(Alignment.BottomEnd)
                    .offset(x = -MarkInset)
                    .background(Palette.Background, Shapes.Small)
                    .padding(horizontal = MarkInset),
                style = LocalType.current.small.copy(
                    fontSize = fixedSize(CountSize),
                    fontWeight = FontWeight.SemiBold,
                ),
                color = Palette.TextBright,
            )
        } else if (item.unread && !open) {
            Box(
                Modifier
                    .align(Alignment.BottomEnd)
                    .padding(MarkInset)
                    .background(Palette.Background, CircleShape)
                    .padding(MarkInset / 2)
                    .size(MarkSize)
                    .background(Palette.TextBright, CircleShape),
            )
        }
    }
}

@Composable
private fun ArrivingTile(space: Arriving) {
    Box(
        Modifier
            .fillMaxWidth()
            .height(ItemHeight)
            .alpha(JOINING_ALPHA)
            .clearAndSetSemantics { contentDescription = "Joining ${space.name}" },
        contentAlignment = Alignment.Center,
    ) {
        SpaceTile(space.name, space.avatar, open = false)
    }
}

@Composable
private fun IconTile(icon: Icon, label: String, open: Boolean, onClick: () -> Unit) {
    Box(
        Modifier
            .fillMaxWidth()
            .height(ItemHeight)
            .combinedClickable(role = Role.Button, onClick = onClick)
            .clearAndSetSemantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        Tile(icon, open, bright = false)
    }
}

@Composable
private fun Tile(icon: Icon, open: Boolean, bright: Boolean) {
    Box(
        Modifier
            .size(Sizes.AvatarRail)
            .clip(if (open) Shapes.Small else CircleShape)
            .background(if (open) Palette.Selected else Palette.Field),
        contentAlignment = Alignment.Center,
    ) {
        Glyph(icon, color = if (bright) Palette.TextBright else Palette.TextSecondary)
    }
}
