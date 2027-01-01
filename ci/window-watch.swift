// ci/window-watch.swift: runs a command (the test suite) and counts, while it runs, what would
// come in front of a person at this Mac (orm6oj; plan/16-sahip-istekleri-beta22-tr.md: "test
// uygulamaları sahibin önüne asla çıkmaz"):
//
//   * windows: every window of the normal layer that comes on screen and was not on screen
//     when the command started, whoever owns it (a test's app, a web view's, Simulator.app);
//   * focus: every change of the frontmost application (NSWorkspace's activation note, and a
//     look at the frontmost one at each poll, in case a note is missed);
//   * Simulator.app: each one that starts while the command runs (simulator tests go through
//     `xcrun simctl` only, which needs no Simulator.app); one already running at the start is
//     named, not counted.
//
// Usage: swift ci/window-watch.swift [--report FILE] -- COMMAND [ARGS...]
//        swift ci/window-watch.swift --self-test
//
// --self-test: the counter is seen to count. It opens a window of its own and brings itself to
// the front (no other app, so no permission is asked), and passes once both are counted (in
// 20 s at most); it fails otherwise.
//
// It exits with the command's status if that is not 0; otherwise 1 if anything was counted,
// else 0. It writes each thing counted as a line as it comes (`window-watch: ...`), a summary at
// the end, and with --report a JSON file of all of it. Windows are looked at every 20 ms: one
// that is on screen for less than that may be missed; the activation notes miss none.
//
// What it reads needs no permission: a window's owner, process, layer and bounds (not its
// title, which needs screen recording) and the running applications.

import AppKit
import CoreGraphics
import Foundation

struct Seen {
    let kind: String
    let atMs: Int
    let owner: String
    let pid: Int32
    let detail: String
}

@MainActor
final class Watch {
    static let simulator = "com.apple.iphonesimulator"

    let start = Date()
    let child = Process()
    let reportPath: String?
    var seen: [Seen] = []
    var before = Set<Int>()
    var counted = Set<Int>()
    var front: Int32?
    var simulatorsBefore = Set<Int32>()
    var simulatorsCounted = Set<Int32>()

    init(command: [String], reportPath: String?) {
        self.reportPath = reportPath
        child.executableURL = URL(fileURLWithPath: "/usr/bin/env")
        child.arguments = command
    }

    func ms() -> Int { Int(Date().timeIntervalSince(start) * 1000) }

    func note(_ kind: String, _ owner: String, _ pid: Int32, _ detail: String) {
        let s = Seen(kind: kind, atMs: ms(), owner: owner, pid: pid, detail: detail)
        seen.append(s)
        print("window-watch: \(kind) at \(s.atMs) ms: \(owner) (pid \(pid)) \(detail)")
        fflush(stdout)
    }

    /// The normal layer's windows on screen now: id to (owner, pid, bounds).
    func onScreen() -> [Int: (String, Int32, String)] {
        var out: [Int: (String, Int32, String)] = [:]
        let opts: CGWindowListOption = [.optionOnScreenOnly, .excludeDesktopElements]
        guard let list = CGWindowListCopyWindowInfo(opts, kCGNullWindowID) as? [[String: Any]] else {
            return out
        }
        for w in list {
            guard (w[kCGWindowLayer as String] as? Int) == 0,
                let id = w[kCGWindowNumber as String] as? Int
            else { continue }
            let owner = w[kCGWindowOwnerName as String] as? String ?? "?"
            let pid = (w[kCGWindowOwnerPID as String] as? Int).map { Int32($0) } ?? -1
            var bounds = ""
            if let b = w[kCGWindowBounds as String] as? [String: Any] {
                bounds = "x \(b["X"] ?? "?") y \(b["Y"] ?? "?") w \(b["Width"] ?? "?") h \(b["Height"] ?? "?")"
            }
            out[id] = (owner, pid, bounds)
        }
        return out
    }

    func simulators() -> Set<Int32> {
        Set(
            NSWorkspace.shared.runningApplications
                .filter { $0.bundleIdentifier == Watch.simulator }
                .map { $0.processIdentifier })
    }

    func activated(_ app: NSRunningApplication?) {
        let pid = app?.processIdentifier ?? -1
        guard pid != front else { return }
        front = pid
        note("focus", app?.localizedName ?? "?", pid, "came to the front (\(app?.bundleIdentifier ?? "no bundle"))")
    }

    func look() {
        for (id, (owner, pid, bounds)) in onScreen() where !before.contains(id) && !counted.contains(id) {
            counted.insert(id)
            note("window", owner, pid, "window \(id) on screen, \(bounds)")
        }
        if let now = NSWorkspace.shared.frontmostApplication, now.processIdentifier != front {
            front = now.processIdentifier
            note("focus", now.localizedName ?? "?", now.processIdentifier, "is the front (seen by a look, no note came)")
        }
        for pid in simulators().subtracting(simulatorsBefore).subtracting(simulatorsCounted) {
            simulatorsCounted.insert(pid)
            note("simulator", "Simulator", pid, "Simulator.app started")
        }
    }

    func ended() -> Never {
        look()
        let count = { (kind: String) in self.seen.filter { $0.kind == kind }.count }
        let status = child.terminationStatus
        print(
            "window-watch: the command ended with \(status) after \(ms()) ms; windows opened "
                + "\(count("window")), focus changes \(count("focus")), Simulator.app started \(count("simulator"))")
        if let path = reportPath {
            let report: [String: Any] = [
                "status": Int(status), "ms": ms(), "windows": count("window"), "focus": count("focus"),
                "simulator": count("simulator"),
                "seen": seen.map {
                    ["kind": $0.kind, "at_ms": $0.atMs, "owner": $0.owner, "pid": Int($0.pid), "detail": $0.detail]
                },
            ]
            if let data = try? JSONSerialization.data(withJSONObject: report, options: [.prettyPrinted, .sortedKeys]) {
                FileManager.default.createFile(atPath: path, contents: data)
            }
        }
        if status != 0 { exit(status) }
        exit(seen.isEmpty ? 0 : 1)
    }

    func run() {
        before = Set(onScreen().keys)
        front = NSWorkspace.shared.frontmostApplication?.processIdentifier
        simulatorsBefore = simulators()
        print(
            "window-watch: \(before.count) windows on screen at the start; the front: "
                + "\(NSWorkspace.shared.frontmostApplication?.localizedName ?? "none")"
                + (simulatorsBefore.isEmpty ? "" : "; Simulator.app already running (pid \(simulatorsBefore.sorted()))"))
        NSWorkspace.shared.notificationCenter.addObserver(
            forName: NSWorkspace.didActivateApplicationNotification, object: nil, queue: .main
        ) { [unowned self] n in
            let app = n.userInfo?[NSWorkspace.applicationUserInfoKey] as? NSRunningApplication
            MainActor.assumeIsolated { self.activated(app) }
        }
        child.terminationHandler = { [unowned self] _ in
            DispatchQueue.main.async { MainActor.assumeIsolated { () -> Void in self.ended() } }
        }
        do {
            try child.run()
        } catch {
            FileHandle.standardError.write("window-watch: \(child.arguments?.first ?? "?"): \(error)\n".data(using: .utf8)!)
            exit(2)
        }
        Timer.scheduledTimer(withTimeInterval: 0.02, repeats: true) { [unowned self] _ in
            MainActor.assumeIsolated { self.look() }
        }
    }
}

/// `--self-test`: a window of this process's own, on screen and in front, must be counted.
@MainActor
func selfTest() -> Never {
    let watch = Watch(command: ["true"], reportPath: nil)
    watch.before = Set(watch.onScreen().keys)
    watch.front = NSWorkspace.shared.frontmostApplication?.processIdentifier
    watch.simulatorsBefore = watch.simulators()
    let app = NSApplication.shared
    app.setActivationPolicy(.regular)
    let window = NSWindow(
        contentRect: NSRect(x: 200, y: 200, width: 320, height: 200),
        styleMask: [.titled, .closable], backing: .buffered, defer: false)
    window.title = "window-watch self-test"
    window.makeKeyAndOrderFront(nil)
    app.activate(ignoringOtherApps: true)
    let deadline = Date().addingTimeInterval(20)
    Timer.scheduledTimer(withTimeInterval: 0.02, repeats: true) { _ in
        MainActor.assumeIsolated {
            watch.look()
            let windows = watch.seen.filter { $0.kind == "window" && $0.pid == getpid() }.count
            let focus = watch.seen.filter { $0.kind == "focus" && $0.pid == getpid() }.count
            if windows >= 1 && focus >= 1 {
                print("window-watch: self-test: its own window and its coming to the front were counted")
                exit(0)
            }
            if Date() > deadline {
                print("window-watch: self-test FAILED in 20 s: windows \(windows), focus \(focus) of its own")
                exit(1)
            }
        }
    }
    withExtendedLifetime(window) { app.run() }
    exit(1)
}

var args = Array(CommandLine.arguments.dropFirst())
if args == ["--self-test"] {
    MainActor.assumeIsolated { selfTest() }
}
var reportPath: String? = nil
if args.first == "--report", args.count >= 2 {
    reportPath = args[1]
    args.removeFirst(2)
}
guard args.first == "--", args.count >= 2 else {
    FileHandle.standardError.write(
        "usage: swift ci/window-watch.swift [--report FILE] -- COMMAND [ARGS...]\n".data(using: .utf8)!)
    exit(2)
}
let command = Array(args.dropFirst())
let path = reportPath
MainActor.assumeIsolated {
    let watch = Watch(command: command, reportPath: path)
    watch.run()
    withExtendedLifetime(watch) { RunLoop.main.run() }
}
