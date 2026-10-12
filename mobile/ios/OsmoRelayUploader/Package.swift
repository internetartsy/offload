// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "OsmoRelayUploader",
    platforms: [.iOS(.v16), .macOS(.v13)],
    products: [
        .library(name: "OsmoRelayUploader", targets: ["OsmoRelayUploader"]),
    ],
    targets: [
        .target(name: "OsmoRelayUploader"),
        .testTarget(name: "OsmoRelayUploaderTests", dependencies: ["OsmoRelayUploader"]),
    ]
)
