// faustian-listen: Turkish speech to text for Faustian v3 voice mode, on this Mac only.
//
// Ported from v2 (feature/voice-prototype, extension/voice/listen.swift) and moved to the macOS 26
// Speech framework: SpeechAnalyzer + DictationTranscriber (on-device tr-TR). Measured in S16: file
// recognition with DictationTranscriber needs no speech recognition permission, so on macOS 26+ the
// owner is asked once, for the microphone only. Older macOS falls back to SFSpeechRecognizer with
// requiresOnDeviceRecognition (asks for speech recognition too). Nothing ever leaves the Mac.
//
// Prints JSON lines on stdout:
//   {"t":"ready"}                                     microphone open
//   {"t":"partial","text":"…"}                        heard so far (microphone only)
//   {"t":"final","text":"…","confidence":0.9,"ms":312} result; ms = end of audio → result
//   {"t":"mic","status":"notDetermined|denied|restricted|authorized"}   --mic-status
//   {"t":"ok"}                                        --check: microphone allowed
//   {"t":"error","error":"…","code":"denied|unavailable|failed"}
// Arguments: --file <audio>, --seconds <n> (longest listen, default 8), --hints "Hasan,commit,…",
// --mic-status (never asks), --check (asks for the microphone; only when the owner turns voice on),
// --version.
//
// Identity: the binary embeds Info.plist (CFBundleIdentifier dev.faustian.listen) in __TEXT,__info_plist,
// so codesign keeps that identifier when the release signs it again without -i, and macOS keeps the
// microphone permission for it (build.sh, check-identity.sh, .github/workflows/faustian-listen.yml).
import AVFoundation
import Darwin
import Foundation
import Speech

setvbuf(stdout, nil, _IOLBF, 0)

// macOS asks about the microphone for the "responsible" process. Started by faustiand or the app,
// that would be them, so the helper starts itself again as its own responsible process (the private
// but long-standing responsibility_spawnattrs_setdisclaim, as terminals do); macOS then asks for
// faustian-listen itself, with the usage text embedded in this binary. stdin and stdout are
// inherited, so the caller sees no difference. FAUSTIAN_LISTEN_OWN marks the second start.
typealias Disclaim = @convention(c) (UnsafeMutablePointer<posix_spawnattr_t?>, Int32) -> Int32
if ProcessInfo.processInfo.environment["FAUSTIAN_LISTEN_OWN"] == nil,
  let sym = dlsym(UnsafeMutableRawPointer(bitPattern: -2), "responsibility_spawnattrs_setdisclaim")
{
  let disclaim = unsafeBitCast(sym, to: Disclaim.self)
  var attr: posix_spawnattr_t? = nil
  posix_spawnattr_init(&attr)
  _ = disclaim(&attr, 1)
  setenv("FAUSTIAN_LISTEN_OWN", "1", 1)
  let me = CommandLine.arguments
  var argv: [UnsafeMutablePointer<CChar>?] = me.map { strdup($0) } + [nil]
  var pid: pid_t = 0
  let path = Bundle.main.executablePath ?? me[0]
  if posix_spawn(&pid, path, nil, &attr, &argv, environ) == 0 {
    var st: Int32 = 0
    let child = pid
    signal(SIGTERM, SIG_IGN)
    let src = DispatchSource.makeSignalSource(signal: SIGTERM, queue: .global())
    src.setEventHandler { kill(child, SIGTERM) }
    src.resume()
    while waitpid(pid, &st, 0) < 0 && errno == EINTR {}
    exit((st & 0x7f) == 0 ? (st >> 8) & 0xff : 128 + (st & 0x7f))
  }
}

func emit(_ obj: [String: Any]) {
  if let d = try? JSONSerialization.data(withJSONObject: obj), let s = String(data: d, encoding: .utf8) { print(s) }
}
func fail(_ msg: String, _ code: String = "failed") -> Never {
  emit(["t": "error", "error": msg, "code": code])
  exit(1)
}

var file: String? = nil
var seconds = 8.0
var hints: [String] = []
var mode = "listen"
var args = Array(CommandLine.arguments.dropFirst())
while !args.isEmpty {
  let a = args.removeFirst()
  switch a {
  case "--file": file = args.isEmpty ? nil : args.removeFirst()
  case "--seconds": seconds = Double(args.isEmpty ? "" : args.removeFirst()) ?? seconds
  case "--hints": hints = (args.isEmpty ? "" : args.removeFirst()).split(separator: ",").map(String.init)
  case "--mic-status": mode = "mic-status"
  case "--check": mode = "check"
  case "--version": mode = "version"
  default: break
  }
}

func micName(_ s: AVAuthorizationStatus) -> String {
  switch s {
  case .authorized: return "authorized"
  case .denied: return "denied"
  case .restricted: return "restricted"
  default: return "notDetermined"
  }
}

func waitFor(_ done: () -> Bool) {
  let until = Date().addingTimeInterval(60)
  while !done() && Date() < until { RunLoop.main.run(until: Date().addingTimeInterval(0.1)) }
}

func requireMic() {
  var mic = AVCaptureDevice.authorizationStatus(for: .audio)
  if mic == .notDetermined {
    var asked = false
    AVCaptureDevice.requestAccess(for: .audio) { ok in
      mic = ok ? .authorized : .denied
      asked = true
    }
    waitFor { asked }
  }
  if mic != .authorized { fail("microphone not allowed (System Settings › Privacy & Security › Microphone)", "denied") }
}

switch mode {
case "version":
  emit(["t": "version", "id": Bundle.main.bundleIdentifier ?? "", "version": "0.1.0"])
  exit(0)
case "mic-status":
  emit(["t": "mic", "status": micName(AVCaptureDevice.authorizationStatus(for: .audio))])
  exit(0)
case "check":
  requireMic()
  emit(["t": "ok"])
  exit(0)
default: break
}

let locale = Locale(identifier: "tr-TR")

// MARK: macOS 26+: SpeechAnalyzer + DictationTranscriber

@available(macOS 26.0, *)
func makeTranscriber() -> DictationTranscriber {
  DictationTranscriber(
    locale: locale, contentHints: [.shortForm], transcriptionOptions: [],
    reportingOptions: file == nil ? [.volatileResults] : [], attributeOptions: [.transcriptionConfidence])
}

@available(macOS 26.0, *)
func collect(_ t: DictationTranscriber, partial: Bool) async throws -> (String, Double) {
  var text = ""
  var confs: [Double] = []
  for try await r in t.results {
    // From a file every result is final; from the microphone volatile results come first.
    if !partial || r.isFinal {
      text += String(r.text.characters)
      for run in r.text.runs { if let c = run.transcriptionConfidence { confs.append(c) } }
    } else if partial {
      emit(["t": "partial", "text": text + String(r.text.characters)])
    }
  }
  return (text.trimmingCharacters(in: .whitespaces), confs.isEmpty ? 0 : confs.reduce(0, +) / Double(confs.count))
}

@available(macOS 26.0, *)
func analyzerRun() async {
  let t = makeTranscriber()
  // Read results from the start, on its own task (not the main actor the top level runs on).
  let collector = Task.detached { try await collect(t, partial: file == nil) }
  let analyzer = SpeechAnalyzer(modules: [t])
  do {
    if !hints.isEmpty {
      let ctx = AnalysisContext()
      ctx.contextualStrings[.general] = hints
      try await analyzer.setContext(ctx)
    }
    if let path = file {
      let f = try AVAudioFile(forReading: URL(fileURLWithPath: path))
      let t0 = Date()
      if let last = try await analyzer.analyzeSequence(from: f) {
        try await analyzer.finalizeAndFinish(through: last)
      } else {
        await analyzer.cancelAndFinishNow()
      }
      let (text, conf) = try await collector.value
      emit(["t": "final", "text": text, "confidence": conf, "ms": Int(Date().timeIntervalSince(t0) * 1000)])
      exit(0)
    }
    requireMic()
    guard let fmt = await SpeechAnalyzer.bestAvailableAudioFormat(compatibleWith: [t]) else {
      fail("no audio format for the Turkish dictation model", "unavailable")
    }
    let engine = AVAudioEngine()
    let input = engine.inputNode
    let inFmt = input.outputFormat(forBus: 0)
    if inFmt.channelCount == 0 { fail("no microphone", "unavailable") }
    guard let conv = AVAudioConverter(from: inFmt, to: fmt) else { fail("audio converter") }
    let (stream, cont) = AsyncStream<AnalyzerInput>.makeStream()
    input.installTap(onBus: 0, bufferSize: 1024, format: inFmt) { buf, _ in
      let cap = AVAudioFrameCount(Double(buf.frameLength) * fmt.sampleRate / inFmt.sampleRate) + 16
      guard let out = AVAudioPCMBuffer(pcmFormat: fmt, frameCapacity: cap) else { return }
      var given = false
      conv.convert(to: out, error: nil) { _, status in
        if given {
          status.pointee = .noDataNow
          return nil
        }
        given = true
        status.pointee = .haveData
        return buf
      }
      cont.yield(AnalyzerInput(buffer: out))
    }
    engine.prepare()
    try engine.start()
    emit(["t": "ready"])
    try await analyzer.start(inputSequence: stream)
    // Push-to-talk released ("stop" line or stdin closed) or the longest listen.
    let stopped = Date()
    await withTaskGroup(of: Void.self) { g in
      g.addTask { try? await Task.sleep(nanoseconds: UInt64(seconds * 1e9)) }
      g.addTask {
        while let line = readLine() { if line.trimmingCharacters(in: .whitespaces) == "stop" { break } }
      }
      await g.next()
      g.cancelAll()
    }
    _ = stopped
    engine.stop()
    input.removeTap(onBus: 0)
    cont.finish()
    let t0 = Date()
    try await analyzer.finalizeAndFinishThroughEndOfInput()
    let (text, conf) = try await collector.value
    emit(["t": "final", "text": text, "confidence": conf, "ms": Int(Date().timeIntervalSince(t0) * 1000)])
    exit(0)
  } catch {
    fail("\(error)")
  }
}

// MARK: older macOS: SFSpeechRecognizer, on-device only

func legacyRun() {
  var status = SFSpeechRecognizer.authorizationStatus()
  if status == .notDetermined {
    var asked = false
    SFSpeechRecognizer.requestAuthorization { s in
      status = s
      asked = true
    }
    waitFor { asked }
  }
  if status != .authorized { fail("speech recognition not allowed", "denied") }
  guard let rec = SFSpeechRecognizer(locale: locale), rec.supportsOnDeviceRecognition else {
    fail("on-device Turkish recognition is not available", "unavailable")
  }
  guard let path = file else { fail("microphone listening needs macOS 26 in this spike build", "unavailable") }
  let req = SFSpeechURLRecognitionRequest(url: URL(fileURLWithPath: path))
  req.requiresOnDeviceRecognition = true
  req.shouldReportPartialResults = false
  req.contextualStrings = hints
  let t0 = Date()
  rec.recognitionTask(with: req) { r, e in
    if let r = r, r.isFinal {
      let segs = r.bestTranscription.segments
      let conf = segs.isEmpty ? 0 : segs.map { Double($0.confidence) }.reduce(0, +) / Double(segs.count)
      emit(["t": "final", "text": r.bestTranscription.formattedString, "confidence": conf,
            "ms": Int(Date().timeIntervalSince(t0) * 1000)])
      exit(0)
    } else if let e = e {
      fail(e.localizedDescription)
    }
  }
  RunLoop.main.run()
}

if #available(macOS 26.0, *) {
  Task { await analyzerRun() }
  RunLoop.main.run()
} else {
  legacyRun()
}
