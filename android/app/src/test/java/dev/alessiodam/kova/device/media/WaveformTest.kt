package dev.alessiodam.kova.device.media

import org.junit.Assert.assertEquals
import org.junit.Test

class WaveformTest {
    @Test
    fun `keeps the peak of each bucket and makes the loudest one full`() {
        assertEquals(listOf(0.5f, 1f), waveform(listOf(0.1f, 0.2f, 0.4f, 0.2f), 2))
        assertEquals(listOf(1f, 0.5f), waveform(listOf(0.2f, 0.1f), 8))
        assertEquals(emptyList<Float>(), waveform(emptyList(), 8))
        assertEquals(listOf(0f), waveform(listOf(0f), 8))
    }
}
