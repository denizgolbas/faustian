package expo.modules.faustiannet

import expo.modules.kotlin.modules.Module
import expo.modules.kotlin.modules.ModuleDefinition

class FaustianNetModule : Module() {
  companion object {
    init {
      // libfaustian_net.so, built by ../build-native.sh android
      System.loadLibrary("faustian_net")
    }

    @JvmStatic
    external fun nativeProbeDial(endpointId: String, secs: Double, relayOnly: Boolean): String
  }

  override fun definition() = ModuleDefinition {
    Name("FaustianNet")

    AsyncFunction("probeDial") { endpointId: String, secs: Double, relayOnly: Boolean ->
      nativeProbeDial(endpointId, secs, relayOnly)
    }
  }
}
