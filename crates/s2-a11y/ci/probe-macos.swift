// macOS CI only: read the probe window's tree from ANOTHER process through the AX API, the way
// VoiceOver does. That needs the Accessibility permission; the script never asks for it or
// changes it. If this process is not trusted it records that and exits 0 (nothing measured).
// usage: swift probe-macos.swift <binary> <out-dir>
import ApplicationServices
import Foundation

let exe = CommandLine.arguments[1]
let out = CommandLine.arguments[2]
try? FileManager.default.createDirectory(atPath: out, withIntermediateDirectories: true)
let logURL = URL(fileURLWithPath: out).appendingPathComponent("ax-external.jsonl")
FileManager.default.createFile(atPath: logURL.path, contents: nil)
let log = try! FileHandle(forWritingTo: logURL)
var failed = 0

func emit(_ d: [String: Any]) {
    let data = try! JSONSerialization.data(withJSONObject: d, options: [.sortedKeys])
    log.write(data)
    log.write("\n".data(using: .utf8)!)
}
func check(_ name: String, _ ok: Bool, _ detail: String) {
    if !ok { failed += 1 }
    emit(["event": "check", "os": "macos", "name": name, "ok": ok, "detail": detail])
    print("\(name.padding(toLength: 28, withPad: " ", startingAt: 0)) \(ok ? "ok" : "FAIL")  \(detail)")
}

let trusted = AXIsProcessTrusted()
emit(["event": "ax_trusted", "trusted": trusted])
print("AXIsProcessTrusted: \(trusted)")
if !trusted {
    print("not trusted: cross-process AX read not possible here; nothing measured")
    exit(0)
}

let p = Process()
p.executableURL = URL(fileURLWithPath: exe)
p.arguments = ["--exit-after-ms", "60000"]
p.standardOutput = FileHandle(forWritingAtPath: {
    let path = URL(fileURLWithPath: out).appendingPathComponent("ax-external-app.jsonl").path
    FileManager.default.createFile(atPath: path, contents: nil)
    return path
}())
try! p.run()
defer { p.terminate() }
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
func name(_ e: AXUIElement) -> String {
    for a in [kAXTitleAttribute, kAXDescriptionAttribute, kAXValueAttribute] {
        if let s = str(e, a as String), !s.isEmpty { return s }
    }
    return ""
}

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
          "name": name(e), "id": str(e, kAXIdentifierAttribute as String) ?? ""])
}
for (id, role) in [("agent-list", "AXList"), ("send", "AXButton"), ("message", "AXTextField"), ("editor", "AXTextArea")] {
    let e = byId(id)
    let r = e.flatMap { str($0, kAXRoleAttribute as String) } ?? "missing"
    let n = e.map(name) ?? ""
    check("role_and_name:\(id)", r == role && !n.isEmpty, "\(r) '\(n)'")
}
let items = (0..<3).compactMap { byId("agent-\($0)") }
check("list_items", items.count == 3, items.map(name).joined(separator: ", "))

let typed = "merhaba ğüş"
if let f = byId("message") {
    AXUIElementSetAttributeValue(f, kAXValueAttribute as CFString, typed as CFString)
}
Thread.sleep(forTimeInterval: 0.6)
let v = byId("message").flatMap { str($0, kAXValueAttribute as String) }
check("field_echo", v == typed, "value=\(v ?? "nil")")

if let b = byId("send") { AXUIElementPerformAction(b, kAXPressAction as CFString) }
Thread.sleep(forTimeInterval: 0.6)
let status = byId("status").map(name) ?? ""
check("button_press", status == "Gönderildi: \(typed)", "status='\(status)'")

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
    let caret = byId("caret").map(name) ?? ""
    check("editor_line", line == 2 && t.contains("println!"), "line=\(line) text='\(t)' caret_label='\(caret)'")
} else {
    check("editor_line", false, "no editor")
}
print("failed checks: \(failed)")
exit(failed > 0 ? 1 : 0)
