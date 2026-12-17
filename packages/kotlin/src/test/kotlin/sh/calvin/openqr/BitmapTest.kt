package sh.calvin.openqr

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Color
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], manifest = Config.NONE)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class BitmapTest {
    private val scanner = Scanner()

    private fun bitmap(qrCode: QrCode): Bitmap {
        val png = qrCode.png(400)
        return BitmapFactory.decodeByteArray(png, 0, png.size)
    }

    @Test
    fun bitmapsOfEveryConfigurationScan() {
        val bitmap = bitmap(QrCode("hello bitmap"))
        for (config in listOf(Bitmap.Config.ARGB_8888, Bitmap.Config.RGB_565, Bitmap.Config.RGBA_F16)) {
            val copy = bitmap.copy(config, false)
            assertEquals("hello bitmap", scanner.scan(copy).single().text)
        }
        val fast = scanner.scan(bitmap, ScanOptions { effort = Effort.LOW })
        assertEquals("hello bitmap", fast.single().text)
    }

    @Test
    fun pixelsKeepTheirChannelsAndAlpha() {
        val bitmap = Bitmap.createBitmap(2, 1, Bitmap.Config.ARGB_8888)
        bitmap.setPixel(0, 0, Color.argb(255, 10, 20, 30))
        bitmap.setPixel(1, 0, Color.TRANSPARENT)
        assertEquals(listOf(10, 20, 30, 255, 0, 0, 0, 0), bitmap.toRgba().map { it.toInt() and 0xff })
    }

    @Test
    fun aBitmapGoesInTheMiddleOfACode() {
        val logo = Bitmap.createBitmap(40, 40, Bitmap.Config.ARGB_8888)
        logo.eraseColor(Color.BLUE)
        val qrCode =
            QrCode("https://example.com/menu") {
                minErrorCorrectionLevel = ErrorCorrectionLevel.HIGH
                autoCapitalizeDomain = false
                image = CenterImage.fromBitmap(logo)
            }
        assertTrue(qrCode.svg.contains("data:image/png;base64,"))
        val drawn = bitmap(qrCode)
        assertEquals(Color.BLUE, drawn.getPixel(200, 200))
        assertEquals("https://example.com/menu", scanner.scan(drawn).single().text)
    }
}
