package dev.alessiodam.kova.compose

import dev.alessiodam.kova.core.MapPlace
import org.junit.Assert.assertEquals
import org.junit.Test

class LocationTest {
    @Test
    fun mapLinksAndCoordinatesAreRead() {
        val gate = MapPlace(52.5163, 13.3777)
        listOf(
            "52.5163, 13.3777",
            "geo:52.5163,13.3777;u=35",
            "https://www.openstreetmap.org/?mlat=52.5163&mlon=13.3777#map=16/1/2",
            "https://www.openstreetmap.org/#map=16/52.5163/13.3777",
            "https://maps.example.org/maps/@52.5163,13.3777,17z",
        ).forEach { assertEquals(it, gate, parsePlace(it)) }
        assertEquals(null, parsePlace("nowhere"))
        assertEquals(null, parsePlace("91, 10"))
    }
}
