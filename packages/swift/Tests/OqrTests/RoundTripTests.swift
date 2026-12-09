import CoreGraphics
import Foundation
import ImageIO
import Oqr
import XCTest

/// Decodes a PNG into packed RGBA pixels.
private func rgba(png: Data) throws -> (pixels: Data, width: Int, height: Int) {
    let source = try XCTUnwrap(CGImageSourceCreateWithData(png as CFData, nil))
    let image = try XCTUnwrap(CGImageSourceCreateImageAtIndex(source, 0, nil))
    var pixels = Data(count: image.width * image.height * 4)
    try pixels.withUnsafeMutableBytes { buffer in
        let context = try XCTUnwrap(
            CGContext(
                data: buffer.baseAddress,
                width: image.width,
                height: image.height,
                bitsPerComponent: 8,
                bytesPerRow: image.width * 4,
                space: CGColorSpaceCreateDeviceRGB(),
                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
            ))
        context.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
    }
    return (pixels, image.width, image.height)
}

final class RoundTripTests: XCTestCase {
    func testDefaults() throws {
        let qrCode = try QrCode(text: "hi")
        XCTAssertTrue(qrCode.svg().hasPrefix("<svg"))
        XCTAssertEqual(qrCode.version(), 1)
        XCTAssertEqual(qrCode.moduleCount(), 21)
        XCTAssertLessThan(qrCode.mask(), 8)
    }

    func testTextRoundTripsThroughRgba() throws {
        let qrCode = try QrCode(text: "hello from swift")
        let image = try rgba(png: qrCode.png(size: 400))
        XCTAssertEqual(image.width, 400)

        let codes = try QrScanner().scanRgba(
            pixels: image.pixels, width: UInt32(image.width), height: UInt32(image.height))
        XCTAssertEqual(codes.count, 1)
        let code = try XCTUnwrap(codes.first)
        XCTAssertEqual(code.text, "hello from swift")
        XCTAssertEqual(code.bytes, Data("hello from swift".utf8))
        XCTAssertEqual(code.corners.count, 4)
        XCTAssertEqual(code.version, qrCode.version())
        XCTAssertEqual(code.mask, qrCode.mask())
        XCTAssertEqual(code.errorCorrection, qrCode.errorCorrection())
        XCTAssertNil(code.structuredAppend)
    }

    func testOptions() throws {
        let qrCode = try QrCode(
            text: "https://example.com/menu",
            options: QrOptions(
                errorCorrection: .high,
                boostErrorCorrection: false,
                minVersion: 5,
                mask: 3,
                urlCase: .preserve,
                style: .rounded,
                quietZone: 4
            ))
        XCTAssertEqual(qrCode.version(), 5)
        XCTAssertEqual(qrCode.errorCorrection(), .high)
        XCTAssertEqual(qrCode.mask(), 3)

        let image = try rgba(png: qrCode.png(size: 600))
        let codes = try QrScanner().scanRgba(
            pixels: image.pixels, width: UInt32(image.width), height: UInt32(image.height))
        XCTAssertEqual(codes.first?.text, "https://example.com/menu")
    }

    func testBytesRoundTripThroughStridedGray() throws {
        let message = Data([0x00, 0xff, 0x80, 0x7f])
        let image = try rgba(png: QrCode.fromBytes(bytes: message).png(size: 300))
        let rowStride = image.width + 20
        var gray = Data(count: rowStride * image.height)
        for y in 0..<image.height {
            for x in 0..<image.width {
                gray[y * rowStride + x] = image.pixels[(y * image.width + x) * 4]
            }
        }

        let codes = try QrScanner().scanGray(
            pixels: gray, width: UInt32(image.width), height: UInt32(image.height),
            rowStride: UInt32(rowStride))
        XCTAssertEqual(codes.first?.bytes, message)
    }

    func testJsonInput() throws {
        let qrCode = try QrCode.fromJson(
            inputJson: #"{"data": {"text": "hello"}, "encoding": {"errorCorrectionLevel": "high"}}"#)
        XCTAssertEqual(qrCode.errorCorrection(), .high)
    }

    func testErrors() throws {
        XCTAssertThrowsError(try QrCode(text: "hi", options: QrOptions(minVersion: 41))) { error in
            guard case OqrError.InvalidArgument = error else {
                return XCTFail("unexpected error: \(error)")
            }
        }
        XCTAssertThrowsError(try QrCode.fromBytes(bytes: Data(count: 3000))) { error in
            guard case OqrError.Generate = error else {
                return XCTFail("unexpected error: \(error)")
            }
        }
        XCTAssertThrowsError(
            try QrScanner().scanGray(pixels: Data(count: 99), width: 10, height: 10, rowStride: 10))
    }
}
