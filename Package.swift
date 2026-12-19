// swift-tools-version: 5.9
import Foundation
import PackageDescription

// Releases download the prebuilt Rust library. With OPEN_QR_LOCAL_XCFRAMEWORK set,
// the one packages/swift/build-xcframework.sh assembles is used instead.
let ffi: Target =
    ProcessInfo.processInfo.environment["OPEN_QR_LOCAL_XCFRAMEWORK"] != nil
    ? .binaryTarget(name: "OpenQRFFI", path: "packages/swift/OpenQRFFI.xcframework")
    : .binaryTarget(
        name: "OpenQRFFI",
        url: "https://github.com/Calvin-LL/open-qr/releases/download/v0.0.1/OpenQRFFI.xcframework.zip",
        // The release workflow writes the checksum of the uploaded zip here.
        checksum: "1f138c5c1b22caa7d77c6690e4fb3fd1dc7bb56bee1778abc3e93f655d234292"
    )

let package = Package(
    name: "OpenQR",
    platforms: [.iOS(.v13), .macOS(.v11)],
    products: [
        .library(name: "OpenQR", targets: ["OpenQR"])
    ],
    targets: [
        ffi,
        // What UniFFI generates from the Rust library.
        .target(
            name: "OpenQRBindings",
            dependencies: ["OpenQRFFI"],
            path: "packages/swift/Sources/OpenQRBindings"
        ),
        // The hand-written API apps import.
        .target(
            name: "OpenQR",
            dependencies: ["OpenQRBindings"],
            path: "packages/swift/Sources/OpenQR"
        ),
        .testTarget(
            name: "OpenQRTests",
            dependencies: ["OpenQR"],
            path: "packages/swift/Tests/OpenQRTests"
        ),
    ]
)
