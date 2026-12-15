package sh.calvin.oqr

import java.io.ByteArrayInputStream
import javax.imageio.ImageIO
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

private class Rgba(val pixels: ByteArray, val width: Int, val height: Int)

/** Decodes a PNG into packed RGBA pixels. */
private fun rgba(png: ByteArray): Rgba {
    val image = ImageIO.read(ByteArrayInputStream(png))
    val pixels = ByteArray(image.width * image.height * 4)
    for (y in 0 until image.height) {
        for (x in 0 until image.width) {
            val argb = image.getRGB(x, y)
            val offset = (y * image.width + x) * 4
            pixels[offset] = (argb shr 16).toByte()
            pixels[offset + 1] = (argb shr 8).toByte()
            pixels[offset + 2] = argb.toByte()
            pixels[offset + 3] = (argb ushr 24).toByte()
        }
    }
    return Rgba(pixels, image.width, image.height)
}

class RoundTripTest {
    @Test
    fun defaults() {
        QrCode("hi").use { qrCode ->
            assertTrue(qrCode.svg().startsWith("<svg"))
            assertEquals(1.toUByte(), qrCode.version())
            assertEquals(21.toUByte(), qrCode.moduleCount())
            assertTrue(qrCode.maskPattern() < 8u)
        }
    }

    @Test
    fun textRoundTripsThroughRgba() {
        val qrCode = QrCode("hello from kotlin")
        val image = rgba(qrCode.png(400u))
        assertEquals(400, image.width)

        val codes = Scanner().scanRgba(image.pixels, image.width.toUInt(), image.height.toUInt())
        assertEquals(1, codes.size)
        val code = codes[0]
        assertEquals("hello from kotlin", code.text)
        assertArrayEquals("hello from kotlin".toByteArray(), code.bytes)
        assertEquals(4, code.corners.size)
        assertEquals(qrCode.version(), code.version)
        assertEquals(qrCode.maskPattern(), code.mask)
        assertEquals(qrCode.errorCorrectionLevel(), code.errorCorrectionLevel)
        assertNull(code.structuredAppend)
    }

    @Test
    fun options() {
        val qrCode =
            QrCode(
                "https://example.com/menu",
                QrOptions(
                    errorCorrectionLevel = ErrorCorrectionLevel.HIGH,
                    autoUpgradeErrorCorrectionLevel = false,
                    minVersion = 5u,
                    maskPattern = 3u,
                    autoCapitalizeDomain = false,
                    style = Style.ROUNDED,
                    backgroundPadding = 4f,
                ),
            )
        assertEquals(5.toUByte(), qrCode.version())
        assertEquals(ErrorCorrectionLevel.HIGH, qrCode.errorCorrectionLevel())
        assertEquals(3.toUByte(), qrCode.maskPattern())

        val image = rgba(qrCode.png(600u))
        val scanner = Scanner()
        val codes = scanner.scanRgba(image.pixels, image.width.toUInt(), image.height.toUInt())
        assertEquals("https://example.com/menu", codes[0].text)
        for (effort in listOf(Effort.LOW, Effort.MEDIUM, Effort.HIGH)) {
            val found =
                scanner.scanRgba(
                    image.pixels,
                    image.width.toUInt(),
                    image.height.toUInt(),
                    ScanOptions(effort = effort),
                )
            assertEquals("https://example.com/menu", found[0].text)
        }
    }

    @Test
    fun bytesRoundTripThroughStridedGray() {
        val message = byteArrayOf(0x00, 0xff.toByte(), 0x80.toByte(), 0x7f)
        val image = rgba(QrCode.fromBytes(message).png(300u))
        val rowStride = image.width + 20
        val gray = ByteArray(rowStride * image.height)
        for (y in 0 until image.height) {
            for (x in 0 until image.width) {
                gray[y * rowStride + x] = image.pixels[(y * image.width + x) * 4]
            }
        }

        val codes =
            Scanner().scanGray(gray, image.width.toUInt(), image.height.toUInt(), rowStride.toUInt())
        assertArrayEquals(message, codes[0].bytes)
    }

    @Test
    fun jsonInput() {
        val qrCode =
            QrCode.fromJson(
                """{"data": {"text": "hello"}, "encoding": {"errorCorrectionLevel": "high"}}"""
            )
        assertEquals(ErrorCorrectionLevel.HIGH, qrCode.errorCorrectionLevel())
    }

    @Test
    fun sequenceRoundTrips() {
        val message =
            "A message long enough to be worth splitting over several QR codes. ".repeat(4)
        val sequence = QrCodeSequence(message, 3u)
        val symbols = sequence.symbols()
        assertEquals(3, symbols.size)

        val scanner = Scanner()
        val text = StringBuilder()
        symbols.forEachIndexed { index, symbol ->
            assertEquals(symbols[0].version(), symbol.version())
            val image = rgba(symbol.png(500u))
            val code =
                scanner.scanRgba(image.pixels, image.width.toUInt(), image.height.toUInt())[0]
            assertEquals(
                StructuredAppend(index.toUByte(), 3u, sequence.parity()),
                code.structuredAppend,
            )
            text.append(code.text)
        }
        assertEquals(message, text.toString())

        assertEquals(2, QrCodeSequence.fromBytes(ByteArray(40), 2u).symbols().size)
        val fromJson = QrCodeSequence.fromJson("""{"data": {"text": "hello there"}}""", 2u)
        assertEquals(2, fromJson.symbols().size)
        assertThrows(OqrException.InvalidArgument::class.java) { QrCodeSequence("hello", 17u) }
        assertThrows(OqrException.Generate::class.java) { QrCodeSequence("hello", 6u) }
    }

    @Test
    fun generatedMetadata() {
        val qrCode = QrCode("0123456789012345 hello")
        val segments = qrCode.segments()
        assertEquals(
            listOf(EncodedSegmentMode.NUMERIC, EncodedSegmentMode.BYTE),
            segments.map { it.mode },
        )
        assertEquals("0123456789012345", segments[0].text)
        assertEquals(68.toUShort(), segments[0].bitCount)
        assertEquals(qrCode.moduleCount().toFloat() + 3f, qrCode.svgSize())

        val png = rgba(squarePng("hello", 3u))
        assertEquals((21 + 8) * 3, png.width)
        assertThrows(OqrException.InvalidArgument::class.java) { squarePng("hello", 0u) }
    }

    @Test
    fun scanMetadata() {
        val qrCode =
            QrCode.fromJson(
                """{"data": {"segments": [{"numeric": "0109506000134352"}, {"text": "hello"}]}, "fnc1": "gs1", "style": {"base": "square"}}"""
            )
        val image = rgba(qrCode.png(400u))
        val code = Scanner().scanRgba(image.pixels, image.width.toUInt(), image.height.toUInt())[0]
        assertEquals(Fnc1.Gs1, code.fnc1)
        assertEquals(
            listOf(SegmentMode.FNC1_FIRST_POSITION, SegmentMode.NUMERIC, SegmentMode.BYTE),
            code.segments.map { it.mode },
        )
        assertEquals("0109506000134352", code.segments[1].text)
        assertEquals(code.segments[0].endBit, code.segments[1].startBit)

        val modules = code.modules
        val last = (modules.dimension() - 1u).toUByte()
        assertEquals(qrCode.moduleCount(), modules.dimension())
        assertTrue(modules.isDark(0u, 0u))
        assertTrue(!modules.isDark(1u, 1u))
        assertEquals(ModuleRole.Finder, modules.role(0u, 0u))
        assertEquals(ModuleRole.Segment(0u), modules.role(last, last))
        assertThrows(OqrException.InvalidArgument::class.java) {
            modules.isDark(modules.dimension(), 0u)
        }
    }

    @Test
    fun centerImage() {
        val logoSvg =
            """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40"><rect width="40" height="40" fill="#1d4ed8"/></svg>"""
        val logo = CenterImage.fromSvg(logoSvg, ByteArray(1600) { 255.toByte() }, 40u, 40u)
        val text = "https://example.com/a-menu-with-a-logo-in-the-middle"
        val qrCode =
            QrCode(
                text,
                QrOptions(
                    errorCorrectionLevel = ErrorCorrectionLevel.HIGH,
                    autoCapitalizeDomain = false,
                    image = logo,
                ),
            )
        assertTrue(qrCode.svg().contains("1d4ed8"))
        val image = rgba(qrCode.png(600u))
        val codes = Scanner().scanRgba(image.pixels, image.width.toUInt(), image.height.toUInt())
        assertEquals(text, codes[0].text)

        val inputJson =
            """{"data": {"text": "$text"}, "encoding": {"errorCorrectionLevel": "high"}}"""
        val fromJson = QrCode.fromJson(inputJson, logo)
        assertTrue(fromJson.svg().contains("1d4ed8"))
        val fraction = probeImageSize(inputJson, fromJson.version(), logo)
        assertTrue(fraction > 0f && fraction <= 1f)

        val linked = CenterImage.fromUrl("https://example.com/logo.png", 40u, 40u)
        val withLink =
            QrCode(text, QrOptions(errorCorrectionLevel = ErrorCorrectionLevel.HIGH, image = linked))
        assertTrue(withLink.svg().contains("https://example.com/logo.png"))
        assertThrows(OqrException.InvalidArgument::class.java) {
            CenterImage.fromSvg(logoSvg, ByteArray(10), 40u, 40u)
        }
    }

    @Test
    fun errors() {
        assertThrows(OqrException.InvalidArgument::class.java) {
            QrCode("hi", QrOptions(minVersion = 41u))
        }
        assertThrows(OqrException.Generate::class.java) { QrCode.fromBytes(ByteArray(3000)) }
        assertThrows(OqrException.InvalidArgument::class.java) {
            Scanner().scanGray(ByteArray(99), 10u, 10u, 10u)
        }
    }
}
