import QuickLookThumbnailing
import AppKit
import ImageIO

func cover(_ url: URL, _ pixels: Int) -> CGImage? {
    guard let archive = archive_read_new() else { return nil }
    defer { archive_read_free(archive) }
    guard archive_read_support_format_zip(archive) == 0,
          archive_read_open_filename(archive, url.path, 65536) == 0 else { return nil }
    var entry: OpaquePointer?
    for _ in 0..<20000 {
        guard archive_read_next_header(archive, &entry) == 0 else { return nil }
        guard let path = archive_entry_pathname(entry), String(validatingUTF8: path) == "thumbnail.png" else { continue }
        let length = Int(archive_entry_size(entry))
        guard (1...8388608).contains(length) else { return nil }
        var data = Data(count: length)
        guard data.withUnsafeMutableBytes({ archive_read_data(archive, $0.baseAddress, length) }) == length,
              data.starts(with: [137,80,78,71,13,10,26,10]),
              let source = CGImageSourceCreateWithData(data as CFData, nil),
              let props = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [String:Any],
              let w = props[kCGImagePropertyPixelWidth as String] as? Int,
              let h = props[kCGImagePropertyPixelHeight as String] as? Int,
              (1...8192).contains(w), (1...8192).contains(h) else { return nil }
        return CGImageSourceCreateThumbnailAtIndex(source, 0, [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceThumbnailMaxPixelSize: min(2048, pixels)
        ] as CFDictionary)
    }
    return nil
}

@objc(FigThumbnailProvider)
final class FigThumbnailProvider: QLThumbnailProvider {
    override func provideThumbnail(for request: QLFileThumbnailRequest,
                                   _ handler: @escaping (QLThumbnailReply?, Error?) -> Void) {
        let size = request.maximumSize
        guard let image = cover(request.fileURL, Int(max(size.width,size.height) * request.scale)) else {
            handler(nil, CocoaError(.fileReadCorruptFile))
            return
        }
        let ratio = min(size.width / CGFloat(image.width), size.height / CGFloat(image.height))
        let fit = CGSize(width: CGFloat(image.width) * ratio, height: CGFloat(image.height) * ratio)
        handler(QLThumbnailReply(contextSize: fit, drawing: { context in
            context.draw(image, in: CGRect(origin: .zero, size: fit))
            return true
        }), nil)
    }
}
