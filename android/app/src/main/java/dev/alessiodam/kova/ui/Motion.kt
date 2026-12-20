package dev.alessiodam.kova.ui

import android.animation.ValueAnimator
import android.os.Build
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.tween
import androidx.compose.ui.MotionDurationScale
import kotlin.coroutines.CoroutineContext

object Motion {
    const val SLIDE_MS = 190
    const val OPEN_MS = 220
    const val CLOSE_MS = 180
    const val ROW_MS = 160
    const val BAR_MS = 130
    const val ARRIVE_MS = 200
    const val MARKED_MS = 800
    const val MARK_FADE_MS = 600
    const val TILE_MS = 200
    const val RETURN_MS = 180
    const val ARM_MS = 120
    private val Easing = CubicBezierEasing(0.2f, 0.9f, 0.25f, 1f)

    fun quick(millis: Int) = tween<Float>(millis, easing = Easing)
}

class MotionScale(private val wanted: () -> Boolean) : MotionDurationScale {
    override val scaleFactor
        get() = when {
            !wanted() || !ValueAnimator.areAnimatorsEnabled() -> 0f
            Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU -> ValueAnimator.getDurationScale()
            else -> 1f
        }
}

val CoroutineContext.moves get() = this[MotionDurationScale]?.scaleFactor != 0f
