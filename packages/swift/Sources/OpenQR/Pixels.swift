import Accelerate
import CoreGraphics
import CoreVideo
import Foundation
import VideoToolbox

extension CGImage {
    /// The pixels as 4 bytes each in sRGB: red, green, blue, then alpha, not
    /// premultiplied, in packed rows.
    func rgbaPixels() throws -> Data {
        let (width, height) = (self.width, self.height)
        var pixels = Data(count: width * height * 4)
        let drawn = pixels.withUnsafeMutableBytes { bytes -> Bool in
            guard let colors = CGColorSpace(name: CGColorSpace.sRGB),
                let context = CGContext(
                    data: bytes.baseAddress, width: width, height: height, bitsPerComponent: 8,
                    bytesPerRow: width * 4, space: colors,
                    bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
            else { return false }
            context.draw(self, in: CGRect(x: 0, y: 0, width: width, height: height))
            // Core Graphics only draws premultiplied colors
            var buffer = vImage_Buffer(
                data: bytes.baseAddress, height: vImagePixelCount(height),
                width: vImagePixelCount(width), rowBytes: width * 4)
            return vImageUnpremultiplyData_RGBA8888(&buffer, &buffer, vImage_Flags(kvImageNoFlags))
                == kvImageNoError
        }
        guard drawn else {
            throw OpenQRError.invalidArgument(
                "Could not read the pixels of a \(width) by \(height) image")
        }
        return pixels
    }
}

/// The pixels of a pixel buffer in a layout the scanner reads.
enum ScannablePixels {
    case gray(Data, bytesPerRow: Int)
    case rgba(Data)
    case image(CGImage)
}

extension CVPixelBuffer {
    /// Calls `body` with the buffer's pixels, which are only valid inside it:
    /// the luma plane of a camera frame is used in place.
    func withScannablePixels<T>(_ body: (ScannablePixels) throws -> T) throws -> T {
        guard CVPixelBufferLockBaseAddress(self, .readOnly) == kCVReturnSuccess else {
            throw OpenQRError.invalidArgument("The pixel buffer could not be read")
        }
        defer { CVPixelBufferUnlockBaseAddress(self, .readOnly) }
        let (width, height) = (CVPixelBufferGetWidth(self), CVPixelBufferGetHeight(self))

        switch CVPixelBufferGetPixelFormatType(self) {
        case kCVPixelFormatType_420YpCbCr8BiPlanarFullRange,
            kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange,
            kCVPixelFormatType_422YpCbCr8BiPlanarFullRange,
            kCVPixelFormatType_422YpCbCr8BiPlanarVideoRange,
            kCVPixelFormatType_420YpCbCr8Planar, kCVPixelFormatType_420YpCbCr8PlanarFullRange:
            if let luma = CVPixelBufferGetBaseAddressOfPlane(self, 0) {
                return try body(
                    .gray(
                        at: luma, width: width, height: height,
                        bytesPerRow: CVPixelBufferGetBytesPerRowOfPlane(self, 0)))
            }
        case kCVPixelFormatType_OneComponent8:
            if let gray = CVPixelBufferGetBaseAddress(self) {
                return try body(
                    .gray(
                        at: gray, width: width, height: height,
                        bytesPerRow: CVPixelBufferGetBytesPerRow(self)))
            }
        case kCVPixelFormatType_32BGRA:
            if let bgra = CVPixelBufferGetBaseAddress(self) {
                var source = vImage_Buffer(
                    data: bgra, height: vImagePixelCount(height), width: vImagePixelCount(width),
                    rowBytes: CVPixelBufferGetBytesPerRow(self))
                var pixels = Data(count: width * height * 4)
                let error = pixels.withUnsafeMutableBytes { bytes in
                    var packed = vImage_Buffer(
                        data: bytes.baseAddress, height: source.height, width: source.width,
                        rowBytes: width * 4)
                    return vImagePermuteChannels_ARGB8888(
                        &source, &packed, [2, 1, 0, 3], vImage_Flags(kvImageNoFlags))
                }
                if error == kvImageNoError {
                    return try body(.rgba(pixels))
                }
            }
        default:
            var image: CGImage?
            VTCreateCGImageFromCVPixelBuffer(self, options: nil, imageOut: &image)
            if let image {
                return try body(.image(image))
            }
        }
        throw OpenQRError.invalidArgument(
            "Could not read the pixels of a \(width) by \(height) pixel buffer")
    }
}

extension ScannablePixels {
    fileprivate static func gray(
        at address: UnsafeMutableRawPointer, width: Int, height: Int, bytesPerRow: Int
    ) -> ScannablePixels {
        // The last row may stop after its pixels
        let count = height == 0 ? 0 : bytesPerRow * (height - 1) + width
        return .gray(
            Data(bytesNoCopy: address, count: count, deallocator: .none), bytesPerRow: bytesPerRow)
    }
}
