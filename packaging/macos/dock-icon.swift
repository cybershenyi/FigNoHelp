// Package the same artwork used in the editor with macOS Dock margins.
import AppKit
let url = URL(fileURLWithPath: CommandLine.arguments[1])
let dir = URL(fileURLWithPath: CommandLine.arguments[2])
guard let source = CGImageSourceCreateWithURL(url as CFURL,nil),
      let image = CGImageSourceCreateImageAtIndex(source,0,nil) else {exit(1)}
for size in [16,32,128,256,512] {
    for scale in [1,2] {
        let n = size * scale
        let suffix = scale == 2 ? "@2x" : ""
        let out = dir.appendingPathComponent("icon_\(size)x\(size)\(suffix).png")
        guard let c = CGContext(data:nil,width:n,height:n,bitsPerComponent:8,bytesPerRow:0,
                                space:CGColorSpace(name:CGColorSpace.sRGB)!,
                                bitmapInfo:CGImageAlphaInfo.premultipliedLast.rawValue),
              let dest = CGImageDestinationCreateWithURL(out as CFURL,"public.png" as CFString,1,nil)
        else {exit(1)}
        let width = CGFloat(n)
        // Source artwork occupies 960/1024. Target visible height is 824/1024.
        let inset = width * (1 - 824.0 / 960.0) / 2
        c.interpolationQuality = .high
        c.draw(image,in:CGRect(x:inset,y:inset,width:width-2*inset,height:width-2*inset))
        guard let bitmap = c.makeImage() else {exit(1)}
        CGImageDestinationAddImage(dest,bitmap,nil)
        guard CGImageDestinationFinalize(dest) else {exit(1)}
    }
}
