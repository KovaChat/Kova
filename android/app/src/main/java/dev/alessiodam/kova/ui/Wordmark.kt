package dev.alessiodam.kova.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.offset
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.R

private val Inset = 10.dp

@Composable
fun Wordmark(modifier: Modifier = Modifier) {
    Image(painterResource(R.drawable.wordmark), contentDescription = "Kova", Modifier.offset(x = -Inset).then(modifier))
}
