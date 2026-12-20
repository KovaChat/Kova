package dev.alessiodam.kith.media

import androidx.compose.runtime.Immutable
import dev.alessiodam.kith.core.Image
import dev.alessiodam.kith.core.Video

@Immutable
sealed interface Slide {
    val key: String

    data class Picture(override val key: String, val image: Image) : Slide
    data class Film(override val key: String, val video: Video) : Slide
}

@Immutable
class Caption(val title: String, val detail: String? = null)

class Shown(val slide: Slide, val from: Thumbnail? = null, val caption: Caption? = null)
