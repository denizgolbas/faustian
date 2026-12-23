# Site media: videos and the simulator screen

The website went out without the four short videos and without the simulator screenshot (see [website.md](website.md), "Screenshots and videos"). This plan added them. It was written on 2026-12-19 and carried out on 2026-12-22; where the work found the plan wrong, the plan was changed, and "What changed from the first plan" at the end says how and why.

**Faustian itself gets nothing new.** No encoder, no dependency and no code goes into the app or its build. All of this lives in `site/tools/shots/`, which only runs on a developer's Mac when the images are re-taken.

## What was added

| Item | Section | Shows | Length |
| --- | --- | --- | --- |
| Video `phone` | phone | a permission question answered on the phone; the window's card changes at the same moment, side by side | 6 s |
| Video `agents` | mcp | one agent asks another; the reply arrives in its chat | 13 s |
| Video `projects` | projects | *Start* on an item, the chat opens in its worktree, the agent reports it done, *Review*, *Accept*, the parent turns green | 10 s |
| Video `simulator` | simulators | one click on *Run*, the build, the app in the preview beside the chat, two taps | 10 s |
| Still `simulator` | simulators | the preview with a running iOS app and the run card | |

Each video is `name.mp4`, `name.webm`, `name-poster.webp` and `name-poster-1x.webp` in `site/images/`: 5.2 MB for all four, in git like the stills (the Site workflow publishes what is checked out; nothing else would have to be fetched or kept in step). Taking them again adds about that much to the history each time.

## Encoding without installing anything

The machine has no `ffmpeg`, and none is installed for this.

- **Encoder: Chrome itself,** the same Chrome that already encodes the WebP stills. `video.js` plays the recorded frames back on a canvas at their recorded times, and two `MediaRecorder`s write that canvas at once.
- **Formats: MP4 (H.264) first, WebM (VP9) second.** Safari on the iPhone does not play VP9 WebM (checked on iOS 26.5 in a simulator: `canPlayType` answers nothing and the file never starts), and it plays the MP4. The WebM is for a browser without H.264. A browser that plays neither shows the poster.
- **No sound track,** at most 15 seconds and 2 MB a file, about 1120 pixels wide. A recording over either limit is not saved.
- **Frames:** CDP's `Page.startScreencast` from the window (the workbench only: no menu bar, no notifications, no other apps) and from the phone page, as JPEGs.
- **The pointer:** the screencast has no cursor, so the script notes where its mouse or finger is and the encoder draws a dot there, with a ring for a press.
- **Waits are cut.** A wait inside a recording (the scripted agent, a page loading, the build) is cut down to a moment, so a video is as long on a busy computer as on an idle one. Nothing else is edited.
- **Side by side (the phone video):** the encoder draws the window's frames and the phone's frames onto one canvas.
- **Poster:** a WebP still of the video's last moment, at 1× and 2×, taken as a screenshot so it is sharp.

## Real flows, with demo data

`videos.js` starts the same scratch Faustian as `desktop.js` (its own HOME, demo accounts, the demo "shop" repository).

- **Chats run the scripted agent** (`desktop/agent.js`): no account, no model, no network. Three of the four videos are the real flow with that agent behind it: *Start* in the Projects tree makes a real worktree and the agent commits a real change in it; the phone is the real phone page, paired with the window's hub, in Chrome as an iPhone; *Run* really builds, installs and launches. The `agents` video replays a demo transcript on the real chat page, as its still does.
- **The hub is named "MacBook Pro".** It is started in plain Node with `preload.js` before the window, which then joins it; otherwise the phone page would show this computer's real name.

## The simulator, with demo data

- **A device of its own.** The tool creates a simulator named `Faustian Shots` with `xcrun simctl create` and deletes it at the end, also when it is stopped or fails. It never boots, shuts down or deletes any other simulator.
- **The other simulators are hidden from the scratch Faustian.** They may be named after real projects, and Faustian would otherwise list them, offer to shut one down, or pick one with the same name. A stand-in `xcrun` first on the scratch Faustian's PATH answers `simctl list` with the capture's device alone, under the plain name "iPhone 17"; everything else goes to the real `xcrun` unchanged (`demo/simulator.js`).
- **A demo app.** `site/tools/shots/demo/ios/` holds a tiny SwiftUI app, "Shop": a product list, a cart badge, one button per product. Its bundle id is `dev.faustian.demo.shop`, it has no network or accounts, and Faustian builds it with `xcodebuild` into the scratch folder.
- **Through Faustian, as a user would.** The scratch window opens the demo project, which has a saved run configuration. The tool clicks *Run* in the status bar, waits until the run says it is running, and taps *Add* on two products in the preview. The `simulator` still and the video come from that run.
- **Android** is left out: the section names Android as supported, and one platform is enough to show it.

## On the page

- **Markup:** `<video controls muted loop playsinline preload="none" poster=…>` with the MP4 and the WebM as sources, and a translated `aria-label`. There is no `autoplay` attribute.
- **Played only while in view.** The page's script starts a video when half of it is in view and pauses it when it leaves; the file is fetched only then. While it plays by itself the controls are hidden.
- **When it does not start by itself** (`prefers-reduced-motion`, an iPhone in Low Power Mode, no script) the poster stays, with the browser's own play button.
- **Where:** under each section's text and still, across the section's width. The simulators section also gets its still, so it is no longer text only.
- **When:** each video sits inside its feature's section, so it shows exactly when that feature does: when the release the download button offers carries it (`features.json`). All four features are in the current release, so the videos show as soon as this is merged; no release is needed.

## Checks

- **The leak check runs at every scripted step**, on the DOM text of the workbench, every webview and the phone page. A hit stops the scene before anything is encoded or saved. Pixels are not checked, so the scripts show only demo data.
- **The build** (`build.js`, tested in `build.test.js`) refuses an MP4 or WebM over 2 MB, a poster over 150 KB, and a `<video>` that is not muted, has `autoplay`, preloads, has no poster or label, has a poster of another shape, does not offer an MP4 first, or names a missing file.
- **The length** (15 seconds) is checked by the tool when it encodes, not by the build, which does not read video files.
- **A person watches** every video once before it is committed.

## Taking them again

```
cd site/tools/shots && npm install
node videos.js [--app path/to/Faustian.app] [agents] [projects] [phone] [simulator]
```

It needs macOS, Chrome and a built Faustian; the simulator scene also needs Xcode with an iOS runtime, and idb for the taps. A scene whose video comes out too long or too heavy saves nothing: run it again.

## What changed from the first plan

| The first plan said | What was done | Why |
| --- | --- | --- |
| Encode with Playwright's cached ffmpeg | Chrome's `MediaRecorder` | that ffmpeg build encodes VP8 only: no VP9, no H.264 |
| WebM (VP9) only; "every current browser plays it, including Safari since 17.4 on iOS" | MP4 (H.264) first, WebM second | Safari on the iPhone (iOS 26.5) does not play VP9 WebM; with WebM alone it would have shown posters only |
| 1280 pixels wide | 1120 (the phone video 1178) | a smaller window keeps the text readable when the video is shown at a phone's width |
| A canvas page screencast for the side-by-side video | both screencasts drawn onto the encoder's canvas | one step less, same picture |
| The Simulators view picks Xcode; the tool clicks *Run* there | a saved run configuration and *Run* in the status bar | runs start from the status bar and the preview; there is no such view |
| The tool never touches another simulator | also: the other simulators are hidden from the scratch Faustian | Faustian listed them by name and asked to shut one down to make room |
| Budgets in `build.test.js`: 2 MB and 15 seconds | 2 MB in the build, 15 seconds in the tool | the build does not read video files |
| The leak check deletes the partial file | nothing is written until every check of the scene has passed | no partial file ever exists |
| "Remove the text only fallback from the simulators section" | the videos sit under each section's text and still; the simulators section gets its still | the stills stay sharp at any width and load first; the page had changed since (jobs, computers, new stills) and no other section needed a change |
| Steps 1 to 5 over about 3 days | one pull request | |
