// Draws each page of a PDF at 144 dpi on white and prints the PNGs' paths.
import AppKit
import PDFKit

let file = URL(fileURLWithPath: CommandLine.arguments[1])
guard let document = PDFDocument(url: file) else { exit(1) }
for index in 0..<document.pageCount {
  let page = document.page(at: index)!
  let box = page.bounds(for: .mediaBox)
  let (width, height) = (Int(box.width * 2), Int(box.height * 2))
  let context = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: 0,
    space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
  context.setFillColor(CGColor(red: 1, green: 1, blue: 1, alpha: 1))
  context.fill(CGRect(x: 0, y: 0, width: width, height: height))
  context.scaleBy(x: 2, y: 2)
  page.draw(with: .mediaBox, to: context)
  let out = file.deletingPathExtension().path + "-\(index + 1).png"
  try NSBitmapImageRep(cgImage: context.makeImage()!).representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: out))
  print(out)
}
