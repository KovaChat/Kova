package dev.alessiodam.kova.ui

import androidx.compose.animation.core.animate
import androidx.compose.animation.core.tween
import androidx.compose.foundation.MutatorMutex
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.setValue

private const val AWAY_AFTER = 0.35f
private const val AWAY_VELOCITY = 1000f

@Stable
class Slide(start: Float) {
    var away by mutableFloatStateOf(start)
        private set
    private val mutex = MutatorMutex()
    private var dragging = false

    suspend fun to(target: Float) {
        dragging = false
        mutex.mutate {
            animate(away, target, animationSpec = tween(Motion.SLIDE_MS)) { value, _ ->
                if (!dragging) {
                    away = value
                }
            }
        }
    }

    fun drag(amount: Float) {
        dragging = true
        away = (away + amount).coerceIn(0f, 1f)
    }

    fun pull(position: Float) {
        dragging = true
        away = position
    }

    fun leaves(velocity: Float) = away > AWAY_AFTER || velocity > AWAY_VELOCITY
}
