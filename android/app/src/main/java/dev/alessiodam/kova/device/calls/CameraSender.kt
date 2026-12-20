package dev.alessiodam.kova.device.calls

import android.content.Context
import android.util.Size
import dev.alessiodam.kova.device.Native

class CameraSender(context: Context, failed: () -> Unit) {
    private var packed = ByteArray(0)
    private val camera = Camera(context, { image, degrees ->
        val needed = packedSize(image.width, image.height)
        if (packed.size != needed) packed = ByteArray(needed)
        pack(image, packed)
        Native.cameraFrame(packed, image.width, image.height, degrees)
    }, failed)

    fun start(front: Boolean, size: Size) = camera.start(front, size)

    fun stop() = camera.stop()
}
