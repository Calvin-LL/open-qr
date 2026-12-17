import CoreGraphics
import CoreVideo
import Foundation
import ImageIO
import OpenQRBindings

/// Finds and reads the QR codes in images. Loading the networks takes a
/// moment, so make one scanner and reuse it for every frame. It can be shared
/// between threads.
public final class QRScanner: Sendable {
    /// How hard the scanner works on difficult, distorted or empty frames.
    public enum Effort: CaseIterable, Hashable, Sendable {
        /// Fast mode for live camera feeds and high-throughput scanning.
        case low
        /// Near-maximum accuracy, skipping the slowest passes on empty frames.
        case medium
        /// Maximum recall with every recovery pass enabled.
        case high

        var bindings: OpenQRBindings.Effort {
            switch self {
            case .low: return .low
            case .medium: return .medium
            case .high: return .high
            }
        }
    }

    /// Settings for one scan.
    public struct Options: Hashable, Sendable {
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
            OpenQRBindings.ScanOptions(effort: effort.bindings, details: includesDetails)
        }
    }

    private let bindings: OpenQRBindings.QrScanner

    public init() throws {
        bindings = try native { try OpenQRBindings.QrScanner() }
    }

    /// Scans an image, whatever its pixel format.
    ///
    /// `orientation` says how to turn the image to see it upright, such as
    /// the one of a `UIImage`. Corners are then in the upright image. It does
    /// not change what is found, since codes are read at any angle.
    public func scan(
        _ image: CGImage, orientation: CGImagePropertyOrientation = .up,
        options: Options = Options()
    ) throws -> [ScannedCode] {
        try scan(
            rgba: image.rgbaPixels(), width: image.width, height: image.height,
            orientation: orientation, options: options)
    }

    /// Scans a camera or video frame. Frames in a YCbCr format, such as the
    /// camera's own `420f` and `420v`, are scanned from their luma plane
    /// without a copy or a color conversion.
    ///
    /// `orientation` says how to turn the frame to see it upright: `.right`
    /// for the back camera of an iPhone held in portrait. Corners are then in
    /// the upright image. It does not change what is found, since codes are
    /// read at any angle.
    public func scan(
        _ pixelBuffer: CVPixelBuffer, orientation: CGImagePropertyOrientation = .up,
        options: Options = Options()
    ) throws -> [ScannedCode] {
        let width = CVPixelBufferGetWidth(pixelBuffer)
        let height = CVPixelBufferGetHeight(pixelBuffer)
        return try pixelBuffer.withScannablePixels { pixels in
            switch pixels {
            case .gray(let gray, let bytesPerRow):
                return try scan(
                    gray: gray, width: width, height: height, bytesPerRow: bytesPerRow,
                    orientation: orientation, options: options)
            case .rgba(let rgba):
                return try scan(
                    rgba: rgba, width: width, height: height, orientation: orientation,
                    options: options)
            case .image(let image):
                return try scan(image, orientation: orientation, options: options)
            }
        }
    }

    /// Scans pixels of 4 bytes each: red, green, blue, then alpha, which is
    /// ignored. Rows are packed one after another.
    public func scan(
        rgba pixels: Data, width: Int, height: Int,
        orientation: CGImagePropertyOrientation = .up, options: Options = Options()
    ) throws -> [ScannedCode] {
        let nativeWidth: UInt32 = try narrow(width, "width")
        let nativeHeight: UInt32 = try narrow(height, "height")
        let codes = try native {
            try bindings.scanRgba(
                pixels: pixels, width: nativeWidth, height: nativeHeight,
                options: options.bindings)
        }
        return codes.map {
            ScannedCode($0) { orientation.upright($0, width: width, height: height) }
        }
    }

    /// Scans pixels of 1 byte each, such as the luma plane of a camera frame.
    /// Each row starts `bytesPerRow` bytes after the one before it, which is
    /// `width` unless rows are padded.
    public func scan(
        gray pixels: Data, width: Int, height: Int, bytesPerRow: Int? = nil,
        orientation: CGImagePropertyOrientation = .up, options: Options = Options()
    ) throws -> [ScannedCode] {
        let nativeWidth: UInt32 = try narrow(width, "width")
        let nativeHeight: UInt32 = try narrow(height, "height")
        let rowStride: UInt32 = try narrow(bytesPerRow ?? width, "bytes per row")
        let codes = try native {
            try bindings.scanGray(
                pixels: pixels, width: nativeWidth, height: nativeHeight, rowStride: rowStride,
                options: options.bindings)
        }
        return codes.map {
            ScannedCode($0) { orientation.upright($0, width: width, height: height) }
        }
    }
}

extension CGImagePropertyOrientation {
    /// Where `point` of a stored image of `width` by `height` pixels is once
    /// the image is turned upright.
    fileprivate func upright(_ point: CGPoint, width: Int, height: Int) -> CGPoint {
        let (x, y) = (point.x, point.y)
        let (flippedX, flippedY) = (CGFloat(width) - x, CGFloat(height) - y)
        switch self {
        case .up: return point
        case .upMirrored: return CGPoint(x: flippedX, y: y)
        case .down: return CGPoint(x: flippedX, y: flippedY)
        case .downMirrored: return CGPoint(x: x, y: flippedY)
        case .leftMirrored: return CGPoint(x: y, y: x)
        case .right: return CGPoint(x: flippedY, y: x)
        case .rightMirrored: return CGPoint(x: flippedY, y: flippedX)
        case .left: return CGPoint(x: y, y: flippedX)
        }
    }
}
