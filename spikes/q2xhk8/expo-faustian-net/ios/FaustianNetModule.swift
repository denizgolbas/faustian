import ExpoModulesCore

public class FaustianNetModule: Module {
  public func definition() -> ModuleDefinition {
    Name("FaustianNet")

    // Blocking Rust call; Expo runs AsyncFunction off the JS thread.
    AsyncFunction("probeDial") { (endpointId: String, secs: Double, relayOnly: Bool) -> String in
      FaustianNetCore.probeDial(endpointId, secs: secs, relayOnly: relayOnly)
    }
  }
}
