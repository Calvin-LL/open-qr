// Reads every image `export-frames.mjs` wrote with Apple's Vision framework,
// the QR reader behind the iOS and macOS camera, and prints one JSON object:
// file name to the texts found and the time each call took.
//
//   swiftc -O main.swift -o vision-scan && ./vision-scan <frames> <repeats>

import CoreGraphics
import Foundation
import ImageIO
import Vision

struct Scan: Encodable {
    var texts: [String]
    var error: String?
    var ms: [Double]
}

func read(_ image: CGImage) throws -> [String] {
    let request = VNDetectBarcodesRequest()
    request.symbologies = [.qr]
    try VNImageRequestHandler(cgImage: image, options: [:]).perform([request])
    return (request.results ?? []).compactMap { $0.payloadStringValue }
}

let arguments = CommandLine.arguments
guard arguments.count == 3, let repeats = Int(arguments[2]), repeats > 0 else {
    FileHandle.standardError.write(Data("usage: vision-scan <frames> <repeats>\n".utf8))
    exit(2)
}
let directory = URL(fileURLWithPath: arguments[1])
let files = try FileManager.default.contentsOfDirectory(atPath: directory.path)
    .filter { $0.hasSuffix(".png") }
    .sorted()

var scans: [String: Scan] = [:]
for file in files {
    guard let source = CGImageSourceCreateWithURL(directory.appendingPathComponent(file) as CFURL, nil),
          let image = CGImageSourceCreateImageAtIndex(source, 0, nil)
    else {
        scans[file] = Scan(texts: [], error: "could not load the image", ms: [])
        continue
    }
    var scan = Scan(texts: [], error: nil, ms: [])
    for pass in 0..<repeats {
        let start = DispatchTime.now().uptimeNanoseconds
        do {
            let texts = try read(image)
            if pass == 0 { scan.texts = texts }
        } catch {
            scan.error = String(describing: error)
        }
        scan.ms.append(Double(DispatchTime.now().uptimeNanoseconds - start) / 1e6)
    }
    scans[file] = scan
}

let encoder = JSONEncoder()
encoder.outputFormatting = [.sortedKeys]
FileHandle.standardOutput.write(try encoder.encode(scans))
