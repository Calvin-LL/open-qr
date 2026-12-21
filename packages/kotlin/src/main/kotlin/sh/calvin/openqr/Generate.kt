package sh.calvin.openqr

import android.graphics.Bitmap
import sh.calvin.openqr.ffi.AlphaChannel as FfiAlphaChannel
import sh.calvin.openqr.ffi.CenterImage as FfiCenterImage
import sh.calvin.openqr.ffi.ImageSource as FfiImageSource
import sh.calvin.openqr.ffi.InputSegment as FfiInputSegment
import sh.calvin.openqr.ffi.KanjiMode as FfiKanjiMode
import sh.calvin.openqr.ffi.ModuleNeighborStyle as FfiModuleNeighborStyle
import sh.calvin.openqr.ffi.QrCode as FfiQrCode
import sh.calvin.openqr.ffi.QrCodeSequence as FfiQrCodeSequence
import sh.calvin.openqr.ffi.QrData as FfiQrData
import sh.calvin.openqr.ffi.QrOptions as FfiQrOptions
import sh.calvin.openqr.ffi.Segmentation as FfiSegmentation
import sh.calvin.openqr.ffi.ShapeStyle as FfiShapeStyle
import sh.calvin.openqr.ffi.Style as FfiStyle
import sh.calvin.openqr.ffi.StyleBase as FfiStyleBase
import sh.calvin.openqr.ffi.SvgOptions as FfiSvgOptions
import sh.calvin.openqr.ffi.generateQrCode
import sh.calvin.openqr.ffi.generateQrCodeSequence
import sh.calvin.openqr.ffi.svgToPng

/** The side of a PNG when none is given, in pixels. */
private const val DEFAULT_PNG_SIZE = 512

/** A ready-made style to start from. */
enum class StyleBase {
    /** Rounded finders and modules on a rounded white background with a 1.5 module quiet zone. */
    ROUNDED,

    /** Black square modules on a white background with a 4 module quiet zone. */
    SQUARE,
}

/** How modules that touch are drawn. */
enum class ModuleNeighborStyle {
    /** Every module by itself. */
    INDIVIDUAL,

    /** Touching modules as one shape whose inside corners are rounded too. */
    COMBINED_CURVED,

    /** Touching modules as one shape, rounded only on its outside corners. */
    COMBINED_FLAT,
}

/** How text is split into segments. */
enum class Segmentation {
    /** Mix modes so the text takes as few bits as possible. */
    OPTIMAL,

    /** One segment, in the densest mode that holds every character. */
    UNIFORM,
}

/** Whether text may use Kanji mode, which holds a kanji or kana in 13 bits where UTF-8 bytes take 24. */
enum class KanjiMode {
    /** Kanji mode wherever it makes the code smaller. */
    AUTO,

    /** Japanese text as UTF-8 bytes. The code is larger, but some readers get Kanji mode wrong. */
    NEVER,
}

/**
 * An image for the middle of a code, such as a logo. The modules it covers
 * are left out, and it is drawn only as large as the code can take and still
 * scan, so a higher error correction level leaves it more room. A small code
 * at a low level may have no room at all: the image is then left out.
 *
 * `maxSize` is the widest the image may be, 0 to 1, and `margin` the clear
 * space on every side of it, 0 to 0.5, both as a fraction of the code's width
 * without its padding. An image that cannot be drawn makes generating the
 * code throw an [IllegalArgumentException].
 */
class CenterImage private constructor(internal val ffi: FfiCenterImage) {
    companion object {
        /** A bitmap. Its transparent pixels hide no modules. */
        fun fromBitmap(bitmap: Bitmap, maxSize: Float = 1f, margin: Float = 0.05f): CenterImage =
            fromRgba(bitmap.toRgba(), bitmap.width, bitmap.height, maxSize, margin)

        /**
         * [width] by [height] pixels of 4 bytes each: red, green, blue, then
         * alpha, not premultiplied.
         */
        fun fromRgba(
            pixels: ByteArray,
            width: Int,
            height: Int,
            maxSize: Float = 1f,
            margin: Float = 0.05f,
        ): CenterImage {
            val (ffiWidth, ffiHeight) = checkedSize(width, height)
            val source = FfiImageSource.Rgba(pixels.copyOf(), ffiWidth, ffiHeight)
            return CenterImage(FfiCenterImage(source, maxSize, margin))
        }

        /**
         * An image given as SVG markup, which is copied into the code. It is
         * rendered once to learn which modules its opaque parts hide. Text is
         * drawn in the system's fonts. A viewer may show the code in other
         * fonts, so convert text to paths, or pass the alpha channel yourself.
         */
        fun fromSvg(svg: String, maxSize: Float = 1f, margin: Float = 0.05f): CenterImage =
            CenterImage(FfiCenterImage(FfiImageSource.Svg(svg, null), maxSize, margin))

        /**
         * An image given as SVG markup with its [alpha] channel at [width] by
         * [height] pixels, one byte a pixel.
         */
        fun fromSvg(
            svg: String,
            alpha: ByteArray,
            width: Int,
            height: Int,
            maxSize: Float = 1f,
            margin: Float = 0.05f,
        ): CenterImage {
            val (ffiWidth, ffiHeight) = checkedSize(width, height)
            val channel = FfiAlphaChannel(alpha.copyOf(), ffiWidth, ffiHeight)
            return CenterImage(FfiCenterImage(FfiImageSource.Svg(svg, channel), maxSize, margin))
        }

        /**
         * An image the code's SVG links to, [width] by [height] pixels.
         * Without [alpha], one byte a pixel, the whole rectangle hides the
         * modules under it. [QrCode.png] leaves the image out unless it is a
         * data URL.
         */
        fun fromUrl(
            url: String,
            width: Int,
            height: Int,
            alpha: ByteArray? = null,
            maxSize: Float = 1f,
            margin: Float = 0.05f,
        ): CenterImage {
            val (ffiWidth, ffiHeight) = checkedSize(width, height)
            val source = FfiImageSource.Url(url, ffiWidth, ffiHeight, alpha?.copyOf())
            return CenterImage(FfiCenterImage(source, maxSize, margin))
        }

        private fun checkedSize(width: Int, height: Int): Pair<UShort, UShort> =
            width.toUShortChecked("width") to height.toUShortChecked("height")
    }
}

/** One hand-picked stretch of a message. A list of them is encoded in the order given. */
sealed interface InputSegment {
    /** Text, split over the modes that make it smallest. */
    data class Auto(val text: String) : InputSegment

    /** The digits 0 to 9. */
    data class Numeric(val text: String) : InputSegment

    /** Digits, upper case letters, space and `$%*+-./:`. */
    data class Alphanumeric(val text: String) : InputSegment

    /** Characters of JIS X 0208, which is most Japanese text. */
    data class Kanji(val text: String) : InputSegment

    /**
     * Characters of GB2312, which is most simplified Chinese text. The mode
     * is a Chinese national extension (GB/T 18284), not part of the QR
     * standard, and most readers outside China cannot read it.
     */
    data class Hanzi(val text: String) : InputSegment

    /**
     * Bytes as they are. Readers take them as UTF-8 when they are valid
     * UTF-8, unless an [Eci] segment before them says otherwise.
     */
    class Byte(val bytes: ByteArray) : InputSegment

    /**
     * An Extended Channel Interpretation assignment number, 0 to 999999,
     * naming the character set of the [Byte] segments after it: 26 for
     * UTF-8, 3 for ISO-8859-1, 20 for Shift JIS.
     */
    data class Eci(val assignmentNumber: Int) : InputSegment
}

private fun List<InputSegment>.toFfi(): List<FfiInputSegment> = map {
    when (it) {
        is InputSegment.Auto -> FfiInputSegment.Auto(it.text)
        is InputSegment.Numeric -> FfiInputSegment.Numeric(it.text)
        is InputSegment.Alphanumeric -> FfiInputSegment.Alphanumeric(it.text)
        is InputSegment.Kanji -> FfiInputSegment.Kanji(it.text)
        is InputSegment.Hanzi -> FfiInputSegment.Hanzi(it.text)
        is InputSegment.Byte -> FfiInputSegment.Byte(it.bytes)
        is InputSegment.Eci ->
            FfiInputSegment.Eci(it.assignmentNumber.toUIntChecked("ECI assignment number"))
    }
}

/**
 * What to change in how one part of a code is drawn. A property left `null`
 * keeps the value of the base style.
 */
@OpenQrDsl
class ShapeStyle internal constructor() {
    /** A hex color: `#rgb`, `#rrggbb` or `#rrggbbaa`. */
    var color: String? = null

    /** The radius of every corner without one of its own, in modules. */
    var radius: Float? = null
    var topLeftRadius: Float? = null
    var topRightRadius: Float? = null
    var bottomRightRadius: Float? = null
    var bottomLeftRadius: Float? = null

    internal fun toFfi() =
        FfiShapeStyle(
            color = color,
            radius = radius,
            topLeftRadius = topLeftRadius,
            topRightRadius = topRightRadius,
            bottomRightRadius = bottomRightRadius,
            bottomLeftRadius = bottomLeftRadius,
            rotate = null,
        )
}

/** A [ShapeStyle] for the finders and the alignment patterns. */
@OpenQrDsl
class RotatingShapeStyle internal constructor() {
    /** A hex color: `#rgb`, `#rrggbb` or `#rrggbbaa`. */
    var color: String? = null

    /** The radius of every corner without one of its own, in modules. */
    var radius: Float? = null
    var topLeftRadius: Float? = null
    var topRightRadius: Float? = null
    var bottomRightRadius: Float? = null
    var bottomLeftRadius: Float? = null

    /** Turn the shape with the corner of the code it is in, so that the same corner of every finder points outward. */
    var rotate: Boolean? = null

    internal fun toFfi() =
        FfiShapeStyle(
            color = color,
            radius = radius,
            topLeftRadius = topLeftRadius,
            topRightRadius = topRightRadius,
            bottomRightRadius = bottomRightRadius,
            bottomLeftRadius = bottomLeftRadius,
            rotate = rotate,
        )
}

/**
 * How each part of a code is drawn: a base style and what to change in it.
 *
 * ```
 * val blue = Style(StyleBase.SQUARE) {
 *     backgroundPadding = 2f
 *     modules { color = "#1d4ed8" }
 * }
 * ```
 */
@OpenQrDsl
class Style(val base: StyleBase = StyleBase.ROUNDED, configure: Style.() -> Unit = {}) {
    /** The outer ring of the three finders. */
    val finderOuter = RotatingShapeStyle()

    /** The outer ring of the three finders. */
    fun finderOuter(configure: RotatingShapeStyle.() -> Unit) = finderOuter.configure()

    /** The dot in the middle of the three finders. */
    val finderInner = RotatingShapeStyle()

    /** The dot in the middle of the three finders. */
    fun finderInner(configure: RotatingShapeStyle.() -> Unit) = finderInner.configure()

    /** The outer ring of the alignment patterns. */
    val alignmentOuter = RotatingShapeStyle()

    /** The outer ring of the alignment patterns. */
    fun alignmentOuter(configure: RotatingShapeStyle.() -> Unit) = alignmentOuter.configure()

    /** The dot in the middle of the alignment patterns. */
    val alignmentInner = RotatingShapeStyle()

    /** The dot in the middle of the alignment patterns. */
    fun alignmentInner(configure: RotatingShapeStyle.() -> Unit) = alignmentInner.configure()

    /** The outer ring of the alignment pattern in the middle of the code. */
    val alignmentCenterOuter = ShapeStyle()

    /** The outer ring of the alignment pattern in the middle of the code. */
    fun alignmentCenterOuter(configure: ShapeStyle.() -> Unit) = alignmentCenterOuter.configure()

    /** The dot of the alignment pattern in the middle of the code. */
    val alignmentCenterInner = ShapeStyle()

    /** The dot of the alignment pattern in the middle of the code. */
    fun alignmentCenterInner(configure: ShapeStyle.() -> Unit) = alignmentCenterInner.configure()

    /** The modules that are not part of a finder or an alignment pattern. */
    val modules = ShapeStyle()

    /** The modules that are not part of a finder or an alignment pattern. */
    fun modules(configure: ShapeStyle.() -> Unit) = modules.configure()

    /** What is behind the code. */
    val background = ShapeStyle()

    /** What is behind the code. */
    fun background(configure: ShapeStyle.() -> Unit) = background.configure()

    var modulesNeighborStyle: ModuleNeighborStyle? = null

    /** Modules of background around the code. */
    var backgroundPadding: Float? = null

    /** Leave out the modules of the bottom right corner that a rounded finder would have left out had there been one. */
    var roundBottomRight: Boolean? = null

    init {
        configure()
    }

    internal fun toFfi() =
        FfiStyle(
            base =
                when (base) {
                    StyleBase.ROUNDED -> FfiStyleBase.ROUNDED
                    StyleBase.SQUARE -> FfiStyleBase.SQUARE
                },
            finderOuter = finderOuter.toFfi(),
            finderInner = finderInner.toFfi(),
            alignmentOuter = alignmentOuter.toFfi(),
            alignmentInner = alignmentInner.toFfi(),
            alignmentCenterOuter = alignmentCenterOuter.toFfi(),
            alignmentCenterInner = alignmentCenterInner.toFfi(),
            modules = modules.toFfi(),
            modulesNeighborStyle =
                when (modulesNeighborStyle) {
                    null -> null
                    ModuleNeighborStyle.INDIVIDUAL -> FfiModuleNeighborStyle.INDIVIDUAL
                    ModuleNeighborStyle.COMBINED_CURVED -> FfiModuleNeighborStyle.COMBINED_CURVED
                    ModuleNeighborStyle.COMBINED_FLAT -> FfiModuleNeighborStyle.COMBINED_FLAT
                },
            background = background.toFfi(),
            backgroundPadding = backgroundPadding,
            roundBottomRight = roundBottomRight,
        )
}

/** How the SVG is written. */
@OpenQrDsl
class SvgOptions internal constructor() {
    /** Add a transparent overlay that names every part of the code. */
    var withOverlay: Boolean = false
    var minify: Boolean = false

    /** Leave out the fill and stroke of shapes drawn in the SVG defaults, black fill and no stroke. */
    var assumeDefaultColors: Boolean = false
}

/**
 * How to encode and draw a code. Every property has a default. Set them in
 * the block after a [QrCode], or make the options once for several codes:
 *
 * ```
 * val options = QrOptions {
 *     minErrorCorrectionLevel = ErrorCorrectionLevel.HIGH
 *     style(StyleBase.SQUARE)
 * }
 * ```
 */
@OpenQrDsl
class QrOptions(configure: QrOptions.() -> Unit = {}) {
    /** The lowest level the code may have. */
    var minErrorCorrectionLevel: ErrorCorrectionLevel = ErrorCorrectionLevel.LOW

    /** Raise the error correction level as far as the chosen version has room for. */
    var autoUpgradeErrorCorrectionLevel: Boolean = true

    /** The smallest version to use, 1 to 40. */
    var minVersion: Int = 1

    /** The mask pattern, 0 to 7, or `null` for the one with the lowest penalty score. */
    var maskPattern: Int? = null

    /** Write the host of a URL in upper case when that makes the code smaller or sturdier. */
    var autoCapitalizeDomain: Boolean = true
    var segmentation: Segmentation = Segmentation.OPTIMAL

    /**
     * Write the bytes of text in a smaller charset than UTF-8, declared with
     * an ECI, when that makes the code smaller or sturdier. Many readers
     * ignore ECIs and show such text as garbage.
     */
    var autoEci: Boolean = false
    var kanjiMode: KanjiMode = KanjiMode.AUTO

    /** Marks the message as GS1 or AIM formatted data. */
    var fnc1: Fnc1? = null

    /** Makes the code one part of a message spread over several codes. [QrCodeSequence] ignores it. */
    var structuredAppend: StructuredAppend? = null
    var style: Style = Style()

    /** An image for the middle of the code. */
    var image: CenterImage? = null

    /** How the SVG is written. */
    val svg = SvgOptions()

    /** Sets [style] to [base] with the changes of [configure]. */
    fun style(base: StyleBase = StyleBase.ROUNDED, configure: Style.() -> Unit = {}) {
        style = Style(base, configure)
    }

    /** How the SVG is written. */
    fun svg(configure: SvgOptions.() -> Unit) = svg.configure()

    init {
        configure()
    }

    internal fun toFfi() =
        FfiQrOptions(
            minErrorCorrectionLevel = minErrorCorrectionLevel.toFfi(),
            autoUpgradeErrorCorrectionLevel = autoUpgradeErrorCorrectionLevel,
            minVersion = minVersion.toUByteChecked("smallest version"),
            maskPattern = maskPattern?.toUByteChecked("mask pattern"),
            autoCapitalizeDomain = autoCapitalizeDomain,
            segmentation =
                when (segmentation) {
                    Segmentation.OPTIMAL -> FfiSegmentation.OPTIMAL
                    Segmentation.UNIFORM -> FfiSegmentation.UNIFORM
                },
            autoEci = autoEci,
            kanjiMode =
                when (kanjiMode) {
                    KanjiMode.AUTO -> FfiKanjiMode.AUTO
                    KanjiMode.NEVER -> FfiKanjiMode.NEVER
                },
            fnc1 = fnc1?.toFfi(),
            structuredAppend = structuredAppend?.toFfi(),
            style = style.toFfi(),
            svg = FfiSvgOptions(svg.withOverlay, svg.minify, svg.assumeDefaultColors),
            image = image?.ffi,
        )
}

/** One segment a message was encoded as. */
data class EncodedSegment(
    val mode: SegmentMode,
    /**
     * The text of a data segment, the assignment number of an ECI, the
     * application indicator of an AIM FNC1, or the position of a structured
     * append code, such as `1/3`.
     */
    val text: String,
    /** The bits the segment takes, with its mode indicator and character count. */
    val bitCount: Int,
)

/**
 * One generated QR code. Take it as [svg], [png] or [matrix].
 *
 * ```
 * val qrCode = QrCode("https://example.com") {
 *     minErrorCorrectionLevel = ErrorCorrectionLevel.HIGH
 * }
 * ```
 */
class QrCode internal constructor(ffi: FfiQrCode) {
    /** Encodes [text] in the smallest code that holds it. */
    constructor(text: String, options: QrOptions) : this(generate(FfiQrData.Text(text), options))

    /** Encodes [text] in the smallest code that holds it. */
    constructor(text: String, configure: QrOptions.() -> Unit = {}) : this(text, QrOptions(configure))

    /** Encodes [bytes] as they are. */
    constructor(bytes: ByteArray, options: QrOptions) : this(generate(FfiQrData.Bytes(bytes), options))

    /** Encodes [bytes] as they are. */
    constructor(bytes: ByteArray, configure: QrOptions.() -> Unit = {}) :
        this(bytes, QrOptions(configure))

    /** Encodes [segments] in the order given. */
    constructor(segments: List<InputSegment>, options: QrOptions) :
        this(generate(FfiQrData.Segments(segments.toFfi()), options))

    /** Encodes [segments] in the order given. */
    constructor(segments: List<InputSegment>, configure: QrOptions.() -> Unit = {}) :
        this(segments, QrOptions(configure))

    /** The code as an SVG document in which one module is one unit. */
    val svg: String = ffi.svg

    /** Width and height of the SVG in its own units, where a module is 1. */
    val svgSize: Float = ffi.svgSize

    /** The code as plain modules, without the styling, the padding or the image. */
    val matrix: BitMatrix = BitMatrix(ffi.matrix)

    /** The symbol version, 1 to 40. */
    val version: Int = ffi.version.toInt()

    /** The level the code ended up with, which is higher than the one asked for when the version had room to spare. */
    val errorCorrectionLevel: ErrorCorrectionLevel = ffi.errorCorrectionLevel.toPublic()

    /** The mask pattern, 0 to 7. */
    val maskPattern: Int = ffi.maskPattern.toInt()

    /** The segments the message was encoded as, in order. */
    val segments: List<EncodedSegment> =
        ffi.segments.map { EncodedSegment(it.mode.toPublic(), it.text, it.bitCount.toInt()) }

    /** The code as a PNG of [size] by [size] pixels, 1 to 16384. */
    fun png(size: Int = DEFAULT_PNG_SIZE): ByteArray = native {
        svgToPng(svg, size.toUIntChecked("PNG size"))
    }

    /** Codes are equal when they have the same modules and are drawn the same. */
    override fun equals(other: Any?): Boolean =
        other is QrCode && matrix == other.matrix && svg == other.svg

    override fun hashCode(): Int = svg.hashCode()

    override fun toString(): String =
        "QrCode(version=$version, errorCorrectionLevel=$errorCorrectionLevel)"

    private companion object {
        fun generate(data: FfiQrData, options: QrOptions): FfiQrCode = native {
            generateQrCode(data, options.toFfi())
        }
    }
}

/**
 * One message spread over up to 16 QR codes of the same version with
 * Structured Append. It is the list of those codes, in the order scanners put
 * the message back together. Text is only cut between characters.
 */
class QrCodeSequence
private constructor(
    private val codes: List<QrCode>,
    /** The byte every code carries to identify the message: every byte of it XORed together. */
    val parity: Int,
) : List<QrCode> by codes {
    private constructor(ffi: FfiQrCodeSequence) : this(ffi.codes.map(::QrCode), ffi.parity.toInt())

    /** Splits [text] over [count] codes, 1 to 16. */
    constructor(text: String, count: Int, options: QrOptions) :
        this(generate(FfiQrData.Text(text), count, options))

    /** Splits [text] over [count] codes, 1 to 16. */
    constructor(text: String, count: Int, configure: QrOptions.() -> Unit = {}) :
        this(text, count, QrOptions(configure))

    /** Splits [bytes] over [count] codes, 1 to 16. */
    constructor(bytes: ByteArray, count: Int, options: QrOptions) :
        this(generate(FfiQrData.Bytes(bytes), count, options))

    /** Splits [bytes] over [count] codes, 1 to 16. */
    constructor(bytes: ByteArray, count: Int, configure: QrOptions.() -> Unit = {}) :
        this(bytes, count, QrOptions(configure))

    /** Splits [segments] over [count] codes, 1 to 16. */
    constructor(segments: List<InputSegment>, count: Int, options: QrOptions) :
        this(generate(FfiQrData.Segments(segments.toFfi()), count, options))

    /** Splits [segments] over [count] codes, 1 to 16. */
    constructor(segments: List<InputSegment>, count: Int, configure: QrOptions.() -> Unit = {}) :
        this(segments, count, QrOptions(configure))

    override fun equals(other: Any?): Boolean = codes == other

    override fun hashCode(): Int = codes.hashCode()

    override fun toString(): String = codes.toString()

    private companion object {
        fun generate(data: FfiQrData, count: Int, options: QrOptions): FfiQrCodeSequence = native {
            generateQrCodeSequence(data, count.toUByteChecked("count"), options.toFfi())
        }
    }
}
