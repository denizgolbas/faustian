// S16 denemesi: Apple'ın cihaz üstü dikte motoru (Speech › DictationTranscriber, macOS 26) ile WAV
// dosyalarını yazıya çevirir. Dosya yolları stdin'den satır satır gelir; her dosya için stdout'a bir
// JSON satırı yazar: {"file","text","conf","ms"}. Dosyadan tanıma izin istemi açmaz (ölçüldü:
// SFSpeechRecognizer yetkisi "belirsiz" iken de çalışıyor). Ağ kullanmaz; model cihazdadır.
// Derleme: swiftc -parse-as-library -O apple-batch.swift -o apple-batch
// Kullanım: ls *.wav | ./apple-batch [--hints "Hasan,Ayşe,commit,push"]
import AVFoundation
import Foundation
import Speech

@main struct AppleBatch {
  static func emit(_ obj: [String: Any]) {
    if let d = try? JSONSerialization.data(withJSONObject: obj), let s = String(data: d, encoding: .utf8) { print(s) }
    fflush(stdout)
  }

  static func transcribe(_ path: String, hints: [String]) async throws -> (String, Double) {
    let t = DictationTranscriber(
      locale: Locale(identifier: "tr-TR"), contentHints: [.shortForm], transcriptionOptions: [],
      reportingOptions: [], attributeOptions: [.transcriptionConfidence])
    let analyzer = SpeechAnalyzer(modules: [t])
    if !hints.isEmpty {
      let ctx = AnalysisContext()
      ctx.contextualStrings[.general] = hints
      try await analyzer.setContext(ctx)
    }
    let file = try AVAudioFile(forReading: URL(fileURLWithPath: path))
    async let collected: (String, [Double]) = {
      var text = ""
      var confs: [Double] = []
      for try await r in t.results {
        text += String(r.text.characters)
        for run in r.text.runs { if let c = run.transcriptionConfidence { confs.append(c) } }
      }
      return (text, confs)
    }()
    if let last = try await analyzer.analyzeSequence(from: file) {
      try await analyzer.finalizeAndFinish(through: last)
    } else {
      await analyzer.cancelAndFinishNow()
    }
    let (text, confs) = try await collected
    return (text.trimmingCharacters(in: .whitespaces), confs.isEmpty ? 0 : confs.reduce(0, +) / Double(confs.count))
  }

  static func main() async {
    var hints: [String] = []
    let args = CommandLine.arguments
    if let i = args.firstIndex(of: "--hints"), i + 1 < args.count {
      hints = args[i + 1].split(separator: ",").map(String.init)
    }
    while let line = readLine() {
      let path = line.trimmingCharacters(in: .whitespaces)
      if path.isEmpty { continue }
      let t0 = Date()
      do {
        let (text, conf) = try await transcribe(path, hints: hints)
        emit(["file": (path as NSString).lastPathComponent, "text": text, "conf": conf,
              "ms": Int(Date().timeIntervalSince(t0) * 1000)])
      } catch {
        emit(["file": (path as NSString).lastPathComponent, "error": "\(error)"])
      }
    }
  }
}
