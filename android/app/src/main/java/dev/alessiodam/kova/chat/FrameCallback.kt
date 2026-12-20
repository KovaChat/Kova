package dev.alessiodam.kova.chat

import android.graphics.drawable.Drawable
import android.os.Handler
import android.os.Looper

class FrameCallback(private val onFrame: () -> Unit) : Drawable.Callback {
    private val handler = Handler(Looper.getMainLooper())

    override fun invalidateDrawable(who: Drawable) = onFrame()

    override fun scheduleDrawable(who: Drawable, what: Runnable, at: Long) {
        handler.postAtTime(what, at)
    }

    override fun unscheduleDrawable(who: Drawable, what: Runnable) {
        handler.removeCallbacks(what)
    }
}
