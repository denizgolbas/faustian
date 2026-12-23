# Plan: running simulators and emulators from Faustian

Status: phase 1 (iOS in the editor) is built, and Link operations for it exist behind a `devices` grant that no client has yet. Phase 3 (Android) is built in a basic form: AVDs, boot, install and launch, input and screenshots through adb; the live view uses screenshots, as the emulator's gRPC stream is not built yet, and it has not been tried on a running emulator. Phase 2 (the agents' MCP tools, leases) waits for the MCP server.

## Goal

Faustian can already watch and touch a booted iOS simulator in the preview beside the chat. This plan makes it *run* them: boot a device, build the project, install and launch the app, and look at what happens. The same operations are offered in four places:

- in the editor, with one click ("Run on iPhone 17");
- to the agents in Faustian's chats, through the `faustian` MCP server, so an agent can test its own change end to end: build, launch, look at the screen, tap, read the logs, fix;
- on the phone, through phone access: watch a device's screen live, tap it, start a run;
- from the `faustian` command and, later, by voice.

What it covers:

- **iOS simulators** (`simctl`): manage devices and runtimes; build and run Xcode projects and Expo / React Native apps; deep links, push notifications, location, appearance, status bar, privacy grants; screenshots, video, app logs.
- **Android emulators** (AVDs): start them, install, launch, show and touch the screen in the preview, logcat; Gradle and Expo for Android.
- **Run configurations** per project, found from the project and saved by name.
- **Resource care:** idle devices are shut down, and booting stays within a memory budget.
- **Physical devices** (`devicectl`, `adb` over USB or Wi-Fi), in a later phase.

Not in scope:
- EAS cloud builds, store uploads, signing management;
- UI test frameworks (XCUITest, Detox, Maestro); an agent drives the app with taps and the accessibility tree instead;
- watchOS, tvOS and visionOS simulators (the code should not rule them out);
- Windows.

## What exists to build on

- **`extension/simulators.js`.** The booted simulators (`simctl list devices booted -j`), a screenshot (`simctl io <udid> screenshot --type=jpeg`, written to two files in turn so the panel never reads a half-written one), and, when idb answers, `tap`, `swipe`, `type`, `key` and `home` through `idb ui`. Touches are given as fractions of the screen and turned into points with `idb describe`.
- **The preview panel** (`extension/preview.js`, `extension/media/previewview.js`). Booted simulators are cards in the strip after the chat's files. A picked one streams: a new screenshot is taken as soon as the page says it has drawn the last one (`frameShown`), only while the panel is visible. The page sends `simTap`, `simSwipe`, `simText`, `simKey`, `simHome` and `simSave`. The list of booted devices is checked every 5 seconds while the panel is in sight.
- **`faustian.showSimulator`** (`extension.js`, `package.json`): picks a booted simulator and shows it beside the chat in front. Nothing in Faustian boots, builds or launches today.
- **The hub** (`extension/remote/hub.js`, merged). One process per computer on the editor's own Node, with the owner-only socket `~/.faustian/remote/hub.sock`. Windows register their chats; phones reach it over an end-to-end encrypted WebSocket; each phone message is rate-limited and logged.
- **Faustian Link** (planned in `docs/plans/faustian-cli.md` and `docs/plans/faustian-mcp.md`, branches `plan/faustian-cli` and `plan/faustian-mcp`). The hub core runs whenever a window is open; connections say their role (`window`, `client`); one table of operations (`link/ops.js`) is the source of the MCP tools, the CLI commands and, later, voice intents; the hub and the windows enforce the rules, Link only describes them. This plan adds device and run operations to that table and depends on Link's phase 0.

## What this Mac has

Checked read-only, to size the plan:

- **Xcode 26.6** with one runtime, iOS 26.5, and 14 devices (iPhones and iPads); one was booted. Several are copies of a base device named per task, which is the pattern Faustian should support: a device per line of work. `~/Library/Developer/CoreSimulator/Devices` takes 13 GB.
- **idb** and **idb_companion** in `~/.local/bin`. `idb video-stream` offers `mjpeg`, `h264` and `minicap` with `--fps`, `--scale-factor` and `--compression-quality`.
- **The Android SDK** in `~/Library/Android/sdk`: platform-tools (adb 37), emulator 36.6, build tools 35 to 37, platforms 36 and 37, one system image (Android 36, Google APIs, arm64). Five AVDs, all Pixel 7 with 2 GB of RAM. **`adb` and `emulator` are not on the `PATH` and `ANDROID_HOME` is not set**, so Faustian must find the SDK itself. JDK 17 is installed; Android Studio is not.
- `eas`, `pod` and `npx` are installed, each from a different manager (Bun, mise, `/usr/local`). `scrcpy`, `ffmpeg`, `xcbeautify` and `watchman` are not.
- Apple M5, 10 cores, 32 GB of memory.

What follows from it:
- the hub cannot rely on the GUI app's `PATH`: jobs run with the user's login-shell environment, read once, plus the SDK's folders;
- an Android emulator needs a screen source that does not depend on extra installs;
- per-task devices are normal here, so a chat getting its own copy of a device is a natural model.

## Architecture

### Devices live in the hub

Devices are per computer, not per window: two windows, the phone and an agent may all want the same simulator. So the hub core owns them, in a **device service** loaded by the hub:

```
 editor window ─┐                      ┌─ ios.js      (simctl, idb)
 phone ─────────┼─ hub ── devices/ ────┼─ android.js  (adb, emulator, emulator gRPC)
 MCP server ────┤   (Link ops)         ├─ runs.js     (build → install → launch jobs, Metro)
 faustian CLI ──┘                      ├─ screens.js  (one frame source per device, many viewers)
                                       ├─ leases.js   (who is using which device)
                                       └─ budget.js   (memory budget, idle shutdown)
```

- **Code shape.** `extension/devices/`, with no `vscode` dependency and no npm dependencies, like Link: `ios.js` (grown out of `simulators.js`, which it replaces), `android.js`, `emulator-grpc.js`, `projects.js` (finding run configurations), `runs.js`, `screens.js`, `leases.js`, `budget.js`, `env.js` (tools and environment).
- **One owner.** Every boot, shutdown, build and stream goes through the hub, so two windows never boot the same device twice, and a run started from the phone shows in the editor.
- **Survives reloads.** Builds, Metro and recordings are the hub's child processes, so reloading a window does not kill them.
- **The window's part.** UI only: the preview cards and controls, the *Run* button, the run log tab, and the confirmations. The preview stops taking screenshots itself and subscribes to the hub's frames.
- **Finding the tools** (`env.js`):
  - `xcrun` and `xcodebuild` from `xcode-select -p`;
  - `idb` on the `PATH` of the login shell, then `~/.local/bin` and Homebrew's folders;
  - the Android SDK from `ANDROID_HOME`, `ANDROID_SDK_ROOT`, `~/Library/Android/sdk` (macOS) and `~/Android/Sdk` (Linux); `adb` and `emulator` are run by full path;
  - `JAVA_HOME` from `/usr/libexec/java_home -v 17` when unset.

  *Faustian: Device Tools* shows what was found, with a short install note for what is missing (idb, a system image). Faustian installs none of it: idb needs Homebrew and pip, and SDK parts have licences to accept.

### Link operations

Added to `link/ops.js`. Names follow Link's style; the MCP tools and CLI commands are mappings onto them.

| Operation | Arguments | Confirmation |
| --- | --- | --- |
| `devices.list` | platform, state | |
| `runtimes.list` | platform | |
| `device.boot` | device | over the budget |
| `device.shutdown` | device | when someone else holds it |
| `device.create` | name, device type, runtime (or a base device to clone) | |
| `device.erase` | device | **always** |
| `device.delete` | device | **always**, except Faustian's own clones |
| `device.screenshot` | device, max size | |
| `device.ui` | device | (the accessibility tree) |
| `device.input` | device, tap / swipe / text / key / button | |
| `device.openUrl` | device, url | |
| `device.push` | device, bundle, payload | |
| `device.location` | device, `set` lat,lon / `route` points / `clear` | |
| `device.appearance` | device, light / dark | |
| `device.statusBar` | device, overrides or `clear` | |
| `device.privacy` | device, bundle, service, grant / revoke | `reset` asks |
| `device.record` | device, start / stop | |
| `screen.watch` | device, fps, max width | |
| `runs.configs` | folder | |
| `run.start` | configuration (or project, target, device) | over the budget |
| `run.status` | run | |
| `run.stop` | run | |
| `run.reload` | run | |
| `app.logs` | run or device and app, since, filter, max lines | |
| `app.install` / `app.launch` / `app.terminate` / `app.uninstall` | device, path or bundle id | |

- `device` takes a UDID or AVD name, or a name with an optional runtime ("iPhone 17", "iPhone 17 / iOS 26.5"). Two matches is an error listing both, as Link does for chats.
- Every operation answers with the device's state, so a caller never has to list again to see what it did.

## iOS simulators

### Managing devices

- **List:** `simctl list devices -j` and `simctl list runtimes -j`, merged into one list: name, UDID, device type, runtime, state, whether Faustian made it, who holds it (below), memory in use while booted.
- **Boot:** `simctl boot <udid>`, then `simctl bootstatus <udid> -b` to wait until it is usable. The Simulator app is not opened: the screen is shown in the preview. *Open In Simulator* (today's `front()`) remains for those who want the window.
- **Shut down:** `simctl shutdown <udid>`.
- **Create:** `simctl create <name> <device type> <runtime>`, or `simctl clone <udid> <name>` from a shut-down base device, which keeps its installed apps and settings. Faustian's devices are named `<base> (Faustian · <label>)` and recorded in `~/.faustian/devices/state.json`, so they can be told apart and cleaned up.
- **Erase:** `simctl erase <udid>`, only after the user confirms (see *Agents*).
- **Runtimes:** listed, with a note when a project's deployment target needs one that is not installed. Downloading a runtime (`xcodebuild -downloadPlatform iOS`) is offered as a command the user runs, never started by an agent: it is several gigabytes.

### Build and run

A run is a job in the hub with steps, a log and a state (`building`, `installing`, `launching`, `running`, `stopped`, `failed`). Each kind of project has its own steps.

- **Xcode project or workspace.**
  1. `xcodebuild -list -json` gives the schemes; the configuration remembers one.
  2. `xcodebuild -workspace|-project … -scheme <s> -configuration Debug -destination 'platform=iOS Simulator,id=<udid>' -derivedDataPath <dd> build`.
     - `<dd>` is `~/.faustian/devices/derived/<hash of folder>`: per worktree, so two worktrees of one project never share or lock one build folder; and outside the project, so git and the file tree stay clean.
     - Output is kept in the run's log. Errors (`error:` lines with file and line) are pulled out for the run card and for agents.
  3. The `.app` is found under `Build/Products/Debug-iphonesimulator/`; its bundle id comes from its `Info.plist` (`plutil -extract CFBundleIdentifier raw`).
  4. `simctl install <udid> <app>`, then `simctl launch --terminate-running-process <udid> <bundle>`.
- **Expo, with a development build** (`expo-dev-client` in `package.json`, or an `ios/` folder):
  - **Metro is its own job**, one per project folder, shared by the iOS and Android runs of that folder: `npx expo start --dev-client --port <p>` with `CI=1`, so it does not wait for keys. `<p>` is 8081 when free; otherwise the next free port, kept per folder, so two worktrees can run side by side.
  - **The native part:** `npx expo run:ios --device <udid> --port <p> --no-bundler`. It runs prebuild and `pod install` when needed, builds, installs and launches.
  - **Rebuild only when native code changed.** Faustian keeps the project's fingerprint (`npx @expo/fingerprint`) from the last native build per device. When it has not changed, a run just launches the installed app and points it at Metro (`simctl openurl <udid> <scheme>://expo-development-client/?url=http://127.0.0.1:<p>`). A JavaScript change is then a reload, not a build. This is what makes an agent's edit, run, look loop fast.
- **Expo Go** (an Expo project without a development build): Metro as above, without `--dev-client`, then `simctl openurl <udid> exp://127.0.0.1:<p>`. When Expo Go is not installed on the device, Faustian installs it from Expo CLI's own cache (`~/.expo/ios-simulator-app-cache`) with `simctl install`, or asks Expo CLI to fetch it first. Which way works without Expo CLI's interactive device picker is to be checked in phase 1.
- **React Native without Expo:** Metro with `npx react-native start --port <p>`, the native part through the Xcode steps above (the workspace in `ios/`), with `RCT_METRO_PORT=<p>`.
- **Reload:** `run.reload` asks Metro to reload the app (Metro's `/reload` endpoint or its message socket, to be checked with Expo's current Metro); for native apps it relaunches.
- **Stop:** terminates the app (`simctl terminate`) and the run's processes. Metro keeps running while any run of its folder does, and stops 10 minutes after the last.

### On the device

All through `simctl`:

| Action | Command |
| --- | --- |
| Install, launch, terminate, uninstall | `simctl install`, `launch --terminate-running-process`, `terminate`, `uninstall` |
| Deep link | `simctl openurl <udid> <url>`; the run configuration knows the app's scheme (from `Info.plist` or `app.json` `scheme`) so "open `/orders/12`" works |
| Push notification | `simctl push <udid> <bundle> -` with the JSON payload on standard input; payloads can be saved with the configuration |
| Location | `simctl location <udid> set <lat>,<lon>`, `start --speed=<m/s> <points…>` for a route, `clear` |
| Appearance | `simctl ui <udid> appearance light|dark`; also `increase_contrast` and `content_size` |
| Status bar | `simctl status_bar <udid> override --time 9:41 --batteryLevel 100 --cellularBars 4 …`, `clear`; a "clean status bar" button for screenshots |
| Privacy | `simctl privacy <udid> grant|revoke <service> <bundle>` (photos, location, contacts, microphone…); `reset` asks first |
| Pasteboard | `simctl pbcopy` / `pbpaste`, so text pasted in the preview reaches the device |
| Media | `simctl addmedia <udid> <file>`: dropping an image on the device's screen in the preview adds it to Photos |

The preview's device toolbar gets a small menu with the frequent ones (appearance, clean status bar, open link, location), next to Home and Save.

### Capture

- **Screenshots:** `simctl io <udid> screenshot`; saved next to the project or in Downloads, as today, and shown in the chat's preview strip.
- **Video:** `simctl io <udid> recordVideo --codec=h264 --force <file>`, started when stderr says "Recording started", stopped with `SIGINT` so the file is finished properly. Files go to `~/.faustian/devices/recordings/`. Recordings over 10 minutes stop by themselves.
- **App logs:** `simctl spawn <udid> log stream --style ndjson --level debug --predicate '<p>'`, where `<p>` matches the app's process (`process == "<executable>"`) and, when set, its subsystem. For React Native and Expo, JavaScript `console` output comes from Metro's output, so `app.logs` merges both, each line marked with its source. Logs are kept in a ring of the last 5,000 lines per run, and in the run's log file.

### The screen, faster

Today's stream takes one screenshot per frame, a few frames a second. With idb present, `screens.js` uses `idb video-stream --format mjpeg --fps <n> --scale-factor <s> --compression-quality 0.6` instead: one long-running process whose output is cut into JPEG frames at their start and end markers.

- One frame source per device, shared by every viewer (editor windows, phones, an agent's screenshot), started on the first viewer and stopped 5 seconds after the last.
- Each viewer gets the newest frame when it is ready for one (the `frameShown` handshake, kept), so a slow viewer gets fewer frames, never a backlog.
- Frames that are byte-for-byte equal to the last are not sent.
- The screenshot path stays as the fallback without idb.
- Target: 15 frames a second in the editor, with less CPU than today's screenshot loop. Phase 1 measures both, and keeps screenshots if the stream does not win.
- H.264 is left out for now: the editor's Electron may not decode it (VS Code's build ships without proprietary codecs), and JPEG frames work in the editor and on phones alike.

## Android emulators

### Finding and starting

- **AVDs:** `emulator -list-avds`, and each AVD's `config.ini` for its device, RAM and system image.
- **Running devices:** `adb devices -l`; an emulator's serial (`emulator-5554`) is matched to its AVD with `adb -s <serial> emu avd name`.
- **Start:** `emulator -avd <name> -no-window -no-boot-anim -grpc <port> -grpc-use-token`, then `adb -s <serial> wait-for-device` and a wait for `sys.boot_completed`. With `-no-window`, the screen is shown in the preview only. *Open In Emulator Window* starts it with a window instead.
- **Stop:** `adb -s <serial> emu kill`.
- **Create** from a system image (`avdmanager create avd`), named like iOS clones; **wipe** (`-wipe-data`) asks, as erase does.

### The screen in the preview

Options, from fastest to most general:

| Source | Frames | Needs | Touch |
| --- | --- | --- | --- |
| **Emulator gRPC** `streamScreenshot` | 15–30 a second, any width | an emulator started by Faustian with `-grpc` (its token is in the emulator's discovery file) | `sendTouch`, `sendKey`: no process per touch |
| `adb exec-out screenrecord --output-format=h264 -` | 30+ | an H.264 decoder in the page; restarts every 3 minutes | `adb shell input` |
| **scrcpy's server** pushed with adb | 30–60 | the server jar (downloaded and checked like `cloudflared`), an H.264 decoder | its own control socket |
| `adb exec-out screencap -p` | 1–3 | nothing | `adb shell input tap` (a few hundred milliseconds each) |

- **Decided for emulators: gRPC.** It is what Android Studio's embedded emulator uses, needs nothing installed, and gives frames and input on one connection. Node has HTTP/2 built in; the few protobuf messages needed (`ImageFormat`, `Image`, `TouchEvent`, `KeyboardEvent`) are encoded by hand, as the WebSocket and ACP code already are. Frames are asked for at the viewer's width and encoded to JPEG for viewers.
  - Encoding needs an image encoder, which Node lacks. Either the emulator sends PNG (it can), passed through as is, or the frame is encoded in the page from RGB. Phase 3 measures PNG size against the phone's bandwidth.
- An emulator started outside Faustian (no gRPC token) falls back to `screencap`, and the card says so.
- scrcpy's server is the plan for physical Android devices (phase 5), once an H.264 decoder in the page is confirmed.

### Build and run

- **Gradle:** `./gradlew :app:installDebug` with `ANDROID_SERIAL=<serial>`; the application id from `applicationId` in `android/app/build.gradle(.kts)`; launch with `adb shell am start -n <id>/<activity>`, the activity found with `cmd package resolve-activity --brief <id>`.
- **Expo:** the same Metro job as iOS; the native part `npx expo run:android --device <avd> --port <p> --no-bundler`, with the same fingerprint check; without a rebuild, `adb reverse tcp:<p> tcp:<p>` and a deep link to the development client.
- **Expo Go:** `adb shell am start -a android.intent.action.VIEW -d exp://127.0.0.1:<p>` after `adb reverse`.
- **On the device:** `adb install -r`, `am start`, `am force-stop`, `pm uninstall`; deep links with `am start -a VIEW -d <url>`; dark mode with `cmd uimode night yes|no`; location with `adb emu geo fix <lon> <lat>`; permissions with `pm grant|revoke`; screenshots with `screencap` or gRPC; video with `screenrecord` (3 minutes at most per file, chained).
- **Logs:** `adb logcat -v threadtime --pid=<pid>` (the pid from `pidof`, followed across restarts), plus the `ReactNativeJS` tag, plus Metro.
- **Environment:** `ANDROID_HOME`, `JAVA_HOME` and the SDK's tool folders are set for every Android job, so Gradle and Expo work although this Mac has none of them on its `PATH`.

## Devices in the preview, never in windows of their own

Built (`faustian.devices.inPreview`, on by default). Devices run headless and show only in the preview beside the chat whose command wanted them; the preview opens beside that chat, without taking the focus, when it is closed. What brought up windows, and what happens now:

| What | Window it opened | Now |
| --- | --- | --- |
| Faustian's own boot (`simctl boot`) | none, unless Simulator.app was already running: then it opens a window for every device booted | the window watch hides Simulator.app |
| Faustian's Run, Expo (`expo run:ios`) | Expo runs `osascript` ("is Simulator running?"), `open -a Simulator --args -CurrentDeviceUDID`, then `tell application "Simulator" to activate` | the shims answer and swallow these (the run's card already shows the device) |
| Faustian's Run, Xcode and React Native (`xcodebuild`, `simctl install/launch`) | none of their own | nothing to do |
| An agent's `npx expo start --ios` / `expo run:ios` | as Faustian's Expo run | the shims; the device shows in that chat's preview |
| An agent's `npx react-native run-ios` | `open <Xcode>/Applications/Simulator.app --args -CurrentDeviceUDID` | the `open` shim |
| An agent's `open -a Simulator`, `xcrun simctl boot` | Simulator.app; the boot none (but see the first row) | the `open` and `xcrun` shims |
| An agent's `npx expo start --android` / `run:android`, `emulator -avd X` | the emulator's own window | the `emulator` shim adds `-no-window` when the tools find it on the PATH; with `ANDROID_HOME` set they run the SDK's own, and the window watch hides that window |

- **The shims** (`devices/shims.js`): `open`, `osascript`, `xcrun` and `emulator` in `~/.faustian/devices/shims`, first on the PATH of the agents' sessions (`core/agents.js`), Faustian's terminals (the extension's environment collection, with `FAUSTIAN_TERMINAL=1`) and Faustian's runs (`devices/jobs.js`, quiet: no second card). Everything else goes to the real tool unchanged. They ask the hub with `device.surface` (`devices/surface.js`, a Link call with the chat's token and `FAUSTIAN_CHAT`); the hub waits until the device runs, then tells the windows to show it beside that chat (a terminal's command: the focused window's chat in front). A command without a device right after one with it, in the same chat, means that device (Expo boots, then activates Simulator). Turned off, the shims stay on running sessions' PATH but pass everything on (a `.off` marker). Linux gets `emulator` only; Windows none.
- **The window watch** (`devices/windows.js`, macOS): what the shims cannot catch (a login shell's `path_helper` puts `/usr/bin` first; `ANDROID_HOME`; a Simulator.app already running). Every 2 seconds, and at once around boots: Simulator.app is hidden unless the user asked for it with **Bring Simulator To Front** (until it quits); an emulator with a window started from a chat, a Faustian terminal or a run (its environment says so) is hidden and shown in that chat's preview. Hiding is `NSRunningApplication.hide`, which needs no permission. Simulator.app is never quit: whether quitting shuts the devices down depends on a setting of Simulator's own (`DetachOnAppQuit`, unset here: Simulator 26 then asks "Do you want to shutdown the simulated device?"), and it was not tried while other agents' devices ran. Hiding leaves every device running.

## Physical devices (later)

- **iOS:** `xcrun devicectl list devices --json-output`, `device install app`, `device process launch`; builds with `-destination 'platform=iOS,id=<udid>' -allowProvisioningUpdates` and the project's own team. No live screen: Apple offers no mirroring tool for it. Screenshots only where `devicectl` gives them; otherwise the card shows the run's log.
- **Android:** USB through `adb`; Wi-Fi through wireless debugging (`adb pair` with the code shown on the phone, `adb mdns services` to find it, then `adb connect`). Screen and input through scrcpy's server.
- Physical devices are never erased or wiped by Faustian, whatever the confirmation.

## Run configurations

### Found from the project

`projects.js` looks at a folder and its first two levels:

| Found | Configuration |
| --- | --- |
| `*.xcworkspace` / `*.xcodeproj` (not inside `Pods/` or `node_modules/`) | Xcode, one per scheme that builds an app |
| `app.json` / `app.config.js|ts` with `expo`, or `expo` in `package.json` | Expo iOS and Expo Android; development build when `expo-dev-client` is a dependency, Expo Go otherwise |
| `react-native` without `expo` | React Native iOS (`ios/*.xcworkspace`) and Android (`android/`) |
| `android/app/build.gradle(.kts)` or `settings.gradle(.kts)` with an application module | Gradle |

The device of a found configuration is the last one used for that folder, else the newest iPhone (or the first AVD) with a runtime the project supports.

### Saved

- A configuration is saved when it is edited or run for the first time with a choice, in **`.faustian/runs.json`** in the project folder:

  ```json
  {
    "v": 1,
    "runs": [
      { "name": "Run on iPhone 17", "kind": "expo", "platform": "ios", "device": "iPhone 17", "runtime": "iOS 26.5",
        "build": "dev-client", "scheme": "myapp", "env": { "API_URL": "http://127.0.0.1:8000" },
        "launchUrl": "/orders", "push": { "order": "push/order.json" } }
    ]
  }
  ```

- Devices are named, not given by UDID: UDIDs differ between computers, names travel with the repository. A name with no match offers to create the device.
- Only `.faustian/attachments/` is git-ignored today (by a `.gitignore` inside it), so `runs.json` can be committed and shared with the team, or ignored by the user (an open question).
- Personal choices (the last device per folder, the Metro port) stay in `~/.faustian/devices/state.json`.

### Running one

- **Status bar:** `▶ Run on iPhone 17` for the folder of the chat in front; clicking runs it, the arrow beside it picks another configuration or device. While a run is going it shows its step ("Building 2:14") and turns into Stop.
- **Command palette:** *Faustian: Run…*, *Faustian: Stop Run*, *Faustian: Reload App*, *Faustian: Devices*, *Faustian: Edit Run Configurations*.
- **Preview:** a run is a card in the strip of the chat that started it (or of the chat in front, for the user's runs): its step, its errors, and Open Log, Reload, Stop. When the app launches, the card switches to the device's live screen.
- **Log:** a read-only editor tab per run, following the log file; build errors are links to their file and line.
- **Phone:** the folder's configurations are listed under the chat; a tap runs one.

## Agents

Agents reach all of this through the `faustian` MCP server (`docs/plans/faustian-mcp.md`), with these tools built from the Link operations:

| Tool | What it does |
| --- | --- |
| `device_list` | devices with state, holder and the runs on them |
| `device_boot` / `device_shutdown` | as named; boot waits until the device is usable |
| `run_app` | runs a configuration by name, or the found one for the chat's folder; waits for `running` or `failed` (at most 45 seconds, then `pending` with the run id, as `send_message` does) and returns the errors on failure |
| `run_status` / `run_stop` / `reload_app` | as named |
| `screenshot` | the screen as an MCP image (at most 1,000 pixels on the long side), and the file's path, so it also shows in the chat's preview |
| `ui_tree` | the accessibility elements on screen with label, role, value and frame: `idb ui describe-all` on iOS, `uiautomator dump` on Android |
| `tap` | by element label (from `ui_tree`) or by point; `swipe`, `type_text`, `press_key`, `press_home` |
| `open_url`, `send_push`, `set_location`, `set_appearance`, `grant_permission` | as named |
| `app_logs` | the run's log lines since a mark, filtered by text or level, at most 200 lines a call |
| `erase_device` | asks the user, see below |

- **Tapping by label.** An agent that taps "Save" by its label survives layout changes; coordinates are the fallback. Each `tap` answers with a fresh screenshot when asked (`screenshot: true`), so a test step is one call.
- **The loop it enables:** the agent edits code, calls `run_app` (a reload when only JavaScript changed), `screenshot` and `ui_tree`, taps through the flow, reads `app_logs`, and fixes what it sees, without the user running anything.
- **The preview follows the agent.** When an agent boots, runs or taps a device, that device's card is picked in its chat's preview, so the user watches what the agent does beside the chat.
- **Tool annotations.** Reading tools are marked `readOnlyHint`; `run_app` and input are not; `erase_device` is `destructiveHint`. Agents whose own permission mode asks before tools (Claude Code's default mode, for example) show a permission card before a build, as they would before a shell command.

### Limits

- **Erase and delete always need the user.** `device.erase`, `device.delete` (of a device Faustian did not make) and Android wipe are refused for agents unless the user confirms in the chat's window: a modal naming the device, its apps and who asked. From the phone the confirmation is on the phone. An agent cannot confirm, and an outside MCP client cannot either, whatever its grants.
- **Never touched:** physical devices are not erased, and Faustian never deletes a device it did not make without the user picking it in *Devices*.
- **Privacy `reset`, runtime downloads and `xcodebuild -downloadPlatform`** are not offered to agents.
- **Outside MCP clients** get a `devices` grant (list, screenshot, logs, input, runs), off by default, as `start` is in the MCP plan.

### One device per chat, or shared

Each device has at most one **holder**: a chat (`<window>:<chat>`) or the user.

- A chat that boots, runs on or taps a device becomes its holder, if it is free. The hold ends when the chat closes, or after 15 minutes without that chat touching it.
- The user is never locked out: input from the preview or the phone always works, and a banner on the card says "Deli Recep is using this device".
- **When a chat wants a device another chat holds,** `faustian.devices.agentSharing` decides:
  - `clone` (default): Faustian clones the base device for this chat, "iPhone 17 (Faustian · Deli Recep)", boots it and gives it to the chat. A clone made from a shut-down base keeps its installed apps, so the first run is a reload, not a full build.
  - `share`: both chats use it; their runs replace each other's app.
  - `wait`: the call answers `busy` with the holder's name.
- **Clones are cleaned up.** A Faustian clone is shut down with its chat, and deleted a day after its chat closed. *Faustian: Devices* lists clones with their disk size and deletes them on request.
- **Builds do not collide.** Derived data is per worktree, and one build per derived-data folder at a time; a second waits in line and the run card says so.

## Phone

The hub already carries the phone's encrypted channel. Device operations become phone calls next to `post`, with their own allowlist: `devices.list`, `screen.watch`, `device.input`, `device.screenshot`, `runs.configs`, `run.start`, `run.stop`, `run.reload`, `device.openUrl`, `device.appearance`. Erase is allowed from the phone after a confirmation on the phone.

- **Watching.** The phone page gets a device view: from a chat, the device its agent uses; or from a Devices list. `screen.watch` subscribes to the same frame source as the editor.
- **Frames.** JPEG frames inside the encrypted channel, one in flight: the phone acknowledges each before the next is sent, so a slow network gets fewer frames, never a queue. Limits:
  - width at most 600 pixels (the phone's screen width times its pixel ratio, whichever is smaller), quality 0.6;
  - same Wi-Fi: at most 10 frames a second;
  - a tunnel: at most 4 frames a second and 1.5 Mbit/s, lowered further when acknowledgements slow down;
  - unchanged frames are not sent; while nothing changes, nothing is sent.
- **Stopping.** The stream stops when the page is hidden (`visibilitychange`), the phone leaves the view, or after 5 minutes without a touch; a tap on the paused view resumes it.
- **Touching.** Taps and swipes as fractions of the screen, as the editor's preview sends them; typing through the phone's keyboard. Input counts against the phone's rate limit at a higher allowance (for example 60 in 10 seconds), so a swipe does not use up the limit.
- **Size on the wire.** A 600-pixel JPEG is about 30–60 KB, so 4 frames a second is about 1–2 Mbit/s. Frames go as base64 inside JSON today; a binary frame type in `remote/ws.js` and the phone's crypto would cut a third of that, measured in phase 4.

## The command line and voice

The CLI maps the same operations: `faustian devices`, `faustian boot "iPhone 17"`, `faustian run ["Run on iPhone 17"] [--wait]`, `faustian stop`, `faustian reload`, `faustian screenshot [-o file]`, `faustian logs [--follow]`, `faustian open-url <url>`. `--json` and the exit codes are the CLI plan's.

For voice, the intents are the same rows: "run the app on the iPhone", "reload", "take a screenshot", "dark mode on", "open the orders page". Names go through Link's resolver, which learns device and configuration names. Erase is never a voice intent.

## Resource care

An iOS simulator uses about 1–2 GB of memory once an app runs; an Android emulator with 2 GB of guest RAM uses about 3 GB on the Mac. Builds and Metro add their own.

- **Memory budget.** `faustian.devices.memoryBudgetGB` (default: a quarter of the Mac's memory, 8 GB here) and `faustian.devices.maxBooted` (default 3).
  - Memory in use is measured, not guessed: the processes of each simulator (those under its `launchd_sim`, found by its UDID in their paths) and each emulator's `qemu-system-*`.
  - A boot that would go over the budget: for the user, a question offering to shut down the device used least recently; for an agent, the call fails with `over-budget` and the list of booted devices and their holders. The agent may shut down only devices it holds.
  - When macOS reports critical memory pressure (`kern.memorystatus_vm_pressure_level`), no device is booted.
- **Idle shutdown.** A device **Faustian booted** is shut down after `faustian.devices.idleMinutes` (default 20) with no holder, no viewer, no recording and no run on it. Devices the user booted elsewhere (Xcode, the Simulator app, Android Studio) are never shut down by Faustian. A notice says what was shut down.
- **When Faustian closes.** The hub shuts down the devices it booted and stops Metro and recordings a few minutes after the last window goes, as it exits. `faustian.devices.keepOnExit` keeps them.
- **Disk.** *Faustian: Devices* shows the size of each device, Faustian's derived data and its clones, with one action to delete Faustian's own. Derived data unused for 30 days is deleted.
- **CPU.** Frame sources run only while someone watches; the device list is read every 5 seconds only while a viewer is open, and otherwise on demand.

## Settings and commands

- `faustian.devices.agents` (true): give the device tools to the agents in Faustian's chats.
- `faustian.devices.agentSharing` (`clone`): `clone`, `share` or `wait`.
- `faustian.devices.memoryBudgetGB` (a quarter of the memory), `faustian.devices.maxBooted` (3).
- `faustian.devices.idleMinutes` (20), `faustian.devices.keepOnExit` (false).
- `faustian.devices.fps` (15 in the editor), `faustian.devices.phoneFps` (10 on Wi-Fi, 4 through a tunnel).
- `faustian.devices.androidSdk` (empty: found by itself).
- `faustian.devices.inPreview` (true): devices only in the preview; off, the tools open their windows as before.
- **Commands:** *Faustian: Run…*, *Faustian: Stop Run*, *Faustian: Reload App*, *Faustian: Devices* (boot, shut down, create, clone, erase, delete, sizes), *Faustian: Edit Run Configurations*, *Faustian: Device Tools*, *Faustian: Record Device Screen*. *Show Simulator In Preview* stays, renamed *Show Device In Preview*, and lists shut-down devices too (picking one boots it).

## Phases

### Phase 0: prerequisites

Link's phase 0 (`docs/plans/faustian-mcp.md`): the hub core runs while any window is open, roles in `hello`, the operation table. Nothing in this plan starts before it.

### Phase 1: iOS in the editor (about 1.5 weeks)

1. `devices/` in the hub: `env.js`, `ios.js` (replacing `simulators.js`), `leases.js`, `budget.js` with idle shutdown.
2. `screens.js`: the shared frame source with idb's MJPEG stream and the screenshot fallback; the preview subscribes to the hub.
3. `projects.js` and `runs.js` for Xcode, Expo (development build and Expo Go) and React Native iOS; Metro jobs with ports per folder; the fingerprint check.
4. The status bar button, the run card, the log tab, *Devices*, *Run…*, the device toolbar menu, `.faustian/runs.json`.

Done when, on this Mac:
- an Expo app with a development build runs on a shut-down iPhone 17 with one click: boot, build, install, launch, and the live screen beside the chat;
- a second run after a JavaScript-only change reloads in under 5 seconds, with no native build;
- a plain Xcode project runs the same way, and a build error shows in the run card with a link to its line;
- two worktrees of one Expo app run at once on two devices, with two Metro ports and two derived-data folders;
- the preview shows 15 frames a second with idb, and uses no more CPU than today's screenshot loop at its own rate;
- reloading the window keeps the run, Metro and the device going;
- a device Faustian booted shuts down after the idle time; one booted in Xcode does not.

### Phase 2: agents (about 1 week)

1. The Link operations as MCP tools, with `ui_tree`, tap by label, `app_logs`, images in results.
2. Holders, `clone` / `share` / `wait`, clone clean-up, the build queue.
3. Confirmations for erase and delete; the budget answers for agents.
4. The preview following the agent's device.

Done when, with Claude Code and Codex in Faustian:
- told "add a Save button to the orders screen and check that it works", an agent edits the code, runs the app, finds the button with `ui_tree`, taps it, reads the log line it prints, and reports with a screenshot, without the user touching anything;
- two chats asking for the same device get two devices (one a clone) under `clone`, and `busy` under `wait`;
- `erase_device` from an agent shows the modal; Cancel refuses the call; the agent cannot erase any other way through the tools;
- a boot over the budget fails with the list of devices, and nothing the agent does not hold is shut down.

### Phase 3: Android emulators (about 1.5 weeks)

1. SDK discovery, AVDs, start and stop, the environment for jobs.
2. Emulator gRPC: frames and input; `screencap` and `adb input` as the fallback.
3. Gradle, Expo and React Native Android runs; logcat; the on-device actions.
4. Android in the agent tools, including `uiautomator` for `ui_tree`.

Done when:
- on this Mac, with no Android tool on the `PATH`, an AVD starts headless from Faustian and its screen streams in the preview at 15 frames a second or more, with taps and typing;
- the same Expo app runs on it with one click and reloads on a JavaScript change;
- an agent runs the Phase 2 scenario on Android;
- an emulator started from Android Studio shows through `screencap`, and the card says why it is slower.

### Phase 4: phone and command line (about 4 days)

1. Device calls in the hub's phone allowlist; frames with acknowledgement, limits and pausing; the phone's device view and run list.
2. The CLI commands, on the CLI plan's `hub-client`/Link.
3. README and website sections.

Done when:
- on mobile data through a quick tunnel, the phone shows a running app at 3–4 frames a second within 1.5 Mbit/s, taps reach the device, and a tap on a configuration starts a run;
- hiding the page stops the frames within a second (checked on the hub's log);
- `faustian run --wait --json` from a script ends with the run's state and, on failure, its errors.

### Phase 5: physical devices (about 1 week, when wanted)

1. iOS through `devicectl`, with signing left to the project.
2. Android over USB and wireless debugging, with scrcpy's server for the screen, after an H.264 decoder in the page is confirmed.

Done when an iPhone and an Android phone on the desk run the app from a configuration, and the Android phone's screen shows in the preview.

## Tests

- **Unit tests** with fake `xcrun`, `idb`, `adb` and `emulator` scripts that print recorded output: device lists, boot and wait, run steps and their failures, error extraction from `xcodebuild` output, the MJPEG frame cutter, holders and sharing modes, the budget and idle rules, project detection on sample folders (Xcode, Expo with and without a development build, bare React Native, Gradle), `runs.json` reading.
- **gRPC:** the hand-written protobuf messages against the emulator's `.proto`, and one frame and one touch against a real emulator.
- **In a test window over CDP**, as for other features: the run card through its states with a fake job; the preview subscribed to the hub's frames.
- **By hand** on this Mac: the done lists above, with the user's Expo app on iOS and Android.

## Decisions proposed

1. **The hub owns devices, runs and screens**, so the editor, agents, the phone and the CLI see one state and runs survive window reloads.
2. **Every action is a Link operation**; the MCP tools, CLI commands, phone calls and voice intents map onto them, and the hub enforces the rules.
3. **Metro is a job of its own per folder**, and native builds happen only when the project's fingerprint changes, so most runs are reloads.
4. **Agents get a device of their own by cloning** when theirs is taken; Faustian's clones are named, tracked and cleaned up.
5. **Erase and delete always need a person**, in the editor or on the phone; never an agent or an MCP client alone.
6. **JPEG frames everywhere for now** (idb's MJPEG stream on iOS, emulator gRPC on Android), one in flight per viewer; H.264 waits until a decoder is confirmed.
7. **Faustian installs no device tools itself**; it finds them, including an Android SDK that is not on the `PATH`, and says what is missing.
8. **Only devices Faustian booted are shut down by it.**

## Open questions

1. **Metro in the hub or in a terminal?** A hub job survives reloads and can be started from the phone, but loses Expo's interactive keys (`r`, `j`, `m`). Is a read-only log tab with Reload and Open Debugger buttons enough, or should Metro run in an editor terminal when started from the editor?
2. **Sharing default:** `clone` costs disk (a used simulator is 1–5 GB; this Mac's devices already take 13 GB). Should it be `wait` until the user opts in?
3. **Agents booting devices:** allowed within the budget (proposed), or should the first boot per chat ask the user?
4. **`runs.json` in the repository:** committed and shared (proposed), or kept per user in `~/.faustian`?
5. **Expo Go on a chosen device:** install it from Expo CLI's cache, or always prefer a development build and offer Expo Go only when the project has no `expo-dev-client`?
6. **H.264 in the editor's webview:** can VSCodium's Electron decode it with WebCodecs (VideoToolbox) without proprietary codecs? The answer decides scrcpy for physical Android devices and a possible move from JPEG.
7. **Android PNG frames:** pass the emulator's PNGs to the phone as they are, or turn them into JPEG somewhere (the page, a small encoder)? PNGs of a phone screen are several times larger.
8. **Physical iPhones without a live screen:** acceptable, or worth a screen capture path (QuickTime's device capture through CoreMediaIO), which needs native code?
9. **Order with Link:** if the CLI or MCP plan lands first, phase 0 is already done; if neither does, should phase 1 run the device service inside one window for a start, and move to the hub later?
