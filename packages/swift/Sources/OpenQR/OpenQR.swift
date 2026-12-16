// QR code generator and scanner.
//
// This file is the API apps use. The OpenQRBindings module under it is generated
// by UniFFI from the Rust library and can change shape between releases.

import CoreGraphics
import Foundation
import OpenQRBindings

/// How much damage a code survives: `.low`, `.medium`, `.quartile` or `.high`.
public typealias ErrorCorrectionLevel = OpenQRBindings.ErrorCorrectionLevel

/// What went wrong in the library.
public enum OpenQRError: Error, Equatable, LocalizedError {
    /// An argument is out of range or malformed.
    case invalidArgument(String)
    /// The message cannot be encoded, for example because it is too long.
    case generation(String)
    /// The scanner's neural networks failed to load.
    case modelLoad(String)
    /// The scanner could not process the image.
    case scan(String)

    public var errorDescription: String? {
        switch self {
        case .invalidArgument(let message), .generation(let message), .modelLoad(let message),
            .scan(let message):
            return message
        }
    }
}

/// Calls into the native library, throwing this module's own errors.
private func native<T>(_ body: () throws -> T) throws -> T {
    do {
        return try body()
    } catch let error as OpenQRBindings.OpenQrError {
        switch error {
        case .InvalidArgument(let message): throw OpenQRError.invalidArgument(message)
        case .Generate(let message): throw OpenQRError.generation(message)
        case .ModelLoad(let message): throw OpenQRError.modelLoad(message)
        case .Scan(let message): throw OpenQRError.scan(message)
        }
    }
}

/// `value` as the narrower integer the native library takes.
private func narrow<T: FixedWidthInteger>(_ value: Int, _ name: String) throws -> T {
    guard let narrowed = T(exactly: value) else {
        throw OpenQRError.invalidArgument("The \(name) must be \(T.min) to \(T.max), not \(value)")
    }
    return narrowed
}

/// The modules of a code, dark or light. Read one with `matrix[x, y]`.
public struct BitMatrix: Equatable, Sendable, CustomStringConvertible {
    /// Number of modules along one side.
    public let size: Int
    /// Every module as one bit, row by row: module `i` is bit `i % 8`, counted
    /// from the lowest, of byte `i / 8`.
    public let packedBits: Data

    init(_ bindings: OpenQRBindings.BitMatrix) {
        size = Int(bindings.size)
        packedBits = bindings.packedBits
    }

    /// Whether the module in column `x` of row `y` is dark.
    public subscript(x: Int, y: Int) -> Bool {
        precondition(
            (0..<size).contains(x) && (0..<size).contains(y),
            "Module \(x), \(y) is outside a \(size) by \(size) matrix")
        let index = y * size + x
        return packedBits[packedBits.startIndex + index / 8] >> (index % 8) & 1 == 1
    }

    /// The rows from top to bottom, each from left to right, `true` for a
    /// dark module.
    public var rows: [[Bool]] {
        (0..<size).map { y in (0..<size).map { x in self[x, y] } }
    }

    public var description: String {
        rows.map { row in row.map { $0 ? "██" : "  " }.joined() }.joined(separator: "\n")
    }
}

/// An image for the middle of a code, such as a logo. The modules it covers
/// are left out, and it is drawn only as large as the code can take and still
/// scan, so a higher error correction level leaves it more room.
public final class CenterImage: Sendable {
    let bindings: OpenQRBindings.CenterImage

    /// An image given as SVG markup, which is copied into the code. `alpha` is
    /// the image's alpha channel at `width` by `height` pixels, one byte a
    /// pixel. The modules under its opaque pixels are the ones the image
    /// hides.
    public init(svg: String, alpha: Data, width: Int, height: Int) throws {
        let (width, height): (UInt16, UInt16) = (
            try narrow(width, "width"), try narrow(height, "height")
        )
        bindings = try native {
            try OpenQRBindings.CenterImage.fromSvg(svg: svg, alpha: alpha, width: width, height: height)
        }
    }

    /// An image the code's SVG links to. Without `alpha` the whole rectangle
    /// hides the modules under it.
    public init(url: URL, width: Int, height: Int, alpha: Data? = nil) throws {
        let (width, height): (UInt16, UInt16) = (
            try narrow(width, "width"), try narrow(height, "height")
        )
        bindings = try native {
            try OpenQRBindings.CenterImage.fromUrl(
                url: url.absoluteString, width: width, height: height, alpha: alpha)
        }
    }
}

/// One generated QR code. Take it as `svg`, `png(size:)` or `matrix`.
public final class QRCode: Sendable, CustomStringConvertible {
    /// How text is split into segments: `.optimal` for the fewest bits,
    /// `.uniform` for one segment.
    public typealias Segmentation = OpenQRBindings.Segmentation

    /// Whether text may use Kanji mode: `.auto` or `.never`.
    public typealias KanjiMode = OpenQRBindings.KanjiMode

    /// One hand-picked stretch of a message. An array of them is encoded in
    /// the order given.
    public enum InputSegment: Equatable, Sendable {
        /// Text, split over the modes that make it smallest.
        case auto(String)
        /// The digits 0 to 9.
        case numeric(String)
        /// Digits, upper case letters, space and `$%*+-./:`.
        case alphanumeric(String)
        /// Characters of JIS X 0208, which is most Japanese text.
        case kanji(String)
        /// Characters of GB2312, which is most simplified Chinese text. The
        /// mode is a Chinese national extension (GB/T 18284), not part of
        /// the QR standard, and most readers outside China cannot read it.
        case hanzi(String)
        /// Bytes as they are. Readers take them as UTF-8 when they are valid
        /// UTF-8, unless an `eci` segment before them says otherwise.
        case byte(Data)
        /// An Extended Channel Interpretation assignment number, 0 to
        /// 999999, naming the character set of the `byte` segments after it:
        /// 26 for UTF-8, 3 for ISO-8859-1, 20 for Shift JIS.
        case eci(Int)

        func bindings() throws -> OpenQRBindings.InputSegment {
            switch self {
            case .auto(let text): return .auto(text: text)
            case .numeric(let text): return .numeric(text: text)
            case .alphanumeric(let text): return .alphanumeric(text: text)
            case .kanji(let text): return .kanji(text: text)
            case .hanzi(let text): return .hanzi(text: text)
            case .byte(let bytes): return .byte(bytes: bytes)
            case .eci(let assignmentNumber):
                return .eci(assignmentNumber: try narrow(assignmentNumber, "ECI assignment number"))
            }
        }
    }

    /// What to change in how one part of a code is drawn. A property left
    /// `nil` keeps the value of the base style.
    public struct ShapeStyle: Equatable, Sendable {
        /// A hex color: `#rgb`, `#rrggbb` or `#rrggbbaa`.
        public var color: String?
        /// The corner radii, in modules.
        public var topLeftRadius: Double?
        public var topRightRadius: Double?
        public var bottomRightRadius: Double?
        public var bottomLeftRadius: Double?

        public init(
            color: String? = nil,
            topLeftRadius: Double? = nil,
            topRightRadius: Double? = nil,
            bottomRightRadius: Double? = nil,
            bottomLeftRadius: Double? = nil
        ) {
            self.color = color
            self.topLeftRadius = topLeftRadius
            self.topRightRadius = topRightRadius
            self.bottomRightRadius = bottomRightRadius
            self.bottomLeftRadius = bottomLeftRadius
        }

        var bindings: OpenQRBindings.ShapeStyle {
            OpenQRBindings.ShapeStyle(
                color: color,
                topLeftRadius: topLeftRadius.map(Float.init),
                topRightRadius: topRightRadius.map(Float.init),
                bottomRightRadius: bottomRightRadius.map(Float.init),
                bottomLeftRadius: bottomLeftRadius.map(Float.init))
        }
    }

    /// A `ShapeStyle` for the finders and the alignment patterns.
    public struct RotatingShapeStyle: Equatable, Sendable {
        /// A hex color: `#rgb`, `#rrggbb` or `#rrggbbaa`.
        public var color: String?
        /// The corner radii, in modules.
        public var topLeftRadius: Double?
        public var topRightRadius: Double?
        public var bottomRightRadius: Double?
        public var bottomLeftRadius: Double?
        /// Turn the shape with the corner of the code it is in, so that the
        /// same corner of every finder points outward.
        public var rotates: Bool?

        public init(
            color: String? = nil,
            topLeftRadius: Double? = nil,
            topRightRadius: Double? = nil,
            bottomRightRadius: Double? = nil,
            bottomLeftRadius: Double? = nil,
            rotates: Bool? = nil
        ) {
            self.color = color
            self.topLeftRadius = topLeftRadius
            self.topRightRadius = topRightRadius
            self.bottomRightRadius = bottomRightRadius
            self.bottomLeftRadius = bottomLeftRadius
            self.rotates = rotates
        }

        var bindings: OpenQRBindings.RotatingShapeStyle {
            OpenQRBindings.RotatingShapeStyle(
                color: color,
                topLeftRadius: topLeftRadius.map(Float.init),
                topRightRadius: topRightRadius.map(Float.init),
                bottomRightRadius: bottomRightRadius.map(Float.init),
                bottomLeftRadius: bottomLeftRadius.map(Float.init),
                rotate: rotates)
        }
    }

    /// How each part of a code is drawn: a base style and what to change in
    /// it.
    public struct Style: Equatable, Sendable {
        /// A ready-made style to start from: `.rounded` or `.square`.
        public typealias Base = OpenQRBindings.StyleBase

        /// How modules that touch are drawn: `.individual`,
        /// `.combinedCurved` or `.combinedFlat`.
        public typealias ModuleNeighborStyle = OpenQRBindings.ModuleNeighborStyle

        public var base: Base
        /// The outer ring of the three finders.
        public var finderOuter: RotatingShapeStyle?
        /// The dot in the middle of the three finders.
        public var finderInner: RotatingShapeStyle?
        /// The outer ring of the alignment patterns.
        public var alignmentOuter: RotatingShapeStyle?
        /// The dot in the middle of the alignment patterns.
        public var alignmentInner: RotatingShapeStyle?
        /// The outer ring of the alignment pattern in the middle of the code.
        public var alignmentCenterOuter: ShapeStyle?
        /// The dot of the alignment pattern in the middle of the code.
        public var alignmentCenterInner: ShapeStyle?
        public var modules: ShapeStyle?
        public var modulesNeighborStyle: ModuleNeighborStyle?
        public var background: ShapeStyle?
        /// Modules of background around the code.
        public var backgroundPadding: Double?
        /// Leave out the modules of the bottom right corner that a rounded
        /// finder would have left out had there been one.
        public var roundsBottomRight: Bool?

        public init(
            base: Base = .rounded,
            finderOuter: RotatingShapeStyle? = nil,
            finderInner: RotatingShapeStyle? = nil,
            alignmentOuter: RotatingShapeStyle? = nil,
            alignmentInner: RotatingShapeStyle? = nil,
            alignmentCenterOuter: ShapeStyle? = nil,
            alignmentCenterInner: ShapeStyle? = nil,
            modules: ShapeStyle? = nil,
            modulesNeighborStyle: ModuleNeighborStyle? = nil,
            background: ShapeStyle? = nil,
            backgroundPadding: Double? = nil,
            roundsBottomRight: Bool? = nil
        ) {
            self.base = base
            self.finderOuter = finderOuter
            self.finderInner = finderInner
            self.alignmentOuter = alignmentOuter
            self.alignmentInner = alignmentInner
            self.alignmentCenterOuter = alignmentCenterOuter
            self.alignmentCenterInner = alignmentCenterInner
            self.modules = modules
            self.modulesNeighborStyle = modulesNeighborStyle
            self.background = background
            self.backgroundPadding = backgroundPadding
            self.roundsBottomRight = roundsBottomRight
        }

        var bindings: OpenQRBindings.Style {
            OpenQRBindings.Style(
                base: base,
                finderOuter: finderOuter?.bindings,
                finderInner: finderInner?.bindings,
                alignmentOuter: alignmentOuter?.bindings,
                alignmentInner: alignmentInner?.bindings,
                alignmentCenterOuter: alignmentCenterOuter?.bindings,
                alignmentCenterInner: alignmentCenterInner?.bindings,
                modules: modules?.bindings,
                modulesNeighborStyle: modulesNeighborStyle,
                background: background?.bindings,
                backgroundPadding: backgroundPadding.map(Float.init),
                roundBottomRight: roundsBottomRight)
        }
    }

    /// How the SVG is written.
    public struct SVGOptions: Equatable, Sendable {
        /// Add a transparent overlay that names every part of the code.
        public var includesOverlay: Bool
        public var minifies: Bool
        /// Leave out the fill and stroke of shapes drawn in the SVG
        /// defaults, black fill and no stroke.
        public var assumesDefaultColors: Bool

        public init(
            includesOverlay: Bool = false, minifies: Bool = false,
            assumesDefaultColors: Bool = false
        ) {
            self.includesOverlay = includesOverlay
            self.minifies = minifies
            self.assumesDefaultColors = assumesDefaultColors
        }
    }

    /// How to encode and draw a code. Every property has a default.
    public struct Options: Sendable {
        /// The lowest level the code may have.
        public var errorCorrectionLevel: ErrorCorrectionLevel
        /// Raise the error correction level as far as the chosen version has
        /// room for.
        public var autoUpgradesErrorCorrectionLevel: Bool
        /// The smallest version to use, 1 to 40.
        public var minVersion: Int
        /// The mask pattern, 0 to 7, or `nil` for the one with the lowest
        /// penalty score.
        public var maskPattern: Int?
        /// Write the host of a URL in upper case when that makes the code
        /// smaller or sturdier.
        public var autoCapitalizesDomain: Bool
        public var segmentation: Segmentation
        /// Write the bytes of text in a smaller charset than UTF-8, declared
        /// with an ECI, when that makes the code smaller or sturdier. Many
        /// readers ignore ECIs and show such text as garbage.
        public var usesAutoECI: Bool
        public var kanjiMode: KanjiMode
        /// Marks the message as GS1 or AIM formatted data.
        public var fnc1: FNC1?
        /// Makes the code one part of a message spread over several codes.
        /// `QRCodeSequence` ignores it.
        public var structuredAppend: StructuredAppend?
        public var style: Style
        public var svg: SVGOptions
        /// An image for the middle of the code.
        public var image: CenterImage?
        /// The widest the image may be, as a fraction of the code's width, 0
        /// to 1.
        public var maxImageSize: Double
        /// Clear space on every side of the image, as a fraction of the
        /// code's width, 0 to 0.5.
        public var imageMargin: Double

        public init(
            errorCorrectionLevel: ErrorCorrectionLevel = .low,
            autoUpgradesErrorCorrectionLevel: Bool = true,
            minVersion: Int = 1,
            maskPattern: Int? = nil,
            autoCapitalizesDomain: Bool = true,
            segmentation: Segmentation = .optimal,
            usesAutoECI: Bool = false,
            kanjiMode: KanjiMode = .auto,
            fnc1: FNC1? = nil,
            structuredAppend: StructuredAppend? = nil,
            style: Style = Style(),
            svg: SVGOptions = SVGOptions(),
            image: CenterImage? = nil,
            maxImageSize: Double = 1,
            imageMargin: Double = 0.05
        ) {
            self.errorCorrectionLevel = errorCorrectionLevel
            self.autoUpgradesErrorCorrectionLevel = autoUpgradesErrorCorrectionLevel
            self.minVersion = minVersion
            self.maskPattern = maskPattern
            self.autoCapitalizesDomain = autoCapitalizesDomain
            self.segmentation = segmentation
            self.usesAutoECI = usesAutoECI
            self.kanjiMode = kanjiMode
            self.fnc1 = fnc1
            self.structuredAppend = structuredAppend
            self.style = style
            self.svg = svg
            self.image = image
            self.maxImageSize = maxImageSize
            self.imageMargin = imageMargin
        }

        func bindings() throws -> OpenQRBindings.QrOptions {
            let nativeFnc1: OpenQRBindings.Fnc1?
            switch fnc1 {
            case nil: nativeFnc1 = nil
            case .gs1: nativeFnc1 = .gs1
            case .aim(let applicationIndicator):
                nativeFnc1 = .aim(
                    applicationIndicator: try narrow(applicationIndicator, "application indicator"))
            }
            return OpenQRBindings.QrOptions(
                errorCorrectionLevel: errorCorrectionLevel,
                autoUpgradeErrorCorrectionLevel: autoUpgradesErrorCorrectionLevel,
                minVersion: try narrow(minVersion, "smallest version"),
                maskPattern: try maskPattern.map { try narrow($0, "mask pattern") },
                autoCapitalizeDomain: autoCapitalizesDomain,
                segmentation: segmentation,
                autoEci: usesAutoECI,
                kanjiMode: kanjiMode,
                fnc1: nativeFnc1,
                structuredAppend: try structuredAppend.map {
                    OpenQRBindings.StructuredAppend(
                        index: try narrow($0.index, "index"), total: try narrow($0.total, "total"),
                        parity: try narrow($0.parity, "parity"))
                },
                style: style.bindings,
                svg: OpenQRBindings.SvgOptions(
                    withOverlay: svg.includesOverlay, minify: svg.minifies,
                    assumeDefaultColors: svg.assumesDefaultColors),
                image: image?.bindings,
                maxImageSize: Float(maxImageSize),
                imageMargin: Float(imageMargin)
            )
        }
    }

    /// One segment a message was encoded as.
    public struct Segment: Equatable, Sendable {
        /// What a segment of a generated code holds.
        public typealias Mode = OpenQRBindings.EncodedSegmentMode

        public let mode: Mode
        /// The text of a data segment, the assignment number of an ECI, the
        /// application indicator of an AIM FNC1, or the position of a
        /// structured append code, such as `1/3`.
        public let text: String
        /// The bits the segment takes, with its mode indicator and character
        /// count.
        public let bitCount: Int
    }

    /// How a generated code was encoded.
    public struct Details: Equatable, Sendable {
        public let segments: [Segment]
        /// Width and height of the SVG in its own units, where a module is 1.
        public let svgSize: Double
    }

    private let bindings: OpenQRBindings.QrCode

    init(_ bindings: OpenQRBindings.QrCode) {
        self.bindings = bindings
    }

    /// Encodes `text` in the smallest code that holds it.
    public convenience init(_ text: String, options: Options = Options()) throws {
        let options = try options.bindings()
        self.init(try native { try OpenQRBindings.QrCode(text: text, options: options) })
    }

    /// Encodes `data` as it is.
    public convenience init(_ data: Data, options: Options = Options()) throws {
        let options = try options.bindings()
        self.init(try native { try OpenQRBindings.QrCode.fromBytes(bytes: data, options: options) })
    }

    /// Encodes `segments` in the order given.
    public convenience init(_ segments: [InputSegment], options: Options = Options()) throws {
        let (segments, options) = (try segments.map { try $0.bindings() }, try options.bindings())
        self.init(
            try native { try OpenQRBindings.QrCode.fromSegments(segments: segments, options: options) })
    }

    /// The code as an SVG document in which one module is one unit.
    public var svg: String { bindings.svg() }

    /// The code as plain modules, without the styling, the padding or the
    /// image.
    public var matrix: BitMatrix { BitMatrix(bindings.modules()) }

    /// The symbol version, 1 to 40.
    public var version: Int { Int(bindings.version()) }

    /// The level the code ended up with, which is higher than the one asked
    /// for when the version had room to spare.
    public var errorCorrectionLevel: ErrorCorrectionLevel { bindings.errorCorrectionLevel() }

    /// The mask pattern, 0 to 7.
    public var maskPattern: Int { Int(bindings.maskPattern()) }

    /// How the message was encoded, for showing or checking it.
    public var details: Details {
        let details = bindings.details()
        return Details(
            segments: details.segments.map {
                Segment(mode: $0.mode, text: $0.text, bitCount: Int($0.bitCount))
            },
            svgSize: Double(details.svgSize))
    }

    /// The code as a PNG of `size` by `size` pixels.
    public func png(size: Int) throws -> Data {
        let size: UInt32 = try narrow(size, "PNG size")
        return try native { try bindings.png(size: size) }
    }

    public var description: String {
        "QRCode(version: \(version), errorCorrectionLevel: \(errorCorrectionLevel))"
    }
}

/// One message spread over up to 16 QR codes of the same version with
/// Structured Append. It is the collection of those codes, in the order
/// scanners put the message back together. Text is only cut between
/// characters.
public struct QRCodeSequence: RandomAccessCollection, Sendable {
    private let codes: [QRCode]
    /// The byte every code carries to identify the message: every byte of it
    /// XORed together.
    public let parity: Int

    private init(_ bindings: OpenQRBindings.QrCodeSequence) {
        codes = bindings.symbols().map(QRCode.init)
        parity = Int(bindings.parity())
    }

    /// Splits `text` over `count` codes, 1 to 16.
    public init(_ text: String, count: Int, options: QRCode.Options = QRCode.Options()) throws {
        let (count, options): (UInt8, OpenQRBindings.QrOptions) = (
            try narrow(count, "count"), try options.bindings()
        )
        self.init(
            try native {
                try OpenQRBindings.QrCodeSequence(text: text, symbolCount: count, options: options)
            })
    }

    /// Splits `data` over `count` codes, 1 to 16.
    public init(_ data: Data, count: Int, options: QRCode.Options = QRCode.Options()) throws {
        let (count, options): (UInt8, OpenQRBindings.QrOptions) = (
            try narrow(count, "count"), try options.bindings()
        )
        self.init(
            try native {
                try OpenQRBindings.QrCodeSequence.fromBytes(
                    bytes: data, symbolCount: count, options: options)
            })
    }

    /// Splits `segments` over `count` codes, 1 to 16.
    public init(
        _ segments: [QRCode.InputSegment], count: Int, options: QRCode.Options = QRCode.Options()
    ) throws {
        let (count, options): (UInt8, OpenQRBindings.QrOptions) = (
            try narrow(count, "count"), try options.bindings()
        )
        let segments = try segments.map { try $0.bindings() }
        self.init(
            try native {
                try OpenQRBindings.QrCodeSequence.fromSegments(
                    segments: segments, symbolCount: count, options: options)
            })
    }

    public var startIndex: Int { codes.startIndex }
    public var endIndex: Int { codes.endIndex }
    public subscript(position: Int) -> QRCode { codes[position] }
}

/// Where a code sits in a message split over several codes.
public struct StructuredAppend: Equatable, Sendable {
    /// Position of this code in the sequence, starting at 0.
    public let index: Int
    /// How many codes the sequence has, 1 to 16.
    public let total: Int
    /// Every byte of the whole message XORed together.
    public let parity: Int

    public init(index: Int, total: Int, parity: Int) {
        self.index = index
        self.total = total
        self.parity = parity
    }
}

/// The FNC1 marker of a code whose message follows an industry format.
public enum FNC1: Equatable, Sendable {
    /// FNC1 in first position: GS1 data.
    case gs1
    /// FNC1 in second position: a format of an AIM member, named by its
    /// application indicator: 0 to 99 for a two digit number, or 100 plus
    /// the ASCII code of a letter.
    case aim(applicationIndicator: Int)
}

/// What a module of a code is for.
public enum ModuleRole: Equatable, Sendable {
    case unset, finder, timing, alignment, format, version, darkModule
    /// The zero bits that end the data.
    case terminator
    /// Filler after the data, up to the code's capacity.
    case padding
    case errorCorrection
    /// Bits left over once every codeword is placed.
    case remainder
    /// Data of the segment at `index` of the details' `segments`.
    case segment(index: Int)

    init(_ role: UInt16) {
        switch role {
        case 1: self = .finder
        case 2: self = .timing
        case 3: self = .alignment
        case 4: self = .format
        case 5: self = .version
        case 6: self = .darkModule
        case 7: self = .terminator
        case 8: self = .padding
        case 9: self = .errorCorrection
        case 10: self = .remainder
        case 1000...: self = .segment(index: Int(role) - 1000)
        default: self = .unset
        }
    }
}

/// One QR code found in an image.
public struct ScannedCode: Sendable {
    /// One stretch of a scanned code's data bit stream, from its mode
    /// indicator to its last bit.
    public struct Segment: Equatable, Sendable {
        /// What a segment of a scanned code holds.
        public typealias Mode = OpenQRBindings.SegmentMode

        public let mode: Mode
        /// The text of a data segment or the charset name of an ECI.
        public let text: String
        /// The bits of the data stream the segment takes.
        public let bits: Range<Int>
        /// The assignment number of an ECI segment.
        public let eci: Int?
        /// The application indicator of an FNC1 in second position.
        public let applicationIndicator: Int?
    }

    /// What `QRScanner.Options.includesDetails` adds to a scanned code.
    public struct Details: Sendable {
        /// The stretches of the data bit stream, in order.
        public let segments: [Segment]
        /// The modules as they were sampled from the image.
        public let matrix: BitMatrix
        private let roles: [UInt16]

        init(_ bindings: OpenQRBindings.ScanDetails) {
            segments = bindings.segments.map {
                Segment(
                    mode: $0.mode, text: $0.text, bits: Int($0.startBit)..<Int($0.endBit),
                    eci: $0.eci.map(Int.init),
                    applicationIndicator: $0.applicationIndicator.map(Int.init))
            }
            matrix = BitMatrix(bindings.modules)
            roles = bindings.moduleRoles
        }

        /// What the module in column `x` of row `y` is for.
        public func role(x: Int, y: Int) -> ModuleRole {
            let size = matrix.size
            precondition(
                (0..<size).contains(x) && (0..<size).contains(y),
                "Module \(x), \(y) is outside a \(size) by \(size) matrix")
            return ModuleRole(roles[y * size + x])
        }
    }

    /// The message as text. Shift JIS, GB18030 and other charsets are
    /// converted.
    public let text: String
    /// The message as the bytes the code holds, before any conversion.
    public let bytes: Data
    /// Top left, top right, bottom right and bottom left, as the code itself
    /// is oriented, in pixels from the image's top left corner.
    public let corners: [CGPoint]
    /// The symbol version, 1 to 40.
    public let version: Int
    /// The mask pattern, 0 to 7.
    public let maskPattern: Int
    public let errorCorrectionLevel: ErrorCorrectionLevel
    /// Set when the code is one part of a message split over several codes.
    public let structuredAppend: StructuredAppend?
    /// Set when the code marks its message as GS1 or AIM formatted data.
    public let fnc1: FNC1?
    /// The segments and sampled modules, when the scan asked for details.
    public let details: Details?

    init(_ bindings: OpenQRBindings.ScannedCode) {
        text = bindings.text
        bytes = bindings.bytes
        corners = bindings.corners.map { CGPoint(x: CGFloat($0.x), y: CGFloat($0.y)) }
        version = Int(bindings.version)
        maskPattern = Int(bindings.mask)
        errorCorrectionLevel = bindings.errorCorrectionLevel
        structuredAppend = bindings.structuredAppend.map {
            StructuredAppend(index: Int($0.index), total: Int($0.total), parity: Int($0.parity))
        }
        switch bindings.fnc1 {
        case nil: fnc1 = nil
        case .gs1: fnc1 = .gs1
        case .aim(let applicationIndicator):
            fnc1 = .aim(applicationIndicator: Int(applicationIndicator))
        }
        details = bindings.details.map(Details.init)
    }
}

/// Collects the scanned codes of one message that was split over several
/// codes, in any order and from any number of scans, and joins them once
/// every part has been seen.
public struct ScannedSequence: Sendable {
    private var parts: [ScannedCode?] = []

    /// The byte every part carries to identify the message, once a part has
    /// arrived.
    public private(set) var parity: Int?

    public init() {}

    /// Starts with `codes`, as if each had been passed to `add(_:)`.
    public init(_ codes: some Sequence<ScannedCode>) {
        for code in codes {
            add(code)
        }
    }

    /// Takes one scanned code and returns whether it is a part of this
    /// message. That is `false` for a code that is not part of a split
    /// message, and for a part of another message than the one the first
    /// part belonged to. A part that was already added is kept as it was.
    @discardableResult
    public mutating func add(_ code: ScannedCode) -> Bool {
        guard let header = code.structuredAppend, (0..<header.total).contains(header.index) else {
            return false
        }
        if parts.isEmpty {
            parity = header.parity
            parts = Array(repeating: nil, count: header.total)
        } else if parts.count != header.total || parity != header.parity {
            return false
        }
        if parts[header.index] == nil {
            parts[header.index] = code
        }
        return true
    }

    /// How many codes the message was split over, once a part has arrived.
    public var total: Int? { parts.isEmpty ? nil : parts.count }

    /// The positions, starting at 0, of the parts still to be scanned.
    public var missingIndices: [Int] { parts.indices.filter { parts[$0] == nil } }

    /// Whether every part has arrived.
    public var isComplete: Bool { complete != nil }

    /// The whole message as text, once every part has arrived.
    public var text: String? { complete?.map(\.text).joined() }

    /// The whole message as the bytes the codes hold, once every part has
    /// arrived.
    public var bytes: Data? { complete.map { Data($0.map(\.bytes).joined()) } }

    /// Forgets every part, to collect another message.
    public mutating func removeAll() {
        parts = []
        parity = nil
    }

    private var complete: [ScannedCode]? {
        let present = parts.compactMap { $0 }
        return present.isEmpty || present.count != parts.count ? nil : present
    }
}

/// Finds and reads the QR codes in images. Loading the networks takes a
/// moment, so make one scanner and reuse it for every frame. It can be shared
/// between threads.
public final class QRScanner: Sendable {
    /// How hard the scanner works on a difficult frame: `.low`, `.medium` or
    /// `.high`.
    public typealias Effort = OpenQRBindings.Effort

    /// Settings for one scan.
    public struct Options: Sendable {
        /// How hard the scanner works before giving up on a frame.
        public var effort: Effort
        /// Also report the segments and sampled modules of every code, which
        /// most apps never look at.
        public var includesDetails: Bool

        public init(effort: Effort = .high, includesDetails: Bool = false) {
            self.effort = effort
            self.includesDetails = includesDetails
        }

        var bindings: OpenQRBindings.ScanOptions {
            OpenQRBindings.ScanOptions(effort: effort, details: includesDetails)
        }
    }

    private let bindings: OpenQRBindings.QrScanner

    public init() throws {
        bindings = try native { try OpenQRBindings.QrScanner() }
    }

    /// Scans an image, whatever its pixel format.
    public func scan(_ image: CGImage, options: Options = Options()) throws -> [ScannedCode] {
        let (width, height) = (image.width, image.height)
        var pixels = Data(count: width * height * 4)
        let drawn = pixels.withUnsafeMutableBytes { buffer -> Bool in
            guard
                let context = CGContext(
                    data: buffer.baseAddress, width: width, height: height, bitsPerComponent: 8,
                    bytesPerRow: width * 4, space: CGColorSpaceCreateDeviceRGB(),
                    bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)
            else { return false }
            context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
            return true
        }
        guard drawn else {
            throw OpenQRError.scan("Could not read the pixels of a \(width) by \(height) image")
        }
        return try scan(rgba: pixels, width: width, height: height, options: options)
    }

    /// Scans pixels of 4 bytes each: red, green, blue, then alpha, which is
    /// ignored. Rows are packed one after another.
    public func scan(
        rgba pixels: Data, width: Int, height: Int, options: Options = Options()
    ) throws -> [ScannedCode] {
        let (width, height): (UInt32, UInt32) = (
            try narrow(width, "width"), try narrow(height, "height")
        )
        return try native {
            try bindings.scanRgba(
                pixels: pixels, width: width, height: height, options: options.bindings)
        }.map(ScannedCode.init)
    }

    /// Scans pixels of 1 byte each, such as the luma plane of a camera frame.
    /// Each row starts `bytesPerRow` bytes after the one before it, which is
    /// `width` unless rows are padded.
    public func scan(
        gray pixels: Data, width: Int, height: Int, bytesPerRow: Int? = nil,
        options: Options = Options()
    ) throws -> [ScannedCode] {
        let (width, height, bytesPerRow): (UInt32, UInt32, UInt32) = (
            try narrow(width, "width"), try narrow(height, "height"),
            try narrow(bytesPerRow ?? width, "bytes per row")
        )
        return try native {
            try bindings.scanGray(
                pixels: pixels, width: width, height: height, rowStride: bytesPerRow,
                options: options.bindings)
        }.map(ScannedCode.init)
    }
}
