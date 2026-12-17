import CoreGraphics
import Foundation
import OpenQRBindings

/// One generated QR code. Take it as `svg`, `png(size:)` or `matrix`.
///
/// Codes are equal when they were encoded and drawn the same.
public struct QRCode: Hashable, Sendable, CustomStringConvertible {
    /// The code as an SVG document in which one module is one unit.
    public let svg: String
    /// Width and height of the SVG in its own units, where a module is 1.
    public let svgSize: Double
    /// The code as plain modules, without the styling, the padding or the
    /// image.
    public let matrix: BitMatrix
    /// The symbol version, 1 to 40.
    public let version: Int
    /// The level the code ended up with, which is higher than the one asked
    /// for when the version had room to spare.
    public let errorCorrectionLevel: ErrorCorrectionLevel
    /// The mask pattern, 0 to 7.
    public let maskPattern: Int
    /// The segments the message was encoded as, in order.
    public let segments: [Segment]

    init(_ bindings: OpenQRBindings.QrCode) {
        svg = bindings.svg
        svgSize = Double(bindings.svgSize)
        matrix = BitMatrix(bindings.matrix)
        version = Int(bindings.version)
        errorCorrectionLevel = ErrorCorrectionLevel(bindings.errorCorrectionLevel)
        maskPattern = Int(bindings.maskPattern)
        segments = bindings.segments.map {
            Segment(mode: SegmentMode($0.mode), text: $0.text, bitCount: Int($0.bitCount))
        }
    }

    private init(_ data: OpenQRBindings.QrData, _ options: Options) throws {
        let options = try options.bindings()
        self.init(
            try native { try OpenQRBindings.generateQrCode(data: data, options: options) })
    }

    /// Encodes `text` in the smallest code that holds it.
    public init(_ text: String, options: Options = Options()) throws {
        try self.init(.text(text: text), options)
    }

    /// Encodes `data` as it is.
    public init(_ data: Data, options: Options = Options()) throws {
        try self.init(.bytes(bytes: data), options)
    }

    /// Encodes `segments` in the order given.
    public init(_ segments: [InputSegment], options: Options = Options()) throws {
        try self.init(.segments(segments: try segments.map { try $0.bindings() }), options)
    }

    /// The code as a PNG of `size` by `size` pixels, 1 to 16384.
    public func png(size: Int = 512) throws -> Data {
        let size: UInt32 = try narrow(size, "PNG size")
        return try native { try OpenQRBindings.svgToPng(svg: svg, size: size) }
    }

    public var description: String {
        "QRCode(version: \(version), errorCorrectionLevel: \(errorCorrectionLevel))"
    }

    /// One segment a message was encoded as.
    public struct Segment: Hashable, Sendable {
        public let mode: SegmentMode
        /// The text of a data segment, the assignment number of an ECI, the
        /// application indicator of an AIM FNC1, or the position of a
        /// structured append code, such as `1/3`.
        public let text: String
        /// The bits the segment takes, with its mode indicator and character
        /// count.
        public let bitCount: Int
    }
}

// MARK: Options

extension QRCode {
    /// How text is split into segments.
    public enum Segmentation: Hashable, Sendable {
        /// Mix modes so the text takes as few bits as possible.
        case optimal
        /// One segment, in the densest mode that holds every character.
        case uniform

        var bindings: OpenQRBindings.Segmentation {
            switch self {
            case .optimal: return .optimal
            case .uniform: return .uniform
            }
        }
    }

    /// Whether text may use Kanji mode, which holds a kanji or kana in 13 bits
    /// where UTF-8 bytes take 24.
    public enum KanjiMode: Hashable, Sendable {
        /// Kanji mode wherever it makes the code smaller.
        case auto
        /// Japanese text as UTF-8 bytes. The code is larger, but some readers
        /// get Kanji mode wrong.
        case never

        var bindings: OpenQRBindings.KanjiMode {
            switch self {
            case .auto: return .auto
            case .never: return .never
            }
        }
    }

    /// One hand-picked stretch of a message. An array of them is encoded in
    /// the order given.
    public enum InputSegment: Hashable, Sendable {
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

    /// A color, as a hex string literal or from a `CGColor`.
    public struct Color: Hashable, Sendable, ExpressibleByStringLiteral {
        /// `nil` for a `CGColor` that has no sRGB value, such as a pattern.
        private let hex: String?

        /// `#rgb`, `#rrggbb` or `#rrggbbaa`.
        public init(hex: String) {
            self.hex = hex
        }

        public init(stringLiteral hex: String) {
            self.init(hex: hex)
        }

        /// The nearest sRGB color. Take a UIKit, AppKit or SwiftUI color
        /// through its `cgColor`.
        public init(_ color: CGColor) {
            guard let sRGB = CGColorSpace(name: CGColorSpace.sRGB),
                let converted = color.converted(
                    to: sRGB, intent: .defaultIntent, options: nil),
                let components = converted.components, components.count == 4
            else {
                hex = nil
                return
            }
            hex = components.reduce(into: "#") { hex, component in
                let byte = Int((min(max(component, 0), 1) * 255).rounded())
                hex += String(format: "%02x", byte)
            }
        }

        func hexString() throws -> String {
            guard let hex else {
                throw OpenQRError.invalidArgument("The color cannot be converted to sRGB")
            }
            return hex
        }
    }

    /// What to change in how one part of a code is drawn. A property left
    /// `nil` keeps the value of the base style.
    public struct ShapeStyle: Hashable, Sendable {
        public var color: Color?
        /// The radius of every corner without one of its own, in modules.
        public var radius: Double?
        public var topLeftRadius: Double?
        public var topRightRadius: Double?
        public var bottomRightRadius: Double?
        public var bottomLeftRadius: Double?

        public init(
            color: Color? = nil,
            radius: Double? = nil,
            topLeftRadius: Double? = nil,
            topRightRadius: Double? = nil,
            bottomRightRadius: Double? = nil,
            bottomLeftRadius: Double? = nil
        ) {
            self.color = color
            self.radius = radius
            self.topLeftRadius = topLeftRadius
            self.topRightRadius = topRightRadius
            self.bottomRightRadius = bottomRightRadius
            self.bottomLeftRadius = bottomLeftRadius
        }

        func bindings() throws -> OpenQRBindings.ShapeStyle {
            OpenQRBindings.ShapeStyle(
                color: try color?.hexString(),
                radius: radius.map(Float.init),
                topLeftRadius: topLeftRadius.map(Float.init),
                topRightRadius: topRightRadius.map(Float.init),
                bottomRightRadius: bottomRightRadius.map(Float.init),
                bottomLeftRadius: bottomLeftRadius.map(Float.init),
                rotate: nil)
        }
    }

    /// A `ShapeStyle` for the finders and the alignment patterns.
    public struct RotatingShapeStyle: Hashable, Sendable {
        public var color: Color?
        /// The radius of every corner without one of its own, in modules.
        public var radius: Double?
        public var topLeftRadius: Double?
        public var topRightRadius: Double?
        public var bottomRightRadius: Double?
        public var bottomLeftRadius: Double?
        /// Turn the shape with the corner of the code it is in, so that the
        /// same corner of every finder points outward.
        public var rotates: Bool?

        public init(
            color: Color? = nil,
            radius: Double? = nil,
            topLeftRadius: Double? = nil,
            topRightRadius: Double? = nil,
            bottomRightRadius: Double? = nil,
            bottomLeftRadius: Double? = nil,
            rotates: Bool? = nil
        ) {
            self.color = color
            self.radius = radius
            self.topLeftRadius = topLeftRadius
            self.topRightRadius = topRightRadius
            self.bottomRightRadius = bottomRightRadius
            self.bottomLeftRadius = bottomLeftRadius
            self.rotates = rotates
        }

        func bindings() throws -> OpenQRBindings.ShapeStyle {
            OpenQRBindings.ShapeStyle(
                color: try color?.hexString(),
                radius: radius.map(Float.init),
                topLeftRadius: topLeftRadius.map(Float.init),
                topRightRadius: topRightRadius.map(Float.init),
                bottomRightRadius: bottomRightRadius.map(Float.init),
                bottomLeftRadius: bottomLeftRadius.map(Float.init),
                rotate: rotates)
        }
    }

    /// How each part of a code is drawn: a base style and what to change in
    /// it.
    public struct Style: Hashable, Sendable {
        /// A ready-made style to start from.
        public enum Base: Hashable, Sendable {
            /// Rounded finders and modules on a rounded white background with
            /// a 1.5 module quiet zone.
            case rounded
            /// Black square modules on a white background with a 4 module
            /// quiet zone.
            case square

            var bindings: OpenQRBindings.StyleBase {
                switch self {
                case .rounded: return .rounded
                case .square: return .square
                }
            }
        }

        /// How modules that touch are drawn.
        public enum ModuleNeighborStyle: Hashable, Sendable {
            /// Every module by itself.
            case individual
            /// Touching modules as one shape whose inside corners are rounded
            /// too.
            case combinedCurved
            /// Touching modules as one shape, rounded only on its outside
            /// corners.
            case combinedFlat

            var bindings: OpenQRBindings.ModuleNeighborStyle {
                switch self {
                case .individual: return .individual
                case .combinedCurved: return .combinedCurved
                case .combinedFlat: return .combinedFlat
                }
            }
        }

        /// The default style.
        public static let rounded = Style(base: .rounded)
        /// A plain code of black squares.
        public static let square = Style(base: .square)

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

        func bindings() throws -> OpenQRBindings.Style {
            OpenQRBindings.Style(
                base: base.bindings,
                finderOuter: try finderOuter?.bindings(),
                finderInner: try finderInner?.bindings(),
                alignmentOuter: try alignmentOuter?.bindings(),
                alignmentInner: try alignmentInner?.bindings(),
                alignmentCenterOuter: try alignmentCenterOuter?.bindings(),
                alignmentCenterInner: try alignmentCenterInner?.bindings(),
                modules: try modules?.bindings(),
                modulesNeighborStyle: modulesNeighborStyle?.bindings,
                background: try background?.bindings(),
                backgroundPadding: backgroundPadding.map(Float.init),
                roundBottomRight: roundsBottomRight)
        }
    }

    /// How the SVG is written.
    public struct SVGOptions: Hashable, Sendable {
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
    public struct Options: Equatable, Sendable {
        /// The lowest level the code may have.
        public var minErrorCorrectionLevel: ErrorCorrectionLevel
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

        public init(
            minErrorCorrectionLevel: ErrorCorrectionLevel = .low,
            autoUpgradesErrorCorrectionLevel: Bool = true,
            minVersion: Int = 1,
            maskPattern: Int? = nil,
            autoCapitalizesDomain: Bool = true,
            segmentation: Segmentation = .optimal,
            usesAutoECI: Bool = false,
            kanjiMode: KanjiMode = .auto,
            fnc1: FNC1? = nil,
            structuredAppend: StructuredAppend? = nil,
            style: Style = .rounded,
            svg: SVGOptions = SVGOptions(),
            image: CenterImage? = nil
        ) {
            self.minErrorCorrectionLevel = minErrorCorrectionLevel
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
        }

        func bindings() throws -> OpenQRBindings.QrOptions {
            OpenQRBindings.QrOptions(
                minErrorCorrectionLevel: minErrorCorrectionLevel.bindings,
                autoUpgradeErrorCorrectionLevel: autoUpgradesErrorCorrectionLevel,
                minVersion: try narrow(minVersion, "smallest version"),
                maskPattern: try maskPattern.map { try narrow($0, "mask pattern") },
                autoCapitalizeDomain: autoCapitalizesDomain,
                segmentation: segmentation.bindings,
                autoEci: usesAutoECI,
                kanjiMode: kanjiMode.bindings,
                fnc1: try fnc1?.bindings(),
                structuredAppend: try structuredAppend?.bindings(),
                style: try style.bindings(),
                svg: OpenQRBindings.SvgOptions(
                    withOverlay: svg.includesOverlay, minify: svg.minifies,
                    assumeDefaultColors: svg.assumesDefaultColors),
                image: try image?.bindings())
        }
    }
}

/// One message spread over up to 16 QR codes of the same version with
/// Structured Append. It is the collection of those codes, in the order
/// scanners put the message back together. Text is only cut between
/// characters.
public struct QRCodeSequence: RandomAccessCollection, Hashable, Sendable {
    private let codes: [QRCode]
    /// The byte every code carries to identify the message: every byte of it
    /// XORed together.
    public let parity: Int

    private init(_ data: OpenQRBindings.QrData, _ count: Int, _ options: QRCode.Options) throws {
        let count: UInt8 = try narrow(count, "count")
        let options = try options.bindings()
        let sequence = try native {
            try OpenQRBindings.generateQrCodeSequence(data: data, count: count, options: options)
        }
        codes = sequence.codes.map(QRCode.init)
        parity = Int(sequence.parity)
    }

    /// Splits `text` over `count` codes, 1 to 16.
    public init(
        _ text: String, count: Int, options: QRCode.Options = QRCode.Options()
    ) throws {
        try self.init(.text(text: text), count, options)
    }

    /// Splits `data` over `count` codes, 1 to 16.
    public init(
        _ data: Data, count: Int, options: QRCode.Options = QRCode.Options()
    ) throws {
        try self.init(.bytes(bytes: data), count, options)
    }

    /// Splits `segments` over `count` codes, 1 to 16.
    public init(
        _ segments: [QRCode.InputSegment], count: Int, options: QRCode.Options = QRCode.Options()
    ) throws {
        try self.init(.segments(segments: try segments.map { try $0.bindings() }), count, options)
    }

    public var startIndex: Int { codes.startIndex }
    public var endIndex: Int { codes.endIndex }
    public subscript(position: Int) -> QRCode { codes[position] }
}
