package dev.alessiodam.kova.device.calls

import android.media.Image
import java.nio.ByteBuffer

private const val CHROMA_PIXEL_STRIDE = 2
private const val BYTES_PER_PIXEL = 4

fun packedSize(width: Int, height: Int): Int = width * height * 3 / 2

fun pixelsSize(width: Int, height: Int): Int = width * height * BYTES_PER_PIXEL

fun packPixels(image: Image, target: ByteArray) {
    val plane = image.planes[0]
    copyRows(plane.buffer, plane.rowStride, image.width * BYTES_PER_PIXEL, image.height, target, 0)
}

fun brightness(image: Image): ByteArray {
    val target = ByteArray(image.width * image.height)
    val plane = image.planes[0]
    copyRows(plane.buffer, plane.rowStride, image.width, image.height, target, 0)
    return target
}

fun pack(image: Image, target: ByteArray) {
    val (luma, u, v) = image.planes
    copyRows(luma.buffer, luma.rowStride, image.width, image.height, target, 0)
    val start = image.width * image.height
    val rows = image.height / 2
    if (interleaved(u, v, image.width, rows)) {
        copyRows(u.buffer, u.rowStride, image.width, rows, target, start)
        target[target.lastIndex] = v.buffer[v.buffer.capacity() - 1]
        return
    }
    for (row in 0 until rows) {
        for (column in 0 until image.width / 2) {
            val at = start + row * image.width + column * 2
            target[at] = u.buffer[row * u.rowStride + column * u.pixelStride]
            target[at + 1] = v.buffer[row * v.rowStride + column * v.pixelStride]
        }
    }
}

private fun interleaved(u: Image.Plane, v: Image.Plane, width: Int, rows: Int): Boolean {
    if (u.pixelStride != CHROMA_PIXEL_STRIDE || u.rowStride != v.rowStride) return false
    val middle = rows / 2 * u.rowStride
    return (0 until width - 2 step 2).all { u.buffer[middle + it + 1] == v.buffer[middle + it] }
}

private fun copyRows(
    source: ByteBuffer,
    stride: Int,
    width: Int,
    rows: Int,
    target: ByteArray,
    start: Int,
) {
    for (row in 0 until rows) {
        source.position(row * stride)
        val length = minOf(width, source.remaining())
        source.get(target, start + row * width, length)
    }
    source.position(0)
}
