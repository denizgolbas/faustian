// faustian-listen: Turkish speech to text for voice mode (voice/stt.js), on this Mac only.
// Uses SFSpeechRecognizer with requiresOnDeviceRecognition, so no audio leaves the computer and
// nothing is paid for; when on-device recognition is not available it refuses instead of falling
// back to Apple's servers. Prints JSON lines on stdout:
//   {"t":"ready"}                                    listening (microphone open)
//   {"t":"partial","text":"…"}                       what it has heard so far
//   {"t":"final","text":"…","confidence":0.9,"alternatives":[{"text":"…","confidence":0.4}]}
//   {"t":"error","error":"…","code":"denied|unavailable|failed"}
//   {"t":"ok"}                                       --check: both permissions are there
// Arguments: --locale tr-TR, --file <audio> (recognize a file instead of the microphone),
// --seconds <n> (longest listen), --hints "evet,hayır,…" (contextual strings: the fixed vocabulary),
// --check (ask for the permissions only).
// The microphone listen ends after a short silence once speech was heard, at --seconds, or when a
// line "stop" (or end of input) comes on stdin: push-to-talk pressed again.
// Built by build/build.sh (darwin) or on first use by voice/stt.js with swiftc.
import AVFoundation
import Darwin
import Foundation
import Speech

setvbuf(stdout, nil, _IOLBF, 0)

// macOS asks about the microphone and speech recognition for the "responsible" app: started from
// the editor that would be Faustian (or whatever editor runs the extension), whose Info.plist may
// not name speech recognition, and TCC ends such a process. So the helper starts itself again as its
// own responsible process (the private but long-standing responsibility_spawnattrs_setdisclaim, as
// terminals and browsers do): macOS then asks for faustian-listen itself, with the usage texts
// embedded in this binary. stdin and stdout are inherited, so the caller sees no difference.
typealias Disclaim = @convention(c) (UnsafeMutablePointer<posix_spawnattr_t?>, Int32) -> Int32
if ProcessInfo.processInfo.environment["FAUSTIAN_LISTEN_OWN"] == nil,
   let sym = dlsym(UnsafeMutableRawPointer(bitPattern: -2), "responsibility_spawnattrs_setdisclaim") {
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
    // Ended by the caller: the child goes too.
    let child = pid
    signal(SIGTERM, SIG_IGN)
    let src = DispatchSource.makeSignalSource(signal: SIGTERM, queue: .global())
    src.setEventHandler { kill(child, SIGTERM) }
    src.resume()
    while waitpid(pid, &st, 0) < 0 && errno == EINTR {}
    exit((st & 0x7f) == 0 ? (st >> 8) & 0xff : 128 + (st & 0x7f))
  }
  // Could not start itself again: go on as is (asked for the caller's app).
}
func emit(_ obj: [String: Any]) {
  if let data = try? JSONSerialization.data(withJSONObject: obj), let s = String(data: data, encoding: .utf8) { print(s) }
}
// `code` says what the caller can do about it: denied (the owner said no, or it is restricted),
// unavailable (no on-device Turkish, no microphone), failed (anything else).
func fail(_ msg: String, _ code: String = "failed") -> Never { emit(["t": "error", "error": msg, "code": code]); exit(1) }

var locale = "tr-TR"
var file: String? = nil
var seconds = 8.0
var hints: [String] = []
var checkOnly = false
var args = Array(CommandLine.arguments.dropFirst())
while !args.isEmpty {
  let a = args.removeFirst()
  switch a {
  case "--locale": locale = args.isEmpty ? locale : args.removeFirst()
  case "--file": file = args.isEmpty ? nil : args.removeFirst()
  case "--seconds": seconds = Double(args.isEmpty ? "" : args.removeFirst()) ?? seconds
  case "--hints": hints = (args.isEmpty ? "" : args.removeFirst()).split(separator: ",").map { String($0) }
  case "--check": checkOnly = true
  default: break
  }
}

// Waits on the main run loop (never blocks it: the answers may come on the main queue) for an
// answer the system asks the owner for; a minute at most.
func waitFor(_ done: () -> Bool) {
  let until = Date().addingTimeInterval(60)
  while !done() && Date() < until { RunLoop.main.run(until: Date().addingTimeInterval(0.1)) }
}

var status = SFSpeechRecognizer.authorizationStatus()
if status == .notDetermined {
  var asked = false
  SFSpeechRecognizer.requestAuthorization { s in status = s; asked = true }
  waitFor { asked }
}
if status != .authorized { fail("speech recognition not allowed (System Settings › Privacy & Security › Speech Recognition)", "denied") }
guard let recognizer = SFSpeechRecognizer(locale: Locale(identifier: locale)) else { fail("no recognizer for \(locale)", "unavailable") }
if !recognizer.supportsOnDeviceRecognition { fail("on-device recognition for \(locale) is not available; enable Dictation for Turkish in System Settings › Keyboard", "unavailable") }

if file == nil {
  var mic = AVCaptureDevice.authorizationStatus(for: .audio)
  if mic == .notDetermined {
    var asked = false
    AVCaptureDevice.requestAccess(for: .audio) { ok in mic = ok ? .authorized : .denied; asked = true }
    waitFor { asked }
  }
  if mic != .authorized { fail("microphone not allowed (System Settings › Privacy & Security › Microphone)", "denied") }
}
// Asked for both, nothing listened to: voice mode turned on asks once, before the first question.
if checkOnly { emit(["t": "ok"]); exit(0) }

func finalOf(_ result: SFSpeechRecognitionResult) -> [String: Any] {
  func conf(_ t: SFTranscription) -> Double {
    let segs = t.segments
    if segs.isEmpty { return 0 }
    return segs.map { Double($0.confidence) }.reduce(0, +) / Double(segs.count)
  }
  let best = result.bestTranscription
  let alts = result.transcriptions.dropFirst().prefix(4).map { ["text": $0.formattedString, "confidence": conf($0)] as [String: Any] }
  return ["t": "final", "text": best.formattedString, "confidence": conf(best), "alternatives": Array(alts)]
}

var finished = false
func finish(_ obj: [String: Any]) {
  if finished { return }
  finished = true
  emit(obj)
  exit(0)
}

if let path = file {
  let request = SFSpeechURLRecognitionRequest(url: URL(fileURLWithPath: path))
  request.requiresOnDeviceRecognition = true
  request.shouldReportPartialResults = false
  request.taskHint = .confirmation
  request.contextualStrings = hints
  recognizer.recognitionTask(with: request) { result, error in
    if let r = result, r.isFinal { finish(finalOf(r)) }
    else if let e = error { finish(["t": "error", "error": e.localizedDescription]) }
  }
  RunLoop.main.run()
}

let engine = AVAudioEngine()
let request = SFSpeechAudioBufferRecognitionRequest()
request.requiresOnDeviceRecognition = true
request.shouldReportPartialResults = true
request.taskHint = .confirmation
request.contextualStrings = hints
let input = engine.inputNode
let format = input.outputFormat(forBus: 0)
if format.channelCount == 0 { fail("no microphone", "unavailable") }
var heardAt: Date? = nil
var last: SFSpeechRecognitionResult? = nil
input.installTap(onBus: 0, bufferSize: 1024, format: format) { buffer, _ in request.append(buffer) }
engine.prepare()
do { try engine.start() } catch { fail("microphone: \(error.localizedDescription)") }
emit(["t": "ready"])

func stopListening() {
  engine.stop()
  input.removeTap(onBus: 0)
  request.endAudio()
  // The recognizer sends its final result shortly after the audio ends.
  DispatchQueue.main.asyncAfter(deadline: .now() + 2.0) {
    if let r = last { finish(finalOf(r)) } else { finish(["t": "final", "text": "", "confidence": 0, "alternatives": []]) }
  }
}

recognizer.recognitionTask(with: request) { result, error in
  if let r = result {
    last = r
    heardAt = Date()
    if r.isFinal { finish(finalOf(r)) } else { emit(["t": "partial", "text": r.bestTranscription.formattedString]) }
  } else if let e = error, !finished {
    if let r = last { finish(finalOf(r)) } else { finish(["t": "error", "error": e.localizedDescription]) }
  }
}

let started = Date()
var stopped = false
// Silence after speech, or the longest listen.
Timer.scheduledTimer(withTimeInterval: 0.2, repeats: true) { _ in
  if stopped { return }
  let now = Date()
  if now.timeIntervalSince(started) >= seconds || (heardAt != nil && now.timeIntervalSince(heardAt!) >= 1.2) {
    stopped = true
    stopListening()
  }
}
// Push-to-talk pressed again: "stop" on stdin, or stdin closed.
DispatchQueue.global().async {
  while let line = readLine() { if line.trimmingCharacters(in: .whitespaces) == "stop" { break } }
  DispatchQueue.main.async { if !stopped { stopped = true; stopListening() } }
}
RunLoop.main.run()
