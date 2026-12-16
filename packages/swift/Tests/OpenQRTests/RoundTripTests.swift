import CoreGraphics
import Foundation
import ImageIO
import OpenQR
import XCTest

private func image(png: Data) throws -> CGImage {
    let source = try XCTUnwrap(CGImageSourceCreateWithData(png as CFData, nil))
    return try XCTUnwrap(CGImageSourceCreateImageAtIndex(source, 0, nil))
}

/// Decodes a PNG into packed RGBA pixels.
private func rgba(png: Data) throws -> (pixels: Data, width: Int, height: Int) {
    let image = try image(png: png)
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
    private func scan(
        _ qrCode: QRCode, size: Int, options: QRScanner.Options = QRScanner.Options()
    ) throws -> ScannedCode {
        let codes = try QRScanner().scan(image(png: qrCode.png(size: size)), options: options)
        XCTAssertEqual(codes.count, 1)
        return try XCTUnwrap(codes.first)
    }

    func testDefaults() throws {
        let qrCode = try QRCode("hi")
        XCTAssertTrue(qrCode.svg.hasPrefix("<svg"))
        XCTAssertEqual(qrCode.version, 1)
        XCTAssertEqual(qrCode.matrix.size, 21)
        XCTAssertTrue((0..<8).contains(qrCode.maskPattern))
        XCTAssertTrue(qrCode.description.hasPrefix("QRCode(version: 1, "))
    }

    func testMatrix() throws {
        let qrCode = try QRCode("hello from a matrix")
        let matrix = qrCode.matrix
        XCTAssertEqual(matrix.size, 17 + 4 * qrCode.version)
        // A corner of a finder, and the ring of light modules inside it
        XCTAssertTrue(matrix[0, 0])
        XCTAssertFalse(matrix[1, 1])
        XCTAssertEqual(matrix.rows.count, matrix.size)
        XCTAssertEqual(Array(matrix.rows[0].prefix(7)), Array(repeating: true, count: 7))
        XCTAssertEqual(matrix, qrCode.matrix)

        // Drawn at 8 pixels a module with a 4 module quiet zone, it scans
        let (scale, quiet) = (8, 4)
        let side = (matrix.size + 2 * quiet) * scale
        var gray = Data(repeating: 0xff, count: side * side)
        for y in 0..<matrix.size {
            for x in 0..<matrix.size where matrix[x, y] {
                for line in 0..<scale {
                    let start = ((y + quiet) * scale + line) * side + (x + quiet) * scale
                    gray.replaceSubrange(start..<start + scale, with: Data(count: scale))
                }
            }
        }
        let codes = try QRScanner().scan(gray: gray, width: side, height: side)
        XCTAssertEqual(codes.first?.text, "hello from a matrix")
    }

    func testTextRoundTripsThroughRgba() throws {
        let qrCode = try QRCode("hello from swift")
        let image = try rgba(png: qrCode.png(size: 400))
        XCTAssertEqual(image.width, 400)

        let codes = try QRScanner().scan(
            rgba: image.pixels, width: image.width, height: image.height)
        XCTAssertEqual(codes.count, 1)
        let code = try XCTUnwrap(codes.first)
        XCTAssertEqual(code.text, "hello from swift")
        XCTAssertEqual(code.bytes, Data("hello from swift".utf8))
        XCTAssertEqual(code.corners.count, 4)
        XCTAssertEqual(code.version, qrCode.version)
        XCTAssertEqual(code.maskPattern, qrCode.maskPattern)
        XCTAssertEqual(code.errorCorrectionLevel, qrCode.errorCorrectionLevel)
        XCTAssertNil(code.structuredAppend)
        XCTAssertNil(code.fnc1)
        XCTAssertNil(code.details)
    }

    func testOptions() throws {
        let qrCode = try QRCode(
            "https://example.com/menu",
            options: QRCode.Options(
                errorCorrectionLevel: .high,
                autoUpgradesErrorCorrectionLevel: false,
                minVersion: 5,
                maskPattern: 3,
                autoCapitalizesDomain: false,
                style: QRCode.Style(backgroundPadding: 4)
            ))
        XCTAssertEqual(qrCode.version, 5)
        XCTAssertEqual(qrCode.errorCorrectionLevel, .high)
        XCTAssertEqual(qrCode.maskPattern, 3)

        XCTAssertEqual(try scan(qrCode, size: 600).text, "https://example.com/menu")
        for effort in [QRScanner.Effort.low, .medium, .high] {
            let code = try scan(qrCode, size: 600, options: QRScanner.Options(effort: effort))
            XCTAssertEqual(code.text, "https://example.com/menu")
        }
    }

    func testBytesRoundTripThroughStridedGray() throws {
        let message = Data([0x00, 0xff, 0x80, 0x7f])
        let image = try rgba(png: QRCode(message).png(size: 300))
        let bytesPerRow = image.width + 20
        var gray = Data(count: bytesPerRow * image.height)
        for y in 0..<image.height {
            for x in 0..<image.width {
                gray[y * bytesPerRow + x] = image.pixels[(y * image.width + x) * 4]
            }
        }

        let codes = try QRScanner().scan(
            gray: gray, width: image.width, height: image.height, bytesPerRow: bytesPerRow)
        XCTAssertEqual(codes.first?.bytes, message)
    }

    func testEveryOption() throws {
        let blue = QRCode.Style(
            base: .square,
            finderOuter: QRCode.RotatingShapeStyle(topLeftRadius: 2, rotates: true),
            modules: QRCode.ShapeStyle(color: "#1d4ed8", topLeftRadius: 0.5),
            modulesNeighborStyle: .combinedCurved,
            backgroundPadding: 2)
        let qrCode = try QRCode(
            [.numeric("0123456789"), .byte(Data("hi".utf8))],
            options: QRCode.Options(
                errorCorrectionLevel: .quartile, autoUpgradesErrorCorrectionLevel: false, style: blue))
        XCTAssertEqual(qrCode.errorCorrectionLevel, .quartile)
        XCTAssertEqual(qrCode.details.segments.map(\.mode), [.numeric, .byte])
        XCTAssertEqual(qrCode.details.svgSize, 25)
        XCTAssertTrue(qrCode.svg.contains("1d4ed8"))

        let header = StructuredAppend(index: 1, total: 3, parity: 9)
        let part = try QRCode("hello", options: QRCode.Options(structuredAppend: header))
        XCTAssertEqual(part.details.segments.first?.mode, .structuredAppend)
        let uniform = try QRCode(
            "0123456789 hello", options: QRCode.Options(segmentation: .uniform))
        XCTAssertEqual(uniform.details.segments.count, 1)
        let korean = "안녕하세요세계서울부산대구인천광주대전울산"
        let eci = try QRCode(korean, options: QRCode.Options(usesAutoECI: true))
        XCTAssertEqual(eci.details.segments.first?.mode, .eci)
        XCTAssertLessThan(eci.version, try QRCode(korean).version)
        let kana = "コンニチハ"
        XCTAssertEqual(try QRCode(kana).details.segments.first?.mode, .kanji)
        let never = try QRCode(kana, options: QRCode.Options(kanjiMode: .never))
        XCTAssertEqual(never.details.segments.first?.mode, .byte)
        let overlaid = try QRCode(
            "hello", options: QRCode.Options(svg: QRCode.SVGOptions(includesOverlay: true)))
        XCTAssertGreaterThan(overlaid.svg.count, try QRCode("hello").svg.count)

        let badColor = QRCode.Style(modules: QRCode.ShapeStyle(color: "blue"))
        XCTAssertThrowsError(try QRCode("hello", options: QRCode.Options(style: badColor))) {
            error in
            guard case OpenQRError.invalidArgument = error else {
                return XCTFail("unexpected error: \(error)")
            }
        }
    }

    func testSequenceRoundTrips() throws {
        let message = String(
            repeating: "A message long enough to be worth splitting over several QR codes. ", count: 4)
        let sequence = try QRCodeSequence(message, count: 3)
        XCTAssertEqual(sequence.count, 3)

        var codes: [ScannedCode] = []
        for (index, qrCode) in sequence.enumerated() {
            XCTAssertEqual(qrCode.version, sequence[0].version)
            let code = try scan(qrCode, size: 500)
            XCTAssertEqual(
                code.structuredAppend,
                StructuredAppend(index: index, total: 3, parity: sequence.parity))
            codes.append(code)
        }

        // The parts join whatever order they are scanned in
        var scanned = ScannedSequence()
        XCTAssertNil(scanned.total)
        XCTAssertNil(scanned.text)
        XCTAssertFalse(scanned.isComplete)
        XCTAssertTrue(scanned.add(codes[2]))
        XCTAssertEqual(scanned.total, 3)
        XCTAssertEqual(scanned.parity, sequence.parity)
        XCTAssertEqual(scanned.missingIndices, [0, 1])
        XCTAssertTrue(scanned.add(codes[0]))
        XCTAssertTrue(scanned.add(codes[0]))
        XCTAssertNil(scanned.text)
        XCTAssertNil(scanned.bytes)
        XCTAssertTrue(scanned.add(codes[1]))
        XCTAssertTrue(scanned.isComplete)
        XCTAssertEqual(scanned.missingIndices, [])
        XCTAssertEqual(scanned.text, message)
        XCTAssertEqual(scanned.bytes, Data(message.utf8))
        XCTAssertEqual(ScannedSequence(codes).text, message)

        // Codes that are not parts of this message are refused
        let other = try QRCodeSequence("another message, also split in three", count: 3)[0]
        XCTAssertFalse(scanned.add(try scan(other, size: 500)))
        XCTAssertFalse(scanned.add(try scan(QRCode("on its own"), size: 300)))
        XCTAssertEqual(scanned.text, message)
        scanned.removeAll()
        XCTAssertNil(scanned.total)
        XCTAssertNil(scanned.parity)

        XCTAssertEqual(try QRCodeSequence(Data(count: 40), count: 2).count, 2)
        XCTAssertEqual(
            try QRCodeSequence([QRCode.InputSegment.auto("hello there")], count: 2).count, 2)
        XCTAssertThrowsError(try QRCodeSequence("hello", count: 17)) { error in
            guard case OpenQRError.invalidArgument = error else {
                return XCTFail("unexpected error: \(error)")
            }
        }
        XCTAssertThrowsError(try QRCodeSequence("hello", count: 6)) { error in
            guard case OpenQRError.generation = error else {
                return XCTFail("unexpected error: \(error)")
            }
        }
    }

    func testGeneratedDetails() throws {
        let qrCode = try QRCode("0123456789012345 hello")
        let details = qrCode.details
        XCTAssertEqual(details.segments.map(\.mode), [.numeric, .byte])
        XCTAssertEqual(details.segments[0].text, "0123456789012345")
        XCTAssertEqual(details.segments[0].bitCount, 68)
        XCTAssertEqual(details.svgSize, Double(qrCode.matrix.size) + 3)
    }

    func testScanDetails() throws {
        let qrCode = try QRCode(
            [.numeric("0109506000134352"), .auto("hello")],
            options: QRCode.Options(fnc1: .gs1, style: QRCode.Style(base: .square)))
        let code = try scan(qrCode, size: 400, options: QRScanner.Options(includesDetails: true))
        XCTAssertEqual(code.fnc1, .gs1)
        let details = try XCTUnwrap(code.details)
        XCTAssertEqual(details.segments.map(\.mode), [.fnc1FirstPosition, .numeric, .byte])
        XCTAssertEqual(details.segments[1].text, "0109506000134352")
        XCTAssertEqual(details.segments[0].bits.upperBound, details.segments[1].bits.lowerBound)

        // A clean render samples back to exactly the modules it was drawn from
        XCTAssertEqual(details.matrix, qrCode.matrix)
        let last = details.matrix.size - 1
        XCTAssertEqual(details.role(x: 0, y: 0), .finder)
        XCTAssertEqual(details.role(x: last, y: last), .segment(index: 0))

        let aim = try QRCode(
            "hello", options: QRCode.Options(fnc1: .aim(applicationIndicator: 37)))
        XCTAssertEqual(try scan(aim, size: 400).fnc1, .aim(applicationIndicator: 37))
    }

    func testCenterImage() throws {
        let logoSvg =
            ##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40"><rect width="40" height="40" fill="#1d4ed8"/></svg>"##
        let logo = try CenterImage(
            svg: logoSvg, alpha: Data(repeating: 255, count: 1600), width: 40, height: 40)
        let text = "https://example.com/a-menu-with-a-logo-in-the-middle"
        let qrCode = try QRCode(
            text,
            options: QRCode.Options(
                errorCorrectionLevel: .high, autoCapitalizesDomain: false, image: logo))
        XCTAssertTrue(qrCode.svg.contains("1d4ed8"))
        XCTAssertEqual(try scan(qrCode, size: 600).text, text)

        let linked = try CenterImage(
            url: XCTUnwrap(URL(string: "https://example.com/logo.png")), width: 40, height: 40)
        let withLink = try QRCode(
            text, options: QRCode.Options(errorCorrectionLevel: .high, image: linked))
        XCTAssertTrue(withLink.svg.contains("https://example.com/logo.png"))
        XCTAssertThrowsError(
            try CenterImage(svg: logoSvg, alpha: Data(count: 10), width: 40, height: 40))
    }

    func testErrors() throws {
        XCTAssertThrowsError(try QRCode("hi", options: QRCode.Options(minVersion: 41))) { error in
            XCTAssertEqual(
                (error as? OpenQRError).map { if case .invalidArgument = $0 { true } else { false } },
                true)
            XCTAssertFalse(error.localizedDescription.isEmpty)
        }
        XCTAssertThrowsError(try QRCode("hi").png(size: -1))
        XCTAssertThrowsError(try QRCode(Data(count: 3000))) { error in
            guard case OpenQRError.generation = error else {
                return XCTFail("unexpected error: \(error)")
            }
        }
        XCTAssertThrowsError(try QRScanner().scan(gray: Data(count: 99), width: 10, height: 10))
    }
}
