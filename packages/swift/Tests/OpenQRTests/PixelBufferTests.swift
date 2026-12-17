import CoreImage
import CoreVideo
import ImageIO
import OpenQR
import XCTest

final class PixelBufferTests: XCTestCase {
    private let context = CIContext()

    /// A code off the middle of a wide frame, so that every orientation puts
    /// its corners somewhere else.
    private func frame() throws -> CIImage {
        let qrCode = try QRCode("hello camera", options: QRCode.Options(style: .square))
        let code = try XCTUnwrap(CIImage(data: qrCode.png(size: 300)))
        let background = CIImage(color: .white).cropped(
            to: CGRect(x: 0, y: 0, width: 641, height: 480))
        return code.transformed(by: CGAffineTransform(translationX: 40, y: 130))
            .composited(over: background)
    }

    private func pixelBuffer(_ image: CIImage, format: OSType) throws -> CVPixelBuffer {
        var buffer: CVPixelBuffer?
        let attributes = [kCVPixelBufferIOSurfacePropertiesKey: [:]] as CFDictionary
        CVPixelBufferCreate(
            nil, Int(image.extent.width), Int(image.extent.height), format, attributes, &buffer)
        let pixelBuffer = try XCTUnwrap(buffer)
        context.render(image, to: pixelBuffer)
        return pixelBuffer
    }

    /// Compares corners to within a module, which is 10 pixels: the scanner
    /// estimates them a little differently when the pixels are turned.
    private func assertClose(
        _ corners: ScannedCode.Corners, _ expected: ScannedCode.Corners, _ message: String
    ) {
        for (corner, expectedCorner) in zip(corners.points, expected.points) {
            XCTAssertEqual(corner.x, expectedCorner.x, accuracy: 6, message)
            XCTAssertEqual(corner.y, expectedCorner.y, accuracy: 6, message)
        }
    }

    func testCameraFormatsScan() throws {
        let scanner = try QRScanner()
        let frame = try frame()
        let reference = try XCTUnwrap(
            scanner.scan(XCTUnwrap(context.createCGImage(frame, from: frame.extent))).first)
        let formats: [(String, OSType)] = [
            ("420f", kCVPixelFormatType_420YpCbCr8BiPlanarFullRange),
            ("420v", kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange),
            ("gray", kCVPixelFormatType_OneComponent8),
            ("BGRA", kCVPixelFormatType_32BGRA),
            ("10 bit", kCVPixelFormatType_420YpCbCr10BiPlanarVideoRange),
        ]
        for (name, format) in formats {
            let codes = try scanner.scan(pixelBuffer(frame, format: format))
            XCTAssertEqual(codes.map(\.text), ["hello camera"], name)
            if let code = codes.first {
                assertClose(code.corners, reference.corners, name)
            }
        }
    }

    func testOrientationTurnsTheCorners() throws {
        let scanner = try QRScanner()
        let frame = try frame()
        let stored = try pixelBuffer(frame, format: kCVPixelFormatType_32BGRA)
        let orientations: [CGImagePropertyOrientation] = [
            .up, .upMirrored, .down, .downMirrored, .leftMirrored, .right, .rightMirrored, .left,
        ]
        for orientation in orientations {
            let name = "orientation \(orientation.rawValue)"
            // Core Image turns the pixels, so scanning those gives the answer
            let upright = frame.oriented(orientation)
            let image = try XCTUnwrap(context.createCGImage(upright, from: upright.extent))
            let expected = try XCTUnwrap(scanner.scan(image).first, name)
            let code = try XCTUnwrap(scanner.scan(stored, orientation: orientation).first, name)
            XCTAssertEqual(code.text, "hello camera", name)
            assertClose(code.corners, expected.corners, name)
        }
    }
}
