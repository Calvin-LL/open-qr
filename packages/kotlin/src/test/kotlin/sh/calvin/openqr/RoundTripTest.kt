package sh.calvin.openqr

import java.io.ByteArrayInputStream
import java.nio.ByteBuffer
import javax.imageio.ImageIO
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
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
    private val scanner = Scanner()

    private fun scan(qrCode: QrCode, size: Int, options: ScanOptions = ScanOptions()): ScannedCode {
        val image = rgba(qrCode.png(size))
        return scanner.scanRgba(image.pixels, image.width, image.height, options).single()
    }

    @Test
    fun defaults() {
        val qrCode = QrCode("hi")
        assertTrue(qrCode.svg.startsWith("<svg"))
        assertEquals(1, qrCode.version)
        assertEquals(21, qrCode.matrix.size)
        assertTrue(qrCode.maskPattern in 0..7)
        assertTrue(qrCode.toString().startsWith("QrCode(version=1, "))
        assertEquals(512, rgba(qrCode.png()).width)
        assertEquals(QrCode("hi"), qrCode)
        assertEquals(QrCode("hi").hashCode(), qrCode.hashCode())
        assertNotEquals(QrCode("ho"), qrCode)
    }

    @Test
    fun matrix() {
        val qrCode = QrCode("hello from a matrix")
        val matrix = qrCode.matrix
        assertEquals(17 + 4 * qrCode.version, matrix.size)
        // A corner of a finder, and the ring of light modules inside it
        assertTrue(matrix[0, 0])
        assertFalse(matrix[1, 1])
        assertEquals(matrix.size, matrix.rows().size)
        assertTrue(matrix.rows()[0].take(7).all { it })
        assertEquals(matrix, qrCode.matrix)
        assertThrows(IndexOutOfBoundsException::class.java) { matrix[matrix.size, 0] }

        // Drawn at 8 pixels a module with a 4 module quiet zone, it scans
        val scale = 8
        val quiet = 4
        val side = (matrix.size + 2 * quiet) * scale
        val gray = ByteArray(side * side) { 0xff.toByte() }
        for (y in 0 until matrix.size) {
            for (x in 0 until matrix.size) {
                if (!matrix[x, y]) continue
                for (line in 0 until scale) {
                    val start = ((y + quiet) * scale + line) * side + (x + quiet) * scale
                    gray.fill(0, start, start + scale)
                }
            }
        }
        assertEquals("hello from a matrix", scanner.scanGray(gray, side, side).single().text)
    }

    @Test
    fun textRoundTripsThroughRgba() {
        val qrCode = QrCode("hello from kotlin")
        val image = rgba(qrCode.png(400))
        assertEquals(400, image.width)

        val codes = scanner.scanRgba(image.pixels, image.width, image.height)
        assertEquals(1, codes.size)
        val code = codes[0]
        assertEquals("hello from kotlin", code.text)
        assertArrayEquals("hello from kotlin".toByteArray(), code.bytes)
        val (topLeft, topRight, bottomRight) = code.corners
        assertTrue(0 < topLeft.x && topLeft.x < topRight.x && topRight.x < image.width)
        assertTrue(0 < topRight.y && topRight.y < bottomRight.y && bottomRight.y < image.height)
        assertEquals(qrCode.version, code.version)
        assertEquals(qrCode.maskPattern, code.maskPattern)
        assertEquals(qrCode.errorCorrectionLevel, code.errorCorrectionLevel)
        assertNull(code.structuredAppend)
        assertNull(code.fnc1)
        assertNull(code.details)
    }

    @Test
    fun options() {
        val qrCode =
            QrCode("https://example.com/menu") {
                minErrorCorrectionLevel = ErrorCorrectionLevel.HIGH
                autoUpgradeErrorCorrectionLevel = false
                minVersion = 5
                maskPattern = 3
                autoCapitalizeDomain = false
                style { backgroundPadding = 4f }
            }
        assertEquals(5, qrCode.version)
        assertEquals(ErrorCorrectionLevel.HIGH, qrCode.errorCorrectionLevel)
        assertEquals(3, qrCode.maskPattern)

        assertEquals("https://example.com/menu", scan(qrCode, 600).text)
        for (effort in Effort.entries) {
            assertEquals(
                "https://example.com/menu",
                scan(qrCode, 600, ScanOptions { this.effort = effort }).text,
            )
        }
    }

    @Test
    fun bytesRoundTripThroughStridedGray() {
        val message = byteArrayOf(0x00, 0xff.toByte(), 0x80.toByte(), 0x7f)
        val image = rgba(QrCode(message).png(300))
        val rowStride = image.width + 20
        val gray = ByteArray(rowStride * image.height)
        for (y in 0 until image.height) {
            for (x in 0 until image.width) {
                gray[y * rowStride + x] = image.pixels[(y * image.width + x) * 4]
            }
        }

        val codes = scanner.scanGray(gray, image.width, image.height, rowStride)
        assertArrayEquals(message, codes[0].bytes)

        // A camera plane is a direct buffer, read from its position
        val buffer = ByteBuffer.allocateDirect(gray.size + 7)
        buffer.position(7)
        buffer.put(gray)
        buffer.position(7)
        val fromBuffer = scanner.scanGray(buffer, image.width, image.height, rowStride)
        assertArrayEquals(message, fromBuffer[0].bytes)
        assertEquals(7, buffer.position())
    }

    @Test
    fun everyOption() {
        val options = QrOptions {
            minErrorCorrectionLevel = ErrorCorrectionLevel.QUARTILE
            autoUpgradeErrorCorrectionLevel = false
            style(StyleBase.SQUARE) {
                backgroundPadding = 2f
                modules {
                    color = "#1d4ed8"
                    topLeftRadius = 0.5f
                }
                finderOuter {
                    topLeftRadius = 2f
                    rotate = true
                }
                modulesNeighborStyle = ModuleNeighborStyle.COMBINED_CURVED
            }
        }
        val qrCode =
            QrCode(
                listOf(InputSegment.Numeric("0123456789"), InputSegment.Byte("hi".toByteArray())),
                options,
            )
        assertEquals(ErrorCorrectionLevel.QUARTILE, qrCode.errorCorrectionLevel)
        assertEquals(
            listOf(SegmentMode.NUMERIC, SegmentMode.BYTE),
            qrCode.segments.map { it.mode },
        )
        assertEquals(25f, qrCode.svgSize)
        assertTrue(qrCode.svg.contains("1d4ed8"))

        val part = QrCode("hello") { structuredAppend = StructuredAppend(1, 3, 9) }
        assertEquals(SegmentMode.STRUCTURED_APPEND, part.segments[0].mode)
        val uniform = QrCode("0123456789 hello") { segmentation = Segmentation.UNIFORM }
        assertEquals(1, uniform.segments.size)
        val korean = "안녕하세요세계서울부산대구인천광주대전울산"
        val eci = QrCode(korean) { autoEci = true }
        assertEquals(SegmentMode.ECI, eci.segments[0].mode)
        assertTrue(eci.version < QrCode(korean).version)
        val kana = "コンニチハ"
        assertEquals(SegmentMode.KANJI, QrCode(kana).segments[0].mode)
        val never = QrCode(kana) { kanjiMode = KanjiMode.NEVER }
        assertEquals(SegmentMode.BYTE, never.segments[0].mode)
        val overlaid = QrCode("hello") { svg { withOverlay = true } }
        assertTrue(overlaid.svg.length > QrCode("hello").svg.length)

        assertThrows(IllegalArgumentException::class.java) {
            QrCode("hello") { style { modules { color = "blue" } } }
        }
    }

    @Test
    fun oneRadiusRoundsEveryCorner() {
        fun rounded(configure: ShapeStyle.() -> Unit) =
            QrCode("hello") { style = Style { modules(configure) } }.svg
        val all = rounded { radius = 0.3f }
        val each = rounded {
            topLeftRadius = 0.3f
            topRightRadius = 0.3f
            bottomRightRadius = 0.3f
            bottomLeftRadius = 0.3f
        }
        assertEquals(each, all)
        val oneSquare = rounded {
            radius = 0.3f
            topLeftRadius = 0f
        }
        assertNotEquals(all, oneSquare)
    }

    @Test
    fun sequenceRoundTrips() {
        val message =
            "A message long enough to be worth splitting over several QR codes. ".repeat(4)
        val sequence = QrCodeSequence(message, 3)
        assertEquals(3, sequence.size)

        val codes =
            sequence.mapIndexed { index, qrCode ->
                assertEquals(sequence[0].version, qrCode.version)
                val code = scan(qrCode, 500)
                assertEquals(StructuredAppend(index, 3, sequence.parity), code.structuredAppend)
                code
            }

        // The parts join whatever order they are scanned in
        val scanned = ScannedSequence()
        assertNull(scanned.total)
        assertNull(scanned.text)
        assertFalse(scanned.isComplete)
        assertTrue(scanned.add(codes[2]))
        assertEquals(3, scanned.total)
        assertEquals(sequence.parity, scanned.parity)
        assertEquals(listOf(0, 1), scanned.missing)
        assertTrue(scanned.add(codes[0]) && scanned.add(codes[0]))
        assertNull(scanned.text)
        assertNull(scanned.bytes)
        assertTrue(scanned.add(codes[1]))
        assertTrue(scanned.isComplete)
        assertEquals(emptyList<Int>(), scanned.missing)
        assertEquals(message, scanned.text)
        assertArrayEquals(message.toByteArray(), scanned.bytes)
        assertEquals(message, ScannedSequence(codes).text)

        // Codes that are not parts of this message are refused
        val other = QrCodeSequence("another message, also split in three", 3)[0]
        assertFalse(scanned.add(scan(other, 500)))
        assertFalse(scanned.add(scan(QrCode("on its own"), 300)))
        assertEquals(message, scanned.text)
        scanned.clear()
        assertNull(scanned.total)
        assertNull(scanned.parity)

        assertEquals(2, QrCodeSequence(ByteArray(40), 2).size)
        assertEquals(2, QrCodeSequence(listOf(InputSegment.Auto("hello there")), 2).size)
        assertThrows(IllegalArgumentException::class.java) { QrCodeSequence("hello", 17) }
        assertThrows(GenerateException::class.java) { QrCodeSequence("hello", 6) }
    }

    @Test
    fun segments() {
        val qrCode = QrCode("0123456789012345 hello")
        assertEquals(
            listOf(SegmentMode.NUMERIC, SegmentMode.BYTE),
            qrCode.segments.map { it.mode },
        )
        assertEquals(
            EncodedSegment(SegmentMode.NUMERIC, "0123456789012345", 68),
            qrCode.segments[0],
        )
        assertEquals(qrCode.matrix.size + 3f, qrCode.svgSize)
    }

    @Test
    fun scanDetails() {
        val qrCode =
            QrCode(listOf(InputSegment.Numeric("0109506000134352"), InputSegment.Auto("hello"))) {
                fnc1 = Fnc1.Gs1
                style(StyleBase.SQUARE)
            }
        val code = scan(qrCode, 400, ScanOptions { details = true })
        assertEquals(Fnc1.Gs1, code.fnc1)
        val details = code.details!!
        assertEquals(
            listOf(SegmentMode.FNC1, SegmentMode.NUMERIC, SegmentMode.BYTE),
            details.segments.map { it.mode },
        )
        assertEquals("0109506000134352", details.segments[1].text)
        assertEquals(details.segments[0].endBit, details.segments[1].startBit)

        // A clean render samples back to exactly the modules it was drawn from
        assertEquals(qrCode.matrix, details.matrix)
        val last = details.matrix.size - 1
        assertEquals(ModuleRole.Finder, details.roleAt(0, 0))
        assertEquals(ModuleRole.Segment(0), details.roleAt(last, last))
        assertThrows(IndexOutOfBoundsException::class.java) { details.roleAt(last + 1, 0) }

        val aim = QrCode("hello") { fnc1 = Fnc1.Aim(37) }
        assertEquals(Fnc1.Aim(37), scan(aim, 400).fnc1)
    }

    @Test
    fun centerImage() {
        val logoSvg =
            """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40"><rect width="40" height="40" fill="#1d4ed8"/></svg>"""
        val text = "https://example.com/a-menu-with-a-logo-in-the-middle"
        fun svgWith(logo: CenterImage): String {
            val qrCode =
                QrCode(text) {
                    minErrorCorrectionLevel = ErrorCorrectionLevel.HIGH
                    autoCapitalizeDomain = false
                    image = logo
                }
            assertEquals(text, scan(qrCode, 600).text)
            return qrCode.svg
        }
        fun opaque(size: Int) = ByteArray(size) { 0xff.toByte() }

        assertTrue(svgWith(CenterImage.fromSvg(logoSvg)).contains("1d4ed8"))
        val withAlpha = CenterImage.fromSvg(logoSvg, opaque(1600), 40, 40)
        assertTrue(svgWith(withAlpha).contains("1d4ed8"))
        val fromPixels = CenterImage.fromRgba(opaque(6400), 40, 40, maxSize = 0.2f)
        assertTrue(svgWith(fromPixels).contains("data:image/png;base64,"))
        val linked = CenterImage.fromUrl("https://example.com/logo.png", 40, 40)
        assertTrue(svgWith(linked).contains("https://example.com/logo.png"))

        for (
            bad in
                listOf(
                    CenterImage.fromSvg("not an svg"),
                    CenterImage.fromSvg(logoSvg, opaque(10), 40, 40),
                    CenterImage.fromRgba(opaque(10), 40, 40),
                    CenterImage.fromSvg(logoSvg, margin = 2f),
                )
        ) {
            assertThrows(IllegalArgumentException::class.java) { svgWith(bad) }
        }
    }

    @Test
    fun errors() {
        assertThrows(IllegalArgumentException::class.java) {
            QrCode("hi") { minVersion = 41 }
        }
        assertThrows(IllegalArgumentException::class.java) { QrCode("hi").png(-1) }
        assertThrows(GenerateException::class.java) { QrCode(ByteArray(3000)) }
        assertThrows(IllegalArgumentException::class.java) { scanner.scanGray(ByteArray(99), 10, 10) }
    }
}
