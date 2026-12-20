package dev.alessiodam.kova.device.media

import org.junit.Assert.assertEquals
import org.junit.Test

class FilesTest {
    @Test
    fun `names from others can not leave the folder`() {
        assertEquals("_.._etc_passwd", safeName("../../etc/passwd"))
        assertEquals("photo.jpg", safeName(" photo.jpg "))
        assertEquals("file", safeName(".."))
        assertEquals("a_b.txt", safeName("a\nb.txt"))
    }
}
