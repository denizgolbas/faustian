// Headless iOS-simulator harness: runs the same Swift wrapper the Expo module
// uses, via `xcrun simctl spawn`. Usage: harness <ENDPOINT_ID> [secs] [relay]
import Foundation

let args = CommandLine.arguments
guard args.count >= 2 else {
  print("{\"error\":\"usage: harness <endpoint-id> [secs] [relay]\"}")
  exit(2)
}
let secs = args.count >= 3 ? Double(args[2]) ?? 10 : 10
let relay = args.count >= 4 && args[3] == "relay"
print(FaustianNetCore.probeDial(args[1], secs: secs, relayOnly: relay))
