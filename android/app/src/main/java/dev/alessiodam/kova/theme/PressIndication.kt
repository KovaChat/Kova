package dev.alessiodam.kova.theme

import androidx.compose.foundation.IndicationNodeFactory
import androidx.compose.foundation.interaction.FocusInteraction
import androidx.compose.foundation.interaction.HoverInteraction
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.foundation.interaction.PressInteraction
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.drawscope.ContentDrawScope
import androidx.compose.ui.node.DelegatableNode
import androidx.compose.ui.node.DrawModifierNode
import androidx.compose.ui.node.invalidateDraw
import kotlinx.coroutines.launch

object PressIndication : IndicationNodeFactory {
    override fun create(interactionSource: InteractionSource): DelegatableNode =
        PressNode(interactionSource)

    override fun equals(other: Any?) = other === this

    override fun hashCode() = System.identityHashCode(this)
}

private class PressNode(private val interactions: InteractionSource) :
    Modifier.Node(),
    DrawModifierNode {
    private var active = 0

    override fun onAttach() {
        active = 0
        coroutineScope.launch {
            interactions.interactions.collect { interaction ->
                when (interaction) {
                    is PressInteraction.Press,
                    is HoverInteraction.Enter,
                    is FocusInteraction.Focus -> active++

                    is PressInteraction.Release,
                    is PressInteraction.Cancel,
                    is HoverInteraction.Exit,
                    is FocusInteraction.Unfocus -> active = (active - 1).coerceAtLeast(0)
                }
                invalidateDraw()
            }
        }
    }

    override fun ContentDrawScope.draw() {
        if (active > 0) {
            drawRect(Palette.Selected)
        }
        drawContent()
    }
}
