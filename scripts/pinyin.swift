// Writes crates/core/src/pgn/pinyin.bin and pinyin.txt: the toneless pinyin of
// every character from U+4E00 to U+9FA5, taken from the ICU of the machine it
// runs on (macOS): `swift scripts/pinyin.swift`. ü is written v.
import Foundation

var syllables: [String] = [""]
var known: [String: Int] = ["": 0]
var table = Data()
for code in 0x4E00...0x9FA5 {
    let toned = String(UnicodeScalar(code)!).applyingTransform(.mandarinToLatin, reverse: false) ?? ""
    let marked = toned.decomposedStringWithCanonicalMapping.unicodeScalars
    var plain = ""
    for scalar in marked {
        if scalar.value == 0x308 { plain = String(plain.dropLast()) + "v" }
        else if scalar.value >= 0x61 && scalar.value <= 0x7A { plain.unicodeScalars.append(scalar) }
    }
    if known[plain] == nil { known[plain] = syllables.count; syllables.append(plain) }
    let n = known[plain]!
    table.append(UInt8(n & 0xFF))
    table.append(UInt8(n >> 8))
}
let at = URL(fileURLWithPath: "crates/core/src/pgn")
try! table.write(to: at.appendingPathComponent("pinyin.bin"))
try! syllables.joined(separator: " ").write(to: at.appendingPathComponent("pinyin.txt"), atomically: true, encoding: .utf8)
