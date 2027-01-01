// swift-tools-version:5.5
import PackageDescription

let package = Package(
  name: "parcel-app",
  platforms: [
    .iOS(.v15)
  ],
  products: [
    .library(
      name: "parcel-app",
      type: .static,
      targets: ["parcel-app"])
  ],
  dependencies: [
    .package(name: "Tauri", path: ".tauri/tauri-api")
  ],
  targets: [
    .target(
      name: "parcel-app",
      dependencies: [
        .byName(name: "Tauri")
      ],
      path: "Sources")
  ]
)
