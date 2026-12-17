package sh.calvin.openqr

import android.graphics.Bitmap
import java.nio.ByteBuffer
import sh.calvin.openqr.ffi.Corners as FfiCorners
import sh.calvin.openqr.ffi.Effort as FfiEffort
import sh.calvin.openqr.ffi.Point as FfiPoint
import sh.calvin.openqr.ffi.ScanOptions as FfiScanOptions
import sh.calvin.openqr.ffi.ScannedCode as FfiScannedCode
import sh.calvin.openqr.ffi.Scanner as FfiScanner

/** A position in the scanned image, in pixels from its top left corner. */
data class Point(val x: Float, val y: Float) {
    internal constructor(ffi: FfiPoint) : this(ffi.x, ffi.y)
}

/** The corners of a code in the scanned image, as the code itself is oriented. */
data class Corners(
    val topLeft: Point,
    val topRight: Point,
    val bottomRight: Point,
    val bottomLeft: Point,
) {
    internal constructor(ffi: FfiCorners) :
        this(Point(ffi.topLeft), Point(ffi.topRight), Point(ffi.bottomRight), Point(ffi.bottomLeft))

    /** The corners clockwise from the top left one, for drawing an outline. */
    fun toList(): List<Point> = listOf(topLeft, topRight, bottomRight, bottomLeft)
}

/** One stretch of a scanned code's data bit stream, from its mode indicator to its last bit. */
data class ScannedSegment(
    val mode: SegmentMode,
    /** The text of a data segment or the charset name of an ECI. */
    val text: String,
    val startBit: Int,
    val endBit: Int,
    /** The assignment number of an ECI segment. */
    val eci: Int?,
    /** The application indicator of an FNC1 in second position. */
    val applicationIndicator: Int?,
)

/** What a module of a code is for. */
sealed interface ModuleRole {
    data object Finder : ModuleRole
    data object Timing : ModuleRole
    data object Alignment : ModuleRole
    data object Format : ModuleRole
    data object Version : ModuleRole
    data object DarkModule : ModuleRole

    /** The zero bits that end the data. */
    data object Terminator : ModuleRole

    /** Filler after the data, up to the code's capacity. */
    data object Padding : ModuleRole
    data object ErrorCorrection : ModuleRole

    /** Bits left over once every codeword is placed. */
    data object Remainder : ModuleRole

    /** Data of the segment at [index] of [ScanDetails.segments]. */
    data class Segment(val index: Int) : ModuleRole
}

/** What [ScanOptions.details] adds to a scanned code. */
class ScanDetails
internal constructor(
    /** The stretches of the data bit stream, in order. */
    val segments: List<ScannedSegment>,
    /** The modules as they were sampled from the image. */
    val matrix: BitMatrix,
    private val roles: List<UShort>,
) {
    /** What the module in column [x] of row [y] is for. */
    fun roleAt(x: Int, y: Int): ModuleRole {
        val size = matrix.size
        if (x !in 0 until size || y !in 0 until size) {
            throw IndexOutOfBoundsException("Module $x, $y is outside a $size by $size matrix")
        }
        return when (val role = roles[y * size + x].toInt()) {
            1 -> ModuleRole.Finder
            2 -> ModuleRole.Timing
            3 -> ModuleRole.Alignment
            4 -> ModuleRole.Format
            5 -> ModuleRole.Version
            6 -> ModuleRole.DarkModule
            7 -> ModuleRole.Terminator
            8 -> ModuleRole.Padding
            9 -> ModuleRole.ErrorCorrection
            10 -> ModuleRole.Remainder
            else -> ModuleRole.Segment(role - 1000)
        }
    }
}

/** One QR code found in an image. */
class ScannedCode
internal constructor(
    /** The message as text. Shift JIS, GB18030 and other charsets are converted. */
    val text: String,
    /** The message as the bytes the code holds, before any conversion. */
    val bytes: ByteArray,
    val corners: Corners,
    /** The symbol version, 1 to 40. */
    val version: Int,
    /** The mask pattern, 0 to 7. */
    val maskPattern: Int,
    val errorCorrectionLevel: ErrorCorrectionLevel,
    /** Set when the code is one part of a message split over several codes. */
    val structuredAppend: StructuredAppend?,
    /** Set when the code marks its message as GS1 or AIM formatted data. */
    val fnc1: Fnc1?,
    /** The segments and sampled modules, when [ScanOptions.details] asked for them. */
    val details: ScanDetails?,
) {
    internal constructor(ffi: FfiScannedCode) :
        this(
            text = ffi.text,
            bytes = ffi.bytes,
            corners = Corners(ffi.corners),
            version = ffi.version.toInt(),
            maskPattern = ffi.maskPattern.toInt(),
            errorCorrectionLevel = ffi.errorCorrectionLevel.toPublic(),
            structuredAppend = ffi.structuredAppend?.let(::StructuredAppend),
            fnc1 = ffi.fnc1?.toPublic(),
            details =
                ffi.details?.let { details ->
                    ScanDetails(
                        details.segments.map {
                            ScannedSegment(
                                it.mode.toPublic(),
                                it.text,
                                it.startBit.toInt(),
                                it.endBit.toInt(),
                                it.eci?.toInt(),
                                it.applicationIndicator?.toInt(),
                            )
                        },
                        BitMatrix(details.matrix),
                        details.roles,
                    )
                },
        )

    override fun toString(): String = "ScannedCode(text=$text, version=$version, corners=$corners)"
}

/**
 * Collects the scanned codes of one message that was split over several
 * codes, in any order and from any number of scans, and joins them once
 * every part has been seen. It is not safe to share between threads.
 */
class ScannedSequence() {
    private var parts = arrayOfNulls<ScannedCode>(0)

    /** Starts with [codes], as if each had been passed to [add]. */
    constructor(codes: Iterable<ScannedCode>) : this() {
        codes.forEach(::add)
    }

    /** How many codes the message was split over, once a part has arrived. */
    val total: Int?
        get() = parts.size.takeIf { it > 0 }

    /** The byte every part carries to identify the message, once a part has arrived. */
    var parity: Int? = null
        private set

    /** The positions, starting at 0, of the parts still to be scanned. */
    val missing: List<Int>
        get() = parts.indices.filter { parts[it] == null }

    /** Whether every part has arrived. */
    val isComplete: Boolean
        get() = complete() != null

    /** The whole message as text, once every part has arrived. */
    val text: String?
        get() = complete()?.joinToString("") { it.text }

    /** The whole message as the bytes the codes hold, once every part has arrived. */
    val bytes: ByteArray?
        get() = complete()?.fold(ByteArray(0)) { bytes, part -> bytes + part.bytes }

    /**
     * Takes one scanned code and returns whether it is a part of this
     * message. That is `false` for a code that is not part of a split
     * message, and for a part of another message than the one the first part
     * belonged to. A part that was already added is kept as it was.
     */
    fun add(code: ScannedCode): Boolean {
        val header = code.structuredAppend ?: return false
        if (header.index !in 0 until header.total) return false
        if (parts.isEmpty()) {
            parity = header.parity
            parts = arrayOfNulls(header.total)
        } else if (parts.size != header.total || parity != header.parity) {
            return false
        }
        if (parts[header.index] == null) parts[header.index] = code
        return true
    }

    /** Forgets every part, to collect another message. */
    fun clear() {
        parts = arrayOfNulls(0)
        parity = null
    }

    private fun complete(): List<ScannedCode>? =
        parts.filterNotNull().takeIf { it.isNotEmpty() && it.size == parts.size }

    override fun toString(): String = "ScannedSequence(total=$total, missing=$missing)"
}

/** How hard the scanner works on difficult, distorted or empty frames. */
enum class Effort {
    /** Fast mode for live camera feeds and high-throughput scanning. */
    LOW,

    /** Near-maximum accuracy, skipping the slowest passes on empty frames. */
    MEDIUM,

    /** Maximum recall with every recovery pass enabled. */
    HIGH,
}

/** Settings for one scan, set in the block after it or made once for several. */
@OpenQrDsl
class ScanOptions(configure: ScanOptions.() -> Unit = {}) {
    /** How hard the scanner works before giving up on a frame. */
    var effort: Effort = Effort.HIGH

    /** Also report the segments and sampled modules of every code, which most apps never look at. */
    var details: Boolean = false

    init {
        configure()
    }

    internal fun toFfi() =
        FfiScanOptions(
            when (effort) {
                Effort.LOW -> FfiEffort.LOW
                Effort.MEDIUM -> FfiEffort.MEDIUM
                Effort.HIGH -> FfiEffort.HIGH
            },
            details,
        )
}

/**
 * Finds and reads the QR codes in images. Loading the networks takes a
 * moment, so make one scanner and reuse it for every frame. It can be shared
 * between threads.
 *
 * It holds native memory, which [close] frees ahead of the garbage collector.
 */
class Scanner : AutoCloseable {
    private val ffi = native { FfiScanner() }

    /** Scans a bitmap of any configuration. Its transparency is ignored. */
    fun scan(bitmap: Bitmap, options: ScanOptions = ScanOptions()): List<ScannedCode> =
        scanRgba(bitmap.toRgba(), bitmap.width, bitmap.height, options)

    /**
     * Scans pixels of 4 bytes each: red, green, blue, then alpha, which is
     * ignored. Rows are packed one after another.
     */
    fun scanRgba(
        pixels: ByteArray,
        width: Int,
        height: Int,
        options: ScanOptions = ScanOptions(),
    ): List<ScannedCode> =
        native {
                ffi.scanRgba(
                    pixels,
                    width.toUIntChecked("width"),
                    height.toUIntChecked("height"),
                    options.toFfi(),
                )
            }
            .map(::ScannedCode)

    /**
     * Scans pixels of 1 byte each. Each row starts [rowStride] bytes after
     * the one before it, and the last row may stop after its [width] pixels.
     */
    fun scanGray(
        pixels: ByteArray,
        width: Int,
        height: Int,
        rowStride: Int = width,
        options: ScanOptions = ScanOptions(),
    ): List<ScannedCode> =
        native {
                ffi.scanGray(
                    pixels,
                    width.toUIntChecked("width"),
                    height.toUIntChecked("height"),
                    rowStride.toUIntChecked("row stride"),
                    options.toFfi(),
                )
            }
            .map(::ScannedCode)

    /**
     * Scans pixels of 1 byte each, from the position of [pixels] to its limit,
     * such as the Y plane of a camera frame. The position stays where it is.
     */
    fun scanGray(
        pixels: ByteBuffer,
        width: Int,
        height: Int,
        rowStride: Int = width,
        options: ScanOptions = ScanOptions(),
    ): List<ScannedCode> {
        val bytes = ByteArray(pixels.remaining())
        pixels.duplicate().get(bytes)
        return scanGray(bytes, width, height, rowStride, options)
    }

    override fun close() = ffi.close()
}
