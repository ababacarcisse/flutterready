// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "share_modern",
    platforms: [
        .iOS("13.0")
    ],
    products: [
        .library(name: "share-modern", targets: ["share_modern"])
    ],
    dependencies: [
        .package(name: "FlutterFramework", path: "../FlutterFramework")
    ],
    targets: [
        .target(
            name: "share_modern",
            dependencies: [
                .product(name: "FlutterFramework", package: "FlutterFramework")
            ]
        )
    ]
)
