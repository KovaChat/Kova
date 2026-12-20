package dev.alessiodam.kova.device

import android.content.Context
import android.system.Os
import java.io.File

private const val CERTIFICATES = "/apex/com.android.conscrypt/cacerts"
private const val OLD_CERTIFICATES = "/system/etc/security/cacerts"

object Native {
    fun start(context: Context): Boolean {
        val folder = if (File(CERTIFICATES).isDirectory) CERTIFICATES else OLD_CERTIFICATES
        Os.setenv("SSL_CERT_DIR", folder, true)
        System.loadLibrary("kova")
        return startCertificates(context) && startCalls(context)
    }

    private external fun startCalls(context: Context): Boolean

    private external fun startCertificates(context: Context): Boolean

    external fun cameraFrame(nv12: ByteArray, width: Int, height: Int, degrees: Int)

    external fun screenFrame(rgba: ByteArray, width: Int, height: Int)

    external fun picture(feedId: String, target: ByteArray): Boolean
}
