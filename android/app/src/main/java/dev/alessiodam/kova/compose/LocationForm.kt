package dev.alessiodam.kova.compose

import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import dev.alessiodam.kova.chat.trimmed
import dev.alessiodam.kova.core.MapPlace
import dev.alessiodam.kova.ui.Field
import dev.alessiodam.kova.ui.Keyboards
import dev.alessiodam.kova.ui.SheetForm

private const val INVALID =
    "That is not a place. Paste a map link, or coordinates like 52.5163, 13.3777."
private const val MAX_LATITUDE = 90.0
private const val MAX_LONGITUDE = 180.0
private val Number = Regex("""^\s*([-+]?\d*\.?\d+)""")

@Composable
fun LocationForm(
    onShare: (MapPlace, String) -> Unit,
    onClosed: () -> Unit,
    back: (() -> Unit)?,
) {
    val source = rememberTextFieldState()
    val name = rememberTextFieldState()
    var error by remember { mutableStateOf<String?>(null) }
    SheetForm(
        "Share a location",
        "Share",
        { sheet ->
            val place = parsePlace(source.trimmed())
            if (place == null) {
                error = INVALID
            } else {
                val text = name.trimmed().ifEmpty { "${place.latitude}, ${place.longitude}" }
                sheet.close { onShare(place, text) }
            }
        },
        onClosed,
        hint = "Kova never reads where you are. Copy a link from any map.",
        error = error,
        back = back,
    ) {
        Field(source, "Map link or coordinates", keyboard = Keyboards.Url)
        Field(name, "Name, if you want to give one")
    }
}

fun parsePlace(source: String): MapPlace? {
    fun after(mark: String) = source.substringAfter(mark, "").ifEmpty { null }
    val latitude = after("mlat=")
    val longitude = after("mlon=")
    val map = after("#map=")
    val (north, east) = when {
        latitude != null && longitude != null -> latitude to longitude
        map != null -> map.split('/').let { parts ->
            (parts.getOrNull(1) ?: return null) to (parts.getOrNull(2) ?: return null)
        }
        else -> {
            val text = after("geo:") ?: after("/@") ?: source
            text.substringBefore(',') to text.substringAfter(',', "")
        }
    }
    val place = MapPlace(number(north) ?: return null, number(east) ?: return null)
    return place.takeIf {
        it.latitude in -MAX_LATITUDE..MAX_LATITUDE && it.longitude in -MAX_LONGITUDE..MAX_LONGITUDE
    }
}

private fun number(text: String) = Number.find(text)?.groupValues?.get(1)?.toDoubleOrNull()
