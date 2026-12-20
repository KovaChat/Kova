package dev.alessiodam.kova.device

import android.os.Build

val systemName = "Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT})"
val modelName = "${Build.MANUFACTURER} ${Build.MODEL}"
