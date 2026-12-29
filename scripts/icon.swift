// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Draws the icon of the app. Run it only after a change here:
//   swift scripts/icon.swift scripts/AppIcon.icns
import AppKit
import SwiftUI

/// The same crown as in the window, in a square of 32 points, from the top left.
let crown: [(CGFloat, CGFloat)] = [(3, 9), (10, 15), (16, 5), (22, 15), (29, 9), (26, 26), (6, 26)]

func color(_ rgb: Int) -> CGColor {
    let part = { (shift: Int) in CGFloat((rgb >> shift) & 0xFF) / 255 }
    return CGColor(srgbRed: part(16), green: part(8), blue: part(0), alpha: 1)
}

/// macOS wants a rounded square of 824 points in a picture of 1024.
func picture(_ pixels: Int) -> Data {
    let space = CGColorSpace(name: CGColorSpace.sRGB)!
    let draw = CGContext(
        data: nil, width: pixels, height: pixels, bitsPerComponent: 8, bytesPerRow: 0, space: space,
        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    draw.scaleBy(x: CGFloat(pixels) / 1024, y: CGFloat(pixels) / 1024)
    let square = CGRect(x: 100, y: 100, width: 824, height: 824)
    draw.addPath(RoundedRectangle(cornerRadius: 185, style: .continuous).path(in: square).cgPath)
    draw.clip()
    let reds = [color(0xDB3540), color(0x9C121C)] as CFArray
    draw.drawLinearGradient(
        CGGradient(colorsSpace: space, colors: reds, locations: [0, 1])!,
        start: CGPoint(x: 512, y: 924), end: CGPoint(x: 512, y: 100), options: [])
    // The middle of the crown is at (16, 15.5) of its own square.
    let points = crown.map { CGPoint(x: 512 + ($0 - 16) * 19, y: 512 - ($1 - 15.5) * 19) }
    draw.setShadow(offset: CGSize(width: 0, height: -10), blur: 36, color: CGColor(gray: 0, alpha: 0.3))
    draw.addLines(between: points)
    draw.closePath()
    draw.setLineJoin(.round)
    draw.setLineWidth(22)
    draw.setFillColor(color(0xFFF8F4))
    draw.setStrokeColor(color(0xFFF8F4))
    draw.beginTransparencyLayer(auxiliaryInfo: nil)
    draw.drawPath(using: .fillStroke)
    draw.endTransparencyLayer()
    return NSBitmapImageRep(cgImage: draw.makeImage()!).representation(using: .png, properties: [:])!
}

let folder = FileManager.default.temporaryDirectory.appendingPathComponent("queen-\(getpid()).iconset")
try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
// Without the largest size and doubles, because the whole app has only about 2 MB.
for (name, pixels) in [
    ("16x16", 16), ("16x16@2x", 32), ("32x32", 32), ("32x32@2x", 64), ("128x128", 128),
    ("128x128@2x", 256), ("256x256@2x", 512),
] {
    try picture(pixels).write(to: folder.appendingPathComponent("icon_\(name).png"))
}
let pack = try Process.run(
    URL(fileURLWithPath: "/usr/bin/iconutil"),
    arguments: ["--convert", "icns", "--output", CommandLine.arguments[1], folder.path])
pack.waitUntilExit()
try FileManager.default.removeItem(at: folder)
exit(pack.terminationStatus)
