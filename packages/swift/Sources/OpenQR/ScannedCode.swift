import CoreGraphics
import Foundation
import OpenQRBindings

/// What a module of a code is for.
public enum ModuleRole: Hashable, Sendable {
    case finder, timing, alignment, format, version, darkModule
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
        default: self = .segment(index: Int(role) - 1000)
        }
    }
}

/// One QR code found in an image.
public struct ScannedCode: Hashable, Sendable {
    /// One stretch of a scanned code's data bit stream, from its mode
    /// indicator to its last bit.
    public struct Segment: Hashable, Sendable {
        public let mode: SegmentMode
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
    public struct Details: Hashable, Sendable {
        /// The stretches of the data bit stream, in order.
        public let segments: [Segment]
        /// The modules as they were sampled from the image.
        public let matrix: BitMatrix
        private let roles: [UInt16]

        init(_ bindings: OpenQRBindings.ScanDetails) {
            segments = bindings.segments.map {
                Segment(
                    mode: SegmentMode($0.mode), text: $0.text, bits: Int($0.startBit)..<Int($0.endBit),
                    eci: $0.eci.map(Int.init),
                    applicationIndicator: $0.applicationIndicator.map(Int.init))
            }
            matrix = BitMatrix(bindings.matrix)
            roles = bindings.roles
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

    /// The corners of a code as the code itself is oriented, in pixels from
    /// the top left corner of the image.
    public struct Corners: Hashable, Sendable {
        public let topLeft: CGPoint
        public let topRight: CGPoint
        public let bottomRight: CGPoint
        public let bottomLeft: CGPoint

        init(_ bindings: OpenQRBindings.Corners, transform: (CGPoint) -> CGPoint) {
            func point(_ point: OpenQRBindings.Point) -> CGPoint {
                transform(CGPoint(x: CGFloat(point.x), y: CGFloat(point.y)))
            }
            topLeft = point(bindings.topLeft)
            topRight = point(bindings.topRight)
            bottomRight = point(bindings.bottomRight)
            bottomLeft = point(bindings.bottomLeft)
        }

        /// The corners in order around the code from the top left one, for
        /// drawing an outline.
        public var points: [CGPoint] { [topLeft, topRight, bottomRight, bottomLeft] }

        public func hash(into hasher: inout Hasher) {
            for point in points {
                hasher.combine(point.x)
                hasher.combine(point.y)
            }
        }
    }

    /// The message as text. Shift JIS, GB18030 and other charsets are
    /// converted.
    public let text: String
    /// The message as the bytes the code holds, before any conversion.
    public let bytes: Data
    public let corners: Corners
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

    init(_ bindings: OpenQRBindings.ScannedCode, transform: (CGPoint) -> CGPoint) {
        text = bindings.text
        bytes = bindings.bytes
        corners = Corners(bindings.corners, transform: transform)
        version = Int(bindings.version)
        maskPattern = Int(bindings.maskPattern)
        errorCorrectionLevel = ErrorCorrectionLevel(bindings.errorCorrectionLevel)
        structuredAppend = bindings.structuredAppend.map(StructuredAppend.init)
        fnc1 = bindings.fnc1.map(FNC1.init)
        details = bindings.details.map(Details.init)
    }
}
