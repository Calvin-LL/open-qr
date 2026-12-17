package sh.calvin.openqr

import android.graphics.Bitmap
import android.os.Build

/** The pixels as 4 bytes each, red, green, blue, then alpha, not premultiplied, in packed rows. */
internal fun Bitmap.toRgba(): ByteArray {
    // The pixels of a hardware bitmap live on the GPU, where they cannot be read
    val isHardware =
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && config == Bitmap.Config.HARDWARE
    val readable =
        if (isHardware) {
            requireNotNull(copy(Bitmap.Config.ARGB_8888, false)) { "The bitmap cannot be read" }
        } else {
            this
        }
    val argb = IntArray(width * height)
    readable.getPixels(argb, 0, width, 0, 0, width, height)
    if (readable !== this) readable.recycle()

    val rgba = ByteArray(argb.size * 4)
    var offset = 0
    for (pixel in argb) {
        rgba[offset++] = (pixel shr 16).toByte()
        rgba[offset++] = (pixel shr 8).toByte()
        rgba[offset++] = pixel.toByte()
        rgba[offset++] = (pixel ushr 24).toByte()
    }
    return rgba
}
