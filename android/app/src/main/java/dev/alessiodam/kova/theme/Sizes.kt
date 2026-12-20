package dev.alessiodam.kova.theme

import androidx.compose.foundation.shape.CornerSize
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp

private val PanelRadius = 14.dp
private val SheetRadius = 20.dp
private const val AVATAR_SHARE = 0.25f

private object AvatarCorner : CornerSize {
    override fun toPx(shapeSize: Size, density: Density): Float =
        minOf(shapeSize.minDimension * AVATAR_SHARE, with(density) { PanelRadius.toPx() })
}

object Sizes {
    val Line = 1.dp
    val Gap = 8.dp
    val Padding = 16.dp
    val Row = 48.dp
    val FieldPadding = 12.dp
    val Header = 56.dp
    val Rail = 64.dp
    val AvatarTimeline = 36.dp
    val AvatarList = 28.dp
    val AvatarSmall = 20.dp
    val AvatarRail = 44.dp
    val AvatarCard = 72.dp
    val Icon = 22.dp
    val PageWidth = 600.dp
    val SidePane = 360.dp
}

object Shapes {
    val Small = RoundedCornerShape(8.dp)
    val Panel = RoundedCornerShape(PanelRadius)
    val Sheet = RoundedCornerShape(topStart = SheetRadius, topEnd = SheetRadius)
    val Bubble = RoundedCornerShape(PanelRadius, PanelRadius, PanelRadius, 4.dp)
    val Avatar = RoundedCornerShape(AvatarCorner)
}
