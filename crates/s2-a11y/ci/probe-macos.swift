// macOS CI only: read the probe window's tree from ANOTHER process through the AX API, the way
// VoiceOver does. That needs the Accessibility permission; the script never asks for it or
// changes it. If this process is not trusted it records that, warns, and exits 0 (nothing
// measured). It starts the app with a normal window, so it refuses to run outside CI.
// usage: CI=true swift probe-macos.swift <binary> <out-dir>
import ApplicationServices
import Foundation

guard ProcessInfo.processInfo.environment["CI"] == "true" else {
    print("probe-macos.swift opens a normal window; it runs only in CI (CI=true)")
    exit(2)
}
let exe = CommandLine.arguments[1]
let out = CommandLine.arguments[2]
try? FileManager.default.createDirectory(atPath: out, withIntermediateDirectories: true)
let logURL = URL(fileURLWithPath: out).appendingPathComponent("ax-external.jsonl")
FileManager.default.createFile(atPath: logURL.path, contents: nil)
let log = try! FileHandle(forWritingTo: logURL)
var failed = 0
var checks = 0

func emit(_ d: [String: Any]) {
    let data = try! JSONSerialization.data(withJSONObject: d, options: [.sortedKeys])
    log.write(data)
    log.write("\n".data(using: .utf8)!)
}
func check(_ name: String, _ ok: Bool, _ detail: String, asIntended: Bool? = nil) {
    if !ok { failed += 1 }
    checks += 1
    var rec: [String: Any] = ["event": "check", "os": "macos", "name": name, "ok": ok, "detail": detail]
    if let a = asIntended { rec["element"] = true; rec["as_intended"] = a }
    emit(rec)
    print("\(name.padding(toLength: 28, withPad: " ", startingAt: 0)) \(ok ? "ok" : "FAIL")  \(detail)")
}

let trusted = AXIsProcessTrusted()
emit(["event": "ax_trusted", "trusted": trusted])
print("AXIsProcessTrusted: \(trusted)")
if !trusted {
    print("::warning::cross-process AX probe skipped: this runner's process is not trusted for Accessibility; nothing measured")
    exit(0)
}

// The ten elements: AXIdentifier, AXRole, AXSubrole (when it tells them apart), where the
// spoken text is (AXTitle, or AXValue for static text), the exact text, and whether the role
// is what the app asked for. Same table as src/macos_probe.rs.
struct Expected {
    let id: String, role: String, subrole: String?, fromValue: Bool, name: String, asIntended: Bool
}
let expected: [Expected] = [
    Expected(id: "heading", role: "Heading", subrole: nil, fromValue: false, name: "Ekran okuyucu denemesi", asIntended: false),
    Expected(id: "agent-list", role: "AXList", subrole: nil, fromValue: false, name: "Ajanlar", asIntended: true),
    Expected(id: "agent-0", role: "AXGroup", subrole: "AXUnknown", fromValue: false, name: "Test onarımı", asIntended: false),
    Expected(id: "agent-1", role: "AXGroup", subrole: "AXUnknown", fromValue: false, name: "Belge yazımı", asIntended: false),
    Expected(id: "agent-2", role: "AXGroup", subrole: "AXUnknown", fromValue: false, name: "Kod incelemesi", asIntended: false),
    Expected(id: "message", role: "AXTextField", subrole: nil, fromValue: false, name: "Mesaj", asIntended: true),
    Expected(id: "send", role: "AXButton", subrole: nil, fromValue: false, name: "Gönder", asIntended: true),
    Expected(id: "status", role: "AXStaticText", subrole: nil, fromValue: true, name: "Durum: hazır", asIntended: true),
    Expected(id: "editor", role: "AXTextArea", subrole: nil, fromValue: false, name: "Editör: main.rs", asIntended: true),
    Expected(id: "caret", role: "AXStaticText", subrole: nil, fromValue: true, name: "Satır 1, sütun 1: fn main() {", asIntended: true),
]
let wantChecks = expected.count + 3 // + field echo, button press, editor line

let p = Process()
p.executableURL = URL(fileURLWithPath: exe)
p.arguments = ["--exit-after-ms", "60000"]
p.standardOutput = FileHandle(forWritingAtPath: {
    let path = URL(fileURLWithPath: out).appendingPathComponent("ax-external-app.jsonl").path
    FileManager.default.createFile(atPath: path, contents: nil)
    return path
}())
try! p.run()
// `exit` does not run `defer`, so every way out goes through here.
func finish() -> Never {
    p.terminate()
    p.waitUntilExit()
    if checks != wantChecks {
        failed += 1
        print("expected \(wantChecks) checks, wrote \(checks)")
    }
    print("failed checks: \(failed)")
    exit(failed > 0 ? 1 : 0)
}
let app = AXUIElementCreateApplication(p.processIdentifier)

func attr(_ e: AXUIElement, _ a: String) -> CFTypeRef? {
    var v: CFTypeRef?
    return AXUIElementCopyAttributeValue(e, a as CFString, &v) == .success ? v : nil
}
func str(_ e: AXUIElement, _ a: String) -> String? {
    guard let v = attr(e, a) else { return nil }
    if let s = v as? String { return s }
    return "\(v)"
}
func kids(_ e: AXUIElement) -> [AXUIElement] {
    (attr(e, kAXChildrenAttribute as String) as? [AXUIElement]) ?? []
}
func walk(_ e: AXUIElement, _ depth: Int = 0, _ acc: inout [(Int, AXUIElement)]) {
    if depth > 14 { return }
    for c in kids(e) {
        acc.append((depth, c))
        walk(c, depth + 1, &acc)
    }
}
func tree() -> [(Int, AXUIElement)] { var acc: [(Int, AXUIElement)] = []; walk(app, 0, &acc); return acc }
func byId(_ id: String) -> AXUIElement? {
    tree().first { str($0.1, kAXIdentifierAttribute as String) == id }?.1
}
func title(_ e: AXUIElement) -> String { str(e, kAXTitleAttribute as String) ?? "" }
func value(_ e: AXUIElement) -> String { str(e, kAXValueAttribute as String) ?? "" }

// The first AX request activates AccessKit; the tree arrives on GPUI's next frame.
let t0 = Date()
var list: AXUIElement? = nil
while list == nil && Date().timeIntervalSince(t0) < 30 {
    list = byId("agent-list")
    if list == nil { Thread.sleep(forTimeInterval: 0.2) }
}
emit(["event": "tree_ready", "ms": Int(Date().timeIntervalSince(t0) * 1000), "found": list != nil])
for (d, e) in tree() {
    emit(["event": "ax_node", "depth": d, "role": str(e, kAXRoleAttribute as String) ?? "",
          "subrole": str(e, kAXSubroleAttribute as String) ?? "", "title": title(e), "value": value(e),
          "description": str(e, kAXDescriptionAttribute as String) ?? "",
          "id": str(e, kAXIdentifierAttribute as String) ?? ""])
}
for x in expected {
    guard let e = byId(x.id) else {
        check("element:\(x.id)", false, "missing", asIntended: x.asIntended)
        continue
    }
    let role = str(e, kAXRoleAttribute as String) ?? ""
    let subrole = str(e, kAXSubroleAttribute as String)
    let name = x.fromValue ? value(e) : title(e)
    let ok = role == x.role && (x.subrole == nil || subrole == x.subrole) && name == x.name
    check("element:\(x.id)", ok, "\(role)/\(subrole ?? "-") '\(name)'", asIntended: x.asIntended)
}

let typed = "merhaba ğüş"
if let f = byId("message") {
    AXUIElementSetAttributeValue(f, kAXValueAttribute as CFString, typed as CFString)
}
Thread.sleep(forTimeInterval: 0.6)
let v = byId("message").flatMap { str($0, kAXValueAttribute as String) }
check("field_echo", v == typed, "value=\(v ?? "nil")")

if let b = byId("send") { AXUIElementPerformAction(b, kAXPressAction as CFString) }
Thread.sleep(forTimeInterval: 0.6)
let status = byId("status").map(value) ?? ""
check("button_press", status == "Gönderildi: \(typed)", "status='\(status)'")

// Caret to line 3 column 5 (character offset 41), then ask for the caret's line and the
// caret label the app derives from the selection it receives.
if let ed = byId("editor") {
    var r = CFRange(location: 41, length: 0)
    let rv = AXValueCreate(.cfRange, &r)!
    AXUIElementSetAttributeValue(ed, kAXSelectedTextRangeAttribute as CFString, rv)
}
Thread.sleep(forTimeInterval: 0.6)
if let ed = byId("editor") {
    let line = (attr(ed, kAXInsertionPointLineNumberAttribute as String) as? Int) ?? -1
    var range: CFTypeRef?
    AXUIElementCopyParameterizedAttributeValue(ed, kAXRangeForLineParameterizedAttribute as CFString, line as CFNumber, &range)
    var text: CFTypeRef?
    if let range = range {
        AXUIElementCopyParameterizedAttributeValue(ed, kAXStringForRangeParameterizedAttribute as CFString, range, &text)
    }
    let t = (text as? String) ?? ""
    let caret = byId("caret").map(value) ?? ""
    check("editor_line", line == 2 && t.contains("println!") && caret.hasPrefix("Satır 3, sütun 5"),
          "line=\(line) text='\(t)' caret_label='\(caret)'")
} else {
    check("editor_line", false, "no editor")
}
finish()
