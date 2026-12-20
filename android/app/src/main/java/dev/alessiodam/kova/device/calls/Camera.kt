package dev.alessiodam.kova.device.calls

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.ImageFormat
import android.hardware.camera2.CameraCaptureSession
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraDevice
import android.hardware.camera2.CameraManager
import android.hardware.camera2.CaptureRequest
import android.hardware.camera2.params.OutputConfiguration
import android.hardware.camera2.params.SessionConfiguration
import android.hardware.display.DisplayManager
import android.media.Image
import android.media.ImageReader
import android.os.Handler
import android.os.HandlerThread
import android.util.Range
import android.util.Size
import android.view.Display
import android.view.Surface

private const val WAITING_IMAGES = 2
private const val FRAME_RATE = 30

class Camera(
    context: Context,
    private val received: (image: Image, degrees: Int) -> Unit,
    private val failed: () -> Unit,
) {
    private val manager = context.getSystemService(CameraManager::class.java)
    private val displays = context.getSystemService(DisplayManager::class.java)
    private var thread: HandlerThread? = null
    private var device: CameraDevice? = null
    private var reader: ImageReader? = null

    @SuppressLint("MissingPermission")
    fun start(front: Boolean, size: Size, preview: Surface? = null) {
        stop()
        val facing = if (front) {
            CameraCharacteristics.LENS_FACING_FRONT
        } else {
            CameraCharacteristics.LENS_FACING_BACK
        }
        val id = manager.cameraIdList.sortedByDescending { facing(it) == facing }.firstOrNull()
            ?: return failed()
        val characteristics = manager.getCameraCharacteristics(id)
        val thread = HandlerThread("camera").also { it.start() }
        val handler = Handler(thread.looper)
        val chosen = closest(characteristics, size)
        val reader = ImageReader.newInstance(
            chosen.width,
            chosen.height,
            ImageFormat.YUV_420_888,
            WAITING_IMAGES,
        )
        this.thread = thread
        this.reader = reader
        reader.setOnImageAvailableListener({ ready ->
            ready.acquireLatestImage()?.use { received(it, upright(characteristics)) }
        }, handler)
        try {
            manager.openCamera(id, Opened(listOfNotNull(reader.surface, preview), handler, characteristics), handler)
        } catch (_: Exception) {
            stop()
            failed()
        }
    }

    fun stop() {
        device?.close()
        device = null
        thread?.quitSafely()
        thread?.join()
        thread = null
        reader?.close()
        reader = null
    }

    private fun facing(id: String): Int? =
        manager.getCameraCharacteristics(id).get(CameraCharacteristics.LENS_FACING)

    private fun upright(characteristics: CameraCharacteristics): Int {
        val sensor = characteristics.get(CameraCharacteristics.SENSOR_ORIENTATION) ?: 0
        val turned = when (displays.getDisplay(Display.DEFAULT_DISPLAY).rotation) {
            Surface.ROTATION_90 -> 90
            Surface.ROTATION_180 -> 180
            Surface.ROTATION_270 -> 270
            else -> 0
        }
        val front = characteristics.get(CameraCharacteristics.LENS_FACING) ==
            CameraCharacteristics.LENS_FACING_FRONT
        return if (front) (sensor + turned) % 360 else (sensor - turned + 360) % 360
    }

    private inner class Opened(
        private val surfaces: List<Surface>,
        private val handler: Handler,
        private val characteristics: CameraCharacteristics,
    ) : CameraDevice.StateCallback() {
        override fun onOpened(camera: CameraDevice) {
            device = camera
            val request = camera.createCaptureRequest(CameraDevice.TEMPLATE_RECORD).apply {
                surfaces.forEach(::addTarget)
                steadyRate(characteristics)?.let {
                    set(CaptureRequest.CONTROL_AE_TARGET_FPS_RANGE, it)
                }
            }
            val started = object : CameraCaptureSession.StateCallback() {
                override fun onConfigured(session: CameraCaptureSession) {
                    try {
                        session.setRepeatingRequest(request.build(), null, handler)
                    } catch (_: IllegalStateException) {
                        camera.close()
                    }
                }

                override fun onConfigureFailed(session: CameraCaptureSession) = failed()
            }
            camera.createCaptureSession(
                SessionConfiguration(
                    SessionConfiguration.SESSION_REGULAR,
                    surfaces.map(::OutputConfiguration),
                    { handler.post(it) },
                    started,
                ),
            )
        }

        override fun onDisconnected(camera: CameraDevice) {
            camera.close()
            failed()
        }

        override fun onError(camera: CameraDevice, error: Int) {
            camera.close()
            failed()
        }
    }
}

private fun closest(characteristics: CameraCharacteristics, wanted: Size): Size {
    val sizes = characteristics.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP)
        ?.getOutputSizes(ImageFormat.YUV_420_888)
        .orEmpty()
    return sizes.minByOrNull {
        kotlin.math.abs(it.width - wanted.width) + kotlin.math.abs(it.height - wanted.height)
    } ?: wanted
}

private fun steadyRate(characteristics: CameraCharacteristics): Range<Int>? =
    characteristics.get(CameraCharacteristics.CONTROL_AE_AVAILABLE_TARGET_FPS_RANGES)
        ?.filter { it.upper == FRAME_RATE }
        ?.minByOrNull { it.lower }
