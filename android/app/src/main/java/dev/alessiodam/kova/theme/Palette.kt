package dev.alessiodam.kova.theme

import androidx.compose.ui.graphics.Color
import dev.alessiodam.kova.core.TokenKind

object Palette {
    val Background = Color(0xff000000)
    val Surface = Color(0xff0a0a0a)
    val Field = Color(0xff121212)
    val Selected = Color(0xff242424)
    val Line = Color(0xff1c1c1c)
    val PopoverLine = Color(0xff2a2a2a)
    val Dim = Color(0xff4d4d4d)
    val Muted = Color(0xff6e6e6e)
    val TextSecondary = Color(0xff9a9a9a)
    val Text = Color(0xffdcdcdc)
    val TextBright = Color(0xffe6e6e6)
    val Accent = Color(0xff5a7aa8)
    val AccentField = Color(0xff1f2a3a)
    val OnAccent = Color(0xff000000)
    val Error = Color(0xffa35d71)
    val Live = Color(0xff6f986c)
    val Idle = Color(0xffa79775)
    val Selection = Color(0x605a7aa8)
    val Scrim = Color(0xb3000000)
    private val Senders = arrayOf(
        Color(0xff5a7aa8),
        Color(0xff797faa),
        Color(0xff63978f),
        Color(0xff6f986c),
        Color(0xffa79775),
        Color(0xffa8785a),
        Color(0xff886fa5),
        Color(0xffa4829b),
    )

    fun code(kind: TokenKind) = when (kind) {
        TokenKind.KEYWORD -> Senders[1]
        TokenKind.TYPE -> Senders[2]
        TokenKind.FUNCTION -> Accent
        TokenKind.NUMBER -> Idle
        TokenKind.COMMENT -> Muted
        TokenKind.STRING, TokenKind.ADDED -> Live
        TokenKind.REMOVED -> Error
    }

    fun sender(userId: String): Color {
        val hash = userId.encodeToByteArray().fold(0u) { hash, byte -> hash * 31u + byte.toUByte() }
        return Senders[(hash % Senders.size.toUInt()).toInt()]
    }
}
