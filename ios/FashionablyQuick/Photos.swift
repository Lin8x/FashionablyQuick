// On-device photo processing: Vision's subject lifting removes the background (iOS 17+, nothing
// leaves the device), and the core reads the garment's colors from the cut-out.
import CoreImage
import CoreImage.CIFilterBuiltins
import UIKit
import Vision

enum Photos {
    /// A PNG of the photo, at most 1600 px on its longest side, without metadata (location too).
    static func normalize(_ image: UIImage) -> Data? {
        let longest = max(image.size.width, image.size.height)
        let scale = min(1, 1600 / max(longest, 1))
        let size = CGSize(width: image.size.width * scale, height: image.size.height * scale)
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1
        return UIGraphicsImageRenderer(size: size, format: format).pngData { _ in
            image.draw(in: CGRect(origin: .zero, size: size))
        }
    }

    /// The photo with its background removed (transparent), or nil when Vision finds no subject.
    static func removeBackground(_ png: Data) async -> Data? {
        guard let input = CIImage(data: png) else { return nil }
        let request = VNGenerateForegroundInstanceMaskRequest()
        let handler = VNImageRequestHandler(ciImage: input)
        do {
            try handler.perform([request])
            guard let result = request.results?.first else { return nil }
            let mask = try result.generateScaledMaskForImage(forInstances: result.allInstances, from: handler)
            let filter = CIFilter.blendWithMask()
            filter.inputImage = input
            filter.maskImage = CIImage(cvPixelBuffer: mask)
            filter.backgroundImage = CIImage.empty()
            guard let out = filter.outputImage else { return nil }
            let context = CIContext()
            guard let cg = context.createCGImage(out, from: input.extent) else { return nil }
            return UIImage(cgImage: cg).pngData()
        } catch {
            return nil
        }
    }

    /// Primary and secondary colors of a cut-out, from the core.
    static func palette(_ png: Data) -> (primary: String, secondary: String)? {
        guard let image = UIImage(data: png)?.cgImage else { return nil }
        let w = min(image.width, 256), h = min(image.height, 256)
        var rgba = [UInt8](repeating: 0, count: w * h * 4)
        guard let ctx = CGContext(data: &rgba, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4,
                                  space: CGColorSpaceCreateDeviceRGB(),
                                  bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return nil }
        ctx.draw(image, in: CGRect(x: 0, y: 0, width: w, height: h))
        guard let json = try? FashionablyQuick.palette(rgba: Data(rgba), width: UInt32(w), height: UInt32(h)),
              let obj = try? JSONSerialization.jsonObject(with: Data(json.utf8)) as? [String: Any] else { return nil }
        let primary = (obj["primary"] as? [String: Any])?["hex"] as? String
        let secondary = (obj["secondary"] as? [String: Any])?["hex"] as? String
        guard let primary else { return nil }
        return (primary, secondary ?? "")
    }
}

extension UIColor {
    convenience init(hex: String) {
        var v: UInt64 = 0
        Scanner(string: hex.trimmingCharacters(in: CharacterSet(charactersIn: "#"))).scanHexInt64(&v)
        self.init(red: CGFloat((v >> 16) & 0xff) / 255, green: CGFloat((v >> 8) & 0xff) / 255, blue: CGFloat(v & 0xff) / 255, alpha: 1)
    }
}
