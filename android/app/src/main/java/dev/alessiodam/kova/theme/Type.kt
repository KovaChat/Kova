package dev.alessiodam.kova.theme

import android.content.res.AssetManager
import androidx.compose.runtime.Immutable
import androidx.compose.ui.text.PlatformTextStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp

private const val TABULAR_FIGURES = "tnum"

@Immutable
class Type(assets: AssetManager) {
    val plain = FontFamily(
        Font("IBMPlexSans-Regular.ttf", assets, FontWeight.Normal),
        Font("IBMPlexSans-Italic.ttf", assets, FontWeight.Normal, FontStyle.Italic),
        Font("IBMPlexSans-Medium.ttf", assets, FontWeight.Medium),
        Font("IBMPlexSans-SemiBold.ttf", assets, FontWeight.SemiBold),
    )
    val mono = FontFamily(Font("IBMPlexMono-Regular.ttf", assets))
    val icons = FontFamily(Font("KovaIcons.ttf", assets))

    val body = TextStyle(
        color = Palette.Text,
        fontFamily = plain,
        fontSize = 16.sp,
        lineHeight = 1.4.em,
        lineHeightStyle = LineHeightStyle(
            LineHeightStyle.Alignment.Center,
            LineHeightStyle.Trim.None,
        ),
        platformStyle = PlatformTextStyle(includeFontPadding = false),
    )
    val label = body.copy(fontSize = 14.sp, color = Palette.TextSecondary)
    val heading = label.copy(fontWeight = FontWeight.SemiBold)
    val small = body.copy(
        fontSize = 12.sp,
        color = Palette.Muted,
        fontFeatureSettings = TABULAR_FIGURES,
    )
    val strong = body.copy(fontWeight = FontWeight.SemiBold, color = Palette.TextBright)
    val title = strong.copy(fontSize = 17.sp)
    val page = strong.copy(fontSize = 24.sp, lineHeight = 1.25.em)
    val link = label.copy(
        color = Palette.Text,
        textDecoration = TextDecoration.Underline,
    )
    val code = body.copy(fontFamily = mono, fontSize = 14.sp)
}
