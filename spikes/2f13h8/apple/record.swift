// S16: sahibin 200 cümleyi kulaklığıyla okuması için terminal kayıt aracı. SAHİP çalıştırır.
//
// Her cümleyi gösterir; Enter'a basınca kayıt başlar, cümleyi okuyup yine Enter'a basınca durur.
// "t" + Enter son kaydı yeniden alır, "q" + Enter çıkar (kaldığı yerden devam eder: var olan
// dosyalar atlanır). Ses 16 kHz mono 16 bit WAV olarak <çıktı>/<id>_t<okuma>.wav yazılır. Ham ses
// yalnız bu klasörde kalır; hiçbir yere gönderilmez, depoya eklenmez.
//
// Derleme: swiftc -O record.swift -o record
// Kullanım: ./record ../corpus/cumleler.tsv ~/s16-kayit/sessiz 1
//   Sonra: tools/run_engines.py --audio ~/s16-kayit --conds sessiz  (kafe için tools/mix_owner.py)
import AVFoundation
import Foundation

setvbuf(stdout, nil, _IOLBF, 0)
let a = CommandLine.arguments
guard a.count >= 3 else {
  print("kullanım: record <cumleler.tsv> <çıktı klasörü> [okuma no, varsayılan 1]")
  exit(2)
}
let take = a.count > 3 ? a[3] : "1"
let outDir = URL(fileURLWithPath: (a[2] as NSString).expandingTildeInPath)
try FileManager.default.createDirectory(at: outDir, withIntermediateDirectories: true)
let rows = try String(contentsOfFile: a[1], encoding: .utf8).split(separator: "\n").dropFirst().map { $0.split(separator: "\t", omittingEmptySubsequences: false) }
let target = AVAudioFormat(commonFormat: .pcmFormatInt16, sampleRate: 16000, channels: 1, interleaved: true)!

func record(to url: URL) throws {
  let engine = AVAudioEngine()
  let input = engine.inputNode
  let inFmt = input.outputFormat(forBus: 0)
  guard let conv = AVAudioConverter(from: inFmt, to: target) else { throw NSError(domain: "conv", code: 1) }
  let file = try AVAudioFile(forWriting: url, settings: target.settings, commonFormat: .pcmFormatInt16, interleaved: true)
  input.installTap(onBus: 0, bufferSize: 1024, format: inFmt) { buf, _ in
    let cap = AVAudioFrameCount(Double(buf.frameLength) * 16000 / inFmt.sampleRate) + 16
    guard let out = AVAudioPCMBuffer(pcmFormat: target, frameCapacity: cap) else { return }
    var given = false
    conv.convert(to: out, error: nil) { _, st in
      if given { st.pointee = .noDataNow; return nil }
      given = true
      st.pointee = .haveData
      return buf
    }
    try? file.write(from: out)
  }
  try engine.start()
  _ = readLine()
  engine.stop()
  input.removeTap(onBus: 0)
}

var i = 0
while i < rows.count {
  let r = rows[i]
  guard r.count >= 4 else { i += 1; continue }
  let id = String(r[0])
  let url = outDir.appendingPathComponent("\(id)_t\(take).wav")
  if FileManager.default.fileExists(atPath: url.path) { i += 1; continue }
  print("\n[\(i + 1)/\(rows.count)] \(id):  \(r[3])")
  print("Enter = kaydı başlat, q = çık")
  let cmd = readLine() ?? "q"
  if cmd == "q" { break }
  print("● kayıt… bitince Enter")
  try record(to: url)
  print("kaydedildi. Enter = sonraki, t = yeniden al")
  if readLine() == "t" { try? FileManager.default.removeItem(at: url); continue }
  i += 1
}
print("bitti: \(outDir.path)")
