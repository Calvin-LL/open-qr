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
        XCTAssertLessThan(qrCode.maskPattern(), 8)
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
        XCTAssertEqual(code.mask, qrCode.maskPattern())
        XCTAssertEqual(code.errorCorrectionLevel, qrCode.errorCorrectionLevel())
        XCTAssertNil(code.structuredAppend)
    }

    func testOptions() throws {
        let qrCode = try QrCode(
            text: "https://example.com/menu",
            options: QrOptions(
                errorCorrectionLevel: .high,
                autoUpgradeErrorCorrectionLevel: false,
                minVersion: 5,
                maskPattern: 3,
                autoCapitalizeDomain: false,
                style: .rounded,
                backgroundPadding: 4
            ))
        XCTAssertEqual(qrCode.version(), 5)
        XCTAssertEqual(qrCode.errorCorrectionLevel(), .high)
        XCTAssertEqual(qrCode.maskPattern(), 3)

        let image = try rgba(png: qrCode.png(size: 600))
        let scanner = try QrScanner()
        let codes = try scanner.scanRgba(
            pixels: image.pixels, width: UInt32(image.width), height: UInt32(image.height))
        XCTAssertEqual(codes.first?.text, "https://example.com/menu")
        for effort in [Effort.low, Effort.medium, Effort.high] {
            let found = try scanner.scanRgba(
                pixels: image.pixels, width: UInt32(image.width), height: UInt32(image.height),
                options: ScanOptions(effort: effort))
            XCTAssertEqual(found.first?.text, "https://example.com/menu")
        }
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
        XCTAssertEqual(qrCode.errorCorrectionLevel(), .high)
    }

    func testSequenceRoundTrips() throws {
        let message = String(
            repeating: "A message long enough to be worth splitting over several QR codes. ", count: 4)
        let sequence = try QrCodeSequence(text: message, symbolCount: 3)
        let symbols = sequence.symbols()
        XCTAssertEqual(symbols.count, 3)

        let scanner = try QrScanner()
        var text = ""
        for (index, symbol) in symbols.enumerated() {
            XCTAssertEqual(symbol.version(), symbols[0].version())
            let image = try rgba(png: symbol.png(size: 500))
            let codes = try scanner.scanRgba(
                pixels: image.pixels, width: UInt32(image.width), height: UInt32(image.height))
            let code = try XCTUnwrap(codes.first)
            XCTAssertEqual(
                code.structuredAppend,
                StructuredAppend(index: UInt8(index), total: 3, parity: sequence.parity()))
            text += code.text
        }
        XCTAssertEqual(text, message)

        XCTAssertEqual(
            try QrCodeSequence.fromBytes(bytes: Data(count: 40), symbolCount: 2).symbols().count, 2)
        let fromJson = try QrCodeSequence.fromJson(
            inputJson: #"{"data": {"text": "hello there"}}"#, symbolCount: 2)
        XCTAssertEqual(fromJson.symbols().count, 2)
        XCTAssertThrowsError(try QrCodeSequence(text: "hello", symbolCount: 17)) { error in
            guard case OqrError.InvalidArgument = error else {
                return XCTFail("unexpected error: \(error)")
            }
        }
        XCTAssertThrowsError(try QrCodeSequence(text: "hello", symbolCount: 6)) { error in
            guard case OqrError.Generate = error else {
                return XCTFail("unexpected error: \(error)")
            }
        }
    }

    func testGeneratedMetadata() throws {
        let qrCode = try QrCode(text: "0123456789012345 hello")
        let segments = qrCode.segments()
        XCTAssertEqual(segments.map(\.mode), [.numeric, .byte])
        XCTAssertEqual(segments[0].text, "0123456789012345")
        XCTAssertEqual(segments[0].bitCount, 68)
        XCTAssertEqual(qrCode.svgSize(), Float(qrCode.moduleCount()) + 3)

        let png = try rgba(png: squarePng(text: "hello", modulePixels: 3))
        XCTAssertEqual(png.width, (21 + 8) * 3)
        XCTAssertThrowsError(try squarePng(text: "hello", modulePixels: 0))
    }

    func testScanMetadata() throws {
        let qrCode = try QrCode.fromJson(
            inputJson:
                #"{"data": {"segments": [{"numeric": "0109506000134352"}, {"text": "hello"}]}, "fnc1": "gs1", "style": {"base": "square"}}"#
        )
        let image = try rgba(png: qrCode.png(size: 400))
        let codes = try QrScanner().scanRgba(
            pixels: image.pixels, width: UInt32(image.width), height: UInt32(image.height))
        let code = try XCTUnwrap(codes.first)
        XCTAssertEqual(code.fnc1, .gs1)
        XCTAssertEqual(
            code.segments.map(\.mode), [.fnc1FirstPosition, .numeric, .byte])
        XCTAssertEqual(code.segments[1].text, "0109506000134352")
        XCTAssertEqual(code.segments[0].endBit, code.segments[1].startBit)

        let modules = code.modules
        let last = modules.dimension() - 1
        XCTAssertEqual(modules.dimension(), qrCode.moduleCount())
        XCTAssertTrue(try modules.isDark(x: 0, y: 0))
        XCTAssertFalse(try modules.isDark(x: 1, y: 1))
        XCTAssertEqual(try modules.role(x: 0, y: 0), .finder)
        XCTAssertEqual(try modules.role(x: last, y: last), .segment(index: 0))
        XCTAssertThrowsError(try modules.isDark(x: modules.dimension(), y: 0))
    }

    func testCenterImage() throws {
        let logoSvg =
            ##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40"><rect width="40" height="40" fill="#1d4ed8"/></svg>"##
        let logo = try CenterImage.fromSvg(
            svg: logoSvg, alpha: Data(repeating: 255, count: 1600), width: 40, height: 40)
        let text = "https://example.com/a-menu-with-a-logo-in-the-middle"
        let qrCode = try QrCode(
            text: text,
            options: QrOptions(
                errorCorrectionLevel: .high, autoCapitalizeDomain: false, image: logo))
        XCTAssertTrue(qrCode.svg().contains("1d4ed8"))
        let image = try rgba(png: qrCode.png(size: 600))
        let codes = try QrScanner().scanRgba(
            pixels: image.pixels, width: UInt32(image.width), height: UInt32(image.height))
        XCTAssertEqual(codes.first?.text, text)

        let inputJson =
            #"{"data": {"text": "\#(text)"}, "encoding": {"errorCorrectionLevel": "high"}}"#
        let fromJson = try QrCode.fromJson(inputJson: inputJson, image: logo)
        XCTAssertTrue(fromJson.svg().contains("1d4ed8"))
        let fraction = try probeImageSize(
            inputJson: inputJson, version: fromJson.version(), image: logo)
        XCTAssertTrue(fraction > 0 && fraction <= 1)

        let linked = try CenterImage.fromUrl(
            url: "https://example.com/logo.png", width: 40, height: 40)
        XCTAssertTrue(
            try QrCode(text: text, options: QrOptions(errorCorrectionLevel: .high, image: linked))
                .svg().contains("https://example.com/logo.png"))
        XCTAssertThrowsError(
            try CenterImage.fromSvg(svg: logoSvg, alpha: Data(count: 10), width: 40, height: 40))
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
