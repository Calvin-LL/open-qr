// QR code generator and scanner.
//
// This file is the API apps use. The OqrBindings module under it is generated
// by UniFFI from the Rust library and can change shape between releases.

import CoreGraphics
import Foundation
import OqrBindings

/// How much damage a code survives: `.low`, `.medium`, `.quartile` or `.high`.
public typealias ErrorCorrectionLevel = OqrBindings.ErrorCorrectionLevel

/// What went wrong in the library.
public enum OqrError: Error, Equatable, LocalizedError {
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
    } catch let error as OqrBindings.OqrError {
        switch error {
        case .InvalidArgument(let message): throw OqrError.invalidArgument(message)
        case .Generate(let message): throw OqrError.generation(message)
        case .ModelLoad(let message): throw OqrError.modelLoad(message)
        case .Scan(let message): throw OqrError.scan(message)
        }
    }
}

/// `value` as the narrower integer the native library takes.
private func narrow<T: FixedWidthInteger>(_ value: Int, _ name: String) throws -> T {
    guard let narrowed = T(exactly: value) else {
        throw OqrError.invalidArgument("The \(name) must be \(T.min) to \(T.max), not \(value)")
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

    init(_ bindings: OqrBindings.BitMatrix) {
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
    let bindings: OqrBindings.CenterImage

    /// An image given as SVG markup, which is copied into the code. `alpha` is
    /// the image's alpha channel at `width` by `height` pixels, one byte a
    /// pixel. The modules under its opaque pixels are the ones the image
    /// hides.
    public init(svg: String, alpha: Data, width: Int, height: Int) throws {
        let (width, height): (UInt16, UInt16) = (
            try narrow(width, "width"), try narrow(height, "height")
        )
        bindings = try native {
            try OqrBindings.CenterImage.fromSvg(svg: svg, alpha: alpha, width: width, height: height)
        }
    }

    /// An image the code's SVG links to. Without `alpha` the whole rectangle
    /// hides the modules under it.
    public init(url: URL, width: Int, height: Int, alpha: Data? = nil) throws {
        let (width, height): (UInt16, UInt16) = (
            try narrow(width, "width"), try narrow(height, "height")
        )
        bindings = try native {
            try OqrBindings.CenterImage.fromUrl(
                url: url.absoluteString, width: width, height: height, alpha: alpha)
        }
    }

    /// The largest fraction of the code's width this image can take at
    /// exactly `version` with the code still scanning. `json` is the input
    /// `QRCode(json:)` takes.
    public func largestFraction(inCodeFromJSON json: String, version: Int) throws -> Double {
        let version: UInt8 = try narrow(version, "version")
        return Double(
            try native {
                try OqrBindings.probeImageSize(inputJson: json, version: version, image: bindings)
            })
    }
}

/// One generated QR code. Take it as `svg`, `png(size:)` or `matrix`.
public final class QRCode: Sendable, CustomStringConvertible {
    /// A ready-made way to draw a code: `.rounded` or `.square`.
    public typealias Style = OqrBindings.Style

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
        public var style: Style
        /// Modules of background around the code, or `nil` for the style's
        /// own.
        public var backgroundPadding: Double?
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
            style: Style = .rounded,
            backgroundPadding: Double? = nil,
            image: CenterImage? = nil,
            maxImageSize: Double = 1,
            imageMargin: Double = 0.05
        ) {
            self.errorCorrectionLevel = errorCorrectionLevel
            self.autoUpgradesErrorCorrectionLevel = autoUpgradesErrorCorrectionLevel
            self.minVersion = minVersion
            self.maskPattern = maskPattern
            self.autoCapitalizesDomain = autoCapitalizesDomain
            self.style = style
            self.backgroundPadding = backgroundPadding
            self.image = image
            self.maxImageSize = maxImageSize
            self.imageMargin = imageMargin
        }

        func bindings() throws -> OqrBindings.QrOptions {
            OqrBindings.QrOptions(
                errorCorrectionLevel: errorCorrectionLevel,
                autoUpgradeErrorCorrectionLevel: autoUpgradesErrorCorrectionLevel,
                minVersion: try narrow(minVersion, "smallest version"),
                maskPattern: try maskPattern.map { try narrow($0, "mask pattern") },
                autoCapitalizeDomain: autoCapitalizesDomain,
                style: style,
                backgroundPadding: backgroundPadding.map(Float.init),
                image: image?.bindings,
                maxImageSize: Float(maxImageSize),
                imageMargin: Float(imageMargin)
            )
        }
    }

    /// One segment a message was encoded as.
    public struct Segment: Equatable, Sendable {
        /// What a segment of a generated code holds.
        public typealias Mode = OqrBindings.EncodedSegmentMode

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

    private let bindings: OqrBindings.QrCode

    init(_ bindings: OqrBindings.QrCode) {
        self.bindings = bindings
    }

    /// Encodes `text` in the smallest code that holds it.
    public convenience init(_ text: String, options: Options = Options()) throws {
        let options = try options.bindings()
        self.init(try native { try OqrBindings.QrCode(text: text, options: options) })
    }

    /// Encodes `data` as it is.
    public convenience init(_ data: Data, options: Options = Options()) throws {
        let options = try options.bindings()
        self.init(try native { try OqrBindings.QrCode.fromBytes(bytes: data, options: options) })
    }

    /// Generates from the library's complete input as JSON, which reaches
    /// every encoding and styling option. `image` goes in the middle of the
    /// code.
    public convenience init(json: String, image: CenterImage? = nil) throws {
        self.init(
            try native {
                try OqrBindings.QrCode.fromJson(inputJson: json, image: image?.bindings)
            })
    }

    /// The code as an SVG document in which one module is one unit.
    public var svg: String { bindings.svg() }

    /// The code as plain modules, without the styling, the padding or the
    /// image.
    public var matrix: BitMatrix { BitMatrix(bindings.modules()) }

    /// The symbol version, 1 to 40.
    public var version: Int { Int(bindings.version()) }

    /// Number of modules along one side, without the padding.
    public var size: Int { Int(bindings.moduleCount()) }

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

    /// A plain PNG for low resolution printers: black square modules, a 4
    /// module quiet zone, and every module exactly `modulePixels` wide.
    public static func squarePNG(_ text: String, modulePixels: Int) throws -> Data {
        let modulePixels: UInt32 = try narrow(modulePixels, "module width")
        return try native { try OqrBindings.squarePng(text: text, modulePixels: modulePixels) }
    }

    public var description: String {
        "QRCode(version: \(version), size: \(size), errorCorrectionLevel: \(errorCorrectionLevel))"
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

    private init(_ bindings: OqrBindings.QrCodeSequence) {
        codes = bindings.symbols().map(QRCode.init)
        parity = Int(bindings.parity())
    }

    /// Splits `text` over `count` codes, 1 to 16.
    public init(_ text: String, count: Int, options: QRCode.Options = QRCode.Options()) throws {
        let (count, options): (UInt8, OqrBindings.QrOptions) = (
            try narrow(count, "count"), try options.bindings()
        )
        self.init(
            try native {
                try OqrBindings.QrCodeSequence(text: text, symbolCount: count, options: options)
            })
    }

    /// Splits `data` over `count` codes, 1 to 16.
    public init(_ data: Data, count: Int, options: QRCode.Options = QRCode.Options()) throws {
        let (count, options): (UInt8, OqrBindings.QrOptions) = (
            try narrow(count, "count"), try options.bindings()
        )
        self.init(
            try native {
                try OqrBindings.QrCodeSequence.fromBytes(
                    bytes: data, symbolCount: count, options: options)
            })
    }

    /// Splits the message of the library's complete input as JSON over
    /// `count` codes.
    public init(json: String, count: Int, image: CenterImage? = nil) throws {
        let count: UInt8 = try narrow(count, "count")
        self.init(
            try native {
                try OqrBindings.QrCodeSequence.fromJson(
                    inputJson: json, symbolCount: count, image: image?.bindings)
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
        public typealias Mode = OqrBindings.SegmentMode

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

        init(_ bindings: OqrBindings.ScanDetails) {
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

    init(_ bindings: OqrBindings.ScannedCode) {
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
    public typealias Effort = OqrBindings.Effort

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

        var bindings: OqrBindings.ScanOptions {
            OqrBindings.ScanOptions(effort: effort, details: includesDetails)
        }
    }

    private let bindings: OqrBindings.QrScanner

    public init() throws {
        bindings = try native { try OqrBindings.QrScanner() }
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
            throw OqrError.scan("Could not read the pixels of a \(width) by \(height) image")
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
