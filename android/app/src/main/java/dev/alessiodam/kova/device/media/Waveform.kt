package dev.alessiodam.kova.device.media

const val WAVEFORM_POINTS = 64

fun waveform(levels: List<Float>, points: Int = WAVEFORM_POINTS): List<Float> {
    val count = minOf(points, levels.size)
    val buckets = List(count) { bucket ->
        val start = bucket * levels.size / count
        val end = maxOf((bucket + 1) * levels.size / count, start + 1)
        levels.subList(start, end).max()
    }
    val loudest = buckets.maxOrNull() ?: return emptyList()
    return if (loudest <= 0) buckets else buckets.map { it / loudest }
}
