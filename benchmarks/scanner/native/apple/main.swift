// Scan the PNGs from export-frames.mjs with Vision and emit one JSON record
// per file. See the scanner benchmark guide for the iOS Simulator build.

import CoreGraphics
import CoreML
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
    #if targetEnvironment(simulator)
    // On iOS 27.2 Simulator the default device fails to initialize. Revisions
    // 3 and 4 on CPU return no observations even for the clean control.
    request.revision = VNDetectBarcodesRequestRevision2
    for (stage, devices) in try request.supportedComputeStageDevices {
        for case let .cpu(cpu) in devices {
            request.setComputeDevice(.cpu(cpu), for: stage)
        }
    }
    #endif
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

func scanFile(_ file: String) -> Scan {
    guard let source = CGImageSourceCreateWithURL(directory.appendingPathComponent(file) as CFURL, nil),
          let image = CGImageSourceCreateImageAtIndex(source, 0, nil)
    else {
        return Scan(texts: [], error: "could not load the image", ms: [])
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
    return scan
}

var scans: [String: Scan] = [:]
for file in files {
    scans[file] = autoreleasepool { scanFile(file) }
}

let encoder = JSONEncoder()
encoder.outputFormatting = [.sortedKeys]
FileHandle.standardOutput.write(try encoder.encode(scans))
