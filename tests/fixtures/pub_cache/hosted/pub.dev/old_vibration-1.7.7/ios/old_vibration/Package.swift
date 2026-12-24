// swift-tools-version: 5.9
import PackageDescription
let package = Package(
    name: "old_vibration",
    platforms: [.iOS(.v14)],
    products: [.library(name: "old-vibration", targets: ["old_vibration"])],
    targets: [.target(name: "old_vibration")]
)
