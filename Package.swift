// swift-tools-version: 5.9
import Foundation
import PackageDescription

// Releases download the prebuilt Rust library. With OQR_LOCAL_XCFRAMEWORK set,
// the one packages/swift/build-xcframework.sh assembles is used instead.
let ffi: Target =
    ProcessInfo.processInfo.environment["OQR_LOCAL_XCFRAMEWORK"] != nil
    ? .binaryTarget(name: "OqrFFI", path: "packages/swift/OqrFFI.xcframework")
    : .binaryTarget(
        name: "OqrFFI",
        url: "https://github.com/Calvin-LL/oqr/releases/download/v0.1.0/OqrFFI.xcframework.zip",
        // The release workflow writes the checksum of the uploaded zip here.
        checksum: "0000000000000000000000000000000000000000000000000000000000000000"
    )

let package = Package(
    name: "Oqr",
    platforms: [.iOS(.v13), .macOS(.v11)],
    products: [
        .library(name: "Oqr", targets: ["Oqr"])
    ],
    targets: [
        ffi,
        // What UniFFI generates from the Rust library.
        .target(
            name: "OqrBindings",
            dependencies: ["OqrFFI"],
            path: "packages/swift/Sources/OqrBindings"
        ),
        // The hand-written API apps import.
        .target(
            name: "Oqr",
            dependencies: ["OqrBindings"],
            path: "packages/swift/Sources/Oqr"
        ),
        .testTarget(
            name: "OqrTests",
            dependencies: ["Oqr"],
            path: "packages/swift/Tests/OqrTests"
        ),
    ]
)
