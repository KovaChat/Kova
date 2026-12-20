package dev.alessiodam.kova.picker

import android.graphics.Paint
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.alessiodam.kova.core.ClientInterface
import dev.alessiodam.kova.core.Emoji
import dev.alessiodam.kova.core.EmojiCategory
import dev.alessiodam.kova.core.EmojiCommand
import dev.alessiodam.kova.core.EmojiEvent
import dev.alessiodam.kova.core.EmojiSettings
import dev.alessiodam.kova.core.RoomPacks
import dev.alessiodam.kova.core.Sticker
import dev.alessiodam.kova.core.categoryEmoji
import dev.alessiodam.kova.state.Pictures
import java.util.concurrent.ConcurrentHashMap
import kotlinx.coroutines.CoroutineScope

private val NoSettings = EmojiSettings(emptyList(), emptyList(), emptyList(), 0u)

@Stable
class EmojiModel(private val client: ClientInterface, scope: CoroutineScope) {
    var settings by mutableStateOf(NoSettings)
        private set
    var packs by mutableStateOf<RoomPacks?>(null)
        private set
    val images = Pictures(scope) { media, _ -> client.emoji(EmojiCommand.LoadImage(media)) }
    private var roomId: String? = null
    private var requested = false

    fun setRoom(id: String?) {
        if (id != roomId) {
            roomId = id
            packs = null
            requested = false
        }
    }

    fun ensurePacks() {
        roomId?.takeIf { !requested }?.let {
            requested = true
            client.emoji(EmojiCommand.LoadPacks(it))
        }
    }

    fun handle(event: EmojiEvent) {
        when (event) {
            is EmojiEvent.Settings -> settings = event.value
            is EmojiEvent.Packs -> if (event.roomId == roomId) packs = event.packs
            EmojiEvent.PacksChanged -> if (requested) {
                requested = false
                ensurePacks()
            }
            is EmojiEvent.Image -> images.finished(event.key, false, event.bytes)
            else -> Unit
        }
    }

    fun used(emoji: Emoji) = client.emoji(EmojiCommand.Used(emoji))

    fun setFavorite(emoji: Emoji, on: Boolean) =
        client.emoji(EmojiCommand.SetFavorite(emoji, on))

    fun setTone(tone: UByte) = client.emoji(EmojiCommand.SetSkinTone(tone))

    fun isFavorite(emoji: Emoji) = settings.favorites.any { it.key == emoji.key }

    fun sticker(key: String): Sticker? =
        packs?.stickers?.firstNotNullOfOrNull { pack ->
            pack.stickers.firstOrNull { it.emoji.key == key }
        }
}

data class EmojiSection(val title: String, val emoji: List<Emoji>, val category: EmojiCategory?)

fun emojiSections(
    settings: EmojiSettings,
    packs: RoomPacks?,
): List<EmojiSection> = buildList {
    add(EmojiSection("Favorites", settings.favorites, null))
    add(EmojiSection("Recently used", settings.recent, null))
    packs?.packs?.forEach { add(EmojiSection(it.name ?: "Your emoji", it.emoji, null)) }
    EmojiCategory.entries.forEach {
        add(EmojiSection(titleOf(it), categoryEmoji(it, settings.skinTone), it))
    }
}.map(::drawable).filter { it.emoji.isNotEmpty() }

private val glyphs = Paint()
private val drawn = ConcurrentHashMap<String, Boolean>()

private fun isDrawn(emoji: String) = drawn.getOrPut(emoji) { glyphs.hasGlyph(emoji) }

fun drawable(section: EmojiSection): EmojiSection {
    val known = section.emoji.filter { it.media != null || isDrawn(it.key) }
    return if (known.size == section.emoji.size) section else section.copy(emoji = known)
}

fun titleOf(category: EmojiCategory) = when (category) {
    EmojiCategory.SMILEYS -> "Smileys and emotion"
    EmojiCategory.PEOPLE -> "People and body"
    EmojiCategory.NATURE -> "Animals and nature"
    EmojiCategory.FOOD -> "Food and drink"
    EmojiCategory.TRAVEL -> "Travel and places"
    EmojiCategory.ACTIVITIES -> "Activities"
    EmojiCategory.OBJECTS -> "Objects"
    EmojiCategory.SYMBOLS -> "Symbols"
    EmojiCategory.FLAGS -> "Flags"
}

fun insertedText(emoji: Emoji) =
    if (emoji.media != null && emoji.shortcode != null) ":${emoji.shortcode}: " else emoji.key
