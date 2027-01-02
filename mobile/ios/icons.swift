// Build the two icon sets from the project's original artwork.
import Foundation
import CoreGraphics
import ImageIO

let original = URL(fileURLWithPath: "assets/icon-1024.png")
let catalog = URL(fileURLWithPath: "mobile/ios/App/Assets.xcassets")
let icons = catalog.appendingPathComponent("AppIcon.appiconset")
try FileManager.default.createDirectory(at: icons, withIntermediateDirectories: true)
guard let src = CGImageSourceCreateWithURL(original as CFURL, nil),
      let image = CGImageSourceCreateImageAtIndex(src, 0, nil), image.width == 1024, image.height == 1024
else { fatalError("Missing or invalid Multi Backup icon") }
var images = [[String: String]]()
func writeIcon(_ size: Int, _ scale: Int, _ mac: Bool) {
    let edge = size * scale
    let name = mac ? "mac-\(size)-\(scale).png" : "ios.png"
    let context = CGContext(data: nil, width: edge, height: edge, bitsPerComponent: 8,
                            bytesPerRow: edge * 4, space: CGColorSpaceCreateDeviceRGB(),
                            bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
    let rect = CGRect(x: 0, y: 0, width: CGFloat(edge), height: CGFloat(edge))
    context.setFillColor(red: 0.03, green: 0.09, blue: 0.19, alpha: 1)
    context.fill(rect)
    context.interpolationQuality = .high
    context.draw(image, in: rect)
    let dest = CGImageDestinationCreateWithURL(icons.appendingPathComponent(name) as CFURL,
                                              "public.png" as CFString, 1, nil)!
    CGImageDestinationAddImage(dest, context.makeImage()!, nil)
    precondition(CGImageDestinationFinalize(dest))
    var item = ["filename": name, "idiom": mac ? "mac" : "universal", "size": "\(size)x\(size)"]
    if mac { item["scale"] = "\(scale)x" } else { item["platform"] = "ios" }
    images.append(item)
}
writeIcon(1024, 1, false)
for size in [16, 32, 128, 256, 512] {
    for scale in [1, 2] { writeIcon(size, scale, true) }
}
let info: [String: Any] = ["version": 1, "author": "xcode"]
try JSONSerialization.data(withJSONObject: ["info": info]).write(to: catalog.appendingPathComponent("Contents.json"))
try JSONSerialization.data(withJSONObject: ["info": info, "images": images]).write(to: icons.appendingPathComponent("Contents.json"))

// Keep the welcome photograph local and separate from the installed app icon.
let welcome = catalog.appendingPathComponent("ServerRoom.imageset")
try FileManager.default.createDirectory(at: welcome, withIntermediateDirectories: true)
let photo = try Data(contentsOf: URL(fileURLWithPath: "mobile/welcome.jpg"))
try photo.write(to: welcome.appendingPathComponent("welcome.jpg"), options: .atomic)
let artwork = [["idiom": "universal", "filename": "welcome.jpg", "scale": "1x"]]
try JSONSerialization.data(withJSONObject: ["info": info, "images": artwork])
    .write(to: welcome.appendingPathComponent("Contents.json"))
