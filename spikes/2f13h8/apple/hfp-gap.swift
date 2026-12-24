// S16: Bluetooth kulaklıkta HFP geçiş boşluğu ölçer. SAHİP çalıştırır (mikrofon izni ister).
//
// Ne yapar: varsayılan çıkış (Bluetooth kulaklık, A2DP) üstünde sessize yakın bir ton çalar ve her
// çıkış geri çağrısının saatini kaydeder. Sonra kulaklığın mikrofonunu açar (kulaklık HFP'ye geçer),
// 3 sn dinler, kapatır (A2DP'ye döner). Çıkış geri çağrılarındaki en büyük aralık "duyulan boşluk"
// için iyi bir vekildir; mikrofonun ilk ses tamponuna kadar geçen süre "konuşmaya hazır" süresidir.
// 5 tur yapar, JSON satırı yazar. Bluetooth çıkış yoksa hiçbir şey açmadan çıkar.
//
// Derleme: swiftc -O hfp-gap.swift -o hfp-gap     Çalıştırma: AirPods takılıyken ./hfp-gap
import AVFoundation
import CoreAudio
import Foundation

setvbuf(stdout, nil, _IOLBF, 0)

func prop<T>(_ dev: AudioObjectID, _ sel: AudioObjectPropertySelector, _ scope: AudioObjectPropertyScope = kAudioObjectPropertyScopeGlobal, _ def: T) -> T {
  var addr = AudioObjectPropertyAddress(mSelector: sel, mScope: scope, mElement: kAudioObjectPropertyElementMain)
  var v = def
  var size = UInt32(MemoryLayout<T>.size)
  _ = AudioObjectGetPropertyData(dev, &addr, 0, nil, &size, &v)
  return v
}
func defaultDevice(_ sel: AudioObjectPropertySelector) -> AudioObjectID {
  prop(AudioObjectID(kAudioObjectSystemObject), sel, kAudioObjectPropertyScopeGlobal, AudioObjectID(0))
}
func name(_ dev: AudioObjectID) -> String {
  var addr = AudioObjectPropertyAddress(mSelector: kAudioObjectPropertyName, mScope: kAudioObjectPropertyScopeGlobal, mElement: kAudioObjectPropertyElementMain)
  var cf: Unmanaged<CFString>? = nil
  var size = UInt32(MemoryLayout<Unmanaged<CFString>?>.size)
  _ = AudioObjectGetPropertyData(dev, &addr, 0, nil, &size, &cf)
  return (cf?.takeRetainedValue() as String?) ?? "?"
}
func isBluetooth(_ dev: AudioObjectID) -> Bool {
  let t: UInt32 = prop(dev, kAudioDevicePropertyTransportType, kAudioObjectPropertyScopeGlobal, UInt32(0))
  return t == kAudioDeviceTransportTypeBluetooth || t == kAudioDeviceTransportTypeBluetoothLE
}
func rate(_ dev: AudioObjectID) -> Double { prop(dev, kAudioDevicePropertyNominalSampleRate, kAudioObjectPropertyScopeGlobal, 0.0) }

let out = defaultDevice(kAudioHardwarePropertyDefaultOutputDevice)
let inp = defaultDevice(kAudioHardwarePropertyDefaultInputDevice)
guard isBluetooth(out) else {
  print("{\"error\":\"varsayılan çıkış Bluetooth değil: \(name(out))\"}")
  exit(2)
}
if !isBluetooth(inp) {
  print("{\"uyari\":\"varsayılan giriş Bluetooth değil (\(name(inp))); Ses ayarlarından kulaklığın mikrofonunu seçin\"}")
}

// Çıkış: -50 dBFS 440 Hz ton; geri çağrı saatleri kaydedilir.
let lock = NSLock()
var stamps: [Double] = []
let player = AVAudioEngine()
var phase = 0.0
let src = AVAudioSourceNode { _, ts, frames, abl -> OSStatus in
  let now = Double(ts.pointee.mHostTime) * { var i = mach_timebase_info(); mach_timebase_info(&i); return Double(i.numer) / Double(i.denom) / 1e6 }()
  lock.lock(); stamps.append(now); lock.unlock()
  let bufs = UnsafeMutableAudioBufferListPointer(abl)
  for f in 0..<Int(frames) {
    let v = Float(sin(phase) * 0.003)
    phase += 2 * .pi * 440 / 48000
    for b in bufs { b.mData!.assumingMemoryBound(to: Float.self)[f] = v }
  }
  return noErr
}
player.attach(src)
player.connect(src, to: player.mainMixerNode, format: AVAudioFormat(standardFormatWithSampleRate: 48000, channels: 1))
try player.start()

func maxGap(from: Double, to: Double) -> Double {
  lock.lock(); let s = stamps.filter { $0 >= from - 50 && $0 <= to }; lock.unlock()
  var g = 0.0
  for i in 1..<max(1, s.count) { g = max(g, s[i] - s[i - 1]) }
  return g
}
func nowMs() -> Double { Date().timeIntervalSince1970 * 1000 }
func hostMs() -> Double {
  var i = mach_timebase_info(); mach_timebase_info(&i)
  return Double(mach_absolute_time()) * Double(i.numer) / Double(i.denom) / 1e6
}

Thread.sleep(forTimeInterval: 2)
print("{\"cikis\":\"\(name(out))\",\"giris\":\"\(name(inp))\",\"a2dp_hz\":\(rate(out))}")
var results: [[String: Double]] = []
for round in 1...5 {
  let mic = AVAudioEngine()
  var first = 0.0
  let t0 = hostMs()
  mic.inputNode.installTap(onBus: 0, bufferSize: 512, format: nil) { _, _ in if first == 0 { first = hostMs() } }
  do { try mic.start() } catch { print("{\"error\":\"mikrofon: \(error)\"}"); exit(1) }
  Thread.sleep(forTimeInterval: 3)
  let hfpRate = rate(out)
  let t1 = hostMs()
  mic.stop()
  mic.inputNode.removeTap(onBus: 0)
  Thread.sleep(forTimeInterval: 3)
  let t2 = hostMs()
  let r: [String: Double] = [
    "tur": Double(round), "mikrofon_hazir_ms": first > 0 ? first - t0 : -1,
    "acilis_boslugu_ms": maxGap(from: t0, to: t1), "kapanis_boslugu_ms": maxGap(from: t1, to: t2), "hfp_hz": hfpRate,
  ]
  results.append(r)
  print(String(data: try JSONSerialization.data(withJSONObject: r), encoding: .utf8)!)
}
player.stop()
