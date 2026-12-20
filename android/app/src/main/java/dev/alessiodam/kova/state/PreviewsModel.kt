package dev.alessiodam.kova.state

import android.graphics.drawable.Drawable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.staticCompositionLocalOf
import dev.alessiodam.kova.core.ClientInterface
import dev.alessiodam.kova.core.Embed
import dev.alessiodam.kova.core.Gif
import dev.alessiodam.kova.core.GifCommand
import dev.alessiodam.kova.core.LinkPreview
import dev.alessiodam.kova.core.MediaRef
import dev.alessiodam.kova.core.PreviewLink
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private const val MAX_KEPT = 256
private const val IMAGE_WIDTH = 1080

val LocalPreviews = staticCompositionLocalOf<PreviewsModel?> { null }

class Preview(
    val url: String,
    val site: String?,
    val title: String?,
    val description: String?,
    val picture: Drawable?,
    val media: MediaRef?,
    val width: UInt?,
    val height: UInt?,
    val gif: Gif?,
)

@Stable
class PreviewsModel(
    private val client: ClientInterface,
    private val scope: CoroutineScope,
    private val preferences: Preferences,
    private val roomIsEncrypted: () -> Boolean,
) {
    private val ready = mutableStateMapOf<PreviewLink, Preview>()
    private val asked = HashSet<PreviewLink>()

    fun get(link: PreviewLink): Preview? = if (preferences.now.linkPreviews) ready[link] else null

    fun load(link: PreviewLink) {
        if (!preferences.now.linkPreviews || link in asked) {
            return
        }
        if (asked.size > MAX_KEPT) {
            asked.clear()
            ready.clear()
        }
        asked.add(link)
        client.gifs(GifCommand.LoadEmbed(link))
    }

    fun embedLoaded(link: PreviewLink, embed: Embed?) {
        if (embed == null) {
            if (!roomIsEncrypted() || preferences.now.encryptedLinkPreviews) {
                client.previewLink(link)
            }
            return
        }
        scope.launch {
            val picture = withContext(Dispatchers.Default) {
                embed.image?.let { decode(it, IMAGE_WIDTH) }
            }
            val source = embed.imageUrl
            ready[link] = Preview(
                embed.url,
                embed.site,
                embed.title,
                embed.description,
                picture,
                null,
                embed.width.takeIf { it > 0u },
                embed.height.takeIf { it > 0u },
                if (embed.mediaOnly && picture != null && source != null) {
                    Gif(embed.url, source, embed.width, embed.height, null, false, null)
                } else {
                    null
                },
            )
        }
    }

    fun linkPreviewed(link: PreviewLink, preview: LinkPreview?) {
        if (preview != null && (preview.title != null || preview.image != null)) {
            ready[link] = Preview(
                link.url,
                preview.site,
                preview.title,
                preview.description,
                null,
                preview.image,
                preview.width,
                preview.height,
                null,
            )
        }
    }
}
