import FaustianNetFFI

/// Thin Swift wrapper over the Rust C ABI. No Expo dependency, so the same
/// file is compiled into the headless simulator harness.
enum FaustianNetCore {
  static func probeDial(_ endpointId: String, secs: Double, relayOnly: Bool) -> String {
    guard let p = endpointId.withCString({ fnet_probe_dial($0, secs, relayOnly) }) else {
      return "{\"error\":\"null result\"}"
    }
    defer { fnet_string_free(p) }
    return String(cString: p)
  }
}
