package dev.alessiodam.kova.picker

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.alessiodam.kova.core.ClientInterface
import dev.alessiodam.kova.core.Collection
import dev.alessiodam.kova.core.Gif
import dev.alessiodam.kova.core.GifCommand
import dev.alessiodam.kova.core.GifEvent
import dev.alessiodam.kova.core.GifLibrary
import dev.alessiodam.kova.core.ImportAnswer
import dev.alessiodam.kova.core.ImportFailure
import dev.alessiodam.kova.core.ImportReport
import dev.alessiodam.kova.core.KlipyAnswer
import dev.alessiodam.kova.core.KlipyCategory
import dev.alessiodam.kova.core.MediaRef
import dev.alessiodam.kova.members.nextRequestId
import dev.alessiodam.kova.state.Pictures
import dev.alessiodam.kova.ui.Toasts
import kotlinx.coroutines.CoroutineScope

private const val PAGE_SIZE = 50u

enum class GifView(val label: String, val hint: String) {
    Favorites("Favorites", "Search favorites by link or tag"),
    Recent("Recent", "Search recent GIFs by link or tag"),
    Klipy("KLIPY", "Search KLIPY"),
}

@Stable
class GifModel(
    private val client: ClientInterface,
    scope: CoroutineScope,
    private val toasts: Toasts,
) {
    var library by mutableStateOf<GifLibrary?>(null)
        private set
    var found by mutableStateOf(emptyList<Gif>())
        private set
    var loading by mutableStateOf(false)
        private set
    var error by mutableStateOf<String?>(null)
        private set
    var categories by mutableStateOf(emptyList<KlipyCategory>())
        private set
    var suggestions by mutableStateOf(emptyList<String>())
        private set
    val previews = Pictures(scope) { media, _ -> client.gifs(GifCommand.LoadPreview(media.key)) }
    var importing by mutableStateOf<String?>(null)
        private set
    private var added: String? = null
    private var query: String? = null
    private var page = 0u
    private var hasNext = false
    private var request = 0uL
    private var suggestionRequest = 0uL

    fun handle(event: GifEvent) {
        when (event) {
            is GifEvent.Library -> {
                library = event.value
                confirmAdded(event.value)
            }
            is GifEvent.Klipy -> if (event.id == request) pageLoaded(event.page, event.result)
            is GifEvent.Categories -> categories = event.value
            is GifEvent.Suggestions -> if (event.id == suggestionRequest) {
                suggestions = event.suggestions
            }
            is GifEvent.Preview -> previews.finished(event.src, false, event.bytes)
            is GifEvent.ImportProgress ->
                importing = "Importing ${event.done} of ${event.total}."
            is GifEvent.Imported -> when (val answer = event.value) {
                is ImportAnswer.Loaded -> importing = importSummary(answer.value)
                is ImportAnswer.Failed -> {
                    importing = null
                    toasts.error(answer.problem.message)
                }
            }
            is GifEvent.Embed -> Unit
        }
    }

    fun shown(view: GifView, query: String, tag: UShort?): List<Gif> = when (view) {
        GifView.Favorites ->
            library?.filter(Collection.FAVORITES, query, tag, false).orEmpty()
        GifView.Recent -> library?.filter(Collection.RECENT, query, tag, false).orEmpty()
        GifView.Klipy -> found
    }

    fun search(text: String) {
        val wanted = text.trim()
        if (wanted == query) {
            return
        }
        if (categories.isEmpty()) {
            client.gifs(GifCommand.KlipyCategories)
        }
        query = wanted
        suggestions = emptyList()
        fetch(1u)
        if (wanted.isNotEmpty()) {
            suggestionRequest = nextRequestId()
            client.gifs(GifCommand.KlipySuggestions(suggestionRequest, wanted))
        }
    }

    fun loadMore() {
        if (!loading && hasNext && error == null) {
            fetch(page + 1u)
        }
    }

    fun send(gif: Gif, view: GifView, threadId: String?) =
        client.gifs(GifCommand.Send(gif, if (view == GifView.Klipy) query.orEmpty() else "", threadId))

    fun random(tag: String): Gif? {
        val known = library ?: return null
        val index = known.tags().indexOfFirst { it.equals(tag.trim(), ignoreCase = true) }
        if (index < 0 && tag.isNotBlank()) {
            return null
        }
        val wanted = index.takeIf { it >= 0 }?.toUShort()
        return known.filter(Collection.FAVORITES, "", wanted, false).randomOrNull()
    }

    fun command(command: GifCommand) = client.gifs(command)

    fun isFavorite(url: String) = library?.favorite(url) != null

    fun setFavorite(gif: Gif, on: Boolean) = client.gifs(GifCommand.SetFavorite(listOf(gif), on))

    fun toggleFavorite(gif: ChatGif) {
        val known = library?.favorite(gif.url)
        if (known == null) {
            added = gif.url
            client.gifs(gif.add)
        } else {
            setFavorite(known.gif, false)
        }
    }

    private fun confirmAdded(library: GifLibrary) {
        val favorite = added?.let(library::favorite) ?: return
        added = null
        if (favorite.gif.encrypted?.synced == false) {
            toasts.info("Favorite on this phone only. It is gone when you log out.")
        }
    }

    fun load(gif: Gif, width: Int) = previews.load(MediaRef(gif.src, null, false), false, width)

    private fun fetch(wanted: UInt) {
        request = nextRequestId()
        loading = true
        error = null
        client.gifs(GifCommand.Klipy(request, query.orEmpty(), wanted, PAGE_SIZE))
    }

    private fun pageLoaded(loaded: UInt, answer: KlipyAnswer) {
        loading = false
        when (answer) {
            is KlipyAnswer.Loaded -> {
                found = if (loaded == 1u) answer.value.gifs else found + answer.value.gifs
                page = loaded
                hasNext = answer.value.hasNext
            }
            is KlipyAnswer.Failed -> {
                if (loaded == 1u) {
                    found = emptyList()
                }
                hasNext = false
                error = answer.problem.message
            }
        }
    }
}

fun importSummary(report: ImportReport): String {
    val failed = report.failures.sumOf { it.count }
    val reasons = report.failures.joinToString { "${it.count} ${reason(it.failure)}" }
    return listOfNotNull(
        "Imported ${report.imported} GIFs and ${report.tags} tags, " +
            "skipped ${report.skipped} duplicates.",
        if (report.uploaded > 0u) "Uploaded ${report.uploaded} GIFs to your homeserver." else null,
        if (failed > 0u) "$failed failed: $reasons." else null,
    ).joinToString(" ")
}

private fun reason(failure: ImportFailure) = when (failure) {
    ImportFailure.UNREACHABLE -> "could not be reached"
    ImportFailure.NOT_AN_IMAGE -> "were not images"
    ImportFailure.UPLOAD -> "could not be uploaded"
}
