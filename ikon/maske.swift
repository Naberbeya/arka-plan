// Kare görseli macOS ikon ölçüsüne getirir: 1024 tuval, 824 yuvarlak köşeli alan.
import AppKit
let a = CommandLine.arguments
guard let d = NSData(contentsOfFile: a[1]), let s = CGImageSourceCreateWithData(d, nil), let g = CGImageSourceCreateImageAtIndex(s, 0, nil)
else { print("Görsel açılamadı"); exit(1) }
let k = min(g.width, g.height)
let kare = g.cropping(to: CGRect(x: (g.width - k) / 2, y: (g.height - k) / 2, width: k, height: k))!
let c = CGContext(data: nil, width: 1024, height: 1024, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
let r = CGRect(x: 100, y: 100, width: 824, height: 824)
c.addPath(CGPath(roundedRect: r, cornerWidth: 185, cornerHeight: 185, transform: nil)); c.clip()
c.interpolationQuality = .high; c.draw(kare, in: r)
try! NSBitmapImageRep(cgImage: c.makeImage()!).representation(using: .png, properties: [:])!.write(to: URL(filePath: a[2]))
